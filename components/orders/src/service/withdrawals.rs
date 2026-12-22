//! What the review of a withdrawal means for the order it is about: a declined one is documented, an accepted one cancels the order or takes its goods back.
use crate::domain::order_workflow::{admitted_edge, guard};
use crate::ports::kernel;
use crate::service::kernel_lifecycle::{self as lifecycle, Withdrawal};
use crate::service::transitions::{accepted_machine, apply};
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
/// Goods that are on their way come back: the return and its refund become obligations of the order. Otherwise the
/// order is cancelled where its lifecycle allows it. Where captured money or a provider stands in the way, the
/// promises of the order are released and only the refund stays open.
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
    lifecycle::noted(&mut *tx, tenant, id, event, evidence.clone(), &key).await?;
    if reviewed.state != "completed" {
        return Ok(linked);
    }
    let withdrawal = Withdrawal {
        id: reviewed.request,
        evidence,
    };
    if on_the_way(&order) {
        lifecycle::returned(&mut *tx, tenant, id, withdrawal).await?;
    } else if cancellable(&mut *tx, tenant, &order).await? {
        let revision = view::<OrderControl>(&order).revision;
        let body = json!({"kind":"order","state":"cancelled","revision":revision});
        apply(&mut *tx, h, (tenant, id), &body, Some(reviewed.request)).await?;
    } else {
        lifecycle::withdrawn(&mut *tx, tenant, &order, withdrawal).await?;
    }
    Ok(linked)
}

/// Whether the order's own lifecycle offers its cancellation right now.
async fn cancellable(tx: &mut Tx<'_>, tenant: &str, order: &Value) -> Result<bool> {
    let (machine, revision) = machine_conn(&mut *tx, tenant).await?;
    let (machine, _) = accepted_machine(order, machine, revision)?;
    let state = view::<OrderControl>(order).state;
    let state = state.as_str().unwrap_or("placed");
    Ok(admitted_edge(&machine, state, "cancelled", None).is_some()
        && guard(order, &machine, "order", "cancelled").is_none())
}

#[cfg(test)]
mod tests {
    use super::on_the_way;
    use serde_json::json;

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
