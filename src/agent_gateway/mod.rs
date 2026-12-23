//! Personal-agent gateway glue: verifies agent signatures (Visa TAP, Web Bot Auth with key directories) and link tokens on MCP requests, binds a linked agent to its shopper's account only within the granted scopes, routes the gateway's MCP operations and puts purchases under a link through the shopper's spending gate, the merchant's agent policy and the native checkout. Linking rules live in the customers component; no business rule lives here.
pub(crate) mod directories;
pub(crate) mod metrics;
pub(crate) mod oauth;
mod tools;

use crate::agent_checkout;
use crate::auth::SecureRoutes;
use crate::foundation::App;
use axum::Router;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use metrics::{Event, record};
use serde_json::Value;
#[cfg(test)]
pub(crate) use tools::link_scoped;
pub(crate) use tools::{
    CAPABILITIES, cart_token_property, invoke, order_id, owns, schema, summary, visible,
};
use veyndo_core::agent_purchase::{AgentIdentity, AgentLink};
use veyndo_core::request_context::{CheckoutBuyer, RequestContext};
use veyndo_core::shop_scope::{header as read_header, tenant};
use veyndo_core::{Error, Result, hash};
use veyndo_customers::domain::agent_links::Asked;
use veyndo_customers::http::agent_links as account;
use veyndo_customers::service::agent_links as links;

/// The server-derived header the middleware moves a link token into; clients cannot set `x-rac-*`.
pub(crate) const LINK_HEADER: &str = "x-rac-agent-link";

/// Routes of the gateway: OAuth on the shop host, the shopper's account area and the merchant's Studio view.
pub(crate) fn router() -> Router<App> {
    Router::new()
        .route(
            oauth::AUTHORIZATION_SERVER,
            get(oauth::authorization_server),
        )
        .route(oauth::PROTECTED_RESOURCE, get(oauth::protected_resource))
        .route(
            oauth::PROTECTED_RESOURCE_MCP,
            get(oauth::protected_resource),
        )
        .route(oauth::AUTHORIZE, get(oauth::authorize))
        .route(oauth::TOKEN, post(oauth::token))
        .route(oauth::REVOKE, post(oauth::revoke))
        .route("/store-api/account/agent-links", get(account::overview))
        .route(
            "/store-api/account/agent-links/requests/{id}",
            get(account::request).post(account::answer),
        )
        .route(
            "/store-api/account/agent-links/purchases/{id}",
            post(account::decide),
        )
        .route(
            "/store-api/account/agent-links/{id}",
            put(account::controls).delete(account::delete),
        )
        .route(
            "/store-api/account/agent-links/{id}/revoke",
            post(account::revoke),
        )
        .secure_route(
            "/api/personal-agents",
            &[("GET", "customers.read")],
            get(account::merchant_overview),
        )
        .secure_route(
            "/api/personal-agents/settings",
            &[("PUT", "customers.write")],
            put(account::save_settings),
        )
        .secure_route(
            "/api/personal-agents/{id}",
            &[("PUT", "customers.write")],
            put(account::save_agent),
        )
        .secure_route(
            "/api/personal-agents/links/{id}/revoke",
            &[("POST", "customers.write")],
            post(account::merchant_revoke),
        )
}

/// A link token sent as `Authorization: Bearer val_…` to the MCP endpoint; the middleware moves it out of the merchant credential path.
pub(crate) fn link_token(path: &str, h: &RequestContext) -> Option<String> {
    (path == "/mcp")
        .then(|| read_header(h, "authorization")?.strip_prefix("Bearer "))
        .flatten()
        .filter(|t| t.starts_with(veyndo_customers::domain::agent_links::ACCESS_PREFIX))
        .map(str::to_string)
}

/// A personal-agent link token is a shopper grant, never a merchant credential: it leaves the Authorization header (and any client customer token) before identity resolution, and only the MCP gateway reads it.
pub(crate) fn move_link_token(path: &str, h: &mut RequestContext) -> Result<()> {
    if let Some(token) = link_token(path, h) {
        h.remove("authorization");
        h.remove("x-customer-token");
        h.insert(
            LINK_HEADER,
            token
                .parse()
                .map_err(|_| veyndo_core::bad("Invalid link token"))?,
        );
    }
    Ok(())
}

/// Verifies an agent signature with the server's key directories; `None` without a signature.
pub(crate) async fn identify(
    a: &App,
    h: &RequestContext,
    path: &str,
    method: &str,
) -> Result<Option<AgentIdentity>> {
    let signed =
        read_header(h, "signature-input").is_some() || read_header(h, "signature").is_some();
    let verdict = veyndo_identity::service::agent_identity::identify(
        &a.core,
        h,
        path,
        method,
        &directories::Directories,
    )
    .await;
    match &verdict {
        Ok(Some(i)) if i.scheme == "visa_tap" => record(Event::SignatureVerifiedVisaTap),
        Ok(Some(_)) => record(Event::SignatureVerifiedWebBotAuth),
        Ok(None) if signed => record(Event::SignatureUnverified),
        Ok(None) => {}
        Err(e) => {
            record(Event::SignatureRefused);
            // The refusal code only; never the signature, key or agent.
            tracing::info!(event = "agent_signature_refused", code = %e.1.split(':').next().unwrap_or_default(), path = %path);
        }
    }
    verdict
}

fn unauthorized(h: &RequestContext, error: &str, message: &str) -> Response {
    let mut response = Error(StatusCode::UNAUTHORIZED, message.into()).into_response();
    if let Ok(value) = HeaderValue::from_str(&oauth::challenge(h, error)) {
        response
            .headers_mut()
            .insert(header::WWW_AUTHENTICATE, value);
    }
    response
}

/// Admits an MCP request: its verified agent identity, and its link when it carries a token. A linked agent acts for its shopper only within the granted scopes; a link bound to an identity needs that verified identity on every request.
pub(crate) async fn admit(
    a: &App,
    mut h: RequestContext,
) -> std::result::Result<RequestContext, Box<Response>> {
    h.agent_link = None;
    h.agent_identity = match identify(a, &h, "/mcp", "POST").await {
        Ok(identity) => identity,
        Err(e) => return Err(Box::new(e.into_response())),
    };
    let Some(token) = read_header(&h, LINK_HEADER).map(str::to_string) else {
        return Ok(h);
    };
    let t = tenant(&h).map_err(|e| Box::new(e.into_response()))?;
    let grant = match links::admit(&a.core, &t, &token).await {
        Ok(Some(grant)) => grant,
        Ok(None) => {
            record(Event::LinkInvalid);
            return Err(Box::new(unauthorized(
                &h,
                "invalid_token",
                "agent_link_invalid: the link token is unknown, expired or revoked",
            )));
        }
        Err(e) => {
            if e.0 == StatusCode::FORBIDDEN {
                record(Event::LinkDisabled);
            }
            return Err(Box::new(e.into_response()));
        }
    };
    if let Some(bound) = &grant.agent_identity
        && !h
            .agent_identity
            .as_ref()
            .is_some_and(|i| i.verified && &i.agent_id == bound)
    {
        record(Event::LinkIdentityRequired);
        return Err(Box::new(unauthorized(
            &h,
            "invalid_token",
            "agent_identity_required: this link is bound to a verified agent signature",
        )));
    }
    let link = AgentLink {
        link_id: grant.id.clone(),
        agent: grant.agent_id.clone(),
        agent_name: grant.agent_name.clone(),
        customer_id: grant.customer_id.clone(),
        scopes: grant.scopes.clone(),
        approval_mode: grant.approval_mode.clone(),
    };
    if link.grants("cart") {
        // The shopper's account acts through a server-side buyer session the agent never holds.
        h.checkout_buyer = Some(CheckoutBuyer {
            digest: grant.session_digest.clone(),
            buyer_hash: hash(&grant.customer_id),
        });
    }
    h.agent_link = Some(link);
    record(Event::LinkAdmitted);
    Ok(h)
}

/// Personal data a linked agent sees only with the `profile` scope; removed from every tool result otherwise.
const PROFILE_FIELDS: &[&str] = &[
    "customerEmail",
    "email",
    "address",
    "billingAddress",
    "shippingAddress",
    "addresses",
    "phoneNumber",
    "firstName",
    "lastName",
];

fn strip(v: &mut Value, depth: usize) {
    if depth > 12 {
        return;
    }
    match v {
        Value::Object(map) => {
            for key in PROFILE_FIELDS {
                map.remove(*key);
            }
            for value in map.values_mut() {
                strip(value, depth + 1);
            }
        }
        Value::Array(items) => {
            for item in items {
                strip(item, depth + 1);
            }
        }
        _ => {}
    }
}

/// Removes the shopper's personal data from a tool result when the link lacks the `profile` scope.
pub(crate) fn redact(h: &RequestContext, result: &mut Value) {
    if h.agent_link.as_ref().is_some_and(|l| !l.grants("profile")) {
        strip(result, 0);
    }
}

/// Tools that take the cart token as an argument, for MCP clients that cannot send `sw-context-token` (ChatGPT plugins).
pub(crate) const CART_TOOLS: &[&str] = &[
    "cart.quote",
    "cart.replace",
    "cart.offer",
    "checkout.options",
    "checkout.select",
    "checkout.complete",
    "checkout.continue",
    "account.reorder",
];

/// Moves a `cartToken` argument of a storefront cart tool into the cart header; a different header token is refused.
/// Other tools (POS registers, merchant order completion) own a `cartToken` argument of their own and pass it unchanged.
pub(crate) fn cart_argument(
    h: &RequestContext,
    name: &str,
    input: &Value,
) -> Result<Option<(RequestContext, Value)>> {
    if !CART_TOOLS.contains(&name) {
        return Ok(None);
    }
    let Some(token) = input.get("cartToken") else {
        return Ok(None);
    };
    let token = token
        .as_str()
        .filter(|t| !t.is_empty() && t.len() <= 200)
        .ok_or(veyndo_core::bad(
            "cartToken is a cart's token for a cart tool",
        ))?;
    if read_header(h, "sw-context-token").is_some_and(|current| current != token) {
        return Err(veyndo_core::bad(
            "cartToken differs from the request's cart",
        ));
    }
    let mut h = h.clone();
    h.insert(
        "sw-context-token",
        token
            .parse()
            .map_err(|_| veyndo_core::bad("Invalid cartToken"))?,
    );
    let mut input = input.clone();
    if let Some(map) = input.as_object_mut() {
        map.remove("cartToken");
    }
    Ok(Some((h, input)))
}

/// A purchase under a link: the cart must be the shopper's, the spending gate decides (approval, refusal or admit), then the merchant's agent policy and the native checkout run as for any agent purchase.
pub(crate) async fn purchase(a: &App, h: &RequestContext, key: &str) -> Result<Value> {
    let link = h
        .agent_link
        .clone()
        .ok_or(veyndo_core::bad("Link required"))?;
    if !link.grants("purchase") {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "agent_scope_missing: the shopper did not grant purchase".into(),
        ));
    }
    let t = tenant(h)?;
    let c = crate::cart_storage::load_cart(a, h).await?;
    if c.data.customer_id.as_deref() != Some(link.customer_id.as_str()) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "link_cart_not_bound: create the cart with this link".into(),
        ));
    }
    let quoted = crate::cart_price::cart_json(a, &c).await?;
    let (amount, currency) = tools::total(&quoted)?;
    let asked = Asked {
        cart: (&c.id, c.revision),
        amount_minor: amount,
        currency: &currency,
        summary: &tools::summary(&quoted),
    };
    // A cart that was ordered already has counted; the checkout answers the repeated call with its order.
    if c.status == "open" {
        admitted(links::gate(&a.core, &t, &link.link_id, asked).await?)?;
    }
    record(Event::PurchaseAdmitted);
    let link_id = link.link_id.clone();
    let mut p = agent_checkout::purchase("mcp", h.agent_identity.clone());
    p.link = Some(link);
    // The order and what it counts against the limit are one transaction: both stand, or neither does.
    let placed = agent_checkout::place(a, h, p, key).await;
    record(match &placed {
        Ok(_) => Event::PurchasePlaced,
        Err(e) if e.0.is_server_error() => Event::PurchaseUncertain,
        Err(_) => Event::PurchaseReleased,
    });
    match placed {
        // Another purchase used the limit meanwhile: the shopper is asked, or the agent learns which limit it was.
        Err(e) if e.1.starts_with(links::PASSED) => {
            admitted(links::gate(&a.core, &t, &link_id, asked).await?)?;
            Err(e)
        }
        placed => placed,
    }
}

/// What the agent is told when the shopper's limits do not admit a purchase.
fn admitted(gate: links::Gate) -> Result<()> {
    match gate {
        links::Gate::Admit => Ok(()),
        links::Gate::Approval { id, reason } => {
            record(Event::PurchaseApprovalRequired);
            Err(Error(
                StatusCode::CONFLICT,
                format!(
                    "link_approval_required: the shopper approves this purchase in their account before the agent retries ({reason}; approval {id})"
                ),
            ))
        }
        links::Gate::Refuse(code) => {
            record(Event::PurchaseRefused);
            Err(Error(
                StatusCode::FORBIDDEN,
                format!("{code}: the shopper's limits for this agent refuse the purchase"),
            ))
        }
    }
}
