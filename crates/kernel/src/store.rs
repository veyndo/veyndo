//! Ring-0 PostgreSQL 7-atom store enforcing tenant RLS, pool locking, conservation triggers, and outbox isolation.
use crate::allocation::{Allocation, AllocationState, ResourcePool, ResourceRef, TimeWindow};
use crate::binding::{Agreement, Amendment, ModelLock, OfferVersion, Quote};
use crate::effects::{EffectOutcome, EffectState, MeterReading, OutboxEffect};
use crate::ledger::{LedgerAccount, LedgerTransaction};
use crate::obligation_dag::{ObligationDag, ObligationEdge, ObligationNode, ObligationState};
use crate::principal::{Mandate, Principal};
use crate::terms::StatedTerms;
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

mod amendments;
mod attestations;
mod history;
mod ledger_posting;
mod metering;
mod parties;
mod replay;
mod terms;
use crate::replay::EntityKind as Kind;
pub use attestations::AttestationReceipt;
use history::record;
pub use ledger_posting::LedgerReceipt;
pub use metering::{PeriodClose, PeriodCloseReceipt, PeriodSide, RuleLookup};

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

/// The standalone kernel's own migrations in order: id, script and the statement that records it as applied.
const KERNEL_MIGRATIONS: [(&str, &str, &str); 3] = [
    (
        "0001-kernel-atoms",
        include_str!("../../../migrations/kernel/0001-kernel-atoms.sql"),
        "INSERT INTO public.kernel_migrations (id, checksum) VALUES ('0001-kernel-atoms', 'kernel-atoms-0001') ON CONFLICT (id) DO NOTHING",
    ),
    (
        "0002-kernel-state-events",
        include_str!("../../../migrations/kernel/0002-kernel-state-events.sql"),
        "INSERT INTO public.kernel_migrations (id, checksum) VALUES ('0002-kernel-state-events', 'kernel-state-events-0002') ON CONFLICT (id) DO NOTHING",
    ),
    (
        "0003-kernel-agreement-terms",
        include_str!("../../../migrations/kernel/0003-kernel-agreement-terms.sql"),
        "INSERT INTO public.kernel_migrations (id, checksum) VALUES ('0003-kernel-agreement-terms', 'kernel-agreement-terms-0003') ON CONFLICT (id) DO NOTHING",
    ),
];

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

    /// Apply the standalone kernel migrations in order, each once, under an advisory transaction lock.
    pub async fn apply_kernel_migrations(&self) -> Result<(), KernelError> {
        let mut tx =
            self.pool().begin().await.map_err(|e| {
                KernelError::internal(format!("begin kernel migration tx failed: {e}"))
            })?;
        // Forced row security also binds the table owner, so the setup transaction runs in system scope.
        sqlx::raw_sql(
            "SELECT pg_advisory_xact_lock(7000001); SELECT set_config('rac.system', 'on', true)",
        )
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
        let applied: BTreeSet<String> = if has_migrations {
            sqlx::raw_sql("SELECT id FROM public.kernel_migrations")
                .fetch_all(&mut *tx)
                .await
                .and_then(|rows| rows.iter().map(|row| row.try_get(0)).collect())
                .map_err(|e| {
                    KernelError::internal(format!("read applied kernel migrations failed: {e}"))
                })?
        } else {
            BTreeSet::new()
        };

        for (id, script, record_applied) in KERNEL_MIGRATIONS {
            if applied.contains(id) {
                continue;
            }
            for statement in [script, record_applied] {
                sqlx::raw_sql(statement)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| {
                        KernelError::internal(format!("kernel migration {id} failed: {e}"))
                    })?;
            }
        }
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
            WHERE (public.kernel_principals.party_ref, public.kernel_principals.display_kind, public.kernel_principals.active)
                  IS DISTINCT FROM (EXCLUDED.party_ref, EXCLUDED.display_kind, EXCLUDED.active)
            RETURNING revision AS "revision!"
            "#,
            principal.tenant,
            principal.id,
            principal.party_ref,
            principal.display_kind,
            principal.active,
            principal.revision.max(1)
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("upsert principal failed: {e}")))?;
        let rev = match rev {
            Some(rev) => {
                record(
                    conn,
                    &principal.tenant,
                    Kind::Principal,
                    std::slice::from_ref(&principal.id),
                    "principal.saved",
                )
                .await?;
                rev
            }
            // The same principal again changes nothing and leaves no event.
            None => sqlx::query_scalar!(
                r#"SELECT revision AS "revision!" FROM public.kernel_principals WHERE tenant = $1 AND id = $2"#,
                principal.tenant,
                principal.id
            )
            .fetch_one(conn)
            .await
            .map_err(|e| KernelError::internal(format!("read principal revision failed: {e}")))?,
        };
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
        record(
            &mut tx,
            &mandate.tenant,
            Kind::Mandate,
            std::slice::from_ref(&mandate.id),
            "mandate.saved",
        )
        .await?;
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
        record(
            &mut tx,
            tenant,
            Kind::Mandate,
            &[mandate_id.to_string()],
            "mandate.approved",
        )
        .await?;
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
        record(
            &mut tx,
            tenant,
            Kind::Mandate,
            &[mandate_id.to_string()],
            "mandate.revoked",
        )
        .await?;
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
        let saved = sqlx::query!(
            r#"
            INSERT INTO public.kernel_resource_pools (tenant, id, owner, kind, resource_id, capacity, unit)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (tenant, id) DO UPDATE SET
                capacity = EXCLUDED.capacity,
                unit = EXCLUDED.unit,
                revision = public.kernel_resource_pools.revision + 1
            WHERE (public.kernel_resource_pools.capacity, public.kernel_resource_pools.unit)
                  IS DISTINCT FROM (EXCLUDED.capacity, EXCLUDED.unit)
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
        if saved.rows_affected() == 0 {
            return Ok(());
        }
        record(
            conn,
            &pool.tenant,
            Kind::ResourcePool,
            std::slice::from_ref(&pool.id),
            "pool.saved",
        )
        .await
    }

    /// Atom 2: Create a pool that does not exist yet, and hold its lock for the rest of the transaction.
    pub async fn ensure_resource_pool_in_conn(
        conn: &mut PgConnection,
        pool: &ResourcePool,
    ) -> Result<(), KernelError> {
        pool.resource.validate()?;
        let created = sqlx::query_scalar!(
            r#"
            INSERT INTO public.kernel_resource_pools (tenant, id, owner, kind, resource_id, capacity, unit)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (tenant, id) DO NOTHING
            RETURNING id AS "id!"
            "#,
            pool.tenant,
            pool.id,
            pool.resource.owner,
            pool.resource.kind,
            pool.resource.id,
            pool.capacity,
            pool.unit
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("create resource pool failed: {e}")))?;
        record(
            &mut *conn,
            &pool.tenant,
            Kind::ResourcePool,
            &created,
            "pool.saved",
        )
        .await?;
        sqlx::query!(
            "SELECT revision FROM public.kernel_resource_pools WHERE tenant = $1 AND id = $2 FOR UPDATE",
            pool.tenant,
            pool.id
        )
        .fetch_one(conn)
        .await
        .map_err(|e| KernelError::internal(format!("lock pool failed: {e}")))?;
        Ok(())
    }

    /// Atom 2: Those of the given ids that no allocation of the tenant has.
    pub async fn unknown_allocations_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        ids: &[String],
    ) -> Result<Vec<String>, KernelError> {
        sqlx::query_scalar!(
            r#"
            SELECT wanted.id AS "id!"
            FROM unnest($2::text[]) WITH ORDINALITY AS wanted(id, position)
            WHERE NOT EXISTS (
                SELECT 1 FROM public.kernel_allocations a WHERE a.tenant = $1 AND a.id = wanted.id
            )
            ORDER BY wanted.position
            "#,
            tenant,
            ids
        )
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("find unknown allocations failed: {e}")))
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

    /// Quantity in use at the busiest instant of the window; bookings that never overlap each other do not add up.
    /// Without a window the pool counts every active allocation.
    async fn active_pool_utilization(
        conn: &mut PgConnection,
        tenant: &str,
        pool_id: &str,
        slot: Option<TimeWindow>,
    ) -> Result<i64, KernelError> {
        sqlx::query_scalar!(
            r#"
            WITH active AS (
                SELECT greatest(COALESCE(EXTRACT(EPOCH FROM slot_start)::bigint, $3::bigint), $3::bigint) AS begins,
                       COALESCE(EXTRACT(EPOCH FROM slot_end)::bigint, $4::bigint) AS ends,
                       quantity
                FROM public.kernel_allocations
                WHERE tenant = $1
                  AND pool_id = $2
                  AND (state = 'committed' OR (state = 'held' AND (expires_at IS NULL OR expires_at > now())))
                  AND ($3::bigint IS NULL OR slot_start IS NULL OR slot_end IS NULL
                       OR (slot_start < to_timestamp(($4::bigint)::double precision)
                           AND slot_end > to_timestamp(($3::bigint)::double precision)))
            ), changes AS (
                SELECT begins AS point, quantity AS delta FROM active WHERE $3::bigint IS NOT NULL
                UNION ALL SELECT ends, -quantity FROM active WHERE $3::bigint IS NOT NULL
            ), occupancy AS (
                SELECT SUM(delta) OVER (ORDER BY point RANGE UNBOUNDED PRECEDING) AS used FROM changes
            )
            SELECT CASE WHEN $3::bigint IS NULL
                        THEN (SELECT COALESCE(SUM(quantity), 0) FROM active)
                        ELSE (SELECT COALESCE(MAX(used), 0) FROM occupancy)
                   END::bigint AS "used!"
            "#,
            tenant,
            pool_id,
            slot.map(|w| w.start_epoch_secs),
            slot.map(|w| w.end_epoch_secs)
        )
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("utilization query failed: {e}")))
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
            if existing.pool_id != pool_id || existing.quantity != quantity || window != slot {
                return Err(KernelError::conflict(format!(
                    "allocation key '{idempotency_key}' already reserves another pool, window or quantity"
                )));
            }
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

        let (slot_start_secs, slot_end_secs) = match slot {
            Some(w) => (Some(w.start_epoch_secs), Some(w.end_epoch_secs)),
            None => (None, None),
        };

        let active_used = Self::active_pool_utilization(&mut *conn, tenant, pool_id, slot).await?;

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
        record(
            conn,
            tenant,
            Kind::Allocation,
            &[alloc_id.to_string()],
            "allocation.held",
        )
        .await?;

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
            WHERE tenant = $1 AND id = $2 AND state <> 'released'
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
            // Released before: report the stored booking without another revision.
            return Self::get_allocation_in_conn(conn, tenant, allocation_id).await;
        };
        record(
            conn,
            tenant,
            Kind::Allocation,
            &[allocation_id.to_string()],
            "allocation.released",
        )
        .await?;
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

    /// Atom 2: One allocation in its current state.
    pub async fn get_allocation_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        allocation_id: &str,
    ) -> Result<Option<Allocation>, KernelError> {
        let Some(row) = sqlx::query!(
            r#"
            SELECT pool_id AS "pool_id!", holder_principal_id AS "holder_principal_id!",
                   agreement_id, state AS "state!", quantity AS "quantity!",
                   EXTRACT(EPOCH FROM slot_start)::bigint AS slot_start_secs,
                   EXTRACT(EPOCH FROM slot_end)::bigint AS slot_end_secs,
                   idempotency_key AS "idempotency_key!",
                   EXTRACT(EPOCH FROM expires_at)::bigint AS expires_at_secs,
                   revision AS "revision!"
            FROM public.kernel_allocations
            WHERE tenant = $1 AND id = $2
            "#,
            tenant,
            allocation_id
        )
        .fetch_optional(conn)
        .await
        .map_err(|e| KernelError::internal(format!("read allocation failed: {e}")))?
        else {
            return Ok(None);
        };
        let window = match (row.slot_start_secs, row.slot_end_secs) {
            (Some(s), Some(e)) => Some(TimeWindow::new(s, e)?),
            _ => None,
        };
        Ok(Some(Allocation {
            tenant: tenant.to_string(),
            id: allocation_id.to_string(),
            pool_id: row.pool_id,
            holder_principal_id: row.holder_principal_id,
            agreement_id: row.agreement_id,
            state: parse_allocation_state(&row.state)?,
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
        // Of two calls at the same time one inserts; the other waits here and then compares what is stored.
        let registered = sqlx::query!(
            r#"
            INSERT INTO public.kernel_evaluator_registry (
                tenant, id, port_id, version, runtime_kind, artifact_digest, unit_schema, status, metadata
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, 'active', $8)
            ON CONFLICT DO NOTHING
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
        if registered.rows_affected() == 1 {
            record(
                &mut tx,
                tenant,
                Kind::Evaluator,
                std::slice::from_ref(&eval_id),
                "evaluator.registered",
            )
            .await?;
        } else {
            let digest = sqlx::query_scalar!(
                r#"
                SELECT artifact_digest AS "artifact_digest!"
                FROM public.kernel_evaluator_registry
                WHERE tenant = $1 AND port_id = $2 AND version = $3
                "#,
                tenant,
                port.port_id,
                port.version
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| KernelError::internal(format!("check evaluator failed: {e}")))?;
            if digest != port.digest {
                return Err(KernelError::conflict(format!(
                    "cannot mutate immutable evaluator '{eval_id}' digest"
                )));
            }
        }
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
        let retired = sqlx::query_scalar!(
            r#"
            UPDATE public.kernel_evaluator_registry
            SET status = 'retired', revision = revision + 1
            WHERE tenant = $1 AND port_id = $2 AND version = $3
            RETURNING id AS "id!"
            "#,
            tenant,
            port_id,
            version
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("retire evaluator failed: {e}")))?;
        record(
            &mut tx,
            tenant,
            Kind::Evaluator,
            &retired,
            "evaluator.retired",
        )
        .await?;
        tx.commit().await.map_err(|e| {
            KernelError::internal(format!("commit retire evaluator tx failed: {e}"))
        })?;
        Ok(())
    }

    /// Atom 3: Offer a retired evaluator for new quotes again; its version and digest stay what they were.
    pub async fn reactivate_evaluator(
        &self,
        tenant: &str,
        port_id: &str,
        version: &str,
    ) -> Result<(), KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let active = sqlx::query_scalar!(
            r#"
            UPDATE public.kernel_evaluator_registry
            SET status = 'active', revision = revision + 1
            WHERE tenant = $1 AND port_id = $2 AND version = $3 AND status = 'retired'
            RETURNING id AS "id!"
            "#,
            tenant,
            port_id,
            version
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("reactivate evaluator failed: {e}")))?;
        record(
            &mut tx,
            tenant,
            Kind::Evaluator,
            &active,
            "evaluator.reactivated",
        )
        .await?;
        tx.commit().await.map_err(|e| {
            KernelError::internal(format!("commit reactivate evaluator tx failed: {e}"))
        })?;
        Ok(())
    }

    /// Atom 3: The digest a tenant knows for one version of an evaluator, read on the caller's connection.
    pub async fn evaluator_digest_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        port_id: &str,
        version: &str,
    ) -> Result<Option<String>, KernelError> {
        sqlx::query_scalar!(
            r#"
            SELECT artifact_digest AS "artifact_digest!"
            FROM public.kernel_evaluator_registry
            WHERE tenant = $1 AND port_id = $2 AND version = $3
            "#,
            tenant,
            port_id,
            version
        )
        .fetch_optional(conn)
        .await
        .map_err(|e| KernelError::internal(format!("read evaluator digest failed: {e}")))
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

        let published = sqlx::query!(
            r#"
            INSERT INTO public.kernel_model_locks (
                tenant, id, model_id, version, digest, project_lock_digest, canonical_json, status
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, 'published')
            ON CONFLICT DO NOTHING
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
        if published.rows_affected() == 1 {
            record(
                conn,
                tenant,
                Kind::ModelLock,
                std::slice::from_ref(&lock.id),
                "model.published",
            )
            .await?;
        }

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
        .fetch_optional(conn)
        .await
        .map_err(|e| KernelError::internal(format!("verify published model lock failed: {e}")))?
        .ok_or_else(|| {
            KernelError::conflict(format!(
                "model lock id '{}' already belongs to another model or version",
                lock.id
            ))
        })?;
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
        let published = sqlx::query!(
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
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("insert offer failed: {e}")))?;
        if published.rows_affected() == 0 {
            return Ok(());
        }
        record(
            conn,
            &offer.tenant,
            Kind::Offer,
            std::slice::from_ref(&offer.id),
            "offer.published",
        )
        .await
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
        // A price rule belongs to its shop, so the private shop gets its own copy of the code its models pin.
        sqlx::query!(
            r#"
            INSERT INTO public.kernel_evaluator_registry (
                tenant, id, port_id, version, runtime_kind, artifact_digest, unit_schema, status, metadata
            )
            SELECT $2, id, port_id, version, runtime_kind, artifact_digest, unit_schema, status, metadata
            FROM public.kernel_evaluator_registry WHERE tenant = $1
            "#,
            tenant,
            stage
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("copy price rules failed: {e}")))?;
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

    /// The model an offer version is bound to, or nothing when the shop has no such offer.
    pub async fn offer_model_lock(
        &self,
        tenant: &str,
        offer_id: &str,
        offer_version: i32,
    ) -> Result<Option<ModelLock>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let lock_id = sqlx::query_scalar!(
            r#"
            SELECT model_lock_id AS "model_lock_id!" FROM public.kernel_offers
            WHERE tenant = $1 AND id = $2 AND offer_version = $3
            "#,
            tenant,
            offer_id,
            offer_version
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("lookup offer model failed: {e}")))?;
        let lock = match lock_id {
            Some(id) => Some(Self::get_model_lock_in_conn(&mut tx, tenant, &id).await?),
            None => None,
        };
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit offer model tx failed: {e}")))?;
        Ok(lock)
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
        mut input: ValuationInput,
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

        // A price that depends on time depends on the server's, never on a time someone sends.
        input.time_epoch_secs =
            sqlx::query_scalar!(r#"SELECT EXTRACT(EPOCH FROM now())::bigint AS "now!""#)
                .fetch_one(&mut *conn)
                .await
                .map_err(|e| KernelError::internal(format!("read server time failed: {e}")))?;
        let priced_at = input.time_epoch_secs;
        let tax_basis = port.tax_basis(&input);
        let valuation = port
            .evaluate(input)
            .map_err(|e| KernelError::validation(format!("valuation failed: {e}")))?;
        let mut val_json = serde_json::to_value(&valuation)
            .map_err(|e| KernelError::internal(format!("serialize valuation failed: {e}")))?;
        // The agreement takes its price rule and tax basis from here.
        if let Some(fields) = val_json.as_object_mut() {
            fields.insert("priceRule".into(), serde_json::json!(port_meta));
            fields.insert("taxBasis".into(), serde_json::json!(tax_basis));
            fields.insert("pricedAt".into(), serde_json::json!(priced_at));
        }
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
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("insert quote failed: {e}")))?;
        record(
            conn,
            tenant,
            Kind::Quote,
            &[quote_id.to_string()],
            "quote.created",
        )
        .await?;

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

    /// Atom 4: Hold an agreement key for the rest of the transaction, so that two calls that find no
    /// agreement under it do not both commit one.
    pub async fn lock_agreement_key_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        idempotency_key: &str,
    ) -> Result<(), KernelError> {
        sqlx::query!(
            "SELECT pg_advisory_xact_lock(hashtextextended($1, 7736))",
            serde_json::json!([tenant, idempotency_key]).to_string()
        )
        .execute(conn)
        .await
        .map_err(|e| KernelError::internal(format!("lock agreement key failed: {e}")))?;
        Ok(())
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
        due: &BTreeMap<String, i64>,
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
                    type_uri, payload, state, trigger_kind, due_at, revision
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10,
                        to_timestamp(($11::bigint)::double precision), 1)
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
                node.trigger_kind,
                due.get(&node.node_key).copied()
            )
            .execute(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("insert obligation node failed: {e}")))?;
            key_to_id.insert(node.node_key.clone(), ob_id);
        }
        let opened: Vec<String> = key_to_id.values().cloned().collect();
        record(
            &mut *conn,
            tenant,
            Kind::Obligation,
            &opened,
            "obligation.opened",
        )
        .await?;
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

    /// Atom 2+4: Commit held allocations to an agreement inside its transaction. One that is committed to it already stays as it is.
    pub async fn commit_allocations_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
        allocation_ids: &[String],
    ) -> Result<(), KernelError> {
        let mut sorted_allocs: Vec<String> = allocation_ids.to_vec();
        sorted_allocs.sort();
        sorted_allocs.dedup();
        let mut committed = Vec::new();
        for alloc_id in &sorted_allocs {
            let row = sqlx::query!(
                r#"
                SELECT state AS "state!", agreement_id,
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
            if row.state == "committed" && row.agreement_id.as_deref() == Some(agreement_id) {
                continue;
            }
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
            committed.push(alloc_id.clone());
        }
        record(
            conn,
            tenant,
            Kind::Allocation,
            &committed,
            "allocation.committed",
        )
        .await
    }

    /// Insert the effects that are new by idempotency key and record each of them once.
    async fn enqueue_effects(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: Option<&str>,
        effects: Vec<NewOutboxEffect>,
    ) -> Result<(), KernelError> {
        for eff in effects {
            let enqueued = sqlx::query_scalar!(
                r#"
                INSERT INTO public.kernel_outbox_effects (
                    tenant, id, agreement_id, obligation_id, adapter_id,
                    action, payload, idempotency_key, state, attempts
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'pending', 0)
                ON CONFLICT (tenant, idempotency_key) DO NOTHING
                RETURNING id AS "id!"
                "#,
                tenant,
                eff.id,
                agreement_id.or(eff.agreement_id.as_deref()),
                eff.obligation_id,
                eff.adapter_id,
                eff.action,
                eff.payload,
                eff.idempotency_key
            )
            .fetch_all(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("enqueue effect failed: {e}")))?;
            record(
                &mut *conn,
                tenant,
                Kind::Effect,
                &enqueued,
                "effect.enqueued",
            )
            .await?;
        }
        Ok(())
    }

    async fn consume_quote(
        conn: &mut PgConnection,
        tenant: &str,
        quote_id: &str,
    ) -> Result<(), KernelError> {
        sqlx::query!(
            "UPDATE public.kernel_quotes SET consumed = true WHERE tenant = $1 AND id = $2",
            tenant,
            quote_id
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("consume quote failed: {e}")))?;
        record(
            &mut *conn,
            tenant,
            Kind::Quote,
            &[quote_id.to_string()],
            "quote.consumed",
        )
        .await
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
        Self::commit_agreement_on_terms_in_conn(
            conn,
            tenant,
            quote_id,
            allocation_ids,
            parties,
            pinned_provider_digests,
            initial_ledger_tx,
            initial_effects,
            idempotency_key,
            StatedTerms::default(),
        )
        .await
    }

    /// Atom 4+5+6+7: Commit a Quote like [`Self::commit_agreement_in_conn`], with the terms the caller knows beyond model and quote.
    #[allow(clippy::too_many_arguments)]
    pub async fn commit_agreement_on_terms_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        quote_id: &str,
        allocation_ids: &[String],
        parties: Vec<String>,
        pinned_provider_digests: BTreeMap<String, String>,
        initial_ledger_tx: Option<LedgerTransaction>,
        initial_effects: Vec<NewOutboxEffect>,
        idempotency_key: &str,
        stated: StatedTerms,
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
        let (terms, due) =
            Self::terms_at_commit(&mut *conn, tenant, quote_id, &model_lock, stated).await?;
        let terms_json = serde_json::to_value(&terms)
            .map_err(|e| KernelError::internal(format!("serialize terms failed: {e}")))?;

        Self::consume_quote(&mut *conn, tenant, quote_id).await?;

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
                agreement_digest, parties, terms, state, idempotency_key, revision
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $14, 'active', $13, 1)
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
            idempotency_key,
            terms_json
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("insert agreement failed: {e}")))?;
        record(
            &mut *conn,
            tenant,
            Kind::Agreement,
            std::slice::from_ref(&agreement_id),
            "agreement.committed",
        )
        .await?;

        Self::persist_agreement_dag(&mut *conn, tenant, &agreement_id, &dag, &due).await?;
        Self::commit_allocations_in_conn(&mut *conn, tenant, &agreement_id, allocation_ids).await?;

        if let Some(mut ledger_tx) = initial_ledger_tx {
            ledger_tx.tenant = tenant.to_string();
            ledger_tx.agreement_id = Some(agreement_id.clone());
            Self::post_ledger_in_conn(&mut *conn, &ledger_tx).await?;
        }

        Self::enqueue_effects(&mut *conn, tenant, Some(&agreement_id), initial_effects).await?;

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
        Self::enqueue_effects(&mut tx, &effect.tenant, None, vec![effect.clone()]).await?;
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
            record(
                &mut tx,
                tenant,
                Kind::Effect,
                &[effect_id.to_string()],
                "effect.dispatched",
            )
            .await?;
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
        record(
            &mut tx,
            tenant,
            Kind::Effect,
            &[effect_id.to_string()],
            "effect.unknown",
        )
        .await?;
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
            record(
                &mut tx,
                tenant,
                Kind::Effect,
                &[effect_id.to_string()],
                "effect.settled",
            )
            .await?;
        }
        tx.commit().await.map_err(|e| {
            KernelError::internal(format!("commit apply effect outcome failed: {e}"))
        })?;
        self.get_outbox_effect(tenant, effect_id).await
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
        let attestations = Self::list_attestations_in_conn(&mut tx, tenant, &agreement.id).await?;
        let agreed = Self::agreed_terms_in_conn(&mut tx, tenant, &agreement.id).await?;
        tx.commit().await.map_err(|e| {
            KernelError::internal(format!("commit agreement projection failed: {e}"))
        })?;
        Ok(AgreementProjection {
            agreement,
            obligations,
            edges,
            ledger_accounts: all_accts,
            outbox_effects,
            attestations,
            agreed,
        })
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

    /// Atom 4: Load a single persisted Quote inside an active tenant connection.
    pub async fn get_quote_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        quote_id: &str,
    ) -> Result<Quote, KernelError> {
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
        .fetch_optional(conn)
        .await
        .map_err(|e| KernelError::internal(format!("get quote failed: {e}")))?
        .ok_or_else(|| KernelError::validation(format!("quote '{quote_id}' not found")))?;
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

    /// Atom 4: Load a single persisted Quote.
    pub async fn get_quote(&self, tenant: &str, quote_id: &str) -> Result<Quote, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let quote = Self::get_quote_in_conn(&mut tx, tenant, quote_id).await?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit get quote failed: {e}")))?;
        Ok(quote)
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

        record(
            &mut tx,
            tenant,
            Kind::Effect,
            std::slice::from_ref(&wh_id),
            "effect.enqueued",
        )
        .await?;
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
            record(
                &mut tx,
                tenant,
                Kind::Effect,
                &[eid.to_string()],
                "effect.settled",
            )
            .await?;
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
