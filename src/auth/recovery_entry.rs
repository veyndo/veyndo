//! Password recovery entry: the operator's own identity service, or a mailed link through the Email app of the shop the operator names. Browsers choose neither.
use crate::foundation::App;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use std::env;
use veyndo::tenant_scope::{Scope, scoped};
use veyndo_core::document::{lenient, view};
use veyndo_core::{Error, Result, host_names};
use veyndo_identity::service::recovery::{self, Mail};

/// The configured identity service entry, when it is complete and a plain HTTPS address.
fn broker_url() -> Option<String> {
    let configured = env::var("IDENTITY_BROKER_KEY").is_ok_and(|k| k.len() >= 64)
        && env::var("IDENTITY_BROKER_ISSUER").is_ok();
    let url = env::var("IDENTITY_RECOVERY_URL").ok()?;
    let valid = reqwest::Url::parse(&url).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str().is_some()
            && u.username().is_empty()
            && u.password().is_none()
            && u.query().is_none()
            && u.fragment().is_none()
    });
    (configured && valid).then_some(url)
}

/// `GET /api/auth/recovery`: where a person can recover a password: an identity service (`url`) or a mailed link (`mail`).
pub(crate) async fn entry() -> Result<Json<Value>> {
    let url = broker_url();
    let mail = url.is_none() && crate::runtime_config::get().account_mail_shop.is_some();
    Ok(Json(
        json!({"available":url.is_some() || mail,"url":url,"mail":mail}),
    ))
}

/// The fields of a recovery request.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RequestInput {
    #[serde(deserialize_with = "lenient")]
    locale: Option<String>,
}

/// The parts of the Email app's status that decide whether it can send.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct MailStatus {
    #[serde(deserialize_with = "lenient")]
    connected: bool,
    #[serde(deserialize_with = "lenient")]
    settings: MailSettings,
}
/// The Email app's switches: delivery on, and the test mode that sends nothing.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct MailSettings {
    #[serde(deserialize_with = "lenient")]
    enabled: bool,
    #[serde(deserialize_with = "lenient")]
    dry_run: bool,
}

/// `POST /api/auth/recovery`: mails a password link to the account's own address. The answer is the same for a known and an unknown address.
pub(crate) async fn request(
    State(a): State<App>,
    Json(v): Json<Value>,
) -> Result<(StatusCode, Json<Value>)> {
    let shop = crate::runtime_config::get()
        .account_mail_shop
        .as_deref()
        .ok_or_else(|| unavailable("set ACCOUNT_MAIL_SHOP to the shop whose Email app sends it"))?;
    let address = super::email(&v)?;
    ready(&a, shop).await?;
    let locale = view::<RequestInput>(&v).locale.unwrap_or_default();
    let mail = recovery::prepare(&a, &address, &locale, &host_names::studio_origin()).await?;
    if let Some(mail) = mail {
        // The answer does not wait for the delivery, so its duration does not tell whether the account exists.
        tokio::spawn(scoped(Scope::System, deliver(a.clone(), shop, mail)));
    }
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({"accepted":true,"minutes":veyndo_identity::domain::recovery_token::MINUTES})),
    ))
}

/// Refuses before any account is looked up when the mail shop cannot send.
async fn ready(a: &App, shop: &str) -> Result<()> {
    let status = crate::apps::service_call(a, shop, "email", "actions/status", &json!({}))
        .await
        .map_err(|e| {
            tracing::warn!(shop, reason = %e.1, "account mail is unavailable");
            unavailable("the Email app of the mail shop is not installed or does not answer")
        })?;
    let status: MailStatus = view(&status);
    if !status.connected || !status.settings.enabled || status.settings.dry_run {
        return Err(unavailable(
            "the Email app of the mail shop is not connected, is switched off or is in test mode",
        ));
    }
    Ok(())
}

fn unavailable(reason: &str) -> Error {
    Error(
        StatusCode::SERVICE_UNAVAILABLE,
        format!("Password recovery by mail is not available: {reason}"),
    )
}

/// Hands one message to the mail shop's delivery queue; a refusal is logged without the address or the link.
async fn deliver(a: App, shop: &'static str, mail: Mail) {
    let body = json!({
        "requestKey":mail.request_key,
        "message":{"to":[mail.to],"subject":mail.text.subject,"text":mail.text.text,"html":mail.text.html},
    });
    if let Err(e) = crate::apps::service_call(&a, shop, "email", "actions/send", &body).await {
        tracing::error!(shop, reason = %e.1, "account recovery mail was not accepted");
    }
}
