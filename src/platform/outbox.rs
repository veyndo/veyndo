//! Operator view of the background event pipeline across all shops: the backlog and oldest age of every outbox subscriber lane (JSON or Prometheus text), the quarantined events, and the audited replay of one of them.
use super::auth;
use crate::foundation::App;
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;
use veyndo_core::request_context::RequestContext;
use veyndo_core::store::outbox_control::{BACKLOG_CAP, backlog, quarantined, release};
use veyndo_core::{Error, Result, StatusCode, bad};

/// `?format=prometheus` selects the text exposition; `limit` bounds the quarantine list.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Options {
    format: Option<String>,
    limit: Option<i64>,
}

/// The Prometheus exposition of the lane backlog.
fn prometheus(lanes: &[veyndo_core::store::outbox_control::Lane], held: i64) -> String {
    let mut text = String::new();
    let mut family =
        |name: &str,
         help: &str,
         value: &dyn Fn(&veyndo_core::store::outbox_control::Lane) -> String| {
            text.push_str(&format!("# HELP {name} {help}\n# TYPE {name} gauge\n"));
            for lane in lanes {
                text.push_str(&format!(
                    "{name}{{subscriber=\"{}\"}} {}\n",
                    lane.subscriber,
                    value(lane)
                ));
            }
        };
    family(
        "veyndo_outbox_pending_events",
        "Undelivered events the subscriber lane has not acknowledged (capped).",
        &|l| l.pending.to_string(),
    );
    family(
        "veyndo_outbox_oldest_pending_seconds",
        "Age of the oldest event the subscriber lane has not acknowledged; 0 when empty.",
        &|l| format!("{:.3}", l.oldest_pending_seconds.unwrap_or(0.0)),
    );
    family(
        "veyndo_outbox_retrying_events",
        "Failed events of the lane waiting for their backoff.",
        &|l| l.retrying.to_string(),
    );
    family(
        "veyndo_outbox_quarantined_events",
        "Events the lane quarantined after its last attempt; replay is explicit.",
        &|l| l.quarantined.to_string(),
    );
    text.push_str(&format!(
        "# HELP veyndo_outbox_held_events Events held for an explicit dispatch retry (capped).\n# TYPE veyndo_outbox_held_events gauge\nveyndo_outbox_held_events {held}\n"
    ));
    text
}

pub(super) async fn snapshot(
    State(a): State<App>,
    h: RequestContext,
    Query(o): Query<Options>,
) -> Result<Response> {
    auth::actor(&h)?;
    let (lanes, held) = backlog(&a).await?;
    if o.format.as_deref() == Some("prometheus") {
        return Ok((
            [(
                header::CONTENT_TYPE,
                "text/plain; version=0.0.4; charset=utf-8",
            )],
            prometheus(&lanes, held),
        )
            .into_response());
    }
    let events = quarantined(&a, None, o.limit.unwrap_or(50)).await?;
    Ok(Json(json!({
        "generatedAt": chrono::Utc::now().to_rfc3339(),
        "lanes": lanes,
        "held": held,
        "quarantined": events,
        "scope": format!("all shops; counts stop at {BACKLOG_CAP}; payloads are never listed; replay retries one quarantined event of one shop")
    }))
    .into_response())
}

/// Replays one quarantined event of one shop and records the operator action.
pub(super) async fn replay(
    State(a): State<App>,
    h: RequestContext,
    Path((tenant, id)): Path<(String, i64)>,
) -> Result<Json<serde_json::Value>> {
    let actor = auth::actor(&h)?.to_string();
    if id <= 0 {
        return Err(bad("Positive event ID required"));
    }
    if !release(&a, &tenant, id).await? {
        return Err(Error(
            StatusCode::NOT_FOUND,
            "Quarantined event not found in this shop".into(),
        ));
    }
    let mut tx = a.db.begin().await?;
    veyndo_shop::store::operator_control::audit(
        &mut tx,
        &actor,
        "outbox.replayed",
        &tenant,
        &json!({ "eventId": id }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        json!({ "tenant": tenant, "eventId": id, "queued": true }),
    ))
}

#[cfg(test)]
mod tests {
    use super::prometheus;
    use veyndo_core::store::outbox_control::Lane;

    #[test]
    fn exposition_names_every_lane_and_the_held_events() {
        let lanes = vec![Lane {
            subscriber: "apps".into(),
            pending: 3,
            oldest_pending_seconds: Some(1.5),
            retrying: 1,
            quarantined: 2,
        }];
        let text = prometheus(&lanes, 4);
        assert!(text.contains("veyndo_outbox_pending_events{subscriber=\"apps\"} 3\n"));
        assert!(text.contains("veyndo_outbox_oldest_pending_seconds{subscriber=\"apps\"} 1.500\n"));
        assert!(text.contains("veyndo_outbox_quarantined_events{subscriber=\"apps\"} 2\n"));
        assert!(text.contains("veyndo_outbox_held_events 4\n"));
    }
}
