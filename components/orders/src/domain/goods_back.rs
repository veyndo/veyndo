//! What the merchant can record about goods that are back: the steps an order offers for it, each with the pieces it is
//! about, how many of them can go into the stock again, and how their price can be settled.
use crate::domain::order_workflow::refundable_minor;
use crate::domain::returns::{Quantity, by_line, returns, with_buyer};
use crate::domain::shown_facts::shown;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::Result;
use veyndo_core::bad;

/// The step that records goods nobody withdrew before they came back.
pub const GOODS_BACK: &str = "goods_back";

/// What becomes of the price of goods that are back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refund {
    /// The contract about them stands: an exchange, or their money went back before.
    #[default]
    None,
    /// The buyer gets their price back and does not owe it any more; the order says how much is still to be paid.
    Owed,
    /// The same, and the shop has just paid it back itself.
    Paid,
}

/// What a step of a return names beside the return it is about.
#[derive(Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Named {
    /// The pieces that are back, for goods nobody withdrew.
    pub positions: Option<Vec<Quantity>>,
    /// Those of them that go into the stock; without it that is decided later.
    pub restock: Option<Vec<Quantity>>,
    pub refund: Refund,
}

/// Reads what a step names. A part that cannot be read is refused, because goods or money depend on it.
pub fn named(body: &Value) -> Result<Named> {
    Named::deserialize(body).map_err(|_| {
        bad("Name the goods with article and pieces, and none, owed or paid as refund")
    })
}

/// How the price of goods that are back can be settled now. `waits` says that the buyer can still pay at a provider.
fn refunds(order: &Value, waits: bool) -> Vec<Refund> {
    let known = shown(order);
    if waits || known.ended {
        Vec::new()
    } else if refundable_minor(order) > 0 {
        vec![Refund::Paid, Refund::Owed]
    } else if known.captured_minor > known.refunded_minor || known.captured_minor < known.due_minor
    {
        vec![Refund::Owed]
    } else {
        Vec::new()
    }
}

/// The pieces in the order the lines name their articles, with the number the stock can take back of each; `None` when it
/// can take none of them.
fn sellable(order: &Value, pieces: Vec<Quantity>, held: &[Quantity]) -> Option<Vec<Value>> {
    let pieces = by_line(order, pieces);
    let restock = |part: &Quantity| {
        let known = held.iter().find(|held| held.id == part.id);
        known.map_or(0, |held| held.quantity.min(part.quantity))
    };
    pieces.iter().any(|part| restock(part) > 0).then(|| {
        (pieces.iter())
            .map(|part| json!({"id": part.id, "quantity": part.quantity, "restock": restock(part)}))
            .collect()
    })
}

/// Adds the steps for goods that are back to the action catalogue of an order. `held` is what the order took from the stock
/// and has not given back: an order that holds nothing offers none of them.
pub fn offer(workflow: &mut Value, order: &Value, held: &[Quantity], waits: bool) {
    let Some(actions) = workflow.get_mut("actions").and_then(Value::as_array_mut) else {
        return;
    };
    for entry in returns(order) {
        let Some(positions) = sellable(order, entry.pieces(), held) else {
            continue;
        };
        if entry.undecided {
            actions.push(json!({"id":format!("return_{}_restocked", entry.id),"kind":"return","from":entry.state,
                "state":"restocked","returnId":entry.id,"positions":positions,"enabled":true,"reason":null}));
        } else if !entry.received() {
            let arrival = actions
                .iter_mut()
                .find(|action| action.get("returnId") == Some(&json!(entry.id)));
            if let Some(arrival) = arrival.and_then(Value::as_object_mut) {
                arrival.insert("positions".into(), json!(positions));
            }
        }
    }
    if let Some(positions) = sellable(order, with_buyer(order, false), held) {
        actions.push(
            json!({"id":GOODS_BACK,"kind":"return","from":"delivered","state":"received",
            "positions":positions,"refunds":refunds(order, waits),"enabled":true,"reason":null}),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{GOODS_BACK, Refund, named, offer};
    use crate::domain::returns::Quantity;
    use serde_json::{Value, json};

    fn held(parts: &[(&str, u64)]) -> Vec<Quantity> {
        let part = |(id, quantity): &(&str, u64)| Quantity {
            id: (*id).into(),
            quantity: *quantity,
        };
        parts.iter().map(part).collect()
    }

    fn order(provider: &str, payment: &str, returns: Value) -> Value {
        json!({"state":"completed","money":{"minor":3000,"currency":{"code":"EUR","scale":2}},
            "payment":{"provider":provider,"state":payment},"returns":returns,
            "cart":{"lineItems":[{"id":"mug","quantity":3},{"id":"card","quantity":1}]},
            "deliveries":[{"state":"delivered","positions":[{"id":"mug","quantity":3},{"id":"card","quantity":1}]}]})
    }

    fn steps(order: &Value, held: &[Quantity], waits: bool, known: Value) -> Vec<Value> {
        let mut workflow = json!({ "actions": known });
        offer(&mut workflow, order, held, waits);
        workflow["actions"].as_array().unwrap().clone()
    }

    #[test]
    fn an_order_offers_the_pieces_that_left_and_the_stock_can_take_back() {
        let sale = order("cash", "paid", json!([]));
        let offered = steps(&sale, &held(&[("mug", 2)]), false, json!([]));
        assert_eq!(offered.len(), 1);
        assert_eq!(offered[0]["id"], GOODS_BACK);
        // An article without stock can be back as well; nothing of it is put away.
        assert_eq!(
            offered[0]["positions"],
            json!([{"id":"mug","quantity":3,"restock":2},{"id":"card","quantity":1,"restock":0}])
        );
        assert_eq!(offered[0]["refunds"], json!(["paid", "owed"]));
        assert!(
            steps(&sale, &[], false, json!([])).is_empty(),
            "no stock-carrying line"
        );
        assert!(steps(&sale, &held(&[("vase", 9)]), false, json!([])).is_empty());
    }

    #[test]
    fn the_price_is_settled_the_way_the_payment_allows() {
        let mug = held(&[("mug", 3)]);
        for (provider, payment, waits, refunds) in [
            ("cash", "paid", false, json!(["paid", "owed"])),
            ("manual", "paid", false, json!(["paid", "owed"])),
            ("manual", "pending", false, json!(["owed"])),
            ("cards", "captured", false, json!(["owed"])),
            ("cards", "ready", true, json!([])),
            ("cash", "refunded", false, json!([])),
        ] {
            let o = order(provider, payment, json!([]));
            let offered = steps(&o, &mug, waits, json!([]));
            assert_eq!(offered[0]["refunds"], refunds, "{provider} {payment}");
        }
    }

    #[test]
    fn a_return_offers_its_pieces_until_somebody_decided_about_the_stock() {
        let entry = |state: &str, undecided: bool| {
            json!([{"id":"w","state":state,"undecided":undecided,"positions":[{"id":"mug","quantity":3}],
                "coming":[{"deliveryIndex":0,"id":"mug","quantity":3}]}])
        };
        let mug = held(&[("mug", 3)]);
        let arrival = json!([{"id":"return_w_received","kind":"return","returnId":"w"}]);
        let waiting = steps(
            &order("cash", "paid", entry("expected", false)),
            &mug,
            false,
            arrival,
        );
        assert_eq!(waiting.len(), 1);
        assert_eq!(
            waiting[0]["positions"],
            json!([{"id":"mug","quantity":3,"restock":3}])
        );
        let open = steps(
            &order("cash", "paid", entry("received", true)),
            &mug,
            false,
            json!([]),
        );
        assert_eq!(
            (&open[0]["id"], &open[0]["state"]),
            (&json!("return_w_restocked"), &json!("restocked"))
        );
        let decided = order("cash", "paid", entry("received", false));
        assert!(steps(&decided, &mug, false, json!([])).is_empty());
    }

    #[test]
    fn what_a_step_names_is_read_completely_or_refused() {
        let step =
            named(&json!({"positions":[{"id":"mug","quantity":1}],"refund":"paid"})).unwrap();
        assert_eq!((step.refund, step.restock), (Refund::Paid, None));
        assert_eq!(step.positions, Some(held(&[("mug", 1)])));
        for wrong in [
            json!({"positions":"all"}),
            json!({"positions":[{"id":"mug","quantity":-1}]}),
            json!({"restock":{"mug":1}}),
            json!({"refund":"some"}),
        ] {
            assert!(named(&wrong).is_err(), "{wrong}");
        }
    }
}
