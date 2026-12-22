//! Which party a kernel principal stands for and what it holds: the reads that decide ownership.
use super::{Kind, PgKernelStore, record};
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

    /// The principal a purchase is booked for. An account keeps the principal the shop gave it, with its state; otherwise the purchase names `principal:<buyer>`.
    pub async fn purchase_principal_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        buyer: &str,
        account: bool,
    ) -> Result<String, KernelError> {
        if account
            && let Some(known) = sqlx::query_scalar!(
                r#"SELECT id AS "id!" FROM public.kernel_principals WHERE tenant = $1 AND party_ref = $2"#,
                tenant,
                buyer
            )
            .fetch_optional(&mut *conn)
            .await
            .map_err(|e| KernelError::internal(format!("query purchase principal failed: {e}")))?
        {
            return Ok(known);
        }
        let id = format!("principal:{buyer}");
        let changed = sqlx::query_scalar!(
            r#"INSERT INTO public.kernel_principals (tenant, id, party_ref, display_kind, active, revision)
               VALUES ($1, $2, $3, 'customer', true, 1)
               ON CONFLICT (tenant, id) DO UPDATE SET
                   party_ref = EXCLUDED.party_ref,
                   revision = public.kernel_principals.revision + 1
               WHERE public.kernel_principals.party_ref IS DISTINCT FROM EXCLUDED.party_ref
               RETURNING id AS "id!""#,
            tenant,
            id,
            buyer
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| KernelError::internal(format!("upsert purchase principal failed: {e}")))?;
        if changed.is_some() {
            let saved = std::slice::from_ref(&id);
            record(conn, tenant, Kind::Principal, saved, "principal.saved").await?;
        }
        Ok(id)
    }

    /// The party a principal stands for.
    pub(crate) async fn principal_party(
        &self,
        tenant: &str,
        principal_id: &str,
    ) -> Result<Option<String>, KernelError> {
        let mut tx = self.begin_tenant_tx(tenant).await?;
        let party = sqlx::query_scalar!(
            r#"SELECT party_ref AS "party_ref!" FROM public.kernel_principals WHERE tenant = $1 AND id = $2"#,
            tenant,
            principal_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| KernelError::internal(format!("query party of principal failed: {e}")))?;
        tx.commit()
            .await
            .map_err(|e| KernelError::internal(format!("commit principal read failed: {e}")))?;
        Ok(party)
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
