//! Stripe Terminal for POS channels: reader registration and listing, connection tokens for SDK readers, and server-driven card-present collection of an attempt's PaymentIntent.
use crate::client::{Stripe, idempotency};
use crate::config::Environment;
use crate::failure::{Failure, Outcome};
use crate::form::Form;
use crate::intents::Call;
use crate::store;
use serde_json::{Value, json};
use veyndo_connector_runtime::Store;

/// One Stripe reader as the core's `Reader`.
pub fn reader(r: &Value) -> Value {
    let mut v = json!({"id":r["id"],"label":r["label"].as_str().unwrap_or("").chars().take(100).collect::<String>(),"deviceType":r["device_type"].as_str().unwrap_or("unknown").chars().take(64).collect::<String>(),"status":if r["status"]=="online" {"online"} else {"offline"}});
    if let Some(s) = r["serial_number"].as_str() {
        v["serialNumber"] = json!(s.chars().take(64).collect::<String>());
    }
    if let Some(l) = r["location"].as_str() {
        v["location"] = json!(l);
    }
    v
}

/// The card-present evidence of a charge without card number data.
pub fn card_present(pi: &Value) -> Option<Value> {
    let card = &pi["latest_charge"]["payment_method_details"]["card_present"];
    if !card.is_object() {
        return None;
    }
    let entry = match card["read_method"].as_str().unwrap_or("") {
        "contact_emv" => "chip",
        "contactless_emv" | "contactless_magstripe_mode" => "contactless",
        "magnetic_stripe_track2" | "magnetic_stripe_fallback" => "swipe",
        _ => "manual",
    };
    let mut v = json!({"entryMode":entry});
    if let Some(b) = card["brand"].as_str() {
        v["brand"] = json!(b);
    }
    if let Some(l) = card["last4"].as_str().filter(|l| l.len() == 4) {
        v["last4"] = json!(l);
    }
    Some(v)
}

/// The place a new reader stands at: the one the shop named, else the only one its Stripe account has.
async fn location(stripe: &Stripe<'_>, named: Option<&str>) -> Outcome<String> {
    if let Some(named) = named {
        return Some(named)
            .filter(|l| l.starts_with("tml_"))
            .map(str::to_owned)
            .ok_or(Failure::Rejected("Invalid Stripe Terminal location"));
    }
    let mut q = Form::new();
    q.set("limit", 2);
    let list = stripe.get("/v1/terminal/locations", &q).await?;
    match list["data"].as_array().map(Vec::as_slice) {
        Some([only]) => only["id"]
            .as_str()
            .map(str::to_owned)
            .ok_or(Failure::Rejected("Stripe did not return a location")),
        Some([]) | None => Err(Failure::Rejected(
            "The Stripe account has no Terminal location yet",
        )),
        _ => Err(Failure::Rejected(
            "The Stripe account has several Terminal locations; name one",
        )),
    }
}

/// Handles `POST /v1/terminal` reader management for one authenticated environment.
pub async fn handle(store: &Store, env: &Environment, body: &Value) -> Outcome<Value> {
    let t = body["tenant"].as_str().unwrap_or_default();
    let reference = body["accountRef"]
        .as_str()
        .ok_or(Failure::Rejected("accountRef required"))?;
    let mut tx = store.tx(t).await?;
    let account = store::account_by_ref(&mut tx, t, &env.name, reference)
        .await?
        .ok_or(Failure::Rejected("Unknown Stripe account for this shop"))?;
    drop(tx);
    let id = account
        .account_id
        .ok_or(Failure::Rejected("Account is not connected"))?;
    let stripe = Stripe::connected(env, &id);
    let input = &body["input"];
    let key = body["requestKey"].as_str().unwrap_or_default();
    let mut v = json!({"apiVersion":"1","provider":body["provider"],"adapterVersion":body["adapterVersion"],"tenant":t,"channel":body["channel"],"environment":env.name,"accountRef":reference});
    match body["operation"].as_str().unwrap_or("") {
        "register_reader" => {
            let place = location(&stripe, input["location"].as_str()).await?;
            let mut f = Form::new();
            f.set(
                "registration_code",
                input["registrationCode"]
                    .as_str()
                    .filter(|s| s.len() <= 64)
                    .ok_or(Failure::Rejected("registrationCode required"))?,
            )
            .set(
                "label",
                input["label"]
                    .as_str()
                    .unwrap_or("Veyndo POS")
                    .chars()
                    .take(100)
                    .collect::<String>(),
            )
            .set("location", place);
            let r = stripe
                .post(
                    "/v1/terminal/readers",
                    &f,
                    &idempotency(&["reader", t, &env.name, key]),
                )
                .await?;
            v["reader"] = reader(&r);
        }
        "list_readers" => {
            let mut q = Form::new();
            q.set("limit", 100);
            let list = stripe.get("/v1/terminal/readers", &q).await?;
            v["readers"] = json!(
                list["data"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(reader)
                    .collect::<Vec<_>>()
            );
        }
        "remove_reader" => {
            let rid = input["readerId"]
                .as_str()
                .filter(|s| s.starts_with("tmr_"))
                .ok_or(Failure::Rejected("readerId required"))?;
            stripe
                .delete(&format!("/v1/terminal/readers/{rid}"))
                .await?;
            v["removed"] = json!(true);
            v["readerId"] = json!(rid);
        }
        "connection_token" => {
            let mut f = Form::new();
            f.maybe(
                "location",
                input["location"].as_str().filter(|l| l.starts_with("tml_")),
            );
            let token = stripe
                .post(
                    "/v1/terminal/connection_tokens",
                    &f,
                    &idempotency(&["connection", t, &env.name, key]),
                )
                .await?;
            v["connectionToken"] = token["secret"].clone();
        }
        _ => return Err(Failure::Rejected("Unsupported terminal operation")),
    }
    Ok(v)
}

/// `terminal_collect` and `terminal_cancel` on an attempt's PaymentIntent.
pub async fn execute(c: &Call<'_>) -> Outcome<Value> {
    let reader = c.input()["readerId"]
        .as_str()
        .filter(|s| s.starts_with("tmr_"))
        .ok_or(Failure::Rejected("readerId required"))?;
    let id = c.intent_id()?;
    let mut v = c.inv.echo(Some(id));
    if c.inv.operation == "terminal_collect" {
        let mut f = Form::new();
        f.set("payment_intent", id);
        c.stripe()
            .post(
                &format!("/v1/terminal/readers/{reader}/process_payment_intent"),
                &f,
                &c.key("terminal_collect", &c.inv.request_key),
            )
            .await?;
        v["status"] = json!("pending");
        v["terminal"] = json!({"readerId":reader,"action":"collecting"});
    } else {
        c.stripe()
            .post(
                &format!("/v1/terminal/readers/{reader}/cancel_action"),
                &Form::new(),
                &c.key("terminal_cancel", &c.inv.request_key),
            )
            .await?;
        v["status"] = json!("ready");
        v["terminal"] = json!({"readerId":reader,"action":"cancelled"});
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readers_and_card_present_evidence_carry_no_card_numbers() {
        let r = reader(
            &json!({"id":"tmr_1","label":"Front desk","device_type":"bbpos_wisepos_e","status":"online","serial_number":"WSC513","location":"tml_1"}),
        );
        assert_eq!(
            r,
            json!({"id":"tmr_1","label":"Front desk","deviceType":"bbpos_wisepos_e","status":"online","serialNumber":"WSC513","location":"tml_1"})
        );
        let pi = json!({"latest_charge":{"payment_method_details":{"card_present":{"brand":"visa","last4":"4242","read_method":"contactless_emv","fingerprint":"secret"}}}});
        assert_eq!(
            card_present(&pi).unwrap(),
            json!({"entryMode":"contactless","brand":"visa","last4":"4242"})
        );
        assert!(card_present(&json!({"latest_charge":{}})).is_none());
    }
}
