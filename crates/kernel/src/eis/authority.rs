//! How the EIS verbs bind money and change agreements: which amount an action states, for which side a caller speaks, who still has to approve, and what the action space shows of it.
use super::buyer::{self, GUEST};
use super::{
    AcceptAmendmentArgs, ActionSpaceEntry, ActionSpaceReport, ApproveMandateActionArgs,
    CommitAgreementArgs, EisExecState, OutboxRequestSpec, ProposeAmendmentArgs,
    SubmitAttestationArgs, parse_typed_args,
};
use crate::binding::{Agreement, Amendment, Quote, SELLER_PARTY};
use crate::bound_amount::BoundAmount;
use crate::effects::{Attestation, EffectState, OutboxEffect};
use crate::principal::{APPROVAL_SECS, OpenApproval};
use crate::references::stated_proof;
use crate::store::{
    Acceptance, AmendmentDelta, Binding, BoundAction, NewOutboxEffect, PgKernelStore,
};
use crate::traits::{KernelError, KernelRegistry, RequestScope, canonical_sha256};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::sync::{Arc, RwLock};

fn digest<T: serde::Serialize>(value: &T) -> Result<String, KernelError> {
    canonical_sha256(value).map_err(KernelError::internal)
}

/// The start of a digest, long enough for an ID that repeats with the same input.
fn short(digest: &str) -> &str {
    &digest[..16]
}

/// The side of an agreement a caller speaks for: a customer or an employee as its buyer, every merchant role as the seller.
pub(super) async fn party(
    store: &PgKernelStore,
    scope: &RequestScope,
    agreement_id: &str,
) -> Result<String, KernelError> {
    if scope.role == GUEST {
        return Err(KernelError::unauthenticated(
            "Sign in first: a visitor without an account changes no agreement",
        ));
    }
    if buyer::is_storefront(scope) {
        buyer::speaks_for(store, scope, agreement_id).await
    } else {
        Ok(SELLER_PARTY.into())
    }
}

/// What a commitment binds: the quote's total, or the posting the caller sends if that is larger.
///
/// The subject is the quote and, if the caller sends more than its ID, the digest of the rest.
pub(super) fn commitment(
    quote: &Quote,
    parsed: &CommitAgreementArgs,
) -> Result<(String, i64, String), KernelError> {
    let mut bound = BoundAmount::new(quote.total_minor, &quote.currency);
    if let Some(posting) = &parsed.ledger_transaction {
        bound = bound.or_larger(BoundAmount::posted(posting)?)?;
    }
    let plain = parsed.allocation_ids.is_empty()
        && parsed.party_ids.is_empty()
        && parsed.buyer_account_id.is_none()
        && parsed.seller_account_id.is_none()
        && parsed.skip_initial_ledger.is_none()
        && parsed.ledger_transaction.is_none();
    let subject = if plain {
        format!("quote:{}", quote.id)
    } else {
        let rest = digest(&json!({
            "allocationIds": parsed.allocation_ids,
            "partyIds": parsed.party_ids,
            "buyerAccountId": parsed.buyer_account_id,
            "sellerAccountId": parsed.seller_account_id,
            "skipInitialLedger": parsed.skip_initial_ledger,
            "ledgerTransaction": parsed.ledger_transaction,
        }))?;
        format!("quote:{}#{rest}", quote.id)
    };
    let (minor, unit) = bound.in_unit(&quote.currency);
    Ok((subject, minor, unit))
}

/// An agreement found by its key belongs to this command only with the same quote and the caller as a party.
pub(super) fn same_commitment(
    agreement: &Agreement,
    quote: &Quote,
    scope: &RequestScope,
) -> Result<(), KernelError> {
    if agreement.quote_id == quote.id && agreement.parties.contains(&scope.principal_id) {
        return Ok(());
    }
    Err(KernelError::conflict(
        "this idempotency key already committed another agreement",
    ))
}

/// The unit of an amount that names none: the currency the agreement was quoted in.
async fn in_agreement_unit(
    conn: &mut PgConnection,
    agreement: &Agreement,
    bound: BoundAmount,
) -> Result<(i64, String), KernelError> {
    if bound.minor == 0 || bound.unit.is_some() {
        return Ok(bound.in_unit(""));
    }
    let quote =
        PgKernelStore::get_quote_in_conn(conn, &agreement.tenant, &agreement.quote_id).await?;
    Ok(bound.in_unit(&quote.currency))
}

/// Proposes a change for the caller's side. A change that carries money counts against the proposer's mandate already
/// here, because the other side's acceptance alone makes it final.
pub(super) async fn propose_amendment(
    store: &PgKernelStore,
    scope: &RequestScope,
    args: Value,
    idem_str: &str,
    st: &mut EisExecState<'_>,
) -> Result<Value, KernelError> {
    let parsed: ProposeAmendmentArgs = parse_typed_args("propose_amendment", args)?;
    let mut delta_dag = parsed
        .delta_dag
        .unwrap_or_else(|| json!({ "add_nodes": [], "add_edges": [] }));
    if let Some(fields) = delta_dag.as_object_mut() {
        fields
            .entry("reason")
            .or_insert_with(|| parsed.reason.into());
        if let Some(terms) = parsed.terms
            && fields.insert("terms".into(), terms).is_some()
        {
            return Err(KernelError::validation(
                "the new terms are stated once, in 'terms'",
            ));
        }
    }
    let delta_ledger = match &parsed.delta_ledger {
        Some(posting) => serde_json::to_value(posting)
            .map_err(|e| KernelError::internal(format!("serialize deltaLedger failed: {e}")))?,
        None => json!({}),
    };
    let id = match parsed.amendment_id {
        Some(id) => id,
        None => format!("am-{}", short(&digest(&(&parsed.agreement_id, idem_str))?)),
    };
    let subject = format!(
        "proposal:{}#{}",
        parsed.agreement_id,
        digest(&(&delta_dag, &delta_ledger))?
    );
    let side = party(store, scope, &parsed.agreement_id).await?;
    let bound_change = st
        .caller
        .change(store, &scope.tenant, &parsed.agreement_id, None)
        .await?;
    let mut action = store
        .begin_action(&scope.tenant, &scope.principal_id, "propose_amendment")
        .await?;
    if let Some((currency, sum)) = &bound_change {
        st.caller.admits(action.conn(), currency, *sum).await?;
    }
    let receipt = PgKernelStore::propose_amendment_in_conn(
        action.conn(),
        &Amendment {
            tenant: scope.tenant.clone(),
            id,
            agreement_id: parsed.agreement_id.clone(),
            amendment_seq: 0,
            delta_dag,
            delta_ledger,
            state: "proposed".into(),
            proposer_principal_id: scope.principal_id.clone(),
            proposer_party: Some(side),
            approved_by_principal_id: None,
            digest: String::new(),
            idempotency_key: idem_str.to_string(),
        },
    )
    .await?;
    if receipt.created {
        let bound = AmendmentDelta::stored(&receipt.amendment)?.bound()?;
        let (amount_minor, unit) =
            in_agreement_unit(action.conn(), &receipt.agreement, bound).await?;
        action = action
            .reserve(Binding {
                subject: &subject,
                amount_minor,
                unit: &unit,
                reference: idem_str,
                approval_digest: parsed.approval_digest.as_deref(),
            })
            .await?;
    }
    st.caller
        .acted(
            action.conn(),
            scope,
            &parsed.agreement_id,
            "propose_amendment",
            idem_str,
        )
        .await?;
    action.commit().await?;
    st.agreement_hint = Some(parsed.agreement_id.clone());
    st.affected_ids.push(receipt.amendment.id.clone());
    st.affected_ids.push(parsed.agreement_id);
    st.events.push("kernel.amendment.proposed".into());
    Ok(json!({ "amendment": receipt.amendment }))
}

/// Accepts exactly the stored proposal of the other side.
pub(super) async fn accept_amendment(
    store: &PgKernelStore,
    scope: &RequestScope,
    args: Value,
    idem_str: &str,
    st: &mut EisExecState<'_>,
) -> Result<Value, KernelError> {
    let parsed: AcceptAmendmentArgs = parse_typed_args("accept_amendment", args)?;
    let side = party(store, scope, &parsed.agreement_id).await?;
    let proposed = Some(parsed.amendment_id.as_str());
    let bound_change = st
        .caller
        .change(store, &scope.tenant, &parsed.agreement_id, proposed)
        .await?;
    let mut action = store
        .begin_action(&scope.tenant, &scope.principal_id, "accept_amendment")
        .await?;
    if let Some((currency, sum)) = &bound_change {
        st.caller.admits(action.conn(), currency, *sum).await?;
    }
    let receipt = PgKernelStore::accept_amendment_in_conn(
        action.conn(),
        &scope.tenant,
        &parsed.agreement_id,
        &parsed.amendment_id,
        Acceptance {
            principal_id: &scope.principal_id,
            party: &side,
            proposal_digest: &parsed.proposal_digest,
        },
    )
    .await?;
    if receipt.created {
        let bound = AmendmentDelta::stored(&receipt.amendment)?.bound()?;
        let (amount_minor, unit) =
            in_agreement_unit(action.conn(), &receipt.agreement, bound).await?;
        action = action
            .reserve(Binding {
                subject: &format!(
                    "amendment:{}@{}",
                    receipt.amendment.id, receipt.amendment.digest
                ),
                amount_minor,
                unit: &unit,
                reference: idem_str,
                approval_digest: parsed.approval_digest.as_deref(),
            })
            .await?;
    }
    st.caller
        .acted(
            action.conn(),
            scope,
            &parsed.agreement_id,
            "accept_amendment",
            idem_str,
        )
        .await?;
    action.commit().await?;
    st.revision = receipt.agreement.revision;
    st.agreement_hint = Some(receipt.agreement.id.clone());
    st.affected_ids.push(receipt.agreement.id.clone());
    st.affected_ids.push(parsed.amendment_id);
    st.events.push("kernel.amendment.accepted".into());
    Ok(json!({ "agreement": receipt.agreement, "amendment": receipt.amendment }))
}

/// Settles an obligation and queues the effect that goes with it in one transaction; the effect's amount counts there.
pub(super) async fn submit_attestation(
    store: &PgKernelStore,
    registry: &Arc<RwLock<KernelRegistry>>,
    scope: &RequestScope,
    args: Value,
    idem_str: &str,
    st: &mut EisExecState<'_>,
) -> Result<Value, KernelError> {
    let parsed: SubmitAttestationArgs = parse_typed_args("submit_attestation", args)?;
    stated_proof("evidence", &parsed.evidence)?;
    if let Some(effect) = &parsed.outbox_effect {
        PgKernelStore::admit_effect(&effect.adapter_id, &effect.action, &effect.payload)?;
    }
    let attestation = Attestation {
        tenant: scope.tenant.clone(),
        id: format!(
            "att-{}",
            short(&digest(&(
                &parsed.agreement_id,
                &parsed.obligation_id,
                idem_str
            ))?)
        ),
        agreement_id: parsed.agreement_id.clone(),
        obligation_id: parsed.obligation_id.clone(),
        attester_principal_id: buyer::speaks_for(store, scope, &parsed.agreement_id).await?,
        attestation_type: parsed.attestation_type,
        proof_digest: parsed.proof_digest,
        evidence: parsed.evidence,
        idempotency_key: idem_str.to_string(),
    };
    let mut action = store
        .begin_action(&scope.tenant, &scope.principal_id, "submit_attestation")
        .await?;
    let (stored, newly_satisfied) =
        PgKernelStore::submit_attestation_in_conn(action.conn(), &attestation).await?;
    if stored.attester_principal_id != attestation.attester_principal_id {
        return Err(KernelError::conflict(
            "this idempotency key already attested for another principal",
        ));
    }
    st.caller
        .acted(
            action.conn(),
            scope,
            &parsed.agreement_id,
            "submit_attestation",
            idem_str,
        )
        .await?;
    let mut queued: Option<(OutboxEffect, bool)> = None;
    if let Some(spec) = parsed.outbox_effect {
        let started = std::time::Instant::now();
        let dispatch = spec.dispatch_outside_tx;
        let (bound_action, effect) = queue_effect(
            action,
            &attestation,
            spec,
            parsed.approval_digest.as_deref(),
        )
        .await?;
        action = bound_action;
        st.exec_trace.outbox_recorded = true;
        st.exec_trace.outbox_duration_us = started.elapsed().as_micros() as u64;
        st.exec_trace.outbox_effect_id = Some(effect.id.clone());
        st.exec_trace.effect_adapter_id = Some(effect.adapter_id.clone());
        queued = Some((effect, dispatch));
    }
    action.commit().await?;
    let effect = match queued {
        Some((effect, true)) => Some(dispatch(store, registry, effect, st).await?),
        Some((effect, false)) => Some(effect),
        None => None,
    };
    if let Some(effect) = &effect {
        st.external_status = Some(format!("{:?}", effect.state).to_lowercase());
    }
    st.agreement_hint = Some(parsed.agreement_id);
    st.affected_ids.push(stored.id.clone());
    st.affected_ids.push(parsed.obligation_id);
    st.events.push("kernel.attestation.submitted".into());
    Ok(json!({
        "attestation": stored,
        "newlySatisfied": newly_satisfied,
        "outboxEffect": effect,
    }))
}

/// Queues an effect next to its attestation and counts the amount its payload states.
async fn queue_effect(
    mut action: BoundAction,
    attestation: &Attestation,
    spec: OutboxRequestSpec,
    approval_digest: Option<&str>,
) -> Result<(BoundAction, OutboxEffect), KernelError> {
    let (agreement_id, key) = (&attestation.agreement_id, &attestation.idempotency_key);
    let stated = BoundAmount::stated(&spec.payload)?;
    if stated.is_none() && action.is_limited() {
        return Err(KernelError::validation(
            "under a limited mandate an effect states amountMinor and currency, 0 when it moves no money",
        ));
    }
    let subject = format!(
        "effect:{}:{}:{agreement_id}:{}#{}",
        spec.adapter_id,
        spec.action,
        attestation.obligation_id,
        digest(&spec.payload)?
    );
    let effect = PgKernelStore::enqueue_outbox_effect_in_conn(
        action.conn(),
        &NewOutboxEffect {
            tenant: attestation.tenant.clone(),
            id: format!(
                "eff-{}",
                short(&digest(&(agreement_id, &spec.action, key))?)
            ),
            agreement_id: Some(agreement_id.clone()),
            obligation_id: Some(attestation.obligation_id.clone()),
            adapter_id: spec.adapter_id,
            action: spec.action,
            payload: spec.payload,
            idempotency_key: format!("eff:{key}"),
        },
    )
    .await?;
    let agreement =
        PgKernelStore::get_agreement_in_conn(action.conn(), &attestation.tenant, agreement_id)
            .await?;
    let (amount_minor, unit) =
        in_agreement_unit(action.conn(), &agreement, stated.unwrap_or_default()).await?;
    let action = action
        .reserve(Binding {
            subject: &subject,
            amount_minor,
            unit: &unit,
            reference: key,
            approval_digest,
        })
        .await?;
    Ok((action, effect))
}

/// Hands a committed effect to its adapter; without one it stays queued. A repeat finds a confirmed effect done.
async fn dispatch(
    store: &PgKernelStore,
    registry: &Arc<RwLock<KernelRegistry>>,
    effect: OutboxEffect,
    st: &mut EisExecState<'_>,
) -> Result<OutboxEffect, KernelError> {
    let adapter = registry
        .read()
        .map_err(|_| KernelError::internal("kernel registry lock poisoned"))?
        .effect_adapter(&effect.adapter_id);
    let Some(adapter) = adapter.filter(|_| effect.state != EffectState::Confirmed) else {
        return Ok(effect);
    };
    let started = std::time::Instant::now();
    let updated = store
        .dispatch_effect_outside_tx(&effect.tenant, &effect.id, adapter.as_ref())
        .await?;
    st.exec_trace.effect_adapter_invoked = true;
    st.exec_trace.effect_adapter_duration_us = started.elapsed().as_micros() as u64;
    Ok(updated)
}

/// Approves the one action a refusal named.
pub(super) async fn approve_mandate_action(
    store: &PgKernelStore,
    scope: &RequestScope,
    args: Value,
    idem_str: &str,
    st: &mut EisExecState<'_>,
) -> Result<Value, KernelError> {
    let parsed: ApproveMandateActionArgs = parse_typed_args("approve_mandate_action", args)?;
    let approval = store
        .approve_mandate_action(
            &scope.tenant,
            &scope.principal_id,
            &parsed.mandate_id,
            &parsed.approval_digest,
            parsed.ttl_seconds.unwrap_or(APPROVAL_SECS),
            idem_str,
        )
        .await?;
    st.affected_ids.push(parsed.mandate_id);
    st.events.push("kernel.mandate.approved".into());
    Ok(json!({ "approvedDigest": approval.approval_digest, "approval": approval }))
}

/// Shows each open request to the people who may approve it, and a proposal as acceptable only to the other side.
pub(super) fn shape(
    report: &mut ActionSpaceReport,
    scope: &RequestScope,
    amendments: &[Amendment],
    side: Option<&str>,
    approvals: Vec<OpenApproval>,
) {
    let mut actions = Vec::with_capacity(report.actions.len());
    for mut entry in std::mem::take(&mut report.actions) {
        let denial = match entry.verb.as_str() {
            "accept_amendment" => proposed_by_caller(&entry, amendments, scope, side),
            "approve_mandate_action" => {
                let waiting: Vec<ActionSpaceEntry> = approvals
                    .iter()
                    .filter(|open| open.can_approve)
                    .map(|open| approval_entry(&entry, open))
                    .collect();
                if !waiting.is_empty() {
                    actions.extend(waiting);
                    continue;
                }
                Some("no refused action waits for this principal's approval".to_string())
            }
            _ => None,
        };
        if denial.is_some() {
            entry.executable = false;
            entry.denial_reason = denial;
            report.blocked_actions.push(entry);
        } else {
            actions.push(entry);
        }
    }
    report.actions = actions;
    report.approvals = approvals;
}

fn proposed_by_caller(
    entry: &ActionSpaceEntry,
    amendments: &[Amendment],
    scope: &RequestScope,
    side: Option<&str>,
) -> Option<String> {
    let amendment = amendments
        .iter()
        .find(|am| entry.defaults.get("amendmentId") == Some(&json!(am.id)))?;
    match amendment.proposer_party.as_deref() {
        None => Some("the proposal does not say which side made it; propose it again".into()),
        proposer if proposer == side || amendment.proposer_principal_id == scope.principal_id => {
            Some("only the other party accepts a proposed change".into())
        }
        Some(_) => None,
    }
}

fn approval_entry(base: &ActionSpaceEntry, open: &OpenApproval) -> ActionSpaceEntry {
    let request = &open.request;
    ActionSpaceEntry {
        action_id: format!("approve_mandate_action:{}", request.approval_digest),
        description: format!(
            "Approve {} of {} {} once for principal '{}' ({}).",
            request.verb,
            request.amount_minor,
            request.unit,
            request.holder_principal_id,
            request.subject
        ),
        defaults: json!({
            "mandateId": request.mandate_id,
            "approvalDigest": request.approval_digest,
        }),
        ..base.clone()
    }
}
