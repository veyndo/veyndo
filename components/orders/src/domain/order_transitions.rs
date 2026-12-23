//! Revision-free order transition rules: manual payment marks, delivery dispatch and the cancellation preconditions.
use crate::domain::order_machine::OrderMachine;
use crate::domain::order_patches::{Stated, TrackingCode, TrackingUrl};
use crate::domain::order_workflow::{external, refundable_minor};
use crate::domain::returns::settled_parcel;
use crate::domain::shown_facts::shown;
use crate::types::order_document::DeliveryControl;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_catalog::domain::rich_document::safe_url;
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::document_slot::field;
use veyndo_core::{Result, bad, conflict};
use veyndo_kernel::verified_kernel;

/// A merchant marks a manual payment; external payments change only on a provider receipt.
/// The order facts manual payment and cancellation transitions check.
#[derive(Deserialize, Default)]
#[serde(default)]
struct TransitionFacts {
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
    #[serde(deserialize_with = "lenient")]
    payment: PaymentState,
    #[serde(deserialize_with = "lenient")]
    deliveries: Option<Vec<Value>>,
}

/// A payment or delivery state.
#[derive(Deserialize, Default)]
#[serde(default)]
struct PaymentState {
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
}

pub fn payment(o: &mut Value, machine: &OrderMachine, target: &str) -> Result<()> {
    if external(o) {
        return Err(conflict(
            "External payments require a confirmed provider receipt",
        ));
    }
    let facts: TransitionFacts = view(o);
    let current = facts.payment.state.as_deref().unwrap_or("");
    if !verified_kernel::manual_payment_admissible(
        machine
            .states
            .iter()
            .any(|s| s.id == facts.state.as_deref().unwrap_or("") && s.terminal),
        external(o),
        ["pending", "authorized"].contains(&current),
        target == "paid",
    ) {
        return Err(conflict("Invalid payment transition"));
    }
    merge(field(o, "payment")?, Stated { state: target })
}

/// The merchant records money it paid back without a payment provider, also after the order is over.
/// Returns what was paid back in total.
pub fn refund(o: &mut Value, amount_minor: i64) -> Result<i64> {
    if external(o) && refundable_minor(o) == 0 {
        return Err(conflict(
            "External payments require a confirmed provider receipt",
        ));
    }
    if amount_minor <= 0 {
        return Err(bad("Name the amount that was paid back"));
    }
    let before = shown(o);
    if amount_minor > refundable_minor(o) {
        return Err(conflict("More was paid back than the buyer had paid"));
    }
    let refunded_minor = before.refunded_minor + amount_minor;
    let state = if refunded_minor == before.captured_minor {
        "refunded"
    } else {
        "partially_refunded"
    };
    merge(
        field(o, "payment")?,
        json!({"state": state, "capturedMinor": before.captured_minor, "refundedMinor": refunded_minor}),
    )?;
    Ok(refunded_minor)
}
/// A requested delivery transition: the shipment and its tracking details.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct DeliveryTransition {
    #[serde(deserialize_with = "lenient")]
    delivery_index: Option<u64>,
    #[serde(deserialize_with = "lenient")]
    tracking_code: Option<String>,
    #[serde(deserialize_with = "lenient")]
    tracking_url: Option<String>,
}

/// The risk state of the order's payment, as the payments risk layer projects it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct RiskFacts {
    #[serde(deserialize_with = "lenient")]
    payment: RiskPayment,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RiskPayment {
    #[serde(deserialize_with = "lenient")]
    risk: RiskHold,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RiskHold {
    #[serde(deserialize_with = "lenient")]
    hold: Option<bool>,
}

/// Why fulfillment must wait: a pending, review or declined risk decision of the payment.
pub fn fulfillment_blocker(o: &Value) -> Option<&'static str> {
    (view::<RiskFacts>(o).payment.risk.hold == Some(true))
        .then_some("Risk review holds fulfillment until the payment is approved")
}

/// Ships or delivers one delivery of the order and records safe tracking details.
pub fn delivery(o: &mut Value, v: &Value, target: &str) -> Result<()> {
    if target == "shipped"
        && let Some(reason) = fulfillment_blocker(o)
    {
        return Err(conflict(reason));
    }
    let input: DeliveryTransition = view(v);
    let index = input.delivery_index.unwrap_or(0) as usize;
    let d = field(o, "deliveries")?
        .as_array_mut()
        .and_then(|v| v.get_mut(index))
        .ok_or(bad("Order has no delivery"))?;
    let control: DeliveryControl = view(d);
    let current = control.state.as_str().unwrap_or("open");
    if !control.booking.is_null() {
        return Err(conflict("Reconcile the carrier booking before dispatch"));
    }
    if !matches!(
        (current, target),
        ("open", "shipped") | ("shipped", "delivered")
    ) {
        return Err(conflict("Invalid delivery transition"));
    }
    if target == "shipped"
        && let Some(track) = input.tracking_code.as_deref()
    {
        if track.len() > 100 {
            return Err(bad("Tracking code too long"));
        }
        merge(
            &mut *d,
            TrackingCode {
                tracking_code: track,
            },
        )?;
    }
    if let Some(url) = input.tracking_url.as_deref() {
        if !url.is_empty() && (!url.starts_with("https://") || !safe_url(url)) {
            return Err(bad("Tracking link must be a safe HTTPS URL"));
        }
        merge(&mut *d, TrackingUrl::of(url))?;
    }
    merge(d, Stated { state: target })
}

/// Why an order cannot be cancelled natively yet: money that was not paid back or goods that are out.
pub fn cancellation_blocker(o: &Value) -> Option<&'static str> {
    let payment = view::<TransitionFacts>(o).payment.state;
    if external(o) && payment.as_deref() != Some("refunded")
        || [
            "paid",
            "captured",
            "partially_captured",
            "partially_refunded",
        ]
        .contains(&payment.as_deref().unwrap_or(""))
    {
        return Some("Reconcile or refund payment before cancellation");
    }
    view::<TransitionFacts>(o)
        .deliveries
        .is_some_and(|ds| {
            ds.iter().any(|d| {
                view::<PaymentState>(d)
                    .state
                    .is_none_or(|state| state != "open" && !settled_parcel(&state))
            })
        })
        .then_some("Shipped orders require a return workflow")
}

#[cfg(test)]
mod tests {
    use super::{cancellation_blocker, delivery, payment, refund};
    use crate::domain::order_machine::default_machine;
    use serde_json::json;

    #[test]
    fn manual_payments_are_marked_paid_but_provider_payments_are_not() {
        let m = default_machine();
        let mut o = json!({"state":"placed","payment":{"provider":"manual","state":"pending"}});
        payment(&mut o, &m, "paid").unwrap();
        assert_eq!(o["payment"]["state"], "paid");
        let mut external =
            json!({"state":"placed","payment":{"provider":"stripe","state":"pending"}});
        assert!(payment(&mut external, &m, "paid").is_err());
        let mut refund = json!({"state":"placed","payment":{"provider":"manual","state":"paid"}});
        assert!(payment(&mut refund, &m, "paid").is_err());
    }
    #[test]
    fn money_the_shop_took_itself_goes_back_by_its_word_up_to_what_was_paid() {
        let mut o = json!({"state":"completed","money":{"minor":1000},"payment":{"provider":"manual","state":"paid"}});
        assert!(refund(&mut o, 0).is_err() && refund(&mut o, 1001).is_err());
        assert_eq!(refund(&mut o, 400).unwrap(), 400);
        assert_eq!(o["payment"]["state"], "partially_refunded");
        assert!(refund(&mut o, 601).is_err());
        assert_eq!(refund(&mut o, 600).unwrap(), 1000);
        assert_eq!(
            (
                o["payment"]["state"].as_str(),
                o["payment"]["refundedMinor"].as_i64()
            ),
            (Some("refunded"), Some(1000))
        );
        assert!(refund(&mut o, 1).is_err());
        let mut external =
            json!({"money":{"minor":1000},"payment":{"provider":"stripe","state":"captured"}});
        assert!(refund(&mut external, 100).is_err());
        // The channel of the order collected the money and pays it back itself.
        external["payment"]["externallyPaid"] = json!(true);
        assert_eq!(refund(&mut external, 100).unwrap(), 100);
        let mut unpaid =
            json!({"money":{"minor":1000},"payment":{"provider":"manual","state":"pending"}});
        assert!(refund(&mut unpaid, 100).is_err());
        let mut till = json!({"money":{"minor":1000},"payment":{"provider":"cash","state":"paid"}});
        assert_eq!(refund(&mut till, 1000).unwrap(), 1000);
    }
    #[test]
    fn withdrawn_goods_never_leave() {
        for state in ["withdrawn", "returned"] {
            let mut o = json!({"deliveries":[{"state":state}]});
            for target in ["shipped", "delivered", "open"] {
                assert!(delivery(&mut o, &json!({}), target).is_err());
            }
            let ended = json!({"payment":{"provider":"stripe","state":"refunded"},"deliveries":[{"state":state}]});
            assert!(cancellation_blocker(&ended).is_none());
        }
    }
    #[test]
    fn deliveries_ship_once_with_safe_tracking() {
        let mut o = json!({"deliveries":[{"state":"open","booking":null}]});
        assert!(delivery(&mut o, &json!({}), "delivered").is_err());
        assert!(
            delivery(
                &mut o,
                &json!({"trackingUrl":"http://carrier.example/1"}),
                "shipped"
            )
            .is_err()
        );
        delivery(
            &mut o,
            &json!({"trackingCode":"T1","trackingUrl":"https://carrier.example/1"}),
            "shipped",
        )
        .unwrap();
        assert_eq!(o["deliveries"][0]["trackingCode"], "T1");
        delivery(&mut o, &json!({"trackingUrl":""}), "delivered").unwrap();
        assert!(o["deliveries"][0]["trackingUrl"].is_null());
        let mut booked = json!({"deliveries":[{"state":"open","booking":{"id":"b"}}]});
        assert!(delivery(&mut booked, &json!({}), "shipped").is_err());
        assert!(delivery(&mut json!({"deliveries":[]}), &json!({}), "shipped").is_err());
    }
    #[test]
    fn cancellation_needs_open_money_and_deliveries() {
        assert!(cancellation_blocker(&json!({"payment":{"provider":"manual","state":"pending"},"deliveries":[{"state":"open"}]})).is_none());
        assert!(
            cancellation_blocker(&json!({"payment":{"provider":"manual","state":"paid"}}))
                .is_some()
        );
        assert!(
            cancellation_blocker(&json!({"payment":{"provider":"stripe","state":"pending"}}))
                .is_some()
        );
        assert!(cancellation_blocker(&json!({"payment":{"provider":"manual","state":"pending"},"deliveries":[{"state":"shipped"}]})).is_some());
    }
}
