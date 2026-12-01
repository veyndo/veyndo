//! Operator-only process route, SQL pool, replica, rate-limit and personal-agent gateway metrics as JSON or Prometheus text: route templates, pool usage, replica lag and totals, never tenants, IDs or customers.
use super::auth;
use crate::foundation::App;
use axum::Json;
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use veyndo_core::Result;
use veyndo_core::observability::{diagnostics, routes};
use veyndo_core::request_context::RequestContext;

/// `?format=prometheus` selects the text exposition; JSON is the default.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Format {
    format: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Metrics {
    /// The replica that answered; counters are per process and reset on restart.
    instance: String,
    #[serde(flatten)]
    snapshot: routes::Snapshot,
    rejection_log: RejectionLog,
    /// Primary and replica pool usage, replica lag and marked-read routing of this process.
    database: Option<veyndo_runtime::read_replica::DatabaseMetrics>,
    /// SQL pool acquire waits and sampled saturation of this process.
    pools: Vec<serde_json::Value>,
    /// The fleet connection budget formula and this process's numbers.
    connection_budget: serde_json::Value,
    /// Per-shop/per-client rate limiter counters of this process.
    rate_limits: serde_json::Value,
    /// Personal-agent gateway counters (signatures, key directories, links, OAuth, purchases) of this process.
    agent_gateway: serde_json::Value,
    /// Live HTTP replicas that share fleet-wide rate limits.
    http_replicas: u32,
    draining: bool,
    scope: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RejectionLog {
    suppressed_lines: u64,
}

pub(super) async fn metrics(
    State(a): State<App>,
    h: RequestContext,
    Query(f): Query<Format>,
) -> Result<Response> {
    auth::actor(&h)?;
    let snapshot = routes::global().snapshot();
    let pools = veyndo_runtime::pool_metrics::snapshot();
    if f.format.as_deref() == Some("prometheus") {
        let mut text = routes::prometheus(&snapshot);
        text.push_str(&format!(
            "# HELP veyndo_http_rejection_lines_suppressed_total Client-error log lines dropped by the rate limit.\n# TYPE veyndo_http_rejection_lines_suppressed_total counter\nveyndo_http_rejection_lines_suppressed_total {}\n",
            diagnostics::limiter().suppressed()
        ));
        text.push_str(&veyndo_runtime::read_replica::prometheus());
        text.push_str(&veyndo_runtime::pool_metrics::prometheus(&pools));
        text.push_str(&a.admission.rate.prometheus());
        text.push_str(&crate::agent_gateway::metrics::prometheus());
        text.push_str(&format!(
            "# HELP veyndo_http_replicas Live HTTP replicas sharing fleet-wide rate limits.\n# TYPE veyndo_http_replicas gauge\nveyndo_http_replicas {}\n",
            veyndo_core::store::capacity::http_replicas()
        ));
        return Ok((
            [(
                header::CONTENT_TYPE,
                "text/plain; version=0.0.4; charset=utf-8",
            )],
            text,
        )
            .into_response());
    }
    Ok(Json(Metrics {
        instance: std::env::var("HOSTNAME").unwrap_or_default(),
        snapshot,
        rejection_log: RejectionLog {
            suppressed_lines: diagnostics::limiter().suppressed(),
        },
        database: veyndo_runtime::read_replica::metrics(),
        pools: pools.iter().map(|p| p.json()).collect(),
        connection_budget: veyndo_core::store::capacity::budget_snapshot(),
        rate_limits: a.admission.rate.snapshot(),
        agent_gateway: crate::agent_gateway::metrics::snapshot(),
        http_replicas: veyndo_core::store::capacity::http_replicas(),
        draining: veyndo_core::store::capacity::draining(),
        scope: "this process since start; route templates only; latency is time to response headers; bytes are written body bytes after compression; dbTransactions counts scoped transactions begun in the request task (a lower bound)",
    })
    .into_response())
}
