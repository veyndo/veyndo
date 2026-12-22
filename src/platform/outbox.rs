//! Operator view of the background event pipeline across all shops: the backlog and oldest age of every outbox subscriber lane (JSON or Prometheus text), the quarantined events, the worker backlogs of imports, flows, app deliveries, billing periods and overdue marks, and the audited replay of one quarantined event or of a shop's quarantine.
use super::auth;
use crate::foundation::App;
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;
use veyndo_core::document::{lenient, view};
use veyndo_core::request_context::RequestContext;
use veyndo_core::store::outbox_control::{BACKLOG_CAP, backlog, quarantined, release};
use veyndo_core::{Error, Result, StatusCode, bad, validate_tenant};
use veyndo_orders::store::deadlines;

/// `?format=prometheus` selects the text exposition; `limit` bounds the quarantine list and `shop` narrows it to one shop.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Options {
    format: Option<String>,
    limit: Option<i64>,
    shop: Option<String>,
}

/// The Prometheus exposition of the lane backlog and of what time has made due and the workers have not done yet.
fn prometheus(
    lanes: &[veyndo_core::store::outbox_control::Lane],
    held: i64,
    due: &deadlines::Backlog,
) -> String {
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
    for (name, help, value) in [
        (
            "veyndo_due_work_pending",
            "Billing periods that are over and not closed, and late obligations that are not marked.",
            (|step| step.due) as fn(&deadlines::Waiting) -> i64,
        ),
        (
            "veyndo_due_work_oldest_seconds",
            "How long the oldest of them has been waiting; 0 when none is.",
            |step| step.oldest_seconds.unwrap_or(0),
        ),
        (
            "veyndo_due_work_failing",
            "Those that failed in at least three attempts.",
            |step| step.failing,
        ),
    ] {
        text.push_str(&format!("# HELP {name} {help}\n# TYPE {name} gauge\n"));
        for (step, waiting) in [
            ("billing_periods", &due.billing_periods),
            ("overdue_marks", &due.overdue_marks),
        ] {
            text.push_str(&format!("{name}{{step=\"{step}\"}} {}\n", value(waiting)));
        }
    }
    text
}

/// What time has made due in all shops and no worker has done yet.
async fn due_backlog(a: &App) -> Result<deadlines::Backlog> {
    deadlines::backlog(&mut *a.db.begin().await?, None).await
}

pub(super) async fn snapshot(
    State(a): State<App>,
    h: RequestContext,
    Query(o): Query<Options>,
) -> Result<Response> {
    auth::actor(&h)?;
    let (lanes, held) = backlog(&a).await?;
    if o.format.as_deref() == Some("prometheus") {
        let due = due_backlog(&a).await?;
        return Ok((
            [(
                header::CONTENT_TYPE,
                "text/plain; version=0.0.4; charset=utf-8",
            )],
            prometheus(&lanes, held, &due),
        )
            .into_response());
    }
    let shop = o.shop.as_deref().filter(|s| !s.is_empty());
    if let Some(shop) = shop {
        validate_tenant(shop)?;
    }
    let events = quarantined(&a, shop, o.limit.unwrap_or(50)).await?;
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
    validate_tenant(&tenant)?;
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

/// The confirmation of a shop-wide replay: the shop ID typed again and a reason.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct ShopReplay {
    #[serde(deserialize_with = "lenient")]
    confirm_shop_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    reason: Option<String>,
}

/// Events one shop-wide replay releases at most; the operator repeats it for a larger quarantine.
const SHOP_REPLAY_CAP: i64 = 200;

/// Replays up to 200 quarantined events of one shop (newest first) and records one audit entry.
pub(super) async fn replay_shop(
    State(a): State<App>,
    h: RequestContext,
    Path(tenant): Path<String>,
    Json(v): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>> {
    let actor = auth::actor(&h)?.to_string();
    validate_tenant(&tenant)?;
    let input: ShopReplay = view(&v);
    let reason = input
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty() && r.len() <= 500)
        .ok_or(bad("A reason is required"))?;
    if input.confirm_shop_id.as_deref() != Some(tenant.as_str()) {
        return Err(bad("Confirm the shop ID before replaying"));
    }
    let mut ids: Vec<i64> = quarantined(&a, Some(&tenant), SHOP_REPLAY_CAP)
        .await?
        .into_iter()
        .map(|e| e.event_id)
        .collect();
    ids.dedup();
    let mut released = 0_i64;
    for id in &ids {
        if release(&a, &tenant, *id).await? {
            released += 1;
        }
    }
    let mut tx = a.db.begin().await?;
    veyndo_shop::store::operator_control::audit(
        &mut tx,
        &actor,
        "outbox.replayed_shop",
        &tenant,
        &json!({ "released": released, "reason": reason }),
    )
    .await?;
    tx.commit().await?;
    let remaining = quarantined(&a, Some(&tenant), 1).await?.len();
    Ok(Json(json!({
        "tenant": tenant,
        "released": released,
        "more": remaining > 0,
    })))
}

/// The worker backlogs besides the outbox lanes: catalogue import jobs by state, the oldest due
/// flow job and app delivery, open billing periods and unmarked late obligations, all shops.
pub(super) async fn backlogs(
    State(a): State<App>,
    h: RequestContext,
) -> Result<Json<serde_json::Value>> {
    auth::actor(&h)?;
    let imports = veyndo_studio::store::catalog_imports::backlog(&a.core).await?;
    let (flow, delivery) = crate::store::process::oldest_due(&a.db).await?;
    let (lanes, held) = backlog(&a).await?;
    Ok(Json(json!({
        "generatedAt": chrono::Utc::now().to_rfc3339(),
        "outbox": {"lanes": lanes, "held": held},
        "imports": imports,
        "flows": {"oldestDueSeconds": flow},
        "appDeliveries": {"oldestDueSeconds": delivery},
        "due": due_backlog(&a).await?,
        "scope": "all shops; ages are seconds since the oldest due item became available; imports count rows not yet published"
    })))
}

#[cfg(test)]
mod tests {
    use super::prometheus;
    use veyndo_core::store::outbox_control::Lane;
    use veyndo_orders::store::deadlines::{Backlog, Waiting};

    #[test]
    fn exposition_names_every_lane_the_held_events_and_the_due_work() {
        let lanes = vec![Lane {
            subscriber: "apps".into(),
            pending: 3,
            oldest_pending_seconds: Some(1.5),
            retrying: 1,
            quarantined: 2,
        }];
        let due = Backlog {
            billing_periods: Waiting {
                due: 5,
                oldest_seconds: Some(90),
                failing: 1,
            },
            ..Backlog::default()
        };
        let text = prometheus(&lanes, 4, &due);
        assert!(text.contains("veyndo_outbox_pending_events{subscriber=\"apps\"} 3\n"));
        assert!(text.contains("veyndo_outbox_oldest_pending_seconds{subscriber=\"apps\"} 1.500\n"));
        assert!(text.contains("veyndo_outbox_quarantined_events{subscriber=\"apps\"} 2\n"));
        assert!(text.contains("veyndo_outbox_held_events 4\n"));
        assert!(text.contains("veyndo_due_work_pending{step=\"billing_periods\"} 5\n"));
        assert!(text.contains("veyndo_due_work_oldest_seconds{step=\"billing_periods\"} 90\n"));
        assert!(text.contains("veyndo_due_work_failing{step=\"billing_periods\"} 1\n"));
        assert!(text.contains("veyndo_due_work_oldest_seconds{step=\"overdue_marks\"} 0\n"));
    }
}
