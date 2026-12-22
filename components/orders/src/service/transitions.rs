//! The one way an order, its payment or a delivery changes state: the accepted lifecycle and the business guards decide, and the kernel agreement records it in the same transaction.
use crate::domain::open_obligations::{is_unfinished, refusal};
use crate::domain::order_fields::order_fields;
use crate::domain::order_machine::{MachineEdge, OrderMachine};
use crate::domain::order_patches::{Revised, Stated, strip_cart_token};
use crate::domain::order_transitions::{cancellation_blocker, delivery, payment};
use crate::domain::order_workflow::{admitted_edge, finishes, guard, settles_payment};
use crate::ports::kernel;
use crate::service::kernel_lifecycle as lifecycle;
use crate::store::machine::machine_conn;
use crate::store::order_mutation::{self, Tx};
use crate::types::events::StateChanged;
use crate::types::order_document::OrderControl;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::document_slot::field;
use veyndo_core::model_contract::error as contract;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, conflict};
use veyndo_identity::permit;
use veyndo_kernel::verified_kernel;

/// The machine the order was accepted under, or the shop's current one.
pub(crate) fn accepted_machine(
    o: &Value,
    fallback: OrderMachine,
    revision: i64,
) -> Result<(OrderMachine, i64)> {
    veyndo_app_model::native_lifecycle_snapshot::order_machine(o, fallback, revision)
        .map_err(contract)
}
/// Why the current actor and facts refuse this edge, if they do.
fn reason(h: &RequestContext, edge: &MachineEdge, o: &Value) -> Option<&'static str> {
    veyndo_app_model::native_lifecycle::reason(edge, o, |p| permit(h, p).is_ok())
}

/// A requested order, payment or delivery transition at the revision it was shown.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct TransitionRequest {
    #[serde(deserialize_with = "lenient")]
    pub request_key: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub revision: Option<u64>,
    #[serde(deserialize_with = "lenient")]
    pub state: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub kind: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub action: Option<String>,
    tracking_code: Value,
    tracking_url: Value,
    delivery_index: Value,
}

/// Moves the order itself along an admitted edge: the guards decide, an ended order gives everything back,
/// and only an order without open obligations is completed or reaches another final state.
async fn move_order(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (t, id): (&str, &str),
    (machine, edge): (&OrderMachine, &MachineEdge),
    from: &Value,
    o: &mut Value,
    goods_back: bool,
) -> Result<()> {
    let target = edge.to.as_str();
    let native = guard(o, machine, "order", target)
        .filter(|reason| !(goods_back && *reason == "returnFirst"));
    let policy = reason(h, edge, o);
    // What an unfinished order still owes is named by its agreement.
    let finishing = finishes(machine, target);
    let unfinished = finishing && native.is_some_and(is_unfinished);
    if !verified_kernel::native_lifecycle_admissible(
        native.is_none() || unfinished,
        policy != Some("lifecyclePermission"),
        policy != Some("lifecycleGuard"),
    ) {
        if policy == Some("lifecyclePermission") {
            return Err(Error(StatusCode::FORBIDDEN, "lifecyclePermission".into()));
        }
        let refused = native.filter(|_| !unfinished).or(policy);
        return Err(conflict(refused.unwrap_or("Invalid order transition")));
    }
    if target == "cancelled" {
        cancel(tx, h, (t, id), from, o, goods_back).await?;
    }
    if finishing {
        complete(tx, (t, id), from, o, native).await?;
    }
    merge(o, Stated { state: target })
}

/// Ends the order: stock, company budget, time windows and the open receivable are free again. Goods that were shipped
/// and came back are not sellable by themselves; the shop puts them into stock once it has seen them.
async fn cancel(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (t, id): (&str, &str),
    from: &Value,
    o: &mut Value,
    goods_back: bool,
) -> Result<()> {
    if !goods_back && let Some(reason) = cancellation_blocker(o) {
        return Err(conflict(reason));
    }
    kernel()?.ensure_agreement(&mut *tx, t, from).await?;
    if lifecycle::lent_out(&mut *tx, t, id).await? {
        return Err(conflict("returnFirst"));
    }
    if view::<OrderControl>(from).b2b.is_some() {
        crate::ports::budgets()?.release(&mut *tx, h, t, id).await?;
    }
    if !goods_back {
        crate::ports::reservations()?
            .release(&mut *tx, t, id)
            .await?;
    }
    let currency = lifecycle::price(from)?.1;
    lifecycle::ended(&mut *tx, t, id, &currency, "cancelled").await?;
    merge(field(o, "payment")?, Stated { state: "cancelled" })
}

/// Completes an order that owes nothing any more. An authorized payment of the simulated provider is captured
/// here; every other payment was settled before.
async fn complete(
    tx: &mut Tx<'_>,
    (t, id): (&str, &str),
    from: &Value,
    o: &mut Value,
    native: Option<&'static str>,
) -> Result<()> {
    kernel()?.ensure_agreement(&mut *tx, t, from).await?;
    if native.is_none() && settles_payment(o) {
        merge(field(o, "payment")?, Stated { state: "paid" })?;
        lifecycle::paid(&mut *tx, t, id, o, ("completion", "simulated")).await?;
    }
    let open = lifecycle::open_obligations(&mut *tx, t, id).await?;
    if !open.is_empty() {
        return Err(refusal(&open));
    }
    native.map_or(Ok(()), |reason| Err(conflict(reason)))
}

/// An order after its change, and the lifecycle it was accepted under.
pub struct Applied {
    pub order: Value,
    pub machine: OrderMachine,
    pub machine_revision: i64,
}

/// Applies the transition `body` asks for inside the caller's transaction. `request_key` names the request in the audit trail.
pub async fn apply(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (t, id): (&str, &str),
    body: &Value,
    request_key: Option<&str>,
) -> Result<Applied> {
    change(tx, h, (t, id), body, request_key, false).await
}

/// Cancels an order under a withdrawal the shop accepted. `goods_back`: what was shipped came back, so it no longer
/// stands in the way.
pub(crate) async fn cancel_withdrawn(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (t, id): (&str, &str),
    (order, request): (&Value, &str),
    goods_back: bool,
) -> Result<()> {
    let revision = view::<OrderControl>(order).revision;
    let body = json!({"kind":"order","state":"cancelled","revision":revision});
    change(tx, h, (t, id), &body, Some(request), goods_back)
        .await
        .map(drop)
}

async fn change(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (t, id): (&str, &str),
    body: &Value,
    request_key: Option<&str>,
    goods_back: bool,
) -> Result<Applied> {
    let input: TransitionRequest = view(body);
    let mut o: Value = order_mutation::lock_data(&mut *tx, t, id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Order not found".into()))?;
    // The stored order before this transition, for history and events.
    let from = o.clone();
    let before: OrderControl = view(&from);
    let (machine, machine_revision) = machine_conn(&mut *tx, t).await?;
    let (machine, machine_revision) = accepted_machine(&o, machine, machine_revision)?;
    let revision = before.revision.as_i64().unwrap_or(1);
    if !verified_kernel::revision_admissible(
        u64::try_from(revision).unwrap_or(0),
        input.revision.unwrap_or(0),
    ) {
        return Err(conflict("Order revision changed"));
    }
    let target = input.state.as_deref().ok_or(bad("State required"))?;
    let kind = input.kind.as_deref().ok_or(bad("Kind required"))?;
    let index = usize::try_from(input.delivery_index.as_u64().unwrap_or(0)).unwrap_or(usize::MAX);
    match kind {
        "order" => {
            let edge = admitted_edge(
                &machine,
                before.state.as_str().unwrap_or("placed"),
                target,
                input.action.as_deref(),
            )
            .ok_or(conflict("Invalid order transition"))?;
            let along = (&machine, edge);
            move_order(&mut *tx, h, (t, id), along, &from, &mut o, goods_back).await?;
        }
        "payment" => {
            if let Some(reason) = guard(&o, &machine, kind, target) {
                return Err(conflict(reason));
            }
            payment(&mut o, &machine, target)?;
            kernel()?.ensure_agreement(&mut *tx, t, &from).await?;
            let key = format!("manual:{}", revision + 1);
            lifecycle::paid(&mut *tx, t, id, &o, (&key, "merchant")).await?;
        }
        "delivery" => {
            if let Some(reason) = guard(&o, &machine, kind, target) {
                return Err(conflict(reason));
            }
            delivery(&mut o, body, target)?;
            kernel()?.ensure_agreement(&mut *tx, t, &from).await?;
            lifecycle::parcel(&mut *tx, t, id, &o, index, revision + 1).await?;
        }
        _ => return Err(bad("Kind must be payment or delivery")),
    }
    merge(
        &mut o,
        Revised {
            revision: revision + 1,
        },
    )?;
    order_fields(&mut o);
    let event_kind = match kind {
        "order" => "order.state_changed",
        "payment" => "payment.state_changed",
        _ => "delivery.state_changed",
    };
    let mut event_order = o.clone();
    strip_cart_token(&mut event_order)?;
    let from_state = if kind == "order" {
        before.state.clone()
    } else if kind == "payment" {
        before.payment.state.clone()
    } else {
        before.delivery(index).state
    };
    order_mutation::persist(&mut *tx, t, h, &mut o, order_mutation::Audit {
        kind:"transition",
        data:json!({"kind":kind,"state":target,"revision":revision+1,"trackingCode":input.tracking_code,"trackingUrl":input.tracking_url,"deliveryIndex":input.delivery_index,"requestKey":request_key,"lifecycle":if kind=="order" {machine.transitions.iter().find(|e|e.to==target && e.from==before.state).and_then(|e|e.policy.as_ref())} else {None}}),
        event_kind,
        event:StateChanged{order_id:id,kind,from:from_state.as_str(),state:target,revision:revision+1,request_key,order:event_order},
    }).await?;
    Ok(Applied {
        order: o,
        machine,
        machine_revision,
    })
}
