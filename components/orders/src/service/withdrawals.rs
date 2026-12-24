//! What the review of a withdrawal means for the order it is about: a declined one is documented, an accepted one keeps its goods in the shop or takes them back, returns the money and ends an order nothing is left of.
use crate::domain::access_unlock::unlocks;
use crate::domain::order_patches::Revised;
use crate::domain::order_workflow::{admitted_edge, external};
use crate::domain::returns::{
    Quantity, Return, Taken, Wanted, accepted_again, divide, given_back, take, wholly_withdrawn,
};
use crate::domain::shown_facts::shown;
use crate::ports::{EndingPart, Leaving, booked_total, kernel};
use crate::service::access;
use crate::service::goods_back::shelve;
use crate::service::kernel_lifecycle::{self as lifecycle, Receipt};
use crate::service::return_steps;
use crate::service::transitions::{Applied, accepted_machine, cancel_withdrawn};
use crate::store::machine::machine_conn;
use crate::store::order_mutation::{self, Audit, Tx, lock_data};
use crate::store::references::{Linked, find_by_reference};
use crate::types::events::ReturnChanged;
use crate::types::order_document::OrderControl;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::{RequestContext, Result, conflict};
use veyndo_kernel::obligation_dag::ObligationState;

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
    /// The withdrawn pieces; without any the withdrawal covers everything that is left of the order.
    pub positions: &'a [Quantity],
    /// Whether the goods that had left are back already.
    pub goods_received: bool,
}

impl<'a> Reviewed<'a> {
    fn wanted(&self) -> Wanted<'a> {
        Wanted {
            id: self.request,
            positions: self.positions,
            parts: &[],
            goods_received: self.goods_received,
            from_buyer: false,
            restock: None,
        }
    }
}

/// A part of a composed order that the merchant ends.
#[derive(Clone, Copy, Debug)]
pub struct Ended<'a> {
    pub part: &'a str,
    /// The revision of the order the merchant saw.
    pub revision: u64,
    pub by: &'a str,
}

/// What a withdrawal did to an order.
#[derive(Clone, Debug)]
pub struct Withdrawn {
    /// The order as it was before.
    pub before: Value,
    pub order: Value,
    pub entry: Return,
    /// The parts of its offer that ended with it.
    pub parts: Vec<EndingPart>,
}

/// Carries a review over to its order inside the caller's transaction.
///
/// An accepted withdrawal counts once; accepting it again with other pieces is refused. Goods that are still in the shop stay there: their parcels can no longer leave.
/// Goods that are out have to come back, and the refund stays owed until it was paid. An order nothing is left of is
/// cancelled as soon as its goods are back and its money was returned. While the buyer can still pay at a provider,
/// the withdrawal is not accepted.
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
    if reviewed.state != "completed" {
        return Ok(linked);
    }
    if noted == Some(false) {
        accepted_again(&order, reviewed.wanted())?;
        return Ok(linked);
    }
    let leaving = Leaving::Articles(reviewed.positions);
    accept(
        tx,
        h,
        (tenant, id),
        order,
        (reviewed.wanted(), leaving),
        evidence,
    )
    .await?;
    conclude(tx, h, (tenant, id)).await?;
    Ok(linked)
}

/// Ends one part of a composed order for the merchant, like an accepted withdrawal of everything that is left of it: what
/// belongs to it goes along, its money goes back, and an order nothing is left of is cancelled once that is done.
pub async fn end_part(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (tenant, id): (&str, &str),
    ended: Ended<'_>,
) -> Result<Withdrawn> {
    let order = lock_data(&mut *tx, tenant, id)
        .await?
        .ok_or_else(|| conflict("Order not found"))?;
    let revision = view::<OrderControl>(&order).revision.as_i64().unwrap_or(1);
    if u64::try_from(revision).unwrap_or(0) != ended.revision {
        return Err(conflict("Order revision changed"));
    }
    if shown(&order).ended {
        return Err(conflict("The order is over already"));
    }
    kernel()?.ensure_agreement(&mut *tx, tenant, &order).await?;
    let request = format!("{id}:{}", ended.part);
    let wanted = Wanted {
        id: &request,
        positions: &[],
        parts: &[],
        goods_received: false,
        from_buyer: false,
        restock: None,
    };
    let evidence = json!({"part": ended.part, "reviewedBy": ended.by});
    let leaving = Leaving::Part(ended.part);
    let done = accept(
        tx,
        h,
        (tenant, id),
        order,
        (wanted, leaving),
        evidence.clone(),
    )
    .await?;
    let done = done.ok_or_else(|| conflict("Nothing is left of this part of the order"))?;
    let event = "withdrawal.accepted";
    let key = format!("{event}:{request}");
    lifecycle::noted(&mut *tx, tenant, id, event, evidence, &key).await?;
    conclude(tx, h, (tenant, id)).await?;
    Ok(done)
}

/// Takes the withdrawn goods and parts out of the order, ends the access they or a whole contract gave and opens what still
/// has to come back; goods that are back already go into the stock as far as they were named for it. An order the buyer
/// owes nothing for any more is paid, so the access that waited for it starts. `None` when everything was withdrawn already.
pub(super) async fn accept(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (tenant, id): (&str, &str),
    mut order: Value,
    (mut wanted, leaving): (Wanted<'_>, Leaving<'_>),
    evidence: Value,
) -> Result<Option<Withdrawn>> {
    if awaits_payment(&order)? {
        return Err(conflict(
            "The payment of this order is still open. Collect it in full or cancel it before you accept the withdrawal",
        ));
    }
    let ended = shown(&order).ended;
    let owed = !unlocks(&order);
    let parts = match leaving {
        Leaving::Articles([]) => Vec::new(),
        some => (kernel()?.ending_parts(&mut *tx, tenant, &order, some)).await?,
    };
    let whole_parts: Vec<String> = (parts.iter().filter(|one| one.refunded))
        .flat_map(|one| one.articles.iter().cloned())
        .collect();
    wanted.parts = &whole_parts;
    let before = order.clone();
    let Some(taken) = take(&mut order, wanted)? else {
        return Ok(None);
    };
    let whole = taken.entry.whole;
    if whole && lifecycle::lent_out(&mut *tx, tenant, id).await?
        || !whole && parts.iter().any(|one| one.out)
    {
        return Err(conflict("returnFirst"));
    }
    if !whole {
        // Before the money: a waived price can pay the order, and that starts the access that waits.
        kernel()?.stop_access(&mut *tx, tenant, id, &parts).await?;
    }
    let entry = waive(tx, (tenant, id), &mut order, &taken).await?;
    // The cancellation of an order that is over freed what never left.
    let free: &[Quantity] = if ended { &[] } else { &taken.free };
    shelve(&mut *tx, (tenant, id), free, entry.sellable()).await?;
    let currency = lifecycle::price(&order)?.1;
    if entry.refund_minor > 0 || !entry.coming.is_empty() {
        return_steps::open(&mut *tx, tenant, id, (&entry, &currency), evidence).await?;
    }
    // A step that settles below can start access, which depends on what the stored order says about its withdrawals.
    record(tx, h, tenant, &mut order, &entry).await?;
    if !ended && !entry.whole {
        lifecycle::parcels_settled(&mut *tx, tenant, id, &order, &entry.id).await?;
        let kept: Vec<&str> = (parts.iter().flat_map(|one| &one.kept))
            .map(String::as_str)
            .collect();
        lifecycle::never_left(&mut *tx, (tenant, id), &currency, Some(&kept)).await?;
        kernel()?.end_parts(&mut *tx, tenant, id, &parts).await?;
    }
    if owed && unlocks(&order) {
        access::unlock(&mut *tx, tenant, id).await?;
    }
    Ok(Some(Withdrawn {
        before,
        order,
        entry,
        parts,
    }))
}

/// Waives what the buyer has not paid of the withdrawn goods yet; what was paid goes back. A withdrawal of everything
/// that is left also releases every other promise of the order.
async fn waive(
    tx: &mut Tx<'_>,
    (tenant, id): (&str, &str),
    order: &mut Value,
    taken: &Taken,
) -> Result<Return> {
    let booked = kernel()?.booked_money(&mut *tx, tenant, id).await?;
    let total = |event: &str| booked_total(&booked, event);
    let paid_minor = total("capture") - total("void");
    let promised_minor = return_steps::promised(&mut *tx, tenant, id, paid_minor).await?;
    let due_minor = shown(order).due_minor;
    let open_minor = if shown(order).ended {
        0
    } else {
        due_minor - paid_minor
    };
    let entry = divide(order, taken, (open_minor, paid_minor, promised_minor))?;
    let currency = lifecycle::price(order)?.1;
    if entry.whole {
        lifecycle::ended(&mut *tx, tenant, id, &currency, &entry.id).await?;
    } else if entry.credit_minor > 0 {
        let receipt = Receipt {
            key: &entry.id,
            amount_minor: entry.credit_minor,
            currency: &currency,
            source: "withdrawal",
        };
        lifecycle::credited(&mut *tx, tenant, id, receipt).await?;
    }
    Ok(entry)
}

/// Stores the order with its changed withdrawal and publishes the change.
pub(crate) async fn record(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    tenant: &str,
    order: &mut Value,
    entry: &Return,
) -> Result<()> {
    let control: OrderControl = view(order);
    let revision = control.revision.as_i64().unwrap_or(1) + 1;
    merge(&mut *order, Revised { revision })?;
    let id = view::<Identity>(order).id;
    let audit = Audit {
        kind: "return",
        data: json!({"kind": "return", "state": entry.state, "revision": revision, "returnId": entry.id,
            "whole": entry.whole, "positions": entry.positions, "coming": entry.coming, "restocked": entry.restocked,
            "refundMinor": entry.refund_minor}),
        event_kind: "order.return_changed",
        event: ReturnChanged {
            order_id: &id,
            return_id: &entry.id,
            state: &entry.state,
            whole: entry.whole,
            positions: json!(entry.positions),
            coming: json!(entry.coming),
            refund_minor: entry.refund_minor,
            revision,
            restocked: entry.restocked.as_ref().map(|pieces| json!(pieces)),
        },
    };
    order_mutation::persist(tx, tenant, h, order, audit).await
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct Identity {
    id: String,
}

/// Cancels an order whose whole contract was withdrawn, once its goods are back and its money was returned. The order
/// after that; `None` while something is missing or its lifecycle has no way to be cancelled.
pub async fn conclude(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (tenant, id): (&str, &str),
) -> Result<Option<Applied>> {
    let Some(order) = lock_data(&mut *tx, tenant, id).await? else {
        return Ok(None);
    };
    if !given_back(&order) || shown(&order).ended {
        return Ok(None);
    }
    let (machine, revision) = machine_conn(&mut *tx, tenant).await?;
    let (machine, _) = accepted_machine(&order, machine, revision)?;
    let state = view::<OrderControl>(&order).state;
    let state = state.as_str().unwrap_or("placed");
    if admitted_edge(&machine, state, "cancelled", None).is_none() {
        return Ok(None);
    }
    let agreement = kernel()?
        .rebuild_order_projection(&mut *tx, tenant, id)
        .await?;
    let owes = agreement.is_some_and(|agreement| {
        agreement.obligations.iter().any(|(_, node)| {
            matches!(
                node.state,
                ObligationState::Ready | ObligationState::Pending
            )
        })
    });
    if owes {
        return Ok(None);
    }
    cancel_withdrawn(tx, h, (tenant, id), &order)
        .await
        .map(Some)
}

/// Whether an accepted withdrawal ended the whole contract of an order. Its goods or its money may still be on their way.
pub async fn ended_contract(tx: &mut Tx<'_>, tenant: &str, id: &str) -> Result<bool> {
    let order = lock_data(&mut *tx, tenant, id).await?;
    Ok(order.is_some_and(|order| wholly_withdrawn(&order)))
}

/// What the payment of an order says about money that was authorized and not collected yet.
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct Collected {
    #[serde(deserialize_with = "lenient")]
    payment: Collection,
}

#[derive(serde::Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Collection {
    #[serde(deserialize_with = "lenient")]
    can_capture_more: bool,
}

/// Whether money of the order can still arrive from a provider: the buyer has not paid yet, or the shop may collect
/// more of an authorization. The withdrawal waives what is unpaid, so it is not accepted while that amount may arrive.
pub(super) fn awaits_payment(order: &Value) -> Result<bool> {
    let shown = shown(order);
    let more = view::<Collected>(order).payment.can_capture_more;
    let unpaid = !shown.ended && (shown.captured_minor == 0 || more);
    Ok(unpaid && external(order) && lifecycle::price(order)?.0 > 0)
}

#[cfg(test)]
mod tests {
    use super::awaits_payment;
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
    fn the_rest_of_an_authorization_is_collected_or_released_first() {
        for (more, waits) in [(true, true), (false, false)] {
            let order = json!({"state":"placed","money":{"minor":5000,"currency":{"code":"EUR"}},
                "payment":{"provider":"cards","state":"partially_captured","capturedMinor":1000,"canCaptureMore":more}});
            assert_eq!(awaits_payment(&order).unwrap(), waits, "{order}");
        }
    }
}
