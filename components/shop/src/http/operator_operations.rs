//! Operator platform overview: every live shop by size (products, categories, orders) with its measured traffic, error rate and status light of a window, sorted on the server.
use super::operator::actor;
use crate::domain::shop_health::{self, Health, Light};
use crate::ports::dependants;
use axum::Json;
use axum::extract::{Query, State};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use veyndo_core::store::channel_metrics::{Window, windows};
use veyndo_core::{RequestContext, Result, bad};

/// Live shops the overview reads at most; beyond it the list says it is cut.
pub const SHOP_CAP: i64 = 2_000;

/// The window, sort key and size of the overview.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Criteria {
    hours: Option<i64>,
    sort: Option<String>,
    limit: Option<i64>,
    light: Option<String>,
}

/// One shop of the overview.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    name: String,
    status: String,
    products: i64,
    categories: i64,
    orders: i64,
    health: Health,
}

/// The summary over all live shops the overview read.
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Summary {
    shops: usize,
    idle: usize,
    healthy: usize,
    degraded: usize,
    breach: usize,
    calls: i64,
    server_errors: i64,
    throttled: i64,
}

fn sort_key(row: &Row, key: &str) -> f64 {
    match key {
        "categories" => row.categories as f64,
        "orders" => row.orders as f64,
        "calls" => row.health.calls as f64,
        "errors" => row.health.error_rate.unwrap_or(0.0),
        "latency" => row.health.mean_ms.unwrap_or(0.0),
        _ => row.products as f64,
    }
}

/// Every live shop's size and status light for the last `hours` hours (default 24).
pub async fn overview(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Query(c): Query<Criteria>,
) -> Result<Json<serde_json::Value>> {
    actor(&h)?;
    let hours = c.hours.unwrap_or(24);
    let limit = c.limit.unwrap_or(50);
    let sort = c.sort.as_deref().unwrap_or("products");
    if !(1..=24 * 30).contains(&hours)
        || !(1..=200).contains(&limit)
        || !["products", "categories", "orders", "calls", "errors", "latency"].contains(&sort)
    {
        return Err(bad("Invalid window, sort or page size"));
    }
    let light = match c.light.as_deref() {
        None | Some("") => None,
        Some("idle") => Some(Light::Idle),
        Some("healthy") => Some(Light::Healthy),
        Some("degraded") => Some(Light::Degraded),
        Some("breach") => Some(Light::Breach),
        Some(_) => return Err(bad("Invalid status light")),
    };
    let shops = sqlx::query!(
        r#"SELECT id,name,status FROM tenants t WHERE NOT EXISTS(SELECT 1 FROM shop_environments e WHERE e.tenant=t.id) ORDER BY id LIMIT $1"#,
        SHOP_CAP + 1
    )
    .fetch_all(&a.db)
    .await?;
    let cut = shops.len() as i64 > SHOP_CAP;
    let shops = &shops[..shops.len().min(SHOP_CAP as usize)];
    let ids: Vec<String> = shops.iter().map(|s| s.id.clone()).collect();
    let products: HashMap<String, i64> = veyndo_catalog::store::shop_reads::count_by_shop(&a, &ids)
        .await?
        .into_iter()
        .collect();
    let categories: HashMap<String, i64> =
        veyndo_catalog::store::shop_reads::categories_by_shop(&a, &ids)
            .await?
            .into_iter()
            .collect();
    let days = (hours + 23) / 24;
    let activity = dependants()?.activity(&ids, days).await?;
    let traffic: HashMap<String, Window> = windows(&a.db, Some(&ids), hours, true)
        .await?
        .into_iter()
        .map(|w| (w.tenant.clone(), w))
        .collect();
    let mut summary = Summary {
        shops: shops.len(),
        ..Summary::default()
    };
    let mut rows: Vec<Row> = shops
        .iter()
        .map(|s| {
            let window = traffic.get(&s.id).cloned().unwrap_or(Window {
                tenant: s.id.clone(),
                ..Window::default()
            });
            let health = shop_health::classify(&window);
            summary.calls += health.calls;
            summary.server_errors += health.server_errors;
            summary.throttled += health.throttled;
            match health.light {
                Light::Idle => summary.idle += 1,
                Light::Healthy => summary.healthy += 1,
                Light::Degraded => summary.degraded += 1,
                Light::Breach => summary.breach += 1,
            }
            Row {
                id: s.id.clone(),
                name: s.name.clone(),
                status: s.status.clone(),
                products: products.get(&s.id).copied().unwrap_or(0),
                categories: categories.get(&s.id).copied().unwrap_or(0),
                orders: activity.get(&s.id).map_or(0, |a| a.orders),
                health,
            }
        })
        .filter(|r| light.is_none_or(|l| r.health.light == l))
        .collect();
    rows.sort_by(|x, y| {
        sort_key(y, sort)
            .total_cmp(&sort_key(x, sort))
            .then_with(|| x.id.cmp(&y.id))
    });
    let matched = rows.len();
    rows.truncate(limit as usize);
    Ok(Json(serde_json::json!({
        "hours": hours,
        "sort": sort,
        "summary": summary,
        "matched": matched,
        "elements": rows,
        "cut": cut,
        "objectives": {
            "minCalls": shop_health::MIN_CALLS,
            "errorWarn": shop_health::ERROR_WARN,
            "errorBreach": shop_health::ERROR_BREACH,
            "latencyWarnMs": shop_health::LATENCY_WARN_MS,
            "latencyBreachMs": shop_health::LATENCY_BREACH_MS,
        },
        "generatedAt": chrono::Utc::now().to_rfc3339(),
        "scope": "live shops (sandboxes excluded); traffic is persisted HTTP calls per UTC hour, including tests and merchant reads, not visitors; orders are recorded orders of the window's days; the light compares the 5xx share and the mean time to response headers with the thresholds in `objectives`, it is not a percentile SLO measurement",
    })))
}
