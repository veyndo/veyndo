//! Keyset pages of products, variants and categories for bulk exports: explicit columns as one JSON document per row, ordered by id, optionally narrowed by a custom-field containment document. Columns checked at compile time.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::Result;

/// One exported row: its id (the keyset cursor) and its document.
pub struct Exported {
    pub id: String,
    pub doc: Value,
}

/// Parent products after `after`, at most `limit`.
pub async fn products(
    conn: &mut PgConnection,
    tenant: &str,
    after: &str,
    limit: i64,
    custom: Option<&Value>,
) -> Result<Vec<Exported>> {
    Ok(sqlx::query_as!(
        Exported,
        r#"SELECT id,jsonb_build_object('id',id,'productNumber',product_number,'name',name,'description',description,'category',category,'active',active,'price',price_decimal::text,'taxRate',tax_rate_decimal::text,'listPrice',list_price_decimal::text,'stock',stock,'minPurchase',min_purchase,'purchaseSteps',purchase_steps,'maxPurchase',max_purchase,'deliveryDays',delivery_days,'properties',properties,'media',media,'extra',extra,'revision',revision,'createdAt',created_at,'custom',custom) AS "doc!" FROM products WHERE tenant=$1 AND parent_id IS NULL AND id>$2 AND ($4::jsonb IS NULL OR custom @> $4) ORDER BY id LIMIT $3"#,
        tenant,
        after,
        limit,
        custom
    )
    .fetch_all(conn)
    .await?)
}

/// Variants after `after`, at most `limit`.
pub async fn variants(
    conn: &mut PgConnection,
    tenant: &str,
    after: &str,
    limit: i64,
    custom: Option<&Value>,
) -> Result<Vec<Exported>> {
    Ok(sqlx::query_as!(
        Exported,
        r#"SELECT id,jsonb_build_object('id',id,'parentId',parent_id,'productNumber',product_number,'name',name,'active',active,'price',price_decimal::text,'taxRate',tax_rate_decimal::text,'listPrice',list_price_decimal::text,'stock',stock,'options',options,'properties',properties,'media',media,'revision',revision,'createdAt',created_at,'custom',custom) AS "doc!" FROM products WHERE tenant=$1 AND parent_id IS NOT NULL AND id>$2 AND ($4::jsonb IS NULL OR custom @> $4) ORDER BY id LIMIT $3"#,
        tenant,
        after,
        limit,
        custom
    )
    .fetch_all(conn)
    .await?)
}

/// Categories after `after`, at most `limit`.
pub async fn categories(
    conn: &mut PgConnection,
    tenant: &str,
    after: &str,
    limit: i64,
    custom: Option<&Value>,
) -> Result<Vec<Exported>> {
    Ok(sqlx::query_as!(
        Exported,
        r#"SELECT id,jsonb_build_object('id',id,'parentId',parent_id,'position',position,'data',data,'revision',revision,'custom',custom) AS "doc!" FROM categories WHERE tenant=$1 AND id>$2 AND ($4::jsonb IS NULL OR custom @> $4) ORDER BY id LIMIT $3"#,
        tenant,
        after,
        limit,
        custom
    )
    .fetch_all(conn)
    .await?)
}
