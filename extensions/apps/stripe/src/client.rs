//! The Stripe API client: pinned version, connected-account header, idempotency keys, no redirects, bounded responses and a strict split between refusal and uncertain outcome.
use crate::config::{Environment, STRIPE_API_VERSION};
use crate::failure::{Failure, Outcome};
use crate::form::Form;
use serde_json::Value;
use std::sync::OnceLock;
use std::time::Duration;

static HTTP: OnceLock<reqwest::Client> = OnceLock::new();

fn http() -> &'static reqwest::Client {
    HTTP.get_or_init(|| {
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            // Below the core's 15-second payment RPC timeout, so a slow Stripe call is reported, not cut off.
            .timeout(Duration::from_secs(12))
            .no_proxy()
            .build()
            .expect("HTTP client")
    })
}

/// A request scoped to one environment and, for direct charges, to one connected account.
pub struct Stripe<'a> {
    pub env: &'a Environment,
    pub account: Option<&'a str>,
}

/// The parts of a Stripe error the service keeps; the message never leaves the service except for card errors shown to the buyer.
pub fn refusal(status: u16, body: &Value) -> Failure {
    let e = &body["error"];
    Failure::Stripe {
        status,
        kind: e["type"]
            .as_str()
            .unwrap_or("api_error")
            .chars()
            .take(40)
            .collect(),
        code: e["code"].as_str().unwrap_or("").chars().take(64).collect(),
        decline: e["decline_code"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(64)
            .collect(),
        intent: e["payment_intent"]["id"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(200)
            .collect(),
    }
}

/// Classifies a Stripe HTTP status: success, definitive refusal, or unknown outcome.
pub fn classify(status: u16, body: Value) -> Outcome<Value> {
    match status {
        200..=299 => Ok(body),
        // A key reused with other parameters is a programming error, never a retryable outcome.
        409 if body["error"]["type"] == "idempotency_error" => Err(Failure::Conflict(
            "Idempotency key reused with different parameters",
        )),
        // Rate limits and lock timeouts were not executed; the core retries the same key.
        409 | 429 => Err(Failure::Uncertain),
        400..=499 => Err(refusal(status, &body)),
        _ => Err(Failure::Uncertain),
    }
}

impl<'a> Stripe<'a> {
    pub fn platform(env: &'a Environment) -> Self {
        Self { env, account: None }
    }
    pub fn connected(env: &'a Environment, account: &'a str) -> Self {
        Self {
            env,
            account: Some(account),
        }
    }

    async fn send(&self, request: reqwest::RequestBuilder) -> Outcome<Value> {
        let mut request = request
            .bearer_auth(&self.env.secret_key)
            .header("Stripe-Version", STRIPE_API_VERSION)
            .header("User-Agent", "Veyndo-Stripe-Provider/1");
        if let Some(account) = self.account {
            request = request.header("Stripe-Account", account);
        }
        let response = request.send().await.map_err(|_| Failure::Uncertain)?;
        let status = response.status().as_u16();
        let raw = veyndo_connector_runtime::network::bytes(response, 1 << 20)
            .await
            .map_err(|_| Failure::Uncertain)?;
        let body: Value = if raw.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&raw).map_err(|_| Failure::Uncertain)?
        };
        classify(status, body)
    }

    fn url(&self, base: &str, path: &str) -> String {
        format!("{}{path}", base.trim_end_matches('/'))
    }

    pub async fn get(&self, path: &str, query: &Form) -> Outcome<Value> {
        let url = self.url(&self.env.api_base, path);
        let url = if query.0.is_empty() {
            url
        } else {
            format!("{url}?{}", query.encode())
        };
        self.send(http().get(url)).await
    }

    /// A POST with an idempotency key; Stripe replays the original result for the same key for 24 hours.
    pub async fn post(&self, path: &str, form: &Form, idempotency: &str) -> Outcome<Value> {
        let request = http()
            .post(self.url(&self.env.api_base, path))
            .header("Content-Type", "application/x-www-form-urlencoded")
            .header("Idempotency-Key", idempotency)
            .body(form.encode());
        self.send(request).await
    }

    pub async fn delete(&self, path: &str) -> Outcome<Value> {
        self.send(http().delete(self.url(&self.env.api_base, path)))
            .await
    }

    /// A POST to the Connect OAuth host (token exchange, deauthorization).
    pub async fn connect(&self, path: &str, form: &Form) -> Outcome<Value> {
        let request = http()
            .post(self.url(&self.env.connect_base, path))
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(form.encode());
        self.send(request).await
    }
}

/// The idempotency key of one logical Stripe mutation, derived from the core's stable request key.
pub fn idempotency(parts: &[&str]) -> String {
    format!("veyndo-{}", &crate::tokens::digest(parts)[..48])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn refusals_and_unknown_outcomes_are_separated() {
        assert!(classify(200, json!({"id":"pi_1"})).is_ok());
        for status in [409, 429, 500, 502, 503] {
            assert_eq!(classify(status, json!({})), Err(Failure::Uncertain));
        }
        let card = classify(
            402,
            json!({"error":{"type":"card_error","code":"card_declined","decline_code":"insufficient_funds","message":"Your card has insufficient funds."}}),
        );
        assert_eq!(
            card,
            Err(Failure::Stripe {
                status: 402,
                kind: "card_error".into(),
                code: "card_declined".into(),
                decline: "insufficient_funds".into(),
                intent: String::new()
            })
        );
        assert!(matches!(
            classify(400, json!({"error":{"type":"invalid_request_error"}})),
            Err(Failure::Stripe { .. })
        ));
    }

    #[test]
    fn idempotency_keys_are_stable_and_bounded() {
        let a = idempotency(&["create", "shop", "attempt", "key"]);
        assert_eq!(a, idempotency(&["create", "shop", "attempt", "key"]));
        assert_ne!(a, idempotency(&["create", "shop", "attempt", "other"]));
        assert!(a.len() <= 255);
    }
}
