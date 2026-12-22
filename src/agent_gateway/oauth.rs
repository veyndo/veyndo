//! OAuth 2.1 endpoints of the personal-agent gateway on the shop host: authorization-server and protected-resource metadata, the authorization redirect to the storefront consent page, the token endpoint (code with PKCE, refresh rotation) and RFC 7009 revocation. The account-linking rules belong to the customers component.
use super::metrics::{Event, record};
use crate::foundation::App;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use axum::{Form, Json};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::agent_purchase::LINK_SCOPES;
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::tenant;
use veyndo_customers::http::agent_links::issuer;
use veyndo_customers::service::agent_links::{self as links, AuthorizeRequest, TokenRequest};

pub(crate) const AUTHORIZATION_SERVER: &str = "/.well-known/oauth-authorization-server";
pub(crate) const PROTECTED_RESOURCE: &str = "/.well-known/oauth-protected-resource";
pub(crate) const PROTECTED_RESOURCE_MCP: &str = "/.well-known/oauth-protected-resource/mcp";
pub(crate) const AUTHORIZE: &str = "/oauth/agent/authorize";
pub(crate) const TOKEN: &str = "/oauth/agent/token";
pub(crate) const REVOKE: &str = "/oauth/agent/revoke";

/// RFC 8414 metadata: public PKCE clients only; the `iss` response parameter is always sent (RFC 9207).
pub(crate) fn server_metadata(issuer: &str) -> Value {
    json!({"issuer":issuer,
        "authorization_endpoint":format!("{issuer}{AUTHORIZE}"),
        "token_endpoint":format!("{issuer}{TOKEN}"),
        "revocation_endpoint":format!("{issuer}{REVOKE}"),
        "response_types_supported":["code"],
        "grant_types_supported":["authorization_code","refresh_token"],
        "code_challenge_methods_supported":["S256"],
        "token_endpoint_auth_methods_supported":["none"],
        "revocation_endpoint_auth_methods_supported":["none"],
        "scopes_supported":LINK_SCOPES,
        "authorization_response_iss_parameter_supported":true,
        "client_id_metadata_document_supported":false})
}

/// The fields of RFC 9728 this server states; documentation only when the installation names a handbook.
#[derive(serde::Serialize)]
struct ResourceMetadata<'a> {
    resource: String,
    authorization_servers: [&'a str; 1],
    scopes_supported: &'a [&'a str],
    bearer_methods_supported: [&'a str; 1],
    #[serde(skip_serializing_if = "Option::is_none")]
    resource_documentation: Option<String>,
}

/// RFC 9728 metadata of the MCP endpoint.
pub(crate) fn resource_metadata(issuer: &str, documentation: Option<String>) -> Value {
    json!(ResourceMetadata {
        resource: format!("{issuer}/mcp"),
        authorization_servers: [issuer],
        scopes_supported: LINK_SCOPES,
        bearer_methods_supported: ["header"],
        resource_documentation: documentation,
    })
}

/// The `WWW-Authenticate` challenge of an MCP request without a valid link token.
pub(crate) fn challenge(h: &RequestContext, error: &str) -> String {
    format!(
        "Bearer error=\"{error}\", resource_metadata=\"{}{PROTECTED_RESOURCE_MCP}\", scope=\"{}\"",
        issuer(h),
        LINK_SCOPES.join(" ")
    )
}

fn no_store(value: Value) -> Response {
    (
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::PRAGMA, "no-cache"),
        ],
        Json(value),
    )
        .into_response()
}

/// An OAuth error body from a gateway error `code: description`.
fn oauth(e: veyndo_core::Error) -> Response {
    let (code, description) =
        e.1.split_once(": ")
            .unwrap_or(("invalid_request", e.1.as_str()));
    let code = if code.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
        code
    } else {
        "server_error"
    };
    let status = if e.0.is_server_error() || e.0 == StatusCode::UNAUTHORIZED {
        e.0
    } else {
        StatusCode::BAD_REQUEST
    };
    (
        status,
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"error":code,"error_description":description})),
    )
        .into_response()
}

pub(crate) async fn authorization_server(h: RequestContext) -> Response {
    if tenant(&h).is_err() {
        return StatusCode::NOT_FOUND.into_response();
    }
    (
        [(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")],
        Json(server_metadata(&issuer(&h))),
    )
        .into_response()
}

pub(crate) async fn protected_resource(h: RequestContext) -> Response {
    if tenant(&h).is_err() {
        return StatusCode::NOT_FOUND.into_response();
    }
    (
        [(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")],
        Json(resource_metadata(
            &issuer(&h),
            crate::page_shell::documentation("chatgpt-plugin"),
        )),
    )
        .into_response()
}

/// `GET /oauth/agent/authorize`: validates the request and sends the shopper's browser to the storefront consent page.
pub(crate) async fn authorize(
    State(a): State<App>,
    h: RequestContext,
    axum::extract::Query(q): axum::extract::Query<AuthorizeRequest>,
) -> Response {
    let t = match tenant(&h) {
        Ok(t) => t,
        Err(e) => return oauth(e),
    };
    match links::authorize(&a.core, &t, &q).await {
        Ok(id) => {
            record(Event::OauthAuthorized);
            Redirect::to(&format!("/?shop={t}&agent_link={id}")).into_response()
        }
        Err(e) => {
            record(Event::OauthRefused);
            oauth(e)
        }
    }
}

/// `POST /oauth/agent/token` (form): code exchange or refresh rotation.
pub(crate) async fn token(
    State(a): State<App>,
    h: RequestContext,
    Form(r): Form<TokenRequest>,
) -> Response {
    let t = match tenant(&h) {
        Ok(t) => t,
        Err(e) => return oauth(e),
    };
    match links::token(&a.core, &t, &r).await {
        Ok(v) => {
            record(Event::TokenIssued);
            no_store(v)
        }
        Err(e) => {
            record(Event::TokenRefused);
            oauth(e)
        }
    }
}

/// The RFC 7009 form.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct Revocation {
    token: String,
}

/// `POST /oauth/agent/revoke` (form): ends the link of an access or refresh token; unknown tokens succeed too.
pub(crate) async fn revoke(
    State(a): State<App>,
    h: RequestContext,
    Form(r): Form<Revocation>,
) -> Response {
    let t = match tenant(&h) {
        Ok(t) => t,
        Err(e) => return oauth(e),
    };
    match links::revoke_token(&a.core, &t, &r.token).await {
        Ok(()) => {
            record(Event::TokenRevoked);
            no_store(json!({}))
        }
        Err(e) => oauth(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metadata_names_pkce_public_clients_and_the_mcp_resource() {
        let m = server_metadata("https://nord.veyndo.ai");
        assert_eq!(m["code_challenge_methods_supported"], json!(["S256"]));
        assert_eq!(
            m["token_endpoint"],
            "https://nord.veyndo.ai/oauth/agent/token"
        );
        assert_eq!(m["authorization_response_iss_parameter_supported"], true);
        assert_eq!(
            m["scopes_supported"],
            json!(["catalog", "cart", "purchase", "orders", "profile"])
        );
        let handbook = "https://docs.example.test/chatgpt-plugin.html";
        let r = resource_metadata("https://nord.veyndo.ai", Some(handbook.into()));
        assert_eq!(r["resource_documentation"], handbook);
        let r = resource_metadata("https://nord.veyndo.ai", None);
        assert!(r.get("resource_documentation").is_none());
        assert_eq!(r["resource"], "https://nord.veyndo.ai/mcp");
        assert_eq!(
            r["authorization_servers"],
            json!(["https://nord.veyndo.ai"])
        );
    }
}
