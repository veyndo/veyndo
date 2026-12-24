//! Comparison: the SLO table of a run, regressions against a baseline run, and a CI exit status.
use crate::config::{Slo, Slos};
use crate::report::{EndpointResult, RunResult};
use std::collections::BTreeSet;
use std::fmt::Write;

pub struct Limits {
    /// Relative p95/p99 increase over the baseline that counts as a regression.
    pub threshold: f64,
    /// Absolute increase (ms) below which a change is noise, whatever its ratio.
    pub min_delta_ms: f64,
    /// Error share above which a non-refusal endpoint fails.
    pub max_error_rate: f64,
    /// Endpoints with fewer samples are reported but not judged.
    pub min_samples: u64,
    /// Latencies, error rates and regressions are only shown: a debug server or a busy machine says
    /// nothing about them. Stock, orders, limits and a saturated generator still decide.
    pub correctness_only: bool,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            threshold: 0.15,
            min_delta_ms: 2.0,
            max_error_rate: 0.01,
            min_samples: 20,
            correctness_only: false,
        }
    }
}

fn cell(value: Option<f64>) -> String {
    value.map_or("-".into(), |v| format!("{v:.1}"))
}

fn commit(run: &RunResult) -> &str {
    run.server.commit.as_deref().unwrap_or("unknown")
}

/// Status words of one endpoint; failures are appended to `failures`.
fn judge(
    name: &str,
    now: &EndpointResult,
    slo: Option<&Slo>,
    base: Option<&EndpointResult>,
    limits: &Limits,
    failures: &mut Vec<String>,
) -> Vec<String> {
    if now.samples < limits.min_samples {
        return vec!["too few samples".into()];
    }
    let mut status = Vec::new();
    let latency = &now.latency;
    if let Some(slo) = slo
        && (latency.p95_ms > slo.p95 || latency.p99_ms > slo.p99)
    {
        status.push("SLO breach".into());
        failures.push(format!(
            "{name}: SLO breach ({} p95/p99 {}/{} ms)",
            slo.label, slo.p95, slo.p99
        ));
    }
    if !now.expects_refusals && now.error_rate > limits.max_error_rate {
        status.push("errors".into());
        failures.push(format!("{name}: error rate {:.2}%", now.error_rate * 100.0));
    }
    if let Some(base) = base {
        let pairs = [
            ("p95", latency.p95_ms, base.latency.p95_ms),
            ("p99", latency.p99_ms, base.latency.p99_ms),
        ];
        for (key, now, was) in pairs {
            if now > was * (1.0 + limits.threshold) && now - was > limits.min_delta_ms {
                status.push(format!("{key} regression"));
                failures.push(format!("{name}: {key} {was:.1} → {now:.1} ms"));
            }
        }
    }
    status
}

fn header(out: &mut String, current: &RunResult, baseline: Option<&RunResult>) {
    let _ = writeln!(
        out,
        "run {} · profile {} · dataset {} · server {}",
        current.run_id,
        current.profile.name,
        current.dataset_id,
        commit(current)
    );
    if let Some(base) = baseline {
        let _ = writeln!(
            out,
            "baseline {} · dataset {} · server {}",
            base.run_id,
            base.dataset_id,
            commit(base)
        );
        if base.dataset_id != current.dataset_id || base.profile.name != current.profile.name {
            let _ = writeln!(
                out,
                "warning: baseline used another dataset or profile; deltas are not like for like"
            );
        }
    }
    let _ = writeln!(
        out,
        "\n{:<18} {:>8} {:>9} {:>9} {:>9} {:>9} {:>9} {:>7}  status",
        "endpoint", "samples", "p95 ms", "SLO p95", "p99 ms", "SLO p99", "base p95", "errors"
    );
}

fn footer(out: &mut String, current: &RunResult, failures: &mut Vec<String>) {
    let rates = &current.rates;
    if !current.error_reasons.is_empty() {
        let _ = writeln!(out);
    }
    for (class, reason) in &current.error_reasons {
        let _ = writeln!(out, "first {class}: {reason}");
    }
    crate::clients::table(out, current);
    let _ = writeln!(
        out,
        "\noffered {}/s · issued {}/s · achieved {}/s",
        rates.offered_per_second, rates.issued_per_second, rates.achieved_per_second
    );
    if rates.generator_saturated {
        failures.push("generator dropped arrivals: measurement invalid, raise --max-in-flight or use a larger job".into());
    }
    for check in &current.correctness.checks {
        let state = match (check.passed, check.conclusive) {
            (false, _) => "FAILED",
            (true, Some(false)) => "inconclusive (fewer competing buyers than units)",
            (true, _) => "passed",
        };
        let _ = writeln!(out, "correctness {}: {state}", check.name);
        if !check.passed {
            failures.push(format!(
                "correctness {} failed: {:?}",
                check.name, check.details
            ));
        } else if check.conclusive == Some(false) {
            failures.push(format!(
                "correctness {} inconclusive: the sell-out race did not happen",
                check.name
            ));
        }
    }
    for skipped in &current.skipped {
        let _ = writeln!(out, "skipped {}: {}", skipped.scenario, skipped.reason);
    }
}

/// Returns the printable report and the failures; an empty failure list means exit 0.
pub fn compare(
    current: &RunResult,
    baseline: Option<&RunResult>,
    slos: &Slos,
    limits: &Limits,
) -> (String, Vec<String>) {
    let (mut out, mut failures) = (String::new(), Vec::new());
    header(&mut out, current, baseline);
    let names: BTreeSet<&String> = current
        .endpoints
        .keys()
        .chain(slos.endpoints.keys())
        .collect();
    for name in names {
        let Some(now) = current.endpoints.get(name) else {
            let _ = writeln!(out, "{name:<18} {:>8}  not measured", 0);
            continue;
        };
        let slo = slos.endpoints.get(name);
        let base = baseline.and_then(|b| b.endpoints.get(name));
        let status = judge(name, now, slo, base, limits, &mut failures);
        let _ = writeln!(
            out,
            "{name:<18} {:>8} {:>9} {:>9} {:>9} {:>9} {:>9} {:>6.2}%  {}",
            now.samples,
            cell(Some(now.latency.p95_ms)),
            cell(slo.map(|s| s.p95)),
            cell(Some(now.latency.p99_ms)),
            cell(slo.map(|s| s.p99)),
            cell(base.map(|b| b.latency.p95_ms)),
            now.error_rate * 100.0,
            if status.is_empty() {
                "ok".to_owned()
            } else {
                status.join(", ")
            },
        );
    }
    if limits.correctness_only {
        for shown in failures.drain(..) {
            let _ = writeln!(out, "not judged: {shown}");
        }
    }
    footer(&mut out, current, &mut failures);
    (out, failures)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn slos() -> Slos {
        serde_json::from_value(json!({"schema": crate::config::SLO_SCHEMA, "endpoints": {
            "product-list": {"label": "Product list", "p95": 50.0, "p99": 100.0}}}))
        .unwrap()
    }

    fn run(p95: f64, p99: f64, error_rate: f64) -> RunResult {
        serde_json::from_value(json!({
            "schema": crate::report::RESULT_SCHEMA, "runId": "r", "startedAt": "t",
            "harness": {"version": "0", "commit": null},
            "target": {"baseUrl": "http://127.0.0.1", "environment": "local"},
            "server": {"commit": "c", "version": "0"},
            "datasetId": "d", "dataset": {"id": "d", "size": null, "description": null},
            "profile": {"name": "p", "description": "", "durationSeconds": 1, "scale": 1.0, "seed": 1},
            "elapsedSeconds": 1.0,
            "endpoints": {"product-list": {"samples": 100, "ok": 100, "errors": 0, "p50Ms": 1.0,
                "p95Ms": p95, "p99Ms": p99, "maxMs": p99, "meanMs": 1.0,
                "errorRate": error_rate, "expectsRefusals": false}},
            "errors": {},
            "rates": {"offeredPerSecond": 1.0, "issuedPerSecond": 1.0, "achievedPerSecond": 1.0,
                "generatorSaturated": false, "unfinishedAtEnd": 0, "streams": []},
            "skipped": [], "hooks": [],
            "correctness": {"passed": true, "checks": [{"name": "unique-order-ids", "passed": true}]}
        }))
        .unwrap()
    }

    #[test]
    fn within_slo_and_baseline_passes() {
        let (_, failures) = compare(
            &run(40.0, 80.0, 0.0),
            Some(&run(39.0, 79.0, 0.0)),
            &slos(),
            &Limits::default(),
        );
        assert!(failures.is_empty(), "{failures:?}");
    }

    #[test]
    fn slo_breach_regression_errors_and_correctness_fail() {
        let limits = Limits::default();
        assert_eq!(
            compare(&run(60.0, 80.0, 0.0), None, &slos(), &limits)
                .1
                .len(),
            1
        );
        let (_, failures) = compare(
            &run(45.0, 80.0, 0.0),
            Some(&run(30.0, 80.0, 0.0)),
            &slos(),
            &limits,
        );
        assert!(failures.iter().any(|f| f.contains("p95")), "{failures:?}");
        assert_eq!(
            compare(&run(40.0, 80.0, 0.05), None, &slos(), &limits)
                .1
                .len(),
            1
        );
        let mut broken = run(40.0, 80.0, 0.0);
        broken.correctness.checks[0].passed = false;
        assert_eq!(compare(&broken, None, &slos(), &limits).1.len(), 1);
        let correctness_only = Limits {
            correctness_only: true,
            ..Limits::default()
        };
        let (text, failures) = compare(&run(60.0, 80.0, 0.05), None, &slos(), &correctness_only);
        assert!(failures.is_empty(), "{failures:?}");
        assert_eq!(text.matches("not judged: product-list").count(), 2);
        assert_eq!(
            compare(&broken, None, &slos(), &correctness_only).1.len(),
            1
        );
        let mut inconclusive = run(40.0, 80.0, 0.0);
        inconclusive.correctness.checks[0].conclusive = Some(false);
        assert_eq!(compare(&inconclusive, None, &slos(), &limits).1.len(), 1);
        // A 1 ms change is noise even when it is a large ratio.
        assert!(
            compare(
                &run(2.0, 3.0, 0.0),
                Some(&run(1.0, 2.0, 0.0)),
                &slos(),
                &limits
            )
            .1
            .is_empty()
        );
    }
}
