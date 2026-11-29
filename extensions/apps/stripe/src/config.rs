//! Operator configuration of the Stripe service per payment environment: keys, RPC credential, public origin, Connect mode and platform fee; tenants never choose any of it.
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The pinned Stripe API version every request sends; a deliberate upgrade changes it in one place.
pub const STRIPE_API_VERSION: &str = "2025-09-30.clover";
const LIVE_API: &str = "https://api.stripe.com";
const LIVE_CONNECT: &str = "https://connect.stripe.com";

/// How merchants connect their Stripe account to the Veyndo platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Onboarding {
    /// Veyndo creates an Express account and sends the merchant through an Account Link.
    Express,
    /// Veyndo creates a Standard account and sends the merchant through an Account Link.
    Standard,
    /// The merchant authorizes an existing Standard account through Connect OAuth.
    OAuth,
}

/// The optional platform application fee on direct charges, chosen by the operator.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ApplicationFee {
    /// Proportional part in basis points of the charged amount (0..=10000).
    pub basis_points: u32,
    /// Fixed part per currency in the core's minor units of that currency.
    pub fixed_minor: BTreeMap<String, i64>,
}

/// One configured payment environment of the Stripe service.
#[derive(Clone, Debug)]
pub struct Environment {
    pub name: String,
    /// The bearer credential the core sends (its `PAYMENT_SERVICES` token) and the notification HMAC key.
    pub service_token: String,
    pub secret_key: String,
    pub publishable_key: String,
    /// Signing secrets of the platform and Connect webhook endpoints of this environment.
    pub webhook_secrets: Vec<String>,
    pub connect_client_id: Option<String>,
    pub onboarding: Onboarding,
    /// The commerce origin that receives signed notifications.
    pub core_url: String,
    /// The separate public origin and path prefix of this service's buyer and merchant pages.
    pub public_url: String,
    pub application_fee: ApplicationFee,
    pub refund_application_fee: bool,
    pub api_base: String,
    pub connect_base: String,
    pub statement_descriptor_suffix: Option<String>,
    /// Card features the platform is enabled for: `multicapture`, `incremental`, `extended`.
    pub card_features: Vec<String>,
}

/// The whole service configuration: the app id the core installed and its environments.
#[derive(Clone, Debug)]
pub struct Config {
    pub app: String,
    pub environments: BTreeMap<String, Environment>,
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
}

fn loopback(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "http"
            && ["127.0.0.1", "localhost"].contains(&u.host_str().unwrap_or(""))
            && u.username().is_empty()
            && u.password().is_none()
    })
}

fn https(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https"
            && u.username().is_empty()
            && u.password().is_none()
            && u.query().is_none()
            && u.fragment().is_none()
    })
}

/// The key prefixes Stripe issues for an environment: test keys for sandbox, live keys for live.
fn key_matches(environment: &str, key: &str, kind: &str) -> bool {
    let mode = match environment {
        "sandbox" => "test",
        "live" => "live",
        "contract-fixture" => return !key.is_empty(),
        _ => return false,
    };
    match kind {
        "secret" => [format!("sk_{mode}_"), format!("rk_{mode}_")]
            .iter()
            .any(|p| key.starts_with(p.as_str())),
        _ => key.starts_with(&format!("pk_{mode}_")),
    }
}

impl Environment {
    /// Parses and checks one environment entry; any inconsistency refuses the whole configuration.
    pub fn parse(name: &str, v: &Value) -> Result<Self, String> {
        let fail = |what: &str| Err(format!("Stripe environment {name}: {what}"));
        if !["sandbox", "live", "contract-fixture"].contains(&name) {
            return fail("only sandbox, live and contract-fixture are supported");
        }
        let fixture = name == "contract-fixture";
        let service_token = text(v, "serviceToken").unwrap_or_default();
        if service_token.len() < 24 {
            return fail("serviceToken of at least 24 characters required");
        }
        let secret_key = text(v, "secretKey").unwrap_or_default();
        let publishable_key = text(v, "publishableKey").unwrap_or_default();
        if !key_matches(name, &secret_key, "secret")
            || !key_matches(name, &publishable_key, "publishable")
        {
            return fail("secret and publishable keys must belong to this environment's mode");
        }
        let webhook_secrets: Vec<String> = v
            .get("webhookSecrets")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        if webhook_secrets.is_empty()
            || webhook_secrets.len() > 4
            || webhook_secrets.iter().any(|s| s.len() < 16)
        {
            return fail("one to four webhook signing secrets required");
        }
        let onboarding = match v
            .get("onboarding")
            .and_then(Value::as_str)
            .unwrap_or("express")
        {
            "express" => Onboarding::Express,
            "standard" => Onboarding::Standard,
            "oauth" => Onboarding::OAuth,
            _ => return fail("onboarding must be express, standard or oauth"),
        };
        let connect_client_id = text(v, "connectClientId");
        if onboarding == Onboarding::OAuth
            && !connect_client_id
                .as_deref()
                .is_some_and(|c| c.starts_with("ca_"))
        {
            return fail("OAuth onboarding requires a Connect client id (ca_...)");
        }
        let core_url = text(v, "coreUrl").unwrap_or_default();
        let public_url = text(v, "publicUrl").unwrap_or_default();
        let transport = |u: &str| https(u) || (fixture && loopback(u));
        if !transport(&core_url) || !transport(&public_url) {
            return fail(
                "coreUrl and publicUrl must be HTTPS (loopback only for contract-fixture)",
            );
        }
        if !reqwest::Url::parse(&public_url)
            .is_ok_and(|u| u.path().trim_end_matches('/').ends_with(crate::PREFIX))
        {
            return fail("publicUrl must end with the service path /payments/stripe");
        }
        let origin = |u: &str| reqwest::Url::parse(u).map(|u| u.origin()).ok();
        if origin(&core_url) == origin(&public_url) {
            return fail("publicUrl must use an origin separate from the commerce origin");
        }
        let (api_base, connect_base) = match (text(v, "apiBase"), fixture) {
            (Some(base), true) if loopback(&base) => (base.clone(), base),
            (None, false) => (LIVE_API.to_owned(), LIVE_CONNECT.to_owned()),
            _ => return fail("apiBase is only allowed as a loopback contract-fixture override"),
        };
        let fee = v.get("applicationFee").cloned().unwrap_or(Value::Null);
        let basis_points = fee.get("basisPoints").and_then(Value::as_u64).unwrap_or(0);
        if basis_points > 10_000 {
            return fail("applicationFee.basisPoints must be between 0 and 10000");
        }
        let mut fixed_minor = BTreeMap::new();
        if let Some(map) = fee.get("fixedMinor").and_then(Value::as_object) {
            for (currency, amount) in map {
                let amount = amount.as_i64().filter(|n| *n >= 0);
                if currency.len() != 3
                    || !currency.bytes().all(|b| b.is_ascii_uppercase())
                    || amount.is_none()
                {
                    return fail(
                        "applicationFee.fixedMinor needs ISO currencies and non-negative integers",
                    );
                }
                fixed_minor.insert(currency.clone(), amount.unwrap_or(0));
            }
        }
        let suffix = text(v, "statementDescriptorSuffix");
        if suffix.as_ref().is_some_and(|s| {
            s.len() > 22
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b" .-".contains(&b))
        }) {
            return fail("statementDescriptorSuffix allows at most 22 plain characters");
        }
        let card_features: Vec<String> = v
            .get("cardFeatures")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        if card_features
            .iter()
            .any(|f| !["multicapture", "incremental", "extended"].contains(&f.as_str()))
        {
            return fail("cardFeatures allows multicapture, incremental and extended");
        }
        Ok(Self {
            name: name.to_owned(),
            service_token,
            secret_key,
            publishable_key,
            webhook_secrets,
            connect_client_id,
            onboarding,
            core_url: core_url.trim_end_matches('/').to_owned(),
            public_url: public_url.trim_end_matches('/').to_owned(),
            application_fee: ApplicationFee {
                basis_points: basis_points as u32,
                fixed_minor,
            },
            refund_application_fee: v
                .get("refundApplicationFee")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            api_base,
            connect_base,
            statement_descriptor_suffix: suffix,
            card_features,
        })
    }

    /// The public origin of the buyer and merchant pages (scheme, host and port).
    pub fn public_origin(&self) -> String {
        reqwest::Url::parse(&self.public_url)
            .map(|u| u.origin().ascii_serialization())
            .unwrap_or_default()
    }

    pub fn card_feature(&self, feature: &str) -> bool {
        self.card_features.iter().any(|f| f == feature)
    }

    /// The absolute path of the service pages on the public origin.
    pub fn public_path(&self) -> String {
        reqwest::Url::parse(&self.public_url)
            .map(|u| u.path().trim_end_matches('/').to_owned())
            .unwrap_or_default()
    }

    /// Whether Stripe objects of this environment carry `livemode: true`.
    pub fn livemode(&self) -> bool {
        self.name == "live"
    }
}

impl Config {
    /// Parses the operator's `STRIPE_PAYMENTS` document.
    pub fn parse(v: &Value) -> Result<Self, String> {
        let app = text(v, "app").unwrap_or_else(|| "stripe".into());
        if app.len() > 64 || !app.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
            return Err("Stripe app id must be a lowercase identifier".into());
        }
        let mut environments = BTreeMap::new();
        for (name, entry) in v
            .get("environments")
            .and_then(Value::as_object)
            .ok_or("Stripe configuration requires environments")?
        {
            environments.insert(name.clone(), Environment::parse(name, entry)?);
        }
        if environments.is_empty() {
            return Err("Stripe configuration requires at least one environment".into());
        }
        let mut tokens = std::collections::HashSet::new();
        if !environments
            .values()
            .all(|e| tokens.insert(&e.service_token))
        {
            return Err("Each Stripe environment needs its own service credential".into());
        }
        Ok(Self { app, environments })
    }

    pub fn environment(&self, name: &str) -> Option<&Environment> {
        self.environments.get(name)
    }
}

static LOADED: OnceLock<Option<Config>> = OnceLock::new();

/// The process configuration from `STRIPE_PAYMENTS`; absent means the Stripe routes answer unavailable.
pub fn get() -> Option<&'static Config> {
    LOADED
        .get_or_init(|| {
            let raw = std::env::var("STRIPE_PAYMENTS").ok()?;
            let value: Value = serde_json::from_str(&raw).ok()?;
            match Config::parse(&value) {
                Ok(c) => Some(c),
                Err(reason) => {
                    eprintln!("Stripe payments disabled: {reason}");
                    None
                }
            }
        })
        .as_ref()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    pub fn sandbox() -> Value {
        json!({"serviceToken":"synthetic-stripe-service-token-0001","secretKey":"sk_test_synthetic","publishableKey":"pk_test_synthetic","webhookSecrets":["whsec_synthetic_secret_1"],"coreUrl":"https://commerce.example.test","publicUrl":"https://pay.example.test/payments/stripe"})
    }

    #[test]
    fn a_complete_sandbox_entry_parses_with_express_defaults() {
        let e = Environment::parse("sandbox", &sandbox()).unwrap();
        assert_eq!(e.onboarding, Onboarding::Express);
        assert_eq!(e.api_base, LIVE_API);
        assert_eq!(e.public_origin(), "https://pay.example.test");
        assert!(!e.livemode());
    }

    #[test]
    fn keys_of_the_other_mode_are_refused() {
        let mut v = sandbox();
        v["secretKey"] = json!("sk_live_wrong_mode");
        assert!(Environment::parse("sandbox", &v).is_err());
        let mut live = sandbox();
        live["publishableKey"] = json!("pk_live_x");
        live["secretKey"] = json!("sk_live_x");
        assert!(Environment::parse("live", &live).is_ok());
        live["secretKey"] = json!("sk_test_x");
        assert!(Environment::parse("live", &live).is_err());
    }

    #[test]
    fn transport_origin_fee_and_override_rules_are_enforced() {
        for (key, value) in [
            ("publicUrl", json!("https://commerce.example.test/pay")),
            ("coreUrl", json!("http://commerce.example.test")),
            ("apiBase", json!("http://127.0.0.1:9")),
            ("applicationFee", json!({"basisPoints":10001})),
            ("applicationFee", json!({"fixedMinor":{"eur":1}})),
            ("onboarding", json!("oauth")),
            ("webhookSecrets", json!([])),
            ("serviceToken", json!("short")),
            ("publicUrl", json!("https://pay.example.test/other")),
        ] {
            let mut v = sandbox();
            v[key] = value;
            assert!(Environment::parse("sandbox", &v).is_err(), "{key}");
        }
        assert!(Environment::parse("simulation", &sandbox()).is_err());
        let mut fixture = sandbox();
        fixture["apiBase"] = json!("http://127.0.0.1:9");
        fixture["publicUrl"] = json!("http://127.0.0.1:8797/payments/stripe");
        fixture["coreUrl"] = json!("http://127.0.0.1:8795");
        let e = Environment::parse("contract-fixture", &fixture).unwrap();
        assert_eq!(e.connect_base, "http://127.0.0.1:9");
    }

    #[test]
    fn environments_must_not_share_a_service_credential() {
        let mut live = sandbox();
        live["secretKey"] = json!("sk_live_x");
        live["publishableKey"] = json!("pk_live_x");
        let shared = json!({"environments":{"sandbox":sandbox(),"live":live}});
        assert!(Config::parse(&shared).is_err());
        let mut separate = shared.clone();
        separate["environments"]["live"]["serviceToken"] = json!("another-synthetic-token-00002");
        let c = Config::parse(&separate).unwrap();
        assert_eq!(c.app, "stripe");
        assert!(c.environment("live").unwrap().livemode());
    }
}
