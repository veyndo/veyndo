//! Product rows as the shared product contract, and the bounded locked reads and writes price jobs use.
use crate::store::exact::Exact;
use serde_json::Value;
use sqlx::postgres::PgRow;
use sqlx::{PgConnection, Row};
use veyndo_core::{Result, State};
use veyndo_pricing::catalog::Product;
use veyndo_pricing::decimal::Decimal;

/// A complete `products` row as the product contract reads it; checked queries select exactly these columns,
/// prices and the tax rate from the exact `numeric` columns.
pub struct ProductRow {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub price: Exact,
    pub tax_rate: Exact,
    pub stock: i32,
    pub revision: i64,
    pub list_price: Option<Exact>,
    pub regulation_price: Option<Exact>,
    pub reference_price: Option<Value>,
    pub advanced_prices: Value,
    pub min_purchase: i32,
    pub purchase_steps: i32,
    pub max_purchase: Option<i32>,
    pub parent_id: Option<String>,
    pub options: Value,
    pub media: Value,
    pub properties: Value,
    pub delivery_days: i32,
    pub extra: Value,
    pub product_number: Option<String>,
}

impl From<ProductRow> for Product {
    fn from(r: ProductRow) -> Self {
        Product {
            product_number: r.product_number.unwrap_or_else(|| r.id.clone()),
            id: r.id,
            extra: r.extra,
            parent_id: r.parent_id,
            options: r.options,
            media: r.media,
            properties: r.properties,
            delivery_days: r.delivery_days,
            name: r.name,
            category: r.category,
            description: r.description,
            price: r.price.0,
            tax_rate: r.tax_rate.0,
            stock: r.stock,
            revision: r.revision,
            list_price: r.list_price.map(Decimal::from),
            regulation_price: r.regulation_price.map(Decimal::from),
            advanced_prices: serde_json::from_value(r.advanced_prices).unwrap_or_default(),
            min_purchase: r.min_purchase as u32,
            purchase_steps: r.purchase_steps as u32,
            max_purchase: r.max_purchase.map(|v| v as u32),
            reference_price: r
                .reference_price
                .and_then(|v| serde_json::from_value(v).ok()),
        }
    }
}

/// Hydrates the product contract from a row of a statement built at runtime: the merchant list and the storefront search.
pub(crate) fn product(r: &PgRow) -> Product {
    ProductRow {
        id: r.get("id"),
        name: r.get("name"),
        category: r.get("category"),
        description: r.get("description"),
        price: r.get("price_decimal"),
        tax_rate: r.get("tax_rate_decimal"),
        stock: r.get("stock"),
        revision: r.get("revision"),
        list_price: r.get("list_price_decimal"),
        regulation_price: r.get("regulation_price_decimal"),
        reference_price: r.get("reference_price"),
        advanced_prices: r.get("advanced_prices"),
        min_purchase: r.get("min_purchase"),
        purchase_steps: r.get("purchase_steps"),
        max_purchase: r.get("max_purchase"),
        parent_id: r.get("parent_id"),
        options: r.get("options"),
        media: r.get("media"),
        properties: r.get("properties"),
        delivery_days: r.get("delivery_days"),
        extra: r.get("extra"),
        product_number: r.get("product_number"),
    }
    .into()
}

/// One product of `tenant`, on the pool or in the caller's transaction.
pub async fn find(e: impl sqlx::PgExecutor<'_>, tenant: &str, id: &str) -> Result<Option<Product>> {
    Ok(sqlx::query_as!(ProductRow, r#"SELECT id,name,category,description,price_decimal AS "price!: Exact",tax_rate_decimal AS "tax_rate!: Exact",stock,revision,list_price_decimal AS "list_price: Exact",regulation_price_decimal AS "regulation_price: Exact",reference_price,advanced_prices,min_purchase,purchase_steps,max_purchase,parent_id,options,media,properties,delivery_days,extra,product_number FROM products WHERE tenant=$1 AND id=$2"#, tenant, id)
        .fetch_optional(e)
        .await?
        .map(Product::from))
}

/// The active main products of the template shop a new shop is seeded from, at most 101.
pub async fn prototype(a: &State, tenant: &str) -> Result<Vec<Product>> {
    Ok(sqlx::query_as!(ProductRow, r#"SELECT id,name,category,description,price_decimal AS "price!: Exact",tax_rate_decimal AS "tax_rate!: Exact",stock,revision,list_price_decimal AS "list_price: Exact",regulation_price_decimal AS "regulation_price: Exact",reference_price,advanced_prices,min_purchase,purchase_steps,max_purchase,parent_id,options,media,properties,delivery_days,extra,product_number FROM products WHERE tenant=$1 AND parent_id IS NULL AND active ORDER BY id LIMIT 101"#, tenant)
    .fetch_all(&a.db)
    .await?
    .into_iter()
    .map(Product::from)
    .collect())
}

/// The main products of `tenant` among `ids` (the bounded built-in demo set), in no particular order.
pub async fn main_by_ids(a: &State, tenant: &str, ids: &[String]) -> Result<Vec<Product>> {
    Ok(sqlx::query_as!(ProductRow, r#"SELECT id,name,category,description,price_decimal AS "price!: Exact",tax_rate_decimal AS "tax_rate!: Exact",stock,revision,list_price_decimal AS "list_price: Exact",regulation_price_decimal AS "regulation_price: Exact",reference_price,advanced_prices,min_purchase,purchase_steps,max_purchase,parent_id,options,media,properties,delivery_days,extra,product_number FROM products WHERE tenant=$1 AND id=ANY($2) AND parent_id IS NULL"#, tenant, ids)
    .fetch_all(&a.db)
    .await?
    .into_iter()
    .map(Product::from)
    .collect())
}

/// Up to 100 products after `cursor` up to `ceiling` that existed at `snapshot`, in ID order and locked.
pub async fn lock_range(
    tx: &mut PgConnection,
    tenant: &str,
    cursor: &str,
    ceiling: &str,
    snapshot: &str,
) -> Result<Vec<Product>> {
    Ok(sqlx::query_as!(ProductRow, r#"SELECT id,name,category,description,price_decimal AS "price!: Exact",tax_rate_decimal AS "tax_rate!: Exact",stock,revision,list_price_decimal AS "list_price: Exact",regulation_price_decimal AS "regulation_price: Exact",reference_price,advanced_prices,min_purchase,purchase_steps,max_purchase,parent_id,options,media,properties,delivery_days,extra,product_number FROM products WHERE tenant=$1 AND id>$2 AND id<=$3 AND created_at<=$4::text::timestamptz ORDER BY id LIMIT 100 FOR NO KEY UPDATE"#, tenant, cursor, ceiling, snapshot)
        .fetch_all(tx)
        .await?
        .into_iter()
        .map(Product::from)
        .collect())
}

/// Stores the fixed prices of one currency on a product and advances its revision. A product without prices of its own may say so with `null`.
pub async fn store_fixed_prices(
    tx: &mut PgConnection,
    tenant: &str,
    product: &str,
    currency: &str,
    prices: Value,
) -> Result<()> {
    sqlx::query!(r#"UPDATE products SET extra=jsonb_set(extra,'{currencyPrices}',CASE WHEN jsonb_typeof(extra->'currencyPrices')='object' THEN extra->'currencyPrices' ELSE '{}' END || jsonb_build_object($1::text,$2::jsonb)),revision=revision+1 WHERE tenant=$3 AND id=$4"#, currency, prices, tenant, product)
        .execute(tx)
        .await?;
    Ok(())
}

pub async fn exists(tx: &mut PgConnection, tenant: &str, product: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM products WHERE tenant=$1 AND id=$2) AS "exists!""#,
        tenant,
        product
    )
    .fetch_one(tx)
    .await?)
}

/// The parent of a variant; `None` for a main product or an unknown ID.
pub async fn parent_of(a: &State, tenant: &str, product: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT parent_id FROM products WHERE tenant=$1 AND id=$2"#,
        tenant,
        product
    )
    .fetch_optional(&a.db)
    .await?
    .flatten())
}

/// A product and whether it is active (with an active parent) and not hidden in the channel.
pub async fn in_channel(
    a: &State,
    t: &str,
    id: &str,
    channel: &str,
) -> Result<Option<(Product, bool)>> {
    let Some(row) = sqlx::query_as!(ProductRow, r#"SELECT id,name,category,description,price_decimal AS "price!: Exact",tax_rate_decimal AS "tax_rate!: Exact",stock,revision,list_price_decimal AS "list_price: Exact",regulation_price_decimal AS "regulation_price: Exact",reference_price,advanced_prices,min_purchase,purchase_steps,max_purchase,parent_id,options,media,properties,delivery_days,extra,product_number FROM products WHERE tenant=$1 AND id=$2"#, t, id)
        .fetch_optional(&a.db)
        .await?
    else {
        return Ok(None);
    };
    let visible:bool=sqlx::query_scalar!(r#"SELECT p.active AND (p.parent_id IS NULL OR EXISTS(SELECT 1 FROM products parent WHERE parent.tenant=p.tenant AND parent.id=p.parent_id AND parent.active)) AND NOT EXISTS(SELECT 1 FROM product_channel_visibility v WHERE v.tenant=p.tenant AND v.channel_id=$3 AND NOT v.visible AND (v.product_id=p.id OR v.product_id=p.parent_id)) AS "visible!" FROM products p WHERE p.tenant=$1 AND p.id=$2"#, t, id, channel).fetch_one(&a.db).await?;
    Ok(Some((row.into(), visible)))
}

/// Locks a product for a change that leaves its key as it is.
pub async fn lock_product(
    conn: &mut PgConnection,
    tenant: &str,
    id: Option<&str>,
) -> std::result::Result<(), sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT id FROM products WHERE tenant=$1 AND id=$2 FOR NO KEY UPDATE",
        tenant,
        id
    )
    .fetch_one(conn)
    .await?;
    Ok(())
}

/// Share-locks a product `FOR SHARE` to preserve source-before-queue lock order.
pub async fn share_lock_product(conn: &mut PgConnection, tenant: &str, id: &str) -> Result<()> {
    sqlx::query_scalar!(
        "SELECT id FROM products WHERE tenant=$1 AND id=$2 FOR SHARE",
        tenant,
        id
    )
    .fetch_optional(conn)
    .await?;
    Ok(())
}

/// Current price and revision of a product, locked for a change.
pub async fn price_and_revision_locked(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
) -> Result<Option<(Decimal, i64)>> {
    Ok(sqlx::query!(
        r#"SELECT price_decimal AS "price!: Exact", revision FROM products WHERE tenant=$1 AND id=$2 FOR NO KEY UPDATE"#,
        tenant,
        id
    )
    .fetch_optional(conn)
    .await?
    .map(|r| (r.price.0, r.revision)))
}

/// Restores a product price at `revision`; returns `None` when the revision no longer matches.
pub async fn restore_price(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    price: Decimal,
    revision: i64,
) -> Result<Option<Product>> {
    Ok(sqlx::query_as!(
        ProductRow,
        r#"UPDATE products SET price_decimal=$1::text::numeric,revision=revision+1
           WHERE tenant=$2 AND id=$3 AND revision=$4
           RETURNING id,name,category,description,price_decimal AS "price!: Exact",tax_rate_decimal AS "tax_rate!: Exact",stock,revision,list_price_decimal AS "list_price: Exact",regulation_price_decimal AS "regulation_price: Exact",reference_price,advanced_prices,min_purchase,purchase_steps,max_purchase,parent_id,options,media,properties,delivery_days,extra,product_number"#,
        price.to_string(),
        tenant,
        id,
        revision
    )
    .fetch_optional(tx)
    .await?
    .map(Product::from))
}
