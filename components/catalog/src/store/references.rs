//! Where products refer to a currency, how far the product IDs reach, which numbers and names products carry and which words name a product, for other components.
use sqlx::{PgConnection, PgExecutor};
use std::collections::BTreeMap;
use veyndo_core::Result;

/// Whether a product carries fixed prices in, or is priced in, one of the currencies.
pub async fn currency_products(
    tx: &mut PgConnection,
    tenant: &str,
    codes: &[String],
) -> Result<bool> {
    Ok(sqlx::query_scalar!(r#"SELECT EXISTS(SELECT 1 FROM products WHERE tenant=$1 AND ((extra->'currencyPrices') ?| $2 OR extra->>'priceCurrency'=ANY($2))) AS "used!""#, tenant, codes)
        .fetch_one(tx)
        .await?)
}

/// The highest product ID of the shop, or an empty string.
pub async fn highest_id(tx: &mut PgConnection, tenant: &str) -> Result<String> {
    Ok(sqlx::query_scalar!(
        r#"SELECT coalesce(max(id),'') AS "ceiling!" FROM products WHERE tenant=$1"#,
        tenant
    )
    .fetch_one(tx)
    .await?)
}

/// The product numbers of these products by their ID; a product without one is left out.
pub async fn numbers(
    tx: &mut PgConnection,
    tenant: &str,
    ids: &[String],
) -> Result<BTreeMap<String, String>> {
    Ok(sqlx::query!(
        r#"SELECT id, product_number AS "number!" FROM products
           WHERE tenant=$1 AND id=ANY($2) AND product_number IS NOT NULL"#,
        tenant,
        ids
    )
    .fetch_all(tx)
    .await?
    .into_iter()
    .map(|row| (row.id, row.number))
    .collect())
}

/// The IDs of the products a merchant names by ID or by number, by the name used. An ID wins over an equal number.
pub async fn known_ids(
    tx: &mut PgConnection,
    tenant: &str,
    named: &[String],
) -> Result<BTreeMap<String, String>> {
    let rows = sqlx::query!(
        "SELECT id, product_number FROM products WHERE tenant=$1 AND (id=ANY($2) OR product_number=ANY($2))",
        tenant,
        named
    )
    .fetch_all(tx)
    .await?;
    Ok(named
        .iter()
        .filter_map(|name| {
            let row = (rows.iter().find(|row| row.id == *name)).or_else(|| {
                rows.iter()
                    .find(|row| row.product_number.as_ref() == Some(name))
            })?;
            Some((name.clone(), row.id.clone()))
        })
        .collect())
}

/// Whether the shop has any product a customer could choose.
pub async fn any_active(tx: &mut PgConnection, tenant: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM products WHERE tenant=$1 AND active) AS "any!""#,
        tenant
    )
    .fetch_one(tx)
    .await?)
}

/// What the merchant said of these products: whether they are sold on their own. A product nobody decided on is left out.
pub async fn sold_alone(
    tx: &mut PgConnection,
    tenant: &str,
    ids: &[String],
) -> Result<BTreeMap<String, bool>> {
    Ok(sqlx::query!(
        r#"SELECT id, (extra->>'soldAlone')::boolean AS "alone!" FROM products
           WHERE tenant=$1 AND id=ANY($2) AND extra->>'soldAlone' IN ('true','false')"#,
        tenant,
        ids
    )
    .fetch_all(tx)
    .await?
    .into_iter()
    .map(|row| (row.id, row.alone))
    .collect())
}

/// What these products are called for a reader, by their ID: the first name along the reader's chain of languages, which ends
/// with the main language of the shop, else the name the product itself carries.
pub async fn names(
    db: impl PgExecutor<'_>,
    tenant: &str,
    chain: &[String],
    ids: &[String],
) -> Result<BTreeMap<String, String>> {
    Ok(sqlx::query!(
        r#"SELECT p.id, coalesce((
             SELECT t.name FROM product_translations t
              WHERE t.tenant=p.tenant AND t.product_id=p.id AND t.language_id=ANY($2) AND t.name IS NOT NULL
              ORDER BY array_position($2,t.language_id) LIMIT 1), p.name) AS "name!"
           FROM products p WHERE p.tenant=$1 AND p.id=ANY($3)"#,
        tenant,
        chain,
        ids
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|row| (row.id, row.name))
    .collect())
}
