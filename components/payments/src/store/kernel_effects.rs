//! Kernel effects that became a command of the payment ledger: which of them wait although their payment job has ended.
use sqlx::{Executor, Postgres};
use veyndo_core::Result;

/// The request key of an effect's payment job starts with this; the hash of the effect's own key follows.
pub const KEY: &str = "kernel-effect:";

/// What an effect says when its payment succeeded and the provider named no reference. A person looks at it.
pub const NO_REFERENCE: &str = "The payment succeeded without a provider reference";

/// The effect waiting longest whose payment job has ended, or that has no job five minutes after it was handed over.
pub async fn ended<'e>(
    db: impl Executor<'e, Database = Postgres>,
    adapter: &str,
    shop: Option<&str>,
) -> Result<Option<(String, String)>> {
    Ok(sqlx::query!(
        r#"SELECT e.tenant,e.id FROM kernel_outbox_effects e LEFT JOIN payment_jobs j ON j.tenant=e.tenant
           AND j.id=encode(sha256(convert_to(e.tenant||':'||$2||encode(sha256(convert_to(e.idempotency_key,'UTF8')),'hex'),'UTF8')),'hex')
           WHERE e.state IN ('dispatched','awaiting_reconciliation','unknown') AND e.adapter_id=$1
           AND (j.state IN ('succeeded','failed') OR j.id IS NULL AND e.updated_at<now()-interval '5 minutes')
           AND e.last_error IS DISTINCT FROM $3 AND public.veyndo_shop_open(e.tenant)
           AND CASE WHEN $4::text IS NULL THEN NOT keeps_own_time(e.tenant) ELSE e.tenant=$4 END
           ORDER BY e.updated_at LIMIT 1"#,
        adapter,
        KEY,
        NO_REFERENCE,
        shop
    )
    .fetch_optional(db)
    .await?
    .map(|row| (row.tenant, row.id)))
}
