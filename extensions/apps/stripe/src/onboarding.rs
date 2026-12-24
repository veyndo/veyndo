//! Stripe Connect onboarding behind the core's start/status/disconnect operations: Veyndo is the platform, merchants connect an Express or Standard account or authorize an existing one through OAuth.
use crate::client::{Stripe, idempotency};
use crate::config::{Environment, Onboarding};
use crate::failure::{Diagnostic, Failure, Outcome};
use crate::form::Form;
use crate::methods;
use crate::store::{self, Account};
use crate::tokens;
use serde_json::{Value, json};
use veyndo_connector_runtime::Store;

fn kind(o: Onboarding) -> &'static str {
    match o {
        Onboarding::Express => "express",
        Onboarding::Standard => "standard",
        Onboarding::OAuth => "oauth",
    }
}

/// The merchant-facing link that creates a fresh Account Link (or OAuth request) when opened.
pub fn link(env: &Environment, t: &str, a: &Account) -> String {
    let token = tokens::sign(
        &env.service_token,
        "connect",
        &json!({"e":env.name,"t":t,"r":a.reference,"c":a.channel,"exp":tokens::now()+7*86_400}),
    );
    format!("{}/connect/{token}", env.public_url)
}

/// A bounded, PII-free summary of the account's readiness for the merchant.
pub fn summary(account: &Value, onboarding: &str) -> Value {
    let r = &account["requirements"];
    let count = |k: &str| r[k].as_array().map_or(0, Vec::len);
    let deadline = r["current_deadline"]
        .as_i64()
        .and_then(|s| chrono::DateTime::from_timestamp(s, 0))
        .map(|d| d.to_rfc3339());
    json!({
        "onboarding":onboarding,
        "chargesEnabled":account["charges_enabled"]==true,
        "payoutsEnabled":account["payouts_enabled"]==true,
        "detailsSubmitted":account["details_submitted"]==true,
        "country":account["country"].as_str().filter(|c| c.len()==2),
        "defaultCurrency":account["default_currency"].as_str().map(str::to_ascii_uppercase),
        "requirements":{"currentlyDue":count("currently_due"),"pastDue":count("past_due"),"eventuallyDue":count("eventually_due"),"pendingVerification":count("pending_verification"),"disabledReason":r["disabled_reason"].as_str().map(|s| s.chars().take(64).collect::<String>()),"currentDeadline":deadline},
    })
}

/// Whether the connected account can take direct charges now.
pub fn ready(account: &Value) -> bool {
    account["charges_enabled"] == true
        && account["details_submitted"] == true
        && account["requirements"]["disabled_reason"].is_null()
}

fn echo(body: &Value) -> Value {
    json!({"apiVersion":"1","provider":body["provider"],"adapterVersion":body["adapterVersion"],"tenant":body["tenant"],"channel":body["channel"],"environment":body["environment"]})
}

async fn answer(store: &Store, env: &Environment, body: &Value, mut a: Account) -> Outcome<Value> {
    let mut v = echo(body);
    v["accountRef"] = json!(a.reference);
    let Some(id) = a.account_id.clone() else {
        v["ready"] = json!(false);
        v["status"] = json!({"onboarding":a.onboarding,"state":"authorization_required"});
        v["methods"] = json!([]);
        v["onboardingUrl"] = json!(link(env, &a.tenant, &a));
        return Ok(v);
    };
    let account = Stripe::platform(env)
        .get(&format!("/v1/accounts/{id}"), &Form::new())
        .await?;
    if account["id"].as_str() != Some(id.as_str()) {
        return Err(Failure::Rejected("Stripe returned another account"));
    }
    let is_ready = ready(&account);
    let state = if is_ready { "connected" } else { "pending" };
    if a.state != state {
        a.state = state.into();
        let mut tx = store.tx(&a.tenant).await?;
        store::update_account(&mut tx, &env.name, &a).await?;
        tx.commit().await?;
    }
    let declared = methods::declared(body["adapterVersion"].as_str().unwrap_or_default());
    let declared: Vec<&str> = declared.iter().map(String::as_str).collect();
    let enabled = if is_ready {
        methods::enabled(&account["capabilities"], &declared)
    } else {
        vec![]
    };
    v["ready"] = json!(is_ready && !enabled.is_empty());
    v["methods"] = json!(enabled);
    v["status"] = summary(&account, &a.onboarding);
    v["status"]["state"] = json!(state);
    if !is_ready {
        v["onboardingUrl"] = json!(link(env, &a.tenant, &a));
    }
    Ok(v)
}

async fn create_account(
    env: &Environment,
    t: &str,
    channel: &str,
    key: &str,
    country: Option<&str>,
) -> Outcome<String> {
    let mut f = Form::new();
    let k = kind(env.onboarding);
    f.set("type", k)
        .set("metadata[veyndo_tenant]", t)
        .set("metadata[veyndo_channel]", channel)
        .set("metadata[veyndo_environment]", &env.name)
        .maybe("country", country);
    if env.onboarding == Onboarding::Express {
        f.set("capabilities[card_payments][requested]", "true")
            .set("capabilities[transfers][requested]", "true");
    }
    let created = Stripe::platform(env)
        .post(
            "/v1/accounts",
            &f,
            &idempotency(&["account", t, &env.name, channel, key]),
        )
        .await?;
    created["id"]
        .as_str()
        .filter(|s| s.starts_with("acct_"))
        .map(str::to_owned)
        .ok_or(Failure::Rejected("Stripe did not return an account"))
}

/// Handles `POST /v1/onboarding` for one authenticated environment.
pub async fn handle(store: &Store, env: &Environment, body: &Value) -> Outcome<Value> {
    let t = body["tenant"].as_str().unwrap_or_default();
    let channel = body["channel"]
        .as_str()
        .filter(|c| !c.is_empty() && c.len() <= 100)
        .ok_or(Failure::Rejected("channel required"))?;
    let key = body["requestKey"]
        .as_str()
        .filter(|k| k.len() >= 8 && k.len() <= 128)
        .ok_or(Failure::Rejected("requestKey required"))?;
    let country = body["country"]
        .as_str()
        .filter(|c| c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase()));
    let mut tx = store.tx(t).await?;
    // One onboarding change per shop at a time; a concurrent start answers 409 instead of a second account.
    store.lock(&mut tx, t, "stripe-onboarding").await?;
    let current = store::binding(&mut tx, t, &env.name, channel).await?;
    match body["operation"].as_str().unwrap_or("status") {
        "start" => {
            let a = if let Some(a) = current {
                a
            } else {
                let reference = format!(
                    "sa_{}",
                    &tokens::digest(&["account", t, &env.name, channel, key])[..32]
                );
                if let Some(a) = store::account_by_ref(&mut tx, t, &env.name, &reference).await? {
                    a
                } else {
                    let account_id = match env.onboarding {
                        Onboarding::OAuth => None,
                        _ => Some(create_account(env, t, channel, key, country).await?),
                    };
                    let a = Account {
                        tenant: t.into(),
                        reference,
                        channel: channel.into(),
                        account_id,
                        onboarding: kind(env.onboarding).into(),
                        state: "pending".into(),
                    };
                    store::insert_account(&mut tx, &env.name, &a).await?;
                    a
                }
            };
            tx.commit().await?;
            answer(store, env, body, a).await
        }
        "status" => {
            drop(tx);
            let a = current.ok_or(Failure::Diagnostic(Diagnostic::ConfigurationRequired))?;
            answer(store, env, body, a).await
        }
        "disconnect" => {
            let mut a = current.ok_or(Failure::Diagnostic(Diagnostic::ConfigurationRequired))?;
            if let (Some(id), "oauth", Some(client)) =
                (&a.account_id, a.onboarding.as_str(), &env.connect_client_id)
            {
                let mut f = Form::new();
                f.set("client_id", client).set("stripe_user_id", id);
                match Stripe::platform(env)
                    .connect("/oauth/deauthorize", &f)
                    .await
                {
                    // An account that already revoked access is disconnected as well.
                    Ok(_) | Err(Failure::Stripe { .. }) => {}
                    Err(e) => return Err(e),
                }
            }
            a.state = "disconnected".into();
            store::update_account(&mut tx, &env.name, &a).await?;
            tx.commit().await?;
            let mut v = echo(body);
            v["accountRef"] = json!(a.reference);
            v["ready"] = json!(false);
            v["methods"] = json!([]);
            v["status"] = json!({"onboarding":a.onboarding,"state":"disconnected"});
            Ok(v)
        }
        _ => Err(Failure::Rejected("Unsupported onboarding operation")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readiness_needs_charges_details_and_no_disabled_reason() {
        let ok = json!({"charges_enabled":true,"details_submitted":true,"requirements":{"disabled_reason":null}});
        assert!(ready(&ok));
        for (k, v) in [
            ("charges_enabled", json!(false)),
            ("details_submitted", json!(false)),
        ] {
            let mut a = ok.clone();
            a[k] = v;
            assert!(!ready(&a));
        }
        let mut a = ok;
        a["requirements"]["disabled_reason"] = json!("requirements.past_due");
        assert!(!ready(&a));
    }

    #[test]
    fn the_summary_counts_requirements_without_personal_data() {
        let account = json!({"charges_enabled":true,"payouts_enabled":false,"details_submitted":true,"country":"DE","default_currency":"eur","email":"owner@example.test","individual":{"first_name":"Private"},"requirements":{"currently_due":["external_account","individual.dob.day"],"past_due":[],"current_deadline":1764460800}});
        let s = summary(&account, "express");
        assert_eq!(s["requirements"]["currentlyDue"], 2);
        assert_eq!(s["defaultCurrency"], "EUR");
        assert_eq!(
            s["requirements"]["currentDeadline"],
            "2025-11-30T00:00:00+00:00"
        );
        let text = s.to_string();
        assert!(
            !text.contains("owner@")
                && !text.contains("Private")
                && !text.contains("individual.dob")
        );
    }

    #[test]
    fn connect_links_are_signed_for_one_shop_and_reference() {
        let env = Environment::parse("sandbox", &crate::config::tests::sandbox()).unwrap();
        let a = Account {
            tenant: "workshop".into(),
            reference: "sa_1".into(),
            channel: "default".into(),
            account_id: None,
            onboarding: "express".into(),
            state: "pending".into(),
        };
        let url = link(&env, "workshop", &a);
        let token = url.rsplit('/').next().unwrap();
        let claims = tokens::verify(&env.service_token, "connect", token).unwrap();
        assert_eq!(
            (claims["t"].as_str(), claims["r"].as_str()),
            (Some("workshop"), Some("sa_1"))
        );
        assert!(url.starts_with("https://pay.example.test/payments/stripe/connect/"));
    }
}
