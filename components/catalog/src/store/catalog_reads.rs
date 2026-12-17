//! Storefront catalogue reads: the keyset-paged listing with its specialised queries, and bounded product lookups.
//! The public listing and product-page reads are marked replica reads (bounded staleness); cart lookups stay on the primary.
use crate::ports::{Catalog, CategoryFactQuery};
use crate::store::exact::Exact;
use crate::store::products::{ProductRow, product};
use crate::types::catalog_page::CatalogCriteria;
use veyndo_core::{Result, State};
use veyndo_pricing::catalog::Product;

/// Resolve once before applying any cursor or limit. None means public, Some([]) means private and empty.
async fn private_products(
    c: &Catalog,
    tenant: &str,
    criteria: &CatalogCriteria,
) -> Result<Option<Vec<String>>> {
    match criteria.b2b_unit.as_deref() {
        None => Ok(None),
        Some(unit) => c.shop.private_products(tenant, unit).await.map(Some),
    }
}

/// Resolve saved category fact queries in the category subtree through the shop port (owned by intelligence).
async fn fact_products(
    c: &Catalog,
    tenant: &str,
    category_id: &str,
    locale: &str,
    main_locale: &str,
) -> Result<Vec<String>> {
    let queries = sqlx::query!(
        r#"WITH RECURSIVE tree AS (
             SELECT id, data FROM categories WHERE tenant=$1 AND id=$2 AND data->>'active'='true'
             UNION ALL SELECT c.id, c.data FROM categories c JOIN tree p ON c.parent_id=p.id
             WHERE c.tenant=$1 AND c.data->>'active'='true'
               AND coalesce((SELECT data->>'displayNestedProducts' FROM categories WHERE tenant=$1 AND id=$2), 'true')='true'
           )
           SELECT t.data->'graphQuery'->>'nodeType' AS "node_type!",
                  t.data->'graphQuery'->>'minimumConfidence' AS "minimum_confidence!",
                  chosen.locale AS "locale!",
                  chosen.text AS "text!"
           FROM tree t
           CROSS JOIN LATERAL (
             SELECT locale, text FROM (VALUES
               (0, $3::text, coalesce(t.data#>>ARRAY['graphQuery','text',$3], t.data#>>ARRAY['graphQuery','text',split_part($3,'-',1)])),
               (1, $4::text, coalesce(t.data#>>ARRAY['graphQuery','text',$4], t.data#>>ARRAY['graphQuery','text',split_part($4,'-',1)]))
             ) AS v(priority, locale, text) WHERE text IS NOT NULL ORDER BY priority LIMIT 1
           ) chosen
           WHERE t.data->>'type'='page'
             AND length(chosen.text)>=3
             AND t.data->'graphQuery'->>'nodeType' IS NOT NULL
             AND t.data->'graphQuery'->>'minimumConfidence' IS NOT NULL"#,
        tenant,
        category_id,
        locale,
        main_locale
    )
    .fetch_all(&c.core.db.replica_reads())
    .await?
    .into_iter()
    .map(|r| CategoryFactQuery {
        node_type: r.node_type,
        minimum_confidence: r.minimum_confidence,
        locale: r.locale,
        text: r.text,
    })
    .collect::<Vec<_>>();
    if queries.is_empty() {
        return Ok(Vec::new());
    }
    c.shop.fact_query_products(tenant, &queries).await
}

/// Up to `page size + 1` active main products visible to the channel and B2B unit of `criteria`.
/// `locale` and `main_locale` select the category names a saved fact query is matched in.
pub async fn page(
    c: &Catalog,
    tenant: &str,
    chain: &[String],
    criteria: &CatalogCriteria,
    locale: &str,
    main_locale: &str,
    name_locales: &[String],
) -> Result<Vec<Product>> {
    let a = &c.core;
    let listed = private_products(c, tenant, criteria).await?;
    let limit = criteria.page_size()?;
    let category = criteria.category.as_deref().filter(|s| !s.is_empty());
    let after = criteria.after.as_deref().unwrap_or("");
    let search = criteria
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let rows: Vec<Product> = if let Some(category_id) = &criteria.category_id {
        let fact_ids = fact_products(c, tenant, category_id, locale, main_locale).await?;
        sqlx::query_file_as!(
            ProductRow,
            "src/store/category_listing.sql",
            tenant,
            category_id,
            after,
            criteria.product_ids.as_deref(),
            search.map(|s| {
                format!(
                    "%{}%",
                    s.replace('\\', "\\\\")
                        .replace('%', "\\%")
                        .replace('_', "\\_")
                )
            }),
            chain,
            (limit + 1) as i64,
            &criteria.channel_id,
            &fact_ids,
            listed.as_deref()
        )
        .fetch_all(&a.db.replica_reads())
        .await?
        .into_iter()
        .map(Product::from)
        .collect()
    } else if let Some(ids) = criteria.product_ids.as_deref() {
        // Explicit channel catalogs contain at most 500 IDs. Filter before pagination;
        // the unscoped million-product path keeps its specialized indexed queries.
        let pattern = search.map(|s| {
            format!(
                "%{}%",
                s.to_lowercase()
                    .replace('\\', "\\\\")
                    .replace('%', "\\%")
                    .replace('_', "\\_")
            )
        });
        sqlx::query_file_as!(
            ProductRow,
            "src/store/catalog_channel.sql",
            tenant,
            ids,
            after,
            category,
            chain,
            pattern,
            (limit + 1) as i64,
            &criteria.channel_id,
            listed.as_deref()
        )
        .fetch_all(&a.db.replica_reads())
        .await?
        .into_iter()
        .map(Product::from)
        .collect()
    } else if let Some(search) = search {
        // Trigram candidates are indexed independently; check the effective
        // fallback-chain text before returning a match in the requested locale.
        let literal_pattern = |s: &str| {
            format!(
                "%{}%",
                s.to_lowercase()
                    .replace('\\', "\\\\")
                    .replace('%', "\\%")
                    .replace('_', "\\_")
            )
        };
        // A phrase can span a translated name and a fallback description.
        // Use one word for indexed candidates, then check the full effective
        // phrase. Very short searches retain exact semantics without a trigram.
        let candidate = search
            .split_whitespace()
            .max_by_key(|s| s.len())
            .filter(|s| s.chars().count() >= 3)
            .unwrap_or("");
        // dynamic SQL: runs unprepared (`persistent(false)`), which the checked macros cannot express.
        // Common and rare terms need different plans. A cached generic
        // plan regressed to a catalog scan after repeated mixed searches.
        sqlx::query(include_str!("catalog_search.sql"))
            .persistent(false)
            .bind(tenant)
            .bind(after)
            .bind(category)
            .bind(literal_pattern(search))
            .bind(chain)
            .bind((limit + 1) as i64)
            .bind(literal_pattern(candidate))
            .bind(&criteria.channel_id)
            .bind(listed.as_deref())
            .bind(name_keys(name_locales))
            .fetch_all(&a.db.replica_reads())
            .await?
            .iter()
            .map(product)
            .collect()
    } else if let Some(category) = category {
        sqlx::query_as!(ProductRow, r#"SELECT id,name,category,description,price_decimal AS "price!: Exact",tax_rate_decimal AS "tax_rate!: Exact",stock,revision,list_price_decimal AS "list_price: Exact",regulation_price_decimal AS "regulation_price: Exact",reference_price,advanced_prices,min_purchase,purchase_steps,max_purchase,parent_id,options,media,properties,delivery_days,extra,product_number FROM products WHERE tenant=$1 AND parent_id IS NULL AND active AND id>$2 AND category=$3 AND NOT EXISTS(SELECT 1 FROM product_channel_visibility v WHERE v.tenant=products.tenant AND v.product_id=products.id AND v.channel_id=$5 AND NOT v.visible)  AND ($6::text[] IS NULL OR products.id=ANY($6) OR EXISTS(SELECT 1 FROM products child WHERE child.tenant=products.tenant AND child.parent_id=products.id AND child.id=ANY($6))) ORDER BY id LIMIT $4"#, tenant, after, category, (limit+1) as i64, &criteria.channel_id, listed.as_deref()).fetch_all(&a.db.replica_reads()).await?.into_iter().map(Product::from).collect()
    } else {
        sqlx::query_as!(ProductRow, r#"SELECT id,name,category,description,price_decimal AS "price!: Exact",tax_rate_decimal AS "tax_rate!: Exact",stock,revision,list_price_decimal AS "list_price: Exact",regulation_price_decimal AS "regulation_price: Exact",reference_price,advanced_prices,min_purchase,purchase_steps,max_purchase,parent_id,options,media,properties,delivery_days,extra,product_number FROM products WHERE tenant=$1 AND parent_id IS NULL AND active AND id>$2 AND NOT EXISTS(SELECT 1 FROM product_channel_visibility v WHERE v.tenant=products.tenant AND v.product_id=products.id AND v.channel_id=$4 AND NOT v.visible)  AND ($5::text[] IS NULL OR products.id=ANY($5) OR EXISTS(SELECT 1 FROM products child WHERE child.tenant=products.tenant AND child.parent_id=products.id AND child.id=ANY($5))) ORDER BY id LIMIT $3"#, tenant, after, (limit+1) as i64, &criteria.channel_id, listed.as_deref()).fetch_all(&a.db.replica_reads()).await?.into_iter().map(Product::from).collect()
    };
    Ok(rows)
}

/// The given products in ID order.
pub async fn by_ids(a: &State, tenant: &str, ids: &[String]) -> Result<Vec<Product>> {
    Ok(
        sqlx::query_as!(ProductRow, r#"SELECT id,name,category,description,price_decimal AS "price!: Exact",tax_rate_decimal AS "tax_rate!: Exact",stock,revision,list_price_decimal AS "list_price: Exact",regulation_price_decimal AS "regulation_price: Exact",reference_price,advanced_prices,min_purchase,purchase_steps,max_purchase,parent_id,options,media,properties,delivery_days,extra,product_number FROM products WHERE tenant=$1 AND id=ANY($2) ORDER BY id"#, tenant, ids)
            .fetch_all(&a.db)
            .await?
            .into_iter()
            .map(Product::from)
            .collect(),
    )
}

/// The given products in ID order for a public listing page: a marked replica read (bounded-stale,
/// like the listing projection that chose them). Carts and checkout use [`by_ids`].
pub async fn listed_by_ids(a: &State, tenant: &str, ids: &[String]) -> Result<Vec<Product>> {
    Ok(
        sqlx::query_as!(ProductRow, r#"SELECT id,name,category,description,price_decimal AS "price!: Exact",tax_rate_decimal AS "tax_rate!: Exact",stock,revision,list_price_decimal AS "list_price: Exact",regulation_price_decimal AS "regulation_price: Exact",reference_price,advanced_prices,min_purchase,purchase_steps,max_purchase,parent_id,options,media,properties,delivery_days,extra,product_number FROM products WHERE tenant=$1 AND id=ANY($2) ORDER BY id"#, tenant, ids)
            .fetch_all(&a.db.replica_reads())
            .await?
            .into_iter()
            .map(Product::from)
            .collect(),
    )
}

/// A product for the public product page (replica read).
pub async fn find(a: &State, tenant: &str, id: &str) -> Result<Option<Product>> {
    Ok(
        sqlx::query_as!(ProductRow, r#"SELECT id,name,category,description,price_decimal AS "price!: Exact",tax_rate_decimal AS "tax_rate!: Exact",stock,revision,list_price_decimal AS "list_price: Exact",regulation_price_decimal AS "regulation_price: Exact",reference_price,advanced_prices,min_purchase,purchase_steps,max_purchase,parent_id,options,media,properties,delivery_days,extra,product_number FROM products WHERE tenant=$1 AND id=$2"#, tenant, id)
            .fetch_optional(&a.db.replica_reads())
            .await?
            .map(Product::from),
    )
}

/// One page of the active variants of `family` visible to the channel and B2B unit, with the cursor to the next page.
pub async fn variants(
    c: &Catalog,
    tenant: &str,
    family: &str,
    criteria: &CatalogCriteria,
    limit: usize,
) -> Result<(Vec<Product>, Option<String>)> {
    let a = &c.core;
    let listed = private_products(c, tenant, criteria).await?;
    let allowed = criteria
        .product_ids
        .as_ref()
        .filter(|ids| !ids.iter().any(|id| id == family))
        .map(Vec::as_slice);
    let rows = sqlx::query_as!(ProductRow, r#"SELECT id,name,category,description,price_decimal AS "price!: Exact",tax_rate_decimal AS "tax_rate!: Exact",stock,revision,list_price_decimal AS "list_price: Exact",regulation_price_decimal AS "regulation_price: Exact",reference_price,advanced_prices,min_purchase,purchase_steps,max_purchase,parent_id,options,media,properties,delivery_days,extra,product_number FROM products WHERE tenant=$1 AND parent_id=$2 AND active AND NOT EXISTS(SELECT 1 FROM product_channel_visibility v WHERE v.tenant=products.tenant AND v.product_id=products.id AND v.channel_id=$6 AND NOT v.visible) AND id>$3 AND ($5::text[] IS NULL OR id=ANY($5)) AND ($7::text[] IS NULL OR products.id=ANY($7) OR products.parent_id=ANY($7)) ORDER BY id LIMIT $4"#, tenant, family, criteria.after.as_deref().unwrap_or(""), (limit + 1) as i64, allowed, &criteria.channel_id, listed.as_deref())
    .fetch_all(&a.db.replica_reads())
    .await?;
    let next_cursor = (rows.len() > limit).then(|| rows[limit - 1].id.clone());
    Ok((
        rows.into_iter().take(limit).map(Product::from).collect(),
        next_cursor,
    ))
}

/// The content keys option value names may be stored under for these locales: each locale and its base language.
fn name_keys(locales: &[String]) -> Vec<String> {
    let mut keys = Vec::new();
    for locale in locales {
        for key in [locale.as_str(), locale.split('-').next().unwrap_or(locale)] {
            if !keys.iter().any(|k| k == key) {
                keys.push(key.to_owned());
            }
        }
    }
    keys
}
