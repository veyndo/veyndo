//! Which party a kernel principal stands for and what it holds: the reads that decide ownership.
use super::PgKernelStore;
use super::history::{SHOP_WORKER, record};
use super::limits;
use crate::principal::Principal;
use crate::references::reference;
use crate::replay::EntityKind as Kind;
use crate::traits::KernelError;
use sqlx::PgConnection;
use std::collections::BTreeSet;

impl PgKernelStore {
    /// The kernel principal of an account: the one whose `party_ref` is the account ID; checkout names it `principal:<account ID>`.
    pub async fn principal_of_party(
        &self,
        tenant: &str,
        party: &str,
    ) -> Result<Option<String>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let row = sqlx::query!(
            r#"SELECT id AS "id!", party_ref AS "party_ref!" FROM public.kernel_principals
               WHERE tenant = $1 AND (party_ref = $2 OR id = 'principal:' || $2::text)
               ORDER BY party_ref = $2 DESC LIMIT 1"#,
            tenant,
            party
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("query principal of party failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit principal read failed: {e}")))?;
        match row {
            Some(row) if row.party_ref != party => Err(KernelError::unauthorized(
                "this account's principal is assigned to another party",
            )),
            row => Ok(row.map(|row| row.id)),
        }
    }

    /// The principal a party trades as: the one the shop gave it, in the state the shop gave it, else a new
    /// active `principal:<party>`. Trading never changes whether a principal is active.
    pub async fn party_principal_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        party: &str,
        display_kind: &str,
    ) -> Result<Principal, KernelError> {
        if let Some(known) = Self::trading_principal(&mut *conn, tenant, party).await? {
            return Ok(known);
        }
        let new = Principal {
            tenant: tenant.into(),
            id: format!("principal:{party}"),
            party_ref: party.into(),
            display_kind: display_kind.into(),
            active: true,
            revision: 1,
        };
        if Self::add_principal(&mut *conn, &new).await? {
            return Ok(new);
        }
        // Someone else named this party meanwhile; what they decided about it stands.
        Self::trading_principal(conn, tenant, party)
            .await?
            .ok_or_else(|| KernelError::conflict("the principal of this party is being changed"))
    }

    /// The principal a party already has, held until the caller's transaction ends.
    async fn trading_principal(
        conn: &mut PgConnection,
        tenant: &str,
        party: &str,
    ) -> Result<Option<Principal>, KernelError> {
        let Some(known) = sqlx::query!(
            r#"SELECT id AS "id!", party_ref AS "party_ref!", display_kind AS "display_kind!",
                      active AS "active!", revision AS "revision!"
               FROM public.kernel_principals
               WHERE tenant = $1 AND (party_ref = $2 OR id = 'principal:' || $2::text)
               ORDER BY party_ref = $2 DESC LIMIT 1 FOR SHARE"#,
            tenant,
            party
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("query trading principal failed: {e}")))?
        else {
            return Ok(None);
        };
        let principal = Principal {
            tenant: tenant.into(),
            id: known.id,
            party_ref: party.into(),
            display_kind: known.display_kind,
            active: known.active,
            revision: known.revision,
        };
        if known.party_ref == party {
            return Ok(Some(principal));
        }
        // `principal:<party>` belongs to this party alone, whatever it was registered for before.
        Self::upsert_principal_in_conn(conn, &principal)
            .await
            .map(Some)
    }

    /// Adds a principal; `false` when its ID or its party already has one, which stays as it is.
    pub(super) async fn add_principal(
        conn: &mut PgConnection,
        principal: &Principal,
    ) -> Result<bool, KernelError> {
        Self::admit_principal(principal)?;
        let added = sqlx::query!(
            r#"INSERT INTO public.kernel_principals (tenant, id, party_ref, display_kind, active, revision)
               VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT DO NOTHING"#,
            principal.tenant,
            principal.id,
            principal.party_ref,
            principal.display_kind,
            principal.active,
            principal.revision
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("add principal failed: {e}")))?
        .rows_affected()
            == 1;
        if added {
            record(
                conn,
                &principal.tenant,
                Kind::Principal,
                std::slice::from_ref(&principal.id),
                "principal.saved",
            )
            .await?;
        }
        Ok(added)
    }

    /// Admits a principal by its names: references without a person in them, and none of a limit whose owner keeps it.
    pub(super) fn admit_principal(principal: &Principal) -> Result<(), KernelError> {
        reference("principalId", &principal.id)?;
        if principal.id == SHOP_WORKER {
            return Err(KernelError::validation(format!(
                "principalId '{SHOP_WORKER}' names the shop itself in the history"
            )));
        }
        for name in [&principal.id, &principal.party_ref] {
            limits::kept_by_no_owner(name)?;
        }
        reference("partyRef", &principal.party_ref)?;
        reference("displayKind", &principal.display_kind)
    }

    /// The party a principal stands for.
    pub async fn principal_party(
        &self,
        tenant: &str,
        principal_id: &str,
    ) -> Result<Option<String>, KernelError> {
        Ok(self
            .principal(tenant, principal_id)
            .await?
            .map(|principal| principal.party_ref))
    }

    /// A principal by its id, as the shop registered it.
    pub async fn principal(
        &self,
        tenant: &str,
        principal_id: &str,
    ) -> Result<Option<Principal>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let principal = sqlx::query_as!(
            Principal,
            r#"SELECT tenant AS "tenant!", id AS "id!", party_ref AS "party_ref!", display_kind AS "display_kind!",
                      active AS "active!", revision AS "revision!"
               FROM public.kernel_principals WHERE tenant = $1 AND id = $2"#,
            tenant,
            principal_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("query principal failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit principal read failed: {e}")))?;
        Ok(principal)
    }

    /// How many windows and units a principal holds without an agreement, beside the one this request may have made before.
    /// The count stands until the transaction ends: the next request of the same principal waits for it.
    pub(super) async fn lock_open_holds(
        conn: &mut PgConnection,
        tenant: &str,
        principal_id: &str,
        idempotency_key: &str,
    ) -> Result<(i64, i64), KernelError> {
        sqlx::query!(
            "SELECT pg_advisory_xact_lock(hashtextextended($1, 7742))",
            serde_json::json!([tenant, principal_id]).to_string()
        )
        .execute(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("lock hold count failed: {e}")))?;
        let held = sqlx::query!(
            r#"SELECT count(*) AS "windows!", COALESCE(sum(quantity), 0)::bigint AS "units!"
               FROM public.kernel_allocations
               WHERE tenant = $1 AND holder_principal_id = $2 AND state = 'held' AND agreement_id IS NULL
                 AND (expires_at IS NULL OR expires_at > (SELECT public.economic_now())) AND idempotency_key <> $3"#,
            tenant,
            principal_id,
            idempotency_key
        )
        .fetch_one(conn)
        .await
        .map_err(|e| KernelError::internal(format!("count open holds failed: {e}")))?;
        Ok((held.windows, held.units))
    }

    /// Whether every one of these allocations exists and is held by the principal.
    pub(crate) async fn holds_allocations(
        &self,
        tenant: &str,
        principal_id: &str,
        allocation_ids: &BTreeSet<String>,
    ) -> Result<bool, KernelError> {
        if allocation_ids.is_empty() {
            return Ok(true);
        }
        let wanted: Vec<String> = allocation_ids.iter().cloned().collect();
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let held = sqlx::query_scalar!(
            r#"SELECT count(*) AS "held!" FROM public.kernel_allocations
               WHERE tenant = $1 AND holder_principal_id = $2 AND id = ANY($3)"#,
            tenant,
            principal_id,
            &wanted
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("query allocation holder failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit allocation read failed: {e}")))?;
        Ok(usize::try_from(held).is_ok_and(|held| held == wanted.len()))
    }
}
