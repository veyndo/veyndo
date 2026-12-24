//! Operator-configured service egress: no URL or credential comes from a package, merchant, model or event. A private stage reaches the sandbox endpoint of an app or none.
use crate::domain::service_endpoint::{self, Audience, Endpoint};
use crate::domain::{approval, service_policy};
use crate::ports::Platform;
use crate::service::{admission, egress};
use crate::store::packages::package;
use crate::store::{secrets, settings};
use serde_json::Value;
use veyndo_app_model::manifest::Manifest;
use veyndo_core::store::environments::parent;
use veyndo_core::{Error, Result, StatusCode, bad, conflict, http_limits, process_config};
use veyndo_kernel::verified_kernel;

/// Calls the operator-configured service of an app.
pub async fn service_call(a: &Platform, t: &str, id: &str, path: &str, v: &Value) -> Result<Value> {
    service_call_pinned(a, t, id, path, v, None).await
}
/// Calls the service only if the installed package still has the digest the caller admitted.
pub async fn service_call_pinned(
    a: &Platform,
    t: &str,
    id: &str,
    path: &str,
    v: &Value,
    digest: Option<&str>,
) -> Result<Value> {
    let audience = Audience::of(parent(a, t).await?.is_some());
    let config = service_endpoint::entry(&process_config::get().services, id, audience);
    let service = service_endpoint::endpoint(&config);
    // A stage without its own endpoint never falls back to the live address, credential or settings.
    if audience == Audience::Stage && service.url.is_none() {
        return Err(bad(
            "This app has no sandbox service; its live service is disabled in private sandboxes",
        ));
    }
    // Background collectors/flows have no HTTP admission middleware. Recheck the
    // current status of the live shop (also for its stages) at the shared egress boundary as well.
    let status: Option<String> = veyndo_core::store::tenants::status_for_scope(&a.db, t).await?;
    if !verified_kernel::shop_request_admissible(
        status.as_deref() == Some("active"),
        status.as_deref() == Some("paused"),
        false,
        false,
    ) {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Shop is unavailable for external app calls".into(),
        ));
    }
    // No URL or credential comes from the manifest, merchant, model or event payload.
    let _admission = admission::admit(a, t, id).await?;
    if v.to_string().len() > 65536 {
        return Err(bad("App request exceeds limit"));
    }
    let manifest = package(a, t, id, true).await?;
    if digest.is_some_and(|d| d != approval::canonical_digest(&manifest)) {
        return Err(conflict("App package changed before service dispatch"));
    }
    if !approval::approved(&manifest, &config) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Package is not approved for this operator service".into(),
        ));
    }
    let url = service.url.as_deref().ok_or(Error(
        StatusCode::SERVICE_UNAVAILABLE,
        "App service is not configured".into(),
    ))?;
    let parsed = reqwest::Url::parse(url).map_err(|_| bad("Invalid service URL"))?;
    if !service_policy::allowed(&parsed, &process_config::get().private_service_origins) {
        return Err(bad(
            "Service requires HTTPS, loopback or an explicitly approved private origin",
        ));
    }
    // The credentials a merchant stored belong to live accounts; the sandbox gets the operator's own token.
    let stored = match audience {
        Audience::Live => secrets::resolve(a, t, &manifest, "service").await?,
        Audience::Stage => None,
    };
    let service_token = stored.unwrap_or_else(|| service.token.clone().unwrap_or_default());
    let mut body = v.clone();
    if !manifest.settings.is_empty() {
        let private_action = path
            .strip_prefix("actions/")
            .and_then(|name| manifest.actions.iter().find(|action| action.name == name))
            .is_some_and(|action| !action.public);
        if private_action {
            let values = declared_settings(a, t, &manifest, &service, audience).await?;
            body.as_object_mut()
                .ok_or(bad("Configured service actions require object input"))?
                .insert("_appSettings".into(), values);
        }
    }
    // Installed configuration shares the transport budget with caller input.
    if body.to_string().len() > 65536 {
        return Err(bad(
            "App request including installed settings exceeds 64 KiB",
        ));
    }
    let mut request = egress::client(&parsed, &process_config::get().private_service_origins)
        .await?
        .post(format!("{}/{path}", url.trim_end_matches('/')))
        .timeout(std::time::Duration::from_secs(5))
        .bearer_auth(service_token)
        .header("x-tenant", t);
    if audience == Audience::Stage {
        request = request.header("x-app-environment", "sandbox");
    }
    let response = request
        .json(&body)
        .send()
        .await
        .map_err(|_| Error(StatusCode::BAD_GATEWAY, "App service unavailable".into()))?;
    if !response.status().is_success() {
        return Err(Error(
            StatusCode::BAD_GATEWAY,
            "App service rejected request".into(),
        ));
    }
    if response.content_length().is_some_and(|n| n > 65536) {
        return Err(bad("App response exceeds limit"));
    }
    http_limits::json_body(response).await
}

/// The declared settings sent along with a private action: what the shop stored, or in a stage only the test
/// values the operator gave the sandbox endpoint.
async fn declared_settings(
    a: &Platform,
    t: &str,
    m: &Manifest,
    service: &Endpoint,
    audience: Audience,
) -> Result<Value> {
    let (values, missing) = match audience {
        Audience::Live => (
            settings::resolve(a, t, m).await?,
            "Complete this app's settings in Apps before running this action",
        ),
        Audience::Stage => (
            veyndo_app_model::settings::declared(&m.settings, &service.settings),
            "The sandbox service of this app has no test values for its required settings",
        ),
    };
    if m.settings.iter().any(|f| {
        f.required
            && values
                .get(&f.key)
                .is_none_or(|v| v.is_null() || v.as_str().is_some_and(str::is_empty))
    }) {
        return Err(bad(missing));
    }
    Ok(values)
}

/// Calls an operator-configured platform service that no package owns (for example the
/// standard `webhooks` connector app). The same live-shop, sandbox, origin and egress policy
/// applies; the connector's own refusal keeps its status so callers can tell a permanent
/// rejection (400/404/409) from back-pressure (429) or unavailability (502).
pub async fn platform_call(
    a: &Platform,
    t: &str,
    id: &str,
    path: &str,
    v: &Value,
) -> Result<Value> {
    if parent(a, t).await?.is_some() {
        return Err(bad("External services are disabled in private sandboxes"));
    }
    let status: Option<String> = veyndo_core::store::tenants::status(&a.db, t).await?;
    if status.as_deref() != Some("active") {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Shop is unavailable for platform service calls".into(),
        ));
    }
    let body = serde_json::to_vec(v).map_err(|_| bad("Invalid platform request"))?;
    if body.len() > 65536 {
        return Err(bad("Platform request exceeds 64 KiB"));
    }
    let service = service_endpoint::endpoint(&process_config::get().services[id]);
    let url = service.url.as_deref().ok_or(Error(
        StatusCode::SERVICE_UNAVAILABLE,
        "Platform service is not configured".into(),
    ))?;
    let parsed = reqwest::Url::parse(url).map_err(|_| bad("Invalid service URL"))?;
    let origins = &process_config::get().private_service_origins;
    if !service_policy::allowed(&parsed, origins) {
        return Err(bad(
            "Service requires HTTPS, loopback or an explicitly approved private origin",
        ));
    }
    let response = egress::client(&parsed, origins)
        .await?
        .post(format!("{}/{path}", url.trim_end_matches('/')))
        .timeout(std::time::Duration::from_secs(5))
        .bearer_auth(service.token.unwrap_or_default())
        .header("x-tenant", t)
        .header("content-type", "application/json")
        .body(body)
        .send()
        .await
        .map_err(|_| {
            Error(
                StatusCode::BAD_GATEWAY,
                "Platform service unavailable".into(),
            )
        })?;
    let code = response.status();
    if code.is_success() {
        return http_limits::json_body(response).await;
    }
    let kept = [
        StatusCode::BAD_REQUEST,
        StatusCode::NOT_FOUND,
        StatusCode::CONFLICT,
        StatusCode::TOO_MANY_REQUESTS,
    ];
    let message = http_limits::json_body(response)
        .await
        .ok()
        .and_then(|v| {
            v.get("error")
                .and_then(Value::as_str)
                .map(|s| s.chars().take(200).collect::<String>())
        })
        .unwrap_or_else(|| "Platform service rejected request".into());
    Err(Error(
        if kept.contains(&code) {
            code
        } else {
            StatusCode::BAD_GATEWAY
        },
        message,
    ))
}
