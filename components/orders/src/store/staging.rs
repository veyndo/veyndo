//! Receipt settings, the order workflow and the published business models of a sandbox shop: copying and locked snapshot reads, inside the caller's transaction.
use serde_json::Value;
use veyndo_core::Result;

/// The order workflow document, locked.
pub async fn order_workflow(c: &mut sqlx::PgConnection, t: &str) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar!(
        "SELECT data FROM order_state_machines WHERE tenant=$1 FOR UPDATE",
        t
    )
    .fetch_optional(&mut *c)
    .await?)
}

/// Whether an active order is in a state outside the given workflow states.
pub async fn stranded_orders(
    c: &mut sqlx::PgConnection,
    t: &str,
    states: Vec<String>,
) -> Result<bool> {
    Ok(sqlx::query_scalar!(r#"SELECT EXISTS(SELECT 1 FROM orders WHERE tenant=$1 AND NOT(data->>'state'=ANY($2)) AND data->>'state' NOT IN ('expired','payment_review')) AS "exists!""#, t, &states).fetch_one(&mut *c).await?)
}

/// Copies receipt settings and the order workflow into the sandbox.
pub async fn copy_receipts_and_workflow(
    c: &mut sqlx::PgConnection,
    t: &str,
    id: &str,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO receipt_settings(tenant,data) SELECT $2,data FROM receipt_settings WHERE tenant=$1",
        t,
        id
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!("INSERT INTO order_state_machines(tenant,data) SELECT $2,data FROM order_state_machines WHERE tenant=$1", t, id).execute(&mut *c).await?;
    Ok(())
}

/// Copies the published business models into the sandbox, so that the models its copied settings activate resolve
/// and its designer shows the shop's own offers; agreements, entitlements and rentals stay with the live shop.
pub async fn copy_business_models(c: &mut sqlx::PgConnection, t: &str, id: &str) -> Result<()> {
    sqlx::query!("INSERT INTO business_model_definitions(tenant,model_id,version,compiled_digest,definition,created_at) SELECT $2,model_id,version,compiled_digest,definition,created_at FROM business_model_definitions WHERE tenant=$1", t, id).execute(&mut *c).await?;
    Ok(())
}

/// Copies company logos and company overrides into the sandbox.
pub async fn copy_company_logos_and_overrides(
    c: &mut sqlx::PgConnection,
    t: &str,
    id: &str,
) -> Result<()> {
    sqlx::query!("INSERT INTO company_logos(tenant,id,content,digest,mime,width,height) SELECT $2,id,content,digest,mime,width,height FROM company_logos WHERE tenant=$1", t, id).execute(&mut *c).await?;
    sqlx::query!("INSERT INTO company_overrides(tenant,channel_id,data) SELECT $2,channel_id,data FROM company_overrides WHERE tenant=$1", t, id).execute(&mut *c).await?;
    Ok(())
}

/// How many per-channel company master data rows channel `channel` has.
pub async fn company_override_count(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    channel: &str,
) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM company_overrides WHERE tenant=$1 AND channel_id=$2"#,
        tenant,
        channel
    )
    .fetch_one(conn)
    .await?)
}

/// Deletes up to `limit` queued product sales rows and aggregates `(tenant, product_id, units)`.
pub async fn take_product_sales(
    tx: &mut sqlx::PgConnection,
    limit: i64,
) -> Result<Vec<(String, String, i64)>> {
    let rows = sqlx::query!(
        r#"WITH taken AS (
               DELETE FROM order_product_sales
               WHERE id IN (SELECT id FROM order_product_sales ORDER BY id FOR UPDATE SKIP LOCKED LIMIT $1)
               RETURNING tenant,product_id,units
           )
           SELECT tenant,product_id,sum(units)::bigint AS "units!"
           FROM taken
           GROUP BY 1,2"#,
        limit
    )
    .fetch_all(&mut *tx)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.tenant, r.product_id, r.units))
        .collect())
}
