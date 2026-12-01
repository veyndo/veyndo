//! Operator-only per-shop request rate plan and overrides for the Store API, Admin API and MCP, with optimistic revisions and durable audit.
use super::operator::actor;
use crate::store::operator_control;
use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::rate_limit::{PLANS, plan, resolve, rules_json, validate_overrides};
use veyndo_core::store::rate_limits;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, conflict, validate_tenant};

/// The plan, overrides, effective limits and revision of a shop.
pub async fn get(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    actor(&h)?;
    validate_tenant(&id)?;
    if !veyndo_core::store::tenants::exists(&a.db, &id).await? {
        return Err(Error(StatusCode::NOT_FOUND, "Shop not found".into()));
    }
    let stored = rate_limits::read(&a.db, &id).await?;
    let limiter = &a.admission.rate;
    let (plan_name, overrides, revision, inherited) = match stored {
        Some(s) => (s.plan, s.overrides, s.revision, false),
        None => (limiter.default_plan().to_owned(), json!({}), 1, true),
    };
    let effective = resolve(&plan_name, &overrides);
    let plans: serde_json::Map<String, Value> = PLANS
        .iter()
        .map(|p| ((*p).to_owned(), rules_json(&plan(p).expect("listed plan"))))
        .collect();
    Ok(Json(json!({
        "tenant": id,
        "plan": plan_name,
        "inheritsDefaultPlan": inherited,
        "overrides": overrides,
        "effective": rules_json(&effective),
        "revision": revision,
        "plans": plans,
        "mode": limiter.mode().name(),
        "unit": "requests per second, fleet-wide; burst in requests",
        "scope": "token buckets per shop and per client (API key, app, user or public address); each HTTP replica enforces limit / live replicas; changes reach other replicas within 30 s",
    })))
}

/// The JSON fields `save` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SaveInput {
    #[serde(deserialize_with = "lenient")]
    plan: Option<String>,
    overrides: Option<Value>,
    #[serde(deserialize_with = "lenient")]
    revision: Option<u64>,
}

/// Changes the plan and overrides at the expected revision and records the change in the audit trail.
pub async fn save(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let input: SaveInput = view(&v);
    let actor = actor(&h)?;
    validate_tenant(&id)?;
    let plan_name = input
        .plan
        .filter(|p| plan(p).is_some())
        .ok_or(bad("plan must be starter, standard, growth or enterprise"))?;
    let overrides = validate_overrides(&input.overrides.unwrap_or_else(|| json!({})))
        .map_err(|e| Error(StatusCode::BAD_REQUEST, e))?;
    let revision = input.revision.ok_or(bad("Revision required"))? as i64;
    let mut tx = a.db.begin().await?;
    // The tenant row serializes the first insert and every update without a missing-row race.
    veyndo_core::store::tenants::lock_if_exists(&mut *tx, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Shop not found".into()))?;
    let current = rate_limits::revision(&mut tx, &id).await?.unwrap_or(1);
    if current != revision {
        return Err(conflict("Rate limit revision changed"));
    }
    rate_limits::upsert(&mut tx, &id, &plan_name, &overrides).await?;
    operator_control::audit(
        &mut tx,
        actor,
        "shop.rate_limits_changed",
        &id,
        &json!({"plan":plan_name,"overrides":overrides,"revision":revision+1}),
    )
    .await?;
    tx.commit().await?;
    a.admission
        .rate
        .remember(&id, resolve(&plan_name, &overrides));
    get(State(a), h, Path(id)).await
}
