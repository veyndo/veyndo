//! The status light of a shop's measured traffic against the published objectives: server error share and mean latency of a window, free of I/O.
use serde::Serialize;
use veyndo_core::store::channel_metrics::Window;

/// Fewer calls than this in the window give no light: the sample says nothing yet.
pub const MIN_CALLS: i64 = 20;
/// Server error share (5xx / calls) above which the light is amber, and red.
pub const ERROR_WARN: f64 = 0.001;
pub const ERROR_BREACH: f64 = 0.01;
/// Mean latency (ms) above which the light is amber, and red. The storefront read objectives are
/// p95 40–120 ms (`fixtures/load/slos.json`); a mean above 120 ms means a large share of requests
/// missed them, a mean above 250 ms (the strictest p99 of search and checkout reads) that the
/// p99 objective cannot hold.
pub const LATENCY_WARN_MS: f64 = 120.0;
pub const LATENCY_BREACH_MS: f64 = 250.0;

/// The light of one shop.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Light {
    /// Too few calls in the window to judge.
    Idle,
    Healthy,
    Degraded,
    Breach,
}

/// Why the light is what it is; the operator sees the measured values next to the thresholds.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    pub light: Light,
    pub calls: i64,
    pub server_errors: i64,
    pub error_rate: Option<f64>,
    pub mean_ms: Option<f64>,
    pub max_ms: i64,
    pub throttled: i64,
    /// `errors`, `latency` or both when the light is not healthy.
    pub reasons: Vec<&'static str>,
}

/// Classifies one window. Client errors (4xx) and throttled requests do not count against the
/// objectives: they are refusals of bad or excess input, not failures of the service.
pub fn classify(w: &Window) -> Health {
    let error_rate = (w.calls > 0).then(|| w.server_errors as f64 / w.calls as f64);
    let mean_ms = (w.timed_calls > 0).then(|| w.total_ms as f64 / w.timed_calls as f64);
    let mut reasons = Vec::new();
    let mut light = Light::Healthy;
    if w.calls < MIN_CALLS {
        light = Light::Idle;
    } else {
        let level = |value: Option<f64>, warn: f64, breach: f64| match value {
            Some(v) if v > breach => Light::Breach,
            Some(v) if v > warn => Light::Degraded,
            _ => Light::Healthy,
        };
        for (reason, l) in [
            ("errors", level(error_rate, ERROR_WARN, ERROR_BREACH)),
            (
                "latency",
                level(mean_ms, LATENCY_WARN_MS, LATENCY_BREACH_MS),
            ),
        ] {
            if l != Light::Healthy {
                reasons.push(reason);
            }
            if l == Light::Breach || (l == Light::Degraded && light == Light::Healthy) {
                light = l;
            }
        }
    }
    Health {
        light,
        calls: w.calls,
        server_errors: w.server_errors,
        error_rate,
        mean_ms,
        max_ms: w.max_ms,
        throttled: w.throttled,
        reasons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(calls: i64, server: i64, total_ms: i64) -> Window {
        Window {
            tenant: "a".into(),
            calls,
            failures: server,
            server_errors: server,
            throttled: 0,
            timed_calls: calls,
            total_ms,
            max_ms: 900,
        }
    }

    #[test]
    fn too_few_calls_give_no_judgement() {
        let h = classify(&window(19, 19, 19_000));
        assert_eq!(h.light, Light::Idle);
        assert!(h.reasons.is_empty());
    }

    #[test]
    fn server_errors_and_mean_latency_set_the_light() {
        assert_eq!(classify(&window(10_000, 0, 400_000)).light, Light::Healthy);
        assert_eq!(classify(&window(10_000, 10, 400_000)).light, Light::Healthy);
        let amber = classify(&window(10_000, 11, 400_000));
        assert_eq!(
            (amber.light, amber.reasons.clone()),
            (Light::Degraded, vec!["errors"])
        );
        assert_eq!(classify(&window(10_000, 101, 400_000)).light, Light::Breach);
        let slow = classify(&window(1_000, 0, 130_000));
        assert_eq!(
            (slow.light, slow.reasons.clone()),
            (Light::Degraded, vec!["latency"])
        );
        let both = classify(&window(1_000, 20, 300_000));
        assert_eq!(
            (both.light, both.reasons),
            (Light::Breach, vec!["errors", "latency"])
        );
    }

    #[test]
    fn client_errors_and_throttling_do_not_count_against_the_objectives() {
        let mut w = window(1_000, 0, 50_000);
        w.failures = 600;
        w.throttled = 300;
        assert_eq!(classify(&w).light, Light::Healthy);
    }
}
