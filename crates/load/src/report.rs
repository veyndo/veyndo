//! The result document: latency summaries per endpoint, errors by class, rates and correctness.
use crate::config::Endpoint;
use crate::ops::Recorder;
use crate::runner::{Outcome, round};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::Ordering;

pub const RESULT_SCHEMA: &str = "veyndo-load-result/1";

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Latency {
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    pub mean_ms: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointResult {
    #[serde(flatten)]
    pub latency: Latency,
    pub samples: u64,
    pub ok: u64,
    pub errors: u64,
    pub error_rate: f64,
    /// Refusals are the expected outcome (hot SKU), so the error rate is not judged.
    pub expects_refusals: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamSummary {
    pub scenario: String,
    pub description: String,
    pub planned_arrivals: f64,
    pub issued: u64,
    pub dropped: u64,
    pub succeeded: u64,
    pub failed: u64,
    pub unfinished: u64,
    pub offered_per_second: f64,
    pub issued_per_second: f64,
    pub achieved_per_second: f64,
    pub start_lag_p99_ms: f64,
    pub start_lag_max_ms: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rates {
    pub offered_per_second: f64,
    pub issued_per_second: f64,
    pub achieved_per_second: f64,
    /// Arrivals were dropped at the in-flight cap: the run measured the generator, not the server.
    pub generator_saturated: bool,
    pub unfinished_at_end: usize,
    pub streams: Vec<StreamSummary>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub name: String,
    pub passed: bool,
    /// `false` when the check held but its condition never arose (no sell-out race).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conclusive: Option<bool>,
    #[serde(flatten)]
    pub details: Map<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Correctness {
    pub passed: bool,
    pub checks: Vec<Check>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Skipped {
    pub scenario: String,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Harness {
    pub version: String,
    pub commit: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub base_url: String,
    pub environment: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Server {
    pub commit: Option<String>,
    pub version: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DatasetRef {
    pub id: String,
    pub size: Option<String>,
    pub description: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRef {
    pub name: String,
    pub description: String,
    pub duration_seconds: u64,
    pub scale: f64,
    pub seed: u64,
}

/// `veyndo-load-result/1`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunResult {
    pub schema: String,
    pub run_id: String,
    pub started_at: String,
    pub harness: Harness,
    pub target: Target,
    pub server: Server,
    pub dataset_id: String,
    pub dataset: DatasetRef,
    pub profile: ProfileRef,
    pub elapsed_seconds: f64,
    pub endpoints: BTreeMap<String, EndpointResult>,
    pub errors: BTreeMap<String, BTreeMap<String, u64>>,
    pub rates: Rates,
    pub skipped: Vec<Skipped>,
    pub hooks: Vec<Value>,
    pub correctness: Correctness,
}

/// Nearest-rank percentile of sorted samples, in milliseconds.
pub fn percentile(sorted_us: &[u32], p: f64) -> f64 {
    if sorted_us.is_empty() {
        return 0.0;
    }
    let rank = ((p / 100.0) * sorted_us.len() as f64).ceil() as usize;
    round(f64::from(sorted_us[rank.clamp(1, sorted_us.len()) - 1]) / 1000.0)
}

pub fn summary(samples: &mut [u32]) -> Latency {
    samples.sort_unstable();
    let mean = if samples.is_empty() {
        0.0
    } else {
        samples.iter().map(|v| f64::from(*v)).sum::<f64>() / samples.len() as f64 / 1000.0
    };
    Latency {
        p50_ms: percentile(samples, 50.0),
        p95_ms: percentile(samples, 95.0),
        p99_ms: percentile(samples, 99.0),
        max_ms: percentile(samples, 100.0),
        mean_ms: round(mean),
    }
}

fn details(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// Hot SKU: units sold must equal the stock decrement, never exceed the stock, and every
/// confirmed order id must be distinct.
pub fn hot_sku(
    recorder: &Recorder,
    id: &str,
    stock: i64,
    before: i64,
    after: i64,
    reset: bool,
) -> Check {
    let orders: Vec<&String> = recorder
        .orders
        .iter()
        .filter(|(endpoint, _)| *endpoint == Endpoint::HotSkuOrder)
        .map(|(_, id)| id)
        .collect();
    let placed = orders.len() as i64;
    let distinct = orders.iter().collect::<BTreeSet<_>>().len() as i64;
    let buyers = recorder
        .endpoints
        .get(&Endpoint::HotSkuAdd)
        .map_or(0, |s| s.latencies_us.len() as i64);
    let count = |endpoint: Endpoint, stock_refusal: bool| -> i64 {
        recorder.endpoints.get(&endpoint).map_or(0, |s| {
            s.errors
                .iter()
                .filter(|(class, _)| (class.as_str() == "http-409") == stock_refusal)
                .map(|(_, n)| *n as i64)
                .sum()
        })
    };
    let refused = count(Endpoint::HotSkuAdd, true) + count(Endpoint::HotSkuOrder, true);
    // Buyers lost to timeouts, admission or server errors never competed for a unit.
    let failed_other = count(Endpoint::HotSkuAdd, false) + count(Endpoint::HotSkuOrder, false);
    let sold_out_expected = buyers - failed_other >= before;
    let passed = placed == before - after
        && placed <= before
        && after >= 0
        && distinct == placed
        && (!sold_out_expected || after == 0);
    Check {
        name: "hot-sku".into(),
        passed,
        conclusive: Some(sold_out_expected),
        details: details(json!({
            "product": id, "datasetStock": stock, "stockReset": reset,
            "stockBefore": before, "stockAfter": after, "buyers": buyers,
            "ordersPlaced": placed, "distinctOrderIds": distinct, "refusedForStock": refused,
            "failedOtherwise": failed_other,
            "oversold": placed > before || after < 0,
            "rule": "ordersPlaced == stockBefore - stockAfter, no duplicate order ids, sold out when competing buyers >= stock",
        })),
    }
}

fn unique_orders(recorder: &Recorder) -> Check {
    let all = recorder.orders.len();
    let distinct = recorder
        .orders
        .iter()
        .map(|(_, id)| id)
        .collect::<BTreeSet<_>>()
        .len();
    Check {
        name: "unique-order-ids".into(),
        passed: all == distinct,
        conclusive: None,
        details: details(json!({"orders": all, "distinct": distinct})),
    }
}

fn streams(outcome: &mut Outcome, duration: f64) -> Vec<StreamSummary> {
    outcome
        .streams
        .iter_mut()
        .map(|s| {
            let succeeded = s.counters.succeeded.load(Ordering::Relaxed);
            let failed = s.counters.failed.load(Ordering::Relaxed);
            let lag = summary(&mut s.lags_us);
            StreamSummary {
                scenario: s.scenario.clone(),
                description: s.description.clone(),
                planned_arrivals: round(s.planned),
                issued: s.issued,
                dropped: s.dropped,
                succeeded,
                failed,
                unfinished: s.issued.saturating_sub(succeeded + failed),
                offered_per_second: round(s.planned / duration),
                issued_per_second: round(s.issued as f64 / duration),
                achieved_per_second: round(succeeded as f64 / duration),
                start_lag_p99_ms: lag.p99_ms,
                start_lag_max_ms: lag.max_ms,
            }
        })
        .collect()
}

pub struct Meta {
    pub base_url: String,
    pub environment: &'static str,
    pub profile: String,
    pub profile_description: String,
    pub dataset_description: Option<String>,
    pub duration: u64,
    pub scale: f64,
    pub seed: u64,
    pub dataset_id: String,
    pub dataset_size: Option<String>,
    pub started_at: String,
}

fn endpoints(
    recorder: &mut Recorder,
) -> (
    BTreeMap<String, EndpointResult>,
    BTreeMap<String, BTreeMap<String, u64>>,
) {
    let (mut results, mut errors) = (BTreeMap::new(), BTreeMap::new());
    for (endpoint, samples) in recorder.endpoints.iter_mut() {
        let failed: u64 = samples.errors.values().sum();
        let total = samples.ok + failed;
        results.insert(
            endpoint.label().to_owned(),
            EndpointResult {
                latency: summary(&mut samples.latencies_us),
                samples: total,
                ok: samples.ok,
                errors: failed,
                error_rate: if total == 0 {
                    0.0
                } else {
                    failed as f64 / total as f64
                },
                expects_refusals: endpoint.expects_refusals(),
            },
        );
        if !samples.errors.is_empty() {
            errors.insert(endpoint.label().to_owned(), samples.errors.clone());
        }
    }
    (results, errors)
}

pub fn build(mut outcome: Outcome, meta: &Meta) -> RunResult {
    let duration = meta.duration as f64;
    let streams = streams(&mut outcome, duration);
    let (endpoints, errors) = endpoints(&mut outcome.recorder);
    let mut checks = vec![unique_orders(&outcome.recorder)];
    checks.extend(outcome.hot_sku.take());
    let sum = |f: fn(&StreamSummary) -> f64| round(streams.iter().map(f).sum());
    RunResult {
        schema: RESULT_SCHEMA.into(),
        run_id: uuid::Uuid::new_v4().to_string(),
        started_at: meta.started_at.clone(),
        harness: Harness {
            version: env!("CARGO_PKG_VERSION").into(),
            commit: option_env!("VEYNDO_BUILD_COMMIT")
                .filter(|c| !c.is_empty())
                .map(str::to_owned),
        },
        target: Target {
            base_url: meta.base_url.clone(),
            environment: meta.environment.into(),
        },
        server: Server {
            commit: outcome
                .server
                .get("commit")
                .and_then(Value::as_str)
                .map(str::to_owned),
            version: outcome
                .server
                .get("version")
                .and_then(Value::as_str)
                .map(str::to_owned),
        },
        dataset_id: meta.dataset_id.clone(),
        dataset: DatasetRef {
            id: meta.dataset_id.clone(),
            size: meta.dataset_size.clone(),
            description: meta.dataset_description.clone(),
        },
        profile: ProfileRef {
            name: meta.profile.clone(),
            description: meta.profile_description.clone(),
            duration_seconds: meta.duration,
            scale: meta.scale,
            seed: meta.seed,
        },
        elapsed_seconds: round(outcome.elapsed),
        endpoints,
        errors,
        rates: Rates {
            offered_per_second: sum(|s| s.offered_per_second),
            issued_per_second: sum(|s| s.issued_per_second),
            achieved_per_second: sum(|s| s.achieved_per_second),
            generator_saturated: outcome.streams.iter().any(|s| s.dropped > 0),
            unfinished_at_end: outcome.unfinished,
            streams,
        },
        skipped: std::mem::take(&mut outcome.skipped),
        hooks: std::mem::take(&mut outcome.hooks),
        correctness: Correctness {
            passed: checks.iter().all(|c| c.passed),
            checks,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::Samples;

    #[test]
    fn nearest_rank_percentiles() {
        let mut values: Vec<u32> = (1..=100).map(|v| v * 1000).collect();
        let s = summary(&mut values);
        assert_eq!(
            (s.p50_ms, s.p95_ms, s.p99_ms, s.max_ms),
            (50.0, 95.0, 99.0, 100.0)
        );
        assert_eq!(percentile(&[], 99.0), 0.0);
    }

    fn recorder(orders: &[&str], buyers: usize) -> Recorder {
        let mut r = Recorder {
            orders: orders
                .iter()
                .map(|o| (Endpoint::HotSkuOrder, o.to_string()))
                .collect(),
            ..Default::default()
        };
        r.endpoints.insert(
            Endpoint::HotSkuAdd,
            Samples {
                latencies_us: vec![1; buyers],
                ok: buyers as u64,
                ..Default::default()
            },
        );
        r
    }

    #[test]
    fn hot_sku_accepts_exact_sell_out_only() {
        let three = ["o0", "o1", "o2"];
        assert!(hot_sku(&recorder(&three, 5), "h", 3, 3, 0, true).passed);
        // Oversold: four orders for three units.
        assert!(!hot_sku(&recorder(&["a", "b", "c", "d"], 5), "h", 3, 3, -1, true).passed);
        // Duplicate confirmation of one order.
        assert!(!hot_sku(&recorder(&["a", "a", "b"], 5), "h", 3, 3, 0, true).passed);
        // Stock left although more buyers than units competed.
        assert!(!hot_sku(&recorder(&["a", "b"], 5), "h", 3, 3, 1, true).passed);
        // Too few buyers: consistent, but inconclusive.
        let few = hot_sku(&recorder(&["a"], 1), "h", 3, 3, 2, true);
        assert!(few.passed && few.conclusive == Some(false));
    }
}
