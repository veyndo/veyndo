//! Operator view of product feed syndication across all shops: feeds per shopping surface, failing and retrying feeds, failed runs and the age of the oldest pending publication, plus the queue of product changes not yet applied (JSON or Prometheus text). No shop IDs, items or credentials are listed.
use super::auth;
use crate::foundation::App;
use axum::Json;
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::Value;
use veyndo_core::Result;
use veyndo_core::request_context::RequestContext;

/// `?format=prometheus` selects the text exposition.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Options {
    format: Option<String>,
}

fn number(v: &Value) -> String {
    v.as_f64().map_or("0".into(), |n| format!("{n}"))
}

/// The Prometheus exposition of the feed health.
fn prometheus(health: &Value) -> String {
    let empty = vec![];
    let surfaces = health
        .get("surfaces")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let mut text = String::new();
    for (name, field, help) in [
        (
            "veyndo_feeds_total",
            "feeds",
            "Product feeds per shopping surface.",
        ),
        ("veyndo_feeds_enabled", "enabled", "Enabled product feeds."),
        (
            "veyndo_feeds_building",
            "building",
            "Feeds rebuilding their items after a configuration change.",
        ),
        (
            "veyndo_feeds_failing",
            "failing",
            "Enabled feeds whose last surface call failed.",
        ),
        (
            "veyndo_feeds_waiting_retry",
            "waitingRetry",
            "Feeds waiting before the next surface call.",
        ),
        (
            "veyndo_feeds_failed_runs_24h",
            "failedRuns24h",
            "Failed publication and diagnostics runs in the last 24 hours.",
        ),
        (
            "veyndo_feeds_oldest_delta_seconds",
            "oldestDeltaSeconds",
            "Age of the oldest publication among enabled push feeds.",
        ),
    ] {
        text.push_str(&format!("# HELP {name} {help}\n# TYPE {name} gauge\n"));
        for s in surfaces {
            let surface = s.get("surface").and_then(Value::as_str).unwrap_or("");
            text.push_str(&format!(
                "{name}{{surface=\"{surface}\"}} {}\n",
                number(s.get(field).unwrap_or(&Value::Null))
            ));
        }
    }
    let changes = health.get("changes").cloned().unwrap_or_default();
    text.push_str(&format!(
        "# HELP veyndo_feed_changes_pending Product changes not yet applied to feeds.\n# TYPE veyndo_feed_changes_pending gauge\nveyndo_feed_changes_pending {}\n",
        number(changes.get("pending").unwrap_or(&Value::Null))
    ));
    text.push_str(&format!(
        "# HELP veyndo_feed_changes_oldest_seconds Age of the oldest product change not yet applied to feeds.\n# TYPE veyndo_feed_changes_oldest_seconds gauge\nveyndo_feed_changes_oldest_seconds {}\n",
        number(changes.get("oldestSeconds").unwrap_or(&Value::Null))
    ));
    text
}

pub(super) async fn snapshot(
    State(a): State<App>,
    h: RequestContext,
    Query(o): Query<Options>,
) -> Result<Response> {
    auth::actor(&h)?;
    let health = veyndo_catalog::service::feeds::health(&a).await?;
    if o.format.as_deref() == Some("prometheus") {
        return Ok((
            [(
                header::CONTENT_TYPE,
                "text/plain; version=0.0.4; charset=utf-8",
            )],
            prometheus(&health),
        )
            .into_response());
    }
    Ok(Json(health).into_response())
}
