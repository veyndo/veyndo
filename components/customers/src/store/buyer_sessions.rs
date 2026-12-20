//! The buyer a checkout grant stands for: an active customer of a live, active shop with a current session. Checked at compile time.
use veyndo_core::Result;
use veyndo_runtime::scoped_pool::ScopedPool;

/// The customer of a current session (by token digest) of an active live shop.
pub async fn live_buyer(db: &ScopedPool, tenant: &str, digest: &str) -> Result<Option<String>> {
    let mut tx = db.begin_read_snapshot().await?;
    if !veyndo_core::store::tenants::is_active_live(&mut *tx, tenant).await? {
        return Ok(None);
    }
    Ok(sqlx::query_scalar!(
        "SELECT c.id FROM customer_sessions s JOIN customers c ON c.tenant=s.tenant AND c.email=s.email WHERE s.tenant=$1 AND s.digest=$2 AND s.expires_at>now() AND c.active",
        tenant,
        digest
    )
    .fetch_optional(&mut *tx)
    .await?)
}
