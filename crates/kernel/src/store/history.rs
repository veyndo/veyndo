//! Append-only history of the mutable kernel rows: each `_in_conn` write records the entities it changed in the same transaction.
use super::PeriodClose;
use crate::replay::EntityKind;
use crate::terms::PeriodBill;
use crate::traits::KernelError;
use sqlx::PgConnection;

/// Who acted when the shop did something by itself because its time had come. A person is named by their principal.
pub const SHOP_WORKER: &str = "shop:worker";

/// Appends the current row of each entity: the complete row as its first event, later only the columns that can change.
macro_rules! append {
    ($conn:expr, $tenant:expr, $ids:expr, $event:expr, $actor:expr, $kind:literal, $table:literal, $agreement:literal, $changed:literal) => {
        sqlx::query!(
            "INSERT INTO public.kernel_state_events (tenant, entity_kind, entity_id, agreement_id, event_type, actor, payload) SELECT t.tenant, '"
                + $kind
                + "', t.id, "
                + $agreement
                + ", $3, $4, CASE WHEN EXISTS (SELECT 1 FROM public.kernel_state_events e WHERE e.tenant = t.tenant AND e.entity_kind = '"
                + $kind
                + "' AND e.entity_id = t.id) THEN jsonb_build_object("
                + $changed
                + ") ELSE to_jsonb(t) END FROM public."
                + $table
                + " t WHERE t.tenant = $1 AND t.id = ANY($2)",
            $tenant,
            $ids,
            $event,
            $actor
        )
        .execute($conn)
        .await
    };
}

/// Balances come from the ledger entries, so an account needs its opening only.
async fn open_accounts(
    conn: &mut PgConnection,
    tenant: &str,
    ids: &[String],
    event: &str,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
    sqlx::query!(
        r#"
            INSERT INTO public.kernel_state_events (tenant, entity_kind, entity_id, agreement_id, event_type, payload)
            SELECT t.tenant, 'ledger_account', t.id, t.agreement_id, $3, to_jsonb(t)
            FROM public.kernel_ledger_accounts t
            WHERE t.tenant = $1 AND t.id = ANY($2) AND NOT EXISTS (
                SELECT 1 FROM public.kernel_state_events e
                WHERE e.tenant = t.tenant AND e.entity_kind = 'ledger_account' AND e.entity_id = t.id
            )
            "#,
        tenant,
        ids,
        event
    )
    .execute(conn)
    .await
}

/// A reservation, and the row that gives one back, is written once and never changes.
async fn reserved(
    conn: &mut PgConnection,
    tenant: &str,
    ids: &[String],
    event: &str,
    actor: Option<&str>,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
    append!(
        conn,
        tenant,
        ids,
        event,
        actor,
        "mandate_spend",
        "kernel_mandate_spend",
        "NULL::text",
        "'amount_minor', t.amount_minor"
    )
}

/// An approval is requested, granted and used; what it approves stays.
async fn approved(
    conn: &mut PgConnection,
    tenant: &str,
    ids: &[String],
    event: &str,
    actor: Option<&str>,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
    append!(
        conn,
        tenant,
        ids,
        event,
        actor,
        "mandate_approval",
        "kernel_mandate_approvals",
        "NULL::text",
        "'approver_principal_id', t.approver_principal_id, 'approver_mandate_id', t.approver_mandate_id, 'approved_at', t.approved_at, 'approved_reference', t.approved_reference, 'expires_at', t.expires_at, 'consumed_at', t.consumed_at, 'consumed_reference', t.consumed_reference"
    )
}

/// Appends an effect on the outside world with its attempts and their result.
async fn carried_out(
    conn: &mut PgConnection,
    tenant: &str,
    ids: &[String],
    event: &str,
    actor: Option<&str>,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
    append!(
        conn,
        tenant,
        ids,
        event,
        actor,
        "effect",
        "kernel_outbox_effects",
        "t.agreement_id",
        "'state', t.state, 'external_ref', t.external_ref, 'attempts', t.attempts, 'last_error', t.last_error, 'updated_at', t.updated_at"
    )
}

/// An offer has a row per version, and only whether it is on sale changes. The history names a version as
/// [`super::offers::history_id`] does.
async fn offered(
    conn: &mut PgConnection,
    tenant: &str,
    ids: &[String],
    event: &str,
    actor: Option<&str>,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
    sqlx::query!(
        r#"
            INSERT INTO public.kernel_state_events (tenant, entity_kind, entity_id, agreement_id, event_type, actor, payload)
            SELECT t.tenant, 'offer', n.name, NULL::text, $3, $4,
                   CASE WHEN EXISTS (SELECT 1 FROM public.kernel_state_events e
                                     WHERE e.tenant = t.tenant AND e.entity_kind = 'offer' AND e.entity_id = n.name)
                        THEN jsonb_build_object('active', t.active) ELSE to_jsonb(t) END
            FROM public.kernel_offers t
            CROSS JOIN LATERAL (SELECT CASE WHEN t.offer_version = 1 THEN t.id ELSE t.id || '|v' || t.offer_version END AS name) n
            WHERE t.tenant = $1 AND n.name = ANY($2)
            "#,
        tenant,
        ids,
        event,
        actor
    )
    .execute(conn)
    .await
}

/// Record that the rows `ids` of `kind` now have the state they hold in this transaction.
///
/// Call it after the write, while the row lock is held, so the sequence follows the order of the changes.
pub(super) async fn record(
    conn: &mut PgConnection,
    tenant: &str,
    kind: EntityKind,
    ids: &[String],
    event: &str,
) -> Result<(), KernelError> {
    record_by(conn, tenant, kind, ids, event, None).await
}

/// Record a change like [`record`] and name who made it.
pub(super) async fn record_by(
    conn: &mut PgConnection,
    tenant: &str,
    kind: EntityKind,
    ids: &[String],
    event: &str,
    actor: Option<&str>,
) -> Result<(), KernelError> {
    if ids.is_empty() {
        return Ok(());
    }
    let written = match kind {
        EntityKind::Principal => append!(
            conn,
            tenant,
            ids,
            event,
            actor,
            "principal",
            "kernel_principals",
            "NULL::text",
            "'party_ref', t.party_ref, 'display_kind', t.display_kind, 'metadata', t.metadata, 'active', t.active, 'revision', t.revision"
        ),
        EntityKind::Mandate => append!(
            conn,
            tenant,
            ids,
            event,
            actor,
            "mandate",
            "kernel_mandates",
            "NULL::text",
            "'role', t.role, 'scope', t.scope, 'delegated_from', t.delegated_from, 'approval_threshold_minor', t.approval_threshold_minor, 'budget_ceiling_minor', t.budget_ceiling_minor, 'budget_unit', t.budget_unit, 'action_ceiling_minor', t.action_ceiling_minor, 'budget_period', t.budget_period, 'spent_minor', t.spent_minor, 'expires_at', t.expires_at, 'active', t.active, 'revision', t.revision"
        ),
        EntityKind::MandateSpend => reserved(conn, tenant, ids, event, actor).await,
        EntityKind::MandateApproval => approved(conn, tenant, ids, event, actor).await,
        EntityKind::ResourcePool => append!(
            conn,
            tenant,
            ids,
            event,
            actor,
            "resource_pool",
            "kernel_resource_pools",
            "NULL::text",
            "'capacity', t.capacity, 'unit', t.unit, 'metadata', t.metadata, 'revision', t.revision"
        ),
        EntityKind::Allocation => append!(
            conn,
            tenant,
            ids,
            event,
            actor,
            "allocation",
            "kernel_allocations",
            "t.agreement_id",
            "'agreement_id', t.agreement_id, 'state', t.state, 'quantity', t.quantity, 'expires_at', t.expires_at, 'revision', t.revision"
        ),
        EntityKind::Evaluator => append!(
            conn,
            tenant,
            ids,
            event,
            actor,
            "evaluator",
            "kernel_evaluator_registry",
            "NULL::text",
            "'status', t.status, 'metadata', t.metadata, 'revision', t.revision"
        ),
        EntityKind::ModelLock => append!(
            conn,
            tenant,
            ids,
            event,
            actor,
            "model_lock",
            "kernel_model_locks",
            "NULL::text",
            "'status', t.status"
        ),
        EntityKind::Offer => offered(conn, tenant, ids, event, actor).await,
        EntityKind::Quote => append!(
            conn,
            tenant,
            ids,
            event,
            actor,
            "quote",
            "kernel_quotes",
            "NULL::text",
            "'consumed', t.consumed"
        ),
        EntityKind::Agreement => append!(
            conn,
            tenant,
            ids,
            event,
            actor,
            "agreement",
            "kernel_agreements",
            "t.id",
            "'state', t.state, 'revision', t.revision"
        ),
        EntityKind::Amendment => append!(
            conn,
            tenant,
            ids,
            event,
            actor,
            "amendment",
            "kernel_amendments",
            "t.agreement_id",
            "'state', t.state, 'approved_by_principal_id', t.approved_by_principal_id"
        ),
        EntityKind::Obligation => append!(
            conn,
            tenant,
            ids,
            event,
            actor,
            "obligation",
            "kernel_obligations",
            "t.agreement_id",
            "'state', t.state, 'overdue_at', t.overdue_at, 'revision', t.revision"
        ),
        EntityKind::Effect => carried_out(conn, tenant, ids, event, actor).await,
        EntityKind::LedgerAccount => open_accounts(conn, tenant, ids, event).await,
        EntityKind::AgreementTerms => {
            return Err(KernelError::internal(
                "amended terms are recorded by the insert of their row",
            ));
        }
        EntityKind::MeterPeriod => {
            return Err(KernelError::internal(
                "a metered period is recorded by its close",
            ));
        }
    };
    written.map_err(|e| {
        KernelError::internal(format!("record {} history failed: {e}", kind.as_str()))
    })?;
    Ok(())
}

/// The identity of a closed metering period in the history.
pub(super) fn meter_period_id(agreement_id: &str, period_key: &str) -> String {
    format!("{agreement_id}|{period_key}")
}

/// Record the one-way close of a metering period: its usage, the bill with the terms it follows, and the key that closed it.
pub(super) async fn record_meter_close(
    conn: &mut PgConnection,
    close: &PeriodClose<'_>,
    bill: &PeriodBill,
) -> Result<(), KernelError> {
    let json = serde_json::to_value(bill)
        .map_err(|e| KernelError::internal(format!("serialize period bill failed: {e}")))?;
    sqlx::query!(
        r#"
        INSERT INTO public.kernel_state_events (tenant, entity_kind, entity_id, agreement_id, event_type, actor, payload)
        SELECT m.tenant, 'meter_period', $4, m.agreement_id, 'meter.closed', $8,
               jsonb_build_object('agreement_id', m.agreement_id, 'period_key', m.period_key,
                                  'quantity', SUM(m.quantity)::bigint, 'readings', count(*)::bigint,
                                  'total_minor', $5::bigint, 'idempotency_key', $6::text,
                                  'bill', $7::jsonb)
        FROM public.kernel_meter_readings m
        WHERE m.tenant = $1 AND m.agreement_id = $2 AND m.period_key = $3
        GROUP BY m.tenant, m.agreement_id, m.period_key
        "#,
        close.tenant,
        close.agreement_id,
        close.period_key,
        meter_period_id(close.agreement_id, close.period_key),
        bill.total_minor,
        close.idempotency_key,
        json,
        close.actor
    )
    .execute(conn)
    .await
    .map_err(|e| KernelError::internal(format!("record meter close failed: {e}")))?;
    Ok(())
}
