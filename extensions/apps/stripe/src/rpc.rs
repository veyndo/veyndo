//! HTTP surface of the Stripe service: the bearer-authenticated payment RPC the core calls, the Stripe webhook endpoints and the buyer/merchant pages, each with bounded bodies and no caching.
use crate::config::{Config, Environment};
use crate::failure::{Failure, Outcome};
use crate::{account, intents, onboarding, terminal, ui, webhooks};
use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;
use std::collections::HashMap;
use veyndo_connector_runtime::Store;

/// Shared state of the Stripe routes; without configuration every route answers unavailable.
#[derive(Clone)]
pub struct Service {
    pub store: Store,
    pub config: Option<&'static Config>,
}

fn equal(a: &str, b: &str) -> bool {
    let key = b"veyndo-stripe-compare";
    let mut x = Hmac::<Sha256>::new_from_slice(key).expect("HMAC key");
    x.update(a.as_bytes());
    let mut y = Hmac::<Sha256>::new_from_slice(key).expect("HMAC key");
    y.update(b.as_bytes());
    y.verify_slice(&x.finalize().into_bytes()).is_ok()
}

/// The environment whose service credential the caller presented, for a body that names the same tenant and app.
pub fn authenticate<'a>(
    cfg: &'a Config,
    headers: &HeaderMap,
    body: &Value,
) -> Outcome<&'a Environment> {
    let env = cfg
        .environment(body["environment"].as_str().unwrap_or(""))
        .ok_or(Failure::Unauthorized)?;
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("");
    if !equal(bearer, &env.service_token) {
        return Err(Failure::Unauthorized);
    }
    let tenant = headers
        .get("x-tenant")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if tenant.is_empty() || body["tenant"].as_str() != Some(tenant) {
        return Err(Failure::Rejected("Tenant header and body differ"));
    }
    if body["provider"].as_str() != Some(cfg.app.as_str()) || body["apiVersion"] != "1" {
        return Err(Failure::Rejected(
            "Request names another provider or API version",
        ));
    }
    Ok(env)
}

fn private(mut r: Response) -> Response {
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r.headers_mut()
        .insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    r.headers_mut().insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    r
}

fn unavailable() -> Response {
    private((StatusCode::SERVICE_UNAVAILABLE, Json(serde_json::json!({"error":"Stripe payments are not configured","code":"PAYMENT_PROVIDER_CONFIGURATION_REQUIRED"}))).into_response())
}

async fn rpc(s: Service, headers: HeaderMap, bytes: Bytes, kind: &str) -> Response {
    let Some(cfg) = s.config else {
        return unavailable();
    };
    let Ok(body) = serde_json::from_slice::<Value>(&bytes) else {
        return private(Failure::Rejected("Invalid JSON").into_response());
    };
    let env = match authenticate(cfg, &headers, &body) {
        Ok(env) => env,
        Err(e) => return private(e.into_response()),
    };
    let result = match kind {
        "onboarding" => onboarding::handle(&s.store, env, &body).await,
        "execute" => intents::handle(&s.store, env, &body).await,
        "account" => account::handle(&s.store, env, &body).await,
        _ => terminal::handle(&s.store, env, &body).await,
    };
    private(match result {
        Ok(v) => Json(v).into_response(),
        Err(e) => e.into_response(),
    })
}

pub async fn onboarding_route(State(s): State<Service>, h: HeaderMap, b: Bytes) -> Response {
    rpc(s, h, b, "onboarding").await
}
pub async fn execute_route(State(s): State<Service>, h: HeaderMap, b: Bytes) -> Response {
    rpc(s, h, b, "execute").await
}
pub async fn account_route(State(s): State<Service>, h: HeaderMap, b: Bytes) -> Response {
    rpc(s, h, b, "account").await
}
pub async fn terminal_route(State(s): State<Service>, h: HeaderMap, b: Bytes) -> Response {
    rpc(s, h, b, "terminal").await
}

pub async fn webhook_route(
    State(s): State<Service>,
    Path(environment): Path<String>,
    h: HeaderMap,
    b: Bytes,
) -> Response {
    let Some(cfg) = s.config else {
        return unavailable();
    };
    let signature = h
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let (status, body) = webhooks::receive(&s.store, cfg, &environment, signature, &b).await;
    private((status, Json(body)).into_response())
}

fn language(h: &HeaderMap, q: &HashMap<String, String>) -> String {
    q.get("lang")
        .cloned()
        .or_else(|| {
            h.get(header::ACCEPT_LANGUAGE)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "en".into())
}

fn page(html: String, parent: Option<&str>) -> Response {
    let mut r = Html(html).into_response();
    if let Ok(v) = HeaderValue::from_str(&ui::policy(parent)) {
        r.headers_mut().insert(header::CONTENT_SECURITY_POLICY, v);
    }
    private(r)
}

pub async fn checkout_route(
    State(s): State<Service>,
    Query(q): Query<HashMap<String, String>>,
    h: HeaderMap,
) -> Response {
    let Some(cfg) = s.config else {
        return unavailable();
    };
    let fixture = cfg.environment("contract-fixture").is_some();
    let Some(parent) = q.get("parent").and_then(|p| ui::origin(p, fixture)) else {
        return private((StatusCode::BAD_REQUEST, "Parent origin required").into_response());
    };
    let base = cfg
        .environments
        .values()
        .next()
        .map(Environment::public_path)
        .unwrap_or_default();
    page(
        ui::checkout_page(ui::text(&language(&h, &q)), &base, Some(&parent), None),
        Some(&parent),
    )
}

pub async fn script_route() -> Response {
    let mut r = include_str!("../assets/checkout.js").into_response();
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/javascript; charset=utf-8"),
    );
    r.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=300"),
    );
    r.headers_mut().insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    r
}

/// Browser calls of the payment page come only from the page's own origin.
fn same_origin(cfg: &Config, h: &HeaderMap) -> bool {
    let origin = h
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    cfg.environments
        .values()
        .any(|e| e.public_origin() == origin)
}

pub async fn session_route(State(s): State<Service>, h: HeaderMap, b: Bytes) -> Response {
    let Some(cfg) = s.config else {
        return unavailable();
    };
    let body: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
    if !same_origin(cfg, &h) {
        return private(Failure::Unauthorized.into_response());
    }
    private(
        match ui::session(&s.store, cfg, body["sessionToken"].as_str().unwrap_or("")).await {
            Ok(v) => Json(v).into_response(),
            Err(e) => e.into_response(),
        },
    )
}

pub async fn confirm_route(State(s): State<Service>, h: HeaderMap, b: Bytes) -> Response {
    let Some(cfg) = s.config else {
        return unavailable();
    };
    let body: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
    if !same_origin(cfg, &h) {
        return private(Failure::Unauthorized.into_response());
    }
    private(
        match ui::confirm(
            &s.store,
            cfg,
            body["sessionToken"].as_str().unwrap_or(""),
            body["confirmationToken"].as_str().unwrap_or(""),
        )
        .await
        {
            Ok(v) => Json(v).into_response(),
            Err(e) => e.into_response(),
        },
    )
}

pub async fn approval_route(
    State(s): State<Service>,
    Path(token): Path<String>,
    h: HeaderMap,
) -> Response {
    let Some(cfg) = s.config else {
        return unavailable();
    };
    match ui::approval(&s.store, cfg, &token, &language(&h, &HashMap::new())).await {
        Ok(ui::Approval::Redirect(url)) => private(Redirect::to(&url).into_response()),
        Ok(ui::Approval::Page(html)) => page(html, None),
        Err(e) => private(e.into_response()),
    }
}

pub async fn connect_route(
    State(s): State<Service>,
    Path(token): Path<String>,
    h: HeaderMap,
) -> Response {
    let Some(cfg) = s.config else {
        return unavailable();
    };
    let lang = language(&h, &HashMap::new());
    match ui::connect(&s.store, cfg, &token, &lang).await {
        Ok(url) => private(Redirect::to(&url).into_response()),
        Err(_) => page(ui::completion(ui::text(&lang), false), None),
    }
}

pub async fn oauth_route(
    State(s): State<Service>,
    Query(q): Query<HashMap<String, String>>,
    h: HeaderMap,
) -> Response {
    let Some(cfg) = s.config else {
        return unavailable();
    };
    let ok = ui::oauth(
        &s.store,
        cfg,
        q.get("state").map_or("", String::as_str),
        q.get("code").map_or("", String::as_str),
    )
    .await
    .is_ok();
    page(ui::completion(ui::text(&language(&h, &q)), ok), None)
}

pub async fn return_route(Query(q): Query<HashMap<String, String>>, h: HeaderMap) -> Response {
    page(ui::completion(ui::text(&language(&h, &q)), true), None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn config() -> Config {
        Config::parse(&json!({"environments":{"sandbox":crate::config::tests::sandbox()}})).unwrap()
    }

    fn headers(token: &str, tenant: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
        );
        h.insert("x-tenant", HeaderValue::from_str(tenant).unwrap());
        h
    }

    #[test]
    fn only_the_environment_credential_for_the_same_tenant_and_app_is_accepted() {
        let cfg = config();
        let body = json!({"apiVersion":"1","provider":"stripe","tenant":"workshop","environment":"sandbox"});
        let token = "synthetic-stripe-service-token-0001";
        assert!(authenticate(&cfg, &headers(token, "workshop"), &body).is_ok());
        assert_eq!(
            authenticate(
                &cfg,
                &headers("wrong-token-wrong-token-xx", "workshop"),
                &body
            )
            .err(),
            Some(Failure::Unauthorized)
        );
        assert!(authenticate(&cfg, &headers(token, "atelier"), &body).is_err());
        let mut other = body.clone();
        other["provider"] = json!("example_payments");
        assert!(authenticate(&cfg, &headers(token, "workshop"), &other).is_err());
        let mut live = body;
        live["environment"] = json!("live");
        assert_eq!(
            authenticate(&cfg, &headers(token, "workshop"), &live).err(),
            Some(Failure::Unauthorized)
        );
    }
}
