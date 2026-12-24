//! All-checkout allocation ledger; release is idempotent and always uses persisted quantities, never edited order JSON.
use crate::domain::lines::InventoryLines;
use sqlx::PgConnection;
use veyndo_core::Result;

pub async fn allocate(
    tx: &mut PgConnection,
    tenant: &str,
    lines: &InventoryLines<'_>,
    order: &str,
) -> Result<()> {
    sqlx::query!(r#"INSERT INTO order_inventory_reservations(tenant,order_id,product_id,quantity) SELECT $1,$2,id,quantity FROM unnest($3::text[],$4::int[]) AS items(id,quantity)"#, tenant, order, lines.ids() as &[&str], lines.quantities())
        .execute(tx)
        .await?;
    Ok(())
}

pub async fn release(tx: &mut PgConnection, tenant: &str, order: &str) -> Result<()> {
    // Persisted quantities only; releasing twice yields no changes.
    let released = sqlx::query!(
        "UPDATE order_inventory_reservations SET released_at=economic_now() WHERE tenant=$1 AND order_id=$2 AND released_at IS NULL RETURNING product_id,quantity",
        tenant,
        order
    )
    .fetch_all(&mut *tx)
    .await?;
    if released.is_empty() {
        return Ok(());
    }
    let (ids, quantities): (Vec<String>, Vec<i32>) = released
        .into_iter()
        .map(|row| (row.product_id, row.quantity))
        .unzip();
    // Lock affected products in checkout's ID order.
    veyndo_catalog::store::stock::put_back(tx, tenant, order, &ids, &quantities).await
}

/// Frees the named pieces of an order's reservations, puts them back into stock and says how many that were of each
/// article. What the order holds of an article is the limit, and an article it holds nothing of is left alone.
pub async fn release_part(
    tx: &mut PgConnection,
    tenant: &str,
    order: &str,
    ids: &[String],
    quantities: &[i32],
) -> Result<Vec<(String, i32)>> {
    let freed = sqlx::query!(
        r#"WITH held AS (
             SELECT r.product_id,r.quantity,LEAST(r.quantity,f.quantity) AS part
             FROM order_inventory_reservations r JOIN unnest($3::text[],$4::int[]) AS f(product_id,quantity) ON f.product_id=r.product_id
             WHERE r.tenant=$1 AND r.order_id=$2 AND r.released_at IS NULL AND f.quantity>0
             ORDER BY r.product_id FOR UPDATE OF r)
           UPDATE order_inventory_reservations r
           SET quantity=CASE WHEN held.part<held.quantity THEN held.quantity-held.part ELSE r.quantity END,
               released_at=CASE WHEN held.part<held.quantity THEN NULL ELSE economic_now() END
           FROM held WHERE r.tenant=$1 AND r.order_id=$2 AND r.product_id=held.product_id
           RETURNING r.product_id,held.part AS "part!""#,
        tenant,
        order,
        ids,
        quantities
    )
    .fetch_all(&mut *tx)
    .await?;
    if freed.is_empty() {
        return Ok(Vec::new());
    }
    let (ids, parts): (Vec<String>, Vec<i32>) = freed
        .into_iter()
        .map(|row| (row.product_id, row.part))
        .unzip();
    veyndo_catalog::store::stock::put_back(tx, tenant, order, &ids, &parts).await?;
    Ok(ids.into_iter().zip(parts).collect())
}

/// Checkout already holds product locks in ID order; do not release/reacquire them here.
pub async fn consume(
    tx: &mut PgConnection,
    tenant: &str,
    lines: &InventoryLines<'_>,
    order: &str,
) -> Result<()> {
    veyndo_catalog::store::stock::take(tx, tenant, order, lines.ids(), lines.quantities()).await
}

/// What an order holds of a product and has not given back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reserved {
    pub order: String,
    pub product: String,
    pub quantity: i32,
}

/// What these orders took, by order and product: what they still hold, or what they gave back.
pub async fn of_orders(
    conn: &mut PgConnection,
    tenant: &str,
    orders: &[String],
    held: bool,
) -> Result<Vec<Reserved>> {
    Ok(sqlx::query_as!(
        Reserved,
        r#"SELECT order_id AS "order!",product_id AS "product!",quantity AS "quantity!" FROM order_inventory_reservations
           WHERE tenant=$1 AND order_id=ANY($2) AND (released_at IS NULL)=$3 ORDER BY order_id,product_id"#,
        tenant,
        orders,
        held
    )
    .fetch_all(conn)
    .await?)
}

/// A page of the orders that gave goods back, by ID.
pub async fn orders_with_returns(
    conn: &mut PgConnection,
    tenant: &str,
    after: &str,
    limit: i64,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT order_id FROM order_inventory_reservations
           WHERE tenant=$1 AND released_at IS NOT NULL AND order_id>$2 ORDER BY order_id LIMIT $3"#,
        tenant,
        after,
        limit
    )
    .fetch_all(conn)
    .await?)
}
