//! The operator's own session and the control-plane audit trail.
use crate::http::operator::actor;
use crate::store::operator_control;
use axum::Json;
use axum::extract::{Query, State};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::{RequestContext, Result, bad};

/// Actions whose recorded details the trail shows: operator controls without personal data.
/// Shop creation and AI settings keep their details in the database only.
const DETAILED: &[&str] = &[
    "shop.status_changed",
    "shop.quota_changed",
    "shop.rate_limits_changed",
    "cache.purged",
    "outbox.replayed",
    "outbox.replayed_shop",
];

/// The filters of an audit read.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Filter {
    shop: Option<String>,
    action: Option<String>,
    before: Option<i64>,
    limit: Option<i64>,
}

/// Who the operator is and what the control plane lets them do.
pub async fn session(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
) -> Result<Json<Value>> {
    let actor = actor(&h)?;
    let row = operator_control::account(&a, actor).await?;
    Ok(Json(
        json!({"user":{"id":row.id,"name":row.name,"email":row.email},"scope":"platform","canCreateShops":true}),
    ))
}
/// Control-plane actions, newest first: the latest hundred, or a filtered page (`shop`, `action`
/// or an action prefix such as `cache.`, `before` an ID, `limit` up to 200).
pub async fn audit(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Query(f): Query<Filter>,
) -> Result<Json<Value>> {
    actor(&h)?;
    if f.shop.as_deref().is_some_and(|s| s.len() > 64)
        || f.action.as_deref().is_some_and(|s| s.len() > 64)
        || !(1..=200).contains(&f.limit.unwrap_or(100))
    {
        return Err(bad("Invalid audit filter"));
    }
    let limit = f.limit.unwrap_or(100);
    let rows = operator_control::audit_trail(
        &a,
        &operator_control::AuditFilter {
            tenant: f.shop.as_deref().filter(|s| !s.is_empty()),
            action: f.action.as_deref().filter(|s| !s.is_empty()),
            before: f.before,
            limit: limit + 1,
        },
    )
    .await?;
    let more = rows.len() as i64 > limit;
    let rows = &rows[..rows.len().min(limit as usize)];
    Ok(Json(
        json!({"elements":rows.iter().map(|r| json!({"id":r.id,"actor":r.actor,"actorName":r.actor_name,"action":r.action,"shop":r.tenant,"time":r.time,"details":DETAILED.contains(&r.action.as_str()).then_some(&r.data)})).collect::<Vec<_>>(),"nextBefore":if more {rows.last().map(|r|r.id)} else {None}}),
    ))
}
