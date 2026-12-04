//! Operator view of the slowest normalized SQL statements of the commerce database from `pg_stat_statements`, read-only, without parameter values; reports which part is missing when the extension does not collect.
use super::auth;
use crate::foundation::App;
use axum::Json;
use axum::extract::{Query, State};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Result, bad};

/// `order=mean` (default `total`) and `limit` up to 50.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Options {
    order: Option<String>,
    limit: Option<i64>,
}

// The view exists only where the extension is installed, so these statements are not checked at
// build time; `availability` decides first whether they may run.
const BY_TOTAL: &str = "SELECT queryid::text AS id,calls,total_exec_time AS total_ms,mean_exec_time AS mean_ms,max_exec_time AS max_ms,rows,shared_blks_read AS blocks_read,left(regexp_replace(query,'\\s+',' ','g'),400) AS statement FROM pg_stat_statements WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database()) AND query !~* '^\\s*(begin|commit|rollback|set|reset|savepoint|release|show)\\M' ORDER BY total_exec_time DESC LIMIT $1";
const BY_MEAN: &str = "SELECT queryid::text AS id,calls,total_exec_time AS total_ms,mean_exec_time AS mean_ms,max_exec_time AS max_ms,rows,shared_blks_read AS blocks_read,left(regexp_replace(query,'\\s+',' ','g'),400) AS statement FROM pg_stat_statements WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database()) AND calls>=5 AND query !~* '^\\s*(begin|commit|rollback|set|reset|savepoint|release|show)\\M' ORDER BY mean_exec_time DESC LIMIT $1";
const SINCE: &str = "SELECT stats_reset::text FROM pg_stat_statements_info";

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
    let state = sqlx::query!(
        r#"SELECT EXISTS(SELECT 1 FROM pg_extension WHERE extname='pg_stat_statements') AS "installed!",
           EXISTS(SELECT 1 FROM pg_available_extensions WHERE name='pg_stat_statements') AS "available!",
           current_setting('shared_preload_libraries') LIKE '%pg_stat_statements%' AS "preloaded!""#
    )
    .fetch_one(&a.db)
    .await?;
    let availability = json!({"installed":state.installed,"available":state.available,"preloaded":state.preloaded});
    if !(state.installed && state.preloaded) {
        return Ok(Json(json!({
            "collecting": false,
            "availability": availability,
            "statements": [],
            "guide": "docs/observability.md#enabling-pg_stat_statements-and-the-slow-query-log"
        })));
    }
    let mut tx = a.db.begin_read_snapshot().await?;
    let rows = sqlx::query(if order == "mean" { BY_MEAN } else { BY_TOTAL })
        .bind(limit)
        .fetch_all(&mut *tx)
        .await?;
    let since: Option<String> = sqlx::query_scalar(SINCE)
        .fetch_optional(&mut *tx)
        .await
        .ok()
        .flatten();
    tx.commit().await?;
    let statements: Vec<Value> = rows
        .iter()
        .map(|r| {
            let statement: Option<String> = r.try_get("statement").ok();
            json!({
                "id": r.try_get::<Option<String>, _>("id").ok().flatten(),
                "calls": r.try_get::<i64, _>("calls").unwrap_or(0),
                "totalMs": r.try_get::<f64, _>("total_ms").unwrap_or(0.0),
                "meanMs": r.try_get::<f64, _>("mean_ms").unwrap_or(0.0),
                "maxMs": r.try_get::<f64, _>("max_ms").unwrap_or(0.0),
                "rows": r.try_get::<i64, _>("rows").unwrap_or(0),
                "blocksRead": r.try_get::<i64, _>("blocks_read").unwrap_or(0),
                // Without pg_read_all_stats the server hides other roles' text.
                "statement": statement,
            })
        })
        .collect();
    Ok(Json(json!({
        "collecting": true,
        "availability": availability,
        "order": order,
        "since": since,
        "statements": statements,
        "scope": "normalized statements of this database ($1, $2 … instead of values); transaction control and SET excluded; text of other roles shows <insufficient privilege> without pg_read_all_stats"
    })))
}
