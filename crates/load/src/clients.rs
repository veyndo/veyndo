//! Joins the results of clients that drove one run together, each from its own address: the server's
//! capacity from every raw sample, and beside it what the per-client limit did to each client.
use crate::ops::RATE_LIMITED;
use crate::report::{
    Check, ClientPart, ClientSummary, EndpointResult, HotSku, Rates, RunResult, StreamSummary,
    details, summary, unique_orders,
};
use crate::runner::round;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// Largest share by which a client's admitted requests may miss what its announced limit allows.
/// Buckets refill continuously while requests arrive at random, so the count is never exact.
const LIMIT_TOLERANCE: f64 = 0.05;

fn same<T: PartialEq + std::fmt::Debug>(
    runs: &[(RunResult, ClientPart)],
    what: &str,
    value: impl Fn(&RunResult, &ClientPart) -> T,
) -> Result<(), String> {
    let first = value(&runs[0].0, &runs[0].1);
    for (run, client) in &runs[1..] {
        let other = value(run, client);
        if other != first {
            return Err(format!(
                "clients {} and {} did not drive one run: {what} {first:?} and {other:?}",
                runs[0].1.index, client.index
            ));
        }
    }
    Ok(())
}

fn distinct<T: Ord + std::fmt::Display>(
    runs: &[(RunResult, ClientPart)],
    what: &str,
    value: impl Fn(&RunResult, &ClientPart) -> T,
) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for (run, client) in runs {
        let value = value(run, client);
        if seen.contains(&value) {
            return Err(format!("two clients share the {what} {value}"));
        }
        seen.insert(value);
    }
    Ok(())
}

/// The clients in order, after checking that they are all parts of the same run.
fn parts(results: Vec<RunResult>) -> Result<Vec<(RunResult, ClientPart)>, String> {
    let mut runs = Vec::new();
    for mut run in results {
        let client = run.client.take().ok_or(format!(
            "run {} is not one client of a common run: start it with --client and --start-at",
            run.run_id
        ))?;
        runs.push((run, client));
    }
    runs.sort_by_key(|(_, client)| client.index);
    same(&runs, "server", |run, _| {
        (
            run.target.base_url.clone(),
            run.server.commit.clone(),
            run.server.version.clone(),
        )
    })?;
    same(&runs, "dataset", |run, _| run.dataset_id.clone())?;
    same(&runs, "profile", |run, _| {
        (run.profile.name.clone(), run.profile.duration_seconds)
    })?;
    same(&runs, "start", |_, client| client.start_at)?;
    same(&runs, "number of clients", |_, client| client.of)?;
    let (present, of) = (
        runs.iter().map(|(_, c)| c.index).collect::<Vec<_>>(),
        runs[0].1.of,
    );
    if present != (1..=of).collect::<Vec<_>>() {
        return Err(format!(
            "results of clients {present:?}, expected 1 to {of}"
        ));
    }
    distinct(&runs, "seed", |run, _| run.profile.seed)?;
    distinct(&runs, "address", |_, client| client.address.clone())?;
    Ok(runs)
}

/// Latency and errors of the requests the server worked on; limiter refusals belong to a client.
type Capacity = (
    BTreeMap<String, EndpointResult>,
    BTreeMap<String, BTreeMap<String, u64>>,
);

fn capacity(runs: &mut [(RunResult, ClientPart)]) -> Capacity {
    let mut errors: BTreeMap<String, BTreeMap<String, u64>> = BTreeMap::new();
    for (run, _) in runs.iter() {
        for (endpoint, classes) in &run.errors {
            for (class, count) in classes.iter().filter(|(class, _)| *class != RATE_LIMITED) {
                *errors
                    .entry(endpoint.clone())
                    .or_default()
                    .entry(class.clone())
                    .or_default() += count;
            }
        }
    }
    let mut endpoints: BTreeMap<String, (Vec<u32>, u64, bool)> = BTreeMap::new();
    for (run, client) in runs.iter_mut() {
        for (endpoint, result) in &run.endpoints {
            let entry = endpoints.entry(endpoint.clone()).or_default();
            entry
                .0
                .append(&mut client.latencies_us.remove(endpoint).unwrap_or_default());
            entry.1 += result.ok;
            entry.2 = result.expects_refusals;
        }
    }
    let results = endpoints
        .into_iter()
        .map(|(name, (mut latencies, ok, expects_refusals))| {
            let failed = errors
                .get(&name)
                .map_or(0, |classes| classes.values().sum());
            let samples = ok + failed;
            let result = EndpointResult {
                latency: summary(&mut latencies),
                samples,
                ok,
                errors: failed,
                error_rate: if samples == 0 {
                    0.0
                } else {
                    failed as f64 / samples as f64
                },
                expects_refusals,
            };
            (name, result)
        })
        .collect();
    (results, errors)
}

fn rates(runs: &[(RunResult, ClientPart)]) -> Rates {
    let mut streams: Vec<StreamSummary> = Vec::new();
    for stream in runs.iter().flat_map(|(run, _)| &run.rates.streams) {
        let Some(sum) = streams.iter_mut().find(|s| s.scenario == stream.scenario) else {
            streams.push(stream.clone());
            continue;
        };
        sum.planned_arrivals = round(sum.planned_arrivals + stream.planned_arrivals);
        sum.issued += stream.issued;
        sum.dropped += stream.dropped;
        sum.succeeded += stream.succeeded;
        sum.failed += stream.failed;
        sum.unfinished += stream.unfinished;
        sum.offered_per_second = round(sum.offered_per_second + stream.offered_per_second);
        sum.issued_per_second = round(sum.issued_per_second + stream.issued_per_second);
        sum.achieved_per_second = round(sum.achieved_per_second + stream.achieved_per_second);
        // Lags are not pooled: the worst client says whether the generators kept their schedule.
        sum.start_lag_p99_ms = sum.start_lag_p99_ms.max(stream.start_lag_p99_ms);
        sum.start_lag_max_ms = sum.start_lag_max_ms.max(stream.start_lag_max_ms);
    }
    let sum = |f: fn(&StreamSummary) -> f64| round(streams.iter().map(f).sum());
    Rates {
        offered_per_second: sum(|s| s.offered_per_second),
        issued_per_second: sum(|s| s.issued_per_second),
        achieved_per_second: sum(|s| s.achieved_per_second),
        generator_saturated: runs.iter().any(|(run, _)| run.rates.generator_saturated),
        unfinished_at_end: runs
            .iter()
            .map(|(run, _)| run.rates.unfinished_at_end)
            .sum(),
        streams,
    }
}

/// One race for one stock, seen by every client: orders add up, the last reading is the final stock.
fn hot_sku(runs: &[(RunResult, ClientPart)]) -> Option<Check> {
    let seen: Vec<&HotSku> = runs
        .iter()
        .filter_map(|(_, client)| client.hot_sku.as_ref())
        .collect();
    let first = *seen.first()?;
    let mut all = HotSku {
        stock_after: seen.iter().map(|h| h.stock_after).min().unwrap_or_default(),
        buyers: seen.iter().map(|h| h.buyers).sum(),
        refused_for_stock: seen.iter().map(|h| h.refused_for_stock).sum(),
        failed_otherwise: seen.iter().map(|h| h.failed_otherwise).sum(),
        orders: seen.iter().flat_map(|h| h.orders.clone()).collect(),
        ..first.clone()
    };
    all.stock_reset = seen.iter().any(|h| h.stock_reset);
    let mut check = all.check();
    let started: BTreeSet<i64> = seen.iter().map(|h| h.stock_before).collect();
    if started.len() > 1 || seen.len() != runs.len() {
        check.passed = false;
        check.details.insert(
            "startingStocks".into(),
            json!(seen.iter().map(|h| h.stock_before).collect::<Vec<_>>()),
        );
    }
    Some(check)
}

fn client_summary(run: &RunResult, client: &ClientPart) -> ClientSummary {
    let refused = |per_client: bool| -> u64 {
        client
            .limited
            .iter()
            .filter(|(name, _)| name.starts_with("client-") == per_client)
            .map(|(_, count)| count)
            .sum()
    };
    let requests = run.endpoints.values().map(|e| e.samples).sum();
    ClientSummary {
        index: client.index,
        address: client.address.clone(),
        seed: run.profile.seed,
        scale: run.profile.scale,
        requests,
        admitted: requests - refused(true) - refused(false),
        refused_by_client_limit: refused(true),
        refused_by_shop_limit: refused(false),
        elapsed_seconds: run.elapsed_seconds,
        policy: client.policy.clone(),
    }
}

/// Why a client's admissions contradict the limit the server announced, if they do. A limited client
/// must get its burst plus the refill: more means the limit leaks, less means it takes too much.
fn limit_violation(client: &ClientSummary, expected: bool, duration: f64) -> Option<String> {
    let name = format!("client {} ({})", client.index, client.address);
    if client.refused_by_client_limit == 0 {
        return expected.then(|| format!("{name} should have reached its limit and never did"));
    }
    if !expected {
        return Some(format!(
            "{name} was refused {} times by its own limit",
            client.refused_by_client_limit
        ));
    }
    let Some(policy) = &client.policy else {
        return Some(format!("{name} was refused without an announced limit"));
    };
    let (burst, rate) = (
        policy.limit as f64,
        policy.limit as f64 / policy.window_seconds.max(1) as f64,
    );
    let admitted = client.admitted as f64;
    let most = (burst + rate * client.elapsed_seconds) * (1.0 + LIMIT_TOLERANCE);
    let least = (burst + rate * duration) * (1.0 - LIMIT_TOLERANCE);
    (admitted > most || admitted < least).then(|| {
        format!("{name} got {admitted} requests through, its limit allows {least:.0} to {most:.0}")
    })
}

fn limits(clients: &[ClientSummary], expected: &BTreeSet<u32>, duration: f64) -> Vec<Check> {
    let violations: Vec<String> = clients
        .iter()
        .filter_map(|c| limit_violation(c, expected.contains(&c.index), duration))
        .collect();
    let by_shop: u64 = clients.iter().map(|c| c.refused_by_shop_limit).sum();
    vec![
        Check {
            name: "client-limits".into(),
            passed: violations.is_empty(),
            conclusive: None,
            details: details(
                json!({"expectedLimited": expected, "violations": violations,
                "rule": "exactly the expected clients are limited, each to burst + rate x time"}),
            ),
        },
        Check {
            name: "shop-limit".into(),
            passed: by_shop == 0,
            conclusive: None,
            details: details(json!({"refused": by_shop,
                "rule": "the shop's plan must not refuse requests, or the run measures the plan and not the server"})),
        },
    ]
}

/// One result for the whole run. `expected` names the clients that must reach their own limit.
pub fn merge(
    results: Vec<RunResult>,
    expected: &BTreeSet<u32>,
    host: Option<Value>,
) -> Result<RunResult, String> {
    let mut runs = parts(results)?;
    if let Some(unknown) = expected.iter().find(|i| **i == 0 || **i > runs[0].1.of) {
        return Err(format!("no client {unknown} in this run"));
    }
    let clients: Vec<ClientSummary> = runs.iter().map(|(r, c)| client_summary(r, c)).collect();
    let orders: Vec<String> = runs.iter().flat_map(|(_, c)| c.orders.clone()).collect();
    let mut checks = vec![unique_orders(&orders)];
    checks.extend(hot_sku(&runs));
    checks.extend(limits(
        &clients,
        expected,
        runs[0].0.profile.duration_seconds as f64,
    ));
    let rates = rates(&runs);
    let (endpoints, errors) = capacity(&mut runs);
    let elapsed = clients
        .iter()
        .map(|c| c.elapsed_seconds)
        .fold(0.0, f64::max);
    let scale = clients.iter().map(|c| c.scale).sum::<f64>() / clients.len() as f64;
    let hooks = runs.iter().flat_map(|(r, _)| r.hooks.clone()).collect();
    let mut reasons = BTreeMap::new();
    for (run, _) in &runs {
        for (class, reason) in &run.error_reasons {
            reasons.entry(class.clone()).or_insert(reason.clone());
        }
    }
    let mut merged = runs.swap_remove(0).0;
    merged.run_id = uuid::Uuid::new_v4().to_string();
    // The mean share scale: 1.0 when the clients together drove the committed profile.
    merged.profile.scale = round(scale);
    merged.elapsed_seconds = elapsed;
    merged.endpoints = endpoints;
    merged.errors = errors;
    merged.error_reasons = reasons;
    merged.rates = rates;
    merged.hooks = hooks;
    merged.correctness.passed = checks.iter().all(|c| c.passed);
    merged.correctness.checks = checks;
    merged.clients = clients;
    merged.host = host;
    Ok(merged)
}

/// The per-client table: what each client offered and what its own limit let through.
pub fn table(out: &mut String, run: &RunResult) {
    if run.clients.is_empty() {
        return;
    }
    let _ = writeln!(
        out,
        "\n{:<8} {:<16} {:>6} {:>9} {:>9} {:>15} {:>13}  per-client limit",
        "client", "address", "scale", "requests", "admitted", "client-limited", "shop-limited"
    );
    for client in &run.clients {
        let limit = client.policy.as_ref().map_or("not reached".into(), |p| {
            format!("{} requests per {} s", p.limit, p.window_seconds)
        });
        let _ = writeln!(
            out,
            "{:<8} {:<16} {:>6} {:>9} {:>9} {:>15} {:>13}  {limit}",
            client.index,
            client.address,
            client.scale,
            client.requests,
            client.admitted,
            client.refused_by_client_limit,
            client.refused_by_shop_limit,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::Policy;

    /// Client `index` of two, racing for `before` units; `orders` are its confirmed order ids.
    fn part(index: u32, orders: &[&str], stock: (i64, i64), limited: u64) -> RunResult {
        let (issued, elapsed) = (400 + limited, 10.0);
        let mut run: RunResult = serde_json::from_value(json!({
            "schema": crate::report::RESULT_SCHEMA, "runId": format!("r{index}"), "startedAt": "t",
            "harness": {"version": "0", "commit": null},
            "target": {"baseUrl": "http://203.0.113.3:8787", "environment": "local"},
            "server": {"commit": "c", "version": "0"},
            "datasetId": "d", "dataset": {"id": "d", "size": null, "description": null},
            "profile": {"name": "p", "description": "", "durationSeconds": 10, "scale": 1.0, "seed": index},
            "elapsedSeconds": elapsed,
            "endpoints": {"product-list": {"samples": issued, "ok": 399, "errors": limited + 1, "p50Ms": 1.0,
                "p95Ms": 1.0, "p99Ms": 1.0, "maxMs": 1.0, "meanMs": 1.0, "errorRate": 0.5,
                "expectsRefusals": false}},
            "errors": {"product-list": {"timeout": 1}},
            "rates": {"offeredPerSecond": 40.0, "issuedPerSecond": 40.0, "achievedPerSecond": 39.9,
                "generatorSaturated": false, "unfinishedAtEnd": 0, "streams": [{"scenario": "browse",
                "description": "", "plannedArrivals": 400.0, "issued": issued, "dropped": 0,
                "succeeded": 399, "failed": 1, "unfinished": 0, "offeredPerSecond": 40.0,
                "issuedPerSecond": 40.0, "achievedPerSecond": 39.9, "startLagP99Ms": f64::from(index),
                "startLagMaxMs": 3.0}]},
            "skipped": [], "hooks": [], "correctness": {"passed": true, "checks": []}
        }))
        .unwrap();
        let orders: Vec<String> = orders.iter().map(|id| (*id).to_owned()).collect();
        let latency = if index == 1 { 1_000 } else { 9_000 };
        run.client = Some(ClientPart {
            index,
            of: 2,
            address: format!("203.0.113.{}", 10 + index),
            start_at: 5.0,
            policy: None,
            limited: BTreeMap::new(),
            latencies_us: BTreeMap::from([("product-list".into(), vec![latency; 400])]),
            orders: orders.clone(),
            hot_sku: Some(HotSku {
                product: "h".into(),
                dataset_stock: stock.0,
                stock_reset: false,
                stock_before: stock.0,
                stock_after: stock.1,
                buyers: 5,
                refused_for_stock: 5 - orders.len() as i64,
                failed_otherwise: 0,
                orders,
            }),
        });
        if limited > 0 {
            run.errors
                .get_mut("product-list")
                .unwrap()
                .insert(RATE_LIMITED.into(), limited);
            let client = run.client.as_mut().unwrap();
            client.limited.insert("client-store".into(), limited);
            // 120 at once and 30 per second: 420 requests in ten seconds.
            client.policy = Policy::parse("120;w=4;name=\"client-store\"");
        }
        run
    }

    fn failed(run: &RunResult) -> Vec<&str> {
        run.correctness
            .checks
            .iter()
            .filter(|c| !c.passed)
            .map(|c| c.name.as_str())
            .collect()
    }

    fn expect(clients: &[u32]) -> BTreeSet<u32> {
        clients.iter().copied().collect()
    }

    #[test]
    fn a_race_of_two_clients_is_one_result() {
        // The first client read the stock while the other one was still buying.
        let mut runs = vec![part(2, &["c"], (3, 0), 0), part(1, &["a", "b"], (3, 1), 0)];
        let reason = ("hot-sku-order http-409".into(), "Insufficient stock".into());
        runs[0].error_reasons.extend([reason]);
        let merged = merge(runs, &expect(&[]), Some(json!({"cpus": 8}))).unwrap();
        assert_eq!(
            merged.error_reasons["hot-sku-order http-409"],
            "Insufficient stock"
        );
        assert!(failed(&merged).is_empty(), "{:?}", merged.correctness);
        let list = &merged.endpoints["product-list"];
        assert_eq!((list.samples, list.ok, list.errors), (800, 798, 2));
        // Percentiles come from all raw samples, not from an average of two summaries.
        assert_eq!((list.latency.p50_ms, list.latency.p95_ms), (1.0, 9.0));
        let stream = &merged.rates.streams[0];
        assert_eq!((stream.issued, stream.start_lag_p99_ms), (800, 2.0));
        assert_eq!(merged.rates.offered_per_second, 80.0);
        assert_eq!(merged.clients.len(), 2);
        assert_eq!(merged.host, Some(json!({"cpus": 8})));
        assert!(merged.client.is_none());
    }

    #[test]
    fn wrong_stock_and_repeated_orders_across_clients_fail() {
        let merged = |a: RunResult, b: RunResult| merge(vec![a, b], &expect(&[]), None).unwrap();
        // Both clients were told that they bought the same order.
        let repeated = merged(part(1, &["a", "b"], (3, 0), 0), part(2, &["b"], (3, 0), 0));
        assert_eq!(failed(&repeated), ["unique-order-ids", "hot-sku"]);
        // Each client alone looks consistent; together they sold four of three units.
        let oversold = merged(
            part(1, &["a", "b"], (3, 0), 0),
            part(2, &["c", "d"], (3, 0), 0),
        );
        assert_eq!(failed(&oversold), ["hot-sku"]);
        // The stock fell further than the orders explain.
        let lost = merged(part(1, &["a"], (3, 0), 0), part(2, &["b"], (3, 0), 0));
        assert_eq!(failed(&lost), ["hot-sku"]);
        // One client started after the race had begun.
        let late = merged(part(1, &["a", "b"], (3, 0), 0), part(2, &["c"], (2, 0), 0));
        assert_eq!(failed(&late), ["hot-sku"]);
    }

    #[test]
    fn only_the_expected_client_may_be_limited_and_to_exactly_its_limit() {
        let runs = |limited| {
            vec![
                part(1, &["a", "b"], (3, 0), 0),
                part(2, &["c"], (3, 0), limited),
            ]
        };
        // 120 at once plus 30/s for ten seconds is 420; 400 got through.
        let merged = merge(runs(50), &expect(&[2]), None).unwrap();
        assert!(failed(&merged).is_empty(), "{:?}", merged.correctness);
        let noisy = &merged.clients[1];
        assert_eq!(
            (
                noisy.requests,
                noisy.admitted,
                noisy.refused_by_client_limit
            ),
            (450, 400, 50)
        );
        // Its refusals say nothing about the server.
        assert_eq!(merged.endpoints["product-list"].errors, 2);
        assert_eq!(merged.endpoints["product-list"].samples, 800);
        assert!(!merged.errors["product-list"].contains_key(RATE_LIMITED));
        // Limited without being expected, or expected and never limited.
        for (limited, expected) in [(50, &[][..]), (0, &[2][..]), (50, &[1, 2][..])] {
            let merged = merge(runs(limited), &expect(expected), None).unwrap();
            assert_eq!(failed(&merged), ["client-limits"], "{limited} {expected:?}");
        }
        // A limit that lets more or less through than announced.
        for limit in [40, 400] {
            let mut leaking = runs(50);
            let client = leaking[1].client.as_mut().unwrap();
            client.policy.as_mut().unwrap().limit = limit;
            let merged = merge(leaking, &expect(&[2]), None).unwrap();
            assert_eq!(failed(&merged), ["client-limits"], "{limit}");
        }
        // The shop's plan refused requests: that is no server capacity either.
        let mut shop = runs(50);
        let client = shop[1].client.as_mut().unwrap();
        client.limited.insert("shop-store".into(), 1);
        let merged = merge(shop, &expect(&[2]), None).unwrap();
        assert_eq!(failed(&merged), ["shop-limit"]);
        assert!(merge(runs(50), &expect(&[3]), None).is_err());
    }

    #[test]
    fn results_that_are_not_one_run_are_refused() {
        type Change = fn(&mut RunResult);
        let cases: [(&str, Change); 8] = [
            ("not one client", |r| r.client = None),
            ("expected 1 to 2", |r| r.client.as_mut().unwrap().index = 3),
            ("number of clients", |r| r.client.as_mut().unwrap().of = 3),
            ("start", |r| r.client.as_mut().unwrap().start_at = 6.0),
            ("address", |r| {
                r.client.as_mut().unwrap().address = "203.0.113.11".into()
            }),
            ("seed", |r| r.profile.seed = 1),
            ("server", |r| r.server.commit = Some("other".into())),
            ("profile", |r| r.profile.name = "other".into()),
        ];
        for (message, change) in cases {
            let mut second = part(2, &["c"], (3, 0), 0);
            change(&mut second);
            let runs = vec![part(1, &["a", "b"], (3, 0), 0), second];
            let error = merge(runs, &expect(&[]), None).unwrap_err();
            assert!(error.contains(message), "{message}: {error}");
        }
        let alone = vec![part(1, &["a"], (3, 2), 0)];
        assert!(merge(alone, &expect(&[]), None).is_err());
    }
}
