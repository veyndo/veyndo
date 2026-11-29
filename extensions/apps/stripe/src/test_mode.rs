//! Opt-in check against real Stripe test mode: the pinned client, idempotency and the receipt mapping on real objects; runs only with `STRIPE_TEST_SECRET_KEY` and never prints a key.
use crate::client::Stripe;
use crate::config::Environment;
use crate::form::Form;
use crate::intents::intent_form;
use crate::methods;
use crate::receipts::{self, Capture, Invoice};
use serde_json::json;

fn environment(secret: &str) -> Environment {
    let webhook = std::env::var("STRIPE_TEST_WEBHOOK_SECRET")
        .unwrap_or_else(|_| "whsec_not_used_by_this_check".into());
    Environment::parse(
        "sandbox",
        &json!({"serviceToken":"opt-in-test-mode-service-credential","secretKey":secret,"publishableKey":"pk_test_not_used_by_this_check","webhookSecrets":[webhook],"coreUrl":"https://commerce.invalid","publicUrl":"https://pay.invalid/payments/stripe"}),
    )
    .expect("STRIPE_TEST_SECRET_KEY must be a Stripe test-mode secret or restricted key")
}

/// `cargo test -p veyndo-provider-stripe -- --ignored test_mode` with `STRIPE_TEST_SECRET_KEY` set.
#[tokio::test]
#[ignore = "needs STRIPE_TEST_SECRET_KEY; talks to Stripe test mode"]
async fn test_mode_authorize_capture_refund_and_idempotency() {
    let Ok(secret) = std::env::var("STRIPE_TEST_SECRET_KEY") else {
        eprintln!("SKIP Stripe test mode: STRIPE_TEST_SECRET_KEY is not set");
        return;
    };
    let env = environment(&secret);
    let account = std::env::var("STRIPE_TEST_CONNECTED_ACCOUNT").ok();
    let stripe = match &account {
        Some(a) => Stripe::connected(&env, a),
        None => Stripe::platform(&env),
    };
    let run = format!("{}", crate::tokens::now());
    let mut body = crate::receipts::tests::body();
    body["intent"] = json!("authorize");
    body["attemptId"] = json!(format!("testmode-{run}"));
    body["operation"] = json!("create");
    let inv = Invoice::parse(&body).unwrap();
    let mut f = intent_form(
        &env,
        &inv,
        methods::find("card").unwrap(),
        &json!({"number":"test-mode"}),
    )
    .unwrap();
    f.set("payment_method", "pm_card_visa")
        .set("confirm", "true");
    let key = format!("veyndo-test-mode-{run}");
    let pi = stripe
        .post("/v1/payment_intents", &f, &key)
        .await
        .expect("create");
    let replay = stripe
        .post("/v1/payment_intents", &f, &key)
        .await
        .expect("replay");
    assert_eq!(
        pi["id"], replay["id"],
        "the same idempotency key returns the same PaymentIntent"
    );
    let id = pi["id"].as_str().unwrap().to_owned();
    let mut inv = inv;
    inv.reference = Some(id.clone());
    let v = receipts::financial(&inv, &pi, &[], &[], None).unwrap();
    assert_eq!(
        (v["status"].as_str(), v["authorizedAmountMinor"].as_i64()),
        (Some("authorized"), Some(1999))
    );
    let mut c = Form::new();
    c.set("amount_to_capture", 1000);
    let captured = stripe
        .post(
            &format!("/v1/payment_intents/{id}/capture"),
            &c,
            &format!("{key}-capture"),
        )
        .await
        .expect("capture");
    let charge = captured["latest_charge"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let partial = [Capture {
        id: format!("{charge}.1"),
        amount: 1000,
        request_key: None,
    }];
    let v = receipts::financial(&inv, &captured, &partial, &[], None).unwrap();
    assert_eq!(
        (
            v["status"].as_str(),
            v["settledAmountMinor"].as_i64(),
            v["captureClosed"].as_bool()
        ),
        (Some("partially_captured"), Some(1000), Some(true))
    );
    let mut r = Form::new();
    r.set("payment_intent", &id)
        .set("amount", 500)
        .set("metadata[veyndo_request_key]", "test-mode-refund");
    let refund = stripe
        .post("/v1/refunds", &r, &format!("{key}-refund"))
        .await
        .expect("refund");
    let v = receipts::refund(&inv, &id, &refund).unwrap();
    assert!(["refunded", "refund_pending"].contains(&v["status"].as_str().unwrap()));
    let mut q = Form::new();
    q.set("payment_intent", &id);
    let listed = stripe.get("/v1/refunds", &q).await.expect("list refunds");
    assert!(
        listed["data"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x["id"] == refund["id"]))
    );
    eprintln!(
        "PASS Stripe test mode: authorize, partial capture, refund and idempotent replay on {}",
        if account.is_some() {
            "the connected account"
        } else {
            "the platform account"
        }
    );
}
