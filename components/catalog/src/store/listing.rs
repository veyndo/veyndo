//! The storefront listing projection: its build state, the dirty queue the worker drains, the row
//! upsert with the same effective-language texts as the live reads, the bestseller fold, and the
//! filtered, sorted and faceted reads of the storefront.
use crate::domain::listing::{Cursor, Sort};
use crate::store::exact::Exact;
use crate::store::products::ProductRow;
use crate::types::listing::{ListingHit, ListingState};
use serde_json::Value;
use sqlx::postgres::PgRow;
use sqlx::{PgConnection, Row};
use veyndo_core::{Result, State};
use veyndo_pricing::catalog::Product;

/// The projection state of a shop.
pub async fn state(a: &State, tenant: &str) -> Result<Option<ListingState>> {
    let row = sqlx::query!(
        "SELECT digest,status,chains,served_chains FROM storefront_listing_state WHERE tenant=$1",
        tenant
    )
    .fetch_optional(&a.db)
    .await?;
    Ok(row.map(|r| ListingState {
        digest: r.digest,
        status: r.status,
        chains: serde_json::from_value(r.chains).unwrap_or_default(),
        served_chains: serde_json::from_value(r.served_chains).unwrap_or_default(),
    }))
}

/// Starts a rebuild for `digest` unless the shop is already projected (or building) for it.
pub async fn request_rebuild(
    a: &State,
    tenant: &str,
    digest: &str,
    chains: &[String],
) -> Result<()> {
    sqlx::query!("INSERT INTO storefront_listing_state(tenant,digest,status,chains,cursor,started_at) VALUES($1,$2,'building',$3,'',clock_timestamp()) ON CONFLICT (tenant) DO UPDATE SET digest=EXCLUDED.digest,status='building',chains=EXCLUDED.chains,cursor='',started_at=clock_timestamp(),ready_at=NULL WHERE storefront_listing_state.digest IS DISTINCT FROM EXCLUDED.digest", tenant, digest, serde_json::json!(chains))
        .execute(&a.db)
        .await?;
    Ok(())
}

/// Rebuilds a shop's projection from scratch for its current configuration.
pub async fn rebuild(a: &State, tenant: &str, digest: &str, chains: &[String]) -> Result<()> {
    sqlx::query!("INSERT INTO storefront_listing_state(tenant,digest,status,chains,cursor,started_at) VALUES($1,$2,'building',$3,'',clock_timestamp()) ON CONFLICT (tenant) DO UPDATE SET digest=EXCLUDED.digest,status='building',chains=EXCLUDED.chains,cursor='',started_at=clock_timestamp(),ready_at=NULL", tenant, digest, serde_json::json!(chains))
        .execute(&a.db)
        .await?;
    Ok(())
}

/// One bounded step of the oldest unfinished rebuild: queue the next `batch` root products after
/// the cursor; once all are queued and projected, sweep rows older than the rebuild in batches,
/// then mark the shop ready. Whether there was a rebuild to advance.
pub async fn advance_build(a: &State, batch: i64) -> Result<bool> {
    let mut tx = a.db.begin().await?;
    let Some(s) = sqlx::query!("SELECT tenant,status,cursor,chains FROM storefront_listing_state WHERE status<>'ready' ORDER BY started_at FOR UPDATE SKIP LOCKED LIMIT 1")
        .fetch_optional(&mut *tx)
        .await?
    else {
        tx.commit().await?;
        return Ok(false);
    };
    if s.status == "building" {
        let r = sqlx::query!(r#"WITH batch AS (SELECT id FROM products WHERE tenant=$1 AND parent_id IS NULL AND id>$2 ORDER BY id LIMIT $3), queued AS (INSERT INTO storefront_listing_dirty(tenant,product_id) SELECT $1,id FROM batch ON CONFLICT DO NOTHING) SELECT max(id) AS last, count(*) AS "n!" FROM batch"#, &s.tenant, &s.cursor, batch)
            .fetch_one(&mut *tx)
            .await?;
        match r.last {
            Some(last) => {
                sqlx::query!(
                    "UPDATE storefront_listing_state SET cursor=$2 WHERE tenant=$1",
                    &s.tenant,
                    last
                )
                .execute(&mut *tx)
                .await?
            }
            None => {
                sqlx::query!(
                    "UPDATE storefront_listing_state SET status='sweeping' WHERE tenant=$1",
                    &s.tenant
                )
                .execute(&mut *tx)
                .await?
            }
        };
    } else {
        let pending = sqlx::query_scalar!(
            r#"SELECT EXISTS(SELECT 1 FROM storefront_listing_dirty WHERE tenant=$1) AS "x!""#,
            &s.tenant
        )
        .fetch_one(&mut *tx)
        .await?;
        if !pending {
            let chains: Vec<String> = serde_json::from_value(s.chains).unwrap_or_default();
            let swept = sqlx::query!("DELETE FROM storefront_listing l WHERE l.tenant=$1 AND (l.tenant,l.chain_key,l.product_id) IN (SELECT o.tenant,o.chain_key,o.product_id FROM storefront_listing o WHERE o.tenant=$1 AND (o.projected_at<(SELECT started_at FROM storefront_listing_state WHERE tenant=$1) OR NOT o.chain_key=ANY($2)) LIMIT $3)", &s.tenant, &chains, batch)
                .execute(&mut *tx)
                .await?
                .rows_affected();
            if (swept as i64) < batch {
                sqlx::query!("DELETE FROM storefront_listing_names WHERE tenant=$1 AND NOT chain_key=ANY($2)", &s.tenant, &chains).execute(&mut *tx).await?;
                sqlx::query!("UPDATE storefront_listing_state SET status='ready',ready_at=clock_timestamp(),served_chains=chains WHERE tenant=$1", &s.tenant).execute(&mut *tx).await?;
            }
        }
    }
    tx.commit().await?;
    Ok(true)
}

/// Whether changes of the shop are still waiting to be projected.
pub async fn pending(a: &State, tenant: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM storefront_listing_dirty WHERE tenant=$1) AS "x!""#,
        tenant
    )
    .fetch_one(&a.db)
    .await?)
}

/// The shop with the oldest queued root product.
pub async fn next_dirty(a: &State) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT tenant FROM storefront_listing_dirty ORDER BY queued_at LIMIT 1"
    )
    .fetch_optional(&a.db)
    .await?)
}

/// Takes up to `limit` queued root products of the shop in key order (the primary key bounds the
/// read even while a rebuild queues the whole shop), inside the caller's transaction (a rollback
/// queues them again); `None` when another worker holds them all. Shops are taken oldest first.
pub async fn take_dirty(
    tx: &mut PgConnection,
    tenant: &str,
    limit: i64,
) -> Result<Option<Vec<String>>> {
    let ids = sqlx::query_scalar!("WITH x AS MATERIALIZED (SELECT tenant,product_id FROM storefront_listing_dirty WHERE tenant=$1 FOR UPDATE SKIP LOCKED LIMIT $2) DELETE FROM storefront_listing_dirty d USING x WHERE d.tenant=x.tenant AND d.product_id=x.product_id RETURNING d.product_id", tenant, limit)
        .fetch_all(&mut *tx)
        .await?;
    Ok((!ids.is_empty()).then_some(ids))
}

/// The active root products among `roots` and their active variants.
pub async fn families(
    tx: &mut PgConnection,
    tenant: &str,
    roots: &[String],
) -> Result<Vec<Product>> {
    Ok(sqlx::query_as!(ProductRow, r#"SELECT id,name,category,description,price_decimal AS "price!: Exact",tax_rate_decimal AS "tax_rate!: Exact",stock,revision,list_price_decimal AS "list_price: Exact",regulation_price_decimal AS "regulation_price: Exact",reference_price,advanced_prices,min_purchase,purchase_steps,max_purchase,parent_id,options,media,properties,delivery_days,extra,product_number FROM products WHERE tenant=$1 AND active AND ((id=ANY($2) AND parent_id IS NULL) OR parent_id=ANY($2)) ORDER BY id"#, tenant, roots)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(Product::from)
        .collect())
}

/// Writes the rows of one language chain. `rows` is a JSON array of objects with `id`, `prices`,
/// `price_min`, `price_max`, `available` and `facets`; the texts, categories, channel
/// visibility, creation time and sales are read from the source tables in the same statement.
pub async fn upsert(
    tx: &mut PgConnection,
    tenant: &str,
    chain_key: &str,
    chain: &[String],
    name_keys: &[String],
    text_config: &str,
    rows: &Value,
) -> Result<()> {
    sqlx::query_file!(
        "src/store/listing_upsert.sql",
        tenant,
        chain_key,
        chain,
        name_keys,
        text_config,
        rows
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Records the names of option-value facet keys in one language chain (`{key: name}`); a value
/// two families name differently keeps the name written last.
pub async fn name_values(
    tx: &mut PgConnection,
    tenant: &str,
    chain_key: &str,
    names: &Value,
) -> Result<()> {
    sqlx::query!("INSERT INTO storefront_listing_names(tenant,chain_key,facet_key,name) SELECT $1,$2,key,value FROM jsonb_each_text($3::jsonb) ON CONFLICT (tenant,chain_key,facet_key) DO UPDATE SET name=EXCLUDED.name WHERE storefront_listing_names.name IS DISTINCT FROM EXCLUDED.name", tenant, chain_key, names)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

/// Removes the rows of the given roots that are no longer active root products.
pub async fn remove_missing(
    tx: &mut PgConnection,
    tenant: &str,
    ids: &[String],
    kept: &[String],
) -> Result<()> {
    sqlx::query!(
        "DELETE FROM storefront_listing WHERE tenant=$1 AND product_id=ANY($2) AND NOT product_id=ANY($3)",
        tenant,
        ids,
        kept
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Applies folded order quantities into the sales counts and the bestseller key.
pub async fn apply_sales(
    tx: &mut sqlx::PgConnection,
    sales: &[(String, String, i64)],
) -> Result<u64> {
    if sales.is_empty() {
        return Ok(0);
    }
    let tenants: Vec<String> = sales.iter().map(|s| s.0.clone()).collect();
    let products: Vec<String> = sales.iter().map(|s| s.1.clone()).collect();
    let units: Vec<i64> = sales.iter().map(|s| s.2).collect();
    Ok(sqlx::query!(
        r#"WITH sums AS (
               SELECT * FROM unnest($1::text[],$2::text[],$3::bigint[]) AS s(tenant,product_id,units)
           ), counted AS (
               INSERT INTO storefront_listing_sales AS x(tenant,product_id,units)
               SELECT tenant,product_id,units FROM sums ORDER BY 1, 2
               ON CONFLICT (tenant,product_id) DO UPDATE SET units=x.units+EXCLUDED.units
               RETURNING x.tenant,x.product_id,x.units
           )
           UPDATE storefront_listing l
           SET sales=c.units
           FROM counted c
           WHERE l.tenant=c.tenant AND l.product_id=c.product_id"#,
        &tenants,
        &products,
        &units
    )
    .execute(&mut *tx)
    .await?
    .rows_affected())
}

/// How a search matches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Matching {
    /// No search.
    None,
    /// The search text is a substring of the effective name and description or an option name.
    Exact,
    /// Exact, or the stemmed words of the search occur (relevance order).
    Relevance,
    /// Product names with words similar to the search (typo tolerance), ordered by similarity.
    Fuzzy,
}

/// A projected read: what to match, filter, sort and where to start.
pub struct ListingQuery<'a> {
    pub tenant: &'a str,
    pub chain_key: &'a str,
    pub channel: &'a str,
    /// The active categories whose products a category page lists (`None`: no category page).
    pub categories: Option<&'a [String]>,
    /// The legacy category text filter.
    pub category: Option<&'a str>,
    pub ids: Option<&'a [String]>,
    pub matching: Matching,
    /// The escaped `%…%` pattern of the lower-cased search.
    pub pattern: Option<&'a str>,
    /// The search text itself (stemmed and fuzzy matching).
    pub search: Option<&'a str>,
    pub text_config: &'a str,
    pub facet_keys: Option<&'a [String]>,
    pub facet_groups: Option<&'a [String]>,
    pub currency: &'a str,
    /// Whether the currency is the pricing currency, whose lowest price is indexed.
    pub pricing_currency: bool,
    pub min_price: Option<&'a str>,
    pub max_price: Option<&'a str>,
    pub available: Option<bool>,
    pub sort: Sort,
    pub cursor: &'a Cursor,
    pub limit: i64,
}

/// The price of a projected row in the query's currency.
fn price(q: &ListingQuery) -> &'static str {
    if q.pricing_currency {
        "s.price_min"
    } else {
        "((s.prices->$10)->>0)::numeric"
    }
}

/// The conditions every read applies; with `facets` false the facet filter is left to the caller.
fn conditions(q: &ListingQuery, facet_filter: bool, price_filter: bool) -> String {
    let price = price(q);
    let mut w = String::from(
        "s.tenant=$1 AND s.chain_key=$2 AND NOT ($3::text=ANY(s.hidden_channels)) AND ($4::text[] IS NULL OR s.category_ids && $4) AND ($5::text IS NULL OR s.category=$5) AND ($6::text[] IS NULL OR s.product_id=ANY($6)) AND ($13::boolean IS NULL OR s.available=$13)",
    );
    w.push_str(match q.matching {
        Matching::None => "",
        Matching::Exact => " AND (s.search_text LIKE $7 OR (s.option_text<>'' AND s.option_text LIKE $7))",
        Matching::Relevance => " AND (s.search_text LIKE $7 OR (s.option_text<>'' AND s.option_text LIKE $7) OR s.document @@ websearch_to_tsquery($17::regconfig,$18))",
        Matching::Fuzzy => " AND $18 <% s.name_sort",
    });
    if price_filter {
        w.push_str(&format!(
            " AND ($11::numeric IS NULL OR {price}>=$11::numeric) AND ($12::numeric IS NULL OR {price}<=$12::numeric)"
        ));
    }
    if facet_filter {
        w.push_str(" AND ($9::text[] IS NULL OR (s.facets && $8 AND NOT EXISTS(SELECT 1 FROM unnest($9::text[]) g WHERE NOT EXISTS(SELECT 1 FROM unnest(s.facets) f WHERE f=ANY($8) AND starts_with(f,g||chr(31))))))");
    }
    w
}

/// The order, keyset condition and cursor key of the page read.
fn ordering(q: &ListingQuery) -> (String, String, String) {
    let price = price(q);
    let rank = match q.matching {
        Matching::Fuzzy => "word_similarity($18,s.name_sort)".to_owned(),
        Matching::Relevance => "ts_rank_cd(s.document,websearch_to_tsquery($17::regconfig,$18))+CASE WHEN s.name_sort LIKE $7 THEN 1 ELSE 0 END".to_owned(),
        _ => "0".to_owned(),
    };
    let keyed = |key: &str, desc: bool, cast: &str| {
        let op = if desc { "<" } else { ">" };
        (
            format!("{key} {},s.product_id", if desc { "DESC" } else { "ASC" }),
            format!(
                " AND ($15::text IS NULL OR {key}{op}$15::{cast} OR ({key}=$15::{cast} AND s.product_id>$16))"
            ),
            format!("({key})::text"),
        )
    };
    match q.sort {
        Sort::Id => (
            "s.product_id".into(),
            " AND s.product_id>$16".into(),
            "NULL::text".into(),
        ),
        Sort::Relevance => (
            format!("{rank} DESC,s.product_id"),
            String::new(),
            "NULL::text".into(),
        ),
        Sort::Newest => keyed("s.created_at", true, "timestamptz"),
        Sort::Bestseller => keyed("s.sales", true, "bigint"),
        Sort::Name => keyed("s.name_sort", false, "text"),
        Sort::PriceAsc => keyed(
            &format!("coalesce({price},'Infinity'::numeric)"),
            false,
            "numeric",
        ),
        Sort::PriceDesc => keyed(
            &format!("coalesce({price},'-Infinity'::numeric)"),
            true,
            "numeric",
        ),
    }
}

/// The cursor parameters ($15 key, $16 id, $19 offset).
fn cursor_params(c: &Cursor) -> (Option<&str>, &str, i64) {
    match c {
        Cursor::Start => (None, "", 0),
        Cursor::Id(id) => (None, id.as_str(), 0),
        Cursor::Key(k, id) => (Some(k.as_str()), id.as_str(), 0),
        Cursor::Offset(n) => (None, "", *n as i64),
    }
}

macro_rules! bind_all {
    ($query:expr, $q:expr) => {{
        let q = $q;
        let (key, after, offset) = cursor_params(q.cursor);
        $query
            .bind(q.tenant)
            .bind(q.chain_key)
            .bind(q.channel)
            .bind(q.categories)
            .bind(q.category)
            .bind(q.ids)
            .bind(q.pattern)
            .bind(q.facet_keys)
            .bind(q.facet_groups)
            .bind(q.currency)
            .bind(q.min_price)
            .bind(q.max_price)
            .bind(q.available)
            .bind(q.limit)
            .bind(key)
            .bind(after)
            .bind(q.text_config)
            .bind(q.search)
            .bind(offset)
    }};
}

/// Runs a listing read: unprepared, so PostgreSQL plans every search for its actual values (a
/// generic plan regressed to a catalog scan for mixed common and rare terms). A fuzzy read lowers
/// the word similarity threshold for its own transaction.
async fn run(
    a: &State,
    sql: String,
    q: &ListingQuery<'_>,
    bounds: &[String],
    sample: i64,
) -> Result<Vec<PgRow>> {
    // dynamic SQL: the sort order, keyset, match mode and price expression are server constants
    // chosen by `Sort`, `Matching` and the currency; request values are bound parameters only.
    let query = bind_all!(sqlx::query(sqlx::AssertSqlSafe(sql)).persistent(false), q)
        .bind(bounds)
        .bind(sample);
    // Public listing reads are marked replica reads: the projection is already bounded-stale, and
    // the replica answers while its lag is within the bound (otherwise a primary snapshot does).
    if q.matching != Matching::Fuzzy {
        return Ok(query.fetch_all(&a.db.replica_reads()).await?);
    }
    // A transposed or mistyped word shares about a third of its trigrams with the right one.
    let mut tx = a.db.begin_replica_read().await?;
    sqlx::query!("SELECT set_config('pg_trgm.word_similarity_threshold','0.3',true) AS set")
        .fetch_one(&mut *tx)
        .await?;
    let rows = query.fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(rows)
}

/// Up to `limit` matching products in the requested order with their cursor keys.
pub async fn select(a: &State, q: &ListingQuery<'_>) -> Result<Vec<ListingHit>> {
    let (order, keyset, key) = ordering(q);
    let sql = format!(
        "SELECT s.product_id,{key} AS key FROM storefront_listing s WHERE {}{keyset} ORDER BY {order} LIMIT $14 OFFSET $19",
        conditions(q, true, true)
    );
    let rows = run(a, sql, q, &[], 0).await?;
    Ok(rows
        .iter()
        .map(|r| ListingHit {
            id: r.get("product_id"),
            key: r.get("key"),
        })
        .collect())
}

/// Counted facets of at most `sample` matching products (the first ones the scan finds):
/// `(kind, key, count)` rows where kind is `f` (facet value; values of a selected group are
/// counted as if that group were not selected), `n` (products read, `sample` + 1 when more match),
/// `t` (matching products among them), `a` (available among them), `p` (lowest price in key,
/// highest in `max`, ignoring the price filter) and `b` (price bucket index in key).
pub async fn facets(
    a: &State,
    q: &ListingQuery<'_>,
    bounds: &[String],
    sample: i64,
) -> Result<Vec<(String, Option<String>, Option<String>, i64)>> {
    let price = price(q);
    let sql = format!(
        "WITH m AS (SELECT s.facets,s.available,{price} AS price,($11::numeric IS NULL OR {price}>=$11::numeric) AND ($12::numeric IS NULL OR {price}<=$12::numeric) AS pp,CASE WHEN $9::text[] IS NULL THEN 0 ELSE (SELECT coalesce(bit_or(1<<(array_position($9::text[],g)-1)),0) FROM unnest($9::text[]) g WHERE EXISTS(SELECT 1 FROM unnest(s.facets) f WHERE f=ANY($8) AND starts_with(f,g||chr(31)))) END AS mask FROM storefront_listing s WHERE {} LIMIT $21+1), full_mask AS (SELECT CASE WHEN $9::text[] IS NULL THEN 0 ELSE (1<<cardinality($9::text[]))-1 END AS v) \
         SELECT 'f' AS kind,f AS key,NULL::text AS max,count(*) AS n FROM m CROSS JOIN full_mask fm CROSS JOIN LATERAL unnest(m.facets) f WHERE m.pp AND (m.mask|coalesce(1<<(array_position($9::text[],split_part(f,chr(31),1)||chr(31)||split_part(f,chr(31),2))-1),0))=fm.v GROUP BY f \
         UNION ALL SELECT 'n',NULL,NULL,count(*) FROM m \
         UNION ALL SELECT 't',NULL,NULL,count(*) FROM m,full_mask fm WHERE m.pp AND m.mask=fm.v \
         UNION ALL SELECT 'a',NULL,NULL,count(*) FROM m,full_mask fm WHERE m.pp AND m.mask=fm.v AND m.available \
         UNION ALL SELECT 'p',min(m.price)::text,max(m.price)::text,count(m.price) FROM m,full_mask fm WHERE m.mask=fm.v \
         UNION ALL SELECT 'b',width_bucket(m.price,$20::numeric[])::text,NULL,count(*) FROM m,full_mask fm WHERE m.mask=fm.v AND m.price IS NOT NULL GROUP BY 2",
        conditions(q, false, false)
    );
    let rows = run(a, sql, q, bounds, sample).await?;
    Ok(rows
        .iter()
        .map(|r| (r.get("kind"), r.get("key"), r.get("max"), r.get("n")))
        .collect())
}

/// The recorded names of the given option-value facet keys in one language chain.
pub async fn facet_names(
    a: &State,
    tenant: &str,
    chain_key: &str,
    keys: &[String],
) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query!(
        "SELECT facet_key,name FROM storefront_listing_names WHERE tenant=$1 AND chain_key=$2 AND facet_key=ANY($3)",
        tenant,
        chain_key,
        keys
    )
    .fetch_all(&a.db.replica_reads())
    .await?
    .into_iter()
    .map(|r| (r.facet_key, r.name))
    .collect())
}

/// The active categories a category page lists: the category and, unless it hides nested
/// products, its descendants reachable through active categories. `None` when the page or one of
/// them selects products by a saved fact query, which only the live read answers.
pub async fn category_scope(a: &State, tenant: &str, id: &str) -> Result<Option<Vec<String>>> {
    let r = sqlx::query!(r#"WITH RECURSIVE tree AS (
 SELECT id,data FROM categories WHERE tenant=$1 AND id=$2 AND data->>'active'='true'
 UNION ALL SELECT c.id,c.data FROM categories c JOIN tree p ON c.parent_id=p.id
 WHERE c.tenant=$1 AND c.data->>'active'='true' AND coalesce((SELECT data->>'displayNestedProducts' FROM categories WHERE tenant=$1 AND id=$2),'true')='true'
) SELECT coalesce(array_agg(id),'{}') AS "ids!", coalesce(bool_or(data->>'type'='page' AND data ? 'graphQuery'),false) AS "graph!" FROM tree"#, tenant, id)
        .fetch_one(&a.db.replica_reads())
        .await?;
    Ok((!r.graph).then_some(r.ids))
}

#[cfg(test)]
mod tests {
    #[test]
    fn facet_separator_is_the_sql_chr_31() {
        assert_eq!(crate::domain::listing::SEP as u32, 31);
    }
}
