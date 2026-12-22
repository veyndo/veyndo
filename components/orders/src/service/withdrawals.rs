//! What the review of a withdrawal means for the order it is about: a declined one is documented, an accepted one cancels the order or takes its goods back.
use crate::domain::order_workflow::{admitted_edge, external, guard};
use crate::domain::shown_facts::shown;
use crate::ports::kernel;
use crate::service::kernel_lifecycle::{self as lifecycle, Withdrawal};
use crate::service::transitions::{accepted_machine, cancel_withdrawn};
use crate::store::machine::machine_conn;
use crate::store::order_mutation::{Tx, lock_data};
use crate::store::references::{Linked, find_by_reference};
use crate::types::order_document::{DeliveryControl, OrderControl};
use serde_json::{Value, json};
use veyndo_core::document::view;
use veyndo_core::{RequestContext, Result, conflict};

/// The decision of the reviewer about one filed withdrawal.
#[derive(Clone, Copy, Debug)]
pub struct Reviewed<'a> {
    /// The id of the consumer request.
    pub request: &'a str,
    /// The order number or id the reviewer matched it with.
    pub reference: &'a str,
    /// `completed` accepts the withdrawal, `declined` refuses it, any other state decides nothing.
    pub state: &'a str,
    pub reviewer: &'a str,
}

/// Whether any parcel of the order left the shop.
fn on_the_way(order: &Value) -> bool {
    view::<OrderControl>(order)
        .deliveries
        .as_array()
        .is_some_and(|parcels| {
            parcels
                .iter()
                .any(|parcel| view::<DeliveryControl>(parcel).state != "open")
        })
}

/// Carries a review over to its order inside the caller's transaction.
///
/// An accepted withdrawal ends the contract once. An order nobody paid is cancelled where its lifecycle allows it. Where
/// paid money stands in the way, the open promises are released and the refund stays owed. Goods that were on their way
/// are recorded as back either way. While the buyer can still pay at a provider, the withdrawal is not accepted.
pub async fn review(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    tenant: &str,
    reviewed: Reviewed<'_>,
) -> Result<Linked> {
    let linked = find_by_reference(&mut *tx, tenant, reviewed.reference)
        .await?
        .ok_or_else(|| conflict("No order matches the reference of this withdrawal"))?;
    let id = linked.order.as_str();
    let event = match reviewed.state {
        "completed" => "withdrawal.accepted",
        "declined" => "withdrawal.declined",
        _ => return Ok(linked),
    };
    let order = lock_data(&mut *tx, tenant, id)
        .await?
        .ok_or_else(|| conflict("Order not found"))?;
    kernel()?.ensure_agreement(&mut *tx, tenant, &order).await?;
    let evidence = json!({"requestId": reviewed.request, "reviewedBy": reviewed.reviewer});
    let key = format!("{event}:{}", reviewed.request);
    let noted = lifecycle::noted(&mut *tx, tenant, id, event, evidence.clone(), &key).await?;
    if reviewed.state != "completed" || noted == Some(false) {
        return Ok(linked);
    }
    let withdrawal = Withdrawal {
        id: reviewed.request,
        evidence,
    };
    let goods_back = on_the_way(&order);
    if cancellable(&mut *tx, tenant, &order, goods_back).await? {
        let request = (&order, reviewed.request);
        cancel_withdrawn(&mut *tx, h, (tenant, id), request, goods_back).await?;
        if goods_back {
            lifecycle::returned(&mut *tx, tenant, id, withdrawal, 0).await?;
        }
        return Ok(linked);
    }
    if awaits_payment(&order)? {
        return Err(conflict(
            "The payment of this order is still open. Cancel it before you accept the withdrawal",
        ));
    }
    lifecycle::withdrawn(&mut *tx, tenant, &order, withdrawal, goods_back).await?;
    Ok(linked)
}

/// Whether the buyer can still pay the order at a provider. Its contract cannot end while that money may arrive.
fn awaits_payment(order: &Value) -> Result<bool> {
    let shown = shown(order);
    let unpaid = !shown.ended && shown.captured_minor == 0;
    Ok(unpaid && external(order) && lifecycle::price(order)?.0 > 0)
}

/// Whether the order's own lifecycle offers its cancellation right now, once shipped goods are back.
async fn cancellable(
    tx: &mut Tx<'_>,
    tenant: &str,
    order: &Value,
    goods_back: bool,
) -> Result<bool> {
    let (machine, revision) = machine_conn(&mut *tx, tenant).await?;
    let (machine, _) = accepted_machine(order, machine, revision)?;
    let state = view::<OrderControl>(order).state;
    let state = state.as_str().unwrap_or("placed");
    Ok(admitted_edge(&machine, state, "cancelled", None).is_some()
        && guard(order, &machine, "order", "cancelled")
            .is_none_or(|reason| goods_back && reason == "returnFirst"))
}

#[cfg(test)]
mod tests {
    use super::{awaits_payment, on_the_way};
    use serde_json::json;

    #[test]
    fn a_payment_that_may_still_arrive_holds_up_the_end_of_the_contract() {
        for (state, provider, payment, minor, waits) in [
            ("placed", "cards", "ready", 1000, true),
            ("placed", "cards", "authorized", 1000, true),
            ("placed", "cards", "captured", 1000, false),
            ("cancelled", "cards", "cancelled", 1000, false),
            ("placed", "cards", "pending", 0, false),
            // The shop itself says whether a manual payment arrived.
            ("placed", "manual", "pending", 1000, false),
        ] {
            let order = json!({"state":state,"payment":{"provider":provider,"state":payment},"money":{"minor":minor,"currency":{"code":"EUR"}}});
            assert_eq!(awaits_payment(&order).unwrap(), waits, "{order}");
        }
    }

    #[test]
    fn goods_come_back_only_once_a_parcel_left() {
        for (parcels, left) in [
            (json!([{"state":"open"}]), false),
            (json!([{"state":"open"},{"state":"shipped"}]), true),
            (json!([{"state":"delivered"}]), true),
            (json!([]), false),
            (json!(null), false),
        ] {
            assert_eq!(on_the_way(&json!({ "deliveries": parcels })), left);
        }
    }
}
