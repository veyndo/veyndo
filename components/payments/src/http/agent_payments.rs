//! Merchant HTTP of agent payments: the policy rows, the agent keys the shop recognises (TAP agents, AP2 issuers), recent agent purchases with their credential and mandate evidence, and the approvals agents wait for. Reads need `payments.read`, changes `payments.manage`; the server registers the rights.
use crate::service::agent_payments::policy_of;
use crate::store::agent_payments as store;
use crate::types::agent_payments::PolicyRow;
use axum::Json;
use axum::extract::{Path, State as Shared};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::shop_scope::header;
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict};
use veyndo_identity::domain::jwk::Jwk;
use veyndo_identity::{merchant, permit};

const SCHEMES: &[&str] = &["visa_tap", "web_bot_auth", "ap2_platform"];

fn actor(h: &RequestContext) -> String {
    header(h, "x-rac-user").unwrap_or("merchant").to_string()
}

/// Everything the Studio area shows in one read.
pub async fn overview(Shared(a): Shared<State>, h: RequestContext) -> Result<Json<Value>> {
    permit(&h, "payments.read")?;
    let t = merchant(&h)?;
    let policies: Vec<_> = store::policies(&a.db, &t)
        .await?
        .into_iter()
        .map(policy_of)
        .collect();
    let agents = veyndo_identity::store::agent_identities::list(&a.db, &t).await?;
    let payments = store::recent(&a.db, &t, 50).await?;
    let approvals = store::approvals(&a.db, &t).await?;
    let methods = crate::store::provider_registry::credential_methods(&a, &t, "default").await?;
    Ok(Json(json!({
        "policies": policies,
        "agents": agents,
        "payments": payments,
        "approvals": approvals,
        "credentialMethods": methods,
    })))
}

/// A policy write.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PolicyInput {
    revision: i64,
    allowed: bool,
    max_order_minor: Option<i64>,
    max_day_minor: Option<i64>,
    mandate_required: bool,
    approval_threshold_minor: Option<i64>,
    #[serde(default)]
    blocked_categories: Vec<String>,
}

fn valid_agent(agent: &str) -> bool {
    !agent.is_empty()
        && agent.len() <= 220
        && agent
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"*:_-.@".contains(&b))
}

pub async fn save_policy(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(agent): Path<String>,
    Json(p): Json<PolicyInput>,
) -> Result<Json<Value>> {
    permit(&h, "payments.manage")?;
    let t = merchant(&h)?;
    if !valid_agent(&agent)
        || [
            p.max_order_minor,
            p.max_day_minor,
            p.approval_threshold_minor,
        ]
        .iter()
        .any(|v| v.is_some_and(|v| v < 0))
        || p.blocked_categories.len() > 200
        || p.blocked_categories
            .iter()
            .any(|c| c.is_empty() || c.len() > 120)
    {
        return Err(bad("Invalid agent payment policy"));
    }
    let row = PolicyRow {
        agent: agent.clone(),
        allowed: p.allowed,
        max_order_minor: p.max_order_minor,
        max_day_minor: p.max_day_minor,
        mandate_required: p.mandate_required,
        approval_threshold_minor: p.approval_threshold_minor,
        blocked_categories: json!(p.blocked_categories),
        revision: p.revision,
    };
    let mut tx = a.db.begin().await?;
    let revision = store::save_policy(&mut tx, &t, &row, &actor(&h))
        .await?
        .ok_or(conflict(
            "Agent payment policy changed; reload before editing",
        ))?;
    tx.commit().await?;
    Ok(Json(json!({"agent":agent,"revision":revision})))
}

/// The revision a delete expects.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeleteInput {
    revision: i64,
}

pub async fn delete_policy(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(agent): Path<String>,
    Json(d): Json<DeleteInput>,
) -> Result<Json<Value>> {
    permit(&h, "payments.manage")?;
    let t = merchant(&h)?;
    let mut tx = a.db.begin().await?;
    if !store::delete_policy(&mut tx, &t, &agent, d.revision).await? {
        return Err(conflict(
            "Agent payment policy changed; reload before editing",
        ));
    }
    tx.commit().await?;
    Ok(Json(json!({"deleted":agent})))
}

/// An agent key registration.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentInput {
    scheme: String,
    key_id: String,
    name: String,
    jwk: Value,
    active: bool,
    revision: i64,
}

pub async fn save_agent(
    Shared(a): Shared<State>,
    h: RequestContext,
    Json(k): Json<AgentInput>,
) -> Result<Json<Value>> {
    permit(&h, "payments.manage")?;
    let t = merchant(&h)?;
    let jwk: Jwk = serde_json::from_value(k.jwk.clone()).map_err(|_| bad("Invalid public key"))?;
    if !SCHEMES.contains(&k.scheme.as_str())
        || k.key_id.is_empty()
        || k.key_id.len() > 200
        || k.name.trim().is_empty()
        || k.name.len() > 120
        || !jwk.usable()
        || ["d", "p", "q", "dp", "dq", "qi", "k"]
            .iter()
            .any(|private| k.jwk.get(*private).is_some())
    {
        return Err(bad(
            "Invalid agent key: a public Ed25519, P-256 or RSA JWK is required",
        ));
    }
    let public = json!(Jwk {
        kid: k.key_id.clone(),
        ..jwk
    });
    let mut tx = a.db.begin().await?;
    let revision = veyndo_identity::store::agent_identities::save(
        &mut tx,
        &t,
        (&k.scheme, &k.key_id),
        (k.name.trim(), &public, k.active),
        k.revision,
        &actor(&h),
    )
    .await?
    .ok_or(conflict("Agent key changed; reload before editing"))?;
    tx.commit().await?;
    Ok(Json(
        json!({"scheme":k.scheme,"keyId":k.key_id,"revision":revision}),
    ))
}

/// A merchant's decision on an approval.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionInput {
    approve: bool,
}

pub async fn decide(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(d): Json<DecisionInput>,
) -> Result<Json<Value>> {
    permit(&h, "payments.manage")?;
    let t = merchant(&h)?;
    let mut tx = a.db.begin().await?;
    if !store::decide_approval(&mut tx, &t, &id, d.approve, &actor(&h)).await? {
        return Err(Error(
            StatusCode::CONFLICT,
            "Approval is no longer pending".into(),
        ));
    }
    tx.commit().await?;
    Ok(Json(
        json!({"id":id,"state":if d.approve {"approved"} else {"denied"}}),
    ))
}
