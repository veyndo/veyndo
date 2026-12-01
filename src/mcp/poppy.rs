//! Personal Agent Protocol discovery: a configured shop domain publishes poppy.json naming its guest MCP endpoint and, in a Veyndo extension, the agent signatures it verifies (Web Bot Auth, Visa TAP) and its personal-agent account linking; no Poppy sign-in, session or UCP entry is claimed.
use crate::foundation::App;
use crate::{runtime_config, shop_domains};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Response;
use serde_json::Value;
use serde_json::json;
use veyndo_core::Error;
use veyndo_core::shop_scope::header;
pub(crate) const PATH: &str = "/.well-known/poppy.json";
/// The published path of a shop's document, or nothing when shops have no own domain on this installation.
pub(crate) fn published_url(shop: &str) -> Option<String> {
    let suffix = &runtime_config::get().shop_domain_suffix;
    (!suffix.is_empty()).then(|| format!("https://{shop}.{suffix}{PATH}"))
}
/// The Poppy extension name of Veyndo's agent identity and linking announcement; Poppy reserves undotted names, so it carries the publisher's domain.
pub(crate) const EXTENSION: &str = "veyndo.ai/agent-identity";

/// Poppy 1.0 requires `domain` to be the serving host, with its port when that is not 443, and HTTPS endpoints.
/// Poppy 1.0 has no field for Web Bot Auth or OAuth account linking outside its own sign-in, so both are announced in a domain-named extension that Personal Agents may ignore.
fn document(name: &str, domain: &str) -> Value {
    json!({"protocol_version":"1.0","organization":{"name":name,"domain":domain},
        "apis":[{"type":"mcp","url":format!("https://{domain}/mcp"),
            "description":"Shopping over MCP: search the catalog, look up price and availability for a delivery country, build a cart, get a signed offer and place an order through the shop's own checkout or hand over with a continue_url. A personal agent the shopper links to their account (OAuth with PKCE) may also read order history and reorder within the scopes and spending limits the shopper grants. Merchant tools need a merchant credential."}],
        "extensions":{EXTENSION:[{"version":"1",
            "signatures":{"web_bot_auth":{"profile":"draft-ietf-webbotauth-httpsig-protocol-01","tag":"web-bot-auth","signature_agent":"required","key_directory":"fetched from the covered Signature-Agent URL"},
                "visa_tap":{"tags":["agent-browser-auth","agent-payer-auth"]}},
            "account_linking":{"authorization_server":format!("https://{domain}/.well-known/oauth-authorization-server"),
                "protected_resource":format!("https://{domain}/.well-known/oauth-protected-resource/mcp"),
                "scopes":veyndo_core::agent_purchase::LINK_SCOPES,"registration":"merchant"}}]}})
}
/// Only the exact configured shop host is answered; legacy aliases, the API host and unbound hosts publish nothing.
fn serving_domain(host: &str, alias: &str, suffix: &str) -> Option<String> {
    let host = host.to_ascii_lowercase();
    let (name, port) = match host.rsplit_once(':') {
        Some((name, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => {
            (name, Some(port))
        }
        _ => (host.as_str(), None),
    };
    if suffix.is_empty() || name != format!("{alias}.{suffix}") {
        return None;
    }
    Some(match port.filter(|port| *port != "443") {
        Some(port) => format!("{name}:{port}"),
        None => name.to_owned(),
    })
}
pub(crate) async fn discovery(State(a): State<App>, request: axum::extract::Request) -> Response {
    let missing = || {
        Error(
            StatusCode::NOT_FOUND,
            "No Poppy document on this host".into(),
        )
        .into_response()
    };
    let Some(shop) = request
        .extensions()
        .get::<shop_domains::HostShop>()
        .cloned()
    else {
        return missing();
    };
    let Some(domain) = serving_domain(
        header(request.headers(), "host").unwrap_or_default(),
        &shop.alias,
        &runtime_config::get().shop_domain_suffix,
    ) else {
        return missing();
    };
    // The display name is public shop identity; a failed read falls back to the alias instead of failing discovery.
    let name = veyndo::tenant_scope::scoped(
        veyndo::tenant_scope::Scope::Tenant(shop.access.tenant.clone()),
        veyndo_core::store::tenants::name(&a.db, &shop.access.tenant),
    )
    .await
    .ok()
    .flatten()
    .filter(|name| !name.trim().is_empty())
    .unwrap_or_else(|| shop.alias.clone());
    (
        // Caching follows the installation-wide response policy; agents on any origin may read the file.
        [(axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")],
        Json(document(&name, &domain)),
    )
        .into_response()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn document_is_a_valid_poppy_file_without_sign_in_or_ucp_claims_and_a_named_extension() {
        let doc = document("Nord Atelier", "nord.veyndo.ai");
        assert_eq!(doc["protocol_version"], "1.0");
        assert_eq!(
            doc["organization"],
            json!({"name":"Nord Atelier","domain":"nord.veyndo.ai"})
        );
        assert_eq!(doc["apis"][0]["type"], "mcp");
        assert_eq!(doc["apis"][0]["url"], "https://nord.veyndo.ai/mcp");
        assert!(
            doc["apis"][0]["description"]
                .as_str()
                .is_some_and(|d| !d.is_empty())
        );
        for absent in ["auth", "agent", "web", "tasks"] {
            assert!(doc.get(absent).is_none(), "{absent}");
        }
        // Only a domain-named extension: Poppy reserves undotted names for itself.
        let ext = &doc["extensions"][EXTENSION][0];
        assert!(EXTENSION.contains('.'));
        assert_eq!(ext["version"], "1");
        assert_eq!(ext["signatures"]["web_bot_auth"]["tag"], "web-bot-auth");
        assert_eq!(
            ext["account_linking"]["authorization_server"],
            "https://nord.veyndo.ai/.well-known/oauth-authorization-server"
        );
    }
    #[test]
    fn only_the_exact_configured_shop_host_is_served_and_a_non_default_port_is_kept() {
        assert_eq!(
            serving_domain("Nord.Veyndo.AI", "nord", "veyndo.ai").as_deref(),
            Some("nord.veyndo.ai")
        );
        assert_eq!(
            serving_domain("nord.veyndo.ai:443", "nord", "veyndo.ai").as_deref(),
            Some("nord.veyndo.ai")
        );
        assert_eq!(
            serving_domain("nord.localhost:8787", "nord", "localhost").as_deref(),
            Some("nord.localhost:8787")
        );
        for (host, alias, suffix) in [
            ("nord.previous.test", "nord", "veyndo.ai"),
            ("other.veyndo.ai", "nord", "veyndo.ai"),
            ("nord.veyndo.ai.evil.test", "nord", "veyndo.ai"),
            ("nord.veyndo.ai", "nord", ""),
            ("127.0.0.1:8787", "nord", "veyndo.ai"),
        ] {
            assert!(serving_domain(host, alias, suffix).is_none(), "{host}");
        }
    }
}
