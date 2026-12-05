//! Operator view of the slowest normalized SQL statements of the commerce database from `pg_stat_statements`, read-only, without parameter values; reports which part is missing when the extension does not collect.
use super::auth;
use crate::foundation::App;
use crate::store::statements;
use axum::Json;
use axum::extract::{Query, State};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Result, bad};

/// `order=mean` (default `total`) and `limit` up to 50.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Options {
    order: Option<String>,
    limit: Option<i64>,
}

pub(super) async fn snapshot(
    State(a): State<App>,
    h: RequestContext,
    Query(o): Query<Options>,
) -> Result<Json<Value>> {
    auth::actor(&h)?;
    let limit = o.limit.unwrap_or(20);
    let order = o.order.as_deref().unwrap_or("total");
    if !(1..=50).contains(&limit) || !["total", "mean"].contains(&order) {
        return Err(bad("order must be total or mean, limit 1..50"));
    }
    let state = statements::availability(&a.db).await?;
    let availability = json!({"installed":state.installed,"available":state.available,"preloaded":state.preloaded});
    if !(state.installed && state.preloaded) {
        return Ok(Json(json!({
            "collecting": false,
            "availability": availability,
            "statements": [],
            "guide": "docs/observability.md#enabling-pg_stat_statements-and-the-slow-query-log"
        })));
    }
    let (statements, since) = statements::slowest(&a.db, order == "mean", limit).await?;
    Ok(Json(json!({
        "collecting": true,
        "availability": availability,
        "order": order,
        "since": since,
        "statements": statements,
        "scope": "normalized statements of this database ($1, $2 … instead of values); transaction control and SET excluded; text of other roles shows <insufficient privilege> without pg_read_all_stats"
    })))
}
