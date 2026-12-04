//! Operator-only per-shop request rate plan and overrides for the Store API, Admin API and MCP, with an optional override expiry (incident throttles), optimistic revisions and durable audit.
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
    let (plan_name, overrides, revision, inherited, expires_at, saved) = match stored {
        Some(s) => (
            s.plan,
            s.overrides,
            s.revision,
            false,
            s.expires_at,
            s.saved_overrides,
        ),
        None => (
            limiter.default_plan().to_owned(),
            json!({}),
            1,
            true,
            None,
            json!({}),
        ),
    };
    let expired = expires_at.is_some() && saved != overrides;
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
        "savedOverrides": saved,
        "overridesExpireAt": expires_at,
        "overridesExpired": expired,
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
    /// RFC 3339 time after which the overrides stop applying; absent keeps them.
    #[serde(deserialize_with = "lenient")]
    overrides_expire_at: Option<String>,
    /// Why the plan changed; recorded in the audit trail.
    #[serde(deserialize_with = "lenient")]
    reason: Option<String>,
}

/// A future expiry at most 90 days ahead, normalized to UTC.
fn expiry(text: Option<&str>, now: chrono::DateTime<chrono::Utc>) -> Result<Option<String>> {
    let Some(text) = text.map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    let at = chrono::DateTime::parse_from_rfc3339(text)
        .map_err(|_| bad("overridesExpireAt must be an RFC 3339 time"))?
        .with_timezone(&chrono::Utc);
    if at <= now || at > now + chrono::Duration::days(90) {
        return Err(bad("overridesExpireAt must lie in the next 90 days"));
    }
    Ok(Some(at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)))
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
    let expires_at = expiry(input.overrides_expire_at.as_deref(), chrono::Utc::now())?;
    let reason = input
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|r| r.len() <= 500)
        .unwrap_or_default()
        .to_owned();
    let mut tx = a.db.begin().await?;
    // The tenant row serializes the first insert and every update without a missing-row race.
    veyndo_core::store::tenants::lock_if_exists(&mut *tx, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Shop not found".into()))?;
    let current = rate_limits::revision(&mut tx, &id).await?.unwrap_or(1);
    if current != revision {
        return Err(conflict("Rate limit revision changed"));
    }
    rate_limits::upsert(&mut tx, &id, &plan_name, &overrides, expires_at.as_deref()).await?;
    operator_control::audit(
        &mut tx,
        actor,
        "shop.rate_limits_changed",
        &id,
        &json!({"plan":plan_name,"overrides":overrides,"overridesExpireAt":expires_at,"reason":reason,"revision":revision+1}),
    )
    .await?;
    tx.commit().await?;
    a.admission
        .rate
        .remember(&id, resolve(&plan_name, &overrides));
    get(State(a), h, Path(id)).await
}

#[cfg(test)]
mod tests {
    use super::expiry;
    use chrono::TimeZone;

    #[test]
    fn expiries_must_lie_in_the_next_ninety_days() {
        let now = chrono::Utc.with_ymd_and_hms(2026, 12, 4, 12, 0, 0).unwrap();
        assert_eq!(expiry(None, now).unwrap(), None);
        assert_eq!(expiry(Some(" "), now).unwrap(), None);
        assert_eq!(
            expiry(Some("2026-12-04T14:00:00+01:00"), now)
                .unwrap()
                .as_deref(),
            Some("2026-12-04T13:00:00Z")
        );
        assert!(expiry(Some("2026-12-04T11:59:59Z"), now).is_err());
        assert!(expiry(Some("2027-03-05T12:00:01Z"), now).is_err());
        assert!(expiry(Some("tomorrow"), now).is_err());
    }
}
