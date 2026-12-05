//! The webhooks app of the standard connector service: encrypted subscriptions (endpoint and signing secret), event intake under stable idempotency keys, signed delivery through pinned public-only egress, retry with backoff, dead letter, uncertainty, replay and test delivery.
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::net::SocketAddr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use veyndo_connector_runtime::queue::Job;
use veyndo_connector_runtime::{Error, Result, Store, checked, text};

/// The app id in the connector queue and configuration.
pub const APP: &str = "webhooks";
/// At most this many stored subscriptions per shop (the commerce owner allows 25).
const MAX_SUBSCRIPTIONS: usize = 32;
/// Attempts before a retryable failure becomes a dead letter.
const MAX_ATTEMPTS: i32 = 8;
/// The largest signed body.
const MAX_BODY: usize = 262_144;

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn subscription_id(v: &Value) -> Result<String> {
    let id = text(v, "id");
    checked(
        regex::Regex::new(r"^wh_[a-f0-9]{32}$")
            .unwrap()
            .is_match(&id),
        "Invalid webhook subscription id",
    )?;
    Ok(id)
}

/// The exact loopback origins an operator admitted for local test receivers.
fn test_origins() -> Vec<String> {
    std::env::var("CONNECTOR_WEBHOOK_TEST_ORIGINS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|s| reqwest::Url::parse(s.trim()).ok())
        .filter(|u| u.scheme() == "http" && matches!(u.host_str(), Some("127.0.0.1" | "localhost")))
        .map(|u| u.origin().ascii_serialization())
        .collect()
}

/// An endpoint the connector may reach: public HTTPS without credentials, query or fragment, or an admitted test origin.
pub fn endpoint(url: &str) -> Result<reqwest::Url> {
    let u = reqwest::Url::parse(url).map_err(|_| Error::Invalid("Invalid webhook URL"))?;
    checked(
        url.len() <= 2000
            && u.username().is_empty()
            && u.password().is_none()
            && u.query().is_none()
            && u.fragment().is_none(),
        "Webhook URL must not carry credentials, query or fragment",
    )?;
    if u.scheme() == "https" {
        if let Ok(ip) = u.host_str().unwrap_or("").trim_matches(['[', ']']).parse() {
            checked(
                veyndo_runtime::network_policy::public_address(ip),
                "Private webhook destinations are prohibited",
            )?;
        }
        return Ok(u);
    }
    checked(
        test_origins().contains(&u.origin().ascii_serialization()),
        "Webhook endpoints require public HTTPS",
    )?;
    Ok(u)
}

/// The connector actions the commerce owner calls.
pub async fn action(store: &Store, t: &str, name: &str, v: &Value) -> Result<Value> {
    match name {
        "subscribe" => subscribe(store, t, v).await,
        "unsubscribe" => unsubscribe(store, t, v).await,
        "test" => test(store, t, v).await,
        "replay" => replay(store, t, v).await,
        "deliveries" => {
            let id = subscription_id(v)?;
            Ok(json!({"elements": store.jobs_with_prefix(t, APP, &format!("wh:{id}:"), 50).await?}))
        }
        _ => Err(Error::Invalid("Unknown webhook action")),
    }
}

/// Creates or replaces a subscription; a new secret may keep the previous one valid for `graceSeconds`.
async fn subscribe(store: &Store, t: &str, v: &Value) -> Result<Value> {
    let id = subscription_id(v)?;
    let url = endpoint(&text(v, "url"))?;
    let revision = v["revision"]
        .as_i64()
        .filter(|r| *r >= 1)
        .ok_or(Error::Invalid("Invalid revision"))?;
    let grace = v["graceSeconds"].as_u64().unwrap_or(0).min(604_800);
    let mut tx = store.tx(t).await?;
    store.lock(&mut tx, t, APP).await?;
    let mut current = store.get_tx(&mut tx, t, APP).await?;
    if !current["subscriptions"].is_object() {
        current["subscriptions"] = json!({});
    }
    let existing = current["subscriptions"][&id].clone();
    let count = current["subscriptions"]
        .as_object()
        .map(|m| m.len())
        .unwrap_or(0);
    checked(
        existing.is_object() || count < MAX_SUBSCRIPTIONS,
        "Too many webhook subscriptions",
    )?;
    checked(
        existing["revision"].as_i64().is_none_or(|r| r <= revision),
        "Stale webhook revision",
    )?;
    let mut next = json!({"url": url.as_str(), "active": v["active"] != false, "revision": revision,
        "secret": existing["secret"], "previous": existing["previous"], "previousUntil": existing["previousUntil"]});
    if let Some(secret) = v["secret"].as_str() {
        checked(
            secret.len() >= 32 && secret.len() <= 200 && secret.is_ascii(),
            "Invalid signing secret",
        )?;
        let replaced = existing["secret"]
            .as_str()
            .filter(|old| *old != secret && grace > 0);
        next["previous"] = json!(replaced);
        next["previousUntil"] = json!(replaced.map(|_| now() + grace));
        next["secret"] = json!(secret);
    }
    checked(next["secret"].is_string(), "Signing secret required")?;
    current["subscriptions"][&id] = next;
    current["revision"] = json!(current["revision"].as_u64().unwrap_or(0) + 1);
    store.save(&mut tx, t, APP, &current).await?;
    tx.commit().await?;
    Ok(json!({"id": id, "revision": revision}))
}

async fn unsubscribe(store: &Store, t: &str, v: &Value) -> Result<Value> {
    let id = subscription_id(v)?;
    let mut tx = store.tx(t).await?;
    store.lock(&mut tx, t, APP).await?;
    let mut current = store.get_tx(&mut tx, t, APP).await?;
    let removed = current["subscriptions"]
        .as_object_mut()
        .and_then(|m| m.remove(&id))
        .is_some();
    current["revision"] = json!(current["revision"].as_u64().unwrap_or(0) + 1);
    store.save(&mut tx, t, APP, &current).await?;
    tx.commit().await?;
    Ok(json!({"removed": removed}))
}

async fn subscription(store: &Store, t: &str, id: &str) -> Result<Value> {
    let current = store.get(t, APP).await?;
    let s = current["subscriptions"][id].clone();
    checked(s.is_object(), "Unknown webhook subscription")?;
    Ok(s)
}

async fn test(store: &Store, t: &str, v: &Value) -> Result<Value> {
    let id = subscription_id(v)?;
    subscription(store, t, &id).await?;
    let nonce = text(v, "nonce");
    checked(
        regex::Regex::new(r"^[a-f0-9]{32}$")
            .unwrap()
            .is_match(&nonce),
        "Invalid test nonce",
    )?;
    store
        .enqueue(t, APP, &format!("wh:{id}:test:{nonce}"),
            &json!({"subscription": id, "eventId": 0, "kind": "webhook.test", "data": {"test": true}}))
        .await
}

/// Queues a handed-off event again under the next `:r{n}` key; the worker signs it with the current endpoint and secret.
async fn replay(store: &Store, t: &str, v: &Value) -> Result<Value> {
    let id = subscription_id(v)?;
    let event = v["eventId"]
        .as_i64()
        .filter(|e| *e > 0)
        .ok_or(Error::Invalid("Invalid event ID"))?;
    subscription(store, t, &id).await?;
    let key = format!("wh:{id}:{event}");
    let payload = store
        .job_payload(t, APP, &key)
        .await?
        .ok_or(Error::Invalid("Unknown webhook delivery"))?;
    let replays = store
        .jobs_with_prefix(t, APP, &format!("{key}:r"), 200)
        .await?
        .len();
    checked(replays < 20, "Replay limit reached for this event")?;
    store
        .enqueue(t, APP, &format!("{key}:r{}", replays + 1), &payload)
        .await
}

/// Accepts one event of a subscription from the commerce hand-off worker under its stable idempotency key.
pub async fn receive(store: &Store, t: &str, v: &Value) -> Result<Value> {
    let id = text(v, "subscriptionId");
    let event = v["eventId"]
        .as_i64()
        .filter(|e| *e > 0)
        .ok_or(Error::Invalid("Invalid event ID"))?;
    let kind = text(v, "kind");
    checked(
        v["apiVersion"] == "1"
            && v["tenant"] == t
            && v["app"] == APP
            && v["idempotencyKey"] == format!("{t}:{APP}:{id}:{event}")
            && !kind.is_empty()
            && kind.len() <= 100
            && v["data"].is_object(),
        "Invalid webhook event envelope",
    )?;
    let s = subscription(store, t, &subscription_id(&json!({"id": id}))?).await?;
    if s["active"] == false {
        return Ok(json!({"ignored": true}));
    }
    store
        .enqueue(
            t,
            APP,
            &format!("wh:{id}:{event}"),
            &json!({"subscription": id, "eventId": event, "kind": kind, "data": v["data"]}),
        )
        .await
}

fn sign(secret: &str, stamp: u64, body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key");
    mac.update(format!("{stamp}.").as_bytes());
    mac.update(body);
    mac.finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The signature header: `t=<unix seconds>,v1=<hex>` with a second `v1` during a rotation grace period.
pub fn signature(s: &Value, stamp: u64, body: &[u8]) -> Result<String> {
    let secret = s["secret"]
        .as_str()
        .ok_or(Error::Invalid("Signing secret missing"))?;
    let mut header = format!("t={stamp},v1={}", sign(secret, stamp, body));
    if let (Some(previous), Some(until)) = (s["previous"].as_str(), s["previousUntil"].as_u64())
        && until > stamp
    {
        header.push_str(&format!(",v1={}", sign(previous, stamp, body)));
    }
    Ok(header)
}

/// How a delivery attempt ended, as the queue records it.
pub struct Outcome {
    pub state: &'static str,
    pub result: Value,
    pub delay: u64,
}

fn retry(attempts: i32, hint: Option<u64>, result: Value) -> Outcome {
    if attempts >= MAX_ATTEMPTS {
        return Outcome {
            state: "failed",
            result: json!({"deadLetter": true, "last": result}),
            delay: 0,
        };
    }
    let backoff = 30u64
        .saturating_mul(1 << (attempts.clamp(1, 8) - 1))
        .min(3600);
    Outcome {
        state: "queued",
        result,
        delay: hint.unwrap_or(backoff).clamp(backoff.min(30), 3600),
    }
}

/// A client pinned to the endpoint's resolved addresses; every address must be public unless the origin is an admitted test receiver.
async fn client(url: &reqwest::Url) -> std::result::Result<reqwest::Client, Outcome> {
    let host = url.host_str().unwrap_or("").to_owned();
    let port = url.port_or_known_default().unwrap_or(443);
    let test = url.scheme() == "http";
    let resolved = tokio::time::timeout(
        Duration::from_secs(3),
        tokio::net::lookup_host((host.as_str(), port)),
    )
    .await;
    let addresses: Vec<SocketAddr> = match resolved {
        Ok(Ok(a)) => a.collect(),
        _ => {
            return Err(Outcome {
                state: "queued",
                result: json!({"error": "Endpoint DNS resolution failed"}),
                delay: 60,
            });
        }
    };
    let allowed = |a: &SocketAddr| {
        if test {
            a.ip().is_loopback()
        } else {
            veyndo_runtime::network_policy::public_address(a.ip())
        }
    };
    if addresses.is_empty() || addresses.len() > 16 || !addresses.iter().all(allowed) {
        return Err(Outcome {
            state: "failed",
            result: json!({"error": "Endpoint resolves to a disallowed address"}),
            delay: 0,
        });
    }
    reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .resolve_to_addrs(&host, &addresses)
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|_| Outcome {
            state: "queued",
            result: json!({"error": "Transport unavailable"}),
            delay: 60,
        })
}

/// Sends one queued delivery: connection failures before the request and 408/425/429/5xx answers retry with backoff; other answers and exhausted retries are dead letters; a request without a confirmed answer is uncertain.
pub async fn deliver(store: &Store, j: &Job) -> Outcome {
    match attempt(store, j).await {
        Ok(o) | Err(o) => o,
    }
}

async fn attempt(store: &Store, j: &Job) -> std::result::Result<Outcome, Outcome> {
    let rejected = |e: &str| Outcome {
        state: "failed",
        result: json!({"error": e}),
        delay: 0,
    };
    let id = text(&j.payload, "subscription");
    let s = match store.get(&j.tenant, APP).await {
        Ok(c) => c["subscriptions"][&id].clone(),
        Err(_) => {
            return Err(Outcome {
                state: "queued",
                result: json!({"error": "Configuration unavailable; nothing sent"}),
                delay: 30,
            });
        }
    };
    if !s.is_object() || s["active"] == false {
        return Err(rejected("Subscription removed or paused"));
    }
    let url = endpoint(s["url"].as_str().unwrap_or(""))
        .map_err(|_| rejected("Endpoint no longer admitted"))?;
    let stamp = now();
    let body = serde_json::to_vec(&json!({
        "id": j.id, "type": j.payload["kind"], "eventId": j.payload["eventId"],
        "tenant": j.tenant, "createdAt": stamp, "attempt": j.attempts, "data": j.payload["data"],
    }))
    .map_err(|_| rejected("Unserializable event"))?;
    if body.len() > MAX_BODY {
        return Err(rejected("Event exceeds 256 KiB"));
    }
    let signature = signature(&s, stamp, &body).map_err(|_| rejected("Signing secret missing"))?;
    let client = client(&url).await?;
    let sent = client
        .post(url.as_str())
        .header("content-type", "application/json")
        .header("user-agent", "Veyndo-Webhooks/1")
        .header("veyndo-webhook-id", &j.id)
        .header("veyndo-event", j.payload["kind"].as_str().unwrap_or(""))
        .header("veyndo-timestamp", stamp.to_string())
        .header("veyndo-signature", signature)
        .body(body)
        .send()
        .await;
    let response = match sent {
        Ok(r) => r,
        // No connection, no request: safe to retry.
        Err(e) if e.is_connect() => {
            return Ok(retry(
                j.attempts,
                None,
                json!({"error": "Endpoint unreachable"}),
            ));
        }
        Err(_) => {
            return Ok(Outcome {
                state: "uncertain",
                result: json!({"error": "Endpoint outcome not confirmed; replay to resend"}),
                delay: 0,
            });
        }
    };
    let code = response.status().as_u16();
    let hint = response
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    let result = json!({"status": code});
    Ok(match code {
        200..=299 => Outcome {
            state: "completed",
            result,
            delay: 0,
        },
        408 | 425 | 429 | 500..=599 => retry(j.attempts, hint, result),
        _ => Outcome {
            state: "failed",
            result: json!({"status": code, "deadLetter": true}),
            delay: 0,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints_are_public_https_unless_an_exact_test_origin() {
        assert!(endpoint("https://hooks.example/in").is_ok());
        for url in [
            "http://hooks.example/in",
            "https://10.0.0.1/in",
            "https://u:p@hooks.example/",
            "https://hooks.example/?a=1",
            "http://127.0.0.1:9/in",
        ] {
            assert!(endpoint(url).is_err(), "{url}");
        }
    }

    #[test]
    fn signatures_cover_timestamp_and_body_and_both_secrets_during_grace() {
        let s = json!({"secret": "a".repeat(32), "previous": "b".repeat(32), "previousUntil": 200});
        let h = signature(&s, 100, b"{}").unwrap();
        assert!(h.starts_with("t=100,v1="));
        assert_eq!(h.matches("v1=").count(), 2);
        assert_eq!(signature(&s, 300, b"{}").unwrap().matches("v1=").count(), 1);
        assert_ne!(sign("k", 1, b"x"), sign("k", 2, b"x"));
    }

    #[test]
    fn retries_back_off_and_end_in_a_dead_letter() {
        assert_eq!(retry(1, None, json!({})).delay, 30);
        assert_eq!(retry(3, None, json!({})).delay, 120);
        assert_eq!(retry(7, Some(99_999), json!({})).delay, 3600);
        assert_eq!(retry(MAX_ATTEMPTS, None, json!({})).state, "failed");
    }
}
