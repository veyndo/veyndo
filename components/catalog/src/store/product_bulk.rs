//! Set-based creation of a batch of validated products: one statement each for the rows, texts, categories and channel visibility, instead of the editor's per-product statements. Checked against the schema at compile time.
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::Result;

/// One product to create, already validated by the editor's rules; decimals are exact text.
#[derive(Serialize)]
pub struct NewProduct {
    pub id: String,
    pub parent_id: Option<String>,
    pub name: String,
    pub description: String,
    pub price: String,
    pub tax_rate: String,
    pub list_price: Option<String>,
    pub regulation_price: Option<String>,
    pub reference_price: Option<Value>,
    pub stock: i32,
    pub advanced_prices: Value,
    pub min_purchase: i32,
    pub purchase_steps: i32,
    pub max_purchase: Option<i32>,
    pub options: Value,
    pub media: Value,
    pub properties: Value,
    pub delivery_days: i32,
    pub extra: Value,
    pub active: bool,
    pub product_number: String,
    /// Texts per language ID; `None` inherits the main language.
    #[serde(skip)]
    pub translations: Vec<(String, Option<String>, Option<String>)>,
    #[serde(skip)]
    pub category_ids: Vec<String>,
    /// The channels it is visible in; `None` leaves the default visibility.
    #[serde(skip)]
    pub sales_channel_ids: Option<Vec<String>>,
}

/// Creates the products of one batch; returns the IDs that were created (an ID that already
/// exists is skipped, so the caller can report it). `channels` are all channels of the shop.
pub async fn create(
    tx: &mut PgConnection,
    tenant: &str,
    products: &[NewProduct],
    channels: &[String],
) -> Result<Vec<String>> {
    let rows = json!(products);
    let created = sqlx::query_scalar!(
        r#"INSERT INTO products(tenant,id,parent_id,name,category,description,price_decimal,tax_rate_decimal,list_price_decimal,regulation_price_decimal,reference_price,stock,advanced_prices,min_purchase,purchase_steps,max_purchase,options,media,properties,delivery_days,extra,active,product_number,revision,content_revision)
SELECT $1,r.id,r.parent_id,r.name,'objects',r.description,r.price,r.tax_rate,r.list_price,r.regulation_price,r.reference_price,r.stock,r.advanced_prices,r.min_purchase,r.purchase_steps,r.max_purchase,r.options,r.media,r.properties,r.delivery_days,r.extra,r.active,r.product_number,1,1
FROM jsonb_to_recordset($2::jsonb) AS r(id text,parent_id text,name text,description text,price numeric,tax_rate numeric,list_price numeric,regulation_price numeric,reference_price jsonb,stock integer,advanced_prices jsonb,min_purchase integer,purchase_steps integer,max_purchase integer,options jsonb,media jsonb,properties jsonb,delivery_days integer,extra jsonb,active boolean,product_number text)
ORDER BY r.id
ON CONFLICT(tenant,id) DO NOTHING RETURNING id"#,
        tenant,
        rows
    )
    .fetch_all(&mut *tx)
    .await?;
    let made: std::collections::HashSet<&str> = created.iter().map(String::as_str).collect();
    let kept = products.iter().filter(|p| made.contains(p.id.as_str()));
    let (mut texts, mut categories, mut visibility) = (vec![], vec![], vec![]);
    for p in kept {
        for (language, name, description) in &p.translations {
            texts.push(json!({"product_id":p.id,"language_id":language,"name":name,"description":description}));
        }
        for category in &p.category_ids {
            categories.push(json!({"product_id":p.id,"category_id":category}));
        }
        if let Some(ids) = &p.sales_channel_ids {
            visibility.push(json!({"product_id":p.id,"ids":ids}));
        }
    }
    if !texts.is_empty() {
        sqlx::query!(
            r#"INSERT INTO product_translations(tenant,product_id,language_id,name,description) SELECT $1,t.product_id,t.language_id,t.name,t.description FROM jsonb_to_recordset($2::jsonb) AS t(product_id text,language_id text,name text,description text) ON CONFLICT(tenant,product_id,language_id) DO UPDATE SET name=EXCLUDED.name,description=EXCLUDED.description"#,
            tenant,
            json!(texts)
        )
        .execute(&mut *tx)
        .await?;
    }
    if !categories.is_empty() {
        sqlx::query!(
            r#"INSERT INTO product_categories(tenant,product_id,category_id) SELECT $1,c.product_id,c.category_id FROM jsonb_to_recordset($2::jsonb) AS c(product_id text,category_id text) ON CONFLICT DO NOTHING"#,
            tenant,
            json!(categories)
        )
        .execute(&mut *tx)
        .await?;
    }
    if !visibility.is_empty() {
        sqlx::query!(
            r#"INSERT INTO product_channel_visibility(tenant,product_id,channel_id,visible) SELECT $1,v.product_id,c.channel,c.channel=ANY(v.ids) FROM jsonb_to_recordset($2::jsonb) AS v(product_id text,ids text[]) CROSS JOIN unnest($3::text[]) AS c(channel) ON CONFLICT(tenant,product_id,channel_id) DO UPDATE SET visible=EXCLUDED.visible"#,
            tenant,
            json!(visibility),
            channels
        )
        .execute(&mut *tx)
        .await?;
    }
    Ok(created)
}

/// Which of `ids` already exist as products of the shop.
pub async fn existing(tx: &mut PgConnection, tenant: &str, ids: &[String]) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM products WHERE tenant=$1 AND id=ANY($2)",
        tenant,
        ids
    )
    .fetch_all(tx)
    .await?)
}

/// Which of `numbers` are already product numbers of the shop.
pub async fn numbers_taken(
    tx: &mut PgConnection,
    tenant: &str,
    numbers: &[String],
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT product_number AS "number!" FROM products WHERE tenant=$1 AND product_number=ANY($2)"#,
        tenant,
        numbers
    )
    .fetch_all(tx)
    .await?)
}

/// Which of `ids` are main products (no parent) of the shop.
pub async fn main_products(
    tx: &mut PgConnection,
    tenant: &str,
    ids: &[String],
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM products WHERE tenant=$1 AND id=ANY($2) AND parent_id IS NULL",
        tenant,
        ids
    )
    .fetch_all(tx)
    .await?)
}

/// Which of `ids` are categories of the shop.
pub async fn categories(
    tx: &mut PgConnection,
    tenant: &str,
    ids: &[String],
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM categories WHERE tenant=$1 AND id=ANY($2)",
        tenant,
        ids
    )
    .fetch_all(tx)
    .await?)
}

/// Which option combinations of `(parent, options)` already exist among the parents' variants.
pub async fn variant_options_taken(
    tx: &mut PgConnection,
    tenant: &str,
    variants: &Value,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT v.id AS "id!" FROM jsonb_to_recordset($2::jsonb) AS v(id text,parent_id text,options jsonb) WHERE EXISTS(SELECT 1 FROM products p WHERE p.tenant=$1 AND p.parent_id=v.parent_id AND p.options=v.options AND p.id<>v.id)"#,
        tenant,
        variants
    )
    .fetch_all(tx)
    .await?)
}
