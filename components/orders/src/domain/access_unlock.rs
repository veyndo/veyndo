//! Whether what an order sold may be used already: its payment arrived, or the shop sells to this buyer on credit.
use super::returns::returned_minor;
use super::shown_facts::{over, shown};
use serde::Deserialize;
use serde_json::Value;
use veyndo_core::document::{lenient, view};
use veyndo_kernel::verified_kernel;

/// The order facts that unlock its downloads and access rights.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Order {
    state: Value,
    #[serde(deserialize_with = "lenient")]
    payment: Payment,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Payment {
    state: Value,
    provider: Value,
    #[serde(deserialize_with = "lenient")]
    method: Method,
}

/// The payment method as the shop set it up. The checkout admits one for companies only to a company; settled by hand it is
/// an invoice.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Method {
    mode: Value,
    business_only: Value,
}

fn ended(order: &Order) -> bool {
    ["cancelled", "expired", "payment_review"].contains(&order.state.as_str().unwrap_or(""))
}

/// Whether the payment of the order arrived and nothing took it back. A part of the price is the payment only when
/// withdrawals waived the rest.
pub fn paid(document: &Value) -> bool {
    let order: Order = view(document);
    let state = order.payment.state.as_str().unwrap_or("");
    let shown = shown(document);
    let arrived = match state {
        "paid" | "captured" => true,
        "partially_captured" | "partially_refunded" => {
            shown.price_minor.is_some()
                && shown.captured_minor > 0
                && shown.captured_minor >= shown.due_minor
        }
        _ => false,
    };
    verified_kernel::download_admissible(
        ended(&order),
        arrived,
        order.payment.provider == "simulated" && state == "authorized",
    )
}

/// Whether the shop holds the price of what withdrawals left to the buyer. An order that costs nothing is one of these;
/// a refund without a withdrawal leaves the whole price.
fn holds_the_rest(document: &Value) -> bool {
    let shown = shown(document);
    shown.price_minor.is_some_and(|price| {
        shown.captured_minor - shown.refunded_minor >= price - returned_minor(document)
    })
}

/// Whether what withdrawals left of an order has a price.
pub fn costs_something(document: &Value) -> bool {
    shown(document)
        .price_minor
        .is_some_and(|price| price > returned_minor(document))
}

/// Whether access rights of the order are active: it is paid, costs nothing any more, or the shop sells to this company
/// on invoice.
pub fn unlocks(document: &Value) -> bool {
    let order: Order = view(document);
    let on_credit =
        order.payment.method.mode == "manual" && order.payment.method.business_only == true;
    !over(document) && (paid(document) || on_credit || holds_the_rest(document))
}

#[cfg(test)]
mod tests {
    use super::{costs_something, paid, unlocks};
    use serde_json::{Value, json};

    fn order(state: &str, payment: Value) -> Value {
        json!({"state": state, "money": {"minor": "4900"}, "payment": payment})
    }

    #[test]
    fn a_payment_unlocks_until_the_order_ends() {
        for state in ["paid", "captured", "partially_refunded"] {
            let open = order("placed", json!({"provider": "manual", "state": state}));
            assert!(paid(&open) && unlocks(&open), "{state}");
            let ended = order("cancelled", json!({"provider": "manual", "state": state}));
            assert!(!paid(&ended) && !unlocks(&ended), "{state}");
        }
        for (provider, state) in [
            ("manual", "pending"),
            ("stripe", "authorized"),
            ("manual", "refunded"),
        ] {
            let waiting = order("placed", json!({"provider": provider, "state": state}));
            assert!(!paid(&waiting) && !unlocks(&waiting), "{provider} {state}");
        }
        let simulated = order(
            "placed",
            json!({"provider": "simulated", "state": "authorized"}),
        );
        assert!(unlocks(&simulated));
    }

    #[test]
    fn a_collected_part_pays_an_order_whose_rest_was_waived() {
        let mut part = order(
            "placed",
            json!({"provider": "stripe", "state": "partially_captured", "capturedMinor": 2400}),
        );
        assert!(!paid(&part) && !unlocks(&part), "2500 are still owed");
        part["returns"] = json!([{"id": "w", "creditMinor": 2500}]);
        assert!(paid(&part) && unlocks(&part));
        part["returns"][0]["creditMinor"] = json!(2499);
        assert!(!paid(&part) && !unlocks(&part));
        part["payment"]["capturedMinor"] = json!(null);
        assert!(!unlocks(&part), "an amount nobody states is not collected");
        let mut waived = order("placed", json!({"provider": "manual", "state": "pending"}));
        waived["returns"] = json!([{"id": "w", "creditMinor": 4900}]);
        assert!(unlocks(&waived) && !paid(&waived));
    }

    #[test]
    fn a_part_of_the_price_is_no_payment() {
        let part = |refunded: i64| {
            json!({"state": "placed", "money": {"minor": 5000}, "payment": {"provider": "cards",
                "state": if refunded > 0 { "partially_refunded" } else { "partially_captured" },
                "capturedMinor": 2000, "refundedMinor": refunded}})
        };
        for refunded in [0, 100] {
            assert!(!paid(&part(refunded)) && !unlocks(&part(refunded)));
        }
    }

    #[test]
    fn a_withdrawal_leaves_only_its_rest_to_be_paid() {
        let order = |payment: Value, entry: Value| json!({"state": "placed", "money": {"minor": 5000}, "payment": payment, "returns": [entry]});
        let part = json!({"provider": "cards", "state": "partially_captured", "capturedMinor": 2500, "refundedMinor": 0});
        let waived = json!({"id": "w", "state": "received", "creditMinor": 2500});
        assert!(unlocks(&order(part.clone(), waived)));
        assert!(!unlocks(&order(
            part,
            json!({"id": "w", "state": "received", "creditMinor": 2000})
        )));
        // The price of the withdrawn goods went back. Without a withdrawal the whole price did.
        let back = json!({"provider": "cards", "state": "refunded", "capturedMinor": 5000, "refundedMinor": 5000});
        let free_rest = order(
            back.clone(),
            json!({"id": "w", "state": "received", "refundMinor": 5000}),
        );
        assert!(unlocks(&free_rest) && !costs_something(&free_rest));
        assert!(costs_something(&order(back.clone(), json!({"id": "w"}))));
        assert!(!unlocks(&order(back.clone(), json!({"id": "w"}))));
        assert!(!unlocks(&order(
            back,
            json!({"id": "w", "state": "received", "whole": true, "refundMinor": 5000})
        )));
    }

    #[test]
    fn a_free_order_and_a_company_on_invoice_need_no_payment() {
        let mut free = order("placed", json!({"provider": "manual", "state": "pending"}));
        free["money"]["minor"] = json!(0);
        assert!(!paid(&free) && unlocks(&free));
        let mut invoice = order(
            "placed",
            json!({"provider": "manual", "state": "pending", "method": {"mode": "manual", "businessOnly": true}}),
        );
        assert!(unlocks(&invoice) && !paid(&invoice));
        invoice["payment"]["method"]["businessOnly"] = json!(false);
        assert!(
            !unlocks(&invoice),
            "anybody can choose a transfer in advance"
        );
        invoice["payment"]["method"]["businessOnly"] = json!(true);
        invoice["state"] = json!("cancelled");
        assert!(!unlocks(&invoice));
    }
}
