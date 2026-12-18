//! Ring-0 PostgreSQL 7-atom store enforcing tenant RLS, pool locking, conservation triggers, and outbox isolation.
use crate::allocation::{Allocation, AllocationState, ResourcePool, TimeWindow};
use crate::binding::{Agreement, ModelLock, OfferVersion, Quote};
use crate::effects::{Attestation, EffectOutcome, EffectState, MeterReading, OutboxEffect};
use crate::ledger::{EntrySide, LedgerAccount, LedgerTransaction};
use crate::obligation_dag::{ObligationDag, ObligationNode, ObligationState};
use crate::principal::{Mandate, Principal};
use crate::traits::{EffectAdapterPort, KernelError, ValuationPort, VersionedPortId, canonical_sha256};
use crate::valuation::ValuationInput;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Row, Transaction};
use std::collections::{BTreeMap, BTreeSet};

const KERNEL_INIT_SQL: &str = include_str!("../../../migrations/kernel/0001-kernel-atoms.sql");

/// Input payload for atomically enqueueing an external effect during an ACID transaction.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewOutboxEffect {
    pub tenant: String,
    pub id: String,
    pub agreement_id: Option<String>,
    pub obligation_id: Option<String>,
    pub adapter_id: String,
    pub action: String,
    pub payload: serde_json::Value,
    pub idempotency_key: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MandateScopeDoc {
    #[serde(default)]
    allowed_actions: BTreeSet<String>,
    #[serde(default)]
    approvals: BTreeSet<String>,
}

/// PostgreSQL-backed authoritative Ring-0 store for the 7 irreducible economic atoms.
#[derive(Clone, Debug)]
pub struct PgKernelStore {
    pool: PgPool,
}

impl PgKernelStore {
    /// Wrap a PostgreSQL pool with Ring-0 atomic kernel semantics.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Borrow the underlying PostgreSQL pool for diagnostic inspection.
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Apply the standalone 18-table kernel migration idempotently under an advisory transaction lock.
    pub async fn apply_kernel_migrations(&self) -> Result<(), KernelError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| KernelError::internal(format!("begin kernel migration tx failed: {e}")))?;
        sqlx::raw_sql("SELECT pg_advisory_xact_lock(7000001)")
            .execute(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("kernel migration lock failed: {e}")))?;

        let has_migrations: bool = sqlx::raw_sql(
            "SELECT to_regclass('public.kernel_migrations') IS NOT NULL",
        )
        .fetch_one(&mut *tx)
        .await
        .and_then(|row| row.try_get::<bool, _>(0))
        .map_err(|e| KernelError::internal(format!("check kernel_migrations table failed: {e}")))?;

        if has_migrations {
            let applied: bool = sqlx::raw_sql(
                "SELECT EXISTS (SELECT 1 FROM public.kernel_migrations WHERE id = '0001-kernel-atoms')",
            )
            .fetch_one(&mut *tx)
            .await
            .and_then(|row| row.try_get::<bool, _>(0))
            .map_err(|e| KernelError::internal(format!("check kernel migration row failed: {e}")))?;
            if applied {
                tx.commit()
                    .await
                    .map_err(|e| KernelError::internal(format!("commit noop migration failed: {e}")))?;
                return Ok(());
            }
        }

        sqlx::raw_sql(KERNEL_INIT_SQL)
            .execute(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("kernel migration failed: {e}")))?;
        let _checksum = canonical_sha256(&KERNEL_INIT_SQL).map_err(KernelError::internal)?;
        sqlx::raw_sql(
            "INSERT INTO public.kernel_migrations (id, checksum) VALUES ('0001-kernel-atoms', 'kernel-atoms-0001') ON CONFLICT (id) DO NOTHING",
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("kernel migration tracking failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit kernel migration failed: {e}")))?;
        Ok(())
    }

    /// List all public tables present in the connected PostgreSQL database.
    pub async fn table_inventory(&self) -> Result<Vec<String>, KernelError> {
        let rows = sqlx::query_scalar!(
            r#"SELECT tablename AS "tablename!" FROM pg_tables WHERE schemaname = 'public' ORDER BY tablename"#
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| KernelError::internal(format!("table inventory failed: {e}")))?;
        Ok(rows)
    }

    async fn begin_tenant_tx(&self, tenant: &str) -> Result<Transaction<'_, Postgres>, KernelError> {
        if tenant.trim().is_empty() {
            return Err(KernelError::unauthorized("tenant scope must not be empty"));
        }
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| KernelError::internal(format!("begin tx failed: {e}")))?;
        sqlx::query!(
            r#"SELECT set_config('rac.system', 'off', true) AS "system_mode!", set_config('rac.tenant', $1, true) AS "tenant_mode!""#,
            tenant
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("set RLS tenant failed: {e}")))?;
        Ok(tx)
    }

    /// Atom 1: Upsert a tenant-scoped external/internal Principal.
    pub async fn upsert_principal(&self, principal: &Principal) -> Result<Principal, KernelError> {
        if principal.id.trim().is_empty() || principal.party_ref.trim().is_empty() {
            return Err(KernelError::validation("principal id and party_ref required"));
        }
        let mut tx = self.begin_tenant_tx(&principal.tenant).await?;
        let rev = sqlx::query_scalar!(
            r#"
            INSERT INTO public.kernel_principals (tenant, id, party_ref, display_kind, active, revision)
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (tenant, id) DO UPDATE SET
                party_ref = EXCLUDED.party_ref,
                display_kind = EXCLUDED.display_kind,
                active = EXCLUDED.active,
                revision = public.kernel_principals.revision + 1
            RETURNING revision AS "revision!"
            "#,
            principal.tenant,
            principal.id,
            principal.party_ref,
            principal.display_kind,
            principal.active,
            principal.revision.max(1)
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("upsert principal failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit principal failed: {e}")))?;
        let mut out = principal.clone();
        out.revision = rev;
        Ok(out)
    }

    /// Atom 1: Upsert a verifiable Mandate with budget ceiling and approval threshold.
    pub async fn upsert_mandate(&self, mandate: &Mandate) -> Result<(), KernelError> {
        let mut tx = self.begin_tenant_tx(&mandate.tenant).await?;
        let scope_json = serde_json::to_value(MandateScopeDoc {
            allowed_actions: mandate.allowed_actions.clone(),
            approvals: BTreeSet::new(),
        })
        .map_err(|e| KernelError::internal(format!("serialize mandate scope failed: {e}")))?;
        sqlx::query!(
            r#"
            INSERT INTO public.kernel_mandates (
                tenant, id, principal_id, role, scope, delegated_from,
                approval_threshold_minor, budget_ceiling_minor, budget_unit,
                spent_minor, expires_at, active, revision
            )
            VALUES (
                $1, $2, $3, $4, $5, $6,
                $7, $8, $9,
                $10, CASE WHEN $11::bigint IS NULL THEN NULL ELSE to_timestamp(($11::bigint)::double precision) END,
                $12, $13
            )
            ON CONFLICT (tenant, id) DO UPDATE SET
                role = EXCLUDED.role,
                scope = EXCLUDED.scope,
                delegated_from = EXCLUDED.delegated_from,
                approval_threshold_minor = EXCLUDED.approval_threshold_minor,
                budget_ceiling_minor = EXCLUDED.budget_ceiling_minor,
                budget_unit = EXCLUDED.budget_unit,
                expires_at = EXCLUDED.expires_at,
                active = EXCLUDED.active,
                revision = public.kernel_mandates.revision + 1
            "#,
            mandate.tenant,
            mandate.id,
            mandate.principal_id,
            mandate.role,
            scope_json,
            mandate.delegated_from,
            mandate.approval_threshold_minor,
            mandate.budget_ceiling_minor,
            mandate.budget_unit,
            mandate.spent_minor,
            mandate.expires_at_epoch_secs,
            mandate.active,
            mandate.revision.max(1)
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("upsert mandate failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit mandate failed: {e}")))?;
        Ok(())
    }

    /// Atom 1: Record an explicit mandate approval digest (`approve_mandate_action`).
    pub async fn approve_mandate_action(
        &self,
        tenant: &str,
        mandate_id: &str,
        approval_digest: &str,
    ) -> Result<i64, KernelError> {
        if approval_digest.trim().is_empty() {
            return Err(KernelError::validation("approval_digest required"));
        }
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let row = sqlx::query!(
            r#"
            SELECT scope AS "scope!", active AS "active!"
            FROM public.kernel_mandates
            WHERE tenant = $1 AND id = $2
            FOR UPDATE
            "#,
            tenant,
            mandate_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("lock mandate failed: {e}")))?
        .ok_or_else(|| KernelError::unauthorized(format!("mandate '{mandate_id}' not found")))?;
        if !row.active {
            return Err(KernelError::unauthorized("cannot approve revoked mandate"));
        }
        let mut doc: MandateScopeDoc =
            serde_json::from_value(row.scope).unwrap_or(MandateScopeDoc {
                allowed_actions: BTreeSet::new(),
                approvals: BTreeSet::new(),
            });
        doc.approvals.insert(approval_digest.to_string());
        let new_scope = serde_json::to_value(&doc)
            .map_err(|e| KernelError::internal(format!("serialize approval failed: {e}")))?;
        let rev = sqlx::query_scalar!(
            r#"
            UPDATE public.kernel_mandates
            SET scope = $3, revision = revision + 1
            WHERE tenant = $1 AND id = $2
            RETURNING revision AS "revision!"
            "#,
            tenant,
            mandate_id,
            new_scope
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("update mandate approval failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit mandate approval failed: {e}")))?;
        Ok(rev)
    }

    /// Atom 1: Revoke a mandate cleanly mid-lifecycle.
    pub async fn revoke_mandate(&self, tenant: &str, mandate_id: &str) -> Result<(), KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let updated = sqlx::query_scalar!(
            r#"
            UPDATE public.kernel_mandates
            SET active = false, revision = revision + 1
            WHERE tenant = $1 AND id = $2
            RETURNING revision AS "revision!"
            "#,
            tenant,
            mandate_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("revoke mandate failed: {e}")))?;
        if updated.is_none() {
            return Err(KernelError::unauthorized(format!("mandate '{mandate_id}' not found")));
        }
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit revoke mandate failed: {e}")))?;
        Ok(())
    }

    /// Atom 1: Verify principal + mandate permission against PostgreSQL RLS state.
    pub async fn authorize_mandate(
        &self,
        tenant: &str,
        principal_id: &str,
        action: &str,
        amount_minor: Option<(i64, &str)>,
        approval_digest: Option<&str>,
    ) -> Result<Mandate, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let p_row = sqlx::query!(
            r#"
            SELECT id AS "id!", party_ref AS "party_ref!", display_kind AS "display_kind!",
                   active AS "active!", revision AS "revision!"
            FROM public.kernel_principals
            WHERE tenant = $1 AND id = $2
            "#,
            tenant,
            principal_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("query principal failed: {e}")))?
        .ok_or_else(|| KernelError::unauthorized(format!("principal '{principal_id}' not found")))?;

        let m_rows = sqlx::query!(
            r#"
            SELECT id AS "id!", role AS "role!", scope AS "scope!",
                   delegated_from, approval_threshold_minor, budget_ceiling_minor,
                   budget_unit, spent_minor AS "spent_minor!",
                   EXTRACT(EPOCH FROM expires_at)::bigint AS expires_at_secs,
                   active AS "active!", revision AS "revision!",
                   EXTRACT(EPOCH FROM now())::bigint AS "now_secs!"
            FROM public.kernel_mandates
            WHERE tenant = $1 AND principal_id = $2
            ORDER BY id
            "#,
            tenant,
            principal_id
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("query mandates failed: {e}")))?;

        let principal = Principal {
            tenant: tenant.to_string(),
            id: p_row.id,
            party_ref: p_row.party_ref,
            display_kind: p_row.display_kind,
            active: p_row.active,
            revision: p_row.revision,
        };

        let mut last_err = KernelError::unauthorized(format!(
            "principal '{principal_id}' has no authorizing mandate for '{action}'"
        ));
        for m_row in m_rows {
            let doc: MandateScopeDoc =
                serde_json::from_value(m_row.scope).unwrap_or(MandateScopeDoc {
                    allowed_actions: BTreeSet::new(),
                    approvals: BTreeSet::new(),
                });
            let approved = approval_digest
                .map(|digest| doc.approvals.contains(digest))
                .unwrap_or(false);
            let mandate = Mandate {
                tenant: tenant.to_string(),
                id: m_row.id,
                principal_id: principal_id.to_string(),
                role: m_row.role,
                allowed_actions: doc.allowed_actions,
                delegated_from: m_row.delegated_from,
                approval_threshold_minor: m_row.approval_threshold_minor,
                budget_ceiling_minor: m_row.budget_ceiling_minor,
                budget_unit: m_row.budget_unit,
                spent_minor: m_row.spent_minor,
                expires_at_epoch_secs: m_row.expires_at_secs,
                active: m_row.active,
                revision: m_row.revision,
            };
            match mandate.authorize(&principal, action, amount_minor, m_row.now_secs, approved) {
                Ok(()) => {
                    tx.commit()
                        .await
                        .map_err(|e| KernelError::internal(format!("commit auth tx failed: {e}")))?;
                    return Ok(mandate);
                }
                Err(err) => {
                    last_err = err;
                }
            }
        }
        Err(last_err)
    }

    /// Atom 2: Create or update capacity on a tenant-scoped ResourcePool.
    pub async fn upsert_resource_pool(&self, pool: &ResourcePool) -> Result<(), KernelError> {
        pool.resource.validate()?;
        if pool.capacity < 0 {
            return Err(KernelError::validation("resource pool capacity must be >= 0"));
        }
        let mut tx = self.begin_tenant_tx(&pool.tenant).await?;
        sqlx::query!(
            r#"
            INSERT INTO public.kernel_resource_pools (tenant, id, owner, kind, resource_id, capacity, unit)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (tenant, id) DO UPDATE SET
                capacity = EXCLUDED.capacity,
                unit = EXCLUDED.unit,
                revision = public.kernel_resource_pools.revision + 1
            "#,
            pool.tenant,
            pool.id,
            pool.resource.owner,
            pool.resource.kind,
            pool.resource.id,
            pool.capacity,
            pool.unit
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("upsert resource pool failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit resource pool failed: {e}")))?;
        Ok(())
    }

    /// Atom 2: Reserve scarce capacity atomically under `FOR UPDATE` pool lock with logical TTL expiry.
    pub async fn reserve_allocation(
        &self,
        tenant: &str,
        pool_id: &str,
        holder_principal_id: &str,
        quantity: i64,
        ttl_seconds: i64,
        slot: Option<TimeWindow>,
        idempotency_key: &str,
    ) -> Result<Allocation, KernelError> {
        if quantity <= 0 {
            return Err(KernelError::validation("allocation quantity must be > 0"));
        }
        if idempotency_key.trim().is_empty() {
            return Err(KernelError::validation("idempotency_key required"));
        }
        let mut tx = self.begin_tenant_tx(tenant).await?;

        if let Some(existing) = sqlx::query!(
            r#"
            SELECT id AS "id!", pool_id AS "pool_id!", holder_principal_id AS "holder_principal_id!",
                   agreement_id, state AS "state!", quantity AS "quantity!",
                   EXTRACT(EPOCH FROM slot_start)::bigint AS slot_start_secs,
                   EXTRACT(EPOCH FROM slot_end)::bigint AS slot_end_secs,
                   EXTRACT(EPOCH FROM expires_at)::bigint AS expires_at_secs,
                   revision AS "revision!"
            FROM public.kernel_allocations
            WHERE tenant = $1 AND idempotency_key = $2
            "#,
            tenant,
            idempotency_key
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("lookup allocation idempotency failed: {e}")))?
        {
            let window = match (existing.slot_start_secs, existing.slot_end_secs) {
                (Some(s), Some(e)) => Some(TimeWindow::new(s, e)?),
                _ => None,
            };
            let state = parse_allocation_state(&existing.state)?;
            tx.commit()
                .await
                .map_err(|e| KernelError::internal(format!("commit idempotent alloc failed: {e}")))?;
            return Ok(Allocation {
                tenant: tenant.to_string(),
                id: existing.id,
                pool_id: existing.pool_id,
                holder_principal_id: existing.holder_principal_id,
                agreement_id: existing.agreement_id,
                state,
                quantity: existing.quantity,
                window,
                idempotency_key: idempotency_key.to_string(),
                expires_at_epoch_secs: existing.expires_at_secs,
                revision: existing.revision,
            });
        }

        let capacity = sqlx::query_scalar!(
            r#"
            SELECT capacity AS "capacity!"
            FROM public.kernel_resource_pools
            WHERE tenant = $1 AND id = $2
            FOR UPDATE
            "#,
            tenant,
            pool_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("lock pool failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("resource pool '{pool_id}' not found")))?;

        let (slot_start_secs, slot_end_secs) = match slot {
            Some(w) => (Some(w.start_epoch_secs), Some(w.end_epoch_secs)),
            None => (None, None),
        };

        let active_used: i64 = if let (Some(ws), Some(we)) = (slot_start_secs, slot_end_secs) {
            sqlx::query_scalar!(
                r#"
                SELECT COALESCE(SUM(quantity), 0)::bigint AS "used!"
                FROM public.kernel_allocations
                WHERE tenant = $1
                  AND pool_id = $2
                  AND (state = 'committed' OR (state = 'held' AND (expires_at IS NULL OR expires_at > now())))
                  AND (
                    slot_start IS NULL OR slot_end IS NULL
                    OR (slot_start < to_timestamp(($4::bigint)::double precision)
                        AND slot_end > to_timestamp(($3::bigint)::double precision))
                  )
                "#,
                tenant,
                pool_id,
                ws,
                we
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("window utilization query failed: {e}")))?
        } else {
            sqlx::query_scalar!(
                r#"
                SELECT COALESCE(SUM(quantity), 0)::bigint AS "used!"
                FROM public.kernel_allocations
                WHERE tenant = $1
                  AND pool_id = $2
                  AND (state = 'committed' OR (state = 'held' AND (expires_at IS NULL OR expires_at > now())))
                "#,
                tenant,
                pool_id
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("utilization query failed: {e}")))?
        };

        if active_used.saturating_add(quantity) > capacity {
            return Err(KernelError::conflict(format!(
                "insufficient pool '{pool_id}' capacity (used={active_used}, requested={quantity}, capacity={capacity})"
            )));
        }

        let alloc_id = uuid::Uuid::new_v4().to_string();
        let inserted = sqlx::query!(
            r#"
            INSERT INTO public.kernel_allocations (
                tenant, id, pool_id, holder_principal_id, agreement_id,
                state, quantity, slot_start, slot_end, idempotency_key, expires_at, revision
            )
            VALUES (
                $1, $2, $3, $4, NULL,
                'held', $5,
                CASE WHEN $6::bigint IS NULL THEN NULL ELSE to_timestamp(($6::bigint)::double precision) END,
                CASE WHEN $7::bigint IS NULL THEN NULL ELSE to_timestamp(($7::bigint)::double precision) END,
                $8,
                now() + make_interval(secs => ($9::bigint)::double precision),
                1
            )
            RETURNING EXTRACT(EPOCH FROM expires_at)::bigint AS expires_at_secs
            "#,
            tenant,
            alloc_id,
            pool_id,
            holder_principal_id,
            quantity,
            slot_start_secs,
            slot_end_secs,
            idempotency_key,
            ttl_seconds
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("insert allocation failed: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit reserve allocation failed: {e}")))?;

        Ok(Allocation {
            tenant: tenant.to_string(),
            id: alloc_id,
            pool_id: pool_id.to_string(),
            holder_principal_id: holder_principal_id.to_string(),
            agreement_id: None,
            state: AllocationState::Held,
            quantity,
            window: slot,
            idempotency_key: idempotency_key.to_string(),
            expires_at_epoch_secs: inserted.expires_at_secs,
            revision: 1,
        })
    }

    /// Atom 2: Query `(capacity, active_used)` honoring logical hold expiration without any worker.
    pub async fn pool_utilization(&self, tenant: &str, pool_id: &str) -> Result<(i64, i64), KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let capacity = sqlx::query_scalar!(
            r#"SELECT capacity AS "capacity!" FROM public.kernel_resource_pools WHERE tenant = $1 AND id = $2"#,
            tenant,
            pool_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("query pool capacity failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("resource pool '{pool_id}' not found")))?;
        let used = sqlx::query_scalar!(
            r#"
            SELECT COALESCE(SUM(quantity), 0)::bigint AS "used!"
            FROM public.kernel_allocations
            WHERE tenant = $1
              AND pool_id = $2
              AND (state = 'committed' OR (state = 'held' AND (expires_at IS NULL OR expires_at > now())))
            "#,
            tenant,
            pool_id
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("query pool usage failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit utilization tx failed: {e}")))?;
        Ok((capacity, used))
    }

    /// Atom 2: Release a held or committed allocation back to the pool.
    pub async fn release_allocation(
        &self,
        tenant: &str,
        allocation_id: &str,
    ) -> Result<Allocation, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let row = sqlx::query!(
            r#"
            UPDATE public.kernel_allocations
            SET state = 'released', revision = revision + 1
            WHERE tenant = $1 AND id = $2
            RETURNING id AS "id!", pool_id AS "pool_id!", holder_principal_id AS "holder_principal_id!",
                      agreement_id, quantity AS "quantity!",
                      EXTRACT(EPOCH FROM slot_start)::bigint AS slot_start_secs,
                      EXTRACT(EPOCH FROM slot_end)::bigint AS slot_end_secs,
                      idempotency_key AS "idempotency_key!",
                      EXTRACT(EPOCH FROM expires_at)::bigint AS expires_at_secs,
                      revision AS "revision!"
            "#,
            tenant,
            allocation_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("release allocation failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("allocation '{allocation_id}' not found")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit release allocation failed: {e}")))?;
        let window = match (row.slot_start_secs, row.slot_end_secs) {
            (Some(s), Some(e)) => Some(TimeWindow::new(s, e)?),
            _ => None,
        };
        Ok(Allocation {
            tenant: tenant.to_string(),
            id: row.id,
            pool_id: row.pool_id,
            holder_principal_id: row.holder_principal_id,
            agreement_id: row.agreement_id,
            state: AllocationState::Released,
            quantity: row.quantity,
            window,
            idempotency_key: row.idempotency_key,
            expires_at_epoch_secs: row.expires_at_secs,
            revision: row.revision,
        })
    }

    /// Atom 3: Register evaluator metadata and content digest in PostgreSQL.
    pub async fn register_evaluator(
        &self,
        tenant: &str,
        port: &VersionedPortId,
        unit_schema: serde_json::Value,
    ) -> Result<(), KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let runtime = match port.runtime_kind {
            crate::traits::PortRuntimeKind::NativeRust => "rust",
            crate::traits::PortRuntimeKind::WasmComponent => "wasm",
        };
        let eval_id = format!("{}@{}", port.port_id, port.version);
        let existing_digest = sqlx::query_scalar!(
            r#"
            SELECT artifact_digest AS "artifact_digest!"
            FROM public.kernel_evaluator_registry
            WHERE tenant = $1 AND port_id = $2 AND version = $3
            FOR UPDATE
            "#,
            tenant,
            port.port_id,
            port.version
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("check evaluator failed: {e}")))?;

        if let Some(digest) = existing_digest {
            if digest != port.digest {
                return Err(KernelError::conflict(format!(
                    "cannot mutate immutable evaluator '{}' digest",
                    eval_id
                )));
            }
            tx.commit()
                .await
                .map_err(|e| KernelError::internal(format!("commit evaluator idempotent tx failed: {e}")))?;
            return Ok(());
        }

        sqlx::query!(
            r#"
            INSERT INTO public.kernel_evaluator_registry (
                tenant, id, port_id, version, runtime_kind, artifact_digest, unit_schema, status
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, 'active')
            "#,
            tenant,
            eval_id,
            port.port_id,
            port.version,
            runtime,
            port.digest,
            unit_schema
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("insert evaluator failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit evaluator tx failed: {e}")))?;
        Ok(())
    }

    /// Atom 3: Retire an evaluator (`status = 'retired'`), blocking new quotes while keeping open agreements intact.
    pub async fn retire_evaluator(
        &self,
        tenant: &str,
        port_id: &str,
        version: &str,
    ) -> Result<(), KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        sqlx::query!(
            r#"
            UPDATE public.kernel_evaluator_registry
            SET status = 'retired', revision = revision + 1
            WHERE tenant = $1 AND port_id = $2 AND version = $3
            "#,
            tenant,
            port_id,
            version
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("retire evaluator failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit retire evaluator tx failed: {e}")))?;
        Ok(())
    }

    /// Atom 4: Publish an immutable ModelLock after verifying acyclicity (rejects modified digests at same ID+version).
    pub async fn publish_model_lock(&self, tenant: &str, lock: &ModelLock) -> Result<(), KernelError> {
        let dag = ObligationDag::new(lock.definition.obligations.clone(), lock.definition.edges.clone());
        dag.validate_acyclic()?;
        let canonical = serde_json::to_value(lock)
            .map_err(|e| KernelError::internal(format!("serialize model lock failed: {e}")))?;

        let mut tx = self.begin_tenant_tx(tenant).await?;
        let existing_digest = sqlx::query_scalar!(
            r#"
            SELECT digest AS "digest!"
            FROM public.kernel_model_locks
            WHERE tenant = $1 AND model_id = $2 AND version = $3
            FOR UPDATE
            "#,
            tenant,
            lock.model_id,
            lock.version
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("check existing model lock failed: {e}")))?;

        if let Some(digest) = existing_digest {
            if digest != lock.digest {
                return Err(KernelError::conflict(format!(
                    "model '{}@{}' already published with different digest '{digest}'",
                    lock.model_id, lock.version
                )));
            }
            tx.commit()
                .await
                .map_err(|e| KernelError::internal(format!("commit model lock idempotent failed: {e}")))?;
            return Ok(());
        }

        sqlx::query!(
            r#"
            INSERT INTO public.kernel_model_locks (
                tenant, id, model_id, version, digest, project_lock_digest, canonical_json, status
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, 'published')
            "#,
            tenant,
            lock.id,
            lock.model_id,
            lock.version,
            lock.digest,
            lock.project_lock_digest,
            canonical
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("insert model lock failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit model lock failed: {e}")))?;
        Ok(())
    }

    /// Atom 4: Publish a versioned Offer bound to an immutable ModelLock.
    pub async fn publish_offer(&self, offer: &OfferVersion) -> Result<(), KernelError> {
        let params = serde_json::to_value(&offer.parameters)
            .map_err(|e| KernelError::internal(format!("serialize offer parameters failed: {e}")))?;
        let mut tx = self.begin_tenant_tx(&offer.tenant).await?;
        sqlx::query!(
            r#"
            INSERT INTO public.kernel_offers (
                tenant, id, model_lock_id, offer_version, digest, parameters, active
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (tenant, id, offer_version) DO NOTHING
            "#,
            offer.tenant,
            offer.id,
            offer.model_lock_id,
            offer.offer_version,
            offer.digest,
            params,
            offer.active
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("insert offer failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit offer failed: {e}")))?;
        Ok(())
    }

    /// Atom 4: Compute server-side authoritative Quote using the pinned ValuationPort (ignores any client price claims).
    pub async fn create_quote(
        &self,
        tenant: &str,
        quote_id: &str,
        offer_id: &str,
        offer_version: i32,
        principal_id: &str,
        port: &dyn ValuationPort,
        input: ValuationInput,
        ttl_seconds: i64,
    ) -> Result<Quote, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let offer_active = sqlx::query_scalar!(
            r#"
            SELECT active AS "active!"
            FROM public.kernel_offers
            WHERE tenant = $1 AND id = $2 AND offer_version = $3
            "#,
            tenant,
            offer_id,
            offer_version
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("lookup offer failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("offer '{offer_id}@{offer_version}' not found")))?;

        if !offer_active {
            return Err(KernelError::conflict(format!(
                "offer '{offer_id}@{offer_version}' is inactive"
            )));
        }

        let port_meta = port.port_id();
        let eval_status = sqlx::query_scalar!(
            r#"
            SELECT status AS "status!"
            FROM public.kernel_evaluator_registry
            WHERE tenant = $1 AND port_id = $2 AND version = $3
            "#,
            tenant,
            port_meta.port_id,
            port_meta.version
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("lookup evaluator status failed: {e}")))?;

        if eval_status.as_deref() == Some("retired") {
            return Err(KernelError::conflict(format!(
                "evaluator '{}@{}' is retired and cannot issue new quotes",
                port_meta.port_id, port_meta.version
            )));
        }

        let valuation = port
            .evaluate(input)
            .map_err(|e| KernelError::validation(format!("valuation failed: {e}")))?;
        let val_json = serde_json::to_value(&valuation)
            .map_err(|e| KernelError::internal(format!("serialize valuation failed: {e}")))?;
        let quote_digest =
            canonical_sha256(&(offer_id, offer_version, &port_meta.digest, &val_json))
                .map_err(KernelError::internal)?;

        let expires_at_secs = sqlx::query_scalar!(
            r#"
            INSERT INTO public.kernel_quotes (
                tenant, id, offer_id, offer_version, principal_id,
                digest, valuation_output, currency, total_minor, expires_at, consumed
            )
            VALUES (
                $1, $2, $3, $4, $5,
                $6, $7, $8, $9,
                now() + make_interval(secs => ($10::bigint)::double precision),
                false
            )
            RETURNING EXTRACT(EPOCH FROM expires_at)::bigint AS "expires_at_secs!"
            "#,
            tenant,
            quote_id,
            offer_id,
            offer_version,
            principal_id,
            quote_digest,
            val_json,
            valuation.currency,
            valuation.total_minor,
            ttl_seconds
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("insert quote failed: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit quote failed: {e}")))?;

        Ok(Quote {
            tenant: tenant.to_string(),
            id: quote_id.to_string(),
            offer_id: offer_id.to_string(),
            offer_version,
            principal_id: principal_id.to_string(),
            digest: quote_digest,
            valuation_output: val_json,
            currency: valuation.currency,
            total_minor: valuation.total_minor,
            expires_at_epoch_secs: expires_at_secs,
            consumed: false,
        })
    }

    /// Atom 4+5+6+7: Atomically freeze Quote into immutable Agreement, instantiate Obligation DAG, commit allocations, post balanced ledger entries, and enqueue pending outbox effects.
    #[allow(clippy::too_many_arguments)]
    pub async fn commit_agreement(
        &self,
        tenant: &str,
        quote_id: &str,
        allocation_ids: &[String],
        parties: Vec<String>,
        pinned_provider_digests: BTreeMap<String, String>,
        initial_ledger_tx: Option<LedgerTransaction>,
        initial_effects: Vec<NewOutboxEffect>,
        idempotency_key: &str,
    ) -> Result<Agreement, KernelError> {
        if idempotency_key.trim().is_empty() {
            return Err(KernelError::validation("idempotency_key required"));
        }
        let mut tx = self.begin_tenant_tx(tenant).await?;

        if let Some(existing) = sqlx::query!(
            r#"
            SELECT id AS "id!", quote_id AS "quote_id!", offer_id AS "offer_id!",
                   offer_version AS "offer_version!", offer_digest AS "offer_digest!",
                   model_lock_id AS "model_lock_id!", model_lock_digest AS "model_lock_digest!",
                   quote_digest AS "quote_digest!", pinned_provider_digests AS "pinned_provider_digests!",
                   agreement_digest AS "agreement_digest!", parties AS "parties!",
                   state AS "state!", revision AS "revision!"
            FROM public.kernel_agreements
            WHERE tenant = $1 AND idempotency_key = $2
            "#,
            tenant,
            idempotency_key
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("check agreement idempotency failed: {e}")))?
        {
            tx.commit()
                .await
                .map_err(|e| KernelError::internal(format!("commit agreement idempotency failed: {e}")))?;
            return Ok(Agreement {
                tenant: tenant.to_string(),
                id: existing.id,
                quote_id: existing.quote_id,
                offer_id: existing.offer_id,
                offer_version: existing.offer_version,
                offer_digest: existing.offer_digest,
                model_lock_id: existing.model_lock_id,
                model_lock_digest: existing.model_lock_digest,
                quote_digest: existing.quote_digest,
                pinned_provider_digests: serde_json::from_value(existing.pinned_provider_digests)
                    .unwrap_or_default(),
                agreement_digest: existing.agreement_digest,
                parties: serde_json::from_value(existing.parties).unwrap_or_default(),
                state: existing.state,
                idempotency_key: idempotency_key.to_string(),
                revision: existing.revision,
            });
        }

        let q_row = sqlx::query!(
            r#"
            SELECT offer_id AS "offer_id!", offer_version AS "offer_version!",
                   digest AS "digest!", consumed AS "consumed!",
                   (expires_at <= now()) AS "expired!"
            FROM public.kernel_quotes
            WHERE tenant = $1 AND id = $2
            FOR UPDATE
            "#,
            tenant,
            quote_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("lock quote failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("quote '{quote_id}' not found")))?;

        if q_row.consumed {
            return Err(KernelError::conflict(format!("quote '{quote_id}' already consumed")));
        }
        if q_row.expired {
            return Err(KernelError::conflict(format!("quote '{quote_id}' expired")));
        }

        let offer_row = sqlx::query!(
            r#"
            SELECT model_lock_id AS "model_lock_id!", digest AS "digest!"
            FROM public.kernel_offers
            WHERE tenant = $1 AND id = $2 AND offer_version = $3
            "#,
            tenant,
            q_row.offer_id,
            q_row.offer_version
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("load offer for quote failed: {e}")))?;

        let lock_row = sqlx::query!(
            r#"
            SELECT id AS "id!", digest AS "digest!", canonical_json AS "canonical_json!"
            FROM public.kernel_model_locks
            WHERE tenant = $1 AND id = $2
            "#,
            tenant,
            offer_row.model_lock_id
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("load model lock failed: {e}")))?;

        let model_lock: ModelLock = serde_json::from_value(lock_row.canonical_json)
            .map_err(|e| KernelError::internal(format!("decode model lock failed: {e}")))?;
        let dag = ObligationDag::new(
            model_lock.definition.obligations.clone(),
            model_lock.definition.edges.clone(),
        );
        dag.validate_acyclic()?;

        sqlx::query!(
            "UPDATE public.kernel_quotes SET consumed = true WHERE tenant = $1 AND id = $2",
            tenant,
            quote_id
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("consume quote failed: {e}")))?;

        let agreement_id = uuid::Uuid::new_v4().to_string();
        let agreement_digest = canonical_sha256(&(
            &offer_row.digest,
            &lock_row.digest,
            &q_row.digest,
            &pinned_provider_digests,
        ))
        .map_err(KernelError::internal)?;
        let pinned_json = serde_json::to_value(&pinned_provider_digests)
            .map_err(|e| KernelError::internal(format!("serialize pinned providers failed: {e}")))?;
        let parties_json = serde_json::to_value(&parties)
            .map_err(|e| KernelError::internal(format!("serialize parties failed: {e}")))?;

        sqlx::query!(
            r#"
            INSERT INTO public.kernel_agreements (
                tenant, id, quote_id, offer_id, offer_version, offer_digest,
                model_lock_id, model_lock_digest, quote_digest, pinned_provider_digests,
                agreement_digest, parties, state, idempotency_key, revision
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, 'active', $13, 1)
            "#,
            tenant,
            agreement_id,
            quote_id,
            q_row.offer_id,
            q_row.offer_version,
            offer_row.digest,
            offer_row.model_lock_id,
            lock_row.digest,
            q_row.digest,
            pinned_json,
            agreement_digest,
            parties_json,
            idempotency_key
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("insert agreement failed: {e}")))?;

        // Materialize Obligation DAG nodes and edges
        let mut incoming_targets: BTreeSet<String> = BTreeSet::new();
        for edge in &dag.edges {
            incoming_targets.insert(edge.to_node.clone());
        }
        let mut key_to_id: BTreeMap<String, String> = BTreeMap::new();
        for node in &dag.nodes {
            let ob_id = uuid::Uuid::new_v4().to_string();
            let initial_state = if incoming_targets.contains(&node.node_key) {
                ObligationState::Pending.as_str()
            } else {
                ObligationState::Ready.as_str()
            };
            sqlx::query!(
                r#"
                INSERT INTO public.kernel_obligations (
                    tenant, id, agreement_id, node_key, debtor_party, creditor_party,
                    type_uri, payload, state, trigger_kind, revision
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 1)
                "#,
                tenant,
                ob_id,
                agreement_id,
                node.node_key,
                node.debtor_party,
                node.creditor_party,
                node.type_uri,
                node.payload,
                initial_state,
                node.trigger_kind
            )
            .execute(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("insert obligation node failed: {e}")))?;
            key_to_id.insert(node.node_key.clone(), ob_id);
        }
        for edge in &dag.edges {
            let from_id = key_to_id
                .get(&edge.from_node)
                .ok_or_else(|| KernelError::validation(format!("missing edge from '{}'", edge.from_node)))?;
            let to_id = key_to_id
                .get(&edge.to_node)
                .ok_or_else(|| KernelError::validation(format!("missing edge to '{}'", edge.to_node)))?;
            sqlx::query!(
                r#"
                INSERT INTO public.kernel_obligation_edges (tenant, agreement_id, from_node_id, to_node_id, edge_kind)
                VALUES ($1, $2, $3, $4, $5)
                "#,
                tenant,
                agreement_id,
                from_id,
                to_id,
                edge.edge_kind
            )
            .execute(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("insert obligation edge failed: {e}")))?;
        }

        // Commit any held allocations atomically under the agreement
        let mut sorted_allocs: Vec<String> = allocation_ids.to_vec();
        sorted_allocs.sort();
        for alloc_id in sorted_allocs {
            let row = sqlx::query!(
                r#"
                SELECT state AS "state!",
                       (expires_at IS NOT NULL AND expires_at <= now()) AS "expired!"
                FROM public.kernel_allocations
                WHERE tenant = $1 AND id = $2
                FOR UPDATE
                "#,
                tenant,
                alloc_id
            )
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("lock allocation '{alloc_id}' failed: {e}")))?
            .ok_or_else(|| KernelError::validation(format!("allocation '{alloc_id}' not found")))?;
            if row.state != "held" || row.expired {
                return Err(KernelError::conflict(format!(
                    "allocation '{alloc_id}' is expired or not in 'held' state"
                )));
            }
            sqlx::query!(
                r#"
                UPDATE public.kernel_allocations
                SET state = 'committed', agreement_id = $3, expires_at = NULL, revision = revision + 1
                WHERE tenant = $1 AND id = $2
                "#,
                tenant,
                alloc_id,
                agreement_id
            )
            .execute(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("commit allocation '{alloc_id}' failed: {e}")))?;
        }

        if let Some(mut ledger_tx) = initial_ledger_tx {
            ledger_tx.tenant = tenant.to_string();
            ledger_tx.agreement_id = Some(agreement_id.clone());
            Self::post_ledger_in_tx(&mut tx, &ledger_tx).await?;
        }

        for eff in initial_effects {
            sqlx::query!(
                r#"
                INSERT INTO public.kernel_outbox_effects (
                    tenant, id, agreement_id, obligation_id, adapter_id,
                    action, payload, idempotency_key, state, attempts
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'pending', 0)
                ON CONFLICT (tenant, idempotency_key) DO NOTHING
                "#,
                tenant,
                eff.id,
                agreement_id,
                eff.obligation_id,
                eff.adapter_id,
                eff.action,
                eff.payload,
                eff.idempotency_key
            )
            .execute(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("enqueue initial effect failed: {e}")))?;
        }

        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit agreement tx failed: {e}")))?;

        Ok(Agreement {
            tenant: tenant.to_string(),
            id: agreement_id,
            quote_id: quote_id.to_string(),
            offer_id: q_row.offer_id,
            offer_version: q_row.offer_version,
            offer_digest: offer_row.digest,
            model_lock_id: offer_row.model_lock_id,
            model_lock_digest: lock_row.digest,
            quote_digest: q_row.digest,
            pinned_provider_digests,
            agreement_digest,
            parties,
            state: "active".into(),
            idempotency_key: idempotency_key.to_string(),
            revision: 1,
        })
    }

    /// Fetch an immutable Agreement snapshot (`tenant`-scoped).
    pub async fn get_agreement(&self, tenant: &str, agreement_id: &str) -> Result<Agreement, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let row = sqlx::query!(
            r#"
            SELECT id AS "id!", quote_id AS "quote_id!", offer_id AS "offer_id!",
                   offer_version AS "offer_version!", offer_digest AS "offer_digest!",
                   model_lock_id AS "model_lock_id!", model_lock_digest AS "model_lock_digest!",
                   quote_digest AS "quote_digest!", pinned_provider_digests AS "pinned_provider_digests!",
                   agreement_digest AS "agreement_digest!", parties AS "parties!",
                   state AS "state!", idempotency_key AS "idempotency_key!", revision AS "revision!"
            FROM public.kernel_agreements
            WHERE tenant = $1 AND id = $2
            "#,
            tenant,
            agreement_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("get agreement failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("agreement '{agreement_id}' not found")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit get agreement tx failed: {e}")))?;
        Ok(Agreement {
            tenant: tenant.to_string(),
            id: row.id,
            quote_id: row.quote_id,
            offer_id: row.offer_id,
            offer_version: row.offer_version,
            offer_digest: row.offer_digest,
            model_lock_id: row.model_lock_id,
            model_lock_digest: row.model_lock_digest,
            quote_digest: row.quote_digest,
            pinned_provider_digests: serde_json::from_value(row.pinned_provider_digests).unwrap_or_default(),
            agreement_digest: row.agreement_digest,
            parties: serde_json::from_value(row.parties).unwrap_or_default(),
            state: row.state,
            idempotency_key: row.idempotency_key,
            revision: row.revision,
        })
    }

    /// Fetch obligation nodes belonging to an Agreement.
    pub async fn list_obligations(&self, tenant: &str, agreement_id: &str) -> Result<Vec<(String, ObligationNode)>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let rows = sqlx::query!(
            r#"
            SELECT id AS "id!", node_key AS "node_key!", debtor_party AS "debtor_party!",
                   creditor_party AS "creditor_party!", type_uri AS "type_uri!",
                   payload AS "payload!", state AS "state!", trigger_kind AS "trigger_kind!"
            FROM public.kernel_obligations
            WHERE tenant = $1 AND agreement_id = $2
            ORDER BY node_key
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("list obligations failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit list obligations tx failed: {e}")))?;
        rows.into_iter()
            .map(|r| {
                let st = parse_obligation_state(&r.state)?;
                Ok((
                    r.id,
                    ObligationNode {
                        node_key: r.node_key,
                        debtor_party: r.debtor_party,
                        creditor_party: r.creditor_party,
                        type_uri: r.type_uri,
                        payload: r.payload,
                        state: st,
                        trigger_kind: r.trigger_kind,
                    },
                ))
            })
            .collect()
    }

    /// Atom 6: Create or preserve a LedgerAccount under tenant isolation.
    pub async fn ensure_ledger_account(&self, acct: &LedgerAccount) -> Result<(), KernelError> {
        let mut tx = self.begin_tenant_tx(&acct.tenant).await?;
        sqlx::query!(
            r#"
            INSERT INTO public.kernel_ledger_accounts (
                tenant, id, agreement_id, holder_ref, account_kind, unit, balance_minor, revision
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (tenant, id) DO NOTHING
            "#,
            acct.tenant,
            acct.id,
            acct.agreement_id,
            acct.holder_ref,
            acct.account_kind,
            acct.unit,
            acct.balance_minor,
            acct.revision.max(1)
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("ensure ledger account failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit ledger account failed: {e}")))?;
        Ok(())
    }

    async fn post_ledger_in_tx(
        tx: &mut Transaction<'_, Postgres>,
        ledger_tx: &LedgerTransaction,
    ) -> Result<(), KernelError> {
        ledger_tx.verify_conservation()?;
        let exists = sqlx::query_scalar!(
            r#"
            SELECT id AS "id!"
            FROM public.kernel_ledger_transactions
            WHERE tenant = $1 AND idempotency_key = $2
            "#,
            ledger_tx.tenant,
            ledger_tx.idempotency_key
        )
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| KernelError::internal(format!("check ledger idempotency failed: {e}")))?;
        if exists.is_some() {
            return Ok(());
        }

        // Deterministic account locking order avoids deadlocks across concurrent postings.
        let mut acct_deltas: BTreeMap<String, (&str, i64)> = BTreeMap::new();
        for e in &ledger_tx.entries {
            let signed = match e.side {
                EntrySide::Debit => e.amount_minor,
                EntrySide::Credit => -e.amount_minor,
            };
            let entry = acct_deltas
                .entry(e.account_id.clone())
                .or_insert((e.unit.as_str(), 0));
            if entry.0 != e.unit {
                return Err(KernelError::validation(format!(
                    "mixed asset units in account '{}': '{}' vs '{}'",
                    e.account_id, entry.0, e.unit
                )));
            }
            entry.1 = entry
                .1
                .checked_add(signed)
                .ok_or_else(|| KernelError::validation("account delta overflow"))?;
        }

        for (acct_id, (unit, delta)) in acct_deltas {
            let acct_unit = sqlx::query_scalar!(
                r#"
                SELECT unit AS "unit!"
                FROM public.kernel_ledger_accounts
                WHERE tenant = $1 AND id = $2
                FOR UPDATE
                "#,
                ledger_tx.tenant,
                acct_id
            )
            .fetch_optional(&mut **tx)
            .await
            .map_err(|e| KernelError::internal(format!("lock ledger account '{acct_id}' failed: {e}")))?
            .ok_or_else(|| KernelError::validation(format!("ledger account '{acct_id}' not found")))?;
            if acct_unit != unit {
                return Err(KernelError::validation(format!(
                    "account '{acct_id}' unit mismatch: account holds '{acct_unit}', entry specifies '{unit}'"
                )));
            }
            sqlx::query!(
                r#"
                UPDATE public.kernel_ledger_accounts
                SET balance_minor = balance_minor + $3, revision = revision + 1
                WHERE tenant = $1 AND id = $2
                "#,
                ledger_tx.tenant,
                acct_id,
                delta
            )
            .execute(&mut **tx)
            .await
            .map_err(|e| KernelError::internal(format!("update account balance failed: {e}")))?;
        }

        sqlx::query!(
            r#"
            INSERT INTO public.kernel_ledger_transactions (
                tenant, id, agreement_id, idempotency_key, description, reversals_tx_id
            )
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
            ledger_tx.tenant,
            ledger_tx.id,
            ledger_tx.agreement_id,
            ledger_tx.idempotency_key,
            ledger_tx.description,
            ledger_tx.reversals_tx_id
        )
        .execute(&mut **tx)
        .await
        .map_err(|e| KernelError::internal(format!("insert ledger transaction failed: {e}")))?;

        for entry in &ledger_tx.entries {
            let (debit_minor, credit_minor) = match entry.side {
                EntrySide::Debit => (entry.amount_minor, 0_i64),
                EntrySide::Credit => (0_i64, entry.amount_minor),
            };
            sqlx::query!(
                r#"
                INSERT INTO public.kernel_ledger_entries (
                    tenant, id, transaction_id, account_id, unit, debit_minor, credit_minor
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7)
                "#,
                ledger_tx.tenant,
                entry.id,
                ledger_tx.id,
                entry.account_id,
                entry.unit,
                debit_minor,
                credit_minor
            )
            .execute(&mut **tx)
            .await
            .map_err(|e| KernelError::internal(format!("insert ledger entry failed: {e}")))?;
        }
        Ok(())
    }

    /// Atom 6: Post a strictly conserved double-entry LedgerTransaction atomically.
    pub async fn post_ledger_transaction(&self, ledger_tx: &LedgerTransaction) -> Result<(), KernelError> {
        let mut tx = self.begin_tenant_tx(&ledger_tx.tenant).await?;
        Self::post_ledger_in_tx(&mut tx, ledger_tx).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit ledger transaction failed: {e}")))?;
        Ok(())
    }

    /// Atom 6: Read exact ledger account statements (`tenant` + optional `agreement_id`).
    pub async fn read_ledger_accounts(
        &self,
        tenant: &str,
        agreement_id: Option<&str>,
    ) -> Result<Vec<LedgerAccount>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let rows = sqlx::query!(
            r#"
            SELECT id AS "id!", agreement_id, holder_ref AS "holder_ref!",
                   account_kind AS "account_kind!", unit AS "unit!",
                   balance_minor AS "balance_minor!", revision AS "revision!"
            FROM public.kernel_ledger_accounts
            WHERE tenant = $1 AND ($2::text IS NULL OR agreement_id = $2)
            ORDER BY id
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("read ledger accounts failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit read ledger tx failed: {e}")))?;
        Ok(rows
            .into_iter()
            .map(|r| LedgerAccount {
                tenant: tenant.to_string(),
                id: r.id,
                agreement_id: r.agreement_id,
                holder_ref: r.holder_ref,
                account_kind: r.account_kind,
                unit: r.unit,
                balance_minor: r.balance_minor,
                revision: r.revision,
            })
            .collect())
    }

    /// Atom 7: Enqueue a durable outbox effect locally inside PostgreSQL.
    pub async fn enqueue_outbox_effect(&self, effect: &NewOutboxEffect) -> Result<OutboxEffect, KernelError> {
        let mut tx = self.begin_tenant_tx(&effect.tenant).await?;
        sqlx::query!(
            r#"
            INSERT INTO public.kernel_outbox_effects (
                tenant, id, agreement_id, obligation_id, adapter_id,
                action, payload, idempotency_key, state, attempts
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'pending', 0)
            ON CONFLICT (tenant, idempotency_key) DO NOTHING
            "#,
            effect.tenant,
            effect.id,
            effect.agreement_id,
            effect.obligation_id,
            effect.adapter_id,
            effect.action,
            effect.payload,
            effect.idempotency_key
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("enqueue outbox effect failed: {e}")))?;
        let fetched = Self::fetch_outbox_by_idem_in_tx(&mut tx, &effect.tenant, &effect.idempotency_key).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit enqueue outbox tx failed: {e}")))?;
        Ok(fetched)
    }

    /// Atom 7: Fetch one outbox effect by ID.
    pub async fn get_outbox_effect(&self, tenant: &str, effect_id: &str) -> Result<OutboxEffect, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let row = sqlx::query!(
            r#"
            SELECT id AS "id!", agreement_id, obligation_id, adapter_id AS "adapter_id!",
                   action AS "action!", payload AS "payload!", idempotency_key AS "idempotency_key!",
                   state AS "state!", external_ref, attempts AS "attempts!", last_error
            FROM public.kernel_outbox_effects
            WHERE tenant = $1 AND id = $2
            "#,
            tenant,
            effect_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("get outbox effect failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("outbox effect '{effect_id}' not found")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit get outbox tx failed: {e}")))?;
        Ok(OutboxEffect {
            tenant: tenant.to_string(),
            id: row.id,
            agreement_id: row.agreement_id,
            obligation_id: row.obligation_id,
            adapter_id: row.adapter_id,
            action: row.action,
            payload: row.payload,
            idempotency_key: row.idempotency_key,
            state: parse_effect_state(&row.state)?,
            external_ref: row.external_ref,
            attempts: row.attempts,
            last_error: row.last_error,
        })
    }

    async fn fetch_outbox_by_idem_in_tx(
        tx: &mut Transaction<'_, Postgres>,
        tenant: &str,
        idempotency_key: &str,
    ) -> Result<OutboxEffect, KernelError> {
        let row = sqlx::query!(
            r#"
            SELECT id AS "id!", agreement_id, obligation_id, adapter_id AS "adapter_id!",
                   action AS "action!", payload AS "payload!", idempotency_key AS "idempotency_key!",
                   state AS "state!", external_ref, attempts AS "attempts!", last_error
            FROM public.kernel_outbox_effects
            WHERE tenant = $1 AND idempotency_key = $2
            "#,
            tenant,
            idempotency_key
        )
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| KernelError::internal(format!("fetch outbox effect failed: {e}")))?;
        Ok(OutboxEffect {
            tenant: tenant.to_string(),
            id: row.id,
            agreement_id: row.agreement_id,
            obligation_id: row.obligation_id,
            adapter_id: row.adapter_id,
            action: row.action,
            payload: row.payload,
            idempotency_key: row.idempotency_key,
            state: parse_effect_state(&row.state)?,
            external_ref: row.external_ref,
            attempts: row.attempts,
            last_error: row.last_error,
        })
    }

    /// Atom 7 (Invariant #5): Claim `'dispatched'` in TX #1, invoke external adapter OUTSIDE TX, settle in TX #2 (or leave `unknown` for reconciliation).
    pub async fn dispatch_effect_outside_tx(
        &self,
        tenant: &str,
        effect_id: &str,
        adapter: &dyn EffectAdapterPort,
    ) -> Result<OutboxEffect, KernelError> {
        // Phase A: short ACID TX committing 'dispatched' lease BEFORE calling adapter
        let claimed = {
            let mut tx = self.begin_tenant_tx(tenant).await?;
            let current = sqlx::query!(
                r#"
                SELECT id AS "id!", agreement_id, obligation_id, adapter_id AS "adapter_id!",
                       action AS "action!", payload AS "payload!", idempotency_key AS "idempotency_key!",
                       state AS "state!", external_ref, attempts AS "attempts!", last_error
                FROM public.kernel_outbox_effects
                WHERE tenant = $1 AND id = $2
                FOR UPDATE
                "#,
                tenant,
                effect_id
            )
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("claim outbox effect failed: {e}")))?
            .ok_or_else(|| KernelError::validation(format!("outbox effect '{effect_id}' not found")))?;

            let mut effect = OutboxEffect {
                tenant: tenant.to_string(),
                id: current.id,
                agreement_id: current.agreement_id,
                obligation_id: current.obligation_id,
                adapter_id: current.adapter_id,
                action: current.action,
                payload: current.payload,
                idempotency_key: current.idempotency_key,
                state: parse_effect_state(&current.state)?,
                external_ref: current.external_ref,
                attempts: current.attempts,
                last_error: current.last_error,
            };
            effect.admit_direct_dispatch()?;

            sqlx::query!(
                r#"
                UPDATE public.kernel_outbox_effects
                SET state = 'dispatched', attempts = attempts + 1, updated_at = now()
                WHERE tenant = $1 AND id = $2
                "#,
                tenant,
                effect_id
            )
            .execute(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("mark dispatched failed: {e}")))?;
            tx.commit()
                .await
                .map_err(|e| KernelError::internal(format!("commit dispatch claim tx failed: {e}")))?;
            effect.state = EffectState::Dispatched;
            effect.attempts += 1;
            effect
        };

        // Phase B: external adapter runs with ZERO open DB transaction or row lock
        let outcome = adapter.dispatch(&claimed).await;
        self.apply_effect_outcome(tenant, effect_id, outcome).await
    }

    /// Atom 7: Transition a dispatched/ambiguous effect into `'unknown'` (e.g. process crash recovery fence).
    pub async fn mark_effect_unknown(
        &self,
        tenant: &str,
        effect_id: &str,
        detail: &str,
    ) -> Result<OutboxEffect, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let row = sqlx::query!(
            r#"
            UPDATE public.kernel_outbox_effects
            SET state = 'unknown', last_error = $3, updated_at = now()
            WHERE tenant = $1 AND id = $2 AND state IN ('dispatched', 'awaiting_reconciliation', 'unknown')
            RETURNING id AS "id!", agreement_id, obligation_id, adapter_id AS "adapter_id!",
                      action AS "action!", payload AS "payload!", idempotency_key AS "idempotency_key!",
                      state AS "state!", external_ref, attempts AS "attempts!", last_error
            "#,
            tenant,
            effect_id,
            detail
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("mark effect unknown failed: {e}")))?
        .ok_or_else(|| KernelError::conflict(format!("effect '{effect_id}' not in reconcilable state")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit mark unknown failed: {e}")))?;
        Ok(OutboxEffect {
            tenant: tenant.to_string(),
            id: row.id,
            agreement_id: row.agreement_id,
            obligation_id: row.obligation_id,
            adapter_id: row.adapter_id,
            action: row.action,
            payload: row.payload,
            idempotency_key: row.idempotency_key,
            state: parse_effect_state(&row.state)?,
            external_ref: row.external_ref,
            attempts: row.attempts,
            last_error: row.last_error,
        })
    }

    /// Atom 7: Reconcile any Unknown/Dispatched/AwaitingReconciliation effect via adapter OUTSIDE DB TX, ensuring single effect.
    pub async fn reconcile_effect_outside_tx(
        &self,
        tenant: &str,
        effect_id: &str,
        adapter: &dyn EffectAdapterPort,
    ) -> Result<OutboxEffect, KernelError> {
        let snapshot = self.get_outbox_effect(tenant, effect_id).await?;
        if snapshot.state == EffectState::Confirmed {
            return Ok(snapshot);
        }
        let outcome = adapter.reconcile(&snapshot).await;
        self.apply_effect_outcome(tenant, effect_id, outcome).await
    }

    async fn apply_effect_outcome(
        &self,
        tenant: &str,
        effect_id: &str,
        outcome: EffectOutcome,
    ) -> Result<OutboxEffect, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let current = sqlx::query!(
            r#"
            SELECT state AS "state!", external_ref
            FROM public.kernel_outbox_effects
            WHERE tenant = $1 AND id = $2
            FOR UPDATE
            "#,
            tenant,
            effect_id
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("lock effect outcome failed: {e}")))?;

        let (next_state, ext_ref, err_msg) = match outcome {
            EffectOutcome::Confirmed { external_ref } => ("confirmed", Some(external_ref), None),
            EffectOutcome::Failed { reason, .. } => ("failed", None, Some(reason)),
            EffectOutcome::Unknown { detail } => ("unknown", None, Some(detail)),
        };

        // Never downgrade a Confirmed effect back to Failed/Unknown during concurrent webhook races
        if current.state != "confirmed" {
            sqlx::query!(
                r#"
                UPDATE public.kernel_outbox_effects
                SET state = $3,
                    external_ref = COALESCE($4, external_ref),
                    last_error = $5,
                    updated_at = now()
                WHERE tenant = $1 AND id = $2
                "#,
                tenant,
                effect_id,
                next_state,
                ext_ref,
                err_msg
            )
            .execute(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("update effect outcome failed: {e}")))?;
        }
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit apply effect outcome failed: {e}")))?;
        self.get_outbox_effect(tenant, effect_id).await
    }

    /// Atom 5+7: Submit an immutable Attestation, mark its Obligation satisfied, and unlock downstream DAG nodes.
    pub async fn submit_attestation(
        &self,
        attestation: &Attestation,
    ) -> Result<(Attestation, bool), KernelError> {
        let mut tx = self.begin_tenant_tx(&attestation.tenant).await?;
        if let Some(existing) = sqlx::query!(
            r#"
            SELECT id AS "id!", agreement_id AS "agreement_id!", obligation_id AS "obligation_id!",
                   attester_principal_id AS "attester_principal_id!",
                   attestation_type AS "attestation_type!",
                   proof_digest AS "proof_digest!", evidence AS "evidence!"
            FROM public.kernel_attestations
            WHERE tenant = $1 AND idempotency_key = $2
            "#,
            attestation.tenant,
            attestation.idempotency_key
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("check attestation idempotency failed: {e}")))?
        {
            tx.commit()
                .await
                .map_err(|e| KernelError::internal(format!("commit idempotent attestation failed: {e}")))?;
            return Ok((
                Attestation {
                    tenant: attestation.tenant.clone(),
                    id: existing.id,
                    agreement_id: existing.agreement_id,
                    obligation_id: existing.obligation_id,
                    attester_principal_id: existing.attester_principal_id,
                    attestation_type: existing.attestation_type,
                    proof_digest: existing.proof_digest,
                    evidence: existing.evidence,
                    idempotency_key: attestation.idempotency_key.clone(),
                },
                false,
            ));
        }

        let ob_state = sqlx::query_scalar!(
            r#"
            SELECT state AS "state!"
            FROM public.kernel_obligations
            WHERE tenant = $1 AND id = $2 AND agreement_id = $3
            FOR UPDATE
            "#,
            attestation.tenant,
            attestation.obligation_id,
            attestation.agreement_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("lock obligation failed: {e}")))?
        .ok_or_else(|| KernelError::validation("obligation not found on agreement"))?;

        if ob_state != "ready" {
            return Err(KernelError::conflict(format!(
                "obligation '{}' is in state '{ob_state}'; preconditions not satisfied or already settled",
                attestation.obligation_id
            )));
        }

        sqlx::query!(
            r#"
            INSERT INTO public.kernel_attestations (
                tenant, id, agreement_id, obligation_id, attester_principal_id,
                attestation_type, proof_digest, evidence, idempotency_key
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            "#,
            attestation.tenant,
            attestation.id,
            attestation.agreement_id,
            attestation.obligation_id,
            attestation.attester_principal_id,
            attestation.attestation_type,
            attestation.proof_digest,
            attestation.evidence,
            attestation.idempotency_key
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("insert attestation failed: {e}")))?;

        sqlx::query!(
            r#"
            UPDATE public.kernel_obligations
            SET state = 'satisfied', revision = revision + 1
            WHERE tenant = $1 AND id = $2
            "#,
            attestation.tenant,
            attestation.obligation_id
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("satisfy obligation failed: {e}")))?;

        // Promote downstream nodes whose incoming preconditions are now all satisfied
        sqlx::query!(
            r#"
            UPDATE public.kernel_obligations o
            SET state = 'ready', revision = o.revision + 1
            WHERE o.tenant = $1
              AND o.agreement_id = $2
              AND o.state = 'pending'
              AND NOT EXISTS (
                  SELECT 1
                  FROM public.kernel_obligation_edges e
                  JOIN public.kernel_obligations upstream
                    ON upstream.tenant = e.tenant AND upstream.id = e.from_node_id
                  WHERE e.tenant = o.tenant
                    AND e.agreement_id = o.agreement_id
                    AND e.to_node_id = o.id
                    AND upstream.state <> 'satisfied'
              )
            "#,
            attestation.tenant,
            attestation.agreement_id
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("unlock downstream obligations failed: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit attestation tx failed: {e}")))?;
        Ok((attestation.clone(), true))
    }

    /// Atom 7: Deduplicated usage reading per `(tenant, agreement, period, idempotency_key)`.
    pub async fn record_meter_reading(&self, reading: &MeterReading) -> Result<bool, KernelError> {
        if reading.quantity < 0 {
            return Err(KernelError::validation("meter quantity must be non-negative"));
        }
        let mut tx = self.begin_tenant_tx(&reading.tenant).await?;
        let already_closed = sqlx::query_scalar!(
            r#"
            SELECT COALESCE(bool_or(period_closed), false) AS "closed!"
            FROM public.kernel_meter_readings
            WHERE tenant = $1 AND agreement_id = $2 AND period_key = $3
            "#,
            reading.tenant,
            reading.agreement_id,
            reading.period_key
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("check closed meter period failed: {e}")))?;
        if already_closed {
            return Err(KernelError::conflict(format!(
                "billing period '{}' is closed",
                reading.period_key
            )));
        }

        let inserted = sqlx::query_scalar!(
            r#"
            INSERT INTO public.kernel_meter_readings (
                tenant, id, agreement_id, period_key, meter_key, quantity, unit, idempotency_key, period_closed
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, false)
            ON CONFLICT (tenant, agreement_id, period_key, idempotency_key) DO NOTHING
            RETURNING id AS "id!"
            "#,
            reading.tenant,
            reading.id,
            reading.agreement_id,
            reading.period_key,
            reading.meter_key,
            reading.quantity,
            reading.unit,
            reading.idempotency_key
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("insert meter reading failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit meter reading failed: {e}")))?;
        Ok(inserted.is_some())
    }

    /// Count total attestations persisted for an agreement (used to prove zero duplicate effects).
    pub async fn count_attestations(&self, tenant: &str, agreement_id: &str) -> Result<i64, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let count = sqlx::query_scalar!(
            r#"
            SELECT count(*)::bigint AS "count!"
            FROM public.kernel_attestations
            WHERE tenant = $1 AND agreement_id = $2
            "#,
            tenant,
            agreement_id
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("count attestations failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit count attestations tx failed: {e}")))?;
        Ok(count)
    }
}

fn parse_allocation_state(raw: &str) -> Result<AllocationState, KernelError> {
    match raw {
        "held" => Ok(AllocationState::Held),
        "committed" => Ok(AllocationState::Committed),
        "released" => Ok(AllocationState::Released),
        other => Err(KernelError::internal(format!("unknown allocation state '{other}'"))),
    }
}

fn parse_obligation_state(raw: &str) -> Result<ObligationState, KernelError> {
    match raw {
        "pending" => Ok(ObligationState::Pending),
        "ready" => Ok(ObligationState::Ready),
        "satisfied" => Ok(ObligationState::Satisfied),
        "cancelled" => Ok(ObligationState::Cancelled),
        other => Err(KernelError::internal(format!("unknown obligation state '{other}'"))),
    }
}

fn parse_effect_state(raw: &str) -> Result<EffectState, KernelError> {
    match raw {
        "pending" => Ok(EffectState::Pending),
        "dispatched" => Ok(EffectState::Dispatched),
        "confirmed" => Ok(EffectState::Confirmed),
        "failed" => Ok(EffectState::Failed),
        "awaiting_reconciliation" => Ok(EffectState::AwaitingReconciliation),
        "unknown" => Ok(EffectState::Unknown),
        other => Err(KernelError::internal(format!("unknown effect state '{other}'"))),
    }
}
