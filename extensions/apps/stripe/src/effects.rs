//! Answers the core's question about one operation whose result it did not hear: `input.effect` names the operation and its request key, and the reconcile receipt gets an `effect` with what Stripe knows about it. When Stripe cannot say for sure, the field is missing.
use crate::failure::{Failure, Outcome};
use crate::form::Form;
use crate::intents::{self, Call, observe, prepared, record, refunds, retrieve};
use serde_json::{Value, json};

/// Stripe lists at most so many objects at once.
const PAGE: usize = 100;
/// The clocks of the shop and of Stripe, and the time the first request took, may differ by so much.
const MARGIN_SECS: i64 = 300;

/// The current receipt of the payment, with the answer to the question when the core asked one.
pub async fn reconcile(c: &Call<'_>) -> Outcome<Value> {
    let effect = c.input()["effect"].clone();
    let Some(key) = effect["requestKey"].as_str() else {
        return observe(c, None).await;
    };
    let operation = effect["operation"].as_str().unwrap_or("");
    if operation == "create" && c.stored.is_none() {
        return created(c, key, &effect).await;
    }
    let pi = retrieve(c).await?;
    let state = if operation == "refund" {
        refund_state(&refunds(c, &pi).await?, key)
    } else {
        intent_state(&pi, operation)
    };
    if operation == "create"
        && let Some(refused) = declined(c, &pi).await?
    {
        return Ok(refused);
    }
    let v = observe(c, Some(pi)).await?;
    Ok(answered(v, key, state))
}

fn answered(mut v: Value, key: &str, state: Option<&str>) -> Value {
    if let Some(state) = state {
        v["effect"] = json!({"requestKey": key, "state": state});
    }
    v
}

/// A refund carries the core's request key in its metadata. One that is missing in the complete list was never made.
fn refund_state(all: &[Value], key: &str) -> Option<&'static str> {
    let mine = all
        .iter()
        .find(|r| r["metadata"]["veyndo_request_key"] == key);
    match mine.map(|r| r["status"].as_str().unwrap_or("")) {
        Some("succeeded") => Some("confirmed"),
        Some("pending" | "requires_action") => Some("pending"),
        Some("failed" | "canceled") => Some("failed"),
        Some(_) => None,
        None if all.len() < PAGE => Some("none"),
        None => None,
    }
}

/// What the PaymentIntent says about an operation that changes it. A capture that took place is proved by its receipt,
/// which names the request key.
fn intent_state(pi: &Value, operation: &str) -> Option<&'static str> {
    match (operation, pi["status"].as_str().unwrap_or("")) {
        ("capture" | "authorize" | "void" | "cancel", "processing") => Some("pending"),
        ("capture", "requires_capture") => Some("none"),
        ("capture", "succeeded" | "canceled") if pi["capture_method"] == "manual" => Some("failed"),
        ("authorize", "requires_capture" | "succeeded") => Some("confirmed"),
        ("void" | "cancel", "canceled") => Some("confirmed"),
        ("void" | "cancel", "requires_capture") => Some("none"),
        (
            "authorize" | "void" | "cancel",
            "requires_payment_method" | "requires_confirmation" | "requires_action",
        ) => Some("none"),
        _ => None,
    }
}

/// A charge without the buyer that Stripe declined, as its lost answer would have reported it.
async fn declined(c: &Call<'_>, pi: &Value) -> Outcome<Option<Value>> {
    let error = &pi["last_payment_error"];
    let (Some(stored), Some(reference)) = (&c.stored, pi["id"].as_str()) else {
        return Ok(None);
    };
    if !error.is_object() || pi["status"] != "requires_payment_method" {
        return Ok(None);
    }
    let text = |field: &str| error[field].as_str().unwrap_or("");
    let codes = (text("code"), text("decline_code"));
    intents::declined(c, reference, codes, &stored.data)
        .await
        .map(Some)
}

/// A creation whose answer the service itself did not hear. The PaymentIntents of that time carry the attempt.
async fn created(c: &Call<'_>, key: &str, effect: &Value) -> Outcome<Value> {
    let sent = chrono::Utc::now().timestamp() - effect["ageSeconds"].as_i64().unwrap_or(0).max(0);
    let mut last: Option<String> = None;
    for _ in 0..10 {
        let mut q = Form::new();
        q.set("created[gte]", sent - MARGIN_SECS)
            .set("created[lte]", sent + MARGIN_SECS)
            .set("limit", PAGE)
            .maybe("starting_after", last.as_deref());
        let list = c.stripe().get("/v1/payment_intents", &q).await?;
        let page = list["data"].as_array().ok_or(Failure::Uncertain)?;
        if let Some(pi) = page.iter().find(|pi| {
            pi["metadata"]["veyndo_attempt"] == c.inv.attempt.as_str()
                && pi["metadata"]["veyndo_tenant"] == c.inv.tenant.as_str()
        }) {
            let id = pi["id"].as_str().ok_or(Failure::Uncertain)?;
            return adopted(c, id, sent).await;
        }
        if list["has_more"] != true {
            let v = c.inv.echo(Some(&format!("unissued:{}", c.inv.attempt)));
            return Ok(answered(pending(v), key, Some("none")));
        }
        last = page
            .last()
            .and_then(|pi| pi["id"].as_str())
            .map(str::to_owned);
    }
    Err(Failure::Uncertain)
}

fn pending(mut v: Value) -> Value {
    v["status"] = json!("pending");
    v
}

/// Stores the found PaymentIntent as the creation of the time `sent` would have done and reports its state.
async fn adopted(c: &Call<'_>, id: &str, sent: i64) -> Outcome<Value> {
    let (_, data) = prepared(c, sent).await?;
    let stored = record(c, id, data).await?;
    let c = Call {
        stored: Some(stored),
        account: c.account.clone(),
        account_id: c.account_id.clone(),
        inv: c.inv.clone(),
        ..*c
    };
    let pi = retrieve(&c).await?;
    match declined(&c, &pi).await? {
        Some(refused) => Ok(refused),
        None => observe(&c, Some(pi)).await,
    }
}

#[cfg(test)]
mod tests {
    use super::{intent_state, refund_state};
    use serde_json::{Value, json};

    fn refund(status: &str, key: &str) -> Value {
        json!({"id":"re_1","status":status,"metadata":{"veyndo_request_key":key}})
    }

    #[test]
    fn a_refund_is_missing_only_in_a_complete_list() {
        for (status, state) in [
            ("succeeded", "confirmed"),
            ("pending", "pending"),
            ("requires_action", "pending"),
            ("failed", "failed"),
            ("canceled", "failed"),
        ] {
            let all = [refund("succeeded", "other"), refund(status, "mine")];
            assert_eq!(refund_state(&all, "mine"), Some(state), "{status}");
        }
        assert_eq!(refund_state(&[], "mine"), Some("none"));
        assert_eq!(refund_state(&[refund("new", "mine")], "mine"), None);
        let page = vec![refund("succeeded", "other"); 100];
        assert_eq!(refund_state(&page, "mine"), None);
    }

    #[test]
    fn the_intent_answers_only_what_its_status_proves() {
        let pi = |status: &str| json!({"status":status,"capture_method":"manual"});
        for (operation, status, state) in [
            ("capture", "requires_capture", Some("none")),
            ("capture", "processing", Some("pending")),
            ("capture", "canceled", Some("failed")),
            ("authorize", "requires_capture", Some("confirmed")),
            ("void", "canceled", Some("confirmed")),
            ("void", "requires_capture", Some("none")),
            ("cancel", "requires_action", Some("none")),
            ("cancel", "succeeded", None),
            ("terminal_collect", "requires_payment_method", None),
        ] {
            assert_eq!(
                intent_state(&pi(status), operation),
                state,
                "{operation} {status}"
            );
        }
        let automatic = json!({"status":"succeeded","capture_method":"automatic_async"});
        assert_eq!(intent_state(&automatic, "capture"), None);
    }
}
