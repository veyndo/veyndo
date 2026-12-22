//! Whether what an order sold may be used already: its payment arrived, or the shop sells to this buyer on credit.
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
    #[serde(deserialize_with = "lenient")]
    money: Money,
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

#[derive(Deserialize, Default)]
#[serde(default)]
struct Money {
    minor: Value,
}

fn ended(order: &Order) -> bool {
    ["cancelled", "expired", "payment_review"].contains(&order.state.as_str().unwrap_or(""))
}

fn is_paid(order: &Order) -> bool {
    let state = order.payment.state.as_str().unwrap_or("");
    verified_kernel::download_admissible(
        ended(order),
        ["paid", "captured", "partially_refunded"].contains(&state),
        order.payment.provider == "simulated" && order.payment.state == "authorized",
    )
}

/// Whether the payment of the order arrived and nothing took it back.
pub fn paid(order: &Value) -> bool {
    is_paid(&view(order))
}

/// Whether access rights of the order are active: it is paid, costs nothing, or the shop sells to this company on invoice.
pub fn unlocks(order: &Value) -> bool {
    let order: Order = view(order);
    let free = order
        .money
        .minor
        .as_i64()
        .or_else(|| order.money.minor.as_str()?.parse().ok())
        == Some(0);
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
