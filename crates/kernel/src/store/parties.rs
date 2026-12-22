//! Which party a kernel principal stands for and what it holds: the reads that decide ownership.
use super::PgKernelStore;
use crate::principal::Principal;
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
        let known = sqlx::query!(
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
        .map_err(|e| KernelError::internal(format!("query trading principal failed: {e}")))?;
        let principal = Principal {
            tenant: tenant.into(),
            id: known
                .as_ref()
                .map_or_else(|| format!("principal:{party}"), |row| row.id.clone()),
            party_ref: party.into(),
            display_kind: known
                .as_ref()
                .map_or(display_kind, |row| row.display_kind.as_str())
                .into(),
            active: known.as_ref().is_none_or(|row| row.active),
            revision: known.as_ref().map_or(1, |row| row.revision),
        };
        match known {
            Some(row) if row.party_ref == party => Ok(principal),
            // `principal:<party>` belongs to this party alone, whatever it was registered for before.
            _ => Self::upsert_principal_in_conn(conn, &principal).await,
        }
    }

    /// The party a principal stands for.
    pub async fn principal_party(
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
