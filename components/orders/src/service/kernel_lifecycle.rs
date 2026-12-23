//! What happens to an order, recorded on its kernel agreement in the caller's transaction: money by receipt, parcels, returns, the end of the order and what is still open.
//!
//! Callers first bring the agreement up to the stored order with `ports::kernel()?.ensure_agreement`.
use crate::domain::kernel_ledger::OrderLedgerEvent;
use crate::domain::kernel_steps::{
    CAPTURE_PAYMENT, CONFIRM_DELIVERY, GRANT_ACCESS, LINE_CLAIMED, RENTAL_HANDED_OVER,
    RENTAL_RETURNED, SHIP_PARCEL, delivery_lines, line_of, settled_by_word,
};
use crate::domain::open_obligations::{Confirmation, OpenObligation};
use crate::domain::returns::{settled_parcel, without_goods};
use crate::domain::shown_facts::shown;
use crate::ports::{OrderFact, OrderPosted, OrderPosting, OrderRecord, kernel};
use crate::service::return_steps;
use crate::store::commerce_models::{StoredRental, list_rentals_for_order, revoke_entitlements};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::BTreeSet;
use veyndo_core::document::{lenient, view};
use veyndo_core::{Result, bad};
use veyndo_kernel::binding::AgreementProjection;
use veyndo_kernel::effects::{AttestationMode, RecordedAttestation};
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

pub(super) async fn post(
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
/// What accepted withdrawals waived is not paid any more.
pub async fn paid(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    order: &Value,
    (key, source): (&str, &str),
) -> Result<()> {
    let currency = price(order)?.1;
    let receipt = Receipt {
        key,
        amount_minor: shown(order).due_minor,
        currency: &currency,
        source,
    };
    captured(conn, tenant, id, receipt).await
}

/// Book a refund, keep its receipt with the payment and pay the withdrawals that wait for money, the oldest first.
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
    kernel()?
        .attest(
            &mut *conn,
            tenant,
            order,
            OrderFact {
                obligation: CAPTURE_PAYMENT,
                record: None,
                mode: AttestationMode::Evidence,
                event: "payment.refunded",
                evidence: receipt.evidence(&posted),
                key: &format!("refund:{}", receipt.key),
            },
        )
        .await?;
    return_steps::settle(conn, tenant, order, receipt.currency).await
}

/// Waive a part of the price that is not paid yet, because its goods were withdrawn. The payment step settles when
/// the buyer owes nothing any more, and access that waited for the payment starts.
pub async fn credited(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    receipt: Receipt<'_>,
) -> Result<()> {
    let event = OrderLedgerEvent::Credited {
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
                event: "payment.waived",
                evidence: receipt.evidence(&posted),
                key: &format!("credit:{}", receipt.key),
            },
        )
        .await?;
    if paid {
        super::access::unlock(conn, tenant, order).await?;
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
    return_steps::settle(conn, tenant, order, dispute.currency).await
}

/// End the access an order gave or promised, because the order is over: each right is revoked and its step says so.
async fn access_ended(conn: &mut PgConnection, tenant: &str, order: &str) -> Result<()> {
    for revoked in revoke_entitlements(&mut *conn, tenant, order, None).await? {
        let evidence = json!({
            "entitlementId": revoked.id,
            "subjectId": revoked.subject_id,
            "action": "revoke",
            "state": revoked.state,
            "usedCount": revoked.used_count,
            "revision": revoked.revision,
        });
        kernel()?
            .attest(
                &mut *conn,
                tenant,
                order,
                OrderFact {
                    obligation: GRANT_ACCESS,
                    record: Some(OrderRecord {
                        id: &revoked.id,
                        line: None,
                        may_add: true,
                    }),
                    mode: AttestationMode::Evidence,
                    event: "access.revoke",
                    evidence,
                    key: &format!("access:{}:revoke:{}", revoked.id, revoked.revision),
                },
            )
            .await?;
    }
    Ok(())
}

/// End an order: the access it gave or promised is revoked, its open obligations are cancelled, what the buyer still owes
/// is reversed, the deposit of a rental that never left is no longer held and unused windows are free again. Goods and
/// money of an accepted withdrawal still come back, so those steps stay open.
pub async fn ended(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    currency: &str,
    key: &str,
) -> Result<()> {
    access_ended(&mut *conn, tenant, order).await?;
    let port = kernel()?;
    port.cancel_open_obligations(&mut *conn, tenant, order, key)
        .await?;
    let end = OrderLedgerEvent::Cancelled;
    post(&mut *conn, tenant, order, end, (currency, key)).await?;
    never_left(&mut *conn, (tenant, order), currency, None).await?;
    port.release_windows(conn, tenant, order).await?;
    Ok(())
}

/// Give back the deposit of the loans that never left and no longer will: of all of an order, or of the named ones.
pub(super) async fn never_left(
    conn: &mut PgConnection,
    (tenant, order): (&str, &str),
    currency: &str,
    only: Option<&[&str]>,
) -> Result<()> {
    if only.is_some_and(<[&str]>::is_empty) {
        return Ok(());
    }
    for rental in list_rentals_for_order(&mut *conn, tenant, order).await? {
        let named = only.is_none_or(|only| only.contains(&rental.id.as_str()));
        if rental.state != "reserved" || !named {
            continue;
        }
        let (rental, amount_minor) = (rental.id.as_str(), rental.deposit_minor);
        let held = OrderLedgerEvent::DepositHeld {
            rental,
            amount_minor,
        };
        let released = OrderLedgerEvent::DepositReleased {
            rental,
            amount_minor,
        };
        for event in [held, released] {
            post(&mut *conn, tenant, order, event, (currency, rental)).await?;
        }
    }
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
    /// It lists only what the order lends, books or grants: nothing waits for it.
    #[serde(skip)]
    idle: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Parcels {
    #[serde(deserialize_with = "lenient")]
    deliveries: Vec<Value>,
}

fn parcels_of(order: &Value) -> Vec<Parcel> {
    let mut parcels: Vec<Parcel> = view::<Parcels>(order).deliveries.iter().map(view).collect();
    for (parcel, idle) in parcels.iter_mut().zip(without_goods(order)) {
        parcel.idle = idle;
    }
    parcels
}

/// Attest that one parcel was shipped or delivered. The step of the order settles with its last parcel; a parcel whose
/// goods were withdrawn or that lists none needs neither. `order` is the document after the change, `revision` the one the change made.
pub async fn parcel(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    order: &Value,
    index: usize,
    revision: i64,
) -> Result<()> {
    let parcels = parcels_of(order);
    let Some(moved) = parcels.get(index) else {
        return Ok(());
    };
    let (obligation, event) = match moved.state.as_str() {
        "shipped" => (SHIP_PARCEL, "parcel.shipped"),
        "delivered" => (CONFIRM_DELIVERY, "parcel.delivered"),
        _ => return Ok(()),
    };
    let last = done(&parcels, obligation);
    let evidence = json!({
        "deliveryIndex": index,
        "deliveryId": moved.id,
        "trackingCode": moved.tracking_code,
        "revision": revision,
        "parcels": parcels.len(),
        "last": last,
    });
    let step = ParcelStep {
        obligation,
        event,
        evidence,
        last,
        key: &format!("delivery:{revision}"),
    };
    attest_parcels(conn, tenant, id, step).await
}

/// Attest the delivery steps that nothing is left to do for, because the goods that were missing were withdrawn.
pub async fn parcels_settled(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    order: &Value,
    withdrawal: &str,
) -> Result<()> {
    let parcels = parcels_of(order);
    if parcels.is_empty() {
        return Ok(());
    }
    for obligation in [SHIP_PARCEL, CONFIRM_DELIVERY] {
        if !done(&parcels, obligation) {
            continue;
        }
        let evidence = json!({"withdrawalId": withdrawal, "parcels": parcels.len(), "last": true});
        let step = ParcelStep {
            obligation,
            event: "parcel.withdrawn",
            evidence,
            last: true,
            key: &format!("withdrawal:{withdrawal}:{obligation}"),
        };
        attest_parcels(&mut *conn, tenant, id, step).await?;
    }
    Ok(())
}

/// Attest that the buyer of a register sale took its goods along: they left the shop and arrived in one step.
/// `order` is the document after the change, `revision` the one the change made.
pub(crate) async fn taken_along(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    order: &Value,
    revision: i64,
) -> Result<()> {
    let parcels = parcels_of(order);
    for obligation in [SHIP_PARCEL, CONFIRM_DELIVERY] {
        let last = done(&parcels, obligation);
        let evidence = json!({"takenAlong": true, "revision": revision, "parcels": parcels.len(), "last": last});
        let step = ParcelStep {
            obligation,
            event: "parcel.delivered",
            evidence,
            last,
            key: &format!("delivery:{revision}:{obligation}"),
        };
        attest_parcels(&mut *conn, tenant, id, step).await?;
    }
    Ok(())
}

/// Whether no parcel waits for this step any more.
fn done(parcels: &[Parcel], obligation: &str) -> bool {
    parcels.iter().all(|parcel| {
        parcel.idle
            || settled_parcel(&parcel.state)
            || if obligation == SHIP_PARCEL {
                parcel.state != "open"
            } else {
                parcel.state == "delivered"
            }
    })
}

/// What happened to the parcels of an order.
struct ParcelStep<'a> {
    obligation: &'a str,
    event: &'a str,
    evidence: Value,
    last: bool,
    key: &'a str,
}

/// Attest a fact on every delivery the agreement of the order promises.
async fn attest_parcels(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    step: ParcelStep<'_>,
) -> Result<()> {
    let mode = if step.last {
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
                    obligation: step.obligation,
                    record: line.map(|line| OrderRecord {
                        id: line,
                        line: Some(line),
                        may_add: false,
                    }),
                    mode,
                    event: step.event,
                    evidence: step.evidence.clone(),
                    key: &match line {
                        Some(line) => format!("{}:{line}", step.key),
                        None => step.key.to_string(),
                    },
                },
            )
            .await?;
    }
    Ok(())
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
                    || step
                        .line
                        .as_deref()
                        .is_some_and(|line| line_of(node) == Some(line) || node.node_key == line))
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
                    owed: return_steps::still_owed(agreement, id),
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
    Ok(still_lent(&agreement.attestations))
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Lent {
    rental_id: String,
}

/// Whether a rental was handed over and nobody recorded its return.
fn still_lent(attestations: &[RecordedAttestation]) -> bool {
    let rentals = |fact: &str| -> BTreeSet<String> {
        let facts = attestations.iter().map(|stored| &stored.attestation);
        facts
            .filter(|known| known.attestation_type == fact)
            .map(|known| view::<Lent>(&known.evidence).rental_id)
            .collect()
    };
    !rentals(RENTAL_HANDED_OVER).is_subset(&rentals(RENTAL_RETURNED))
}

#[cfg(test)]
mod tests {
    use super::still_lent;
    use serde_json::json;
    use veyndo_kernel::effects::{Attestation, RecordedAttestation};

    fn fact(rental: &str, kind: &str) -> RecordedAttestation {
        RecordedAttestation {
            attestation: Attestation {
                tenant: "shop".into(),
                id: format!("{rental}:{kind}"),
                agreement_id: "a".into(),
                obligation_id: "asset-loan".into(),
                attester_principal_id: "merchant".into(),
                attestation_type: kind.into(),
                proof_digest: String::new(),
                evidence: json!({"rentalId": rental}),
                idempotency_key: String::new(),
            },
            satisfies: false,
            recorded_at: String::new(),
        }
    }

    #[test]
    fn a_rented_thing_is_out_until_its_own_return_is_recorded() {
        let mut facts = vec![fact("tent", "rental.reserved")];
        assert!(!still_lent(&facts));
        facts.push(fact("tent", "rental.handed_over"));
        facts.push(fact("tent", "rental.damage_claimed"));
        facts.push(fact("lamp", "rental.returned"));
        assert!(still_lent(&facts));
        facts.push(fact("tent", "rental.returned"));
        assert!(!still_lent(&facts));
    }
}
