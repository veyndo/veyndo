//! Merchant shop health in Studio: the own shop's measured HTTP timings and error share per channel and hour, API usage, rate-limit plan and refusals, AI quota consumption, import limit, background backlog and what agreements made due, with the limit warnings derived from them.
use crate::store::catalog_imports;
use axum::Json;
use axum::extract::{Query, State as Shared};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::rate_limit::{resolve, rules_json};
use veyndo_core::store::channel_metrics::{Window, hours, windows};
use veyndo_core::store::{ai_usage, outbox_control, rate_limits, resource_limits};
use veyndo_core::{RequestContext, Result, State, bad};
use veyndo_identity::{merchant, permit};
use veyndo_orders::store::deadlines;
use veyndo_shop::domain::shop_health;

/// The window of the timeline in hours (default 24, at most 7 days).
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Criteria {
    hours: Option<i64>,
}

/// One limit warning: its kind, severity and the measured value against the limit.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    pub kind: &'static str,
    pub severity: &'static str,
    pub value: f64,
    pub limit: f64,
}

/// The measured facts the warnings are derived from.
pub struct HealthFacts {
    pub ai_used: i64,
    pub ai_limit: i64,
    pub throttled: i64,
    pub calls: i64,
    pub light: shop_health::Light,
    pub quarantined: i64,
    pub failed_imports: i64,
    /// What agreements made due and the shop has not done yet.
    pub due: deadlines::Backlog,
}

/// A due step waits this long before it counts as stopped; the worker needs seconds.
const DUE_WARN_SECS: i64 = 900;
/// From here on the merchant's invoices or reminders are visibly late.
const DUE_CRITICAL_SECS: i64 = 86_400;

/// The warning about a step the shop does by itself: `value` are the open ones, `limit` the hours of the oldest.
fn due_warning(kind: &'static str, waiting: &deadlines::Waiting) -> Option<Warning> {
    let waited = waiting.oldest_seconds.unwrap_or(0);
    (waited >= DUE_WARN_SECS || waiting.failing > 0).then_some(Warning {
        kind,
        severity: if waited >= DUE_CRITICAL_SECS {
            "critical"
        } else {
            "warning"
        },
        value: waiting.due as f64,
        limit: (waited / 3_600) as f64,
    })
}

/// Warnings, most severe first: AI quota at 80 % / used up, throttled requests, a degraded or
/// breached status light, quarantined events, failed imports, and billing periods or overdue marks the shop's worker
/// has not done.
pub fn warnings(f: &HealthFacts) -> Vec<Warning> {
    let mut out = Vec::new();
    if f.ai_limit > 0 {
        let share = f.ai_used as f64 / f.ai_limit as f64;
        if share >= 1.0 {
            out.push(Warning {
                kind: "aiQuota",
                severity: "critical",
                value: f.ai_used as f64,
                limit: f.ai_limit as f64,
            });
        } else if share >= 0.8 {
            out.push(Warning {
                kind: "aiQuota",
                severity: "warning",
                value: f.ai_used as f64,
                limit: f.ai_limit as f64,
            });
        }
    }
    if f.throttled > 0 {
        let share = f.throttled as f64 / f.calls.max(1) as f64;
        out.push(Warning {
            kind: "rateLimited",
            severity: if share >= 0.01 { "critical" } else { "warning" },
            value: f.throttled as f64,
            limit: f.calls as f64,
        });
    }
    match f.light {
        shop_health::Light::Breach => out.push(Warning {
            kind: "objectives",
            severity: "critical",
            value: 0.0,
            limit: 0.0,
        }),
        shop_health::Light::Degraded => out.push(Warning {
            kind: "objectives",
            severity: "warning",
            value: 0.0,
            limit: 0.0,
        }),
        _ => {}
    }
    if f.quarantined > 0 {
        out.push(Warning {
            kind: "quarantine",
            severity: "warning",
            value: f.quarantined as f64,
            limit: 0.0,
        });
    }
    if f.failed_imports > 0 {
        out.push(Warning {
            kind: "importFailed",
            severity: "warning",
            value: f.failed_imports as f64,
            limit: 0.0,
        });
    }
    out.extend(due_warning("billingPeriods", &f.due.billing_periods));
    out.extend(due_warning("overdueMarks", &f.due.overdue_marks));
    out.sort_by_key(|w| (w.severity != "critical", w.kind));
    out
}

/// The own shop's health; needs `overview.read`.
pub async fn health(
    Shared(a): Shared<State>,
    h: RequestContext,
    Query(c): Query<Criteria>,
) -> Result<Json<Value>> {
    permit(&h, "overview.read")?;
    let t = merchant(&h)?;
    let span = c.hours.unwrap_or(24);
    if !(1..=24 * 7).contains(&span) {
        return Err(bad("hours must be 1..168"));
    }
    let ids = [t.clone()];
    let day = windows(&a.db, Some(&ids), 24, false)
        .await?
        .pop()
        .unwrap_or(Window {
            tenant: t.clone(),
            ..Window::default()
        });
    let month = windows(&a.db, Some(&ids), 24 * 30, false)
        .await?
        .pop()
        .unwrap_or(Window {
            tenant: t.clone(),
            ..Window::default()
        });
    let timeline = hours(&a.db, &t, span).await?;
    let stored = rate_limits::read(&a.db, &t).await?;
    let limiter = &a.admission.rate;
    let (plan, overrides, expires) = match &stored {
        Some(s) => (s.plan.clone(), s.overrides.clone(), s.expires_at.clone()),
        None => (limiter.default_plan().to_owned(), json!({}), None),
    };
    let limit = resource_limits::limit(&a, &t).await?;
    let ai_limit = limit
        .as_ref()
        .map_or(a.admission.daily_ai_default(), |l| l.daily_ai);
    let ai_used = ai_usage::used_today(&a.db, &t).await?.unwrap_or(0);
    let import_rows = resource_limits::import_rows(&a.db, &t).await?;
    let [pending, quarantined, retrying, _] = outbox_control::counters(&a, &t).await?;
    let imports = catalog_imports::recent(&a, &t).await?;
    let failed_imports = imports.iter().filter(|j| j.state == "failed").count() as i64;
    let active_imports = imports
        .iter()
        .filter(|j| {
            ["uploading", "validating", "prepared", "publishing"].contains(&j.state.as_str())
        })
        .count();
    let due = deadlines::backlog(&mut *a.db.begin().await?, Some(&t)).await?;
    let light = shop_health::classify(&day);
    let warnings = warnings(&HealthFacts {
        ai_used,
        ai_limit,
        throttled: day.throttled,
        calls: day.calls,
        light: light.light,
        quarantined,
        failed_imports,
        due: due.clone(),
    });
    Ok(Json(json!({
        "generatedAt": chrono::Utc::now().to_rfc3339(),
        "hours": span,
        "health": light,
        "usage": {"day": day, "month": month},
        "timeline": timeline,
        "rateLimits": {"plan": plan, "effective": rules_json(&resolve(&plan, &overrides)), "overridesExpireAt": expires, "mode": limiter.mode().name(), "unit": "requests per second for the whole shop; burst in requests"},
        "ai": {"usedToday": ai_used, "dailyLimit": ai_limit, "day": "UTC"},
        "imports": {"rowLimit": import_rows, "active": active_imports, "failed": failed_imports},
        "background": {"pending": pending, "retrying": retrying, "quarantined": quarantined},
        "due": due,
        "warnings": warnings,
        "objectives": {"errorWarn": shop_health::ERROR_WARN, "errorBreach": shop_health::ERROR_BREACH, "latencyWarnMs": shop_health::LATENCY_WARN_MS, "latencyBreachMs": shop_health::LATENCY_BREACH_MS, "minCalls": shop_health::MIN_CALLS},
        "scope": "HTTP calls this shop received per UTC hour (storefront, Store API, Admin API, MCP and Studio reads, tests included), time to response headers; not visitors or browser page timings",
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> HealthFacts {
        HealthFacts {
            ai_used: 0,
            ai_limit: 1000,
            throttled: 0,
            calls: 1000,
            light: shop_health::Light::Healthy,
            quarantined: 0,
            failed_imports: 0,
            due: deadlines::Backlog::default(),
        }
    }

    #[test]
    fn a_healthy_shop_has_no_warnings() {
        assert!(warnings(&facts()).is_empty());
    }

    #[test]
    fn quota_and_throttling_warn_before_they_refuse() {
        let w = warnings(&HealthFacts {
            ai_used: 800,
            ..facts()
        });
        assert_eq!((w[0].kind, w[0].severity), ("aiQuota", "warning"));
        let w = warnings(&HealthFacts {
            ai_used: 1000,
            throttled: 2,
            ..facts()
        });
        assert_eq!((w[0].kind, w[0].severity), ("aiQuota", "critical"));
        assert_eq!((w[1].kind, w[1].severity), ("rateLimited", "warning"));
        let w = warnings(&HealthFacts {
            throttled: 10,
            ..facts()
        });
        assert_eq!(w[0].severity, "critical");
    }

    #[test]
    fn a_due_step_warns_once_it_waits_longer_than_the_worker_needs_or_keeps_failing() {
        let kinds = |due: i64, oldest: i64, failing: i64| {
            let step = deadlines::Waiting {
                due,
                oldest_seconds: Some(oldest),
                failing,
            };
            warnings(&HealthFacts {
                due: deadlines::Backlog {
                    billing_periods: step,
                    ..deadlines::Backlog::default()
                },
                ..facts()
            })
            .iter()
            .map(|w| (w.kind, w.severity, w.value, w.limit))
            .collect::<Vec<_>>()
        };
        assert_eq!(kinds(2, 60, 0), vec![]);
        assert_eq!(kinds(2, 60, 1), [("billingPeriods", "warning", 2.0, 0.0)]);
        assert_eq!(
            kinds(1, 7_300, 0),
            [("billingPeriods", "warning", 1.0, 2.0)]
        );
        assert_eq!(
            kinds(3, 172_800, 0),
            [("billingPeriods", "critical", 3.0, 48.0)]
        );
    }

    #[test]
    fn criticals_come_first() {
        let w = warnings(&HealthFacts {
            quarantined: 3,
            light: shop_health::Light::Breach,
            failed_imports: 1,
            ..facts()
        });
        assert_eq!(
            w.iter().map(|w| w.kind).collect::<Vec<_>>(),
            vec!["objectives", "importFailed", "quarantine"]
        );
    }
}
