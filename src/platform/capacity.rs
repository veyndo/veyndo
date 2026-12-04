//! Operator capacity view: live processes and HTTP replicas, the connection budget, database size and its measured growth from hourly samples, largest tables, requests per day and, only when the deployment states its monthly cost, the cost per million requests.
use super::auth;
use crate::foundation::App;
use axum::Json;
use axum::extract::{Query, State};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::request_context::RequestContext;
use veyndo_core::store::capacity::{Sample, processes, samples};
use veyndo_core::store::channel_metrics::daily_requests;
use veyndo_core::{Result, bad};

/// The window of the capacity view in days.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Window {
    days: Option<i64>,
}

/// The stated monthly infrastructure cost (`PLATFORM_MONTHLY_COST`, for example `840.00 EUR`):
/// amount and ISO currency. Unset or unreadable means no cost is shown.
fn stated_cost(text: Option<&str>) -> Option<(f64, String)> {
    let mut parts = text?.split_whitespace();
    let amount: f64 = parts.next()?.parse().ok().filter(|a: &f64| *a > 0.0)?;
    let currency = parts.next()?.to_ascii_uppercase();
    (parts.next().is_none() && currency.len() == 3 && currency.bytes().all(|b| b.is_ascii_uppercase()))
        .then_some((amount, currency))
}

/// Bytes per day between the first and the last sample; none with fewer than two samples a day apart.
fn growth(samples: &[Sample]) -> Option<f64> {
    let (first, last) = (samples.first()?, samples.last()?);
    let parse = |h: &str| chrono::DateTime::parse_from_rfc3339(h).ok();
    let hours = (parse(&last.hour)? - parse(&first.hour)?).num_hours();
    (hours >= 24).then(|| (last.database_bytes - first.database_bytes) as f64 * 24.0 / hours as f64)
}

/// The largest tables by total size (data, indexes, TOAST), at most ten.
async fn largest_tables(a: &App) -> Result<Vec<Value>> {
    let rows = sqlx::query!(
        r#"SELECT c.relname AS "table!",pg_total_relation_size(c.oid) AS "bytes!",c.reltuples::bigint AS "rows!"
           FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace
           WHERE n.nspname='public' AND c.relkind IN ('r','p') ORDER BY 2 DESC LIMIT 10"#
    )
    .fetch_all(&a.db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| json!({"table":r.table,"bytes":r.bytes,"estimatedRows":r.rows.max(0)}))
        .collect())
}

pub(super) async fn snapshot(
    State(a): State<App>,
    h: RequestContext,
    Query(w): Query<Window>,
) -> Result<Json<Value>> {
    auth::actor(&h)?;
    let days = w.days.unwrap_or(30);
    if !(1..=90).contains(&days) {
        return Err(bad("days must be 1..90"));
    }
    let live = processes(&a.db).await?;
    let history = samples(&a.db, days).await?;
    let bytes: i64 = sqlx::query_scalar!(
        r#"SELECT pg_database_size(current_database()) AS "bytes!""#
    )
    .fetch_one(&a.db)
    .await?;
    let requests = daily_requests(&a.db, days.min(35)).await?;
    let last_30: i64 = requests.iter().rev().take(30).map(|(_, n)| n).sum();
    let measured_days = requests.len().min(30);
    let cost = stated_cost(std::env::var("PLATFORM_MONTHLY_COST").ok().as_deref());
    let per_million = cost.as_ref().and_then(|(amount, currency)| {
        // A month's cost over a month's requests: scale the measured days to 30.
        (measured_days > 0 && last_30 > 0).then(|| {
            let monthly = last_30 as f64 * 30.0 / measured_days as f64;
            json!({"amount": (amount / (monthly / 1_000_000.0) * 100.0).round() / 100.0, "currency": currency, "basedOnDays": measured_days})
        })
    });
    let replicas: Vec<i32> = history.iter().map(|s| s.http_replicas).collect();
    Ok(Json(json!({
        "generatedAt": chrono::Utc::now().to_rfc3339(),
        "days": days,
        "processes": live,
        "draining": veyndo_core::store::capacity::draining(),
        "connectionBudget": veyndo_core::store::capacity::budget_snapshot(),
        "autoscaling": {
            "reported": false,
            "observedReplicasMin": replicas.iter().min(),
            "observedReplicasMax": replicas.iter().max(),
            "note": "the hosting platform does not report its autoscaling state to Core; the replica range is what the hourly samples observed"
        },
        "database": {
            "bytes": bytes,
            "growthBytesPerDay": growth(&history),
            "largestTables": largest_tables(&a).await?,
        },
        "samples": history,
        "requestsPerDay": requests.iter().map(|(day, calls)| json!({"day": day, "calls": calls})).collect::<Vec<_>>(),
        "cost": cost.map(|(amount, currency)| json!({"monthly": amount, "currency": currency, "source": "PLATFORM_MONTHLY_COST (stated by the deployment, not measured)"})),
        "costPerMillionRequests": per_million,
        "scope": "processes and replicas are live database leases; database size and replicas are sampled once per UTC hour by the first HTTP replica; requests are persisted HTTP calls per day (tests and merchant reads included); cost appears only when the deployment states it"
    })))
}

#[cfg(test)]
mod tests {
    use super::{Sample, growth, stated_cost};

    fn sample(hour: &str, bytes: i64) -> Sample {
        Sample {
            hour: hour.into(),
            database_bytes: bytes,
            processes: 2,
            process_slots: 44,
            http_replicas: 1,
        }
    }

    #[test]
    fn cost_is_shown_only_for_a_readable_positive_amount_and_currency() {
        assert_eq!(stated_cost(Some("840.00 EUR")), Some((840.0, "EUR".into())));
        assert_eq!(stated_cost(Some("12 usd")), Some((12.0, "USD".into())));
        for bad in [None, Some(""), Some("840"), Some("-1 EUR"), Some("eight EUR"), Some("1 EURO"), Some("1 EUR x")] {
            assert_eq!(stated_cost(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn growth_needs_a_day_between_samples() {
        assert_eq!(growth(&[]), None);
        assert_eq!(
            growth(&[sample("2026-12-01T00:00:00Z", 100), sample("2026-12-01T12:00:00Z", 200)]),
            None
        );
        assert_eq!(
            growth(&[sample("2026-12-01T00:00:00Z", 1_000), sample("2026-12-03T00:00:00Z", 5_000)]),
            Some(2_000.0)
        );
    }
}
