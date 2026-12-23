//! Personal-agent links over HTTP: the signed-in shopper's consent, controls, approvals, revocation and profile deletion in the storefront account, and the merchant's agent registry and link visibility in Studio. Link tokens never reach these routes; only a customer session or a merchant credential does.
use crate::service::agent_links::{self as links, AgentInput, Answer, ControlsChange};
use crate::service::sessions::identify;
use axum::Json;
use axum::extract::{Path, State as Shared};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::shop_scope::{header, session_digest, tenant};
use veyndo_core::store::history_context::context;
use veyndo_core::{RequestContext, Result, State};
use veyndo_identity::{merchant, permit};

/// The signed-in customer's shop and ID.
async fn customer(a: &State, h: &RequestContext) -> Result<(String, String)> {
    let t = tenant(h)?;
    let email = identify(a, &t, &session_digest(h)?).await?;
    let id = links::customer_id(a, &t, &email).await?;
    Ok((t, id))
}

/// The OAuth issuer of the shop host the request came to: HTTPS, or HTTP for a loopback development host.
pub fn issuer(h: &RequestContext) -> String {
    let host = header(h, "host").unwrap_or("localhost");
    let local = host.starts_with("127.0.0.1")
        || host.starts_with("localhost")
        || host
            .split(':')
            .next()
            .is_some_and(|n| n.ends_with(".localhost"));
    format!("{}://{host}", if local { "http" } else { "https" })
}

/// `GET /store-api/account/agent-links`: the shopper's linked agents and their purchases.
pub async fn overview(Shared(a): Shared<State>, h: RequestContext) -> Result<Json<Value>> {
    let (t, id) = customer(&a, &h).await?;
    Ok(Json(links::overview(&a, &t, &id).await?))
}

/// `GET /store-api/account/agent-links/requests/{id}`: the agent and the permissions it asks for.
pub async fn request(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let (t, _) = customer(&a, &h).await?;
    Ok(Json(json!(links::pending(&a, &t, &id).await?)))
}

/// `POST /store-api/account/agent-links/requests/{id}`: the shopper's answer; the redirect back to the agent.
pub async fn answer(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let (t, customer_id) = customer(&a, &h).await?;
    let input: Answer = view(&v);
    let redirect = links::answer(&a, &t, &customer_id, &id, &input, &issuer(&h)).await?;
    Ok(Json(json!({"redirectUrl":redirect})))
}

/// `PUT /store-api/account/agent-links/{id}`: new spending limits and approval mode at the link revision.
pub async fn controls(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let (t, customer_id) = customer(&a, &h).await?;
    let change: ControlsChange = view(&v);
    Ok(Json(
        links::save_controls(&a, &t, &customer_id, &id, &change).await?,
    ))
}

/// `POST /store-api/account/agent-links/{id}/revoke`.
pub async fn revoke(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let (t, customer_id) = customer(&a, &h).await?;
    Ok(Json(links::revoke(&a, &t, &customer_id, &id).await?))
}

/// `DELETE /store-api/account/agent-links/{id}`: deletes the agent profile.
pub async fn delete(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let (t, customer_id) = customer(&a, &h).await?;
    Ok(Json(links::delete(&a, &t, &customer_id, &id).await?))
}

/// The shopper's decision on a waiting purchase.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Decision {
    #[serde(deserialize_with = "lenient")]
    approve: bool,
}

/// `POST /store-api/account/agent-links/purchases/{id}`: approve or decline.
pub async fn decide(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let (t, customer_id) = customer(&a, &h).await?;
    let d: Decision = view(&v);
    Ok(Json(
        links::decide(&a, &t, &customer_id, &id, d.approve).await?,
    ))
}

/// `GET /api/personal-agents`: registered agents and every link; customer emails only with PII permission.
pub async fn merchant_overview(Shared(a): Shared<State>, h: RequestContext) -> Result<Json<Value>> {
    permit(&h, "customers.read")?;
    let t = merchant(&h)?;
    let pii = permit(&h, "customers.pii").is_ok();
    Ok(Json(links::merchant_links(&a, &t, pii).await?))
}

/// `PUT /api/personal-agents/{id}`: registers or revises a personal agent (an OAuth client).
pub async fn save_agent(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    permit(&h, "customers.write")?;
    let t = merchant(&h)?;
    let mut input: AgentInput = view(&v);
    input.id = id;
    let actor = h.principal.user.clone().unwrap_or_default();
    Ok(Json(links::save_agent(&a, &t, &input, &actor).await?))
}

/// The merchant's account-linking switch.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Linking {
    #[serde(deserialize_with = "lenient")]
    enabled: bool,
    #[serde(deserialize_with = "lenient")]
    revision: i64,
}

/// `PUT /api/personal-agents/settings`: switches account linking for the shop (off by default).
pub async fn save_settings(
    Shared(a): Shared<State>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    permit(&h, "customers.write")?;
    let t = merchant(&h)?;
    let s: Linking = view(&v);
    let actor = h.principal.user.clone().unwrap_or_default();
    Ok(Json(
        links::save_linking(&a, &t, s.enabled, s.revision, &actor).await?,
    ))
}

/// `POST /api/personal-agents/links/{id}/revoke`: the merchant ends a link (for example after abuse).
pub async fn merchant_revoke(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    permit(&h, "customers.write")?;
    let t = merchant(&h)?;
    let mut tx = a.db.begin().await?;
    context(&mut tx, &h, "customers.agent-link").await?;
    let revoked = crate::store::agent_links::revoke(&mut tx, &t, &id, None).await?;
    tx.commit().await?;
    Ok(Json(json!({"revoked":revoked})))
}
