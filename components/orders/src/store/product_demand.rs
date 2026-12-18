//! Product-level sales quantities for demand forecasts and listing projections without customer data.
use veyndo_core::Result;

/// Units of one product sold in placed, unpaid-or-paid, not cancelled orders of the window.
pub struct Demand {
    pub product_id: String,
    pub units: i64,
    pub orders: i64,
}

/// Units and orders per given product over the last `days` days; products without sales are absent.
pub async fn trailing(
    c: &mut sqlx::PgConnection,
    t: &str,
    ids: &[String],
    days: i32,
) -> Result<Vec<Demand>> {
    Ok(
        sqlx::query_file_as!(Demand, "src/store/product_demand.sql", t, ids, days)
            .fetch_all(&mut *c)
            .await?,
    )
}

/// Aggregate quantities claimed in the projection transaction. A rollback restores the log rows.
pub struct ProductSales {
    pub tenant: String,
    pub product_id: String,
    pub units: i64,
}

/// Claim a bounded batch once. Multiple workers update the projection in the same key order.
pub async fn claim_sales(conn: &mut sqlx::PgConnection, limit: i64) -> Result<Vec<ProductSales>> {
    Ok(sqlx::query_as!(ProductSales,
        r#"WITH taken AS (
            DELETE FROM order_product_sales
            WHERE id IN (SELECT id FROM order_product_sales ORDER BY id FOR UPDATE SKIP LOCKED LIMIT $1)
            RETURNING tenant, product_id, units
        )
        SELECT tenant AS "tenant!", product_id AS "product_id!", sum(units)::bigint AS "units!"
        FROM taken GROUP BY tenant, product_id ORDER BY tenant, product_id"#, limit.clamp(1, 5000))
        .fetch_all(conn).await?)
}
