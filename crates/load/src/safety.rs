//! Target guard: local by address, staging only by explicit declaration, production only read-only and slow.
use crate::config::{Dataset, Profile, Scenario};
use std::collections::BTreeMap;
use std::net::Ipv4Addr;

/// Hosts that serve real shops. A run against them must be declared `production`.
const PRODUCTION_HOSTS: &[&str] = &["veyndo.ai", "vendune"];
/// Ceiling for a production run: total arrivals per second and wall-clock seconds.
pub const PRODUCTION_MAX_RATE: f64 = 5.0;
pub const PRODUCTION_MAX_SECONDS: u64 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Environment {
    Local,
    Staging,
    Production,
}

impl Environment {
    pub fn name(self) -> &'static str {
        match self {
            Environment::Local => "local",
            Environment::Staging => "staging",
            Environment::Production => "production",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "local" => Ok(Environment::Local),
            "staging" => Ok(Environment::Staging),
            "production" => Ok(Environment::Production),
            other => Err(format!(
                "unknown environment {other}: local, staging or production"
            )),
        }
    }
}

/// Lower-case host of an http(s) URL without credentials, path or query.
pub fn host(base_url: &str) -> Result<String, String> {
    let rest = base_url
        .strip_prefix("http://")
        .or_else(|| base_url.strip_prefix("https://"))
        .ok_or("base URL must start with http:// or https://")?;
    let authority = rest.split('/').next().unwrap_or_default();
    if authority.contains('@') {
        return Err("base URL must not contain credentials".into());
    }
    if rest.contains('?') || rest.contains('#') || rest.trim_end_matches('/').contains('/') {
        return Err("base URL must be an origin without path or query".into());
    }
    let host = if let Some(v6) = authority.strip_prefix('[') {
        v6.split(']').next().unwrap_or_default().to_owned()
    } else {
        authority.split(':').next().unwrap_or_default().to_owned()
    };
    if host.is_empty() {
        return Err("base URL has no host".into());
    }
    Ok(host.to_ascii_lowercase())
}

fn loopback(host: &str) -> bool {
    host == "localhost" || host == "127.0.0.1" || host == "::1" || host.ends_with(".localhost")
}

/// The documentation ranges of RFC 5737 (192.0.2.0/24, 198.51.100.0/24, 203.0.113.0/24) belong to no
/// Internet host: only a network created for a test, such as `scripts/load_network.py`, answers there.
/// The server counts them as public buyer addresses, unlike private ones, so per-client limits apply.
fn documentation_address(host: &str) -> bool {
    host.parse::<Ipv4Addr>()
        .is_ok_and(|ip| ip.is_documentation())
}

fn production_host(host: &str) -> bool {
    PRODUCTION_HOSTS
        .iter()
        .any(|p| host == *p || host.ends_with(&format!(".{p}")) || host.contains(p))
}

/// Decides the environment of a target. Loopback and documentation addresses are local; everything else needs a declaration
/// that agrees with the host: staging hosts carry "staging", production hosts are never staging.
pub fn classify(base_url: &str, declared: Option<Environment>) -> Result<Environment, String> {
    let host = host(base_url)?;
    if loopback(&host) || documentation_address(&host) {
        return match declared {
            None | Some(Environment::Local) => Ok(Environment::Local),
            Some(other) => Err(format!("{host} is local but declared {}", other.name())),
        };
    }
    match declared {
        None | Some(Environment::Local) => Err(format!(
            "{host} is not loopback: declare --environment staging (or production with its guard)"
        )),
        Some(Environment::Staging) if production_host(&host) || !host.contains("staging") => Err(
            format!("{host} is not a staging host (staging hosts contain \"staging\")"),
        ),
        Some(environment) => Ok(environment),
    }
}

/// A production run needs the explicit flag, anonymous storefront reads only, no hooks or
/// correctness writes, at most `PRODUCTION_MAX_RATE` arrivals per second and a short duration.
pub fn admit(
    environment: Environment,
    allow_production: bool,
    profile: &Profile,
    scenarios: &BTreeMap<String, Scenario>,
    dataset: &Dataset,
    scale: f64,
    duration: u64,
) -> Result<(), String> {
    if dataset.local_only && environment != Environment::Local {
        return Err(format!("dataset {} is local-only", dataset.id));
    }
    if environment != Environment::Production {
        return if allow_production {
            Err("--allow-production given for a non-production target".into())
        } else {
            Ok(())
        };
    }
    if !allow_production {
        return Err("production target requires --allow-production".into());
    }
    let writes = profile
        .streams
        .iter()
        .filter(|s| !scenarios[&s.scenario].public_read())
        .map(|s| s.scenario.as_str())
        .collect::<Vec<_>>();
    if !writes.is_empty() {
        return Err(format!(
            "production allows storefront reads only; refused: {writes:?}"
        ));
    }
    if !profile.hooks.is_empty() || !profile.correctness.is_empty() {
        return Err("production runs allow no disruption hooks or correctness writes".into());
    }
    let rate = profile.peak_rate() * scale;
    if rate > PRODUCTION_MAX_RATE {
        return Err(format!(
            "production rate {rate:.1}/s exceeds {PRODUCTION_MAX_RATE}/s; lower --scale"
        ));
    }
    if duration > PRODUCTION_MAX_SECONDS {
        return Err(format!(
            "production runs last at most {PRODUCTION_MAX_SECONDS}s"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Endpoint, Hook, Mode, Step, Stream};

    fn scenario(name: &str, endpoint: Endpoint) -> Scenario {
        Scenario {
            schema: crate::config::SCENARIO_SCHEMA.into(),
            name: name.into(),
            description: String::new(),
            read_only: endpoint.read_only(),
            mode: Mode::Pick,
            steps: vec![Step {
                endpoint,
                weight: 1,
            }],
        }
    }

    fn profile(scenario: &str, rate: f64) -> Profile {
        Profile {
            schema: crate::config::PROFILE_SCHEMA.into(),
            name: "p".into(),
            description: String::new(),
            duration_seconds: 60,
            streams: vec![Stream {
                scenario: scenario.into(),
                rate,
                ramp_from: None,
                ramp_seconds: 0,
                start_seconds: 0,
                total: None,
                arrivals: Default::default(),
            }],
            hooks: vec![],
            correctness: vec![],
        }
    }

    fn dataset(local_only: bool) -> Dataset {
        serde_json::from_value(serde_json::json!({
            "schema": crate::config::DATASET_SCHEMA, "id": "d", "tenant": "t",
            "products": {"sample": ["a"]}, "localOnly": local_only
        }))
        .unwrap()
    }

    #[test]
    fn classification_follows_the_host() {
        use Environment::*;
        assert_eq!(classify("http://127.0.0.1:8787", None), Ok(Local));
        assert_eq!(classify("http://[::1]:8787/", None), Ok(Local));
        assert!(classify("http://127.0.0.1:8787", Some(Production)).is_err());
        assert_eq!(classify("http://203.0.113.3:8787", None), Ok(Local));
        assert!(classify("http://203.0.113.3:8787", Some(Production)).is_err());
        for private_or_real in [
            "10.0.0.3",
            "172.17.0.2",
            "203.0.114.3",
            "203.0.113.3.example.com",
        ] {
            assert!(classify(&format!("http://{private_or_real}:8787"), None).is_err());
        }
        assert!(classify("http://staging-core:8787", None).is_err());
        assert_eq!(
            classify("http://staging-core:8787", Some(Staging)),
            Ok(Staging)
        );
        assert!(classify("https://shop.veyndo.ai", Some(Staging)).is_err());
        assert!(classify("https://core.example.com", Some(Staging)).is_err());
        assert_eq!(
            classify("https://shop.veyndo.ai", Some(Production)),
            Ok(Production)
        );
        assert!(classify("https://user:pw@staging-core", Some(Staging)).is_err());
        assert!(classify("https://staging-core/api", Some(Staging)).is_err());
    }

    #[test]
    fn production_admits_only_slow_anonymous_reads() {
        let scenarios: BTreeMap<_, _> = [
            ("reads".to_owned(), scenario("reads", Endpoint::ProductList)),
            ("buy".to_owned(), scenario("buy", Endpoint::OrderPlace)),
            (
                "merchant".to_owned(),
                scenario("merchant", Endpoint::MerchantOrders),
            ),
        ]
        .into();
        let prod = Environment::Production;
        let reads = profile("reads", 2.0);
        assert!(admit(prod, false, &reads, &scenarios, &dataset(false), 1.0, 60).is_err());
        assert!(admit(prod, true, &reads, &scenarios, &dataset(false), 1.0, 60).is_ok());
        assert!(admit(prod, true, &reads, &scenarios, &dataset(false), 10.0, 60).is_err());
        assert!(admit(prod, true, &reads, &scenarios, &dataset(false), 1.0, 3600).is_err());
        assert!(admit(prod, true, &reads, &scenarios, &dataset(true), 1.0, 60).is_err());
        for writer in ["buy", "merchant"] {
            let p = profile(writer, 1.0);
            assert!(admit(prod, true, &p, &scenarios, &dataset(false), 1.0, 60).is_err());
        }
        let mut hooked = reads.clone();
        hooked.hooks.push(Hook {
            at_seconds: 1,
            name: "restart".into(),
        });
        assert!(admit(prod, true, &hooked, &scenarios, &dataset(false), 1.0, 60).is_err());
        let staging = Environment::Staging;
        assert!(admit(staging, true, &reads, &scenarios, &dataset(false), 1.0, 60).is_err());
        assert!(admit(staging, false, &reads, &scenarios, &dataset(true), 1.0, 60).is_err());
    }
}
