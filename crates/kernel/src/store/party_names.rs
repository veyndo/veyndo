//! Agreements of earlier releases that name their buyer in words: finds them page by page and puts the reference of the buyer in place of the words, in the rows and in their history alike.
use super::PgKernelStore;
use crate::traits::KernelError;
use serde_json::json;
use sqlx::PgConnection;

/// The buyer one agreement names.
#[derive(Clone, Debug)]
pub struct NamedParty {
    pub tenant: String,
    pub agreement: String,
    pub idempotency_key: String,
    pub principal: String,
    pub party_ref: String,
}

fn failed(what: &str) -> impl Fn(sqlx::Error) -> KernelError {
    let what = what.to_owned();
    move |e| KernelError::internal(format!("{what} failed: {e}"))
}

impl PgKernelStore {
    /// The next agreements after `after` (shop and ID) whose key starts with `key` and whose first party is neither a
    /// company, a cart nor an order. An account is referred to by its bare ID, so the caller tells it from words.
    pub async fn named_parties_in_conn(
        conn: &mut PgConnection,
        key: &str,
        after: (&str, &str),
        limit: i64,
    ) -> Result<Vec<NamedParty>, KernelError> {
        sqlx::query_as!(
            NamedParty,
            r#"SELECT a.tenant AS "tenant!", a.id AS "agreement!", a.idempotency_key AS "idempotency_key!",
                      p.id AS "principal!", p.party_ref AS "party_ref!"
               FROM public.kernel_agreements a
               JOIN public.kernel_principals p ON p.tenant = a.tenant AND p.id = a.parties->>0
               WHERE (a.tenant, a.id) > ($1, $2) AND starts_with(a.idempotency_key, $3)
                 AND p.party_ref !~ '^(company|cart|order):'
               ORDER BY a.tenant, a.id LIMIT $4"#,
            after.0,
            after.1,
            key,
            limit
        )
        .fetch_all(conn)
        .await
        .map_err(failed("query agreements that name their buyer"))
    }

    /// Puts `reference` in place of the party an agreement names: in its quote, its parties, its accounts and the
    /// history of these rows. The words themselves go with the last agreement that used them. Returns whether the
    /// agreement still named that party.
    pub async fn refer_to_party_in_conn(
        conn: &mut PgConnection,
        named: &NamedParty,
        reference: &str,
        display_kind: &str,
    ) -> Result<bool, KernelError> {
        let (tenant, agreement) = (named.tenant.as_str(), named.agreement.as_str());
        Self::lock_agreement_in_conn(&mut *conn, tenant, agreement).await?;
        let principal =
            Self::party_principal_in_conn(&mut *conn, tenant, reference, display_kind).await?;
        let party = json!({
            "namedPrincipal": named.principal, "named": named.party_ref,
            "principal": principal.id, "reference": reference,
        });
        let quote = sqlx::query_scalar!(
            r#"UPDATE public.kernel_agreements a
               SET parties = public.kernel_referred(jsonb_build_object('parties', a.parties), $3)->'parties'
               WHERE a.tenant = $1 AND a.id = $2 AND a.parties->0 = $3::jsonb->'namedPrincipal'
               RETURNING a.quote_id"#,
            tenant,
            agreement,
            party
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(failed("refer to the party of an agreement"))?;
        let Some(quote) = quote else {
            return Ok(false);
        };
        sqlx::query!(
            "UPDATE public.kernel_quotes SET principal_id = $3 WHERE tenant = $1 AND id = $2 AND principal_id = $4",
            tenant,
            quote,
            principal.id,
            named.principal
        )
        .execute(&mut *conn)
        .await
        .map_err(failed("refer to the party of a quote"))?;
        // The accounts that open the books exist before the agreement, so its entries lead to them.
        let accounts = sqlx::query_scalar!(
            r#"UPDATE public.kernel_ledger_accounts a SET holder_ref = $3
               WHERE a.tenant = $1 AND a.holder_ref = $4 AND (a.agreement_id = $2 OR a.id IN (
                 SELECT e.account_id FROM public.kernel_ledger_transactions t
                 JOIN public.kernel_ledger_entries e ON e.tenant = t.tenant AND e.transaction_id = t.id
                 WHERE t.tenant = $1 AND t.agreement_id = $2))
               RETURNING a.id"#,
            tenant,
            agreement,
            reference,
            named.party_ref
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(failed("refer to the holder of an account"))?;
        // The guard of the history admits this one replacement, and only while the transaction names it.
        Self::naming(&mut *conn, &party.to_string()).await?;
        sqlx::query!(
            r#"UPDATE public.kernel_state_events e SET payload = public.kernel_referred(e.payload, $4)
               WHERE e.tenant = $1 AND (e.entity_kind = 'quote' AND e.entity_id = $3
                 OR e.entity_kind = 'agreement' AND e.entity_id = $2
                 OR e.entity_kind = 'ledger_account' AND e.entity_id = ANY($5))
                 AND e.payload <> public.kernel_referred(e.payload, $4)"#,
            tenant,
            agreement,
            quote,
            party,
            &accounts
        )
        .execute(&mut *conn)
        .await
        .map_err(failed("refer to the party in the history"))?;
        Self::drop_unused_principal(&mut *conn, tenant, &named.principal).await?;
        Self::naming(conn, "").await?;
        Ok(true)
    }

    async fn naming(conn: &mut PgConnection, party: &str) -> Result<(), KernelError> {
        sqlx::query_scalar!("SELECT set_config('rac.kernel_party', $1, true)", party)
            .fetch_one(conn)
            .await
            .map(drop)
            .map_err(failed("name the party to replace"))
    }

    /// Removes a principal no row refers to, with its history. Whoever is just trading as it holds the row; what they
    /// wrote is seen once the lock is there.
    async fn drop_unused_principal(
        conn: &mut PgConnection,
        tenant: &str,
        principal: &str,
    ) -> Result<(), KernelError> {
        sqlx::query_scalar!(
            "SELECT id FROM public.kernel_principals WHERE tenant = $1 AND id = $2 FOR UPDATE",
            tenant,
            principal
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(failed("lock an unused principal"))?;
        let dropped = sqlx::query!(
            r#"DELETE FROM public.kernel_principals p WHERE p.tenant = $1 AND p.id = $2
                 AND NOT EXISTS (SELECT 1 FROM public.kernel_quotes q WHERE q.tenant = p.tenant AND q.principal_id = p.id)
                 AND NOT EXISTS (SELECT 1 FROM public.kernel_mandates m WHERE m.tenant = p.tenant AND m.principal_id = p.id)
                 AND NOT EXISTS (SELECT 1 FROM public.kernel_allocations h WHERE h.tenant = p.tenant AND h.holder_principal_id = p.id)
                 AND NOT EXISTS (SELECT 1 FROM public.kernel_amendments c WHERE c.tenant = p.tenant AND c.proposer_principal_id = p.id)
                 AND NOT EXISTS (SELECT 1 FROM public.kernel_attestations t WHERE t.tenant = p.tenant AND t.attester_principal_id = p.id)"#,
            tenant,
            principal
        )
        .execute(&mut *conn)
        .await
        .map_err(failed("drop an unused principal"))?
        .rows_affected();
        if dropped == 1 {
            sqlx::query!(
                "DELETE FROM public.kernel_state_events WHERE tenant = $1 AND entity_kind = 'principal' AND entity_id = $2",
                tenant,
                principal
            )
            .execute(conn)
            .await
            .map_err(failed("drop the history of an unused principal"))?;
        }
        Ok(())
    }
}
