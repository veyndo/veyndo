//! Whether a shop writes economic records only on a kernel agreement, and the records that have none.
use sqlx::PgConnection;
use veyndo_core::Result;

/// A shop without a row is a new one and writes on agreements only.
pub async fn strict(conn: &mut PgConnection, tenant: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        "SELECT strict FROM commerce_write_authority WHERE tenant=$1",
        tenant
    )
    .fetch_optional(conn)
    .await?
    .unwrap_or(true))
}

/// The same for a write without an agreement: the answer stays true until its transaction ends, so a switch waits for it.
pub async fn hold(conn: &mut PgConnection, tenant: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        "SELECT strict FROM commerce_write_authority WHERE tenant=$1 FOR SHARE",
        tenant
    )
    .fetch_optional(conn)
    .await?
    .unwrap_or(true))
}

/// Give a new sandbox the rule its shop writes by.
pub async fn copy(conn: &mut PgConnection, tenant: &str, stage: &str) -> Result<()> {
    sqlx::query!(
        "INSERT INTO commerce_write_authority(tenant,strict)
         SELECT $2,strict FROM commerce_write_authority WHERE tenant=$1 ON CONFLICT(tenant) DO NOTHING",
        tenant,
        stage
    )
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn set(conn: &mut PgConnection, tenant: &str, strict: bool) -> Result<()> {
    sqlx::query!(
        "INSERT INTO commerce_write_authority(tenant,strict) VALUES($1,$2)
         ON CONFLICT(tenant) DO UPDATE SET strict=EXCLUDED.strict,changed_at=now()",
        tenant,
        strict
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// References of access rights that can still be used and have no agreement.
pub async fn entitlements_without_agreement(
    conn: &mut PgConnection,
    tenant: &str,
    limit: i64,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT e.order_id FROM order_entitlements e
           WHERE e.tenant=$1 AND e.state<>'revoked' AND NOT EXISTS(
             SELECT 1 FROM kernel_agreements k WHERE k.tenant=$1 AND (k.id=e.order_id OR k.idempotency_key IN (
               e.order_id, 'checkout:order:'||e.order_id, 'checkout:order:'||regexp_replace(e.order_id,'^agr_',''))))
           ORDER BY e.order_id LIMIT $2"#,
        tenant,
        limit
    )
    .fetch_all(conn)
    .await?)
}

/// References of rentals that are not closed and have no agreement.
pub async fn rentals_without_agreement(
    conn: &mut PgConnection,
    tenant: &str,
    limit: i64,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT r.order_id FROM order_rentals r
           WHERE r.tenant=$1 AND r.state<>'closed' AND NOT EXISTS(
             SELECT 1 FROM kernel_agreements k WHERE k.tenant=$1 AND (k.id=r.order_id OR k.idempotency_key IN (
               r.order_id, 'checkout:order:'||r.order_id, 'checkout:order:'||regexp_replace(r.order_id,'^agr_',''))))
           ORDER BY r.order_id LIMIT $2"#,
        tenant,
        limit
    )
    .fetch_all(conn)
    .await?)
}

/// Open agreements an earlier release stored without the kernel.
pub async fn agreements_without_kernel(
    conn: &mut PgConnection,
    tenant: &str,
    limit: i64,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT a.agreement_id FROM business_model_agreements a
           WHERE a.tenant=$1 AND a.status='open' AND NOT EXISTS(
             SELECT 1 FROM kernel_agreements k WHERE k.tenant=$1 AND (k.id=a.agreement_id OR k.idempotency_key IN (
               a.agreement_id, 'checkout:order:'||a.agreement_id, 'checkout:order:'||regexp_replace(a.agreement_id,'^agr_',''))))
           ORDER BY a.agreement_id LIMIT $2"#,
        tenant,
        limit
    )
    .fetch_all(conn)
    .await?)
}

/// Orders that still run and have no agreement.
pub async fn orders_without_agreement(
    conn: &mut PgConnection,
    tenant: &str,
    limit: i64,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT o.id FROM orders o
           WHERE o.tenant=$1 AND coalesce(o.data->>'state','') NOT IN ('completed','cancelled') AND NOT EXISTS(
             SELECT 1 FROM kernel_agreements k WHERE k.tenant=$1 AND k.idempotency_key='checkout:order:'||o.id)
           ORDER BY o.id LIMIT $2"#,
        tenant,
        limit
    )
    .fetch_all(conn)
    .await?)
}

/// A page of the orders that still run, by ID.
pub async fn running_orders(
    conn: &mut PgConnection,
    tenant: &str,
    after: &str,
    limit: i64,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT o.id FROM orders o
           WHERE o.tenant=$1 AND o.id>$2 AND coalesce(o.data->>'state','') NOT IN ('completed','cancelled')
           ORDER BY o.id LIMIT $3"#,
        tenant,
        after,
        limit
    )
    .fetch_all(conn)
    .await?)
}
