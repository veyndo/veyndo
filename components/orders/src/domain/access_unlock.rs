//! Whether what an order sold may be used already: its payment arrived, or the shop sells to this buyer on credit.
use super::returns::Return;
use serde::Deserialize;
use serde_json::Value;
use veyndo_core::document::{lenient, lenient_list, view};
use veyndo_kernel::verified_kernel;

/// The order facts that unlock its downloads and access rights.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Order {
    state: Value,
    #[serde(deserialize_with = "lenient")]
    payment: Payment,
    #[serde(deserialize_with = "lenient")]
    money: Money,
    #[serde(deserialize_with = "lenient_list")]
    returns: Vec<Return>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Payment {
    state: Value,
    provider: Value,
    #[serde(deserialize_with = "lenient")]
    method: Method,
    #[serde(deserialize_with = "lenient")]
    captured_minor: Option<i64>,
}

/// The payment method as the shop set it up. The checkout admits one for companies only to a company; settled by hand it is
/// an invoice.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Method {
    mode: Value,
    business_only: Value,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Money {
    minor: Value,
}

fn ended(order: &Order) -> bool {
    ["cancelled", "expired", "payment_review"].contains(&order.state.as_str().unwrap_or(""))
}

/// The price without what accepted withdrawals waived; `None` for an order without a readable price.
fn due_minor(order: &Order) -> Option<i64> {
    let price = &order.money.minor;
    let total = price.as_i64().or_else(|| price.as_str()?.parse().ok())?;
    Some(
        order
            .returns
            .iter()
            .fold(total, |due, entry| due.saturating_sub(entry.credit_minor)),
    )
}

/// Whether the shop collected a part of the price and withdrawals waived the rest.
fn collected(order: &Order) -> bool {
    order.payment.state == "partially_captured"
        && order.payment.captured_minor.is_some_and(|captured| {
            captured > 0 && due_minor(order).is_some_and(|due| captured >= due)
        })
}

fn is_paid(order: &Order) -> bool {
    let state = order.payment.state.as_str().unwrap_or("");
    verified_kernel::download_admissible(
        ended(order),
        ["paid", "captured", "partially_refunded"].contains(&state) || collected(order),
        order.payment.provider == "simulated" && order.payment.state == "authorized",
    )
}

/// Whether the payment of the order arrived and nothing took it back.
pub fn paid(order: &Value) -> bool {
    is_paid(&view(order))
}

/// Whether access rights of the order are active: it is paid, the buyer owes nothing, or the shop sells to this company
/// on invoice.
pub fn unlocks(order: &Value) -> bool {
    let order: Order = view(order);
    let free = due_minor(&order) == Some(0);
    let on_credit =
        order.payment.method.mode == "manual" && order.payment.method.business_only == true;
    is_paid(&order) || (!ended(&order) && (free || on_credit))
}

#[cfg(test)]
mod tests {
    use super::{paid, unlocks};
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
