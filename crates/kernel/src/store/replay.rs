//! Reads kernel rows next to what their history, attestations and ledger entries rebuild, page by page.
use super::PgKernelStore;
use crate::replay::{EntityKind, Pair, ReplayReport};
use crate::traits::KernelError;
use sqlx::PgConnection;

/// Rows compared per statement; each statement sees rows and history of one snapshot.
const PAGE: i64 = 200;
/// One page of a table: the ids that have a row or a history, each with the stored row and the row its events
/// fill into an empty record. `$scope` limits the rows to agreement `$2`, `$settled` is the obligation evidence.
macro_rules! page {
    ($conn:expr, $tenant:expr, $agreement:expr, $after:expr, $kind:literal, $table:literal, $scope:literal, $settled:literal, $derived:literal) => {
        sqlx::query_as!(
            Pair,
            "WITH ids AS (SELECT t.id FROM public."
                + $table
                + " t WHERE t.tenant = $1 AND t.id > $3 AND ($2::text IS NULL OR "
                + $scope
                + ") UNION SELECT e.entity_id FROM public.kernel_state_events e WHERE e.tenant = $1 AND e.entity_kind = '"
                + $kind
                + "' AND e.entity_id > $3 AND ($2::text IS NULL OR e.agreement_id = $2) ORDER BY 1 LIMIT $4) SELECT ids.id AS \"id!\", (SELECT to_jsonb(t) FROM public."
                + $table
                + " t WHERE t.tenant = $1 AND t.id = ids.id) AS stored, (SELECT to_jsonb(jsonb_populate_record(NULL::public."
                + $table
                + ", jsonb_object_agg(f.key, f.value ORDER BY e.seq)))"
                + $derived
                + " FROM public.kernel_state_events e CROSS JOIN LATERAL jsonb_each(e.payload) f WHERE e.tenant = $1 AND e.entity_kind = '"
                + $kind
                + "' AND e.entity_id = ids.id HAVING count(*) > 0) AS replayed, "
                + $settled
                + " AS \"settled!\", (SELECT count(*) FROM public.kernel_state_events e WHERE e.tenant = $1 AND e.entity_kind = '"
                + $kind
                + "' AND e.entity_id = ids.id) AS \"events!\" FROM ids ORDER BY ids.id",
            $tenant,
            $agreement,
            $after,
            PAGE
        )
        .fetch_all($conn)
        .await
    };
}

/// Closed metering periods: usage and count of the readings against what the close recorded.
async fn meter_page(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: Option<&str>,
    after: &str,
) -> Result<Vec<Pair>, sqlx::Error> {
    sqlx::query_as!(
        Pair,
        r#"
        WITH closed AS (
            SELECT m.agreement_id || '|' || m.period_key AS id,
                   jsonb_build_object('agreement_id', m.agreement_id, 'period_key', m.period_key,
                                      'quantity', SUM(m.quantity)::bigint, 'readings', count(*)::bigint,
                                      'closed', bool_and(m.period_closed)) AS row
            FROM public.kernel_meter_readings m
            WHERE m.tenant = $1 AND ($2::text IS NULL OR m.agreement_id = $2)
            GROUP BY m.agreement_id, m.period_key HAVING bool_or(m.period_closed)
        ), ids AS (
            SELECT id FROM closed WHERE id > $3
            UNION SELECT e.entity_id FROM public.kernel_state_events e
            WHERE e.tenant = $1 AND e.entity_kind = 'meter_period' AND e.entity_id > $3
              AND ($2::text IS NULL OR e.agreement_id = $2)
            ORDER BY 1 LIMIT $4
        )
        SELECT ids.id AS "id!", (SELECT closed.row FROM closed WHERE closed.id = ids.id) AS stored,
               (SELECT jsonb_build_object('agreement_id', e.payload->'agreement_id', 'period_key', e.payload->'period_key',
                                          'quantity', e.payload->'quantity', 'readings', e.payload->'readings', 'closed', true)
                FROM public.kernel_state_events e
                WHERE e.tenant = $1 AND e.entity_kind = 'meter_period' AND e.entity_id = ids.id
                ORDER BY e.seq DESC LIMIT 1) AS replayed,
               false AS "settled!",
               (SELECT count(*) FROM public.kernel_state_events e
                WHERE e.tenant = $1 AND e.entity_kind = 'meter_period' AND e.entity_id = ids.id) AS "events!"
        FROM ids ORDER BY ids.id
        "#,
        tenant,
        agreement,
        after,
        PAGE
    )
    .fetch_all(conn)
    .await
}

/// The terms accepted amendments put in force; the amendment names the row.
async fn terms_page(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: Option<&str>,
    after: &str,
) -> Result<Vec<Pair>, sqlx::Error> {
    sqlx::query_as!(
        Pair,
        r#"
        WITH ids AS (
            SELECT t.amendment_id AS id FROM public.kernel_agreement_terms t
            WHERE t.tenant = $1 AND t.amendment_id > $3 AND ($2::text IS NULL OR t.agreement_id = $2)
            UNION SELECT e.entity_id FROM public.kernel_state_events e
            WHERE e.tenant = $1 AND e.entity_kind = 'agreement_terms' AND e.entity_id > $3
              AND ($2::text IS NULL OR e.agreement_id = $2)
            ORDER BY 1 LIMIT $4
        )
        SELECT ids.id AS "id!",
               (SELECT to_jsonb(t) FROM public.kernel_agreement_terms t
                WHERE t.tenant = $1 AND t.amendment_id = ids.id) AS stored,
               (SELECT to_jsonb(jsonb_populate_record(NULL::public.kernel_agreement_terms,
                                                      jsonb_object_agg(f.key, f.value ORDER BY e.seq)))
                FROM public.kernel_state_events e CROSS JOIN LATERAL jsonb_each(e.payload) f
                WHERE e.tenant = $1 AND e.entity_kind = 'agreement_terms' AND e.entity_id = ids.id
                HAVING count(*) > 0) AS replayed,
               false AS "settled!",
               (SELECT count(*) FROM public.kernel_state_events e
                WHERE e.tenant = $1 AND e.entity_kind = 'agreement_terms' AND e.entity_id = ids.id) AS "events!"
        FROM ids ORDER BY ids.id
        "#,
        tenant,
        agreement,
        after,
        PAGE
    )
    .fetch_all(conn)
    .await
}

/// What a mandate has bound follows from its reservations alone, whatever the row says. One with a period keeps no sum:
/// what it has bound depends on the time and is read from the reservations.
async fn mandate_page(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: Option<&str>,
    after: &str,
) -> Result<Vec<Pair>, sqlx::Error> {
    page!(
        conn,
        tenant,
        agreement,
        after,
        "mandate",
        "kernel_mandates",
        "false",
        "false",
        " || (SELECT jsonb_build_object('spent_minor', COALESCE(SUM(s.amount_minor), 0)::bigint) FROM public.kernel_mandate_spend s JOIN public.kernel_mandates m ON m.tenant = s.tenant AND m.id = s.mandate_id AND m.budget_unit = s.unit AND m.budget_period IS NULL WHERE s.tenant = $1 AND s.mandate_id = ids.id)"
    )
}

/// The amounts actions counted against mandates.
async fn spend_page(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: Option<&str>,
    after: &str,
) -> Result<Vec<Pair>, sqlx::Error> {
    page!(
        conn,
        tenant,
        agreement,
        after,
        "mandate_spend",
        "kernel_mandate_spend",
        "false",
        "false",
        ""
    )
}

/// The requests and approvals of single actions.
async fn approval_page(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: Option<&str>,
    after: &str,
) -> Result<Vec<Pair>, sqlx::Error> {
    page!(
        conn,
        tenant,
        agreement,
        after,
        "mandate_approval",
        "kernel_mandate_approvals",
        "false",
        "false",
        ""
    )
}

/// The versions of the offers, each under its name in the history.
async fn offer_page(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: Option<&str>,
    after: &str,
) -> Result<Vec<Pair>, sqlx::Error> {
    sqlx::query_as!(
        Pair,
        r#"
        WITH versions AS (
            SELECT CASE WHEN t.offer_version = 1 THEN t.id ELSE t.id || '|v' || t.offer_version END AS id, to_jsonb(t) AS row
            FROM public.kernel_offers t
            WHERE t.tenant = $1 AND ($2::text IS NULL OR (t.id, t.offer_version) = (
                SELECT g.offer_id, g.offer_version FROM public.kernel_agreements g WHERE g.tenant = $1 AND g.id = $2))
        ), ids AS (
            SELECT id FROM versions WHERE id > $3
            UNION SELECT e.entity_id FROM public.kernel_state_events e
            WHERE e.tenant = $1 AND e.entity_kind = 'offer' AND e.entity_id > $3 AND $2::text IS NULL
            ORDER BY 1 LIMIT $4
        )
        SELECT ids.id AS "id!", (SELECT versions.row FROM versions WHERE versions.id = ids.id) AS stored,
               (SELECT to_jsonb(jsonb_populate_record(NULL::public.kernel_offers, jsonb_object_agg(f.key, f.value ORDER BY e.seq)))
                FROM public.kernel_state_events e CROSS JOIN LATERAL jsonb_each(e.payload) f
                WHERE e.tenant = $1 AND e.entity_kind = 'offer' AND e.entity_id = ids.id HAVING count(*) > 0) AS replayed,
               false AS "settled!",
               (SELECT count(*) FROM public.kernel_state_events e
                WHERE e.tenant = $1 AND e.entity_kind = 'offer' AND e.entity_id = ids.id) AS "events!"
        FROM ids ORDER BY ids.id
        "#,
        tenant,
        agreement,
        after,
        PAGE
    )
    .fetch_all(conn)
    .await
}

async fn page(
    conn: &mut PgConnection,
    kind: EntityKind,
    tenant: &str,
    agreement: Option<&str>,
    after: &str,
) -> Result<Vec<Pair>, sqlx::Error> {
    match kind {
        EntityKind::Principal => page!(
            conn,
            tenant,
            agreement,
            after,
            "principal",
            "kernel_principals",
            "t.id IN (SELECT a.attester_principal_id FROM public.kernel_attestations a WHERE a.tenant = $1 AND a.agreement_id = $2 UNION SELECT q.principal_id FROM public.kernel_agreements g JOIN public.kernel_quotes q ON q.tenant = g.tenant AND q.id = g.quote_id WHERE g.tenant = $1 AND g.id = $2)",
            "false",
            ""
        ),
        EntityKind::Mandate => mandate_page(conn, tenant, agreement, after).await,
        EntityKind::MandateSpend => spend_page(conn, tenant, agreement, after).await,
        EntityKind::MandateApproval => approval_page(conn, tenant, agreement, after).await,
        EntityKind::ResourcePool => page!(
            conn,
            tenant,
            agreement,
            after,
            "resource_pool",
            "kernel_resource_pools",
            "t.id IN (SELECT a.pool_id FROM public.kernel_allocations a WHERE a.tenant = $1 AND a.agreement_id = $2)",
            "false",
            ""
        ),
        EntityKind::Allocation => page!(
            conn,
            tenant,
            agreement,
            after,
            "allocation",
            "kernel_allocations",
            "t.agreement_id = $2",
            "false",
            ""
        ),
        EntityKind::Evaluator => page!(
            conn,
            tenant,
            agreement,
            after,
            "evaluator",
            "kernel_evaluator_registry",
            "false",
            "false",
            ""
        ),
        EntityKind::ModelLock => page!(
            conn,
            tenant,
            agreement,
            after,
            "model_lock",
            "kernel_model_locks",
            "t.id = (SELECT g.model_lock_id FROM public.kernel_agreements g WHERE g.tenant = $1 AND g.id = $2)",
            "false",
            ""
        ),
        EntityKind::Offer => offer_page(conn, tenant, agreement, after).await,
        EntityKind::Quote => page!(
            conn,
            tenant,
            agreement,
            after,
            "quote",
            "kernel_quotes",
            "t.id = (SELECT g.quote_id FROM public.kernel_agreements g WHERE g.tenant = $1 AND g.id = $2)",
            "false",
            ""
        ),
        EntityKind::Agreement => page!(
            conn,
            tenant,
            agreement,
            after,
            "agreement",
            "kernel_agreements",
            "t.id = $2",
            "false",
            ""
        ),
        EntityKind::Amendment => page!(
            conn,
            tenant,
            agreement,
            after,
            "amendment",
            "kernel_amendments",
            "t.agreement_id = $2",
            "false",
            ""
        ),
        EntityKind::Obligation => page!(
            conn,
            tenant,
            agreement,
            after,
            "obligation",
            "kernel_obligations",
            "t.agreement_id = $2",
            "EXISTS (SELECT 1 FROM public.kernel_attestations a WHERE a.tenant = $1 AND a.obligation_id = ids.id AND a.satisfies)",
            ""
        ),
        // The opening event names the account; balance and revision follow from its ledger entries alone.
        EntityKind::LedgerAccount => page!(
            conn,
            tenant,
            agreement,
            after,
            "ledger_account",
            "kernel_ledger_accounts",
            "(t.agreement_id = $2 OR t.id IN (SELECT n.account_id FROM public.kernel_ledger_entries n JOIN public.kernel_ledger_transactions x ON x.tenant = n.tenant AND x.id = n.transaction_id WHERE x.tenant = $1 AND x.agreement_id = $2))",
            "false",
            " || (SELECT jsonb_build_object('balance_minor', COALESCE(SUM(n.debit_minor - n.credit_minor), 0)::bigint, 'revision', 1 + count(DISTINCT n.transaction_id)) FROM public.kernel_ledger_entries n WHERE n.tenant = $1 AND n.account_id = ids.id)"
        ),
        EntityKind::Effect => page!(
            conn,
            tenant,
            agreement,
            after,
            "effect",
            "kernel_outbox_effects",
            "t.agreement_id = $2",
            "false",
            ""
        ),
        EntityKind::AgreementTerms => terms_page(conn, tenant, agreement, after).await,
        EntityKind::MeterPeriod => meter_page(conn, tenant, agreement, after).await,
    }
}

impl PgKernelStore {
    /// Rebuild the kernel state from its history into empty rows and compare every row with the stored one.
    ///
    /// With `agreement_id` the replay covers the agreement and everything it rests on, otherwise the whole tenant.
    /// It only reads. Obligation states follow from attestations and balances from ledger entries, so a satisfied
    /// obligation without evidence or a balance without entries shows up even if its event says otherwise.
    pub async fn replay_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: Option<&str>,
    ) -> Result<ReplayReport, KernelError> {
        let mut report = ReplayReport::default();
        for kind in EntityKind::ALL {
            let mut after = String::new();
            loop {
                let rows = page(&mut *conn, kind, tenant, agreement_id, &after)
                    .await
                    .map_err(|e| {
                        KernelError::internal(format!("replay {} failed: {e}", kind.as_str()))
                    })?;
                let full = rows.len() as i64 == PAGE;
                if let Some(last) = rows.last() {
                    after.clone_from(&last.id);
                }
                for pair in rows {
                    report.compare(kind, pair);
                }
                if !full {
                    break;
                }
            }
        }
        report.matches = report.difference_count == 0;
        Ok(report)
    }

    /// Rebuild and compare the whole kernel state of one tenant.
    pub async fn replay_tenant(&self, tenant: &str) -> Result<ReplayReport, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let report = Self::replay_in_conn(&mut tx, tenant, None).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit replay failed: {e}")))?;
        Ok(report)
    }
}
