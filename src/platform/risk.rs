//! Operator view of the fraud and risk layer across all shops: decisions of the last 24 hours, the review backlog and its oldest age, payments the risk gate still holds, failed risk sources and risk jobs that need attention (JSON or Prometheus text).
use super::auth;
use crate::foundation::App;
use axum::Json;
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;
use veyndo_core::Result;
use veyndo_core::request_context::RequestContext;
use veyndo_payments::types::risk::Health;

/// `?format=prometheus` selects the text exposition.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Options {
    format: Option<String>,
}

/// The Prometheus exposition of the risk health.
fn prometheus(h: &Health) -> String {
    let mut text = String::new();
    let mut gauge = |name: &str, help: &str, lines: &[(&str, String)]| {
        text.push_str(&format!("# HELP {name} {help}\n# TYPE {name} gauge\n"));
        for (labels, value) in lines {
            text.push_str(&format!("{name}{labels} {value}\n"));
        }
    };
    gauge(
        "veyndo_risk_decisions_24h",
        "Risk decisions stored in the last 24 hours, by decision.",
        &[
            ("{decision=\"approve\"}", h.approved_24h.to_string()),
            ("{decision=\"review\"}", h.reviewed_24h.to_string()),
            ("{decision=\"decline\"}", h.declined_24h.to_string()),
        ],
    );
    gauge(
        "veyndo_risk_open_reviews",
        "Assessments waiting for a merchant review.",
        &[("", h.open_reviews.to_string())],
    );
    gauge(
        "veyndo_risk_oldest_open_review_seconds",
        "Age of the oldest open review; 0 when none.",
        &[(
            "",
            format!("{:.3}", h.oldest_open_review_seconds.unwrap_or(0.0)),
        )],
    );
    gauge(
        "veyndo_risk_held_pending",
        "Payments whose capture or authorization the gate holds without a decision yet.",
        &[("", h.held_pending.to_string())],
    );
    gauge(
        "veyndo_risk_oldest_held_pending_seconds",
        "Age of the oldest payment the gate holds without a decision; 0 when none.",
        &[(
            "",
            format!("{:.3}", h.oldest_held_pending_seconds.unwrap_or(0.0)),
        )],
    );
    gauge(
        "veyndo_risk_failed_sources_24h",
        "Decisions of the last 24 hours in which at least one risk source failed.",
        &[("", h.failed_sources_24h.to_string())],
    );
    gauge(
        "veyndo_risk_jobs",
        "Risk payment jobs (assess, feedback, claim) by state.",
        &[
            ("{state=\"queued\"}", h.jobs_queued.to_string()),
            ("{state=\"uncertain\"}", h.jobs_uncertain.to_string()),
            ("{state=\"failed\"}", h.jobs_failed.to_string()),
        ],
    );
    text
}

pub(super) async fn snapshot(
    State(a): State<App>,
    h: RequestContext,
    Query(o): Query<Options>,
) -> Result<Response> {
    auth::actor(&h)?;
    let health = veyndo_payments::service::risk::health(&a).await?;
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
    Ok(Json(json!({
        "generatedAt": chrono::Utc::now().to_rfc3339(),
        "risk": health,
        "scope": "all shops; counts only, never order, customer or provider payloads"
    }))
    .into_response())
}

#[cfg(test)]
mod tests {
    use super::prometheus;
    use veyndo_payments::types::risk::Health;

    #[test]
    fn exposition_names_every_gauge_with_its_labels() {
        let text = prometheus(&Health {
            approved_24h: 3,
            open_reviews: 2,
            oldest_open_review_seconds: Some(61.5),
            jobs_uncertain: 1,
            ..Health::default()
        });
        for line in [
            "veyndo_risk_decisions_24h{decision=\"approve\"} 3",
            "veyndo_risk_open_reviews 2",
            "veyndo_risk_oldest_open_review_seconds 61.500",
            "veyndo_risk_oldest_held_pending_seconds 0.000",
            "veyndo_risk_jobs{state=\"uncertain\"} 1",
        ] {
            assert!(text.lines().any(|l| l == line), "{line}");
        }
    }
}
