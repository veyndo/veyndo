//! Entitlements and rentals of an order: the shop's own rows and, in the same transaction, the kernel evidence and deposit postings behind them.
use super::{
    CreateRentalReq, CycleDriveReq, GrantEntitlementReq, TransitionEntitlementReq,
    TransitionRentalReq, agreement_for, authority, internal, map_kernel_err, order_stage,
};
use crate::foundation::App;
use crate::ports::orders_kernel::capacity;
use crate::ports::orders_kernel::parts::still_booked;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::{Result, bad, conflict, uid};
use veyndo_inventory::store::allocations as windows;
use veyndo_kernel::binding::Agreement;
use veyndo_kernel::effects::AttestationMode;
use veyndo_kernel::store::PgKernelStore;
use veyndo_orders::domain::access_unlock;
use veyndo_orders::domain::kernel_ledger::OrderLedgerEvent;
use veyndo_orders::domain::kernel_steps::{
    ACCESS_GRANTED, GRANT_ACCESS, HAND_OVER_RENTAL, HOLD_DEPOSIT, RENTAL_DAMAGED,
    RENTAL_HANDED_OVER, RENTAL_RETURNED, RESERVE_RENTAL, RETURN_RENTAL, SETTLE_DEPOSIT,
};
use veyndo_orders::ports::{
    OrderAttestation, OrderFact, OrderPosting, OrderRecord, kernel, order_of,
};
use veyndo_orders::service::access::time_of_start;
use veyndo_orders::store::commerce_models::{
    self as rows, AccessTime, StoredEntitlement, StoredRental,
};
use veyndo_orders::store::order_mutation::lock_data;
use veyndo_payments::domain::subscriptions::{
    EntitlementDirective, Outcome as CycleOutcome, entitlement_directive,
};

/// What the kernel holds after an operation: the evidence it wrote and the ledger transactions it posted.
#[derive(Debug, Default)]
pub(super) struct Proof {
    agreement_id: Option<String>,
    attestation: Option<OrderAttestation>,
    ledger_transactions: Vec<String>,
}

impl Proof {
    fn attested(&mut self, written: Option<OrderAttestation>) {
        if let Some(written) = written.filter(|written| written.created) {
            self.agreement_id = Some(written.agreement_id.clone());
            self.attestation = Some(written);
        }
    }

    /// Name the kernel rows in a response. Without one the response says so instead of claiming the kernel's authority.
    pub(super) fn describe(self, response: &mut Value) {
        let Some(fields) = response.as_object_mut() else {
            return;
        };
        let Some(written) = self.attestation else {
            fields.insert(
                "authority".into(),
                json!("projection_only_no_kernel_agreement"),
            );
            return;
        };
        fields.insert("authority".into(), json!("kernel"));
        fields.insert("kernelAgreementId".into(), json!(self.agreement_id));
        fields.insert("kernelAttestationId".into(), json!(written.attestation_id));
        fields.insert("kernelObligationId".into(), json!(written.obligation_id));
        fields.insert("kernelNodeKey".into(), json!(written.node_key));
        fields.insert(
            "kernelOpenObligations".into(),
            json!(written.open_obligations),
        );
        if !self.ledger_transactions.is_empty() {
            fields.insert("kernelLedgerTxIds".into(), json!(self.ledger_transactions));
        }
    }
}

/// One fact about a record on its line of the agreement.
struct Step<'a> {
    obligation: &'a str,
    mode: AttestationMode,
    event: &'a str,
    evidence: Value,
    key: String,
}

async fn attest(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    record: OrderRecord<'_>,
    step: Step<'_>,
) -> Result<Option<OrderAttestation>> {
    kernel()?
        .attest(
            conn,
            tenant,
            order_of(agreement),
            OrderFact {
                obligation: step.obligation,
                record: Some(record),
                mode: step.mode,
                event: step.event,
                evidence: step.evidence,
                key: &step.key,
            },
        )
        .await
}

/// Attest what an action did to an entitlement. Active access settles the grant, everything else is evidence on it.
pub(super) async fn attest_access(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    entitlement: &StoredEntitlement,
    line: Option<&str>,
    action: &str,
) -> Result<Proof> {
    let mut proof = Proof::default();
    let record = OrderRecord {
        id: &entitlement.id,
        line,
        may_add: true,
    };
    let evidence = entitlement.evidence(action);
    let active = entitlement.state == "active";
    if active {
        // Also for access that an earlier release activated without evidence; the key keeps it to one grant.
        let granted = Step {
            obligation: GRANT_ACCESS,
            mode: AttestationMode::Settle,
            event: ACCESS_GRANTED,
            evidence: evidence.clone(),
            key: entitlement.granted_key(),
        };
        proof.attested(attest(&mut *conn, tenant, agreement, record, granted).await?);
    }
    if action != "grant" || !active {
        let happened = Step {
            obligation: GRANT_ACCESS,
            mode: AttestationMode::Evidence,
            event: &format!("access.{action}"),
            evidence,
            key: format!(
                "access:{}:{action}:{}",
                entitlement.id, entitlement.revision
            ),
        };
        proof.attested(attest(conn, tenant, agreement, record, happened).await?);
    }
    Ok(proof)
}

async fn currency_of(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<String> {
    PgKernelStore::get_quote_in_conn(conn, tenant, &agreement.quote_id)
        .await
        .map(|quote| quote.currency)
        .map_err(map_kernel_err)
}

/// Attest a rental up to where it is now. Steps attested before are skipped by their keys, so a rental that an
/// earlier release moved on catches up with the next action.
pub(super) async fn attest_rental(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    rental: &StoredRental,
    line: Option<&str>,
    action: &str,
) -> Result<Proof> {
    let record = OrderRecord {
        id: &rental.id,
        line,
        may_add: true,
    };
    let currency = currency_of(&mut *conn, tenant, agreement).await?;
    let mut proof = Proof::default();
    let key = |step: &str| format!("rental:{}:{step}", rental.id);
    let settle = |obligation, event, evidence: Value, step: &str| Step {
        obligation,
        mode: AttestationMode::Settle,
        event,
        evidence,
        key: key(step),
    };
    let reserved = json!({"rentalId": rental.id, "resourceKey": rental.resource_key, "allocationId": rental.allocation_id});
    let step = settle(RESERVE_RENTAL, "rental.reserved", reserved, "reserved");
    proof.attested(attest(&mut *conn, tenant, agreement, record, step).await?);

    let held = OrderLedgerEvent::DepositHeld {
        rental: &rental.id,
        amount_minor: rental.deposit_minor,
    };
    let evidence = post(&mut *conn, tenant, agreement, held, &currency, &mut proof).await?;
    let step = settle(
        HOLD_DEPOSIT,
        "rental.deposit_held",
        evidence,
        "deposit_held",
    );
    proof.attested(attest(&mut *conn, tenant, agreement, record, step).await?);
    if action == "reserve" {
        return Ok(proof);
    }

    let moved = json!({"rentalId": rental.id, "action": action, "state": rental.state, "revision": rental.revision});
    let step = settle(
        HAND_OVER_RENTAL,
        RENTAL_HANDED_OVER,
        moved.clone(),
        "handed_over",
    );
    proof.attested(attest(&mut *conn, tenant, agreement, record, step).await?);
    // A damaged thing is back as well. Its window stays taken until the loan is closed.
    if matches!(action, "return_clean" | "claim_damage" | "close") {
        let step = settle(RETURN_RENTAL, RENTAL_RETURNED, moved, "returned");
        proof.attested(attest(&mut *conn, tenant, agreement, record, step).await?);
    }

    // The claim comes before the release: what is left of the deposit depends on it.
    if action == "claim_damage" || (action == "close" && rental.deposit_captured_minor > 0) {
        let claimed = OrderLedgerEvent::DepositClaimed {
            rental: &rental.id,
            amount_minor: rental.deposit_captured_minor,
        };
        let evidence = post(
            &mut *conn, tenant, agreement, claimed, &currency, &mut proof,
        )
        .await?;
        let step = Step {
            obligation: SETTLE_DEPOSIT,
            mode: AttestationMode::Evidence,
            event: RENTAL_DAMAGED,
            evidence,
            key: key("damage_claimed"),
        };
        proof.attested(attest(&mut *conn, tenant, agreement, record, step).await?);
    }
    if action == "close" {
        let released = OrderLedgerEvent::DepositReleased {
            rental: &rental.id,
            amount_minor: rental.deposit_minor - rental.deposit_captured_minor,
        };
        let evidence = post(
            &mut *conn, tenant, agreement, released, &currency, &mut proof,
        )
        .await?;
        let step = settle(
            SETTLE_DEPOSIT,
            "rental.deposit_settled",
            evidence,
            "deposit_settled",
        );
        proof.attested(attest(conn, tenant, agreement, record, step).await?);
    }
    Ok(proof)
}

/// Post a deposit event and return the evidence that names it. A deposit of zero posts nothing.
async fn post(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    event: OrderLedgerEvent<'_>,
    currency: &str,
    proof: &mut Proof,
) -> Result<Value> {
    let rental = match event {
        OrderLedgerEvent::DepositHeld { rental, .. }
        | OrderLedgerEvent::DepositClaimed { rental, .. }
        | OrderLedgerEvent::DepositReleased { rental, .. } => rental,
        _ => return Err(bad("Rentals only post deposit events")),
    };
    let posted = kernel()?
        .post_ledger(
            conn,
            tenant,
            order_of(agreement),
            OrderPosting {
                event,
                currency,
                key: rental,
            },
        )
        .await?;
    if posted.created {
        proof
            .ledger_transactions
            .extend(posted.ledger_transaction_id.clone());
    }
    Ok(json!({
        "rentalId": rental,
        "amountMinor": posted.amount_minor,
        "currency": currency,
        "ledgerTransactionId": posted.ledger_transaction_id,
    }))
}

const UNPAID: &str = "This order is not paid yet; its access rights start with the payment";

/// Whether an access right may be used: the order behind it unlocks it, or the merchant bound an agreement on it without an
/// order. The order stays locked.
async fn unlocked(
    conn: &mut PgConnection,
    tenant: &str,
    reference: &str,
    agreement: Option<&Agreement>,
) -> Result<bool> {
    let order = agreement.map_or(reference, order_of);
    Ok(match lock_data(conn, tenant, order).await? {
        Some(document) => access_unlock::unlocks(&document),
        None => agreement.is_some(),
    })
}

pub(super) async fn exec_grant_entitlement(
    a: &App,
    t: &str,
    req: GrantEntitlementReq,
) -> Result<Value> {
    let id = req.id.unwrap_or_else(uid);
    let mut tx = a.core.db.begin().await?;
    let agreement = agreement_for(&mut tx, t, &req.order_id).await?;
    let stage = order_stage(&mut tx, t, agreement.as_ref()).await?;
    let unlocked = unlocked(&mut tx, t, &req.order_id, agreement.as_ref()).await?;
    if req.paid == Some(true) && !unlocked {
        stage.hands_over()?;
        return Err(conflict(UNPAID));
    }
    let active = unlocked && req.paid != Some(false);
    // Paid access is given out at once; access that waits for its payment is a promise.
    if active {
        stage.hands_over()?;
    } else {
        stage.takes_promises()?;
    }
    let stored = rows::grant_entitlement(
        &mut tx,
        t,
        &id,
        agreement.as_ref().map_or(req.order_id.as_str(), order_of),
        &req.subject_id,
        &req.holder_id,
        active,
        req.valid_from,
        req.valid_until,
        req.max_uses,
    )
    .await?;
    let proof = match &agreement {
        Some(agreement) => attest_access(&mut tx, t, agreement, &stored, None, "grant").await?,
        None => Proof::default(),
    };
    tx.commit().await?;
    let mut val = serde_json::to_value(stored).map_err(internal)?;
    proof.describe(&mut val);
    Ok(val)
}

/// Change an entitlement and attest it on the agreement of its order. The order is locked first, like everywhere else;
/// an order that is over gives no access any more.
async fn transition(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    action: &str,
    revision: i64,
    new_valid_until: Option<i64>,
) -> Result<(StoredEntitlement, Proof)> {
    let order = rows::order_of_entitlement(&mut *conn, tenant, id)
        .await?
        .ok_or_else(|| bad("Unknown entitlement"))?;
    let agreement = agreement_for(&mut *conn, tenant, &order).await?;
    let stage = order_stage(&mut *conn, tenant, agreement.as_ref()).await?;
    if matches!(action, "activate" | "redeem") {
        stage.hands_over()?;
    }
    let unlocked = unlocked(&mut *conn, tenant, &order, agreement.as_ref()).await?;
    let before = rows::lock_entitlement_state(&mut *conn, tenant, id).await?;
    if before == "pending" && matches!(action, "activate" | "renew") && !unlocked {
        return Err(conflict(UNPAID));
    }
    let time = match (action, &agreement) {
        ("renew", _) => AccessTime::Until(new_valid_until),
        ("activate", Some(agreement)) if before == "pending" => {
            time_of_start(&mut *conn, tenant, order_of(agreement), id).await?
        }
        _ => AccessTime::Stays,
    };
    let stored =
        rows::transition_entitlement(&mut *conn, tenant, id, action, revision, time).await?;
    let proof = match &agreement {
        Some(agreement) => attest_access(conn, tenant, agreement, &stored, None, action).await?,
        None => Proof::default(),
    };
    Ok((stored, proof))
}

pub(super) async fn exec_transition_entitlement(
    a: &App,
    t: &str,
    req: TransitionEntitlementReq,
) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let (stored, proof) = transition(
        &mut tx,
        t,
        &req.id,
        &req.action,
        req.revision,
        req.new_valid_until,
    )
    .await?;
    tx.commit().await?;
    let mut val = serde_json::to_value(stored).map_err(internal)?;
    proof.describe(&mut val);
    Ok(val)
}

/// Let the outcome of a subscription cycle renew, suspend or revoke the access it pays for.
pub(super) async fn exec_drive_entitlement(a: &App, t: &str, req: CycleDriveReq) -> Result<Value> {
    let outcome = match req.cycle_outcome.as_str() {
        "paid" => CycleOutcome::Paid,
        "declined" => CycleOutcome::Declined,
        "action_required" => CycleOutcome::ActionRequired,
        "pending" => CycleOutcome::Pending,
        _ => return Err(bad("Unknown subscription cycle outcome")),
    };
    let directive = entitlement_directive(&req.subscription_status, outcome);
    let (action, until) = match directive {
        EntitlementDirective::Renew => ("renew", req.new_valid_until),
        EntitlementDirective::Suspend => ("suspend", None),
        EntitlementDirective::Revoke => ("revoke", None),
        // Nothing is written, so the response names no authority either.
        EntitlementDirective::NoChange => {
            return Ok(json!({"directive": directive, "entitlement": null}));
        }
    };
    let mut tx = a.core.db.begin().await?;
    let (stored, proof) =
        transition(&mut tx, t, &req.entitlement_id, action, req.revision, until).await?;
    tx.commit().await?;
    let mut val = json!({"directive": directive, "entitlement": stored});
    proof.describe(&mut val);
    Ok(val)
}

/// Give the window of a rental to its order, in the inventory and in the kernel.
async fn take_window(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    allocation: &str,
) -> Result<()> {
    let window =
        capacity::attach(&mut *conn, tenant, allocation, order_of(agreement), None).await?;
    PgKernelStore::commit_allocations_in_conn(conn, tenant, &agreement.id, &[window.id])
        .await
        .map_err(map_kernel_err)
}

pub(super) async fn exec_create_rental(a: &App, t: &str, req: CreateRentalReq) -> Result<Value> {
    let term = match (req.starts_at, req.ends_at) {
        (Some(starts_at), Some(ends_at)) => Some((starts_at, ends_at)),
        (None, None) => None,
        _ => return Err(bad("A rental term has a start and an end")),
    };
    let id = req.id.unwrap_or_else(uid);
    let mut tx = a.core.db.begin().await?;
    let agreement = agreement_for(&mut tx, t, &req.order_id).await?;
    order_stage(&mut tx, t, agreement.as_ref())
        .await?
        .takes_promises()?;
    if let (Some(agreement), Some(allocation)) = (&agreement, &req.allocation_id) {
        take_window(&mut tx, t, agreement, allocation).await?;
    }
    let order = agreement.as_ref().map_or(req.order_id.as_str(), order_of);
    // A rented thing that is counted per window takes its place for the agreed time, as it does at the checkout.
    let window = match (term, &req.allocation_id) {
        (Some(term), None) => windows::pool(&mut tx, t, &req.resource_key)
            .await?
            .map(|_| (format!("rental_{id}"), term)),
        _ => None,
    };
    let held = window.as_ref().map(|(window, _)| window.as_str());
    let rental = rows::create_rental(
        &mut tx,
        t,
        &id,
        order,
        &rows::Rented {
            resource_key: &req.resource_key,
            allocation_id: req.allocation_id.as_deref().or(held),
            term,
        },
        req.deposit_minor,
    )
    .await?;
    if let Some((window, (starts_at, ends_at))) = &window {
        let booking = capacity::Booking {
            id: window,
            resource_key: &req.resource_key,
            order: Some(order),
            holder: None,
            starts_at: *starts_at,
            ends_at: *ends_at,
            quantity: 1,
        };
        capacity::book(&mut tx, t, &booking).await?;
        if let Some(agreement) = &agreement {
            take_window(&mut tx, t, agreement, window).await?;
        }
    }
    let proof = match &agreement {
        Some(agreement) => attest_rental(&mut tx, t, agreement, &rental, None, "reserve").await?,
        None => Proof::default(),
    };
    tx.commit().await?;
    let mut val = serde_json::to_value(rental).map_err(internal)?;
    proof.describe(&mut val);
    Ok(val)
}

pub(super) async fn exec_transition_rental(
    a: &App,
    t: &str,
    req: TransitionRentalReq,
) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let order = rows::order_of_rental(&mut tx, t, &req.id)
        .await?
        .ok_or_else(|| bad("Unknown rental"))?;
    let agreement = agreement_for(&mut tx, t, &order).await?;
    if req.action == "handover" {
        order_stage(&mut tx, t, agreement.as_ref())
            .await?
            .hands_over()?;
    }
    let rental = rows::transition_rental(
        &mut tx,
        t,
        &req.id,
        &req.action,
        req.revision,
        req.damage_minor,
    )
    .await?;
    let proof = match &agreement {
        Some(agreement) => attest_rental(&mut tx, t, agreement, &rental, None, &req.action).await?,
        None => Proof::default(),
    };
    let mut capacity_released = false;
    let mut kernel_released = false;
    if matches!(req.action.as_str(), "return_clean" | "close")
        && let Some(allocation) = rental.allocation_id.as_deref()
        && !still_booked(&mut tx, t, agreement.as_ref(), allocation).await?
    {
        kernel_released = PgKernelStore::release_allocation_in_conn(&mut tx, t, allocation)
            .await
            .map_err(map_kernel_err)?
            .is_some();
        capacity_released = windows::release_window(&mut tx, t, allocation).await?;
        authority::require(&mut tx, t, kernel_released || !capacity_released).await?;
    }
    tx.commit().await?;
    let mut val = json!({
        "rental": rental,
        "capacityReleased": capacity_released,
        "kernelAllocationReleased": kernel_released,
    });
    proof.describe(&mut val);
    Ok(val)
}
