//! Ring-0 PostgreSQL 7-atom store enforcing tenant RLS, pool locking, conservation triggers, and outbox isolation.
use crate::allocation::{Allocation, AllocationState, ResourcePool, ResourceRef, TimeWindow};
use crate::binding::{Agreement, Amendment, ModelLock, OfferVersion, Quote};
use crate::effects::{Attestation, EffectOutcome, EffectState, MeterReading, OutboxEffect};
use crate::ledger::{EntrySide, LedgerAccount, LedgerTransaction};
use crate::obligation_dag::{ObligationDag, ObligationEdge, ObligationNode, ObligationState};
use crate::principal::{Mandate, Principal};
use crate::traits::{
    EffectAdapterPort, KernelError, ValuationPort, VersionedPortId, canonical_sha256,
};
use crate::valuation::ValuationInput;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool, Postgres, Row, Transaction};
use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

pub use crate::binding::AgreementProjection;

/// Structured delta applied when accepting an immutable Agreement amendment.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AmendmentDelta {
    #[serde(default)]
    pub added_obligations: Vec<ObligationNode>,
    #[serde(default)]
    pub added_edges: Vec<ObligationEdge>,
    #[serde(default)]
    pub cancel_node_keys: Vec<String>,
    #[serde(default)]
    pub ledger_tx: Option<LedgerTransaction>,
    #[serde(default)]
    pub effects: Vec<NewOutboxEffect>,
}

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
pub struct StoredEvaluator {
    pub tenant: String,
    pub id: String,
    pub port_id: String,
    pub version: String,
    pub runtime_kind: String,
    pub artifact_digest: String,
    pub unit_schema: serde_json::Value,
    pub status: String,
    pub metadata: serde_json::Value,
    pub revision: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MandateScopeDoc {
    #[serde(default)]
    allowed_actions: BTreeSet<String>,
    #[serde(default)]
    approvals: BTreeSet<String>,
}

/// Host-provided transaction opener preserving signed RLS scope tickets when present.
pub trait TenantTxProvider: Send + Sync + std::fmt::Debug {
    fn begin_tenant_tx<'a>(
        &'a self,
        tenant: &'a str,
    ) -> Pin<
        Box<dyn Future<Output = Result<Transaction<'static, Postgres>, KernelError>> + Send + 'a>,
    >;

    /// Open a read-only transaction routed via the read replica when admitted and safe.
    fn begin_replica_read_tx<'a>(
        &'a self,
        tenant: &'a str,
    ) -> Pin<
        Box<dyn Future<Output = Result<Transaction<'static, Postgres>, KernelError>> + Send + 'a>,
    > {
        self.begin_tenant_tx(tenant)
    }
}

/// PostgreSQL-backed authoritative Ring-0 store for the 7 irreducible economic atoms.
#[derive(Clone, Debug)]
pub struct PgKernelStore {
    pool: Option<PgPool>,
    tx_provider: Option<Arc<dyn TenantTxProvider>>,
}

impl PgKernelStore {
    /// Wrap a PostgreSQL pool with Ring-0 atomic kernel semantics.
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool: Some(pool),
            tx_provider: None,
        }
    }

    /// Wrap a host-scoped transaction provider (e.g. `ScopedPool`) without exposing raw pools.
    pub fn with_tx_provider(tx_provider: Arc<dyn TenantTxProvider>) -> Self {
        Self {
            pool: None,
            tx_provider: Some(tx_provider),
        }
    }

    /// Borrow the underlying PostgreSQL pool for diagnostic inspection.
    pub fn pool(&self) -> &PgPool {
        self.pool
            .as_ref()
            .expect("direct PgPool unavailable on scoped host store")
    }

    /// Apply the standalone 18-table kernel migration idempotently under an advisory transaction lock.
    pub async fn apply_kernel_migrations(&self) -> Result<(), KernelError> {
        let mut tx =
            self.pool().begin().await.map_err(|e| {
                KernelError::internal(format!("begin kernel migration tx failed: {e}"))
            })?;
        sqlx::raw_sql("SELECT pg_advisory_xact_lock(7000001)")
            .execute(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("kernel migration lock failed: {e}")))?;

        let has_migrations: bool =
            sqlx::raw_sql("SELECT to_regclass('public.kernel_migrations') IS NOT NULL")
                .fetch_one(&mut *tx)
                .await
                .and_then(|row| row.try_get::<bool, _>(0))
                .map_err(|e| {
                    KernelError::internal(format!("check kernel_migrations table failed: {e}"))
                })?;

        if has_migrations {
            let applied: bool = sqlx::raw_sql(
                "SELECT EXISTS (SELECT 1 FROM public.kernel_migrations WHERE id = '0001-kernel-atoms')",
            )
            .fetch_one(&mut *tx)
            .await
            .and_then(|row| row.try_get::<bool, _>(0))
            .map_err(|e| KernelError::internal(format!("check kernel migration row failed: {e}")))?;
            if applied {
                tx.commit().await.map_err(|e| {
                    KernelError::internal(format!("commit noop migration failed: {e}"))
                })?;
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
        .fetch_all(self.pool())
        .await
        .map_err(|e| KernelError::internal(format!("table inventory failed: {e}")))?;
        Ok(rows)
    }

    async fn begin_tenant_tx(
        &self,
        tenant: &str,
    ) -> Result<Transaction<'_, Postgres>, KernelError> {
        if tenant.trim().is_empty() {
            return Err(KernelError::unauthorized("tenant scope must not be empty"));
        }
        if let Some(provider) = &self.tx_provider {
            return provider.begin_tenant_tx(tenant).await;
        }
        let mut tx = self
            .pool()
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

    async fn begin_replica_read_tx(
        &self,
        tenant: &str,
    ) -> Result<Transaction<'_, Postgres>, KernelError> {
        if tenant.trim().is_empty() {
            return Err(KernelError::unauthorized("tenant scope must not be empty"));
        }
        if let Some(provider) = &self.tx_provider {
            return provider.begin_replica_read_tx(tenant).await;
        }
        self.begin_tenant_tx(tenant).await
    }

    /// Atom 1: Upsert a tenant-scoped external/internal Principal inside an existing tenant connection.
    pub async fn upsert_principal_in_conn(
        conn: &mut PgConnection,
        principal: &Principal,
    ) -> Result<Principal, KernelError> {
        if principal.id.trim().is_empty() || principal.party_ref.trim().is_empty() {
            return Err(KernelError::validation(
                "principal id and party_ref required",
            ));
        }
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
        .fetch_one(conn)
        .await
        .map_err(|e| KernelError::internal(format!("upsert principal failed: {e}")))?;
        let mut out = principal.clone();
        out.revision = rev;
        Ok(out)
    }

    /// Atom 1: Upsert a tenant-scoped external/internal Principal.
    pub async fn upsert_principal(&self, principal: &Principal) -> Result<Principal, KernelError> {
        let mut tx = self.begin_tenant_tx(&principal.tenant).await?;
        let out = Self::upsert_principal_in_conn(&mut tx, principal).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit principal failed: {e}")))?;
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
            return Err(KernelError::unauthorized(format!(
                "mandate '{mandate_id}' not found"
            )));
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
        .ok_or_else(|| {
            KernelError::unauthorized(format!("principal '{principal_id}' not found"))
        })?;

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
                    tx.commit().await.map_err(|e| {
                        KernelError::internal(format!("commit auth tx failed: {e}"))
                    })?;
                    return Ok(mandate);
                }
                Err(err) => {
                    last_err = err;
                }
            }
        }
        Err(last_err)
    }

    /// Atom 2: Create or update capacity on a tenant-scoped ResourcePool inside an active transaction.
    pub async fn upsert_resource_pool_in_conn(
        conn: &mut PgConnection,
        pool: &ResourcePool,
    ) -> Result<(), KernelError> {
        pool.resource.validate()?;
        if pool.capacity < 0 {
            return Err(KernelError::validation(
                "resource pool capacity must be >= 0",
            ));
        }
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
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("upsert resource pool failed: {e}")))?;
        Ok(())
    }

    /// Atom 2: Create or update capacity on a tenant-scoped ResourcePool.
    pub async fn upsert_resource_pool(&self, pool: &ResourcePool) -> Result<(), KernelError> {
        let mut tx = self.begin_tenant_tx(&pool.tenant).await?;
        Self::upsert_resource_pool_in_conn(&mut tx, pool).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit resource pool failed: {e}")))?;
        Ok(())
    }

    async fn active_pool_utilization(
        conn: &mut PgConnection,
        tenant: &str,
        pool_id: &str,
        slot_start_secs: Option<i64>,
        slot_end_secs: Option<i64>,
    ) -> Result<i64, KernelError> {
        if let (Some(ws), Some(we)) = (slot_start_secs, slot_end_secs) {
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
            .fetch_one(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("window utilization query failed: {e}")))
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
            .fetch_one(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("utilization query failed: {e}")))
        }
    }

    /// Atom 2: Reserve scarce capacity atomically inside an active tenant transaction using a caller-specified `alloc_id`.
    #[allow(clippy::too_many_arguments)]
    pub async fn reserve_allocation_with_id_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        alloc_id: &str,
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
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("lookup allocation idempotency failed: {e}")))?
        {
            let window = match (existing.slot_start_secs, existing.slot_end_secs) {
                (Some(s), Some(e)) => Some(TimeWindow::new(s, e)?),
                _ => None,
            };
            let state = parse_allocation_state(&existing.state)?;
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
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("lock pool failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("resource pool '{pool_id}' not found")))?;

        let (slot_start_secs, slot_end_secs) = match slot {
            Some(w) => (Some(w.start_epoch_secs), Some(w.end_epoch_secs)),
            None => (None, None),
        };

        let active_used = Self::active_pool_utilization(
            &mut *conn,
            tenant,
            pool_id,
            slot_start_secs,
            slot_end_secs,
        )
        .await?;

        if active_used.saturating_add(quantity) > capacity {
            return Err(KernelError::conflict(format!(
                "insufficient pool '{pool_id}' capacity (used={active_used}, requested={quantity}, capacity={capacity})"
            )));
        }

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
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("insert allocation failed: {e}")))?;

        Ok(Allocation {
            tenant: tenant.to_string(),
            id: alloc_id.to_string(),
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

    /// Atom 2: Reserve scarce capacity atomically under `FOR UPDATE` pool lock with logical TTL expiry.
    #[allow(clippy::too_many_arguments)]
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
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let alloc_id = uuid::Uuid::new_v4().to_string();
        let alloc = Self::reserve_allocation_with_id_in_conn(
            &mut tx,
            tenant,
            &alloc_id,
            pool_id,
            holder_principal_id,
            quantity,
            ttl_seconds,
            slot,
            idempotency_key,
        )
        .await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit reserve allocation failed: {e}")))?;
        Ok(alloc)
    }

    /// Atom 2: Query `(capacity, active_used)` honoring logical hold expiration without any worker.
    pub async fn pool_utilization(
        &self,
        tenant: &str,
        pool_id: &str,
    ) -> Result<(i64, i64), KernelError> {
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

    /// Atom 2: Release a held or committed allocation inside an active tenant transaction.
    pub async fn release_allocation_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        allocation_id: &str,
    ) -> Result<Option<Allocation>, KernelError> {
        let Some(row) = sqlx::query!(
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
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("release allocation failed: {e}")))?
        else {
            return Ok(None);
        };
        let window = match (row.slot_start_secs, row.slot_end_secs) {
            (Some(s), Some(e)) => Some(TimeWindow::new(s, e)?),
            _ => None,
        };
        Ok(Some(Allocation {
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
        }))
    }

    /// Atom 2: Release a held or committed allocation back to the pool.
    pub async fn release_allocation(
        &self,
        tenant: &str,
        allocation_id: &str,
    ) -> Result<Allocation, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let alloc = Self::release_allocation_in_conn(&mut tx, tenant, allocation_id)
            .await?
            .ok_or_else(|| {
                KernelError::validation(format!("allocation '{allocation_id}' not found"))
            })?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit release allocation failed: {e}")))?;
        Ok(alloc)
    }

    /// Atom 3: Register evaluator metadata and content digest in PostgreSQL.
    pub async fn register_evaluator(
        &self,
        tenant: &str,
        port: &VersionedPortId,
        unit_schema: serde_json::Value,
    ) -> Result<(), KernelError> {
        self.register_evaluator_with_metadata(tenant, port, unit_schema, serde_json::json!({}))
            .await
    }

    /// Atom 3: Register evaluator metadata, unit schema, and optional Wasm module metadata in PostgreSQL.
    pub async fn register_evaluator_with_metadata(
        &self,
        tenant: &str,
        port: &VersionedPortId,
        unit_schema: serde_json::Value,
        metadata: serde_json::Value,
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
            tx.commit().await.map_err(|e| {
                KernelError::internal(format!("commit evaluator idempotent tx failed: {e}"))
            })?;
            return Ok(());
        }

        sqlx::query!(
            r#"
            INSERT INTO public.kernel_evaluator_registry (
                tenant, id, port_id, version, runtime_kind, artifact_digest, unit_schema, status, metadata
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, 'active', $8)
            "#,
            tenant,
            eval_id,
            port.port_id,
            port.version,
            runtime,
            port.digest,
            unit_schema,
            metadata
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
        tx.commit().await.map_err(|e| {
            KernelError::internal(format!("commit retire evaluator tx failed: {e}"))
        })?;
        Ok(())
    }

    /// Atom 4: Publish an immutable ModelLock inside an active tenant connection.
    pub async fn publish_model_lock_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        lock: &ModelLock,
    ) -> Result<(), KernelError> {
        let dag = ObligationDag::new(
            lock.definition.obligations.clone(),
            lock.definition.edges.clone(),
        );
        dag.validate_acyclic()?;
        let canonical = serde_json::to_value(lock)
            .map_err(|e| KernelError::internal(format!("serialize model lock failed: {e}")))?;

        let existing_digest = sqlx::query_scalar!(
            r#"
            SELECT digest AS "digest!"
            FROM public.kernel_model_locks
            WHERE tenant = $1 AND model_id = $2 AND version = $3
            "#,
            tenant,
            lock.model_id,
            lock.version
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("check existing model lock failed: {e}")))?;

        if let Some(digest) = existing_digest {
            if digest != lock.digest {
                return Err(KernelError::conflict(format!(
                    "model '{}@{}' already published with different digest '{digest}'",
                    lock.model_id, lock.version
                )));
            }
            return Ok(());
        }

        sqlx::query!(
            r#"
            INSERT INTO public.kernel_model_locks (
                tenant, id, model_id, version, digest, project_lock_digest, canonical_json, status
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, 'published')
            ON CONFLICT (tenant, model_id, version) DO NOTHING
            "#,
            tenant,
            lock.id,
            lock.model_id,
            lock.version,
            lock.digest,
            lock.project_lock_digest,
            canonical
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("insert model lock failed: {e}")))?;

        let persisted_digest = sqlx::query_scalar!(
            r#"
            SELECT digest AS "digest!"
            FROM public.kernel_model_locks
            WHERE tenant = $1 AND model_id = $2 AND version = $3
            "#,
            tenant,
            lock.model_id,
            lock.version
        )
        .fetch_one(conn)
        .await
        .map_err(|e| KernelError::internal(format!("verify published model lock failed: {e}")))?;
        if persisted_digest != lock.digest {
            return Err(KernelError::conflict(format!(
                "model '{}@{}' already published with different digest '{persisted_digest}'",
                lock.model_id, lock.version
            )));
        }
        Ok(())
    }

    /// Atom 4: Publish an immutable ModelLock after verifying acyclicity (rejects modified digests at same ID+version).
    pub async fn publish_model_lock(
        &self,
        tenant: &str,
        lock: &ModelLock,
    ) -> Result<(), KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        Self::publish_model_lock_in_conn(&mut tx, tenant, lock).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit model lock failed: {e}")))?;
        Ok(())
    }

    /// Atom 4: Publish a versioned Offer inside an active tenant connection.
    pub async fn publish_offer_in_conn(
        conn: &mut PgConnection,
        offer: &OfferVersion,
    ) -> Result<(), KernelError> {
        let params = serde_json::to_value(&offer.parameters).map_err(|e| {
            KernelError::internal(format!("serialize offer parameters failed: {e}"))
        })?;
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
        .execute(conn)
        .await
        .map_err(|e| KernelError::internal(format!("insert offer failed: {e}")))?;
        Ok(())
    }

    /// Atom 4: Copy the published model locks and offers of `tenant` into the private shop `stage`, inside the caller's transaction.
    pub async fn copy_published_models_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        stage: &str,
    ) -> Result<(), KernelError> {
        sqlx::query!(
            r#"
            INSERT INTO public.kernel_model_locks (
                tenant, id, model_id, version, digest, project_lock_digest, canonical_json, status
            )
            SELECT $2, id, model_id, version, digest, project_lock_digest, canonical_json, status
            FROM public.kernel_model_locks WHERE tenant = $1
            "#,
            tenant,
            stage
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("copy model locks failed: {e}")))?;
        sqlx::query!(
            r#"
            INSERT INTO public.kernel_offers (
                tenant, id, model_lock_id, offer_version, digest, parameters, active
            )
            SELECT $2, id, model_lock_id, offer_version, digest, parameters, active
            FROM public.kernel_offers WHERE tenant = $1
            "#,
            tenant,
            stage
        )
        .execute(conn)
        .await
        .map_err(|e| KernelError::internal(format!("copy offers failed: {e}")))?;
        Ok(())
    }

    /// Atom 4: Publish a versioned Offer bound to an immutable ModelLock.
    pub async fn publish_offer(&self, offer: &OfferVersion) -> Result<(), KernelError> {
        let mut tx = self.begin_tenant_tx(&offer.tenant).await?;
        Self::publish_offer_in_conn(&mut tx, offer).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit offer failed: {e}")))?;
        Ok(())
    }

    /// Atom 4: Compute server-side authoritative Quote inside an active tenant connection.
    #[allow(clippy::too_many_arguments)]
    pub async fn create_quote_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        quote_id: &str,
        offer_id: &str,
        offer_version: i32,
        principal_id: &str,
        port: &dyn ValuationPort,
        input: ValuationInput,
        ttl_seconds: i64,
    ) -> Result<Quote, KernelError> {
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
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("lookup offer failed: {e}")))?
        .ok_or_else(|| {
            KernelError::validation(format!("offer '{offer_id}@{offer_version}' not found"))
        })?;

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
        .fetch_optional(&mut *conn)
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
        .fetch_one(conn)
        .await
        .map_err(|e| KernelError::internal(format!("insert quote failed: {e}")))?;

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

    /// Atom 4: Compute server-side authoritative Quote using the pinned ValuationPort (ignores any client price claims).
    #[allow(clippy::too_many_arguments)]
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
        let quote = Self::create_quote_in_conn(
            &mut tx,
            tenant,
            quote_id,
            offer_id,
            offer_version,
            principal_id,
            port,
            input,
            ttl_seconds,
        )
        .await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit quote failed: {e}")))?;
        Ok(quote)
    }

    /// Find an Agreement by tenant + idempotency key.
    pub async fn find_agreement_by_idempotency(
        &self,
        tenant: &str,
        idempotency_key: &str,
    ) -> Result<Option<Agreement>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let found =
            Self::find_agreement_by_idempotency_in_conn(&mut tx, tenant, idempotency_key).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit find agreement failed: {e}")))?;
        Ok(found)
    }

    /// Lookup an immutable Agreement by its idempotency key inside an active tenant connection.
    pub async fn find_agreement_by_idempotency_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        idempotency_key: &str,
    ) -> Result<Option<Agreement>, KernelError> {
        let row = sqlx::query!(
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
        .fetch_optional(conn)
        .await
        .map_err(|e| KernelError::internal(format!("check agreement idempotency failed: {e}")))?;

        Ok(row.map(|existing| Agreement {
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
        }))
    }

    async fn persist_agreement_dag(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        dag: &ObligationDag,
    ) -> Result<(), KernelError> {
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
            .execute(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("insert obligation node failed: {e}")))?;
            key_to_id.insert(node.node_key.clone(), ob_id);
        }
        for edge in &dag.edges {
            let from_id = key_to_id.get(&edge.from_node).ok_or_else(|| {
                KernelError::validation(format!("missing edge from '{}'", edge.from_node))
            })?;
            let to_id = key_to_id.get(&edge.to_node).ok_or_else(|| {
                KernelError::validation(format!("missing edge to '{}'", edge.to_node))
            })?;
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
            .execute(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("insert obligation edge failed: {e}")))?;
        }
        Ok(())
    }

    async fn commit_held_allocations(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        allocation_ids: &[String],
    ) -> Result<(), KernelError> {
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
            .fetch_optional(&mut *conn)
            .await
            .map_err(|e| {
                KernelError::internal(format!("lock allocation '{alloc_id}' failed: {e}"))
            })?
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
            .execute(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("commit allocation '{alloc_id}' failed: {e}")))?;
        }
        Ok(())
    }

    async fn enqueue_initial_effects(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        initial_effects: Vec<NewOutboxEffect>,
    ) -> Result<(), KernelError> {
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
            .execute(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("enqueue initial effect failed: {e}")))?;
        }
        Ok(())
    }

    /// Atom 4+5+6+7: Atomically commit a Quote into an immutable Agreement inside an active tenant connection.
    #[allow(clippy::too_many_arguments)]
    pub async fn commit_agreement_in_conn(
        conn: &mut PgConnection,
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
        if let Some(existing) =
            Self::find_agreement_by_idempotency_in_conn(&mut *conn, tenant, idempotency_key).await?
        {
            return Ok(existing);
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
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("lock quote failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("quote '{quote_id}' not found")))?;

        if q_row.consumed {
            return Err(KernelError::conflict(format!(
                "quote '{quote_id}' already consumed"
            )));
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
        .fetch_one(&mut *conn)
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
        .fetch_one(&mut *conn)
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
        .execute(&mut *conn)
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
        let pinned_json = serde_json::to_value(&pinned_provider_digests).map_err(|e| {
            KernelError::internal(format!("serialize pinned providers failed: {e}"))
        })?;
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
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("insert agreement failed: {e}")))?;

        Self::persist_agreement_dag(&mut *conn, tenant, &agreement_id, &dag).await?;
        Self::commit_held_allocations(&mut *conn, tenant, &agreement_id, allocation_ids).await?;

        if let Some(mut ledger_tx) = initial_ledger_tx {
            ledger_tx.tenant = tenant.to_string();
            ledger_tx.agreement_id = Some(agreement_id.clone());
            Self::post_ledger_in_conn(&mut *conn, &ledger_tx).await?;
        }

        Self::enqueue_initial_effects(&mut *conn, tenant, &agreement_id, initial_effects).await?;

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
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let agreement = Self::commit_agreement_in_conn(
            &mut tx,
            tenant,
            quote_id,
            allocation_ids,
            parties,
            pinned_provider_digests,
            initial_ledger_tx,
            initial_effects,
            idempotency_key,
        )
        .await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit agreement tx failed: {e}")))?;
        Ok(agreement)
    }

    /// Fetch an immutable Agreement snapshot (`tenant`-scoped) inside an active connection.
    pub async fn get_agreement_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<Agreement, KernelError> {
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
        .fetch_optional(conn)
        .await
        .map_err(|e| KernelError::internal(format!("get agreement failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("agreement '{agreement_id}' not found")))?;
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
            pinned_provider_digests: serde_json::from_value(row.pinned_provider_digests)
                .unwrap_or_default(),
            agreement_digest: row.agreement_digest,
            parties: serde_json::from_value(row.parties).unwrap_or_default(),
            state: row.state,
            idempotency_key: row.idempotency_key,
            revision: row.revision,
        })
    }

    /// Fetch an immutable Agreement snapshot (`tenant`-scoped).
    pub async fn get_agreement(
        &self,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<Agreement, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let agr = Self::get_agreement_in_conn(&mut tx, tenant, agreement_id).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit get agreement tx failed: {e}")))?;
        Ok(agr)
    }

    /// Fetch obligation nodes belonging to an Agreement inside an active connection.
    pub async fn list_obligations_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<Vec<(String, ObligationNode)>, KernelError> {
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
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("list obligations failed: {e}")))?;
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

    /// Fetch obligation nodes belonging to an Agreement.
    pub async fn list_obligations(
        &self,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<Vec<(String, ObligationNode)>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let out = Self::list_obligations_in_conn(&mut tx, tenant, agreement_id).await?;
        tx.commit().await.map_err(|e| {
            KernelError::internal(format!("commit list obligations tx failed: {e}"))
        })?;
        Ok(out)
    }

    /// Atom 6: Create or preserve a LedgerAccount inside an active tenant connection.
    pub async fn ensure_ledger_account_in_conn(
        conn: &mut PgConnection,
        acct: &LedgerAccount,
    ) -> Result<(), KernelError> {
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
        .execute(conn)
        .await
        .map_err(|e| KernelError::internal(format!("ensure ledger account failed: {e}")))?;
        Ok(())
    }

    /// Atom 6: Create or preserve a LedgerAccount under tenant isolation.
    pub async fn ensure_ledger_account(&self, acct: &LedgerAccount) -> Result<(), KernelError> {
        let mut tx = self.begin_tenant_tx(&acct.tenant).await?;
        Self::ensure_ledger_account_in_conn(&mut tx, acct).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit ledger account failed: {e}")))?;
        Ok(())
    }

    /// Atom 6: Post a strictly conserved double-entry LedgerTransaction inside an active tenant connection.
    pub async fn post_ledger_in_conn(
        conn: &mut PgConnection,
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
        .fetch_optional(&mut *conn)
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
            .fetch_optional(&mut *conn)
            .await
            .map_err(|e| {
                KernelError::internal(format!("lock ledger account '{acct_id}' failed: {e}"))
            })?
            .ok_or_else(|| {
                KernelError::validation(format!("ledger account '{acct_id}' not found"))
            })?;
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
            .execute(&mut *conn)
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
        .execute(&mut *conn)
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
            .execute(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("insert ledger entry failed: {e}")))?;
        }
        Ok(())
    }

    /// Atom 6: Post a strictly conserved double-entry LedgerTransaction atomically.
    pub async fn post_ledger_transaction(
        &self,
        ledger_tx: &LedgerTransaction,
    ) -> Result<(), KernelError> {
        let mut tx = self.begin_tenant_tx(&ledger_tx.tenant).await?;
        Self::post_ledger_in_conn(&mut tx, ledger_tx).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit ledger transaction failed: {e}")))?;
        Ok(())
    }

    /// Atom 6: Read exact ledger account statements inside an active connection (`tenant` + optional `agreement_id`).
    pub async fn read_ledger_accounts_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: Option<&str>,
    ) -> Result<Vec<LedgerAccount>, KernelError> {
        let rows = sqlx::query!(
            r#"
            SELECT id AS "id!", agreement_id, holder_ref AS "holder_ref!",
                   account_kind AS "account_kind!", unit AS "unit!",
                   balance_minor AS "balance_minor!", revision AS "revision!"
            FROM public.kernel_ledger_accounts
            WHERE tenant = $1
              AND (
                $2::text IS NULL
                OR agreement_id = $2
                OR id IN (
                    SELECT DISTINCT e.account_id
                    FROM public.kernel_ledger_entries e
                    JOIN public.kernel_ledger_transactions t
                      ON t.tenant = e.tenant AND t.id = e.transaction_id
                    WHERE t.tenant = $1 AND t.agreement_id = $2
                )
              )
            ORDER BY id
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("read ledger accounts failed: {e}")))?;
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

    /// Atom 6: Read exact ledger account statements (`tenant` + optional `agreement_id`).
    pub async fn read_ledger_accounts(
        &self,
        tenant: &str,
        agreement_id: Option<&str>,
    ) -> Result<Vec<LedgerAccount>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let out = Self::read_ledger_accounts_in_conn(&mut tx, tenant, agreement_id).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit read ledger tx failed: {e}")))?;
        Ok(out)
    }

    /// Atom 7: Enqueue a durable outbox effect locally inside PostgreSQL.
    pub async fn enqueue_outbox_effect(
        &self,
        effect: &NewOutboxEffect,
    ) -> Result<OutboxEffect, KernelError> {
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
        let fetched =
            Self::fetch_outbox_by_idem_in_tx(&mut tx, &effect.tenant, &effect.idempotency_key)
                .await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit enqueue outbox tx failed: {e}")))?;
        Ok(fetched)
    }

    /// Atom 7: Fetch one outbox effect by ID.
    pub async fn get_outbox_effect(
        &self,
        tenant: &str,
        effect_id: &str,
    ) -> Result<OutboxEffect, KernelError> {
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
            tx.commit().await.map_err(|e| {
                KernelError::internal(format!("commit dispatch claim tx failed: {e}"))
            })?;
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
        tx.commit().await.map_err(|e| {
            KernelError::internal(format!("commit apply effect outcome failed: {e}"))
        })?;
        self.get_outbox_effect(tenant, effect_id).await
    }

    /// Atom 5+7: Submit an immutable Attestation inside an active tenant transaction, satisfy its Obligation, and unlock downstream DAG nodes.
    pub async fn submit_attestation_in_conn(
        conn: &mut PgConnection,
        attestation: &Attestation,
    ) -> Result<(Attestation, bool), KernelError> {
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
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("check attestation idempotency failed: {e}")))?
        {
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
        .fetch_optional(&mut *conn)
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
        .execute(&mut *conn)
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
        .execute(&mut *conn)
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
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("unlock downstream obligations failed: {e}")))?;

        Ok((attestation.clone(), true))
    }

    /// Atom 5+7: Submit an immutable Attestation, mark its Obligation satisfied, and unlock downstream DAG nodes.
    pub async fn submit_attestation(
        &self,
        attestation: &Attestation,
    ) -> Result<(Attestation, bool), KernelError> {
        let mut tx = self.begin_tenant_tx(&attestation.tenant).await?;
        let res = Self::submit_attestation_in_conn(&mut tx, attestation).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit attestation tx failed: {e}")))?;
        Ok(res)
    }

    /// Atom 7: Deduplicated usage reading inside an active tenant transaction.
    pub async fn record_meter_reading_in_conn(
        conn: &mut PgConnection,
        reading: &MeterReading,
    ) -> Result<bool, KernelError> {
        if reading.quantity < 0 {
            return Err(KernelError::validation(
                "meter quantity must be non-negative",
            ));
        }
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
        .fetch_one(&mut *conn)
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
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("insert meter reading failed: {e}")))?;
        Ok(inserted.is_some())
    }

    /// Atom 7: Deduplicated usage reading per `(tenant, agreement, period, idempotency_key)`.
    pub async fn record_meter_reading(&self, reading: &MeterReading) -> Result<bool, KernelError> {
        let mut tx = self.begin_tenant_tx(&reading.tenant).await?;
        let created = Self::record_meter_reading_in_conn(&mut tx, reading).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit meter reading failed: {e}")))?;
        Ok(created)
    }

    /// Count total attestations persisted for an agreement (used to prove zero duplicate effects).
    pub async fn count_attestations(
        &self,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<i64, KernelError> {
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
        tx.commit().await.map_err(|e| {
            KernelError::internal(format!("commit count attestations tx failed: {e}"))
        })?;
        Ok(count)
    }

    /// Fetch an immutable ModelLock by ID (`model@version`).
    pub async fn get_model_lock(
        &self,
        tenant: &str,
        model_lock_id: &str,
    ) -> Result<ModelLock, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let lock = Self::get_model_lock_in_conn(&mut tx, tenant, model_lock_id).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit get model lock tx failed: {e}")))?;
        Ok(lock)
    }

    /// Resolve an exact version inside the caller's checkout transaction.
    pub async fn get_model_lock_in_conn(
        tx: &mut PgConnection,
        tenant: &str,
        model_lock_id: &str,
    ) -> Result<ModelLock, KernelError> {
        let raw = sqlx::query_scalar!(
            r#"
            SELECT canonical_json AS "canonical_json!"
            FROM public.kernel_model_locks
            WHERE tenant = $1 AND id = $2
            "#,
            tenant,
            model_lock_id
        )
        .fetch_optional(tx)
        .await
        .map_err(|e| KernelError::internal(format!("get model lock failed: {e}")))?
        .ok_or_else(|| {
            KernelError::validation(format!("model lock '{model_lock_id}' not found"))
        })?;
        serde_json::from_value(raw)
            .map_err(|e| KernelError::internal(format!("decode model lock failed: {e}")))
    }

    /// List published OfferVersions (`model_id` optional filter).
    pub async fn list_offers(
        &self,
        tenant: &str,
        model_id: Option<&str>,
    ) -> Result<Vec<OfferVersion>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let rows = sqlx::query!(
            r#"
            SELECT o.id AS "id!", o.model_lock_id AS "model_lock_id!",
                   o.offer_version AS "offer_version!", o.digest AS "digest!",
                   o.parameters AS "parameters!", o.active AS "active!"
            FROM public.kernel_offers o
            JOIN public.kernel_model_locks m
              ON m.tenant = o.tenant AND m.id = o.model_lock_id
            WHERE o.tenant = $1
              AND ($2::text IS NULL OR m.model_id = $2)
            ORDER BY o.id, o.offer_version
            "#,
            tenant,
            model_id
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("list offers failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit list offers tx failed: {e}")))?;
        Ok(rows
            .into_iter()
            .map(|r| OfferVersion {
                tenant: tenant.to_string(),
                id: r.id,
                model_lock_id: r.model_lock_id,
                offer_version: r.offer_version,
                digest: r.digest,
                parameters: serde_json::from_value(r.parameters).unwrap_or_default(),
                active: r.active,
            })
            .collect())
    }

    /// List precondition edges of an Agreement's Obligation DAG inside an active connection.
    pub async fn list_obligation_edges_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<Vec<ObligationEdge>, KernelError> {
        let rows = sqlx::query!(
            r#"
            SELECT f.node_key AS "from_node!", t.node_key AS "to_node!", e.edge_kind AS "edge_kind!"
            FROM public.kernel_obligation_edges e
            JOIN public.kernel_obligations f ON f.tenant = e.tenant AND f.id = e.from_node_id
            JOIN public.kernel_obligations t ON t.tenant = e.tenant AND t.id = e.to_node_id
            WHERE e.tenant = $1 AND e.agreement_id = $2
            ORDER BY f.node_key, t.node_key
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("list obligation edges failed: {e}")))?;
        Ok(rows
            .into_iter()
            .map(|r| ObligationEdge {
                from_node: r.from_node,
                to_node: r.to_node,
                edge_kind: r.edge_kind,
            })
            .collect())
    }

    /// List precondition edges of an Agreement's Obligation DAG.
    pub async fn list_obligation_edges(
        &self,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<Vec<ObligationEdge>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let out = Self::list_obligation_edges_in_conn(&mut tx, tenant, agreement_id).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit list edges tx failed: {e}")))?;
        Ok(out)
    }

    /// List outbox effects for an Agreement inside an active connection.
    pub async fn list_outbox_effects_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<Vec<OutboxEffect>, KernelError> {
        let rows = sqlx::query!(
            r#"
            SELECT id AS "id!", agreement_id, obligation_id, adapter_id AS "adapter_id!",
                   action AS "action!", payload AS "payload!", idempotency_key AS "idempotency_key!",
                   state AS "state!", external_ref, attempts AS "attempts!", last_error
            FROM public.kernel_outbox_effects
            WHERE tenant = $1 AND agreement_id = $2
            ORDER BY created_at, id
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("list outbox effects failed: {e}")))?;
        rows.into_iter()
            .map(|r| {
                Ok(OutboxEffect {
                    tenant: tenant.to_string(),
                    id: r.id,
                    agreement_id: r.agreement_id,
                    obligation_id: r.obligation_id,
                    adapter_id: r.adapter_id,
                    action: r.action,
                    payload: r.payload,
                    idempotency_key: r.idempotency_key,
                    state: parse_effect_state(&r.state)?,
                    external_ref: r.external_ref,
                    attempts: r.attempts,
                    last_error: r.last_error,
                })
            })
            .collect()
    }

    /// List outbox effects for an Agreement.
    pub async fn list_outbox_effects(
        &self,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<Vec<OutboxEffect>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let out = Self::list_outbox_effects_in_conn(&mut tx, tenant, agreement_id).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit list effects tx failed: {e}")))?;
        Ok(out)
    }

    /// Assemble a full AgreementProjection from authoritative Ring-0 tables (no foreign joins).
    pub async fn agreement_projection(
        &self,
        tenant: &str,
        agreement_or_idempotency: &str,
    ) -> Result<AgreementProjection, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let agreement = if let Some(found) =
            Self::find_agreement_by_idempotency_in_conn(&mut tx, tenant, agreement_or_idempotency)
                .await?
        {
            found
        } else {
            Self::get_agreement_in_conn(&mut tx, tenant, agreement_or_idempotency).await?
        };
        let obligations = Self::list_obligations_in_conn(&mut tx, tenant, &agreement.id).await?;
        let edges = Self::list_obligation_edges_in_conn(&mut tx, tenant, &agreement.id).await?;
        let all_accts = Self::read_ledger_accounts_in_conn(&mut tx, tenant, None).await?;
        let outbox_effects =
            Self::list_outbox_effects_in_conn(&mut tx, tenant, &agreement.id).await?;
        tx.commit().await.map_err(|e| {
            KernelError::internal(format!("commit agreement projection failed: {e}"))
        })?;
        Ok(AgreementProjection {
            agreement,
            obligations,
            edges,
            ledger_accounts: all_accts,
            outbox_effects,
        })
    }

    /// Atom 4: Propose a versioned Agreement amendment idempotently without mutating active terms.
    pub async fn propose_amendment(&self, amendment: &Amendment) -> Result<Amendment, KernelError> {
        if amendment.idempotency_key.trim().is_empty() {
            return Err(KernelError::validation(
                "amendment idempotency_key required",
            ));
        }
        let mut tx = self.begin_tenant_tx(&amendment.tenant).await?;
        if let Some(existing) = sqlx::query!(
            r#"
            SELECT id AS "id!", agreement_id AS "agreement_id!", amendment_seq AS "amendment_seq!",
                   delta_dag AS "delta_dag!", delta_ledger AS "delta_ledger!",
                   state AS "state!", proposer_principal_id AS "proposer_principal_id!",
                   approved_by_principal_id, digest AS "digest!"
            FROM public.kernel_amendments
            WHERE tenant = $1 AND idempotency_key = $2
            "#,
            amendment.tenant,
            amendment.idempotency_key
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("check amendment idempotency failed: {e}")))?
        {
            tx.commit().await.map_err(|e| {
                KernelError::internal(format!("commit idempotent amendment failed: {e}"))
            })?;
            return Ok(Amendment {
                tenant: amendment.tenant.clone(),
                id: existing.id,
                agreement_id: existing.agreement_id,
                amendment_seq: existing.amendment_seq,
                delta_dag: existing.delta_dag,
                delta_ledger: existing.delta_ledger,
                state: existing.state,
                proposer_principal_id: existing.proposer_principal_id,
                approved_by_principal_id: existing.approved_by_principal_id,
                digest: existing.digest,
                idempotency_key: amendment.idempotency_key.clone(),
            });
        }

        let max_seq: i32 = sqlx::query_scalar!(
            r#"
            SELECT COALESCE(MAX(amendment_seq), 0)::integer AS "max_seq!"
            FROM public.kernel_amendments
            WHERE tenant = $1 AND agreement_id = $2
            "#,
            amendment.tenant,
            amendment.agreement_id
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("query amendment seq failed: {e}")))?;
        let seq = if amendment.amendment_seq > max_seq {
            amendment.amendment_seq
        } else {
            max_seq + 1
        };

        sqlx::query!(
            r#"
            INSERT INTO public.kernel_amendments (
                tenant, id, agreement_id, amendment_seq, delta_dag, delta_ledger,
                state, proposer_principal_id, approved_by_principal_id, digest, idempotency_key
            )
            VALUES ($1, $2, $3, $4, $5, $6, 'proposed', $7, NULL, $8, $9)
            "#,
            amendment.tenant,
            amendment.id,
            amendment.agreement_id,
            seq,
            amendment.delta_dag,
            amendment.delta_ledger,
            amendment.proposer_principal_id,
            amendment.digest,
            amendment.idempotency_key
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("insert amendment failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit propose amendment failed: {e}")))?;

        let mut out = amendment.clone();
        out.amendment_seq = seq;
        out.state = "proposed".into();
        out.approved_by_principal_id = None;
        Ok(out)
    }

    async fn load_and_validate_amended_dag(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        delta: &AmendmentDelta,
    ) -> Result<(BTreeMap<String, String>, Vec<ObligationEdge>), KernelError> {
        let existing_nodes = sqlx::query!(
            r#"
            SELECT id AS "id!", node_key AS "node_key!", debtor_party AS "debtor_party!",
                   creditor_party AS "creditor_party!", type_uri AS "type_uri!",
                   payload AS "payload!", state AS "state!", trigger_kind AS "trigger_kind!"
            FROM public.kernel_obligations
            WHERE tenant = $1 AND agreement_id = $2
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| {
            KernelError::internal(format!("load obligations for amendment failed: {e}"))
        })?;

        let existing_edges = sqlx::query!(
            r#"
            SELECT f.node_key AS "from_node!", t.node_key AS "to_node!", e.edge_kind AS "edge_kind!"
            FROM public.kernel_obligation_edges e
            JOIN public.kernel_obligations f ON f.tenant = e.tenant AND f.id = e.from_node_id
            JOIN public.kernel_obligations t ON t.tenant = e.tenant AND t.id = e.to_node_id
            WHERE e.tenant = $1 AND e.agreement_id = $2
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("load edges for amendment failed: {e}")))?;

        let mut key_to_id: BTreeMap<String, String> = BTreeMap::new();
        let mut node_states: BTreeMap<String, ObligationState> = BTreeMap::new();
        let mut all_nodes =
            Vec::with_capacity(existing_nodes.len() + delta.added_obligations.len());
        for r in existing_nodes {
            let st = parse_obligation_state(&r.state)?;
            key_to_id.insert(r.node_key.clone(), r.id);
            node_states.insert(r.node_key.clone(), st);
            all_nodes.push(ObligationNode {
                node_key: r.node_key,
                debtor_party: r.debtor_party,
                creditor_party: r.creditor_party,
                type_uri: r.type_uri,
                payload: r.payload,
                state: st,
                trigger_kind: r.trigger_kind,
            });
        }
        for cancel_key in &delta.cancel_node_keys {
            let Some(st) = node_states.get(cancel_key) else {
                return Err(KernelError::validation(format!(
                    "cannot cancel missing obligation '{cancel_key}'"
                )));
            };
            if *st == ObligationState::Satisfied {
                return Err(KernelError::conflict(format!(
                    "cannot cancel already satisfied obligation '{cancel_key}'; use compensating obligation"
                )));
            }
        }
        for add in &delta.added_obligations {
            all_nodes.push(add.clone());
        }

        let mut all_edges = Vec::with_capacity(existing_edges.len() + delta.added_edges.len());
        for e in existing_edges {
            all_edges.push(ObligationEdge {
                from_node: e.from_node,
                to_node: e.to_node,
                edge_kind: e.edge_kind,
            });
        }
        for e in &delta.added_edges {
            all_edges.push(e.clone());
        }
        ObligationDag::new(all_nodes, all_edges.clone()).validate_acyclic()?;
        Ok((key_to_id, all_edges))
    }

    async fn apply_amendment_dag_changes(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        delta: &AmendmentDelta,
        key_to_id: &mut BTreeMap<String, String>,
        all_edges: &[ObligationEdge],
    ) -> Result<(), KernelError> {
        let incoming_new: BTreeSet<String> = all_edges.iter().map(|e| e.to_node.clone()).collect();
        for node in &delta.added_obligations {
            let ob_id = uuid::Uuid::new_v4().to_string();
            let init_state = if incoming_new.contains(&node.node_key) {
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
                init_state,
                node.trigger_kind
            )
            .execute(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("insert amended obligation failed: {e}")))?;
            key_to_id.insert(node.node_key.clone(), ob_id);
        }
        for edge in &delta.added_edges {
            let from_id = key_to_id.get(&edge.from_node).ok_or_else(|| {
                KernelError::validation(format!("missing edge from '{}'", edge.from_node))
            })?;
            let to_id = key_to_id.get(&edge.to_node).ok_or_else(|| {
                KernelError::validation(format!("missing edge to '{}'", edge.to_node))
            })?;
            sqlx::query!(
                r#"
                INSERT INTO public.kernel_obligation_edges (tenant, agreement_id, from_node_id, to_node_id, edge_kind)
                VALUES ($1, $2, $3, $4, $5)
                ON CONFLICT DO NOTHING
                "#,
                tenant,
                agreement_id,
                from_id,
                to_id,
                edge.edge_kind
            )
            .execute(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("insert amended edge failed: {e}")))?;
        }
        for cancel_key in &delta.cancel_node_keys {
            sqlx::query!(
                r#"
                UPDATE public.kernel_obligations
                SET state = 'cancelled', revision = revision + 1
                WHERE tenant = $1 AND agreement_id = $2 AND node_key = $3
                "#,
                tenant,
                agreement_id,
                cancel_key
            )
            .execute(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("cancel obligation failed: {e}")))?;
        }
        Ok(())
    }

    /// Atom 4+5+6: Accept an Amendment atomically, enforcing merged DAG acyclicity and append-only ledger reversals.
    pub async fn accept_amendment(
        &self,
        tenant: &str,
        agreement_id: &str,
        amendment_id: &str,
        approver_principal_id: &str,
        delta: AmendmentDelta,
    ) -> Result<Agreement, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;

        let _agr_rev = sqlx::query_scalar!(
            r#"
            SELECT revision AS "revision!"
            FROM public.kernel_agreements
            WHERE tenant = $1 AND id = $2
            FOR UPDATE
            "#,
            tenant,
            agreement_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("lock agreement for amendment failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("agreement '{agreement_id}' not found")))?;

        let am_state = sqlx::query_scalar!(
            r#"
            SELECT state AS "state!"
            FROM public.kernel_amendments
            WHERE tenant = $1 AND id = $2 AND agreement_id = $3
            FOR UPDATE
            "#,
            tenant,
            amendment_id,
            agreement_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("lock amendment failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("amendment '{amendment_id}' not found")))?;

        if am_state == "accepted" {
            tx.commit().await.map_err(|e| {
                KernelError::internal(format!("commit idempotent accept failed: {e}"))
            })?;
            return self.get_agreement(tenant, agreement_id).await;
        }
        if am_state != "proposed" {
            return Err(KernelError::conflict(format!(
                "amendment '{amendment_id}' is in state '{am_state}'"
            )));
        }

        let (mut key_to_id, all_edges) =
            Self::load_and_validate_amended_dag(&mut tx, tenant, agreement_id, &delta).await?;
        Self::apply_amendment_dag_changes(
            &mut tx,
            tenant,
            agreement_id,
            &delta,
            &mut key_to_id,
            &all_edges,
        )
        .await?;

        if let Some(mut ledger_tx) = delta.ledger_tx {
            ledger_tx.tenant = tenant.to_string();
            ledger_tx.agreement_id = Some(agreement_id.to_string());
            let mut seen_accts = BTreeSet::new();
            for entry in &ledger_tx.entries {
                if seen_accts.insert(entry.account_id.clone()) {
                    Self::ensure_ledger_account_in_conn(
                        &mut tx,
                        &LedgerAccount {
                            tenant: tenant.to_string(),
                            id: entry.account_id.clone(),
                            agreement_id: Some(agreement_id.to_string()),
                            holder_ref: entry.account_id.clone(),
                            account_kind: "amendment".into(),
                            unit: entry.unit.clone(),
                            balance_minor: 0,
                            revision: 1,
                        },
                    )
                    .await?;
                }
            }
            Self::post_ledger_in_conn(&mut tx, &ledger_tx).await?;
        }

        for eff in delta.effects {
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
            .map_err(|e| KernelError::internal(format!("enqueue amendment effect failed: {e}")))?;
        }

        sqlx::query!(
            r#"
            UPDATE public.kernel_amendments
            SET state = 'accepted', approved_by_principal_id = $4
            WHERE tenant = $1 AND id = $2 AND agreement_id = $3
            "#,
            tenant,
            amendment_id,
            agreement_id,
            approver_principal_id
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("mark amendment accepted failed: {e}")))?;

        sqlx::query!(
            r#"
            UPDATE public.kernel_agreements
            SET revision = revision + 1
            WHERE tenant = $1 AND id = $2
            "#,
            tenant,
            agreement_id
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("bump agreement revision failed: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit accept amendment failed: {e}")))?;
        self.get_agreement(tenant, agreement_id).await
    }

    /// Atom 6+7: Close a metered billing period inside an active tenant connection.
    #[allow(clippy::too_many_arguments)]
    pub async fn close_billing_period_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        period_key: &str,
        port: &dyn ValuationPort,
        buyer_acct: &str,
        seller_acct: &str,
        unit_minor_per_unit: i64,
        tax_bps: u32,
        currency: &str,
        idempotency_key: &str,
    ) -> Result<(Option<LedgerTransaction>, i64), KernelError> {
        let rows = sqlx::query!(
            r#"
            SELECT quantity AS "quantity!", period_closed AS "period_closed!"
            FROM public.kernel_meter_readings
            WHERE tenant = $1 AND agreement_id = $2 AND period_key = $3
            FOR UPDATE
            "#,
            tenant,
            agreement_id,
            period_key
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("lock meter readings failed: {e}")))?;

        if rows.iter().any(|r| r.period_closed) {
            return Err(KernelError::conflict(format!(
                "billing period '{period_key}' on agreement '{agreement_id}' already closed"
            )));
        }

        let total_qty: i64 = rows.iter().map(|r| r.quantity).sum();
        let u64_qty = u64::try_from(total_qty)
            .map_err(|_| KernelError::validation("negative meter sum cannot be billed"))?;

        let valuation_total_minor = if u64_qty == 0 {
            0
        } else {
            port.evaluate(ValuationInput {
                selection_key: format!("period:{period_key}"),
                unit_minor: unit_minor_per_unit,
                quantity: 0,
                usage_units: u64_qty,
                tax_bps,
                currency: currency.to_string(),
                time_epoch_secs: 0,
                context: BTreeMap::new(),
            })
            .map_err(|e| KernelError::validation(format!("period valuation failed: {e}")))?
            .total_minor
        };

        if rows.is_empty() {
            sqlx::query!(
                r#"
                INSERT INTO public.kernel_meter_readings (
                    tenant, id, agreement_id, period_key, meter_key, quantity, unit, idempotency_key, period_closed
                )
                VALUES ($1, $2, $3, $4, '_period_close', 0, 'unit', $5, true)
                "#,
                tenant,
                uuid::Uuid::new_v4().to_string(),
                agreement_id,
                period_key,
                format!("close:{period_key}:{idempotency_key}")
            )
            .execute(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("insert close marker failed: {e}")))?;
        } else {
            sqlx::query!(
                r#"
                UPDATE public.kernel_meter_readings
                SET period_closed = true
                WHERE tenant = $1 AND agreement_id = $2 AND period_key = $3
                "#,
                tenant,
                agreement_id,
                period_key
            )
            .execute(&mut *conn)
            .await
            .map_err(|e| {
                KernelError::internal(format!("mark billing period closed failed: {e}"))
            })?;
        }

        let posted = if valuation_total_minor > 0 {
            let ltx = LedgerTransaction {
                tenant: tenant.to_string(),
                id: format!("tx-period-{}", uuid::Uuid::new_v4()),
                agreement_id: Some(agreement_id.to_string()),
                idempotency_key: idempotency_key.to_string(),
                description: format!(
                    "Close billing period {period_key} ({total_qty} metered units)"
                ),
                reversals_tx_id: None,
                entries: vec![
                    crate::ledger::LedgerEntry::debit(buyer_acct, currency, valuation_total_minor),
                    crate::ledger::LedgerEntry::credit(
                        seller_acct,
                        currency,
                        valuation_total_minor,
                    ),
                ],
            };
            Self::post_ledger_in_conn(&mut *conn, &ltx).await?;
            Some(ltx)
        } else {
            None
        };

        Ok((posted, total_qty))
    }

    /// Atom 6+7: Close a metered billing period once under TX lock, evaluate usage via pinned ValuationPort, and post balanced receivable/revenue entries.
    #[allow(clippy::too_many_arguments)]
    pub async fn close_billing_period(
        &self,
        tenant: &str,
        agreement_id: &str,
        period_key: &str,
        port: &dyn ValuationPort,
        buyer_acct: &str,
        seller_acct: &str,
        unit_minor_per_unit: i64,
        tax_bps: u32,
        currency: &str,
        idempotency_key: &str,
    ) -> Result<(Option<LedgerTransaction>, i64), KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let out = Self::close_billing_period_in_conn(
            &mut tx,
            tenant,
            agreement_id,
            period_key,
            port,
            buyer_acct,
            seller_acct,
            unit_minor_per_unit,
            tax_bps,
            currency,
            idempotency_key,
        )
        .await?;
        tx.commit().await.map_err(|e| {
            KernelError::internal(format!("commit close_billing_period failed: {e}"))
        })?;
        Ok(out)
    }

    /// Atom 3: List all registered evaluators (`active` + `retired`) for a tenant.
    pub async fn list_evaluators(&self, tenant: &str) -> Result<Vec<StoredEvaluator>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let rows = sqlx::query!(
            r#"
            SELECT id AS "id!", port_id AS "port_id!", version AS "version!",
                   runtime_kind AS "runtime_kind!", artifact_digest AS "artifact_digest!",
                   unit_schema AS "unit_schema!", status AS "status!",
                   metadata AS "metadata!", revision AS "revision!"
            FROM public.kernel_evaluator_registry
            WHERE tenant = $1
            ORDER BY port_id, version
            "#,
            tenant
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("list evaluators failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit list evaluators failed: {e}")))?;
        Ok(rows
            .into_iter()
            .map(|r| StoredEvaluator {
                tenant: tenant.to_string(),
                id: r.id,
                port_id: r.port_id,
                version: r.version,
                runtime_kind: r.runtime_kind,
                artifact_digest: r.artifact_digest,
                unit_schema: r.unit_schema,
                status: r.status,
                metadata: r.metadata,
                revision: r.revision,
            })
            .collect())
    }

    /// Atom 4: List all immutable compiled ModelLocks for a tenant.
    pub async fn list_model_locks(&self, tenant: &str) -> Result<Vec<ModelLock>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let rows = sqlx::query_scalar!(
            r#"
            SELECT canonical_json AS "canonical_json!"
            FROM public.kernel_model_locks
            WHERE tenant = $1
            ORDER BY model_id, version
            "#,
            tenant
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("list model locks failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit list model locks failed: {e}")))?;
        rows.into_iter()
            .map(|raw| {
                serde_json::from_value(raw)
                    .map_err(|e| KernelError::internal(format!("decode model lock failed: {e}")))
            })
            .collect()
    }

    /// Atom 1: List mandates for a tenant (optionally filtered by principal_id).
    pub async fn list_mandates(
        &self,
        tenant: &str,
        principal_id: Option<&str>,
    ) -> Result<Vec<Mandate>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let rows = sqlx::query!(
            r#"
            SELECT id AS "id!", principal_id AS "principal_id!", role AS "role!",
                   scope AS "scope!", delegated_from,
                   approval_threshold_minor, budget_ceiling_minor, budget_unit,
                   spent_minor AS "spent_minor!",
                   EXTRACT(EPOCH FROM expires_at)::bigint AS expires_at_secs,
                   active AS "active!", revision AS "revision!"
            FROM public.kernel_mandates
            WHERE tenant = $1 AND ($2::text IS NULL OR principal_id = $2)
            ORDER BY id
            "#,
            tenant,
            principal_id
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("list mandates failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit list mandates failed: {e}")))?;
        rows.into_iter()
            .map(|r| {
                let scope_doc: MandateScopeDoc = serde_json::from_value(r.scope).map_err(|e| {
                    KernelError::internal(format!("decode mandate scope failed: {e}"))
                })?;
                Ok(Mandate {
                    tenant: tenant.to_string(),
                    id: r.id,
                    principal_id: r.principal_id,
                    role: r.role,
                    allowed_actions: scope_doc.allowed_actions,
                    delegated_from: r.delegated_from,
                    approval_threshold_minor: r.approval_threshold_minor,
                    budget_ceiling_minor: r.budget_ceiling_minor,
                    budget_unit: r.budget_unit,
                    spent_minor: r.spent_minor,
                    expires_at_epoch_secs: r.expires_at_secs,
                    active: r.active,
                    revision: r.revision,
                })
            })
            .collect()
    }

    /// Atom 4: Load a single persisted Quote.
    pub async fn get_quote(&self, tenant: &str, quote_id: &str) -> Result<Quote, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let row = sqlx::query!(
            r#"
            SELECT id AS "id!", offer_id AS "offer_id!", offer_version AS "offer_version!",
                   principal_id AS "principal_id!", digest AS "digest!",
                   valuation_output AS "valuation_output!", currency AS "currency!",
                   total_minor AS "total_minor!",
                   EXTRACT(EPOCH FROM expires_at)::bigint AS "expires_at_secs!",
                   consumed AS "consumed!"
            FROM public.kernel_quotes
            WHERE tenant = $1 AND id = $2
            "#,
            tenant,
            quote_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("get quote failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("quote '{quote_id}' not found")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit get quote failed: {e}")))?;
        Ok(Quote {
            tenant: tenant.to_string(),
            id: row.id,
            offer_id: row.offer_id,
            offer_version: row.offer_version,
            principal_id: row.principal_id,
            digest: row.digest,
            valuation_output: row.valuation_output,
            currency: row.currency,
            total_minor: row.total_minor,
            expires_at_epoch_secs: row.expires_at_secs,
            consumed: row.consumed,
        })
    }

    /// Atom 4: Fetch a single Amendment by id.
    pub async fn get_amendment(
        &self,
        tenant: &str,
        amendment_id: &str,
    ) -> Result<Amendment, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let r = sqlx::query!(
            r#"
            SELECT id AS "id!", agreement_id AS "agreement_id!", amendment_seq AS "amendment_seq!",
                   delta_dag AS "delta_dag!", delta_ledger AS "delta_ledger!",
                   state AS "state!", proposer_principal_id AS "proposer_principal_id!",
                   approved_by_principal_id, digest AS "digest!",
                   idempotency_key AS "idempotency_key!"
            FROM public.kernel_amendments
            WHERE tenant = $1 AND id = $2
            "#,
            tenant,
            amendment_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("get amendment failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("amendment '{amendment_id}' not found")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit get amendment failed: {e}")))?;
        Ok(Amendment {
            tenant: tenant.to_string(),
            id: r.id,
            agreement_id: r.agreement_id,
            amendment_seq: r.amendment_seq,
            delta_dag: r.delta_dag,
            delta_ledger: r.delta_ledger,
            state: r.state,
            proposer_principal_id: r.proposer_principal_id,
            approved_by_principal_id: r.approved_by_principal_id,
            digest: r.digest,
            idempotency_key: r.idempotency_key,
        })
    }

    /// Atom 4: List Amendments for an Agreement.
    pub async fn list_amendments(
        &self,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<Vec<Amendment>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let rows = sqlx::query!(
            r#"
            SELECT id AS "id!", agreement_id AS "agreement_id!", amendment_seq AS "amendment_seq!",
                   delta_dag AS "delta_dag!", delta_ledger AS "delta_ledger!",
                   state AS "state!", proposer_principal_id AS "proposer_principal_id!",
                   approved_by_principal_id, digest AS "digest!",
                   idempotency_key AS "idempotency_key!"
            FROM public.kernel_amendments
            WHERE tenant = $1 AND agreement_id = $2
            ORDER BY amendment_seq
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("list amendments failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit list amendments failed: {e}")))?;
        Ok(rows
            .into_iter()
            .map(|r| Amendment {
                tenant: tenant.to_string(),
                id: r.id,
                agreement_id: r.agreement_id,
                amendment_seq: r.amendment_seq,
                delta_dag: r.delta_dag,
                delta_ledger: r.delta_ledger,
                state: r.state,
                proposer_principal_id: r.proposer_principal_id,
                approved_by_principal_id: r.approved_by_principal_id,
                digest: r.digest,
                idempotency_key: r.idempotency_key,
            })
            .collect())
    }

    async fn list_agreements_with_mode(
        &self,
        tenant: &str,
        prefer_replica: bool,
    ) -> Result<Vec<Agreement>, KernelError> {
        let mut tx = if prefer_replica {
            self.begin_replica_read_tx(tenant).await?
        } else {
            self.begin_tenant_tx(tenant).await?
        };
        let rows = sqlx::query!(
            r#"
            SELECT id AS "id!", quote_id AS "quote_id!", offer_id AS "offer_id!",
                   offer_version AS "offer_version!", offer_digest AS "offer_digest!",
                   model_lock_id AS "model_lock_id!", model_lock_digest AS "model_lock_digest!",
                   quote_digest AS "quote_digest!", pinned_provider_digests AS "pinned_provider_digests!",
                   agreement_digest AS "agreement_digest!", parties AS "parties!",
                   state AS "state!", idempotency_key AS "idempotency_key!",
                   revision AS "revision!"
            FROM public.kernel_agreements
            WHERE tenant = $1
            ORDER BY created_at DESC
            "#,
            tenant
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("list agreements failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit list agreements failed: {e}")))?;
        rows.into_iter()
            .map(|r| {
                let pinned_provider_digests: BTreeMap<String, String> =
                    serde_json::from_value(r.pinned_provider_digests).map_err(|e| {
                        KernelError::internal(format!("decode pinned digests failed: {e}"))
                    })?;
                let parties: Vec<String> = serde_json::from_value(r.parties)
                    .map_err(|e| KernelError::internal(format!("decode parties failed: {e}")))?;
                Ok(Agreement {
                    tenant: tenant.to_string(),
                    id: r.id,
                    quote_id: r.quote_id,
                    offer_id: r.offer_id,
                    offer_version: r.offer_version,
                    offer_digest: r.offer_digest,
                    model_lock_id: r.model_lock_id,
                    model_lock_digest: r.model_lock_digest,
                    quote_digest: r.quote_digest,
                    pinned_provider_digests,
                    agreement_digest: r.agreement_digest,
                    parties,
                    state: r.state,
                    idempotency_key: r.idempotency_key,
                    revision: r.revision,
                })
            })
            .collect()
    }

    /// Atom 4: List Agreements for a tenant on the primary transactional pool.
    pub async fn list_agreements(&self, tenant: &str) -> Result<Vec<Agreement>, KernelError> {
        self.list_agreements_with_mode(tenant, false).await
    }

    /// Atom 4: List Agreements for a tenant using replica-safe routing when permitted by lag bounds.
    pub async fn list_agreements_replica_read(
        &self,
        tenant: &str,
    ) -> Result<Vec<Agreement>, KernelError> {
        self.list_agreements_with_mode(tenant, true).await
    }

    /// Atom 2: List all ResourcePools for a tenant.
    pub async fn list_resource_pools(
        &self,
        tenant: &str,
    ) -> Result<Vec<ResourcePool>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let rows = sqlx::query!(
            r#"
            SELECT id AS "id!", owner AS "owner!", kind AS "kind!", resource_id AS "resource_id!",
                   capacity AS "capacity!", unit AS "unit!"
            FROM public.kernel_resource_pools
            WHERE tenant = $1
            ORDER BY id
            "#,
            tenant
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("list resource pools failed: {e}")))?;
        tx.commit().await.map_err(|e| {
            KernelError::internal(format!("commit list resource pools failed: {e}"))
        })?;
        Ok(rows
            .into_iter()
            .map(|r| ResourcePool {
                tenant: tenant.to_string(),
                id: r.id,
                resource: ResourceRef {
                    owner: r.owner,
                    kind: r.kind,
                    id: r.resource_id,
                    rev: 1,
                },
                capacity: r.capacity,
                unit: r.unit,
            })
            .collect())
    }

    /// Atom 2: List active/recent Allocations for a tenant (optionally scoped by pool_id).
    pub async fn list_allocations(
        &self,
        tenant: &str,
        pool_id: Option<&str>,
    ) -> Result<Vec<Allocation>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let rows = sqlx::query!(
            r#"
            SELECT id AS "id!", pool_id AS "pool_id!",
                   holder_principal_id AS "holder_principal_id!",
                   agreement_id, state AS "state!", quantity AS "quantity!",
                   EXTRACT(EPOCH FROM slot_start)::bigint AS slot_start_secs,
                   EXTRACT(EPOCH FROM slot_end)::bigint AS slot_end_secs,
                   EXTRACT(EPOCH FROM expires_at)::bigint AS expires_at_secs,
                   idempotency_key AS "idempotency_key!", revision AS "revision!"
            FROM public.kernel_allocations
            WHERE tenant = $1 AND ($2::text IS NULL OR pool_id = $2)
            ORDER BY created_at DESC
            "#,
            tenant,
            pool_id
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("list allocations failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit list allocations failed: {e}")))?;
        rows.into_iter()
            .map(|r| {
                let state = parse_allocation_state(&r.state)?;
                let window = match (r.slot_start_secs, r.slot_end_secs) {
                    (Some(s), Some(e)) => Some(TimeWindow::new(s, e)?),
                    _ => None,
                };
                Ok(Allocation {
                    tenant: tenant.to_string(),
                    id: r.id,
                    pool_id: r.pool_id,
                    holder_principal_id: r.holder_principal_id,
                    agreement_id: r.agreement_id,
                    state,
                    quantity: r.quantity,
                    window,
                    idempotency_key: r.idempotency_key,
                    expires_at_epoch_secs: r.expires_at_secs,
                    revision: r.revision,
                })
            })
            .collect()
    }

    /// Atom 6: List double-entry LedgerTransactions (with their entries) for a tenant.
    pub async fn list_ledger_transactions(
        &self,
        tenant: &str,
        agreement_id: Option<&str>,
    ) -> Result<Vec<LedgerTransaction>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let tx_rows = sqlx::query!(
            r#"
            SELECT id AS "id!", agreement_id, idempotency_key AS "idempotency_key!",
                   description AS "description!", reversals_tx_id
            FROM public.kernel_ledger_transactions
            WHERE tenant = $1 AND ($2::text IS NULL OR agreement_id = $2)
            ORDER BY created_at, id
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("list ledger txs failed: {e}")))?;

        let entry_rows = sqlx::query!(
            r#"
            SELECT e.id AS "id!", e.transaction_id AS "transaction_id!",
                   e.account_id AS "account_id!", e.unit AS "unit!",
                   e.debit_minor AS "debit_minor!", e.credit_minor AS "credit_minor!"
            FROM public.kernel_ledger_entries e
            JOIN public.kernel_ledger_transactions t
              ON t.tenant = e.tenant AND t.id = e.transaction_id
            WHERE e.tenant = $1 AND ($2::text IS NULL OR t.agreement_id = $2)
            ORDER BY e.created_at, e.id
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("list ledger entries failed: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit list ledger txs failed: {e}")))?;

        let mut by_tx: BTreeMap<String, Vec<crate::ledger::LedgerEntry>> = BTreeMap::new();
        for e in entry_rows {
            let (side, amount_minor) = if e.debit_minor > 0 {
                (crate::ledger::EntrySide::Debit, e.debit_minor)
            } else {
                (crate::ledger::EntrySide::Credit, e.credit_minor)
            };
            by_tx
                .entry(e.transaction_id)
                .or_default()
                .push(crate::ledger::LedgerEntry {
                    id: e.id,
                    account_id: e.account_id,
                    unit: e.unit,
                    side,
                    amount_minor,
                });
        }
        Ok(tx_rows
            .into_iter()
            .map(|r| LedgerTransaction {
                tenant: tenant.to_string(),
                entries: by_tx.remove(&r.id).unwrap_or_default(),
                id: r.id,
                agreement_id: r.agreement_id,
                idempotency_key: r.idempotency_key,
                description: r.description,
                reversals_tx_id: r.reversals_tx_id,
            })
            .collect())
    }

    /// Atom 7: List MeterReadings for an Agreement.
    pub async fn list_meter_readings(
        &self,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<Vec<MeterReading>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let rows = sqlx::query!(
            r#"
            SELECT id AS "id!", agreement_id AS "agreement_id!",
                   period_key AS "period_key!", meter_key AS "meter_key!",
                   quantity AS "quantity!", unit AS "unit!",
                   idempotency_key AS "idempotency_key!", period_closed AS "period_closed!"
            FROM public.kernel_meter_readings
            WHERE tenant = $1 AND agreement_id = $2
            ORDER BY recorded_at, id
            "#,
            tenant,
            agreement_id
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("list meter readings failed: {e}")))?;
        tx.commit().await.map_err(|e| {
            KernelError::internal(format!("commit list meter readings failed: {e}"))
        })?;
        Ok(rows
            .into_iter()
            .map(|r| MeterReading {
                tenant: tenant.to_string(),
                id: r.id,
                agreement_id: r.agreement_id,
                period_key: r.period_key,
                meter_key: r.meter_key,
                quantity: r.quantity,
                unit: r.unit,
                idempotency_key: r.idempotency_key,
                period_closed: r.period_closed,
            })
            .collect())
    }

    async fn post_psp_webhook_ledger(
        conn: &mut PgConnection,
        tenant: &str,
        event_id: &str,
        agr_id: &str,
        event_type: &str,
        amt: i64,
        cur_unit: &str,
    ) -> Result<String, KernelError> {
        let rev_acct = format!("acct:rev:{agr_id}:{cur_unit}");
        let ar_acct = format!("acct:ar:{agr_id}:{cur_unit}");
        Self::ensure_ledger_account_in_conn(
            &mut *conn,
            &LedgerAccount {
                tenant: tenant.to_string(),
                id: rev_acct.clone(),
                agreement_id: Some(agr_id.to_string()),
                holder_ref: "counterparty".to_string(),
                account_kind: "revenue".to_string(),
                unit: cur_unit.to_string(),
                balance_minor: 0,
                revision: 1,
            },
        )
        .await?;
        Self::ensure_ledger_account_in_conn(
            &mut *conn,
            &LedgerAccount {
                tenant: tenant.to_string(),
                id: ar_acct.clone(),
                agreement_id: Some(agr_id.to_string()),
                holder_ref: "counterparty".to_string(),
                account_kind: "receivable".to_string(),
                unit: cur_unit.to_string(),
                balance_minor: 0,
                revision: 1,
            },
        )
        .await?;

        let is_reversal =
            event_type == "payment.refunded" || event_type == "charge.dispute.created";
        let (debit_acct, credit_acct) = if is_reversal {
            (rev_acct, ar_acct)
        } else {
            (ar_acct, rev_acct)
        };
        let ltx_id = format!("tx-psp-{event_id}");
        let ltx = LedgerTransaction {
            tenant: tenant.to_string(),
            id: ltx_id.clone(),
            agreement_id: Some(agr_id.to_string()),
            idempotency_key: format!("ledger:psp:{event_id}"),
            description: format!("PSP webhook event {event_type} ({event_id})"),
            reversals_tx_id: None,
            entries: vec![
                crate::ledger::LedgerEntry {
                    id: format!("le-{event_id}-d"),
                    account_id: debit_acct,
                    unit: cur_unit.to_string(),
                    side: crate::ledger::EntrySide::Debit,
                    amount_minor: amt,
                },
                crate::ledger::LedgerEntry {
                    id: format!("le-{event_id}-c"),
                    account_id: credit_acct,
                    unit: cur_unit.to_string(),
                    side: crate::ledger::EntrySide::Credit,
                    amount_minor: amt,
                },
            ],
        };
        Self::post_ledger_in_conn(&mut *conn, &ltx).await?;
        Ok(ltx_id)
    }

    /// Atom 6+7 (ex-P09): Deduplicated PSP webhook settlement / refund / dispute ingestion.
    #[allow(clippy::too_many_arguments)]
    pub async fn apply_psp_webhook_event(
        &self,
        tenant: &str,
        event_id: &str,
        effect_id: Option<&str>,
        agreement_id: Option<&str>,
        event_type: &str,
        external_ref: Option<&str>,
        amount_minor: Option<i64>,
        unit: Option<&str>,
    ) -> Result<serde_json::Value, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let wh_idem = format!("psp:webhook:{event_id}");
        let wh_id = format!("wh-{event_id}");
        let wh_payload = serde_json::json!({
            "eventId": event_id,
            "eventType": event_type,
            "effectId": effect_id,
            "agreementId": agreement_id,
            "externalRef": external_ref,
            "amountMinor": amount_minor,
            "unit": unit,
        });
        let inserted = sqlx::query_scalar!(
            r#"
            INSERT INTO public.kernel_outbox_effects (
                tenant, id, agreement_id, obligation_id, adapter_id,
                action, payload, idempotency_key, state, external_ref, attempts
            )
            VALUES ($1, $2, $3, NULL, 'effect.psp', $4, $5, $6, 'confirmed', $7, 1)
            ON CONFLICT (tenant, idempotency_key) DO NOTHING
            RETURNING id AS "id!"
            "#,
            tenant,
            wh_id,
            agreement_id,
            event_type,
            wh_payload,
            wh_idem,
            external_ref
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("insert psp webhook marker failed: {e}")))?;

        if inserted.is_none() {
            tx.commit().await.map_err(|e| {
                KernelError::internal(format!("commit dup psp webhook failed: {e}"))
            })?;
            return Ok(serde_json::json!({
                "duplicate": true,
                "applied": false,
                "eventId": event_id,
                "eventType": event_type,
            }));
        }

        if let Some(eid) = effect_id {
            let target_state = if event_type.contains("fail") {
                "failed"
            } else {
                "confirmed"
            };
            sqlx::query!(
                r#"
                UPDATE public.kernel_outbox_effects
                SET state = $3,
                    external_ref = COALESCE($4, external_ref),
                    updated_at = now()
                WHERE tenant = $1 AND id = $2
                "#,
                tenant,
                eid,
                target_state,
                external_ref
            )
            .execute(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("update psp outbox effect failed: {e}")))?;
        }

        let mut ledger_tx_id: Option<String> = None;
        if let (Some(agr_id), Some(amt)) = (agreement_id, amount_minor)
            && amt > 0
            && (event_type == "payment.refunded"
                || event_type == "charge.dispute.created"
                || event_type == "payment.captured")
        {
            let ltx_id = Self::post_psp_webhook_ledger(
                &mut tx,
                tenant,
                event_id,
                agr_id,
                event_type,
                amt,
                unit.unwrap_or("EUR"),
            )
            .await?;
            ledger_tx_id = Some(ltx_id);
        }

        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit psp webhook tx failed: {e}")))?;
        Ok(serde_json::json!({
            "duplicate": false,
            "applied": true,
            "eventId": event_id,
            "eventType": event_type,
            "ledgerTransactionId": ledger_tx_id,
        }))
    }
}

fn parse_allocation_state(raw: &str) -> Result<AllocationState, KernelError> {
    match raw {
        "held" => Ok(AllocationState::Held),
        "committed" => Ok(AllocationState::Committed),
        "released" => Ok(AllocationState::Released),
        other => Err(KernelError::internal(format!(
            "unknown allocation state '{other}'"
        ))),
    }
}

fn parse_obligation_state(raw: &str) -> Result<ObligationState, KernelError> {
    match raw {
        "pending" => Ok(ObligationState::Pending),
        "ready" => Ok(ObligationState::Ready),
        "satisfied" => Ok(ObligationState::Satisfied),
        "cancelled" => Ok(ObligationState::Cancelled),
        other => Err(KernelError::internal(format!(
            "unknown obligation state '{other}'"
        ))),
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
        other => Err(KernelError::internal(format!(
            "unknown effect state '{other}'"
        ))),
    }
}
