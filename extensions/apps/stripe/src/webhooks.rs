//! Stripe webhooks: signature and replay verification for platform and Connect endpoints, account and attempt attribution, event deduplication and forwarding as the core's signed notification; event payloads never settle money.
use crate::config::{Config, Environment};
use crate::failure::Failure;
use crate::onboarding;
use crate::store;
use crate::tokens;
use axum::http::StatusCode;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::time::Duration;
use veyndo_connector_runtime::Store;

/// Stripe's default signature tolerance.
pub const TOLERANCE: i64 = 300;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() != 64 {
        return None;
    }
    (0..64)
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

/// Verifies `Stripe-Signature` (`t=…,v1=…`) against any configured secret within the tolerance.
pub fn verify(
    secrets: &[String],
    header: &str,
    body: &[u8],
    now: i64,
) -> Result<i64, &'static str> {
    let mut stamp = None;
    let mut signatures = vec![];
    for part in header.split(',') {
        match part.trim().split_once('=') {
            Some(("t", v)) => stamp = v.parse::<i64>().ok(),
            Some(("v1", v)) => signatures.extend(unhex(v)),
            _ => {}
        }
    }
    let stamp = stamp.ok_or("Signature timestamp missing")?;
    if (now - stamp).abs() > TOLERANCE {
        return Err("Signature timestamp outside tolerance");
    }
    for secret in secrets {
        for signature in &signatures {
            let mut mac =
                Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map_err(|_| "Invalid secret")?;
            mac.update(stamp.to_string().as_bytes());
            mac.update(b".");
            mac.update(body);
            if mac.verify_slice(signature).is_ok() {
                return Ok(stamp);
            }
        }
    }
    Err("No valid Stripe signature")
}

/// What an event is about.
#[derive(Debug, PartialEq, Eq)]
pub enum Target {
    /// A PaymentIntent of an attempt, with the optional notification topic.
    Intent(String, Option<&'static str>),
    /// A connected account's status or money movements.
    Account(String),
    /// A saved payment method that stopped being usable.
    PaymentMethod(String),
    Ignore,
}

/// Routes an event type to its target object.
pub fn target(event: &Value) -> Target {
    let kind = event["type"].as_str().unwrap_or("");
    let o = &event["data"]["object"];
    let id = |v: &Value| v.as_str().map(str::to_owned);
    let account = || {
        id(&event["account"]).or_else(|| (o["object"] == "account").then(|| id(&o["id"])).flatten())
    };
    let intent = if kind.starts_with("payment_intent.") {
        id(&o["id"])
    } else if kind.starts_with("charge.")
        || kind.starts_with("refund.")
        || kind.starts_with("review.")
    {
        id(&o["payment_intent"])
    } else if kind.starts_with("terminal.reader.action_") {
        id(&o["action"]["process_payment_intent"]["payment_intent"])
    } else {
        None
    };
    if let Some(pi) = intent {
        return Target::Intent(pi, kind.starts_with("charge.dispute.").then_some("dispute"));
    }
    if (kind == "payment_method.detached"
        || (kind == "mandate.updated" && o["status"] == "inactive"))
        && let Some(pm) = id(if kind == "mandate.updated" {
            &o["payment_method"]
        } else {
            &o["id"]
        })
    {
        return Target::PaymentMethod(pm);
    }
    if (kind.starts_with("account.")
        || kind.starts_with("payout.")
        || kind.starts_with("capability.")
        || kind.starts_with("setup_intent.")
        || kind.starts_with("mandate.")
        || kind == "balance.available")
        && let Some(a) = account()
    {
        return Target::Account(a);
    }
    Target::Ignore
}

/// The signed notification body the core accepts for an attempt.
pub fn notification(
    app: &str,
    env: &Environment,
    i: &store::Intent,
    event_id: &str,
    topic: Option<&str>,
) -> Value {
    let mut v = json!({"apiVersion":"1","provider":app,"adapterVersion":i.adapter_version,"tenant":i.tenant,"environment":env.name,"accountRef":i.account_ref,"reference":i.intent_id,"attemptId":i.attempt,"eventId":event_id});
    if let Some(t) = topic {
        v["topic"] = json!(t);
    }
    v
}

/// `x-payment-signature`: HMAC-SHA256 over `timestamp + '.' + body` with the service credential.
pub fn sign(token: &str, stamp: i64, body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(token.as_bytes()).expect("HMAC key");
    mac.update(stamp.to_string().as_bytes());
    mac.update(b".");
    mac.update(body);
    hex(&mac.finalize().into_bytes())
}

/// Delivers a notification; `Ok(true)` accepted, `Ok(false)` permanently refused, `Err` retry later.
async fn forward(
    app: &str,
    env: &Environment,
    tenant: &str,
    body: &Value,
) -> Result<bool, Failure> {
    let raw = body.to_string();
    let stamp = tokens::now();
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .no_proxy()
        .build()
        .map_err(|_| Failure::Uncertain)?;
    let r = client
        .post(format!(
            "{}/store-api/payment-providers/{app}/webhooks",
            env.core_url
        ))
        .header("content-type", "application/json")
        .header("x-tenant", tenant)
        .header("x-payment-timestamp", stamp.to_string())
        .header(
            "x-payment-signature",
            sign(&env.service_token, stamp, raw.as_bytes()),
        )
        .body(raw)
        .send()
        .await
        .map_err(|_| Failure::Uncertain)?;
    match r.status().as_u16() {
        200..=299 => Ok(true),
        400..=499 => Ok(false),
        _ => Err(Failure::Uncertain),
    }
}

/// The response Stripe receives: 2xx stops its retries, 5xx asks it to deliver again later.
pub type Answer = (StatusCode, Value);

fn ok(v: Value) -> Answer {
    (StatusCode::OK, v)
}

async fn intent_event(
    store: &Store,
    cfg: &Config,
    env: &Environment,
    event: &Value,
    pi: &str,
    topic: Option<&'static str>,
) -> Answer {
    let id = event["id"].as_str().unwrap_or_default();
    let Ok(Some(i)) = store::intent_by_remote(store, &env.name, pi).await else {
        return ok(json!({"ignored":"unknown_payment"}));
    };
    // Connect events name the connected account; it must be the attempt's own account.
    if event["account"].as_str().is_some_and(|a| a != i.account_id)
        || (event["account"].is_null() && !i.account_id.is_empty())
    {
        return ok(json!({"ignored":"account_mismatch"}));
    }
    match store::record_event(
        store,
        &i.tenant,
        &env.name,
        id,
        event["type"].as_str().unwrap_or(""),
        &i.account_id,
    )
    .await
    {
        Ok(true) => return ok(json!({"duplicate":true})),
        Ok(false) => {}
        Err(_) => return (StatusCode::SERVICE_UNAVAILABLE, json!({"retry":true})),
    }
    let body = notification(&cfg.app, env, &i, id, topic);
    match forward(&cfg.app, env, &i.tenant, &body).await {
        Ok(accepted) => {
            let outcome = if accepted { "forwarded" } else { "refused" };
            if store::finish_event(store, &i.tenant, &env.name, id, outcome)
                .await
                .is_err()
            {
                return (StatusCode::SERVICE_UNAVAILABLE, json!({"retry":true}));
            }
            ok(json!({"forwarded":accepted}))
        }
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, json!({"retry":true})),
    }
}

async fn account_event(
    store: &Store,
    env: &Environment,
    event: &Value,
    account_id: &str,
    revoked_method: Option<&str>,
) -> Answer {
    let Ok(Some(mut a)) = store::account_by_stripe_id(store, &env.name, account_id).await else {
        return ok(json!({"ignored":"unknown_account"}));
    };
    let id = event["id"].as_str().unwrap_or_default();
    match store::record_event(
        store,
        &a.tenant,
        &env.name,
        id,
        event["type"].as_str().unwrap_or(""),
        account_id,
    )
    .await
    {
        Ok(true) => return ok(json!({"duplicate":true})),
        Ok(false) => {}
        Err(_) => return (StatusCode::SERVICE_UNAVAILABLE, json!({"retry":true})),
    }
    let kind = event["type"].as_str().unwrap_or("");
    let next = if kind == "account.application.deauthorized" {
        Some("disconnected")
    } else if kind == "account.updated" && a.state != "disconnected" {
        Some(if onboarding::ready(&event["data"]["object"]) {
            "connected"
        } else {
            "pending"
        })
    } else {
        None
    };
    let mut failed = false;
    if let Some(state) = next.filter(|s| *s != a.state) {
        a.state = state.into();
        failed |= match store.tx(&a.tenant).await {
            Ok(mut tx) => {
                store::update_account(&mut tx, &env.name, &a).await.is_err()
                    || tx.commit().await.is_err()
            }
            Err(_) => true,
        };
    }
    if let Some(pm) = revoked_method {
        failed |= store::revoke_payment_method(store, &env.name, account_id, pm)
            .await
            .is_err();
    }
    if failed
        || store::finish_event(store, &a.tenant, &env.name, id, "observed")
            .await
            .is_err()
    {
        return (StatusCode::SERVICE_UNAVAILABLE, json!({"retry":true}));
    }
    ok(json!({"observed":true}))
}

/// Handles one delivery to `/webhooks/{environment}`.
pub async fn receive(
    store: &Store,
    cfg: &Config,
    environment: &str,
    signature: &str,
    raw: &[u8],
) -> Answer {
    let Some(env) = cfg.environment(environment) else {
        return (
            StatusCode::NOT_FOUND,
            json!({"error":"Unknown environment"}),
        );
    };
    if verify(&env.webhook_secrets, signature, raw, tokens::now()).is_err() {
        return (
            StatusCode::BAD_REQUEST,
            json!({"error":"Invalid signature"}),
        );
    }
    let Ok(event) = serde_json::from_slice::<Value>(raw) else {
        return (StatusCode::BAD_REQUEST, json!({"error":"Invalid event"}));
    };
    if event["object"] != "event"
        || !event["id"]
            .as_str()
            .is_some_and(|i| i.starts_with("evt_") && i.len() <= 100)
        || event["livemode"] != env.livemode()
    {
        return (
            StatusCode::BAD_REQUEST,
            json!({"error":"Event does not belong to this environment"}),
        );
    }
    match target(&event) {
        Target::Intent(pi, topic) => intent_event(store, cfg, env, &event, &pi, topic).await,
        Target::Account(a) => account_event(store, env, &event, &a, None).await,
        Target::PaymentMethod(pm) => match event["account"].as_str() {
            Some(a) => account_event(store, env, &event, a, Some(&pm)).await,
            None => ok(json!({"ignored":"platform_method"})),
        },
        Target::Ignore => ok(json!({"ignored":"type"})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(secret: &str, stamp: i64, body: &[u8]) -> String {
        format!("t={stamp},v1={}", sign(secret, stamp, body))
    }

    #[test]
    fn a_valid_signature_verifies_with_any_configured_secret() {
        let body = br#"{"id":"evt_1"}"#;
        let secrets = vec![
            "whsec_platform_secret".to_owned(),
            "whsec_connect_secret".to_owned(),
        ];
        assert_eq!(
            verify(
                &secrets,
                &header("whsec_connect_secret", 1000, body),
                body,
                1100
            ),
            Ok(1000)
        );
        let both = format!(
            "t=1000,v1={},v1={}",
            "0".repeat(64),
            sign("whsec_platform_secret", 1000, body)
        );
        assert!(verify(&secrets, &both, body, 1000).is_ok());
    }

    #[test]
    fn negative_controls_wrong_secret_tampered_body_and_replayed_timestamp() {
        let body = br#"{"id":"evt_1"}"#;
        let secrets = vec!["whsec_platform_secret".to_owned()];
        assert!(verify(&secrets, &header("whsec_attacker", 1000, body), body, 1000).is_err());
        assert!(
            verify(
                &secrets,
                &header("whsec_platform_secret", 1000, body),
                br#"{"id":"evt_2"}"#,
                1000
            )
            .is_err()
        );
        assert!(
            verify(
                &secrets,
                &header("whsec_platform_secret", 1000, body),
                body,
                1000 + TOLERANCE + 1
            )
            .is_err()
        );
        assert!(
            verify(
                &secrets,
                &header("whsec_platform_secret", 2000, body),
                body,
                1000
            )
            .is_err()
        );
        assert!(verify(&secrets, "v1=abc", body, 1000).is_err());
        let v0 = format!("t=1000,v0={}", sign("whsec_platform_secret", 1000, body));
        assert!(verify(&secrets, &v0, body, 1000).is_err());
    }

    #[test]
    fn events_route_to_their_payment_account_or_method() {
        let e = |t: &str, o: Value| json!({"type":t,"account":"acct_1","data":{"object":o}});
        assert_eq!(
            target(&e("payment_intent.succeeded", json!({"id":"pi_1"}))),
            Target::Intent("pi_1".into(), None)
        );
        assert_eq!(
            target(&e(
                "charge.refund.updated",
                json!({"object":"refund","payment_intent":"pi_2"})
            )),
            Target::Intent("pi_2".into(), None)
        );
        assert_eq!(
            target(&e(
                "charge.dispute.created",
                json!({"object":"dispute","payment_intent":"pi_3"})
            )),
            Target::Intent("pi_3".into(), Some("dispute"))
        );
        assert_eq!(
            target(&e(
                "terminal.reader.action_succeeded",
                json!({"action":{"process_payment_intent":{"payment_intent":"pi_4"}}})
            )),
            Target::Intent("pi_4".into(), None)
        );
        assert_eq!(
            target(&e(
                "account.updated",
                json!({"object":"account","id":"acct_1"})
            )),
            Target::Account("acct_1".into())
        );
        assert_eq!(
            target(&e("payout.paid", json!({"object":"payout","id":"po_1"}))),
            Target::Account("acct_1".into())
        );
        assert_eq!(
            target(&e("setup_intent.succeeded", json!({"id":"seti_1"}))),
            Target::Account("acct_1".into())
        );
        assert_eq!(
            target(&e(
                "mandate.updated",
                json!({"status":"inactive","payment_method":"pm_1"})
            )),
            Target::PaymentMethod("pm_1".into())
        );
        assert_eq!(
            target(&e("payment_method.detached", json!({"id":"pm_2"}))),
            Target::PaymentMethod("pm_2".into())
        );
        assert_eq!(
            target(&e("invoice.paid", json!({"id":"in_1"}))),
            Target::Ignore
        );
    }

    #[test]
    fn the_forwarded_notification_names_only_the_attempt_identity() {
        let env = Environment::parse("sandbox", &crate::config::tests::sandbox()).unwrap();
        let i = store::Intent {
            tenant: "workshop".into(),
            attempt: "att1".into(),
            intent_id: "pi_1".into(),
            account_ref: "sa_ref".into(),
            account_id: "acct_1".into(),
            adapter_version: "1.0.0".into(),
            data: json!({"returnUrl":"https://x"}),
        };
        let v = notification("stripe", &env, &i, "evt_1", Some("dispute"));
        assert_eq!(
            v,
            json!({"apiVersion":"1","provider":"stripe","adapterVersion":"1.0.0","tenant":"workshop","environment":"sandbox","accountRef":"sa_ref","reference":"pi_1","attemptId":"att1","eventId":"evt_1","topic":"dispute"})
        );
        // The core checks exactly this signature construction.
        assert_eq!(sign("k", 5, b"{}").len(), 64);
    }
}
