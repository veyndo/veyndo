//! The personal-agent gateway's account linking: OAuth 2.1 authorization requests with PKCE for registered personal agents, the shopper's explicit consent per scope with spending controls, token exchange and rotation, revocation and profile deletion, the admission of a link token and the spending gate a purchase under a link passes. Business checks stay with checkout, payments and the merchant's agent policy.
use crate::domain::agent_links::{
    self as rules, ACCESS_PREFIX, Asked, CODE_PREFIX, Controls, REFRESH_PREFIX, Verdict,
};
use crate::store::agent_links::{self as store, Agent, Grant};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::document::lenient;
use veyndo_core::store::history_context::agent_context;
use veyndo_core::store::purchase_limits::{self, CountedPurchase, agent_link_limit};
use veyndo_core::{Error, Result, State, StatusCode, bad, conflict, hash, uid};

/// An OAuth error the token and authorization endpoints return as `{"error": code}`.
pub fn oauth_error(code: &'static str, description: &str) -> Error {
    let status = if code == "invalid_client" {
        StatusCode::UNAUTHORIZED
    } else {
        StatusCode::BAD_REQUEST
    };
    Error(status, format!("{code}: {description}"))
}

/// The authorization request a personal agent sends the shopper's browser with.
#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub struct AuthorizeRequest {
    pub response_type: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub scope: String,
    pub state: Option<String>,
    pub code_challenge: String,
    pub code_challenge_method: String,
}

/// The refusal while the shop has account linking switched off.
fn switched_off() -> Error {
    Error(
        StatusCode::FORBIDDEN,
        "agent_linking_disabled: this shop does not accept personal-agent links".into(),
    )
}

/// Refuses every gateway step while the shop has account linking switched off.
async fn require_linking(a: &State, t: &str) -> Result<()> {
    if store::linking(&a.db, t).await?.0 {
        Ok(())
    } else {
        Err(switched_off())
    }
}

/// Validates an authorization request of a registered, active agent and records it; the ID the storefront consent page answers.
pub async fn authorize(a: &State, t: &str, q: &AuthorizeRequest) -> Result<String> {
    require_linking(a, t).await.map_err(|_| {
        oauth_error(
            "access_denied",
            "This shop does not accept personal-agent links",
        )
    })?;
    let agent = store::agent_by_client(&a.db, t, &q.client_id)
        .await?
        .filter(|agent| agent.active)
        .ok_or(oauth_error("invalid_client", "Unknown personal agent"))?;
    let registered: Vec<String> =
        serde_json::from_value(agent.redirect_uris.clone()).unwrap_or_default();
    if !rules::redirect_allowed(&registered, &q.redirect_uri) {
        return Err(oauth_error(
            "invalid_request",
            "Redirect URI is not registered",
        ));
    }
    if q.response_type != "code" {
        return Err(oauth_error(
            "unsupported_response_type",
            "Only the code flow is supported",
        ));
    }
    if q.code_challenge_method != "S256" || !rules::challenge_valid(&q.code_challenge) {
        return Err(oauth_error("invalid_request", "PKCE with S256 is required"));
    }
    if q.state.as_deref().is_some_and(|s| s.len() > 512) {
        return Err(oauth_error("invalid_request", "State is too long"));
    }
    let scopes =
        rules::scopes(&q.scope).map_err(|code| oauth_error(code, "Unknown or empty scope"))?;
    let id = uid();
    let mut tx = a.db.begin().await?;
    store::request(
        &mut tx,
        t,
        &id,
        &agent.id,
        (
            &scopes,
            &q.redirect_uri,
            q.state.as_deref(),
            &q.code_challenge,
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(id)
}

/// The request the signed-in shopper is asked to answer.
pub async fn pending(a: &State, t: &str, id: &str) -> Result<store::Pending> {
    store::pending(&a.db, t, id).await?.ok_or(Error(
        StatusCode::NOT_FOUND,
        "Agent link request expired".into(),
    ))
}

/// The shopper's answer to an authorization request.
#[derive(Deserialize, Default, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Answer {
    #[serde(deserialize_with = "lenient")]
    pub approve: bool,
    #[serde(deserialize_with = "lenient")]
    pub scopes: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    pub controls: Controls,
}

fn with_query(uri: &str, pairs: &[(&str, &str)]) -> Result<String> {
    let mut url = reqwest::Url::parse(uri).map_err(|_| bad("Invalid redirect URI"))?;
    {
        let mut q = url.query_pairs_mut();
        for (k, v) in pairs {
            q.append_pair(k, v);
        }
    }
    Ok(url.to_string())
}

/// Records the shopper's consent (only scopes the agent requested, each chosen explicitly) and returns the redirect back to the agent with a one-time code, or with `access_denied`.
pub async fn answer(
    a: &State,
    t: &str,
    customer: &str,
    id: &str,
    answer: &Answer,
    issuer: &str,
) -> Result<String> {
    let p = pending(a, t, id).await?;
    let state = p.client_state.clone().unwrap_or_default();
    let mut tx = a.db.begin().await?;
    if !answer.approve {
        store::decline(&mut tx, t, id).await?;
        tx.commit().await?;
        let mut pairs = vec![("error", "access_denied"), ("iss", issuer)];
        if p.client_state.is_some() {
            pairs.push(("state", &state));
        }
        return with_query(&p.redirect_uri, &pairs);
    }
    if answer
        .scopes
        .iter()
        .any(|s| !rules::SCOPES.contains(&s.as_str()))
    {
        return Err(bad("Unknown permission"));
    }
    let granted = rules::normalized(answer.scopes.clone());
    if answer.scopes.iter().any(|s| !granted.contains(s)) {
        return Err(bad("Buying needs the cart permission"));
    }
    if !rules::grantable(&p.requested_scopes, &granted) {
        return Err(bad("Choose at least one of the requested permissions"));
    }
    let mut controls = answer.controls.clone();
    if controls.period.is_empty() {
        controls.period = "month".into();
    }
    if controls.approval_mode.is_empty() {
        controls.approval_mode = "always".into();
    }
    controls.check().map_err(bad)?;
    let code = rules::secret(CODE_PREFIX);
    if !store::consent(&mut tx, t, id, customer, &granted, &controls, &hash(&code)).await? {
        return Err(Error(
            StatusCode::CONFLICT,
            "Agent link request already answered".into(),
        ));
    }
    tx.commit().await?;
    let mut pairs = vec![("code", code.as_str()), ("iss", issuer)];
    if p.client_state.is_some() {
        pairs.push(("state", &state));
    }
    with_query(&p.redirect_uri, &pairs)
}

/// The token endpoint's form fields.
#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub struct TokenRequest {
    pub grant_type: String,
    pub code: String,
    pub code_verifier: String,
    pub redirect_uri: String,
    pub client_id: String,
    pub refresh_token: String,
}

/// A new token pair for a link; the customer session behind it is keyed by the digest of a discarded random value.
async fn tokens(
    tx: &mut sqlx::PgConnection,
    t: &str,
    link: &str,
    scopes: &[String],
) -> Result<Value> {
    let access = rules::secret(ACCESS_PREFIX);
    let refresh = rules::secret(REFRESH_PREFIX);
    if !store::issue(
        tx,
        t,
        link,
        (&hash(&access), &hash(&refresh), &hash(&uid())),
    )
    .await?
    {
        return Err(oauth_error("invalid_grant", "Link is no longer active"));
    }
    Ok(
        json!({"access_token":access,"token_type":"Bearer","expires_in":rules::ACCESS_TTL_SECONDS,
        "refresh_token":refresh,"scope":scopes.join(" ")}),
    )
}

/// Exchanges a code (with its PKCE verifier and the same redirect URI and client) or rotates a refresh token.
pub async fn token(a: &State, t: &str, r: &TokenRequest) -> Result<Value> {
    require_linking(a, t).await.map_err(|_| {
        oauth_error(
            "invalid_grant",
            "This shop does not accept personal-agent links",
        )
    })?;
    let agent = store::agent_by_client(&a.db, t, &r.client_id)
        .await?
        .filter(|agent| agent.active)
        .ok_or(oauth_error("invalid_client", "Unknown personal agent"))?;
    let mut tx = a.db.begin().await?;
    let value = match r.grant_type.as_str() {
        "authorization_code" => {
            let code = store::take_code(&mut tx, t, &hash(&r.code))
                .await?
                .ok_or(oauth_error(
                    "invalid_grant",
                    "Code unknown, used or expired",
                ))?;
            if code.agent_id != agent.id
                || code.redirect_uri != r.redirect_uri
                || !rules::pkce_matches(&code.code_challenge, &r.code_verifier)
                || code.customer_id.is_none()
            {
                // The code is spent either way: a wrong verifier cannot be retried.
                tx.commit().await?;
                return Err(oauth_error(
                    "invalid_grant",
                    "Code does not match this client, redirect or verifier",
                ));
            }
            tokens(&mut tx, t, &code.id, &code.scopes).await?
        }
        "refresh_token" => {
            let (link, agent_id, scopes) = store::by_refresh(&mut tx, t, &hash(&r.refresh_token))
                .await?
                .ok_or(oauth_error(
                    "invalid_grant",
                    "Refresh token unknown or revoked",
                ))?;
            if agent_id != agent.id {
                return Err(oauth_error(
                    "invalid_grant",
                    "Refresh token belongs to another client",
                ));
            }
            tokens(&mut tx, t, &link, &scopes).await?
        }
        _ => {
            return Err(oauth_error(
                "unsupported_grant_type",
                "Use authorization_code or refresh_token",
            ));
        }
    };
    tx.commit().await?;
    Ok(value)
}

/// RFC 7009 revocation by the agent: an access or refresh token ends its whole link. Unknown tokens are not an error.
pub async fn revoke_token(a: &State, t: &str, token: &str) -> Result<()> {
    if let Some(link) = store::by_token(&a.db, t, &hash(token)).await? {
        let mut tx = a.db.begin().await?;
        agent_context(&mut tx, &agent_link_limit(&link)).await?;
        store::revoke(&mut tx, t, &link, None).await?;
        tx.commit().await?;
    }
    Ok(())
}

/// The active link a presented access token names, or none.
pub async fn admit(a: &State, t: &str, token: &str) -> Result<Option<Grant>> {
    if !token.starts_with(ACCESS_PREFIX) || token.len() > 200 {
        return Ok(None);
    }
    require_linking(a, t).await?;
    let grant = store::grant(&a.db, t, &hash(token)).await?;
    if let Some(g) = &grant {
        store::touch(&a.db, t, &g.id).await?;
    }
    Ok(grant)
}

/// The shopper's links, and the purchases their agents made or wait to make.
pub async fn overview(a: &State, t: &str, customer: &str) -> Result<Value> {
    Ok(
        json!({"links":store::customer_links(&a.db,t,customer).await?,
        "purchases":store::customer_purchases(&a.db,t,customer).await?}),
    )
}

/// The shopper's new controls for a link at its revision.
#[derive(Deserialize, Default, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct ControlsChange {
    #[serde(deserialize_with = "lenient")]
    pub revision: i64,
    #[serde(deserialize_with = "lenient")]
    pub controls: Controls,
}

pub async fn save_controls(
    a: &State,
    t: &str,
    customer: &str,
    id: &str,
    c: &ControlsChange,
) -> Result<Value> {
    c.controls.check().map_err(bad)?;
    let mut tx = a.db.begin().await?;
    let revision = store::save_controls(&mut tx, t, id, customer, &c.controls, c.revision)
        .await?
        .ok_or(Error(
            StatusCode::CONFLICT,
            "Link changed or is no longer active".into(),
        ))?;
    tx.commit().await?;
    Ok(json!({"revision":revision}))
}

/// The shopper revokes a link: its tokens and session end at once.
pub async fn revoke(a: &State, t: &str, customer: &str, id: &str) -> Result<Value> {
    let mut tx = a.db.begin().await?;
    let revoked = store::revoke(&mut tx, t, id, Some(customer)).await?;
    tx.commit().await?;
    if !revoked {
        return Err(Error(StatusCode::NOT_FOUND, "Active link not found".into()));
    }
    Ok(json!({"revoked":true}))
}

/// The shopper deletes the agent profile: the link and its approval records are removed; placed orders stay in the order history.
pub async fn delete(a: &State, t: &str, customer: &str, id: &str) -> Result<Value> {
    let mut tx = a.db.begin().await?;
    let deleted = store::delete(&mut tx, t, id, customer).await?;
    tx.commit().await?;
    if !deleted {
        return Err(Error(StatusCode::NOT_FOUND, "Link not found".into()));
    }
    Ok(json!({"deleted":true}))
}

/// The shopper approves or declines a purchase their agent waits with.
pub async fn decide(a: &State, t: &str, customer: &str, id: &str, approve: bool) -> Result<Value> {
    if !store::decide(&a.db, t, id, customer, approve).await? {
        return Err(Error(
            StatusCode::CONFLICT,
            "Purchase no longer waits for approval".into(),
        ));
    }
    Ok(json!({"status":if approve {"approved"} else {"declined"}}))
}

/// What the spending gate says about a purchase under a link.
#[derive(Debug, PartialEq, Eq)]
pub enum Gate {
    /// Proceed; [`count`] judges it again and counts it in the transaction that places the order.
    Admit,
    /// The shopper must approve this cart revision first.
    Approval {
        id: String,
        reason: String,
    },
    Refuse(String),
}

/// What starts the refusal of [`count`] when the limits no longer admit a purchase the gate admitted.
pub const PASSED: &str = "link_limits_passed";

/// Holds an active link and answers its approval mode.
async fn hold(tx: &mut PgConnection, t: &str, link: &str) -> Result<String> {
    store::lock_active(tx, t, link).await?.ok_or(Error(
        StatusCode::UNAUTHORIZED,
        "agent_link_revoked: the shopper revoked this link".into(),
    ))
}

/// Judges a purchase under a link: what the shopper decided about this cart revision stands, otherwise the limits decide. Only a purchase that waits for the shopper is recorded.
pub async fn gate(a: &State, t: &str, link: &str, asked: Asked<'_>) -> Result<Gate> {
    let mut tx = a.db.begin().await?;
    let mode = hold(&mut tx, t, link).await?;
    let known = store::purchase_for_cart(&mut tx, t, link, asked.cart).await?;
    let gate = match known {
        Some(p) if p.stands(&asked, &mode) => match p.status.as_str() {
            "awaiting_approval" => Gate::Approval {
                id: p.id,
                reason: "link_approval_pending".into(),
            },
            "declined" => Gate::Refuse("link_purchase_declined".into()),
            _ => Gate::Admit,
        },
        // A decision about another amount says nothing about this one, and neither does an approval the shopper no longer gives.
        known => {
            if let Some(stale) = known {
                store::forget(&mut tx, t, &stale.id).await?;
            }
            let limit = store::limit(&mut tx, t, link).await?;
            match rules::decide(&mode, &limit, asked.amount_minor, asked.currency) {
                Verdict::Admit => Gate::Admit,
                Verdict::Refuse(reason) => Gate::Refuse(reason.into()),
                Verdict::Approval(reason) => {
                    let id = uid();
                    store::insert_purchase(
                        &mut tx,
                        t,
                        &id,
                        link,
                        &asked,
                        store::Purchased::Waits(reason),
                    )
                    .await?;
                    Gate::Approval {
                        id,
                        reason: reason.into(),
                    }
                }
            }
        }
    };
    tx.commit().await?;
    Ok(gate)
}

/// Counts a purchase against the limit of its link, in the transaction that places the order. A purchase the shopper approved may pass the limits; any other is judged again, because another one may have used them since the gate.
pub async fn count(
    tx: &mut PgConnection,
    t: &str,
    link: &str,
    order: &str,
    asked: Asked<'_>,
) -> Result<()> {
    let mode = hold(tx, t, link).await?;
    let limit = store::limit(tx, t, link).await?;
    let known = store::purchase_for_cart(tx, t, link, asked.cart).await?;
    let decided = known.as_ref().filter(|p| {
        p.stands(&asked, &mode) && matches!(p.status.as_str(), "approved" | "reserved")
    });
    if decided.is_none()
        && (known.as_ref().is_some_and(|p| p.stands(&asked, &mode))
            || rules::decide(&mode, &limit, asked.amount_minor, asked.currency) != Verdict::Admit)
    {
        return Err(conflict(&format!(
            "{PASSED}: the shopper's limits for this agent no longer admit this purchase"
        )));
    }
    let id = decided.map_or_else(uid, |p| p.id.clone());
    purchase_limits::count(
        tx,
        t,
        &limit.id,
        CountedPurchase {
            order,
            reference: &id,
            amount_minor: asked.amount_minor,
            unit: asked.currency,
            approved: decided.is_some(),
        },
    )
    .await?;
    if decided.is_some() {
        return store::place(tx, t, &id, order).await;
    }
    if let Some(stale) = known {
        store::forget(tx, t, &stale.id).await?;
    }
    store::insert_purchase(tx, t, &id, link, &asked, store::Purchased::Placed(order)).await
}

/// Gives back, once, what an ended order counted against any limit: its link's and, by the name of the order, every other.
pub async fn returned(tx: &mut PgConnection, t: &str, order: &str) -> Result<()> {
    let counted = store::counted(tx, t, order).await?;
    purchase_limits::give_back(tx, t, order, counted.as_slice()).await?;
    match &counted {
        Some((_, id)) => store::release(tx, t, id).await,
        None => Ok(()),
    }
}

/// The registered personal agents of a shop.
pub async fn agents(a: &State, t: &str) -> Result<Vec<Agent>> {
    store::agents(&a.db, t).await
}

/// A merchant's registration of a personal agent.
#[derive(Deserialize, Default, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct AgentInput {
    #[serde(deserialize_with = "lenient")]
    pub id: String,
    #[serde(deserialize_with = "lenient")]
    pub name: String,
    #[serde(deserialize_with = "lenient")]
    pub client_id: String,
    #[serde(deserialize_with = "lenient")]
    pub redirect_uris: Vec<String>,
    #[serde(deserialize_with = "lenient")]
    pub identity: Option<String>,
    pub active: Option<bool>,
    #[serde(deserialize_with = "lenient")]
    pub revision: i64,
}

/// Registers or revises a personal agent; redirect URIs must be exact HTTPS (or loopback) URLs and a bound identity names a scheme.
pub async fn save_agent(a: &State, t: &str, input: &AgentInput, actor: &str) -> Result<Value> {
    let id_ok = !input.id.is_empty()
        && input.id != "settings"
        && input.id.len() <= 64
        && input
            .id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    let name = input.name.trim();
    if !id_ok || name.is_empty() || name.chars().count() > 120 {
        return Err(bad(
            "Agent ID (letters, digits, - and _) and name are required",
        ));
    }
    if input.client_id.is_empty() || input.client_id.len() > 512 {
        return Err(bad("Client ID is required"));
    }
    if input.redirect_uris.is_empty()
        || input.redirect_uris.len() > 10
        || !input
            .redirect_uris
            .iter()
            .all(|u| rules::redirect_allowed(std::slice::from_ref(u), u))
    {
        return Err(bad("Redirect URIs must be exact HTTPS or loopback URLs"));
    }
    if let Some(identity) = &input.identity
        && !(identity.starts_with("visa_tap:") || identity.starts_with("web_bot_auth:"))
    {
        return Err(bad(
            "A bound identity starts with visa_tap: or web_bot_auth:",
        ));
    }
    let agent = Agent {
        id: input.id.clone(),
        name: name.to_string(),
        client_id: input.client_id.clone(),
        redirect_uris: json!(input.redirect_uris),
        identity: input.identity.clone().filter(|i| !i.is_empty()),
        active: input.active.unwrap_or(true),
        revision: input.revision,
    };
    let mut tx = a.db.begin().await?;
    let revision = store::save_agent(&mut tx, t, &agent, input.revision, actor)
        .await
        .map_err(|_| {
            Error(
                StatusCode::CONFLICT,
                "Client ID is registered for another agent".into(),
            )
        })?
        .ok_or(Error(
            StatusCode::CONFLICT,
            "Agent changed meanwhile".into(),
        ))?;
    tx.commit().await?;
    Ok(json!({"revision":revision}))
}

/// The merchant switches account linking for the shop; existing links stop working while it is off.
pub async fn save_linking(
    a: &State,
    t: &str,
    enabled: bool,
    expected: i64,
    actor: &str,
) -> Result<Value> {
    let mut tx = a.db.begin().await?;
    let revision = store::save_linking(&mut tx, t, enabled, expected, actor)
        .await?
        .ok_or(Error(
            StatusCode::CONFLICT,
            "Setting changed meanwhile".into(),
        ))?;
    tx.commit().await?;
    Ok(json!({"enabled":enabled,"revision":revision}))
}

/// Every link of the shop; the customer email only for a reader with PII permission.
pub async fn merchant_links(a: &State, t: &str, pii: bool) -> Result<Value> {
    let mut links = store::merchant_links(&a.db, t).await?;
    if !pii {
        for l in &mut links {
            l.customer_email = None;
        }
    }
    let (enabled, revision) = store::linking(&a.db, t).await?;
    Ok(json!({"linking":{"enabled":enabled,"revision":revision},
        "agents":store::agents(&a.db,t).await?,"links":links}))
}

/// The ID of a signed-in customer.
pub async fn customer_id(a: &State, t: &str, email: &str) -> Result<String> {
    store::customer_id(&a.db, t, email).await?.ok_or(Error(
        StatusCode::UNAUTHORIZED,
        "Customer login required".into(),
    ))
}

/// The email of a linked customer, for reads their granted scopes admit.
pub async fn customer_email(a: &State, t: &str, id: &str) -> Result<String> {
    store::customer_email(&a.db, t, id).await?.ok_or(Error(
        StatusCode::UNAUTHORIZED,
        "agent_link_revoked: the customer account is inactive".into(),
    ))
}
