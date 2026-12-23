//! Reads of translated product texts, always bounded to a given set of products.
//!
//! No read locks a text. Whoever writes one holds the row lock of its product and advances that product's revision
//! ([`crate::store::product_edit`] states the order), so a purchase that proves the content clock of a product under
//! its lock has proven the texts it read as well.
use crate::types::translation::ProductText;
use sqlx::PgExecutor;
use veyndo_core::{Result, State};

/// The texts of the given products in the languages of `chain`.
pub async fn for_products(
    db: impl PgExecutor<'_>,
    tenant: &str,
    chain: &[String],
    products: &[String],
) -> Result<Vec<ProductText>> {
    Ok(sqlx::query_as!(ProductText, r#"SELECT product_id,language_id,name,description FROM product_translations WHERE tenant=$1 AND language_id=ANY($2) AND product_id=ANY($3)"#, tenant, chain, products)
        .fetch_all(db)
        .await?)
}

/// The texts of the given products in every language.
pub async fn all_for_products(
    a: &State,
    tenant: &str,
    products: &[String],
) -> Result<Vec<ProductText>> {
    Ok(sqlx::query_as!(ProductText, r#"SELECT product_id,language_id,name,description FROM product_translations WHERE tenant=$1 AND product_id=ANY($2)"#, tenant, products)
        .fetch_all(&a.db)
        .await?)
}
