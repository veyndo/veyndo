//! GraphQL deployment settings (validated at startup, only able to tighten the reviewed limits) and process counters.
use serde_json::{Value, json};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Which GraphQL endpoints this process serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Surfaces {
    Both,
    Storefront,
    Merchant,
    Off,
}
impl Surfaces {
    pub(crate) fn storefront(self) -> bool {
        matches!(self, Self::Both | Self::Storefront)
    }
    pub(crate) fn merchant(self) -> bool {
        matches!(self, Self::Both | Self::Merchant)
    }
    fn name(self) -> &'static str {
        match self {
            Self::Both => "on",
            Self::Storefront => "storefront",
            Self::Merchant => "merchant",
            Self::Off => "off",
        }
    }
}

/// `GRAPHQL`, `GRAPHQL_INTROSPECTION`, `GRAPHQL_MAX_DEPTH`, `GRAPHQL_MAX_COMPLEXITY`, `GRAPHQL_MAX_CALLS`.
#[derive(Debug, PartialEq)]
pub(crate) struct Settings {
    pub(crate) surfaces: Surfaces,
    pub(crate) introspection: bool,
    pub(crate) depth: usize,
    pub(crate) complexity: usize,
    pub(crate) calls: usize,
}
impl Settings {
    /// Every value is optional; an invalid one stops startup instead of serving with a guessed limit.
    pub(crate) fn parse(var: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let limit = |key: &str, max: usize, min: usize| -> Result<usize, String> {
            match var(key) {
                None => Ok(max),
                Some(text) => text
                    .trim()
                    .parse::<usize>()
                    .ok()
                    .filter(|n| (min..=max).contains(n))
                    .ok_or(format!("{key} must be an integer between {min} and {max}")),
            }
        };
        let surfaces = match var("GRAPHQL").as_deref().map(str::trim) {
            None | Some("on") => Surfaces::Both,
            Some("storefront") => Surfaces::Storefront,
            Some("merchant") => Surfaces::Merchant,
            Some("off") => Surfaces::Off,
            Some(_) => return Err("GRAPHQL must be on, storefront, merchant or off".into()),
        };
        let introspection = match var("GRAPHQL_INTROSPECTION").as_deref().map(str::trim) {
            None | Some("on") => true,
            Some("off") => false,
            Some(_) => return Err("GRAPHQL_INTROSPECTION must be on or off".into()),
        };
        Ok(Self {
            surfaces,
            introspection,
            depth: limit("GRAPHQL_MAX_DEPTH", super::MAX_DEPTH, 3)?,
            complexity: limit("GRAPHQL_MAX_COMPLEXITY", super::MAX_COMPLEXITY, 100)?,
            calls: limit("GRAPHQL_MAX_CALLS", super::MAX_CALLS, 1)?,
        })
    }
    fn view(&self) -> Value {
        json!({"surfaces":self.surfaces.name(),"introspection":self.introspection,
            "maxDepth":self.depth,"maxComplexity":self.complexity,"maxCalls":self.calls})
    }
}

static SETTINGS: LazyLock<Settings> = LazyLock::new(|| {
    Settings::parse(|key| std::env::var(key).ok()).unwrap_or_else(|error| panic!("{error}"))
});
/// The process settings; the router reads them while it is built, so a bad value stops startup.
pub(crate) fn settings() -> &'static Settings {
    &SETTINGS
}

/// Per-process counters, reported under `process.graphql` of the platform infrastructure view.
#[derive(Default)]
pub(crate) struct Metrics {
    storefront: AtomicU64,
    merchant: AtomicU64,
    mutations: AtomicU64,
    refused: AtomicU64,
    failed: AtomicU64,
    internal: AtomicU64,
    limited: AtomicU64,
    exhausted: AtomicU64,
    delegated: AtomicU64,
}
static METRICS: LazyLock<Metrics> = LazyLock::new(Metrics::default);
pub(crate) fn metrics() -> &'static Metrics {
    &METRICS
}

/// What one executed request contributes to the counters.
pub(crate) struct Outcome {
    pub(crate) merchant: bool,
    pub(crate) mutation: bool,
    pub(crate) delegated: usize,
    /// Kinds of the response's errors (`validation_error`, `internal_error`, …); `limit` for refused documents.
    pub(crate) errors: Vec<String>,
}
impl Metrics {
    /// A request refused before execution: no single request, a GET mutation, a disabled endpoint.
    pub(crate) fn refused(&self) {
        self.refused.fetch_add(1, Relaxed);
    }
    pub(crate) fn record(&self, outcome: &Outcome) {
        let surface = if outcome.merchant {
            &self.merchant
        } else {
            &self.storefront
        };
        surface.fetch_add(1, Relaxed);
        if outcome.mutation {
            self.mutations.fetch_add(1, Relaxed);
        }
        self.delegated.fetch_add(outcome.delegated as u64, Relaxed);
        if !outcome.errors.is_empty() {
            self.failed.fetch_add(1, Relaxed);
        }
        for kind in &outcome.errors {
            match kind.as_str() {
                "internal_error" => &self.internal,
                "limit" => &self.limited,
                "quota_exceeded" => &self.exhausted,
                _ => continue,
            }
            .fetch_add(1, Relaxed);
        }
    }
    pub(crate) fn snapshot(&self) -> Value {
        let n = |c: &AtomicU64| c.load(Relaxed);
        json!({"settings":settings().view(),"storefrontRequests":n(&self.storefront),
            "merchantRequests":n(&self.merchant),"mutations":n(&self.mutations),"refused":n(&self.refused),
            "requestsWithErrors":n(&self.failed),"internalErrors":n(&self.internal),
            "limitRejections":n(&self.limited),"callBudgetExhausted":n(&self.exhausted),
            "delegatedCalls":n(&self.delegated)})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(pairs: &[(&str, &str)]) -> Result<Settings, String> {
        Settings::parse(|key| {
            pairs
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| (*v).to_owned())
        })
    }
    #[test]
    fn defaults_serve_both_with_the_reviewed_limits() {
        let s = parse(&[]).unwrap();
        assert_eq!(s.surfaces, Surfaces::Both);
        assert!(s.introspection);
        assert_eq!(
            (s.depth, s.complexity, s.calls),
            (
                super::super::MAX_DEPTH,
                super::super::MAX_COMPLEXITY,
                super::super::MAX_CALLS
            )
        );
    }
    #[test]
    fn limits_only_tighten_and_unknown_values_stop_startup() {
        let s = parse(&[
            ("GRAPHQL", "storefront"),
            ("GRAPHQL_MAX_DEPTH", "6"),
            ("GRAPHQL_INTROSPECTION", "off"),
        ])
        .unwrap();
        assert!(
            s.surfaces.storefront() && !s.surfaces.merchant() && !s.introspection && s.depth == 6
        );
        for bad in [
            ("GRAPHQL", "yes"),
            ("GRAPHQL_INTROSPECTION", "true"),
            ("GRAPHQL_MAX_DEPTH", "11"),
            ("GRAPHQL_MAX_COMPLEXITY", "50"),
            ("GRAPHQL_MAX_CALLS", "0"),
            ("GRAPHQL_MAX_CALLS", "x"),
        ] {
            assert!(parse(&[bad]).is_err(), "{bad:?}");
        }
        assert!(!parse(&[("GRAPHQL", "off")]).unwrap().surfaces.storefront());
    }
    #[test]
    fn counters_sort_error_kinds() {
        let m = Metrics::default();
        m.record(&Outcome {
            merchant: true,
            mutation: true,
            delegated: 3,
            errors: vec![
                "internal_error".into(),
                "limit".into(),
                "quota_exceeded".into(),
            ],
        });
        let v = m.snapshot();
        assert_eq!(v.get("merchantRequests"), Some(&json!(1)));
        assert_eq!(v.get("internalErrors"), Some(&json!(1)));
        assert_eq!(v.get("limitRejections"), Some(&json!(1)));
        assert_eq!(v.get("callBudgetExhausted"), Some(&json!(1)));
        assert_eq!(v.get("delegatedCalls"), Some(&json!(3)));
    }
}
