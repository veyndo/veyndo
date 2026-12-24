//! Immutable process configuration, validated once at startup. Mutable shop/provider settings remain in PostgreSQL.
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::env;
use veyndo_app_platform::domain::service_endpoint;
use veyndo_core::document::{lenient, view};
pub(crate) use veyndo_core::process_config::Config;

/// The addresses of one configured app service.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ServiceAddress {
    #[serde(deserialize_with = "lenient")]
    url: Option<String>,
    #[serde(deserialize_with = "lenient")]
    ui_url: Option<String>,
}
pub(crate) fn get() -> &'static Config {
    veyndo_core::process_config::init(|| {
        let strict = flag("DB_RLS_REQUIRED", false);
        let http_api_only = match env::var("HTTP_PROFILE").as_deref() {
            Ok("api-only") => true,
            Ok("combined") | Err(env::VarError::NotPresent) => false,
            _ => panic!("HTTP_PROFILE must be combined or api-only"),
        };
        let mode = env::var("BOOTSTRAP_MODE").unwrap_or("auto".into());
        // The migration-only job is that separate owner job: the serving rules do not apply to it.
        let serving = mode != "migrate";
        assert!(
            !serving || !strict || mode == "serve",
            "Strict runtime must use BOOTSTRAP_MODE=serve; migrate in a separate owner job"
        );
        assert!(
            !serving || !strict || env::var("DATABASE_RUNTIME_URL").is_ok(),
            "Strict runtime URL required"
        );
        // Read once at startup so that an invalid default shop stops the process here, not on a request.
        veyndo_core::shop_scope::default_tenant();
        let private_service_origins = env::var("APP_SERVICE_PRIVATE_ORIGINS").unwrap_or_default();
        let services = app_services(&private_service_origins);
        if serving {
            let missing = missing_settings(|name| env::var(name).ok());
            assert!(
                missing.is_empty(),
                "INSTALLATION=complete needs settings that are missing or invalid: {}. scripts/try.sh and scripts/prepare_host.py generate them",
                missing.join("; ")
            );
        }
        let trusted_proxies = env::var("TRUSTED_PROXY_IPS")
            .unwrap_or_default()
            .split(',')
            .filter(|x| !x.trim().is_empty())
            .map(|x| x.trim().parse().expect("Invalid TRUSTED_PROXY_IPS address"))
            .collect();
        let paypal_accounts = json_object("PAYPAL_ACCOUNTS", Some("PAYPAL_SANDBOX_ACCOUNTS"));
        let payment_services = json_object("PAYMENT_SERVICES", None);
        veyndo_payments::service::provider_configuration::validate_accounts(
            &paypal_accounts,
            &payment_services,
        );
        let frame_ancestors = frame_origins(|name| env::var(name).ok());
        let database = veyndo_core::store::config::get();
        Config {
            http_api_only,
            shop_domain_suffix: env::var("SHOP_DOMAIN_SUFFIX").unwrap_or_default(),
            addresses: crate::page_shell::addresses(|name| env::var(name).ok()),
            account_mail_shop: account_mail_shop(|name| env::var(name).ok()),
            listener_url: database.listener_url.clone(),
            allow_bootstrap: flag("ALLOW_BOOTSTRAP_AUTH", true),
            paypal_accounts,
            webhook_keys: json_object("APP_WEBHOOK_KEYS", None),
            paypal_base: veyndo_payments::service::provider_configuration::paypal_base(),
            paypal_environment:
                veyndo_payments::service::provider_configuration::paypal_environment(),
            checkout_paypal_sandbox: flag("CHECKOUT_ENABLE_PAYPAL_SANDBOX_PURCHASE", false),
            payment_services,
            frame_ancestors,
            strict,
            services,
            publishers: json_object("APP_PUBLISHERS", None),
            private_service_origins,
            outbox_retention_days: number("OUTBOX_RETENTION_DAYS", 90, 1, 3650),
            outbox_metadata_days: number(
                "OUTBOX_METADATA_RETENTION_DAYS",
                365,
                number("OUTBOX_RETENTION_DAYS", 90, 1, 3650),
                36500,
            ),
            behavior_geo_secret: env::var("BEHAVIOR_GEO_SHARED_SECRET").ok().inspect(|v| {
                assert!(
                    (32..=256).contains(&v.len()),
                    "Geography ingress secret must contain 32–256 bytes"
                );
            }),
            trusted_proxies,
            agent_identity_keys: json_object("AGENT_IDENTITY_KEYS", None),
        }
    })
}
use veyndo_core::store::config::flag;
pub(crate) use veyndo_core::store::config::number;

/// The shop that sends account mail; an empty setting names none, an impossible shop ID stops the start.
/// The links in these mails lead to this installation, so its address has no default here.
fn account_mail_shop(setting: impl Fn(&str) -> Option<String>) -> Option<String> {
    let shop = setting("ACCOUNT_MAIL_SHOP").filter(|s| !s.trim().is_empty())?;
    assert!(
        veyndo_core::validate_tenant(&shop).is_ok(),
        "ACCOUNT_MAIL_SHOP must be a shop ID"
    );
    assert!(
        setting("COMMERCE_PUBLIC_ORIGIN").is_some_and(|value| web_address(&value)),
        "ACCOUNT_MAIL_SHOP needs COMMERCE_PUBLIC_ORIGIN, the address its password links lead to"
    );
    Some(shop)
}

/// The app services of this installation: every app of the bundled connector service at `CONNECTOR_SERVICE_URL`,
/// plus the operator's own `APP_SERVICES`, which replace an entry of the same app.
fn app_services(private_origins: &str) -> Value {
    let own: Value = serde_json::from_str(&env::var("APP_SERVICES").unwrap_or("{}".into()))
        .expect("Invalid APP_SERVICES JSON");
    let own = own.as_object().expect("APP_SERVICES must be an object");
    let mut services = connector_services(
        env::var("CONNECTOR_SERVICE_URL").ok().as_deref(),
        env::var("CONNECTOR_GATEWAY_TOKEN").ok().as_deref(),
    );
    services.extend(own.clone());
    for configured in services.values() {
        check_service(configured, private_origins);
    }
    Value::Object(services)
}

/// One entry per app the bundled service hosts. Without an address there is no such service.
fn connector_services(url: Option<&str>, token: Option<&str>) -> Map<String, Value> {
    let Some(base) = url.map(str::trim).filter(|url| !url.is_empty()) else {
        return Map::new();
    };
    let token = token
        .filter(|token| token.len() >= 32)
        .expect("CONNECTOR_SERVICE_URL needs CONNECTOR_GATEWAY_TOKEN with at least 32 characters");
    veyndo_connectors::APPS
        .iter()
        .map(|app| {
            let url = format!("{}/{app}", base.trim_end_matches('/'));
            ((*app).to_owned(), json!({ "url": url, "token": token }))
        })
        .collect()
}

fn check_service(configured: &Value, private_origins: &str) {
    let service: ServiceAddress = view(configured);
    let parsed = reqwest::Url::parse(service.url.as_deref().expect("App service URL required"))
        .expect("Invalid app service URL");
    assert!(
        crate::apps::service_origin_allowed(&parsed, private_origins),
        "App service origin not approved"
    );
    let fault = service_endpoint::sandbox_fault(configured, |url| {
        reqwest::Url::parse(url)
            .is_ok_and(|url| crate::apps::service_origin_allowed(&url, private_origins))
    });
    assert!(fault.is_none(), "{}", fault.unwrap_or_default());
    if let Some(ui) = service.ui_url.as_deref() {
        let ui = reqwest::Url::parse(ui).expect("Invalid app UI URL");
        assert!(
            ui.username().is_empty()
                && ui.password().is_none()
                && (ui.scheme() == "https"
                    || ui.scheme() == "http"
                        && ["localhost", "127.0.0.1"].contains(&ui.host_str().unwrap_or(""))),
            "Unsafe app UI origin"
        );
    }
}

/// Pages that may show a shop of this installation in a frame: its own Studio and the configured design service.
/// `STUDIO_FRAME_ORIGINS` replaces the list. No address is built in.
fn frame_origins(setting: impl Fn(&str) -> Option<String>) -> String {
    let own = || {
        ["COMMERCE_PUBLIC_ORIGIN", "HOSTED_FRONTEND_ORIGIN"]
            .into_iter()
            .filter_map(&setting)
            .filter_map(|value| reqwest::Url::parse(&value).ok())
            .map(|url| url.origin().ascii_serialization())
            .filter(|origin| frame_origin(origin))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let origins = setting("STUDIO_FRAME_ORIGINS")
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(own);
    assert!(
        origins.split_whitespace().all(frame_origin),
        "Invalid Studio frame origin in STUDIO_FRAME_ORIGINS"
    );
    origins
}

/// A bare origin over HTTPS or on this machine.
fn frame_origin(origin: &str) -> bool {
    reqwest::Url::parse(origin).is_ok_and(|url| {
        url.origin().ascii_serialization() == origin
            && url.username().is_empty()
            && url.password().is_none()
            && (url.scheme() == "https"
                || url.scheme() == "http"
                    && ["localhost", "127.0.0.1"].contains(&url.host_str().unwrap_or("")))
    })
}

/// An address a browser can open, without a path. `host:port` alone is none: it reads as a scheme.
fn web_address(value: &str) -> bool {
    reqwest::Url::parse(value).is_ok_and(|url| {
        ["http", "https"].contains(&url.scheme())
            && url.host_str().is_some()
            && url.path() == "/"
            && url.query().is_none()
            && url.fragment().is_none()
            && url.username().is_empty()
            && url.password().is_none()
    })
}

/// A setting's name, how a refusal describes it, and whether a value is usable.
type Needed = (&'static str, &'static str, fn(&str) -> bool);

/// What a complete installation needs before it may serve. `INSTALLATION` is unset for a partial one, for example
/// a development server; every part that is not configured there answers with its own error.
fn missing_settings(setting: impl Fn(&str) -> Option<String>) -> Vec<&'static str> {
    match setting("INSTALLATION").as_deref() {
        None | Some("") => return Vec::new(),
        Some("complete") => {}
        Some(_) => return vec!["INSTALLATION must be complete or unset"],
    }
    let long = |value: &str| value.trim().len() >= 32;
    let needed: [Needed; 5] = [
        (
            "PLATFORM_SECRET_KEY",
            "PLATFORM_SECRET_KEY (64 hexadecimal characters: app secrets and signatures)",
            |value| value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()),
        ),
        (
            "GLASS_QA_SIGNING_KEY",
            "GLASS_QA_SIGNING_KEY (the page verifier has the same value)",
            long,
        ),
        (
            "CONNECTOR_SERVICE_URL",
            "CONNECTOR_SERVICE_URL (address of the connector service)",
            |value| reqwest::Url::parse(value).is_ok(),
        ),
        (
            "CONNECTOR_GATEWAY_TOKEN",
            "CONNECTOR_GATEWAY_TOKEN (the connector service has the same value)",
            long,
        ),
        (
            "COMMERCE_PUBLIC_ORIGIN",
            "COMMERCE_PUBLIC_ORIGIN (address under which browsers reach this installation)",
            web_address,
        ),
    ];
    needed
        .into_iter()
        .filter(|(name, _, valid)| !setting(name).is_some_and(|value| valid(&value)))
        .map(|(_, label, _)| label)
        .collect()
}

fn json_object(key: &str, fallback: Option<&str>) -> Value {
    let raw = env::var(key)
        .or_else(|error| fallback.map(env::var).unwrap_or(Err(error)))
        .unwrap_or("{}".into());
    let value: Value = serde_json::from_str(&raw).unwrap_or_else(|_| panic!("Invalid {key} JSON"));
    assert!(value.is_object(), "{key} must be an object");
    value
}

#[cfg(test)]
mod tests {
    use super::{account_mail_shop, connector_services, frame_origins, missing_settings};
    use std::collections::BTreeMap;

    fn complete() -> BTreeMap<&'static str, String> {
        BTreeMap::from([
            ("INSTALLATION", "complete".into()),
            ("PLATFORM_SECRET_KEY", "ab".repeat(32)),
            ("GLASS_QA_SIGNING_KEY", "k".repeat(64)),
            ("CONNECTOR_SERVICE_URL", "http://connectors:8797".into()),
            ("CONNECTOR_GATEWAY_TOKEN", "t".repeat(64)),
            ("COMMERCE_PUBLIC_ORIGIN", "http://127.0.0.1:8788".into()),
        ])
    }

    #[test]
    fn a_complete_installation_names_every_missing_or_invalid_setting() {
        let missing =
            |env: &BTreeMap<&str, String>| missing_settings(|name| env.get(name).cloned());
        assert!(missing(&complete()).is_empty());
        for name in complete().keys().filter(|name| **name != "INSTALLATION") {
            for value in [None, Some(""), Some("short")] {
                let mut env = complete();
                match value {
                    None => env.remove(name),
                    Some(value) => env.insert(name, value.into()),
                };
                let found = missing(&env);
                assert_eq!(found.len(), 1, "{name}={value:?}");
                assert!(found[0].starts_with(name));
            }
        }
        assert!(missing(&BTreeMap::new()).is_empty());
        let unknown = BTreeMap::from([("INSTALLATION", "partial".to_string())]);
        assert_eq!(
            missing(&unknown),
            ["INSTALLATION must be complete or unset"]
        );
    }

    #[test]
    fn account_mail_needs_the_address_its_links_lead_to() {
        let shop = |origin: Option<&'static str>| {
            std::panic::catch_unwind(|| {
                account_mail_shop(|name| match name {
                    "ACCOUNT_MAIL_SHOP" => Some("account-mail".into()),
                    _ => origin.map(str::to_owned),
                })
            })
        };
        for origin in ["https://shop.example.test", "http://192.168.1.5:8788/"] {
            assert_eq!(shop(Some(origin)).unwrap().as_deref(), Some("account-mail"));
        }
        for origin in [
            None,
            Some(""),
            Some("shop.example.test:8443"),
            Some("https://shop.example.test/studio"),
        ] {
            assert!(shop(origin).is_err(), "{origin:?}");
        }
        assert_eq!(account_mail_shop(|_| None), None);
    }

    #[test]
    fn the_connector_service_offers_every_app_it_hosts() {
        let token = "t".repeat(32);
        let services = connector_services(Some("http://connectors:8797/"), Some(&token));
        assert_eq!(services.len(), veyndo_connectors::APPS.len());
        assert_eq!(services["email"]["url"], "http://connectors:8797/email");
        assert_eq!(services["email"]["token"], token);
        assert!(connector_services(None, Some(&token)).is_empty());
        assert!(
            std::panic::catch_unwind(|| connector_services(Some("http://connectors:8797"), None))
                .is_err()
        );
    }

    #[test]
    fn frames_are_open_to_this_installation_only() {
        let origins = |values: &[(&str, &str)]| {
            frame_origins(|name| {
                let found = values.iter().find(|(key, _)| *key == name);
                found.map(|(_, value)| (*value).to_string())
            })
        };
        assert_eq!(origins(&[]), "");
        let own = ("COMMERCE_PUBLIC_ORIGIN", "https://shop.example.test/");
        let design = ("HOSTED_FRONTEND_ORIGIN", "https://design.example.test");
        assert_eq!(origins(&[own]), "https://shop.example.test");
        assert_eq!(
            origins(&[own, design]),
            "https://shop.example.test https://design.example.test"
        );
        let listed = ("STUDIO_FRAME_ORIGINS", "https://studio.example.test");
        assert_eq!(origins(&[own, listed]), listed.1);
        assert_eq!(
            origins(&[own, ("STUDIO_FRAME_ORIGINS", "")]),
            "https://shop.example.test"
        );
        // The page itself may always frame itself, so an address in the local network needs no entry.
        assert_eq!(
            origins(&[("COMMERCE_PUBLIC_ORIGIN", "http://192.168.1.5:8788")]),
            ""
        );
        assert!(
            std::panic::catch_unwind(|| origins(&[("STUDIO_FRAME_ORIGINS", "http://evil.test")]))
                .is_err()
        );
    }
}
