//! The result document: latency summaries per endpoint, errors by class, rates and correctness.
use crate::config::{Endpoint, Share};
use crate::ops::{Policy, Recorder};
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

/// One client of a run that several clients drive together, each from its own address. Verdicts on
/// the whole run need `merge`, so this keeps the raw samples and order ids instead of summaries.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientPart {
    pub index: u32,
    pub of: u32,
    /// The address the server sees, taken from the client's own socket.
    pub address: String,
    /// Common start as Unix seconds.
    pub start_at: f64,
    pub policy: Option<Policy>,
    /// Refusals per rate-limit policy name.
    pub limited: BTreeMap<String, u64>,
    /// Latencies per endpoint without the requests a rate limit refused.
    pub latencies_us: BTreeMap<String, Vec<u32>>,
    pub orders: Vec<String>,
    pub hot_sku: Option<HotSku>,
}

/// One client in a merged result: its own limit, apart from the server's capacity.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientSummary {
    pub index: u32,
    pub address: String,
    pub seed: u64,
    pub scale: f64,
    pub requests: u64,
    /// Requests the token buckets let through.
    pub admitted: u64,
    pub refused_by_client_limit: u64,
    pub refused_by_shop_limit: u64,
    pub elapsed_seconds: f64,
    /// The per-client limit the server announced, when any response named it.
    pub policy: Option<Policy>,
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
    /// The server's first explanation per endpoint and error class.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub error_reasons: BTreeMap<String, String>,
    pub rates: Rates,
    pub skipped: Vec<Skipped>,
    pub hooks: Vec<Value>,
    pub correctness: Correctness,
    /// Present in the result of one client of a common run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<ClientPart>,
    /// Present in a merged result: every client with its own limit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clients: Vec<ClientSummary>,
    /// Machine, CPU use and network of a merged run, as its runner recorded them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<Value>,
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

pub fn details(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// What one client saw of the hot-SKU race. Several clients of a common run each see a part.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HotSku {
    pub product: String,
    pub dataset_stock: i64,
    pub stock_reset: bool,
    pub stock_before: i64,
    pub stock_after: i64,
    pub buyers: i64,
    pub refused_for_stock: i64,
    /// Buyers lost to timeouts, limits, admission or server errors never competed for a unit.
    pub failed_otherwise: i64,
    pub orders: Vec<String>,
}

impl HotSku {
    pub fn observe(
        recorder: &Recorder,
        id: &str,
        stock: i64,
        before: i64,
        after: i64,
        reset: bool,
    ) -> Self {
        let count = |endpoint: Endpoint, stock_refusal: bool| -> i64 {
            recorder.endpoints.get(&endpoint).map_or(0, |s| {
                s.errors
                    .iter()
                    .filter(|(class, _)| (class.as_str() == "http-409") == stock_refusal)
                    .map(|(_, n)| *n as i64)
                    .sum()
            })
        };
        HotSku {
            product: id.to_owned(),
            dataset_stock: stock,
            stock_reset: reset,
            stock_before: before,
            stock_after: after,
            buyers: recorder
                .endpoints
                .get(&Endpoint::HotSkuAdd)
                .map_or(0, |s| (s.latencies_us.len() + s.limited_us.len()) as i64),
            refused_for_stock: count(Endpoint::HotSkuAdd, true)
                + count(Endpoint::HotSkuOrder, true),
            failed_otherwise: count(Endpoint::HotSkuAdd, false)
                + count(Endpoint::HotSkuOrder, false),
            orders: recorder
                .orders
                .iter()
                .filter(|(endpoint, _)| *endpoint == Endpoint::HotSkuOrder)
                .map(|(_, id)| id.clone())
                .collect(),
        }
    }

    /// Units sold must equal the stock decrement, never exceed the stock, and every confirmed
    /// order id must be distinct.
    pub fn check(&self) -> Check {
        let placed = self.orders.len() as i64;
        let distinct = self.orders.iter().collect::<BTreeSet<_>>().len() as i64;
        let (before, after) = (self.stock_before, self.stock_after);
        let sold_out_expected = self.buyers - self.failed_otherwise >= before;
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
                "product": self.product, "datasetStock": self.dataset_stock, "stockReset": self.stock_reset,
                "stockBefore": before, "stockAfter": after, "buyers": self.buyers,
                "ordersPlaced": placed, "distinctOrderIds": distinct, "refusedForStock": self.refused_for_stock,
                "failedOtherwise": self.failed_otherwise,
                "oversold": placed > before || after < 0,
                "rule": "ordersPlaced == stockBefore - stockAfter, no duplicate order ids, sold out when competing buyers >= stock",
            })),
        }
    }
}

/// Every confirmed order id must be distinct, also across the clients of a common run.
pub fn unique_orders(ids: &[String]) -> Check {
    let (all, distinct) = (ids.len(), ids.iter().collect::<BTreeSet<_>>().len());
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
    /// Set when this process is one of several clients.
    pub client: Option<Share>,
}

fn endpoints(
    recorder: &mut Recorder,
) -> (
    BTreeMap<String, EndpointResult>,
    BTreeMap<String, BTreeMap<String, u64>>,
) {
    let (mut results, mut errors) = (BTreeMap::new(), BTreeMap::new());
    for (endpoint, samples) in recorder.endpoints.iter_mut() {
        // One client alone cannot tell its own limit from the server's: its summary covers every answer.
        samples.latencies_us.append(&mut samples.limited_us);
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
    let orders: Vec<String> = std::mem::take(&mut outcome.recorder.orders)
        .into_iter()
        .map(|(_, id)| id)
        .collect();
    let mut checks = vec![unique_orders(&orders)];
    let client = meta.client.map(|share| ClientPart {
        index: share.index,
        of: share.of,
        address: outcome.address.clone(),
        start_at: share.start_at,
        policy: outcome.recorder.client_policy.take(),
        limited: std::mem::take(&mut outcome.recorder.limited),
        latencies_us: outcome
            .recorder
            .endpoints
            .iter()
            .map(|(endpoint, samples)| (endpoint.label().to_owned(), samples.latencies_us.clone()))
            .collect(),
        orders,
        hot_sku: outcome.hot_sku.take(),
    });
    // Other clients sell from the same stock, so only the merged run can judge it.
    checks.extend(outcome.hot_sku.take().map(|hot| hot.check()));
    let (endpoints, errors) = endpoints(&mut outcome.recorder);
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
        error_reasons: std::mem::take(&mut outcome.recorder.reasons),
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
        client,
        clients: Vec::new(),
        host: None,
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
        let hot_sku = |recorder: &Recorder, id: &str, stock, before, after, reset| {
            HotSku::observe(recorder, id, stock, before, after, reset).check()
        };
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
