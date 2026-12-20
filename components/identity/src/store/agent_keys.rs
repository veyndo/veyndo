//! Integration-key admission of agents: whether a key may still act for the shop's live shop while agents are not stopped.
use veyndo_core::{Result, State};

/// Whether an integration key may still act for an agent: unexpired, on the shop's live shop, agents not stopped.
pub async fn key_permitted(a: &State, key: &str, tenant: &str) -> Result<bool> {
    let mut tx = a.db.begin_read_snapshot().await?;
    if !veyndo_core::store::tenants::agents_active_for_scope(&mut *tx, tenant).await? {
        return Ok(false);
    }
    let live = veyndo_core::store::environments::live_parent(&mut *tx, tenant)
        .await?
        .unwrap_or_else(|| tenant.to_owned());
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM integration_keys WHERE id=$1 AND tenant=$2 AND expires_at>now()) AS "permitted!""#,
        key,
        live
    )
    .fetch_one(&mut *tx)
    .await?)
}
