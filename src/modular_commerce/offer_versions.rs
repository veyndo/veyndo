//! The offers a shop published: which version is on sale, a new version with other prices, terms or texts, and the end of a sale.
//!
//! The kernel keeps every version. A quote and an agreement stay on the version they were made on; the cart, the storefront
//! and an agreement a merchant binds use the one that is on sale. HTTP, MCP and Studio call the same functions.
use super::by_offer::{self, Use};
use super::offer_texts::{self, Reader, TRANSLATIONS, Texts};
use super::sale::{self, AccessTerms, OnSale};
use super::sellable::{self, Missing};
use super::sold::{self, Sales};
use super::{BusinessModelRef, internal, map_kernel_err, publish_stored_model, shop_settings};
use crate::foundation::{App, merchant};
use crate::localization::language_context;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_catalog::store::references::{known_ids, names as product_names};
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Error, Result, bad, conflict};
use veyndo_kernel::binding::OfferVersion;
use veyndo_kernel::eis::PRICE_KEYS;
use veyndo_kernel::store::{OfferTerms, PgKernelStore};
use veyndo_orders::store::commerce_models::{StoredModelDefinition, list_model_definitions};
use veyndo_shop::Settings;
use veyndo_shop::store::settings;

/// The longest time access can run, and the longest one between two parts of an offer.
pub(super) const MAX_DAYS: u32 = 36_500;
const MAX_USES: u32 = 1_000_000;
const MAX_TAX_BPS: u32 = 10_000;

/// What a new version of an offer changes; everything left out stays as it is.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ReviseOffer {
    offer_id: String,
    /// The version the caller saw on sale; nothing for an offer that is withdrawn.
    #[serde(default)]
    expected_version: Option<i32>,
    /// The product that prices a line, by line.
    #[serde(default)]
    price_products: BTreeMap<String, String>,
    /// The price of one unit the offer states itself, for quotes without a cart.
    #[serde(default)]
    unit_minor: Option<i64>,
    #[serde(default)]
    tax_bps: Option<u32>,
    #[serde(default)]
    currency: Option<String>,
    /// How long access runs and how often it can be used, by line.
    #[serde(default)]
    access_terms: BTreeMap<String, AccessTerms>,
    /// The name and the description, by content language.
    #[serde(default)]
    translations: Texts,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct WithdrawOffer {
    offer_id: String,
    #[serde(default)]
    expected_version: Option<i32>,
}

fn composed(row: &StoredModelDefinition) -> bool {
    row.definition.pointer("/values/composedOf").is_some()
}

/// The name of the offer that sells a stored definition: a composition is sold by version, any other model by its name.
fn name_of(row: &StoredModelDefinition) -> String {
    if composed(row) {
        sale::offer_id(&format!("{}@{}", row.model_id, row.version))
    } else {
        sale::offer_id(&row.model_id)
    }
}

/// The definitions a shop sells, each with its offer: the version of a model on sale and every version of a composition.
fn shop_offers<'a>(
    defs: &'a [StoredModelDefinition],
    sales: &Sales,
) -> Vec<(String, &'a StoredModelDefinition)> {
    let mut seen = BTreeSet::new();
    defs.iter()
        .filter(|row| {
            composed(row) || sales.version(defs, &row.model_id).as_ref() == Some(&row.version)
        })
        .map(|row| (name_of(row), row))
        .filter(|(id, _)| seen.insert(id.clone()))
        .collect()
}

/// The versions of several offers, by offer.
async fn versions(
    conn: &mut PgConnection,
    tenant: &str,
    ids: &[String],
) -> Result<BTreeMap<String, Vec<OfferVersion>>> {
    let mut found: BTreeMap<String, Vec<OfferVersion>> = BTreeMap::new();
    for offer in PgKernelStore::versions_of_offers_in_conn(conn, tenant, ids)
        .await
        .map_err(map_kernel_err)?
    {
        found.entry(offer.id.clone()).or_default().push(offer);
    }
    Ok(found)
}

/// Give every model, listed in the version on sale, the offer a buyer has to name with the parameters it states and the
/// name and description the reader understands. A model whose offer was withdrawn is left out.
pub(super) async fn on_sale_only(
    conn: &mut PgConnection,
    tenant: &str,
    defs: &[StoredModelDefinition],
    models: Vec<Value>,
    reader: Reader<'_>,
) -> Result<Vec<Value>> {
    let own: BTreeMap<(&str, &str), String> = defs
        .iter()
        .map(|row| ((row.model_id.as_str(), row.version.as_str()), name_of(row)))
        .collect();
    let name = |model: &Value| {
        let (id, version) = (model.get("id")?.as_str()?, model.get("version")?.as_str()?);
        let own = own.get(&(id, version)).cloned();
        Some(own.unwrap_or_else(|| sale::offer_id(id)))
    };
    let names: Vec<String> = models.iter().filter_map(name).collect();
    let versions = versions(conn, tenant, &names).await?;
    Ok(models
        .into_iter()
        .filter_map(|mut model| {
            let name = name(&model)?;
            let version = match versions.get(&name) {
                None => 1,
                Some(versions) => {
                    let offer = versions.iter().find(|offer| offer.active)?;
                    if let Some(shown) = model.get_mut("parameters").and_then(Value::as_object_mut)
                    {
                        shown.extend(offer.parameters.clone());
                        shown.remove(TRANSLATIONS);
                    }
                    let texts = offer_texts::shown(&offer.parameters, reader);
                    let stated = model.as_object_mut()?;
                    if let Some(name) = texts.name {
                        stated.insert("title".into(), json!(name));
                        // A built-in model without one is called by the vocabulary of the page that shows it.
                        stated.insert("named".into(), json!(true));
                    }
                    stated.insert("description".into(), json!(texts.description));
                    offer.offer_version
                }
            };
            let offer = json!({"id": name, "version": version});
            model.as_object_mut()?.insert("offer".into(), offer);
            Some(model)
        })
        .collect())
}

/// Who reads the offers: the settings of the shop with the language of the request and the languages it falls back to.
struct Shop<'a> {
    settings: &'a Settings,
    locale: &'a str,
    chain: &'a [String],
}

/// What the products of these offers are called for the reader, by the ID or number the offers name them with.
async fn sold_products(
    conn: &mut PgConnection,
    tenant: &str,
    chain: &[String],
    offers: &[&OnSale],
) -> Result<BTreeMap<String, String>> {
    let named: BTreeSet<String> = offers
        .iter()
        .flat_map(|offer| {
            offer
                .lines
                .iter()
                .filter_map(|line| offer.price_product(line))
        })
        .collect();
    let named: Vec<String> = named.into_iter().collect();
    let known = known_ids(&mut *conn, tenant, &named).await?;
    let ids: Vec<String> = known.values().cloned().collect();
    let names = product_names(conn, tenant, chain, &ids).await?;
    Ok(known
        .into_iter()
        .filter_map(|(name, id)| Some((name, names.get(&id)?.clone())))
        .collect())
}

fn summary(
    offer: &OnSale,
    versions: &[OfferVersion],
    shop: &Shop<'_>,
    (products, used): (&BTreeMap<String, String>, &BTreeMap<String, Use>),
    missing: &[Missing],
) -> Value {
    // A product the offers of the shop do not know is none the merchant decided on.
    let alone =
        |name: &String| (used.values()).any(|used| used.names.contains(name) && used.alone());
    let active = &shop.settings.active_business_models;
    let texts = offer_texts::shown(
        offer.parameters(),
        Reader {
            locale: shop.locale,
            main: &shop.settings.main_locale,
        },
    );
    let on_sale = versions.is_empty() || versions.iter().any(|version| version.active);
    let composition = offer.composition.as_ref();
    let state = if !on_sale {
        "withdrawn"
    } else if composition.is_some_and(|lock| !sold::sells(active, &lock.model_id, &lock.version)) {
        "replaced"
    } else {
        "on_sale"
    };
    json!({
        "id": offer.id,
        "modelId": offer.model_id,
        "name": texts.name,
        "description": texts.description,
        "translations": offer_texts::of(offer.parameters()),
        "composition": composition.is_some(),
        "state": state,
        "version": offer.version,
        "currency": offer.currency(),
        "unitMinor": offer.stated_price(),
        "taxBps": offer.stated_tax(),
        "lines": offer.lines.iter().map(|line| {
            let product = offer.price_product(line);
            json!({
                "lineId": line.line_id,
                "commitment": line.commitment,
                "charge": line.charge,
                "resourceType": line.resource_type,
                "productName": product.as_ref().and_then(|id| products.get(id)),
                "soldAlone": product.as_ref().filter(|_| line.commitment != "deliver" && sale::books_time(line)).map(alone),
                "product": product,
                "accessTerms": offer.access(line).unwrap_or_default().spelled_out(),
                "comesLater": offer.comes_later(&line.line_id),
            })
        }).collect::<Vec<_>>(),
        "choices": offer.open.choices,
        "buyable": state == "on_sale" && sellable::buyable(offer, missing),
        "missing": missing,
        "versions": versions.iter().rev().map(|version| json!({
            "version": version.offer_version,
            "model": version.model_lock_id,
            "onSale": version.active,
        })).collect::<Vec<_>>(),
    })
}

/// What an offer sells in its newest version, whether that is on sale or withdrawn.
async fn newest(
    conn: &mut PgConnection,
    tenant: &str,
    (defs, active): (&[StoredModelDefinition], &[BusinessModelRef]),
    id: &str,
    versions: &[OfferVersion],
) -> Result<Option<OnSale>> {
    let shown = versions
        .iter()
        .find(|offer| offer.active)
        .or_else(|| versions.last());
    match shown {
        Some(offer) => sale::of_version(conn, tenant, defs, offer.clone()).await,
        None => OnSale::implied(defs, active, id.to_string()),
    }
}

/// The offers the shop published, each as its newest version sells it, on sale or not, and with all its versions.
pub(super) async fn every_offer(
    conn: &mut PgConnection,
    tenant: &str,
    (defs, active): (&[StoredModelDefinition], &[BusinessModelRef]),
) -> Result<Vec<(OnSale, Vec<OfferVersion>)>> {
    let sales = Sales::read(&mut *conn, tenant, defs, active).await?;
    let names: Vec<String> = shop_offers(defs, &sales)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let mut published = versions(&mut *conn, tenant, &names).await?;
    let mut offers = Vec::new();
    for id in &names {
        let versions = published.remove(id).unwrap_or_default();
        if let Some(offer) = newest(&mut *conn, tenant, (defs, active), id, &versions).await? {
            offers.push((offer, versions));
        }
    }
    Ok(offers)
}

pub(super) async fn list(a: &App, h: &RequestContext, tenant: &str) -> Result<Value> {
    let (settings, _) = shop_settings(&a.core, tenant).await?;
    let (locale, chain) = language_context(a, h).await?;
    let active = &settings.active_business_models;
    let mut tx = a.core.db.begin().await?;
    let defs = list_model_definitions(&mut tx, tenant).await?;
    let shown = every_offer(&mut tx, tenant, (&defs, active)).await?;
    let offers: Vec<&OnSale> = shown.iter().map(|(offer, _)| offer).collect();
    let products = sold_products(&mut tx, tenant, &chain, &offers).await?;
    let used = by_offer::offers(&mut tx, tenant, (&defs, active)).await?;
    let used = by_offer::products(&mut tx, tenant, &used).await?;
    tx.commit().await?;
    let lacking = sellable::lacking(a, h, tenant, &offers).await?;
    let shop = Shop {
        settings: &settings,
        locale: &locale,
        chain: &chain,
    };
    Ok(json!({
        "offers": shown.iter().zip(&lacking).map(|((offer, versions), missing)| summary(offer, versions, &shop, (&products, &used), missing)).collect::<Vec<_>>(),
        "products": used.iter().map(|(id, used)| json!({
            "id": id,
            "offers": used.offers,
            "timed": used.timed(),
            "soldAlone": used.alone(),
        })).collect::<Vec<_>>(),
        "mainLocale": settings.main_locale,
        "locales": settings.locales,
    }))
}

/// The offer a merchant wants to change, with all its versions. A definition of an earlier release is published first, so that
/// its first version stays in the history.
async fn changeable(
    tx: &mut PgConnection,
    tenant: &str,
    (defs, active): (&[StoredModelDefinition], &[BusinessModelRef]),
    stated: &str,
) -> Result<(OnSale, Vec<OfferVersion>)> {
    let id = sale::offer_id(stated);
    let sales = Sales::read(&mut *tx, tenant, defs, active).await?;
    let (_, row) = shop_offers(defs, &sales)
        .into_iter()
        .find(|(name, _)| *name == id)
        .ok_or_else(|| Error(axum::http::StatusCode::NOT_FOUND, "Offer not found".into()))?;
    let names = [id.clone()];
    let mut known = versions(&mut *tx, tenant, &names).await?;
    if known.is_empty() {
        publish_stored_model(&mut *tx, tenant, defs, row).await?;
        known = versions(&mut *tx, tenant, &names).await?;
    }
    let versions = known.remove(&id).unwrap_or_default();
    if versions.is_empty() {
        return Err(conflict(
            "This model was compiled as part of another one; publish it on its own first",
        ));
    }
    let offer = newest(tx, tenant, (defs, active), &id, &versions).await?;
    let offer = offer.ok_or_else(|| conflict("This model has no lines to sell"))?;
    Ok((offer, versions))
}

/// Put the bound products of a request under their IDs, and refuse a line or a product the shop does not have.
async fn bound_products(
    conn: &mut PgConnection,
    tenant: &str,
    offer: &OnSale,
    stated: &BTreeMap<String, String>,
) -> Result<Map<String, Value>> {
    let wanted: Vec<String> = stated.values().cloned().collect();
    let known = known_ids(conn, tenant, &wanted).await?;
    stated
        .iter()
        .map(|(line, product)| {
            let spec = (offer.lines.iter().find(|spec| spec.line_id == *line))
                .ok_or_else(|| bad(format!("This offer has no line '{line}'")))?;
            if offer.comes_later(line) {
                return Err(bad(format!(
                    "'{line}' comes later by itself and is free; it has no price"
                )));
            }
            if spec.resource_type == "catalog_product" && spec.resource_key.is_some() {
                return Err(bad(format!(
                    "The model already names the product of '{line}'"
                )));
            }
            let id = known
                .get(product)
                .ok_or_else(|| bad(format!("Unknown product '{product}'")))?;
            Ok((line.clone(), json!(id)))
        })
        .collect()
}

/// Refuse access terms for a line that grants no access, or outside sensible limits.
fn admit_access(offer: &OnSale, stated: &BTreeMap<String, AccessTerms>) -> Result<()> {
    for (line, terms) in stated {
        if !(offer.lines.iter())
            .any(|spec| spec.line_id == *line && spec.commitment == "grant_access")
        {
            return Err(bad(format!("The line '{line}' grants no access")));
        }
        if !terms.days.is_none_or(|days| (1..=MAX_DAYS).contains(&days))
            || !terms
                .max_uses
                .is_none_or(|uses| (1..=MAX_USES).contains(&uses))
        {
            return Err(bad(format!(
                "Access runs 1 to {MAX_DAYS} days and allows 1 to {MAX_USES} uses"
            )));
        }
    }
    Ok(())
}

/// Merge the stated entries into an object parameter.
fn merge(parameters: &mut BTreeMap<String, Value>, name: &str, stated: Map<String, Value>) {
    if stated.is_empty() {
        return;
    }
    let mut merged = parameters
        .get(name)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    merged.extend(stated);
    parameters.insert(name.into(), Value::Object(merged));
}

/// Set a price field under the name the offer already uses for it.
fn set(parameters: &mut BTreeMap<String, Value>, names: &[&str], usual: &str, value: Value) {
    let name = names
        .iter()
        .find(|name| parameters.contains_key(**name))
        .copied()
        .unwrap_or(usual);
    parameters.insert(name.into(), value);
}

/// Publish the next version of an offer with other prices, terms or texts. Without a change it puts a withdrawn offer back on sale.
pub(super) async fn revise(
    a: &App,
    h: &RequestContext,
    tenant: &str,
    req: ReviseOffer,
) -> Result<Value> {
    let (locale, chain) = language_context(a, h).await?;
    let mut tx = a.core.db.begin().await?;
    let settings = settings::shared(&mut tx, tenant).await?;
    let active = &settings.active_business_models;
    let defs = list_model_definitions(&mut tx, tenant).await?;
    let (offer, versions) = changeable(&mut tx, tenant, (&defs, active), &req.offer_id).await?;
    let on_sale = versions.iter().find(|version| version.active);
    let before = on_sale
        .or_else(|| versions.last())
        .ok_or_else(|| internal("an offer without versions"))?;
    if req.expected_version != on_sale.map(|version| version.offer_version) {
        return Err(conflict("This offer has changed; reload it first"));
    }
    let mut parameters = before.parameters.clone();
    let products = bound_products(&mut tx, tenant, &offer, &req.price_products).await?;
    merge(&mut parameters, "priceProducts", products);
    admit_access(&offer, &req.access_terms)?;
    let access = req
        .access_terms
        .iter()
        .map(|(line, terms)| Ok((line.clone(), json!(offer.restated(line, *terms)?))))
        .collect::<Result<_>>()?;
    merge(&mut parameters, "accessTerms", access);
    if let Some(minor) = req.unit_minor {
        if minor < 1 {
            return Err(bad("The price of an offer is at least 1 minor unit"));
        }
        set(&mut parameters, &PRICE_KEYS, "unitMinor", json!(minor));
    }
    if let Some(bps) = req.tax_bps {
        if bps > MAX_TAX_BPS {
            return Err(bad("The tax rate is at most 10000 basis points"));
        }
        set(
            &mut parameters,
            &["taxBps", "taxRateBps"],
            "taxBps",
            json!(bps),
        );
    }
    if let Some(currency) = &req.currency {
        let currency = &settings.currencies.selected(currency)?.code;
        parameters.insert("currency".into(), json!(currency));
    }
    sale::admit_overall_price(&offer.open, &parameters)?;
    offer_texts::state(&mut parameters, &req.translations, settings.languages())?;
    if on_sale.is_some() && parameters == before.parameters {
        return Err(bad("The new version changes nothing"));
    }
    let terms = OfferTerms {
        model_lock_id: &before.model_lock_id,
        parameters,
    };
    PgKernelStore::publish_next_offer_in_conn(
        &mut tx,
        tenant,
        &offer.id,
        req.expected_version,
        terms,
    )
    .await
    .map_err(map_kernel_err)?;
    let shop = Shop {
        settings: &settings,
        locale: &locale,
        chain: &chain,
    };
    finish(a, h, tx, (tenant, &offer.id), &defs, &shop).await
}

/// End the sale of an offer. Quotes on it stay valid until they lapse and agreements stay as they are.
pub(super) async fn withdraw(
    a: &App,
    h: &RequestContext,
    tenant: &str,
    req: WithdrawOffer,
) -> Result<Value> {
    let (locale, chain) = language_context(a, h).await?;
    let mut tx = a.core.db.begin().await?;
    let settings = settings::shared(&mut tx, tenant).await?;
    let active = &settings.active_business_models;
    let defs = list_model_definitions(&mut tx, tenant).await?;
    let (offer, _) = changeable(&mut tx, tenant, (&defs, active), &req.offer_id).await?;
    PgKernelStore::withdraw_offer_in_conn(&mut tx, tenant, &offer.id, req.expected_version)
        .await
        .map_err(map_kernel_err)?;
    let shop = Shop {
        settings: &settings,
        locale: &locale,
        chain: &chain,
    };
    finish(a, h, tx, (tenant, &offer.id), &defs, &shop).await
}

/// Answer with the offer as it is after the change.
async fn finish(
    a: &App,
    h: &RequestContext,
    mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
    (tenant, id): (&str, &str),
    defs: &[StoredModelDefinition],
    shop: &Shop<'_>,
) -> Result<Value> {
    let active = &shop.settings.active_business_models;
    let versions = PgKernelStore::offer_versions_in_conn(&mut tx, tenant, id)
        .await
        .map_err(map_kernel_err)?;
    let offer = newest(&mut tx, tenant, (defs, active), id, &versions)
        .await?
        .ok_or_else(|| internal("a changed offer sells nothing"))?;
    let products = sold_products(&mut tx, tenant, shop.chain, &[&offer]).await?;
    let used = by_offer::offers(&mut tx, tenant, (defs, active)).await?;
    let used = by_offer::products(&mut tx, tenant, &used).await?;
    tx.commit().await?;
    let lacking = sellable::lacking(a, h, tenant, &[&offer]).await?.concat();
    Ok(json!({"offer": summary(&offer, &versions, shop, (&products, &used), &lacking)}))
}

pub(super) async fn list_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let tenant = merchant(&a, &h)?;
    Ok(Json(list(&a, &h, &tenant).await?))
}

pub(super) async fn revise_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<ReviseOffer>,
) -> Result<Json<Value>> {
    let tenant = merchant(&a, &h)?;
    Ok(Json(revise(&a, &h, &tenant, req).await?))
}

pub(super) async fn withdraw_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<WithdrawOffer>,
) -> Result<Json<Value>> {
    let tenant = merchant(&a, &h)?;
    Ok(Json(withdraw(&a, &h, &tenant, req).await?))
}

/// The input of the native operations of published offers.
pub(super) fn schema(name: &str) -> Option<Value> {
    Some(match name {
        "commerce.offers.list" => json!({
            "type": "object",
            "properties": {},
            "additionalProperties": false
        }),
        "commerce.offers.revise" => json!({
            "type": "object",
            "properties": {
                "offerId": {"type": "string", "minLength": 1},
                "expectedVersion": {"type": "integer", "minimum": 1, "description": "The version commerce.offers.list shows on sale; left out for a withdrawn offer."},
                "priceProducts": {"type": "object", "additionalProperties": {"type": "string"}, "description": "The product, by ID or number, whose price a line is sold for."},
                "unitMinor": {"type": "integer", "minimum": 1, "description": "The price of one unit the offer states itself, in minor units; what its products cost together must equal it."},
                "taxBps": {"type": "integer", "minimum": 0, "maximum": 10000},
                "currency": {"type": "string", "pattern": "^[A-Z]{3}$"},
                "accessTerms": {
                    "type": "object",
                    "description": "How long access of a line runs, how often it can be used and whether it outlives its money.",
                    "additionalProperties": {
                        "type": "object",
                        "properties": {
                            "days": {"type": "integer", "minimum": 1},
                            "maxUses": {"type": "integer", "minimum": 1},
                            "afterFullRefund": {"type": "string", "enum": ["stays", "ends"], "description": "What becomes of the access when the whole price is paid back and the order goes on. Left out, it stays as the version on sale says."}
                        },
                        "additionalProperties": false
                    }
                },
                "translations": offer_texts::schema()
            },
            "required": ["offerId"],
            "additionalProperties": false
        }),
        "commerce.offers.withdraw" => json!({
            "type": "object",
            "properties": {
                "offerId": {"type": "string", "minLength": 1},
                "expectedVersion": {"type": "integer", "minimum": 1}
            },
            "required": ["offerId"],
            "additionalProperties": false
        }),
        _ => return None,
    })
}

/// Runs a native operation of published offers on the same functions as its route.
pub(super) async fn invoke(
    a: &App,
    h: &RequestContext,
    t: &str,
    name: &str,
    v: &Value,
) -> Result<Value> {
    let read = |e: serde_json::Error| bad(e.to_string());
    match name {
        "commerce.offers.list" => list(a, h, t).await,
        "commerce.offers.revise" => {
            revise(a, h, t, serde_json::from_value(v.clone()).map_err(read)?).await
        }
        "commerce.offers.withdraw" => {
            withdraw(a, h, t, serde_json::from_value(v.clone()).map_err(read)?).await
        }
        _ => Err(bad("Unknown modular commerce capability")),
    }
}
