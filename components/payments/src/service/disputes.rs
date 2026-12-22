//! Disputes of a shop: verified provider reports enter the ledger with their held funds and events; merchants read them, collect evidence (prefilled from the order, its shipments and the shop's policies) and submit or accept through durable provider jobs.
use crate::domain::attempt::Attempt;
use crate::domain::dispute_evidence::suggest;
use crate::domain::disputes::{self, Evidence, needs_response};
use crate::domain::receipt_ref::identity;
use crate::domain::settlements;
use crate::store::disputes::{self as store, Dispute};
use crate::store::order_ledger::order_document;
use crate::store::{attempts, commands, kernel_ledger};
use crate::types::events::DisputeRecorded;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict};
use veyndo_identity::{merchant, permit};

/// The provider operations of a dispute; each is a durable job of the attempt.
pub const OPERATIONS: [&str; 3] = ["dispute_sync", "dispute_evidence", "dispute_accept"];

/// Admits every dispute a verified provider answer reports for the attempt, inside the worker transaction.
pub async fn admit(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    p: &Attempt,
    op: &str,
    answer: &Value,
) -> Result<()> {
    let mut reports = disputes::reported(answer)?;
    if ["dispute_evidence", "dispute_accept"].contains(&op) {
        reports.push(disputes::answered(answer)?);
    }
    if reports.is_empty() {
        return Ok(());
    }
    if !p.ctx().can("disputes") {
        return Err(bad("Method does not declare disputes"));
    }
    identity(p, answer)?;
    let account = p
        .ctx()
        .account_ref
        .as_str()
        .ok_or(bad("Payment account missing"))?
        .to_owned();
    let captured = settlements::captured(p);
    for report in &reports {
        let reason = report.validate(p, captured)?;
        let stored = store::upsert(tx, p, &account, report, reason).await?;
        let held = store::held_minor(tx, &p.tenant, &p.id).await?;
        // A dispute cannot hold back more than the captured money left after refunds.
        if held > captured.saturating_sub(p.refunded) && !disputes::terminal(&report.status) {
            return Err(bad("Disputed funds exceed the captured balance"));
        }
        kernel_ledger::disputed(
            tx,
            p,
            &report.id,
            report.status == "lost",
            (stored.withdrawn_minor, stored.reinstated_minor),
        )
        .await?;
        // The risk history learns what the dispute showed; guaranteed orders file a claim.
        crate::service::risk::dispute(
            tx,
            p,
            (&stored.id, &report.status, reason, report.amount_minor),
        )
        .await?;
        let submitted = op == "dispute_evidence" && report.evidence_submitted_at.is_some();
        let kind = disputes::event_kind(stored.previous.as_deref(), &report.status)
            .or(submitted.then_some("payment.dispute.evidence_submitted"));
        if let Some(kind) = kind {
            let event = DisputeRecorded {
                dispute_id: &stored.id,
                attempt_id: &p.id,
                order_id: &p.order,
                status: &report.status,
                reason,
                amount_minor: report.amount_minor,
                currency: &p.currency,
                currency_scale: p.currency_scale,
                evidence_due_by: report.evidence_due_by.as_deref(),
                held_minor: held,
                provider: &p.provider,
                environment: &p.environment,
            };
            veyndo_core::events::emit_as(&mut **tx, &p.tenant, kind, &event).await?;
            if submitted && kind != "payment.dispute.evidence_submitted" {
                veyndo_core::events::emit_as(
                    &mut **tx,
                    &p.tenant,
                    "payment.dispute.evidence_submitted",
                    &event,
                )
                .await?;
            }
        }
    }
    Ok(())
}

/// The refundable balance of a payment after dispute holds; refund admission uses the same rule.
pub async fn held(tx: &mut sqlx::PgConnection, p: &Attempt) -> Result<i64> {
    store::held_minor(tx, &p.tenant, &p.id).await
}

/// The merchant projection of one dispute.
fn project(d: &Dispute) -> Value {
    json!({"id":d.id,"attemptId":d.attempt_id,"orderId":d.order_id,"orderNumber":d.order_number,"provider":d.provider,"environment":d.environment,"providerDisputeId":d.provider_dispute_id,"status":d.status,"reason":d.reason,"amountMinor":d.amount_minor,"currency":d.currency,"currencyScale":d.currency_scale,"captureId":d.capture_id,"withdrawnMinor":d.withdrawn_minor,"reinstatedMinor":d.reinstated_minor,"heldMinor":d.held(),"chargebackMinor":if d.status=="lost"{d.held()}else{0},"fees":d.fees,"evidenceDueBy":d.evidence_due_by,"networkReasonCode":d.network_reason_code,"evidenceRevision":d.evidence_revision,"evidenceSubmittedAt":d.evidence_submitted_at,"openedAt":d.opened_at,"closedAt":d.closed_at,"updatedAt":d.updated_at,"canRespond":needs_response(&d.status) && d.evidence_submitted_at.is_none()})
}

/// The JSON fields `list` reads.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ListInput {
    #[serde(deserialize_with = "lenient")]
    attempt_id: Option<String>,
}

/// The shop's disputes (or one payment's) with their totals per currency.
pub async fn list(a: &State, h: &RequestContext, input: &Value) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.read")?;
    let args: ListInput = view(input);
    let rows = store::list(a, &t, args.attempt_id.as_deref()).await?;
    let mut totals = std::collections::BTreeMap::<String, (i64, i64, usize)>::new();
    for d in rows
        .iter()
        .filter(|d| d.closed_at.is_none() || d.status == "lost")
    {
        let entry = totals.entry(d.currency.clone()).or_default();
        if d.status == "lost" {
            entry.1 += d.held();
        } else {
            entry.0 += d.held();
            entry.2 += 1;
        }
    }
    Ok(json!({
        "disputes": rows.iter().map(project).collect::<Vec<_>>(),
        "totals": totals.iter().map(|(c,(held,lost,open))| json!({"currency":c,"heldMinor":held,"chargebackMinor":lost,"open":open})).collect::<Vec<_>>(),
        "limit": 200
    }))
}

async fn owned(a: &State, t: &str, id: &str) -> Result<Dispute> {
    store::get(a, t, id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Dispute not found".into()))
}

/// One dispute with its saved evidence and the evidence the shop already holds for its order.
pub async fn read(a: &State, h: &RequestContext, id: &str) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.read")?;
    let d = owned(a, &t, id).await?;
    let order = order_document(&a.db, &t, &d.order_id).await?;
    let mut v = project(&d);
    if let Some(fields) = v.as_object_mut() {
        fields.insert("evidence".into(), d.evidence.clone());
        fields.insert("suggestedEvidence".into(), json!(suggest(&order)));
    }
    Ok(v)
}

/// The JSON fields of an evidence draft.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SaveInput {
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
    evidence: Value,
}

/// Saves the merchant's evidence draft under optimistic concurrency.
pub async fn save(a: &State, h: &RequestContext, id: &str, input: &Value) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.manage")?;
    let args: SaveInput = view(input);
    let evidence: Evidence = serde_json::from_value(args.evidence)
        .map_err(|_| bad("Unknown or invalid evidence field"))?;
    evidence.validate()?;
    let d = owned(a, &t, id).await?;
    if !needs_response(&d.status) || d.evidence_submitted_at.is_some() {
        return Err(conflict("Dispute no longer accepts evidence"));
    }
    let mut tx = a.db.begin().await?;
    let revision = store::save_evidence(
        &mut tx,
        &t,
        id,
        args.revision.ok_or(bad("revision required"))?,
        &json!(evidence),
    )
    .await?;
    tx.commit().await?;
    Ok(json!({"id":id,"evidenceRevision":revision}))
}

/// The JSON fields of a submit or accept command.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CommandInput {
    #[serde(deserialize_with = "lenient")]
    approve: Option<bool>,
    #[serde(deserialize_with = "lenient")]
    request_key: Option<String>,
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
}

/// Submits the saved evidence (`submit`) or accepts the dispute as lost (`accept`) through a provider job.
pub async fn command(
    a: &State,
    h: &RequestContext,
    id: &str,
    operation: &str,
    input: &Value,
) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.manage")?;
    let args: CommandInput = view(input);
    if args.approve != Some(true) {
        return Err(bad("approve=true required"));
    }
    let key = args
        .request_key
        .as_deref()
        .ok_or(bad("requestKey required"))?;
    let d = owned(a, &t, id).await?;
    if !needs_response(&d.status) || d.evidence_submitted_at.is_some() {
        return Err(conflict("Dispute no longer accepts a response"));
    }
    let (op, body) = match operation {
        "submit" => {
            if args.revision != Some(d.evidence_revision) {
                return Err(conflict("Evidence changed; review it before submitting"));
            }
            let evidence: Evidence = serde_json::from_value(d.evidence.clone())
                .map_err(|_| bad("Stored evidence is invalid"))?;
            if evidence.is_empty() {
                return Err(bad("Add evidence before submitting"));
            }
            (
                "dispute_evidence",
                json!({"disputeId":d.provider_dispute_id,"submit":true,"evidence":evidence,"evidenceRevision":d.evidence_revision}),
            )
        }
        "accept" => ("dispute_accept", json!({"disputeId":d.provider_dispute_id})),
        _ => return Err(bad("Unknown dispute operation")),
    };
    commands::enqueue(a, h, &d.attempt_id, op, key, &body).await
}

/// Queues a provider dispute synchronization for one payment.
pub async fn sync(a: &State, h: &RequestContext, attempt: &str, key: &str) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "payments.read")?;
    let p = attempts::find(&a.db, &t, attempt)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Payment not found".into()))?;
    if !p.ctx().can("disputes") {
        return Err(bad("Method does not declare disputes"));
    }
    commands::enqueue(a, h, attempt, "dispute_sync", key, &json!({})).await
}
