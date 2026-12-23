//! What the stored document of an order shows about its payment, its parcels and its end.
//! The agreement is brought up to it before a change, and a screen leaves out steps the document already shows as done.
use super::kernel_steps::{
    BOOK_RECEIVABLE, CAPTURE_PAYMENT, CONFIRM_DELIVERY, LineKind, RECEIVE_RETURN, REFUND_RETURN,
    RESERVE_STOCK, SHIP_PARCEL,
};
use super::returns::{WITHDRAWN, credited_minor, settled_parcel, wholly_withdrawn, without_goods};
use serde::Deserialize;
use serde_json::Value;
use veyndo_core::document::{lenient, view};

#[derive(Deserialize, Default)]
#[serde(default)]
struct Price {
    minor: Value,
}

impl Price {
    /// The amount the document states, as a number or as text; `None` when it states none.
    fn stated(&self) -> Option<i64> {
        self.minor
            .as_i64()
            .or_else(|| self.minor.as_str()?.parse().ok())
    }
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
    /// Captured and refunded amounts; a paid order without amounts was paid in full. A part nobody states is none.
    fn settled(&self, due_minor: i64) -> (i64, i64) {
        let paid = matches!(
            self.state.as_str(),
            "paid" | "captured" | "captured_late" | "partially_refunded" | "refunded"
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
    /// The whole price; `None` for an order without a readable one.
    pub price_minor: Option<i64>,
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

/// What the parcels show. One that only lists what the order lends, books or grants waits for nothing.
fn parcels(order: &Value, parcels: Option<&[Parcel]>) -> Vec<(&'static str, &'static str)> {
    let Some(parcels) = parcels else {
        return Vec::new();
    };
    let idle = without_goods(order);
    let parcels: Vec<&Parcel> = parcels
        .iter()
        .enumerate()
        .filter(|(index, _)| idle.get(*index) != Some(&true))
        .map(|(_, parcel)| parcel)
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

/// Whether nothing leaves the order any more: it ended, or its whole contract was withdrawn. A withdrawn one still waits
/// for its goods or its money.
pub fn over(order: &Value) -> bool {
    shown(order).ended || wholly_withdrawn(order)
}

/// Read the facts of an order document.
pub fn shown(order: &Value) -> Shown {
    let document: Document = view(order);
    let credited_minor = credited_minor(order);
    let price_minor = document.money.stated();
    let due_minor = price_minor.unwrap_or(0).saturating_sub(credited_minor);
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
        price_minor,
        due_minor,
        captured_minor,
        refunded_minor,
        parcels: document.deliveries.as_ref().map(Vec::len),
        done,
    }
}

#[cfg(test)]
mod tests {
    use super::{over, shown};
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
    fn a_wholly_withdrawn_order_is_over_before_its_money_is_back() {
        for (state, whole, ended) in [
            ("placed", true, true),
            ("placed", false, false),
            ("cancelled", false, true),
            ("payment_review", false, true),
        ] {
            let order = json!({"state":state,"payment":{"state":"captured"},"returns":[{"id":"w","state":"received","whole":whole}]});
            assert_eq!(over(&order), ended, "{order}");
        }
    }

    #[test]
    fn a_parcel_that_lists_no_goods_waits_for_nothing() {
        let mut mixed = json!({"state":"placed","money":{"minor":1000},"payment":{"state":"pending"},
            "cart":{"lineItems":[{"id":"a","referencedId":"course","quantity":1},{"id":"b","referencedId":"mug","quantity":1}]},
            "obligations":[{"subject":{"id":"ent-course"},"fulfilment":{"kind":"entitlement"}},
                {"subject":{"id":"mug"},"fulfilment":{"kind":"shipment"}}],
            "deliveries":[{"state":"open","positions":[{"id":"course","quantity":1}]},
                {"state":"withdrawn","positions":[{"id":"mug","quantity":1}]}]});
        assert_eq!(
            shown(&mixed).done[0],
            (SHIP_PARCEL, "delivery.nothing_to_ship")
        );
        assert!(shown(&mixed).settles(CONFIRM_DELIVERY));
        mixed["deliveries"][1]["state"] = json!("open");
        assert!(!shown(&mixed).settles(SHIP_PARCEL));
        // An article that is sold as goods as well still leaves.
        mixed["deliveries"][1]["state"] = json!("withdrawn");
        mixed["obligations"][1]["subject"]["id"] = json!("course");
        assert!(!shown(&mixed).settles(SHIP_PARCEL));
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
