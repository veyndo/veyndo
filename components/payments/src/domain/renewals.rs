//! The renewal order and attempt of a subscription cycle, free of I/O: a copy of the signup order with a new identity, a pending payment and the subscription reference, and a provider context that charges the saved instrument off-session with merchant-initiated flags.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::{Result, bad};
use veyndo_orders::domain::returns::agreed_parcels;

/// The signup attempt's provider context fields a renewal keeps.
#[derive(Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Template {
    api_version: Value,
    account_ref: Value,
    method: Value,
    capabilities: Value,
    checkout: Value,
    intent: Value,
    channel: Value,
    return_origin: Value,
    currency_scale: Value,
}

/// The saved instrument a renewal charges.
pub struct Instrument<'a> {
    pub id: &'a str,
    pub reference: &'a str,
    pub customer: &'a str,
    pub consent: &'a str,
}

/// The renewal attempt's provider context: the signup terms plus an off-session MIT funding choice.
pub fn attempt_context(
    signup: &Value,
    i: &Instrument<'_>,
    (subscription, sequence, initial_attempt): (&str, i32, &str),
) -> Result<Value> {
    let template: Template = view(signup);
    let mut context = json!(template);
    merge(
        &mut context,
        json!({"funding":{"id":i.id,"instrumentId":i.id,"reference":i.reference,"customerId":i.customer,"consentId":i.consent,"consentVersion":"save-payment-off-session@1","consentScope":"off_session","offSession":true,"save":false,
            "mit":{"reason":"recurring","initialAttemptId":initial_attempt,"subscriptionId":subscription,"sequence":sequence}},"vaultStatus":"reused"}),
    )?;
    Ok(context)
}

/// The signup order fields a renewal rewrites.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Signup {
    #[serde(deserialize_with = "lenient")]
    payment: SignupPayment,
    #[serde(deserialize_with = "lenient")]
    transactions: Vec<Value>,
    #[serde(deserialize_with = "lenient")]
    obligations: Vec<Value>,
}

/// The payment block of the signup order.
#[derive(Deserialize, Default)]
#[serde(default)]
struct SignupPayment {
    method: Value,
    provider: Value,
    environment: Value,
}

/// What the lines of the renewal promise: the same as the signup, owed again by the new order.
fn renewed(obligations: Vec<Value>, order: &str) -> Vec<Value> {
    obligations
        .into_iter()
        .map(|mut line| {
            if let Some(fields) = line.as_object_mut() {
                let name = fields.get("lineId").and_then(Value::as_str).unwrap_or("");
                fields.insert("id".into(), json!(format!("{order}:{name}")));
                fields.insert("orderId".into(), json!(order));
                fields.insert("fulfilledQuantity".into(), json!(0));
                fields.insert("state".into(), json!("pending"));
            }
            line
        })
        .collect()
}

/// The renewal order document: same lines, prices, taxes and addresses as the signup, a new identity, a pending payment and an agreement of its own.
/// What was withdrawn from the signup order stays with that order: a renewal sends every line again.
pub fn order(
    signup: &Value,
    (id, number): (&str, &str),
    attempt: &str,
    (subscription, sequence): (&str, i32),
    now: &str,
) -> Result<Value> {
    if !signup.is_object() {
        return Err(bad("Signup order missing"));
    }
    let s: Signup = view(signup);
    let mut o = signup.clone();
    let deliveries: Vec<Value> = agreed_parcels(signup)?
        .into_iter()
        .map(|mut d| {
            if let Some(fields) = d.as_object_mut() {
                for key in [
                    "trackingCode",
                    "trackingUrl",
                    "trackingCodes",
                    "label",
                    "shippedAt",
                ] {
                    fields.remove(key);
                }
                fields.insert("state".into(), json!("open"));
            }
            d
        })
        .collect();
    let transactions: Vec<Value> = s
        .transactions
        .into_iter()
        .map(|mut t| {
            if let Some(fields) = t.as_object_mut() {
                fields.insert("id".into(), json!(format!("{id}-payment")));
                fields.insert("state".into(), json!("pending"));
                fields.insert("realMoneyCharged".into(), json!(false));
            }
            t
        })
        .collect();
    if let Some(fields) = o.as_object_mut() {
        for key in [
            "internalComment",
            "customerComment",
            "workflow",
            "documents",
            "history",
            "modularCommerce",
            "returns",
        ] {
            fields.remove(key);
        }
        if let Some(cart) = fields.get_mut("cart").and_then(Value::as_object_mut) {
            cart.remove("token");
        }
        if !s.obligations.is_empty() {
            let lines = renewed(s.obligations, id);
            fields.insert("obligations".into(), json!(lines));
        }
    }
    merge(
        &mut o,
        json!({"id":id,"orderNumber":number,"state":"placed","revision":1,"orderDateTime":now,"deliveries":deliveries,"transactions":transactions,
            "payment":{"method":s.payment.method,"provider":s.payment.provider,"state":"pending","attemptId":attempt,"environment":s.payment.environment,"realMoneyCharged":false},
            "subscription":{"id":subscription,"sequence":sequence}}),
    )?;
    Ok(o)
}

/// The product lines of an order with their quantities, for stock reservation.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Lines {
    #[serde(deserialize_with = "lenient")]
    line_items: Vec<Line>,
}

/// One product line.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Line {
    #[serde(deserialize_with = "lenient")]
    referenced_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    quantity: Option<i64>,
}

/// The products and quantities of an order.
pub fn ordered_products(order: &Value) -> Vec<(String, i32)> {
    view::<Lines>(order)
        .line_items
        .into_iter()
        .filter_map(|l| {
            let product = l.referenced_id.or(l.id)?;
            let quantity = i32::try_from(l.quantity.unwrap_or(1)).ok()?;
            (quantity > 0).then_some((product, quantity))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_renewal_copies_the_signup_terms_with_a_new_identity_and_pending_payment() {
        let signup = json!({"id":"o1","orderNumber":"RAC-o1","state":"completed","revision":7,"cart":{"token":"secret","locale":"de-DE"},
            "lineItems":[{"referencedId":"box","quantity":2,"price":{"totalPrice":20.0}}],"totalMinor":2000,
            "deliveries":[{"state":"shipped","trackingCode":"T1"}],"transactions":[{"id":"o1-payment","state":"paid"}],
            "payment":{"method":{"id":"card"},"provider":"example","state":"captured","attemptId":"a1","environment":"sandbox","realMoneyCharged":true,"capturedMinor":2000},
            "internalComment":"private note"});
        let o = order(
            &signup,
            ("o2", "RAC-o2"),
            "a2",
            ("sub", 2),
            "2026-12-29T00:00:00Z",
        )
        .unwrap();
        assert_eq!(o["id"], "o2");
        assert_eq!(o["state"], "placed");
        assert_eq!(o["revision"], 1);
        assert_eq!(o["totalMinor"], 2000);
        assert_eq!(
            o["payment"],
            json!({"method":{"id":"card"},"provider":"example","state":"pending","attemptId":"a2","environment":"sandbox","realMoneyCharged":false})
        );
        assert_eq!(o["deliveries"][0], json!({"state":"open"}));
        assert_eq!(o["transactions"][0]["id"], "o2-payment");
        assert!(o["cart"].get("token").is_none() && o.get("internalComment").is_none());
        assert_eq!(o["subscription"], json!({"id":"sub","sequence":2}));
        assert_eq!(ordered_products(&o), vec![("box".to_owned(), 2)]);
        assert!(order(&json!(null), ("o", "n"), "a", ("s", 2), "t").is_err());
    }

    #[test]
    fn a_renewal_sends_what_was_withdrawn_from_the_signup_order_again() {
        let signup = json!({"id":"o1","state":"in_progress","revision":3,
            "lineItems":[{"referencedId":"box","quantity":2}],
            "deliveries":[{"id":"p","state":"shipped","trackingCode":"T1","positions":[{"id":"box","quantity":1}],"shippingCosts":4.9},
                {"id":"w:0","state":"withdrawn","positions":[{"id":"box","quantity":1}],"shippingCosts":0.0}],
            "returns":[{"id":"w","state":"received","whole":false,"positions":[{"id":"box","quantity":1}],"refundMinor":1000}],
            "payment":{"provider":"example","state":"partially_refunded"}});
        let o = order(&signup, ("o2", "RAC-o2"), "a2", ("sub", 2), "t").unwrap();
        assert!(o.get("returns").is_none());
        assert_eq!(
            o["deliveries"],
            json!([{"id":"p","state":"open","positions":[{"id":"box","quantity":2}],"shippingCosts":4.9}])
        );
    }

    #[test]
    fn a_renewal_attempt_is_merchant_initiated_and_drops_signup_receipts() {
        let signup = json!({"apiVersion":"1","accountRef":"acct","method":"card","capabilities":["capture","vault","recurring"],"intent":"capture","channel":"default","captureReceipts":{"c":{}},"authorizationId":"auth","funding":{"save":true,"agreedPlan":{"productId":"box","plan":{"intervalUnit":"month"}}}});
        let i = Instrument {
            id: "i1",
            reference: "vault-1",
            customer: "c1",
            consent: "i1",
        };
        let c = attempt_context(&signup, &i, ("sub", 3, "a1")).unwrap();
        assert!(c.get("captureReceipts").is_none() && c.get("authorizationId").is_none());
        assert_eq!(c["funding"]["offSession"], true);
        // The subscription has its own copy of the plan; a renewal agrees to nothing new.
        assert!(c["funding"].get("agreedPlan").is_none());
        assert_eq!(
            c["funding"]["mit"],
            json!({"reason":"recurring","initialAttemptId":"a1","subscriptionId":"sub","sequence":3})
        );
        assert_eq!(c["accountRef"], "acct");
    }
}
