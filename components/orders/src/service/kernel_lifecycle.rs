//! What happens to an order, recorded on its kernel agreement in the caller's transaction: money by receipt, parcels, returns, the end of the order and what is still open.
//!
//! Callers first bring the agreement up to the stored order with `ports::kernel()?.ensure_agreement`.
use crate::domain::kernel_ledger::OrderLedgerEvent;
use crate::domain::kernel_steps::{
    CAPTURE_PAYMENT, CONFIRM_DELIVERY, HAND_OVER_RENTAL, LINE_CLAIMED, RECEIVE_RETURN,
    REFUND_RETURN, RETURN_RENTAL, SHIP_PARCEL, delivery_lines, line_of, settled_by_word,
};
use crate::domain::open_obligations::{Confirmation, OpenObligation};
use crate::domain::shown_facts::shown;
use crate::ports::{OrderFact, OrderPosted, OrderPosting, OrderRecord, booked_total, kernel};
use crate::store::commerce_models::{StoredRental, list_rentals_for_order};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::document::{lenient, view};
use veyndo_core::{Result, bad, conflict};
use veyndo_kernel::binding::AgreementProjection;
use veyndo_kernel::effects::AttestationMode;
use veyndo_kernel::obligation_dag::ObligationState;

/// Money that moved for an order, named by the receipt that proves it.
#[derive(Clone, Copy, Debug)]
pub struct Receipt<'a> {
    pub key: &'a str,
    pub amount_minor: i64,
    pub currency: &'a str,
    /// Who confirmed it: a payment provider, the cashier or the merchant.
    pub source: &'a str,
}

impl Receipt<'_> {
    fn evidence(&self, posted: &OrderPosted) -> Value {
        json!({
            "receipt": self.key,
            "source": self.source,
            "amountMinor": self.amount_minor,
            "currency": self.currency,
            "ledgerTransactionId": posted.ledger_transaction_id,
            "openReceivableMinor": posted.open_receivable_minor,
        })
    }
}

async fn post(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    event: OrderLedgerEvent<'_>,
    (currency, key): (&str, &str),
) -> Result<OrderPosted> {
    kernel()?
        .post_ledger(
            conn,
            tenant,
            order,
            OrderPosting {
                event,
                currency,
                key,
            },
        )
        .await
}

/// Book a capture and attest the payment step. The step settles once the buyer owes nothing any more.
pub async fn captured(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    receipt: Receipt<'_>,
) -> Result<()> {
    let event = OrderLedgerEvent::Captured {
        amount_minor: receipt.amount_minor,
    };
    let names = (receipt.currency, receipt.key);
    let posted = post(&mut *conn, tenant, order, event, names).await?;
    if posted.ledger_transaction_id.is_none() {
        return Ok(());
    }
    let paid = posted.open_receivable_minor <= 0;
    kernel()?
        .attest(
            &mut *conn,
            tenant,
            order,
            OrderFact {
                obligation: CAPTURE_PAYMENT,
                record: None,
                mode: if paid {
                    AttestationMode::SettleWhenReady
                } else {
                    AttestationMode::Evidence
                },
                event: "payment.captured",
                evidence: receipt.evidence(&posted),
                key: &format!("capture:{}", receipt.key),
            },
        )
        .await?;
    if paid {
        super::access::unlock(conn, tenant, order).await?;
    }
    Ok(())
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Currency {
    code: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Money {
    minor: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    currency: Currency,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Priced {
    #[serde(deserialize_with = "lenient")]
    money: Money,
}

/// The exact price of an order in minor units and its currency code.
pub fn price(order: &Value) -> Result<(i64, String)> {
    let money = view::<Priced>(order).money;
    money
        .minor
        .filter(|_| !money.currency.code.is_empty())
        .map(|minor| (minor, money.currency.code))
        .ok_or_else(|| bad("The order has no exact price"))
}

/// Book that an order was paid in full without a provider: `key` names the occasion, `source` who confirms it.
pub async fn paid(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    order: &Value,
    (key, source): (&str, &str),
) -> Result<()> {
    let (amount_minor, currency) = price(order)?;
    let receipt = Receipt {
        key,
        amount_minor,
        currency: &currency,
        source,
    };
    captured(conn, tenant, id, receipt).await
}

/// Book a refund and attest it: on the return it pays back, or as evidence on the payment step.
pub async fn refunded(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    receipt: Receipt<'_>,
) -> Result<()> {
    let event = OrderLedgerEvent::Refunded {
        amount_minor: receipt.amount_minor,
    };
    let names = (receipt.currency, receipt.key);
    let posted = post(&mut *conn, tenant, order, event, names).await?;
    if posted.ledger_transaction_id.is_none() {
        return Ok(());
    }
    let key = format!("refund:{}", receipt.key);
    for (obligation, mode) in [
        (REFUND_RETURN, AttestationMode::SettleWhenReady),
        (CAPTURE_PAYMENT, AttestationMode::Evidence),
    ] {
        let attested = kernel()?
            .attest(
                &mut *conn,
                tenant,
                order,
                OrderFact {
                    obligation,
                    record: None,
                    mode,
                    event: "payment.refunded",
                    evidence: receipt.evidence(&posted),
                    key: &key,
                },
            )
            .await?;
        if attested.is_some() {
            break;
        }
    }
    Ok(())
}

/// The totals a dispute shows so far. They only grow.
#[derive(Clone, Copy, Debug)]
pub struct Dispute<'a> {
    pub id: &'a str,
    pub currency: &'a str,
    pub withdrawn_minor: i64,
    pub reinstated_minor: i64,
    /// Whether the dispute ended against the shop.
    pub lost: bool,
}

/// Book what a dispute moved since the last report: money the provider withdrew, gave back, or keeps for good.
pub async fn disputed(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    dispute: Dispute<'_>,
) -> Result<()> {
    let booked = kernel()?.booked_money(&mut *conn, tenant, order).await?;
    let known = |event: &str| -> i64 {
        booked
            .iter()
            .filter(|money| {
                money.event == event
                    && money
                        .key
                        .rsplit_once(':')
                        .is_some_and(|(id, _)| id == dispute.id)
            })
            .map(|money| money.amount_minor)
            .sum()
    };
    let held = dispute.withdrawn_minor - dispute.reinstated_minor;
    let moves = [
        (dispute.withdrawn_minor, "opened"),
        (dispute.reinstated_minor, "won"),
        (if dispute.lost { held } else { 0 }, "lost"),
    ];
    for (total, outcome) in moves {
        let event = |amount_minor: i64| match outcome {
            "opened" => OrderLedgerEvent::DisputeOpened { amount_minor },
            "won" => OrderLedgerEvent::DisputeWon { amount_minor },
            _ => OrderLedgerEvent::DisputeLost { amount_minor },
        };
        let amount_minor = total - known(event(0).name());
        if amount_minor <= 0 {
            continue;
        }
        let event = event(amount_minor);
        let key = format!("{}:{total}", dispute.id);
        let posted = post(&mut *conn, tenant, order, event, (dispute.currency, &key)).await?;
        kernel()?
            .attest(
                &mut *conn,
                tenant,
                order,
                OrderFact {
                    obligation: CAPTURE_PAYMENT,
                    record: None,
                    mode: AttestationMode::Evidence,
                    event: &format!("payment.{}", event.name()),
                    evidence: json!({
                        "disputeId": dispute.id,
                        "amountMinor": amount_minor,
                        "currency": dispute.currency,
                        "ledgerTransactionId": posted.ledger_transaction_id,
                    }),
                    key: &format!("{}:{key}", event.name()),
                },
            )
            .await?;
    }
    Ok(())
}

/// End an order: its open obligations are cancelled, what the buyer still owes is reversed and unused windows are free again.
pub async fn ended(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    currency: &str,
    key: &str,
) -> Result<()> {
    let port = kernel()?;
    port.cancel_open_obligations(&mut *conn, tenant, order, key)
        .await?;
    let end = OrderLedgerEvent::Cancelled;
    post(&mut *conn, tenant, order, end, (currency, key)).await?;
    port.release_windows(conn, tenant, order).await?;
    Ok(())
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Parcel {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    state: String,
    tracking_code: Value,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Parcels {
    #[serde(deserialize_with = "lenient")]
    deliveries: Vec<Value>,
}

/// Attest that one parcel was shipped or delivered. The step of the order settles with its last parcel.
/// `order` is the document after the change, `revision` the one the change made.
pub async fn parcel(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    order: &Value,
    index: usize,
    revision: i64,
) -> Result<()> {
    let parcels: Vec<Parcel> = view::<Parcels>(order).deliveries.iter().map(view).collect();
    let Some(moved) = parcels.get(index) else {
        return Ok(());
    };
    let (obligation, event, last) = match moved.state.as_str() {
        "shipped" => (
            SHIP_PARCEL,
            "parcel.shipped",
            parcels.iter().all(|p| p.state != "open"),
        ),
        "delivered" => (
            CONFIRM_DELIVERY,
            "parcel.delivered",
            parcels.iter().all(|p| p.state == "delivered"),
        ),
        _ => return Ok(()),
    };
    let evidence = json!({
        "deliveryIndex": index,
        "deliveryId": moved.id,
        "trackingCode": moved.tracking_code,
        "revision": revision,
        "parcels": parcels.len(),
        "last": last,
    });
    let mode = if last {
        AttestationMode::SettleWhenReady
    } else {
        AttestationMode::Evidence
    };
    let Some(agreement) = kernel()?
        .rebuild_order_projection(&mut *conn, tenant, id)
        .await?
    else {
        return Ok(());
    };
    for line in delivery_lines(&agreement.obligations) {
        kernel()?
            .attest(
                &mut *conn,
                tenant,
                id,
                OrderFact {
                    obligation,
                    record: line.map(|line| OrderRecord {
                        id: line,
                        line: Some(line),
                        may_add: false,
                    }),
                    mode,
                    event,
                    evidence: evidence.clone(),
                    key: &match line {
                        Some(line) => format!("delivery:{revision}:{line}"),
                        None => format!("delivery:{revision}"),
                    },
                },
            )
            .await?;
    }
    Ok(())
}

/// An accepted withdrawal: the request that filed it and who accepted it.
#[derive(Clone, Debug)]
pub struct Withdrawal<'a> {
    pub id: &'a str,
    pub evidence: Value,
}

/// Release an order whose contract ended although it cannot be cancelled: open promises, windows and what is not paid
/// yet are released. `goods_back` records the goods that were on their way; the refund of paid money stays open.
pub async fn withdrawn(
    conn: &mut PgConnection,
    tenant: &str,
    order: &Value,
    withdrawal: Withdrawal<'_>,
    goods_back: bool,
) -> Result<()> {
    let id = view::<Identity>(order).id;
    if lent_out(&mut *conn, tenant, &id).await? {
        return Err(conflict("returnFirst"));
    }
    let currency = price(order)?.1;
    ended(&mut *conn, tenant, &id, &currency, withdrawal.id).await?;
    let booked = kernel()?.booked_money(&mut *conn, tenant, &id).await?;
    let kept = booked_total(&booked, "capture")
        - booked_total(&booked, "void")
        - booked_total(&booked, "refund");
    if kept <= 0 && !goods_back {
        return Ok(());
    }
    returned(conn, tenant, &id, withdrawal, kept).await
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Identity {
    #[serde(deserialize_with = "lenient")]
    id: String,
}

/// Attest that goods of an order came back under a withdrawal. The refund it asks for stays open until money
/// goes back; a refund that was paid before and belongs to no other return settles it, and so does having kept nothing.
pub async fn returned(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    withdrawal: Withdrawal<'_>,
    kept_minor: i64,
) -> Result<()> {
    let port = kernel()?;
    let Withdrawal { id, evidence } = withdrawal;
    let record = OrderRecord {
        id,
        line: None,
        may_add: true,
    };
    let received = port
        .attest(
            &mut *conn,
            tenant,
            order,
            OrderFact {
                obligation: RECEIVE_RETURN,
                record: Some(record),
                mode: AttestationMode::SettleWhenReady,
                event: "return.received",
                evidence,
                key: &format!("return:{id}:received"),
            },
        )
        .await?;
    if received.is_none_or(|received| !received.created) {
        return Ok(());
    }
    let Some(agreement) = port
        .rebuild_order_projection(&mut *conn, tenant, order)
        .await?
    else {
        return Ok(());
    };
    let refunds = unassigned_refunds(&agreement);
    let (event, evidence) = if !refunds.is_empty() {
        ("payment.refunded", json!({ "receipts": refunds }))
    } else if kept_minor <= 0 {
        ("payment.nothing_due", json!({ "amountMinor": 0 }))
    } else {
        return Ok(());
    };
    port.attest(
        conn,
        tenant,
        order,
        OrderFact {
            obligation: REFUND_RETURN,
            record: Some(record),
            mode: AttestationMode::SettleWhenReady,
            event,
            evidence,
            key: &format!("return:{id}:refunded"),
        },
    )
    .await?;
    Ok(())
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RefundEvidence {
    #[serde(deserialize_with = "lenient")]
    receipt: Option<String>,
    #[serde(deserialize_with = "lenient")]
    receipts: Vec<String>,
}

/// Receipts of refunds that no return of the agreement names yet.
fn unassigned_refunds(agreement: &AgreementProjection) -> Vec<String> {
    let returns: Vec<&str> = agreement
        .obligations
        .iter()
        .filter(|(_, node)| node.type_uri == REFUND_RETURN)
        .map(|(id, _)| id.as_str())
        .collect();
    let mut free = Vec::new();
    let mut taken = Vec::new();
    for stored in &agreement.attestations {
        let fact = &stored.attestation;
        if fact.attestation_type != "payment.refunded" {
            continue;
        }
        let evidence: RefundEvidence = view(&fact.evidence);
        let receipts = evidence.receipts.into_iter().chain(evidence.receipt);
        if returns.contains(&fact.obligation_id.as_str()) {
            taken.extend(receipts);
        } else {
            free.extend(receipts);
        }
    }
    free.retain(|receipt| !taken.contains(receipt));
    free
}

/// Document an event of an order that settles nothing by itself, on the first of the steps the order has.
/// Says whether this call documented it or an earlier one did; `None` when the order has none of the steps.
pub async fn noted(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    event: &str,
    evidence: Value,
    key: &str,
) -> Result<Option<bool>> {
    for obligation in [CONFIRM_DELIVERY, CAPTURE_PAYMENT] {
        let attested = kernel()?
            .attest(
                &mut *conn,
                tenant,
                order,
                OrderFact {
                    obligation,
                    record: None,
                    mode: AttestationMode::Evidence,
                    event,
                    evidence: evidence.clone(),
                    key,
                },
            )
            .await?;
        if let Some(attested) = attested {
            return Ok(Some(attested.created));
        }
    }
    Ok(None)
}

fn is_open(state: ObligationState) -> bool {
    matches!(state, ObligationState::Ready | ObligationState::Pending)
}

/// The obligations of an order that are neither satisfied nor cancelled, in the order they can be done.
/// An order without an agreement has none; reading never opens one.
pub async fn open_obligations(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
) -> Result<Vec<OpenObligation>> {
    let agreement = kernel()?
        .rebuild_order_projection(conn, tenant, order)
        .await?;
    Ok(agreement.as_ref().map(open_of).unwrap_or_default())
}

/// What a screen shows as open: the open obligations without steps the stored order shows as done and its agreement
/// has not recorded yet. An order from before its changes were recorded has them; its next change brings them forward.
/// A step that is ready and that no payment, parcel or return settles says how the merchant confirms it.
pub async fn still_open(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    order: &Value,
) -> Result<Vec<OpenObligation>> {
    let Some(agreement) = kernel()?
        .rebuild_order_projection(&mut *conn, tenant, id)
        .await?
    else {
        return Ok(Vec::new());
    };
    let shown = shown(order);
    let mut open = open_of(&agreement);
    open.retain(|step| step.recorded || !shown.settles(&step.obligation));
    if open.is_empty() {
        return Ok(open);
    }
    let rentals = list_rentals_for_order(conn, tenant, id).await?;
    for step in open.iter_mut().filter(|step| step.state == "ready") {
        step.confirm = if settled_by_word(&step.obligation) {
            Some(Confirmation::Word)
        } else {
            rental_behind(&agreement, step, &rentals).and_then(next_move)
        };
    }
    Ok(open)
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Claim {
    #[serde(deserialize_with = "lenient")]
    record: Option<String>,
}

/// The rental that claimed the line of a step.
fn rental_behind<'a>(
    agreement: &AgreementProjection,
    step: &OpenObligation,
    rentals: &'a [StoredRental],
) -> Option<&'a StoredRental> {
    let on_the_line = |obligation: &str| {
        agreement.obligations.iter().any(|(id, node)| {
            id == obligation
                && (node.node_key == step.node_key
                    || step.line.is_some() && line_of(node) == step.line.as_deref())
        })
    };
    let claim = agreement.attestations.iter().find(|stored| {
        stored.attestation.attestation_type == LINE_CLAIMED
            && on_the_line(&stored.attestation.obligation_id)
    })?;
    let record = view::<Claim>(&claim.attestation.evidence).record?;
    rentals.iter().find(|rental| rental.id == record)
}

/// What happens next to a rental that comes back undamaged. A damage claim needs its amount and is recorded on the rental.
fn next_move(rental: &StoredRental) -> Option<Confirmation> {
    let action = match rental.state.as_str() {
        "reserved" => "handover",
        "handed_over" => "return_clean",
        "returned" | "damaged" => "close",
        _ => return None,
    };
    Some(Confirmation::Rental {
        id: rental.id.clone(),
        action,
        revision: rental.revision,
    })
}

fn open_of(agreement: &AgreementProjection) -> Vec<OpenObligation> {
    let mut open: Vec<(usize, OpenObligation)> = agreement
        .obligations
        .iter()
        .filter(|(_, node)| is_open(node.state))
        .map(|(id, node)| {
            let recorded = agreement
                .attestations
                .iter()
                .any(|stored| stored.satisfies && stored.attestation.obligation_id == *id);
            (
                depth(agreement, &node.node_key, 0),
                OpenObligation {
                    node_key: node.node_key.clone(),
                    obligation: node.type_uri.clone(),
                    line: line_of(node).map(str::to_string),
                    state: node.state.as_str().to_string(),
                    recorded,
                    confirm: None,
                },
            )
        })
        .collect();
    open.sort_by(|a, b| (a.0, &a.1.node_key).cmp(&(b.0, &b.1.node_key)));
    open.into_iter().map(|(_, open)| open).collect()
}

/// How many steps come before an obligation. The graph has no cycles; the bound only guards the recursion.
fn depth(agreement: &AgreementProjection, key: &str, level: usize) -> usize {
    if level > agreement.obligations.len() {
        return level;
    }
    agreement
        .edges
        .iter()
        .filter(|edge| edge.to_node == key)
        .map(|edge| depth(agreement, &edge.from_node, level + 1) + 1)
        .max()
        .unwrap_or(0)
}

/// Whether something the order lent out has not come back yet.
pub async fn lent_out(conn: &mut PgConnection, tenant: &str, order: &str) -> Result<bool> {
    let Some(agreement) = kernel()?
        .rebuild_order_projection(conn, tenant, order)
        .await?
    else {
        return Ok(false);
    };
    let nodes = || agreement.obligations.iter().map(|(_, node)| node);
    Ok(nodes()
        .filter(|node| {
            node.type_uri == HAND_OVER_RENTAL && node.state == ObligationState::Satisfied
        })
        .any(|handed| {
            nodes().any(|node| {
                node.type_uri == RETURN_RENTAL
                    && line_of(node) == line_of(handed)
                    && is_open(node.state)
            })
        }))
}
