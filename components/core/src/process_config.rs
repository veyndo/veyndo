//! Immutable process configuration: the server validates it once at startup, every component reads the same value.
use serde::Serialize;
use serde_json::Value;
use std::sync::OnceLock;

static CONFIG: OnceLock<Config> = OnceLock::new();

/// What the process was started with; mutable shop and provider settings remain in PostgreSQL.
pub struct Config {
    pub strict: bool,
    pub http_api_only: bool,
    pub shop_domain_suffix: String,
    /// The public addresses the interface is told.
    pub addresses: Addresses,
    /// The shop whose Email app sends account mail (`ACCOUNT_MAIL_SHOP`); without it password recovery by mail is off.
    pub account_mail_shop: Option<String>,
    pub listener_url: String,
    pub allow_bootstrap: bool,
    pub paypal_accounts: Value,
    pub webhook_keys: Value,
    pub paypal_base: String,
    pub paypal_environment: &'static str,
    pub checkout_paypal_sandbox: bool,
    pub payment_services: Value,
    pub frame_ancestors: String,
    pub services: Value,
    pub publishers: Value,
    pub private_service_origins: String,
    pub outbox_retention_days: u32,
    pub outbox_metadata_days: u32,
    pub behavior_geo_secret: Option<String>,
    pub trusted_proxies: Vec<std::net::IpAddr>,
    /// Operator-wide agent identity keys per scheme (`AGENT_IDENTITY_KEYS`), for example a TAP key directory export.
    pub agent_identity_keys: Value,
}
/// The public addresses the operator configured. The interface has no built-in ones.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Addresses {
    /// Domain below which every shop has its own host (`SHOP_DOMAIN_SUFFIX`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shop_domain: Option<String>,
    /// Where Studio and sign-in live (`COMMERCE_PUBLIC_ORIGIN`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub studio_origin: Option<String>,
    /// A separate page designer (`EXPERIENCE_ORIGIN`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub experience_origin: Option<String>,
    /// Folder of the handbook this installation links to (`DOCUMENTATION_URL`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub documentation_url: Option<String>,
}
/// Validates and installs the configuration on first use and returns it afterwards.
pub fn init(build: impl FnOnce() -> Config) -> &'static Config {
    CONFIG.get_or_init(build)
}

/// The installed configuration. The server installs it before it serves or works.
pub fn get() -> &'static Config {
    CONFIG
        .get()
        .expect("process configuration is installed at startup")
}
