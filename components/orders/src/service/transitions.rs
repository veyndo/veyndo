//! The one way an order, its payment or a delivery changes state: the accepted lifecycle and the business guards decide, and the kernel agreement records it in the same transaction.
use crate::domain::open_obligations::{COMPLETED, is_unfinished, refusal};
use crate::domain::order_fields::order_fields;
use crate::domain::order_machine::{MachineEdge, OrderMachine};
use crate::domain::order_patches::{Revised, Stated, strip_cart_token};
use crate::domain::order_transitions::{
    HAND_OVER, cancellation_blocker, delivery, payment, refund, take_along,
};
use crate::domain::order_workflow::{
    admitted_edge, finishes, guard, open_way, settles_payment, terminal,
};
use crate::domain::returns::at_home;
use crate::domain::shown_facts::shown;
use crate::ports::kernel;
use crate::service::kernel_lifecycle::{self as lifecycle, Receipt};
use crate::service::{goods_back, withdrawals};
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

/// Why an order ends: somebody asked for it, or its whole contract was withdrawn and everything is back.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ending {
    Asked,
    Withdrawn,
}

/// A requested order, payment, delivery or return transition at the revision it was shown.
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
    /// What the shop paid back without a provider.
    #[serde(deserialize_with = "lenient")]
    amount_minor: Option<i64>,
    /// The return whose goods are back or go into the stock. `domain::goods_back` reads what else such a step names.
    #[serde(deserialize_with = "lenient")]
    return_id: Option<String>,
    preview: Value,
}

impl TransitionRequest {
    /// Whether the caller only asks what the step would do. A flag that is neither left out nor true or false is refused,
    /// because the step would otherwise be taken.
    pub fn is_preview(&self) -> Result<bool> {
        match self.preview {
            Value::Null => Ok(false),
            Value::Bool(asked) => Ok(asked),
            _ => Err(bad("preview must be true or false")),
        }
    }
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
    ending: Ending,
) -> Result<()> {
    let target = edge.to.as_str();
    // The end of a withdrawn contract is a fact and no request somebody needs a right for.
    let asked = ending == Ending::Asked;
    let native = guard(o, machine, "order", target).filter(|_| asked);
    let policy = reason(h, edge, o).filter(|_| asked);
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
        cancel(tx, h, (t, id), from, o, ending).await?;
    }
    if finishing {
        complete(tx, (t, id), from, o, native).await?;
    }
    merge(o, Stated { state: target })
}

/// Ends the order: stock, company budget, time windows and the open receivable are free again. Goods that were shipped
/// and came back are not sellable by themselves; the shop puts them into stock once it has seen them. A withdrawal
/// freed the goods that never left when it was accepted.
async fn cancel(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (t, id): (&str, &str),
    from: &Value,
    o: &mut Value,
    ending: Ending,
) -> Result<()> {
    if ending == Ending::Asked
        && let Some(reason) = cancellation_blocker(o)
    {
        return Err(conflict(reason));
    }
    kernel()?.ensure_agreement(&mut *tx, t, from).await?;
    if lifecycle::lent_out(&mut *tx, t, id).await? {
        return Err(conflict("returnFirst"));
    }
    if view::<OrderControl>(from).b2b.is_some() {
        crate::ports::budgets()?.release(&mut *tx, h, t, id).await?;
    }
    if ending == Ending::Asked {
        let stock = crate::ports::reservations()?;
        match at_home(from) {
            None => stock.release(&mut *tx, t, id).await?,
            Some(free) => drop(stock.release_part(&mut *tx, t, id, &free).await?),
        }
    }
    let currency = lifecycle::price(from)?.1;
    lifecycle::ended(&mut *tx, t, id, &currency, "cancelled").await?;
    // Money that arrived and went back stays on record.
    if shown(from).captured_minor > 0 {
        return Ok(());
    }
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
    let input: TransitionRequest = view(body);
    let handed =
        input.kind.as_deref() == Some("delivery") && input.action.as_deref() == Some(HAND_OVER);
    let mut applied = if handed {
        let done = hand_over(tx, h, (t, id), Some(&input), request_key).await?;
        done.ok_or(conflict("Invalid delivery transition"))?
    } else {
        change(tx, h, (t, id), body, request_key, Ending::Asked).await?
    };
    if input.kind.as_deref() == Some("return")
        && let Some(amount_minor) = goods_back::paid_out(tx, (t, id), body, &applied.order).await?
    {
        let revision = view::<OrderControl>(&applied.order).revision;
        let refund = json!({"kind":"payment","state":"refunded","amountMinor":amount_minor,"revision":revision});
        applied = change(tx, h, (t, id), &refund, request_key, Ending::Asked).await?;
    }
    // The last goods or the last money of a withdrawn contract end its order.
    let ended = withdrawals::conclude(tx, h, (t, id)).await?;
    Ok(ended.unwrap_or(applied))
}

/// Cancels an order whose withdrawn goods are back and whose money was returned.
pub(crate) async fn cancel_withdrawn(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (t, id): (&str, &str),
    order: &Value,
) -> Result<Applied> {
    let revision = view::<OrderControl>(order).revision;
    let body = json!({"kind":"order","state":"cancelled","revision":revision});
    change(tx, h, (t, id), &body, None, Ending::Withdrawn).await
}

/// Hands the goods of a register sale that was just paid to the buyer, who stands at the till. The changed order, or `None`
/// when nothing changed: the order is no register sale, is not paid, waits for a risk review or was handed over before.
pub async fn taken_along(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (t, id): (&str, &str),
) -> Result<Option<Value>> {
    let handed = hand_over(tx, h, (t, id), None, None).await?;
    Ok(handed.map(|applied| applied.order))
}

/// The one hand-over of a register sale, by its payment or by the merchant (`asked`). It completes the order when it then
/// owes nothing any more and its lifecycle leads there without a rule of an app.
async fn hand_over(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (t, id): (&str, &str),
    asked: Option<&TransitionRequest>,
    request_key: Option<&str>,
) -> Result<Option<Applied>> {
    let Some(from) = order_mutation::lock_data(&mut *tx, t, id).await? else {
        return Ok(None);
    };
    let (machine, machine_revision) = machine_conn(&mut *tx, t).await?;
    let (machine, machine_revision) = accepted_machine(&from, machine, machine_revision)?;
    let before: OrderControl = view(&from);
    let state = before.state.as_str().unwrap_or("placed").to_owned();
    let revision = before.revision.as_i64().unwrap_or(1);
    if let Some(input) = asked {
        shown_revision(revision, input)?;
    }
    let mut o = from.clone();
    if terminal(&machine, &state) || !take_along(&mut o, asked.is_some())? {
        return Ok(None);
    }
    let revision = revision + 1;
    kernel()?.ensure_agreement(&mut *tx, t, &from).await?;
    lifecycle::taken_along(&mut *tx, t, id, &o, revision).await?;
    merge(&mut o, Revised { revision })?;
    order_fields(&mut o);
    let mut event_order = o.clone();
    strip_cart_token(&mut event_order)?;
    let audit = order_mutation::Audit {
        kind: "transition",
        data: json!({"kind":"delivery","state":"delivered","revision":revision,"takenAlong":true,"requestKey":request_key}),
        event_kind: "delivery.state_changed",
        event: StateChanged {
            order_id: id,
            kind: "delivery",
            from: Some("open"),
            state: "delivered",
            revision,
            request_key,
            order: event_order,
        },
    };
    order_mutation::persist(&mut *tx, t, h, &mut o, audit).await?;
    let ready = guard(&o, &machine, "order", COMPLETED).is_none()
        && lifecycle::open_obligations(&mut *tx, t, id)
            .await?
            .is_empty();
    let way = open_way(&machine, &state, COMPLETED).filter(|_| ready);
    for edge in way.unwrap_or_default() {
        let revision = view::<OrderControl>(&o).revision;
        let step = json!({"kind":"order","state":edge.to,"action":edge.id,"revision":revision});
        o = change(tx, h, (t, id), &step, None, Ending::Asked)
            .await?
            .order;
    }
    Ok(Some(Applied {
        order: o,
        machine,
        machine_revision,
    }))
}

/// Refuses a step the member chose on an order that has changed since.
fn shown_revision(revision: i64, input: &TransitionRequest) -> Result<()> {
    let current = u64::try_from(revision).unwrap_or(0);
    if verified_kernel::revision_admissible(current, input.revision.unwrap_or(0)) {
        return Ok(());
    }
    Err(conflict("Order revision changed"))
}

async fn change(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (t, id): (&str, &str),
    body: &Value,
    request_key: Option<&str>,
    ending: Ending,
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
    shown_revision(revision, &input)?;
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
            move_order(&mut *tx, h, (t, id), along, &from, &mut o, ending).await?;
        }
        "return" => {
            let step = (target, input.return_id.as_deref());
            let order = goods_back::step(&mut *tx, h, (t, id), (o, revision), step, body).await?;
            return Ok(Applied {
                order,
                machine,
                machine_revision,
            });
        }
        "payment" if target == "refunded" => {
            let amount_minor = input.amount_minor.ok_or(bad("Refund amount required"))?;
            let total = refund(&mut o, amount_minor)?;
            kernel()?.ensure_agreement(&mut *tx, t, &from).await?;
            let receipt = Receipt {
                key: &format!("manual:{}:{total}", revision + 1),
                amount_minor,
                currency: &lifecycle::price(&from)?.1,
                source: "merchant",
            };
            lifecycle::refunded(&mut *tx, t, id, receipt).await?;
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
        _ => return Err(bad("Kind must be order, payment, delivery or return")),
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
    // A refund of a part leaves the payment partly refunded, whatever the request called it.
    let payment_state = view::<OrderControl>(&o).payment.state;
    let target = match kind {
        "payment" => payment_state.as_str().unwrap_or(target),
        _ => target,
    };
    order_mutation::persist(&mut *tx, t, h, &mut o, order_mutation::Audit {
        kind:"transition",
        data:json!({"kind":kind,"state":target,"revision":revision+1,"trackingCode":input.tracking_code,"trackingUrl":input.tracking_url,"deliveryIndex":input.delivery_index,"amountMinor":input.amount_minor,"requestKey":request_key,"lifecycle":if kind=="order" {machine.transitions.iter().find(|e|e.to==target && e.from==before.state).and_then(|e|e.policy.as_ref())} else {None}}),
        event_kind,
        event:StateChanged{order_id:id,kind,from:from_state.as_str(),state:target,revision:revision+1,request_key,order:event_order},
    }).await?;
    Ok(Applied {
        order: o,
        machine,
        machine_revision,
    })
}
