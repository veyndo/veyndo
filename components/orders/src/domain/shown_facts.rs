//! What the stored document of an order shows about its payment, its parcels and its end.
//! The agreement is brought up to it before a change, and a screen leaves out steps the document already shows as done.
use super::kernel_steps::{
    BOOK_RECEIVABLE, CAPTURE_PAYMENT, CONFIRM_DELIVERY, LineKind, RECEIVE_RETURN, REFUND_RETURN,
    RESERVE_STOCK, SHIP_PARCEL,
};
use super::returns::{WITHDRAWN, credited_minor, goods_parcels, settled_parcel};
use serde::Deserialize;
use serde_json::Value;
use veyndo_core::document::{lenient, view};

#[derive(Deserialize, Default)]
#[serde(default)]
struct Price {
    minor: i64,
}

/// The payment the document knows about: taken by this shop, or by the channel the order came from.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Payment {
    #[serde(deserialize_with = "lenient")]
    state: String,
    #[serde(deserialize_with = "lenient")]
    captured_minor: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    refunded_minor: Option<i64>,
}

impl Payment {
    /// Captured and refunded amounts; a paid order without amounts was paid in full.
    fn settled(&self, due_minor: i64) -> (i64, i64) {
        let paid = matches!(
            self.state.as_str(),
            "paid"
                | "captured"
                | "partially_captured"
                | "captured_late"
                | "partially_refunded"
                | "refunded"
        );
        let captured = self
            .captured_minor
            .unwrap_or(if paid { due_minor } else { 0 });
        let refunded = self.refunded_minor.unwrap_or(if self.state == "refunded" {
            captured
        } else {
            0
        });
        (captured.max(0), refunded.max(0))
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Parcel {
    #[serde(deserialize_with = "lenient")]
    state: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Document {
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
    #[serde(deserialize_with = "lenient")]
    money: Price,
    #[serde(deserialize_with = "lenient")]
    payment: Payment,
    #[serde(deserialize_with = "lenient")]
    deliveries: Option<Vec<Parcel>>,
}

/// The facts of one order document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    /// The order ended. A payment that arrives afterwards leaves it in review and is owed back.
    pub ended: bool,
    pub payment_state: String,
    /// The price without what accepted withdrawals took off it before it was paid.
    pub due_minor: i64,
    pub captured_minor: i64,
    pub refunded_minor: i64,
    pub parcels: Option<usize>,
    /// The steps that are done, each with the event that did it.
    pub done: Vec<(&'static str, &'static str)>,
}

impl Shown {
    /// Whether the document leaves nothing to do for a step of this type. Goods and money of a withdrawal come back
    /// after the end of the order as well.
    pub fn settles(&self, obligation: &str) -> bool {
        if matches!(obligation, RECEIVE_RETURN | REFUND_RETURN) {
            return false;
        }
        // A composed delivery is one step that ends with the last parcel.
        let step = if obligation == LineKind::Delivery.composed_type() {
            CONFIRM_DELIVERY
        } else {
            obligation
        };
        // An order that exists was placed: its stock is reserved and its price is owed.
        self.ended
            || matches!(step, RESERVE_STOCK | BOOK_RECEIVABLE)
            || self.done.iter().any(|(done, _)| *done == step)
    }
}

fn parcels(order: &Value, parcels: Option<&[Parcel]>) -> Vec<(&'static str, &'static str)> {
    let Some(parcels) = parcels else {
        return Vec::new();
    };
    let parcels: Vec<&Parcel> = goods_parcels(order)
        .into_iter()
        .filter_map(|index| parcels.get(index))
        .collect();
    if parcels.iter().all(|p| p.state == WITHDRAWN) {
        let nothing = "delivery.nothing_to_ship";
        return vec![(SHIP_PARCEL, nothing), (CONFIRM_DELIVERY, nothing)];
    }
    let mut done = Vec::new();
    if parcels.iter().all(|p| p.state != "open") {
        done.push((SHIP_PARCEL, "parcel.shipped"));
    }
    if parcels
        .iter()
        .all(|p| p.state == "delivered" || settled_parcel(&p.state))
    {
        done.push((CONFIRM_DELIVERY, "parcel.delivered"));
    }
    done
}

/// Read the facts of an order document.
pub fn shown(order: &Value) -> Shown {
    let document: Document = view(order);
    let credited_minor = credited_minor(order);
    let due_minor = document.money.minor.saturating_sub(credited_minor);
    let (captured_minor, refunded_minor) = document.payment.settled(due_minor);
    let mut done = parcels(order, document.deliveries.as_deref());
    if captured_minor.max(credited_minor) > 0 && captured_minor >= due_minor {
        done.insert(0, (CAPTURE_PAYMENT, "payment.captured"));
    }
    Shown {
        ended: matches!(
            document.state.as_deref(),
            Some("cancelled" | "canceled" | "expired" | "payment_review")
        ),
        payment_state: document.payment.state,
        due_minor,
        captured_minor,
        refunded_minor,
        parcels: document.deliveries.as_ref().map(Vec::len),
        done,
    }
}

#[cfg(test)]
mod tests {
    use super::shown;
    use crate::domain::kernel_steps::{
        BOOK_RECEIVABLE, CAPTURE_PAYMENT, CONFIRM_DELIVERY, LineKind, RESERVE_STOCK, SHIP_PARCEL,
    };
    use serde_json::{Value, json};

    fn order(state: &str, payment: Value, parcels: &[&str]) -> Value {
        let parcels: Vec<Value> = parcels.iter().map(|s| json!({"state": s})).collect();
        json!({"state": state, "money": {"minor": 1000}, "payment": payment, "deliveries": parcels})
    }

    #[test]
    fn a_step_is_done_once_all_of_it_is() {
        let open = shown(&order("placed", json!({"state": "pending"}), &["open"]));
        assert!(open.done.is_empty() && open.captured_minor == 0 && !open.ended);
        assert!(open.settles(RESERVE_STOCK) && open.settles(BOOK_RECEIVABLE));
        assert!(!open.settles(CAPTURE_PAYMENT) && !open.settles(SHIP_PARCEL));
        let half = json!({"state": "partially_captured", "capturedMinor": 400});
        let half = shown(&order("placed", half, &["shipped", "open"]));
        assert_eq!((half.captured_minor, half.done.len()), (400, 0));

        let sent = shown(&order(
            "in_progress",
            json!({"state": "paid"}),
            &["shipped", "delivered"],
        ));
        assert_eq!((sent.captured_minor, sent.refunded_minor), (1000, 0));
        assert!(sent.settles(CAPTURE_PAYMENT) && sent.settles(SHIP_PARCEL));
        assert!(!sent.settles(CONFIRM_DELIVERY));

        let back = shown(&order("in_progress", json!({"state": "refunded"}), &[]));
        assert_eq!((back.captured_minor, back.refunded_minor), (1000, 1000));
        assert!(back.settles(CONFIRM_DELIVERY), "nothing to ship");
        let composed = LineKind::Delivery.composed_type();
        assert!(back.settles(&composed) && !sent.settles(&composed));
    }

    #[test]
    fn withdrawn_goods_and_waived_money_leave_nothing_to_do() {
        let pending = json!({"state": "pending"});
        let kept = shown(&order(
            "placed",
            pending.clone(),
            &["withdrawn", "delivered"],
        ));
        assert!(kept.settles(SHIP_PARCEL) && kept.settles(CONFIRM_DELIVERY));
        let open = shown(&order("placed", pending.clone(), &["withdrawn", "open"]));
        assert!(!open.settles(SHIP_PARCEL));
        let back = shown(&order("placed", pending.clone(), &["returned"]));
        assert!(back.settles(CONFIRM_DELIVERY));
        let nothing = shown(&order("placed", pending.clone(), &["withdrawn"]));
        assert_eq!(nothing.done[0], (SHIP_PARCEL, "delivery.nothing_to_ship"));

        // The buyer pays the price without the waived part, and then the payment is complete.
        let mut part = order("placed", pending, &["open"]);
        part["returns"] = json!([{"id": "w", "creditMinor": 400}]);
        assert_eq!(
            (shown(&part).due_minor, shown(&part).captured_minor),
            (600, 0)
        );
        assert!(!shown(&part).settles(CAPTURE_PAYMENT));
        part["payment"] = json!({"state": "paid"});
        assert_eq!(shown(&part).captured_minor, 600);
        assert!(shown(&part).settles(CAPTURE_PAYMENT));
    }

    #[test]
    fn a_parcel_that_lists_only_access_holds_no_delivery_back() {
        let of = |line: &str| json!({"id": line, "quantity": 1, "offer": {"lineId": line}});
        let mut sold = order("placed", json!({"state": "paid"}), &["withdrawn", "open"]);
        sold["obligations"] = json!([
            {"lineId": "kit", "fulfilment": {"kind": "shipment"}},
            {"lineId": "course", "fulfilment": {"kind": "entitlement"}}]);
        sold["deliveries"][0]["positions"] = json!([of("kit")]);
        sold["deliveries"][1]["positions"] = json!([of("course")]);
        assert!(shown(&sold).settles(SHIP_PARCEL) && shown(&sold).settles(CONFIRM_DELIVERY));
        sold["deliveries"][1]["positions"] = json!([of("course"), of("kit")]);
        assert!(!shown(&sold).settles(CONFIRM_DELIVERY));
        // An order without goods is delivered with its parcel, and so is one whose lines nobody names.
        sold["deliveries"] = json!([{"state": "open", "positions": [of("course")]}]);
        assert!(!shown(&sold).settles(CONFIRM_DELIVERY));
        sold["deliveries"] =
            json!([{"state": "withdrawn", "positions": [of("kit")]}, {"state": "open"}]);
        assert!(!shown(&sold).settles(CONFIRM_DELIVERY));
    }

    #[test]
    fn an_ended_order_has_nothing_left_to_do() {
        let ended = shown(&order(
            "cancelled",
            json!({"state": "cancelled"}),
            &["open"],
        ));
        assert!(ended.ended && ended.settles("veyndo:rental:handover"));
        assert!(
            !ended.settles("veyndo:return:refund"),
            "money still goes back"
        );
        assert!(!shown(&json!({"state": "placed"})).settles(CAPTURE_PAYMENT));
    }
}
