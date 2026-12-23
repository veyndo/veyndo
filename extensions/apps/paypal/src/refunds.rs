//! Refunds as a PayPal order lists them: made by the shop, whose request key PayPal keeps as custom ID, or at PayPal itself.
use serde_json::{Value, json};
use veyndo_core::{Result, bad};
use veyndo_payments::domain::amounts::parse_amount;

/// A refund that reached the buyer.
#[derive(Debug, PartialEq, Eq)]
pub struct Completed<'a> {
    pub id: &'a str,
    pub amount_minor: i64,
    /// The request key of the shop's own refund.
    pub key: Option<&'a str>,
}

fn payments(order: &Value) -> &Value {
    &order["purchase_units"][0]["payments"]
}

fn listed(order: &Value) -> &[Value] {
    payments(order)["refunds"]
        .as_array()
        .map_or(&[], Vec::as_slice)
}

/// Whether a capture brought its money, whatever part of it went back since.
pub fn captured(status: &Value) -> bool {
    ["COMPLETED", "PARTIALLY_REFUNDED", "REFUNDED"].contains(&status.as_str().unwrap_or(""))
}

/// Every completed refund of the order, with exact amounts in its currency.
pub fn completed<'a>(order: &'a Value, currency: &str) -> Result<Vec<Completed<'a>>> {
    let mut found: Vec<Completed> = Vec::new();
    for refund in listed(order).iter().filter(|r| r["status"] == "COMPLETED") {
        let id = refund["id"]
            .as_str()
            .filter(|id| {
                !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            })
            .ok_or(bad("Refund ID missing"))?;
        let amount_minor =
            parse_amount(refund["amount"]["value"].as_str().unwrap_or(""), currency)?;
        if refund["amount"]["currency_code"] != currency || amount_minor <= 0 {
            return Err(bad("Refund amount or currency mismatch"));
        }
        if found.iter().any(|known| known.id == id) {
            return Err(bad("Duplicate provider refund receipt"));
        }
        let key = refund["custom_id"].as_str().filter(|key| !key.is_empty());
        found.push(Completed {
            id,
            amount_minor,
            key,
        });
    }
    Ok(found)
}

/// Whether a refund of this amount carries no request key. It can be the one a question is about: earlier releases did
/// not name their refunds.
fn unnamed(order: &Value, amount_minor: &Value) -> bool {
    listed(order)
        .iter()
        .filter(|r| r["custom_id"].as_str().unwrap_or("").is_empty())
        .any(|r| {
            let currency = r["amount"]["currency_code"].as_str().unwrap_or("");
            parse_amount(r["amount"]["value"].as_str().unwrap_or(""), currency)
                .is_ok_and(|minor| *amount_minor == minor)
        })
}

/// Answers the question about one operation of the shop, next to the order PayPal returned. An order that does not
/// list its refunds although money went back gives no answer.
pub fn answered(mut order: Value, effect: &Value) -> Value {
    let Some(key) = effect["requestKey"].as_str() else {
        return order;
    };
    let capture = &payments(&order)["captures"][0]["status"];
    let state = match effect["operation"].as_str() {
        Some("refund") => {
            let mine = listed(&order).iter().find(|r| r["custom_id"] == key);
            match mine.map(|r| r["status"].as_str().unwrap_or("")) {
                Some("COMPLETED") => Some("confirmed"),
                Some("PENDING") => Some("pending"),
                Some("FAILED" | "CANCELLED") => Some("failed"),
                Some(_) => None,
                None if listed(&order).is_empty() && *capture != "COMPLETED" => None,
                None if unnamed(&order, &effect["amountMinor"]) => None,
                None => Some("none"),
            }
        }
        Some("capture") => match capture.as_str() {
            Some("PENDING") => Some("pending"),
            Some("DECLINED" | "FAILED") => Some("failed"),
            _ => None,
        },
        _ => None,
    };
    let answer = state.map(|state| json!({"requestKey": key, "state": state}));
    if let (Some(answer), Some(fields)) = (answer, order.as_object_mut()) {
        fields.insert("effect".into(), answer);
    }
    order
}

#[cfg(test)]
mod tests {
    use super::{Completed, answered, completed};
    use serde_json::{Value, json};

    fn order(capture: &str, refunds: Value) -> Value {
        json!({"id":"PAY-1","status":"COMPLETED","purchase_units":[{"payments":{
            "captures":[{"id":"CAP-1","status":capture}],"refunds":refunds}}]})
    }
    fn refund(id: &str, status: &str, key: Option<&str>) -> Value {
        json!({"id":id,"status":status,"amount":{"currency_code":"EUR","value":"3.00"},"custom_id":key})
    }

    #[test]
    fn completed_refunds_carry_their_exact_amount_and_request_key() {
        let listed = json!([
            refund("R-1", "COMPLETED", Some("job-1")),
            refund("R-2", "PENDING", None),
            refund("R-3", "COMPLETED", None)
        ]);
        let one = |id, key| Completed {
            id,
            amount_minor: 300,
            key,
        };
        assert_eq!(
            completed(&order("PARTIALLY_REFUNDED", listed), "EUR").unwrap(),
            [one("R-1", Some("job-1")), one("R-3", None)]
        );
        let twice = json!([
            refund("R-1", "COMPLETED", None),
            refund("R-1", "COMPLETED", None)
        ]);
        assert!(completed(&order("REFUNDED", twice), "EUR").is_err());
        let foreign = json!([refund("R-1", "COMPLETED", None)]);
        assert!(completed(&order("REFUNDED", foreign), "USD").is_err());
    }

    #[test]
    fn a_question_is_answered_only_from_what_the_order_lists() {
        let ask = |operation: &str| json!({"operation":operation,"requestKey":"job-1"});
        let state = |order: Value, operation: &str| {
            answered(order, &ask(operation))["effect"]["state"].clone()
        };
        for (status, expected) in [
            ("COMPLETED", "confirmed"),
            ("PENDING", "pending"),
            ("FAILED", "failed"),
            ("CANCELLED", "failed"),
        ] {
            let listed = json!([refund("R-1", status, Some("job-1"))]);
            assert_eq!(state(order("COMPLETED", listed), "refund"), expected);
        }
        let other = json!([refund("R-1", "COMPLETED", Some("job-2"))]);
        assert_eq!(state(order("PARTIALLY_REFUNDED", other), "refund"), "none");
        assert_eq!(state(order("COMPLETED", json!([])), "refund"), "none");
        // A refund without a name can be the one the shop asks about, when its amount fits.
        let unnamed = order(
            "PARTIALLY_REFUNDED",
            json!([refund("R-1", "COMPLETED", None)]),
        );
        let asked =
            |minor: i64| json!({"operation":"refund","requestKey":"job-1","amountMinor":minor});
        let effect = |minor| answered(unnamed.clone(), &asked(minor))["effect"]["state"].clone();
        assert_eq!((effect(300), effect(400)), (Value::Null, json!("none")));
        // Money went back, but the order does not say how.
        assert_eq!(state(order("REFUNDED", json!([])), "refund"), Value::Null);
        assert_eq!(state(order("PENDING", json!([])), "capture"), "pending");
        assert_eq!(state(order("DECLINED", json!([])), "capture"), "failed");
        assert_eq!(state(order("COMPLETED", json!([])), "capture"), Value::Null);
        assert_eq!(
            answered(json!({"id":"PAY-1"}), &Value::Null),
            json!({"id":"PAY-1"})
        );
    }
}
