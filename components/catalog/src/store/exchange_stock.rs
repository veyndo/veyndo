//! Order-exchange reads by seller SKU (product number): the products an exchange protocol names and their current stock.
use sqlx::{Executor, Postgres};
use veyndo_core::Result;

/// One product an exchange protocol addresses by its SKU.
pub struct SkuStock {
    pub sku: String,
    pub id: String,
    pub stock: i32,
    pub active: bool,
    pub updated: String,
}

/// The products with the given product numbers in SKU order; an unknown SKU has no row.
pub async fn by_skus<'e>(
    db: impl Executor<'e, Database = Postgres>,
    t: &str,
    skus: &[String],
) -> Result<Vec<SkuStock>> {
    Ok(sqlx::query_as!(
        SkuStock,
        r#"SELECT product_number AS "sku!",id,stock,active,now()::text AS "updated!" FROM products WHERE tenant=$1 AND product_number=ANY($2) ORDER BY product_number"#,
        t,
        skus
    )
    .fetch_all(db)
    .await?)
}
