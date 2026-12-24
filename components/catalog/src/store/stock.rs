//! Every write of a stock quantity: orders that take and return goods, a merchant's count and test stock. The product row
//! comes first and the kernel's books follow on the same connection.
use crate::ports::{StockMove, stock_books};
use crate::store::exact::Exact;
use crate::store::products::ProductRow;
use sqlx::PgConnection;
use veyndo_core::Result;

/// Takes the quantities an order buys off the products; the caller already holds their locks in ID order.
pub async fn take(
    tx: &mut PgConnection,
    tenant: &str,
    order: &str,
    ids: &[&str],
    quantities: &[i32],
) -> Result<()> {
    let moves = sqlx::query_as!(StockMove, r#"UPDATE products p SET stock=p.stock-i.quantity,revision=p.revision+1 FROM unnest($2::text[],$3::int[]) AS i(id,quantity) WHERE p.tenant=$1 AND p.id=i.id RETURNING p.id AS "product!",i.quantity AS "quantity!",p.stock AS "left!""#, tenant, ids as &[&str], quantities)
        .fetch_all(&mut *tx)
        .await?;
    stock_books()?.taken(tx, tenant, order, &moves).await
}

/// Tells the books what a merchant's count or an app's instruction made the stock of a product.
pub(crate) async fn count(
    tx: &mut PgConnection,
    tenant: &str,
    product: &str,
    stock: i32,
) -> Result<()> {
    let counted = StockMove {
        product: product.into(),
        quantity: 0,
        left: stock,
    };
    stock_books()?.counted(tx, tenant, &[counted]).await
}

/// Locks the products in ID order and puts the quantities an order took back.
pub async fn put_back(
    tx: &mut PgConnection,
    tenant: &str,
    order: &str,
    ids: &[String],
    quantities: &[i32],
) -> Result<()> {
    let moves = sqlx::query_as!(StockMove, r#"WITH released AS (SELECT * FROM unnest($2::text[],$3::int[]) AS r(product_id,quantity)), locked AS MATERIALIZED (SELECT p.id FROM products p JOIN released r ON r.product_id=p.id WHERE p.tenant=$1 ORDER BY p.id FOR NO KEY UPDATE OF p) UPDATE products p SET stock=p.stock+r.quantity,revision=p.revision+1 FROM released r JOIN locked l ON l.id=r.product_id WHERE p.tenant=$1 AND p.id=r.product_id RETURNING p.id AS "product!",r.quantity AS "quantity!",p.stock AS "left!""#, tenant, ids, quantities)
        .fetch_all(&mut *tx)
        .await?;
    stock_books()?.returned(tx, tenant, order, &moves).await
}

/// Gives up to `batch` active, empty products without variants the quantity, in ID order.
pub async fn fill_empty(
    tx: &mut PgConnection,
    tenant: &str,
    quantity: i32,
    batch: i64,
) -> Result<Vec<ProductRow>> {
    let filled = sqlx::query_as!(ProductRow, r#"UPDATE products p SET stock=$2,revision=revision+1 WHERE tenant=$1 AND id IN (SELECT id FROM products e WHERE e.tenant=$1 AND e.active AND e.stock<=0 AND NOT EXISTS(SELECT 1 FROM products c WHERE c.tenant=e.tenant AND c.parent_id=e.id) ORDER BY e.id LIMIT $3 FOR NO KEY UPDATE) RETURNING id,name,category,description,price_decimal AS "price!: Exact",tax_rate_decimal AS "tax_rate!: Exact",stock,revision,list_price_decimal AS "list_price: Exact",regulation_price_decimal AS "regulation_price: Exact",reference_price,advanced_prices,min_purchase,purchase_steps,max_purchase,parent_id,options,media,properties,delivery_days,extra,product_number"#, tenant, quantity, batch)
        .fetch_all(&mut *tx)
        .await?;
    let counted: Vec<StockMove> = filled
        .iter()
        .map(|product| StockMove {
            product: product.id.clone(),
            quantity: 0,
            left: product.stock,
        })
        .collect();
    stock_books()?.counted(tx, tenant, &counted).await?;
    Ok(filled)
}

/// Active, empty products without variants that are still left.
pub async fn empty_count(tx: &mut PgConnection, tenant: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM products e WHERE e.tenant=$1 AND e.active AND e.stock<=0 AND NOT EXISTS(SELECT 1 FROM products c WHERE c.tenant=e.tenant AND c.parent_id=e.id)"#, tenant)
        .fetch_one(tx)
        .await?)
}

/// The stock of these products by ID, locked in ID order so that nothing moves until the caller is done.
pub async fn lock_levels(
    tx: &mut PgConnection,
    tenant: &str,
    ids: &[String],
) -> Result<std::collections::BTreeMap<String, i32>> {
    Ok(sqlx::query!(
        r#"SELECT id,stock FROM products WHERE tenant=$1 AND id=ANY($2) ORDER BY id FOR NO KEY UPDATE"#,
        tenant,
        ids
    )
    .fetch_all(tx)
    .await?
    .into_iter()
    .map(|product| (product.id, product.stock))
    .collect())
}

/// Brings the books in line with the products after they were found to differ; `levels` were read with [`lock_levels`].
pub async fn recount(
    tx: &mut PgConnection,
    tenant: &str,
    levels: &std::collections::BTreeMap<String, i32>,
) -> Result<()> {
    let moves: Vec<StockMove> = levels
        .iter()
        .map(|(product, left)| StockMove {
            product: product.clone(),
            quantity: 0,
            left: *left,
        })
        .collect();
    stock_books()?.recounted(tx, tenant, &moves).await
}
