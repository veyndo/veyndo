//! Operator-only process route metrics as JSON or Prometheus text: route templates and totals, never tenants, IDs or customers.
use super::auth;
use axum::Json;
use axum::extract::Query;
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
    scope: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RejectionLog {
    suppressed_lines: u64,
}

pub(super) async fn metrics(h: RequestContext, Query(f): Query<Format>) -> Result<Response> {
    auth::actor(&h)?;
    let snapshot = routes::global().snapshot();
    if f.format.as_deref() == Some("prometheus") {
        let mut text = routes::prometheus(&snapshot);
        text.push_str(&format!(
            "# HELP veyndo_http_rejection_lines_suppressed_total Client-error log lines dropped by the rate limit.\n# TYPE veyndo_http_rejection_lines_suppressed_total counter\nveyndo_http_rejection_lines_suppressed_total {}\n",
            diagnostics::limiter().suppressed()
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
        scope: "this process since start; route templates only; latency is time to response headers; bytes are written body bytes after compression; dbTransactions counts scoped transactions begun in the request task (a lower bound)",
    })
    .into_response())
}
