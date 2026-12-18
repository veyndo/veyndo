//! The storefront listing projection: the worker that keeps it current from the dirty queue and
//! rebuilds shops in bounded batches, and the projected list, category and search read with
//! facets. Reads fall back to the live queries while a shop's projection is not ready.
use crate::domain::listing::{
    self, Cursor, Facets, PriceBucket, PriceFacet, Sort, available, facet_keys, facet_labels,
    group_facets, name_keys, range, text_config, with_custom_facets,
};
use crate::ports::{ListingConfig, listing_settings};
use crate::store::listing::{self as db, ListingQuery, Matching};
use crate::types::catalog_page::CatalogCriteria;
use crate::types::listing::{ListingExtras, ListingHit};
use serde_json::{Value, json};
use std::collections::HashMap;
use veyndo_core::{Error, Result, State, StatusCode, bad};
use veyndo_pricing::catalog::Product;
use veyndo_pricing::decimal::Decimal;
use veyndo_pricing::service::conversion::product_price;

/// Root products recomputed per transaction, root products queued per rebuild step, and order
/// quantities folded per step.
const BATCH: i64 = 500;
const REBUILD_STEP: i64 = 2_000;
const SALES_STEP: i64 = 5_000;
/// Matching products a facet count reads at most; bounds the work of very common searches.
const FACET_SAMPLE: i64 = 10_000;

/// One round of projection work: a rebuild step, one batch of queued products and one sales fold.
/// Whether anything was done.
pub async fn work_once(a: &State) -> Result<bool> {
    let Some(settings) = listing_settings() else {
        return Ok(false);
    };
    let mut worked = db::advance_build(a, REBUILD_STEP).await?;
    // The shop's configuration is read before the transaction: reading it takes a pool connection
    // of its own, and holding one while waiting for another can starve a small pool.
    if let Some(tenant) = db::next_dirty(a).await? {
        worked = true;
        // A shop whose configuration cannot be read (deleted meanwhile) drops its marks instead of
        // blocking the queue for every other shop.
        let config = if db::state(a, &tenant).await?.is_some() {
            settings
                .listing(&tenant)
                .await
                .inspect_err(|e| eprintln!("listing worker config status={}", e.0.as_u16()))
                .ok()
        } else {
            None
        };
        let mut tx = a.db.begin().await?;
        if let Some(ids) = db::take_dirty(&mut tx, &tenant, BATCH).await? {
            // A shop that was never read from the projection is not projected; its marks are
            // dropped and its first read starts a full rebuild.
            if let Some(config) = &config {
                project(&mut tx, &tenant, &ids, config).await?;
            }
        }
        tx.commit().await?;
    }
    let mut sales_tx = a.db.begin().await?;
    let taken = settings
        .take_product_sales(&mut sales_tx, SALES_STEP)
        .await?;
    if !taken.is_empty() {
        worked = true;
        db::apply_sales(&mut sales_tx, &taken).await?;
    }
    sales_tx.commit().await?;
    Ok(worked)
}

/// The price range of a family in every enabled currency, as `{code: [min, max]}` decimal texts.
fn prices(family: &[&Product], config: &ListingConfig) -> (Value, Option<(Decimal, Decimal)>) {
    let cfg = &config.currencies;
    let mut out = serde_json::Map::new();
    let mut pricing = None;
    for code in &cfg.enabled {
        let Some(d) = cfg.definitions.iter().find(|d| &d.code == code) else {
            continue;
        };
        let converted = family
            .iter()
            .filter_map(|p| product_price(p, cfg, d).ok())
            .collect::<Vec<_>>();
        if let Some((lo, hi)) = range(converted) {
            out.insert(code.clone(), json!([lo.text(), hi.text()]));
            if *code == cfg.pricing_currency {
                pricing = Some((lo, hi));
            }
        }
    }
    (Value::Object(out), pricing)
}

/// The public custom-field facets of the given families, by root product: the shop's product and
/// variant types decide which stored values are public.
async fn custom_facets(
    tx: &mut sqlx::PgConnection,
    tenant: &str,
    roots: &[String],
) -> Result<HashMap<String, Vec<(String, String)>>> {
    let mut out: HashMap<String, Vec<(String, String)>> = HashMap::new();
    let types = veyndo_core::store::custom_types::list(tx, tenant, None)
        .await?
        .into_iter()
        .filter(|t| t.resources.iter().any(|r| r == "product" || r == "variant"))
        .filter_map(|t| {
            serde_json::from_value::<veyndo_core::custom_fields::Definition>(t.definition).ok()
        })
        .filter(|d| d.fields.iter().any(|f| f.public))
        .collect::<Vec<_>>();
    if types.is_empty() {
        return Ok(out);
    }
    for (root, custom) in crate::store::custom_values::family_custom(tx, tenant, roots).await? {
        for d in &types {
            out.entry(root.clone())
                .or_default()
                .extend(d.facets(&custom));
        }
    }
    Ok(out)
}

/// Recomputes the rows of the given root products for every language chain of the shop.
async fn project(
    tx: &mut sqlx::PgConnection,
    tenant: &str,
    ids: &[String],
    config: &ListingConfig,
) -> Result<()> {
    let products = db::families(tx, tenant, ids).await?;
    let mut families: HashMap<&str, Vec<&Product>> = HashMap::new();
    for p in &products {
        let root = p.parent_id.as_deref().unwrap_or(&p.id);
        families.entry(root).or_default().push(p);
    }
    // Only active roots are listed; a variant without its active root is not.
    let roots = products
        .iter()
        .filter(|p| p.parent_id.is_none())
        .collect::<Vec<_>>();
    let custom = custom_facets(tx, tenant, ids).await?;
    let computed = roots
        .iter()
        .map(|root| {
            let family = families.get(root.id.as_str()).cloned().unwrap_or_default();
            let keys = with_custom_facets(
                facet_keys(&family),
                custom.get(root.id.as_str()).map_or(&[][..], Vec::as_slice),
            );
            let (prices, pricing) = prices(&family, config);
            (*root, keys, prices, pricing, available(&family))
        })
        .collect::<Vec<_>>();
    for chain in &config.chains {
        let mut names = serde_json::Map::new();
        let rows = computed
            .iter()
            .map(|(root, keys, prices, pricing, available)| {
                names.extend(facet_labels(root, keys, &chain.locales));
                json!({
                    "id": root.id,
                    "prices": prices,
                    "price_min": pricing.map(|p| p.0.text()),
                    "price_max": pricing.map(|p| p.1.text()),
                    "available": available,
                    "facets": keys,
                })
            })
            .collect::<Vec<_>>();
        let locale = chain.locales.first().map(String::as_str).unwrap_or("");
        db::upsert(
            tx,
            tenant,
            &chain.key,
            &chain.ids,
            &name_keys(&chain.locales),
            text_config(locale),
            &Value::Array(rows),
        )
        .await?;
        if !names.is_empty() {
            db::name_values(tx, tenant, &chain.key, &Value::Object(names)).await?;
        }
    }
    let kept = roots.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
    db::remove_missing(tx, tenant, ids, &kept).await?;
    Ok(())
}

/// Starts a full rebuild of the shop's projection for its current configuration.
pub async fn rebuild(a: &State, tenant: &str) -> Result<()> {
    let settings = listing_settings().ok_or_else(unavailable)?;
    let config = settings.listing(tenant).await?;
    let keys = config
        .chains
        .iter()
        .map(|c| c.key.clone())
        .collect::<Vec<_>>();
    db::rebuild(a, tenant, &config.digest, &keys).await
}

pub fn unavailable() -> Error {
    Error(
        StatusCode::SERVICE_UNAVAILABLE,
        "The storefront listing is being prepared; try again shortly".into(),
    )
}

/// Whether the shop's projection answers a read in `chain`: the chain was completely projected
/// once. A projection for another configuration starts a rebuild; until it ends, reads keep the
/// completely projected chains (prices in converted currencies may lag a rate change).
///
/// With `current` the projection must also have no pending changes, so a read after a write sees
/// it (the live reads answer meanwhile); reads that only the projection answers accept the lag.
pub async fn ready(
    a: &State,
    tenant: &str,
    chain_key: &str,
    current: bool,
) -> Result<Option<ListingConfig>> {
    let Some(settings) = listing_settings() else {
        return Ok(None);
    };
    let config = settings.listing(tenant).await?;
    let state = db::state(a, tenant).await?;
    if state.as_ref().is_none_or(|s| s.digest != config.digest) {
        let keys = config
            .chains
            .iter()
            .map(|c| c.key.clone())
            .collect::<Vec<_>>();
        db::request_rebuild(a, tenant, &config.digest, &keys).await?;
    }
    let usable = state.is_some_and(|s| s.served_chains.iter().any(|c| c == chain_key));
    if !usable || (current && db::pending(a, tenant).await?) {
        return Ok(None);
    }
    Ok(Some(config))
}

/// The `%…%` LIKE pattern of a lower-cased search with its wildcards escaped.
fn pattern(search: &str) -> String {
    format!(
        "%{}%",
        search
            .to_lowercase()
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    )
}

/// The upper bounds of the price buckets: 1, 2, 5, 10, 20, 50 … up to 50 million.
fn bucket_bounds() -> Vec<String> {
    let mut out = vec!["0".to_owned()];
    let mut magnitude: u64 = 1;
    while magnitude <= 10_000_000 {
        for step in [1, 2, 5] {
            out.push((magnitude * step).to_string());
        }
        magnitude *= 10;
    }
    out
}

/// What a projected read needs besides the criteria.
pub struct Projected<'a> {
    pub tenant: &'a str,
    pub chain_key: &'a str,
    pub locale: &'a str,
    pub config: &'a ListingConfig,
    /// Whether the request's currency configuration equals the projected one.
    pub currency_matches: bool,
}

/// One projected page: product IDs in order, the next cursor and the extras.
pub type ProjectedPage = (Vec<String>, Option<String>, ListingExtras);

/// One projected page; `None` when only the live read answers it (a category page that selects
/// products by a saved fact query).
pub async fn page(
    a: &State,
    p: &Projected<'_>,
    criteria: &CatalogCriteria,
) -> Result<Option<ProjectedPage>> {
    let limit = criteria.page_size()?;
    let sort = Sort::parse(criteria.sort.as_deref())?;
    let search = criteria
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if sort == Sort::Relevance && search.is_none() {
        return Err(bad("Relevance sorting needs a search"));
    }
    let prices_used = criteria.min_price.is_some()
        || criteria.max_price.is_some()
        || matches!(sort, Sort::PriceAsc | Sort::PriceDesc);
    if prices_used && !p.currency_matches {
        return Err(bad(
            "Price filters and price sorting are unavailable for this sales channel's currencies",
        ));
    }
    let bound = |v: &Option<String>| -> Result<Option<String>> {
        v.as_deref()
            .map(|s| {
                Decimal::parse(s.trim())
                    .map(|d| d.text())
                    .map_err(|_| bad("Invalid price bound"))
            })
            .transpose()
    };
    let (min_price, max_price) = (bound(&criteria.min_price)?, bound(&criteria.max_price)?);
    let cursor = listing::decode(sort, criteria.after.as_deref())?;
    let categories = match &criteria.category_id {
        Some(id) => match db::category_scope(a, p.tenant, id).await? {
            Some(ids) => Some(ids),
            None => return Ok(None),
        },
        None => None,
    };
    let (keys, groups) =
        listing::filter_keys(&criteria.filters.properties, &criteria.filters.options)?;
    let pat = search.map(pattern);
    let config = text_config(p.locale);
    let matching = match (search, sort) {
        (None, _) => Matching::None,
        (Some(_), Sort::Relevance) => Matching::Relevance,
        (Some(_), _) => Matching::Exact,
    };
    let mut q = ListingQuery {
        tenant: p.tenant,
        chain_key: p.chain_key,
        channel: &criteria.channel_id,
        categories: categories.as_deref(),
        // A category page ignores the legacy category text, as the live category read does.
        category: if criteria.category_id.is_some() {
            None
        } else {
            criteria.category.as_deref().filter(|s| !s.is_empty())
        },
        ids: criteria.product_ids.as_deref(),
        matching,
        pattern: pat.as_deref(),
        search,
        text_config: config,
        facet_keys: (!keys.is_empty()).then_some(keys.as_slice()),
        facet_groups: (!groups.is_empty()).then_some(groups.as_slice()),
        currency: &criteria.currency,
        pricing_currency: criteria.currency == p.config.currencies.pricing_currency,
        min_price: min_price.as_deref(),
        max_price: max_price.as_deref(),
        available: criteria.available,
        sort,
        cursor: &cursor,
        limit: limit as i64 + 1,
    };
    let mut hits = db::select(a, &q).await?;
    let mut mode = search.map(|_| {
        if sort == Sort::Relevance {
            "relevance"
        } else {
            "exact"
        }
    });
    // Typo tolerance in relevance searches: a first page without any match shows similar words
    // instead, one page. The default (ID-ordered) search keeps the exact live semantics.
    let fuzzy = hits.is_empty()
        && sort == Sort::Relevance
        && cursor == Cursor::Start
        && search.is_some_and(|s| s.chars().count() >= 3);
    if fuzzy {
        q.matching = Matching::Fuzzy;
        q.sort = Sort::Relevance;
        q.cursor = &Cursor::Offset(0);
        q.limit = limit as i64;
        hits = db::select(a, &q).await?;
        mode = Some("fuzzy");
    }
    let has_more = !fuzzy && hits.len() > limit;
    hits.truncate(limit);
    let next = if has_more {
        let last: &ListingHit = hits.last().expect("a full page");
        let next = match (sort, &cursor) {
            (Sort::Id, _) => Cursor::Id(last.id.clone()),
            (Sort::Relevance, Cursor::Offset(n)) => Cursor::Offset(n + limit),
            (Sort::Relevance, _) => Cursor::Offset(limit),
            _ => Cursor::Key(last.key.clone().unwrap_or_default(), last.id.clone()),
        };
        listing::encode(sort, &next)
    } else {
        None
    };
    let mut extras = ListingExtras {
        search_mode: mode,
        source: "projection",
        ..Default::default()
    };
    if criteria.facets {
        let (facets, total) = read_facets(a, p, &q, criteria).await?;
        extras.total = total;
        extras.facets = Some(facets);
    }
    Ok(Some((
        hits.into_iter().map(|h| h.id).collect(),
        next,
        extras,
    )))
}

/// The facets of a projected page and, when the facets are complete, the exact total.
async fn read_facets(
    a: &State,
    p: &Projected<'_>,
    q: &ListingQuery<'_>,
    criteria: &CatalogCriteria,
) -> Result<(Facets, Option<i64>)> {
    let bounds = bucket_bounds();
    let rows = db::facets(a, q, &bounds, FACET_SAMPLE).await?;
    let mut counted: Vec<(String, Option<String>, i64)> = vec![];
    let mut total = None;
    let mut read = 0;
    let mut facets = Facets::default();
    let mut price = PriceFacet {
        currency: criteria.currency.clone(),
        ..Default::default()
    };
    for (kind, key, label, n) in rows {
        match kind.as_str() {
            "f" => counted.push((key.unwrap_or_default(), None, n)),
            "n" => read = n,
            "t" => total = Some(n),
            "a" => facets.available = n,
            "p" => {
                price.min = key;
                price.max = label;
            }
            "b" => {
                let i: usize = key.and_then(|k| k.parse().ok()).unwrap_or(0);
                if i >= 1 && i < bounds.len() {
                    price.buckets.push(PriceBucket {
                        from: bounds[i - 1].clone(),
                        to: bounds[i].clone(),
                        count: n,
                    });
                }
            }
            _ => {}
        }
    }
    price
        .buckets
        .sort_by_key(|b| b.from.parse::<u64>().unwrap_or(0));
    // Facets count at most FACET_SAMPLE matching products; beyond that they describe the
    // first ones found and the total stays open (`null`, as for any unbounded count).
    facets.complete = read <= FACET_SAMPLE;
    let total = total.filter(|_| facets.complete);
    let (properties, mut options) = group_facets(counted);
    let shown = options
        .iter()
        .flat_map(|g| {
            g.values
                .iter()
                .map(|v| listing::facet_key('o', &g.name, &v.value))
        })
        .collect::<Vec<_>>();
    if !shown.is_empty() {
        let names: HashMap<String, String> = db::facet_names(a, p.tenant, p.chain_key, &shown)
            .await?
            .into_iter()
            .collect();
        for g in &mut options {
            for v in &mut g.values {
                v.label = names
                    .get(&listing::facet_key('o', &g.name, &v.value))
                    .cloned();
            }
        }
    }
    facets.properties = properties;
    facets.options = options;
    facets.price = p.currency_matches.then_some(price);
    Ok((facets, total))
}

#[cfg(test)]
mod tests {
    use super::{bucket_bounds, pattern};

    #[test]
    fn patterns_escape_wildcards_and_buckets_grow_by_1_2_5() {
        assert_eq!(pattern("50%_A\\b"), "%50\\%\\_a\\\\b%");
        let b = bucket_bounds();
        assert_eq!(&b[..5], &["0", "1", "2", "5", "10"]);
        assert_eq!(b.last().unwrap(), "50000000");
    }
}
