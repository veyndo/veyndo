//! Staged catalogue imports: the worker validates uploaded rows with the product editor's own rules in bounded batches, then publishes approved rows set-based through the catalogue owner, resumable after a crash and taking turns with other shops' imports.
use crate::store::catalog_imports::{self as db, Job, Row, Verdict};
use crate::types::events::{CatalogImportProgressed, ProductSaved};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::{HashMap, HashSet};
use veyndo_catalog::store::{channels, product_bulk, product_edit};
use veyndo_catalog::types::product_edit::Edit;
use veyndo_core::{Error, Result, State, StatusCode, bad, uid};
use veyndo_marketing::domain::metadata::validate as validate_metadata;
use veyndo_marketing::store::channel_ids;
use veyndo_pricing::service::conversion::validate_prices;
use veyndo_runtime::tenant_scope::{self, Scope};
use veyndo_shop::Settings;
use veyndo_shop::domain::defaults::decode;
use veyndo_shop::domain::legal_product::validate_product;

/// Rows one validation step checks.
pub const VALIDATE_BATCH: i64 = 1_000;
/// Rows one publication step writes in one transaction.
pub const PUBLISH_BATCH: i64 = 500;
/// Rows one upload request may stage.
pub const UPLOAD_LIMIT: usize = 1_000;
/// How many steps in a row may fail before the import ends; with the growing pauses about three hours.
const MAX_ATTEMPTS: i32 = 10;
/// The pause after the first failed step; every further one doubles it up to an hour.
const FIRST_PAUSE_SECONDS: f64 = 30.0;
const LONGEST_PAUSE_SECONDS: f64 = 3_600.0;

/// A row's fields after the editor's checks, ready for the set-based write.
pub struct Checked {
    pub product: product_bulk::NewProduct,
    pub cross_selling: Vec<String>,
}

/// Checks one row exactly as the product editor checks a new product, without database reads.
pub fn check(settings: &Settings, payload: &Value) -> Result<Checked> {
    let mut payload = payload.clone();
    if let Some(map) = payload.as_object_mut() {
        map.entry("revision").or_insert(json!(0));
    }
    let mut edit: Edit =
        serde_json::from_value(payload).map_err(|_| bad("Invalid product metadata"))?;
    if edit.revision != 0 {
        return Err(bad("New product revision must be zero"));
    }
    let id = edit
        ._id
        .clone()
        .filter(|id| !id.is_empty())
        .ok_or(bad("Product ID required"))?;
    if edit.extra.price_currency.is_none() {
        edit.extra.price_currency = Some(settings.currencies.base_currency.clone());
    }
    if edit
        .extra
        .price_currency
        .as_ref()
        .is_some_and(|c| !settings.currencies.definitions.iter().any(|d| &d.code == c))
    {
        return Err(bad("Product price currency is not configured"));
    }
    validate_prices(&edit.extra.currency_prices, &settings.currencies)?;
    let languages = settings.languages();
    edit.validate_translations(languages)?;
    validate_product(&edit.extra.compliance, settings)?;
    let (name, description) = edit.main_text(languages)?;
    edit.validate_metadata(languages, |tax| settings.taxes.iter().any(|t| t.id == tax))?;
    validate_metadata("products", &edit.extra.automation)?;
    edit.validate_fields(languages)?;
    let catalog = edit
        .catalog
        .take()
        .ok_or(bad("New product catalog fields required"))?;
    let fields = edit
        .commerce
        .take()
        .ok_or(bad("Imported product commerce fields required"))?;
    if catalog.parent_id.is_some() && catalog.options.is_empty() {
        return Err(bad("Variant parent and options required"));
    }
    if catalog.parent_id.as_deref() == Some(id.as_str()) {
        return Err(bad("A product cannot be its own variant parent"));
    }
    if edit.extra.cross_selling.iter().any(|p| p == &id) {
        return Err(bad("Invalid cross-selling product"));
    }
    // A missing automation document becomes an object, as in the editor.
    veyndo_core::document::merge(
        &mut edit.extra.automation,
        json!({ "categoryIds": catalog.category_ids }),
    )?;
    let mut translations = Vec::new();
    for (key, text) in edit.translations {
        let locale = languages.locale(&key).ok_or(bad("Unsupported locale"))?;
        translations.push((locale.to_owned(), text.name, text.description));
    }
    let cross_selling = edit.extra.cross_selling.clone();
    Ok(Checked {
        product: product_bulk::NewProduct {
            id,
            parent_id: catalog.parent_id,
            name,
            description,
            price: fields.price.to_string(),
            tax_rate: fields.tax_rate.to_string(),
            list_price: fields.list_price.map(|p| p.to_string()),
            regulation_price: fields.regulation_price.map(|p| p.to_string()),
            reference_price: fields.reference_price.as_ref().map(|p| json!(p)),
            stock: fields.stock.unwrap_or(0),
            advanced_prices: json!(fields.advanced_prices),
            min_purchase: fields.min_purchase as i32,
            purchase_steps: fields.purchase_steps as i32,
            max_purchase: fields.max_purchase.map(|n| n as i32),
            options: json!(catalog.options),
            media: fields.media,
            properties: json!(fields.properties),
            delivery_days: fields.delivery_days,
            extra: json!(edit.extra),
            active: catalog.active,
            product_number: catalog.product_number,
            translations,
            category_ids: catalog.category_ids,
            sales_channel_ids: catalog.sales_channel_ids,
        },
        cross_selling,
    })
}

/// A batch of rows after its checks.
struct Judged {
    kept: Vec<(i32, Checked)>,
    rejected: Vec<Verdict>,
    /// All sales channels of the shop, as soon as one row names the channels it is sold in; publication holds them.
    channels: Vec<String>,
}

/// The sales channels a row names that the shop does not have, as the merchant reads them.
fn channel_error(named: &[String], known: &[String]) -> Option<String> {
    if named.len() > 100 {
        return Some("Too many product sales channels".to_owned());
    }
    let unknown: Vec<&str> = named
        .iter()
        .filter(|id| !known.contains(id))
        .take(5)
        .map(String::as_str)
        .collect();
    (!unknown.is_empty()).then(|| format!("Unknown product sales channel: {}", unknown.join(", ")))
}

/// Rows of one batch checked against the shop: IDs, numbers, parents, option combinations,
/// categories, sales channels, cross-selling targets and 3D media. Rows `published_parents` names may
/// use parents that are rows of this import.
async fn judge(
    tx: &mut PgConnection,
    job: &Job,
    settings: &Settings,
    rows: &[Row],
    staged_parents: bool,
) -> Result<Judged> {
    let t = &job.tenant;
    let mut ok = Vec::new();
    let mut rejected = Vec::new();
    for row in rows {
        match check(settings, &row.payload) {
            Ok(c) => ok.push((row.row_no, c)),
            Err(e) => rejected.push(Verdict {
                row_no: row.row_no,
                errors: Some(vec![e.1]),
            }),
        }
    }
    let ids: Vec<String> = ok.iter().map(|(_, c)| c.product.id.clone()).collect();
    let numbers: Vec<String> = ok
        .iter()
        .map(|(_, c)| c.product.product_number.clone())
        .collect();
    let parents: Vec<String> = ok
        .iter()
        .filter_map(|(_, c)| c.product.parent_id.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let categories: Vec<String> = ok
        .iter()
        .flat_map(|(_, c)| c.product.category_ids.iter().cloned())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let targets: Vec<String> = ok
        .iter()
        .flat_map(|(_, c)| c.cross_selling.iter().cloned())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let existing: HashSet<String> = product_bulk::existing(tx, t, &ids)
        .await?
        .into_iter()
        .collect();
    let taken: HashSet<String> = product_bulk::numbers_taken(tx, t, &numbers)
        .await?
        .into_iter()
        .collect();
    let mut known_parents: HashSet<String> = product_bulk::main_products(tx, t, &parents)
        .await?
        .into_iter()
        .collect();
    if staged_parents {
        known_parents.extend(db::staged_parents(tx, t, &job.id, &parents).await?);
    }
    let known_categories: HashSet<String> = product_bulk::categories(tx, t, &categories)
        .await?
        .into_iter()
        .collect();
    let known_targets: HashSet<String> = product_bulk::existing(tx, t, &targets)
        .await?
        .into_iter()
        .collect();
    let named = ok
        .iter()
        .any(|(_, c)| c.product.sales_channel_ids.is_some());
    let channels = match (named, staged_parents) {
        (false, _) => Vec::new(),
        (true, true) => channel_ids::ids(&mut *tx, t).await?,
        (true, false) => channels::lock_all(tx, t).await?,
    };
    let variants = json!(
        ok.iter()
            .filter(|(_, c)| c.product.parent_id.is_some())
            .map(|(_, c)| json!({"id":c.product.id,"parent_id":c.product.parent_id,"options":c.product.options}))
            .collect::<Vec<_>>()
    );
    let combination_taken: HashSet<String> = product_bulk::variant_options_taken(tx, t, &variants)
        .await?
        .into_iter()
        .collect();
    let mut seen_ids = HashSet::new();
    let mut seen_numbers = HashSet::new();
    let mut seen_combinations = HashSet::new();
    let mut kept = Vec::new();
    for (row_no, c) in ok {
        let p = &c.product;
        let mut errors = Vec::new();
        if existing.contains(&p.id) || !seen_ids.insert(p.id.clone()) {
            errors.push("Product already exists".to_owned());
        }
        if taken.contains(&p.product_number) || !seen_numbers.insert(p.product_number.clone()) {
            errors.push("Product number already exists".to_owned());
        }
        if let Some(parent) = &p.parent_id {
            if !known_parents.contains(parent) {
                errors.push("Variant parent and options required".to_owned());
            }
            if combination_taken.contains(&p.id)
                || !seen_combinations.insert((parent.clone(), p.options.to_string()))
            {
                errors.push("Variant option combination already exists".to_owned());
            }
        }
        if p.category_ids.len() > 100
            || p.category_ids.iter().any(|c| !known_categories.contains(c))
        {
            errors.push("Category unavailable in this shop".to_owned());
        }
        errors.extend(
            p.sales_channel_ids
                .as_deref()
                .and_then(|named| channel_error(named, &channels)),
        );
        if c.cross_selling.iter().any(|t| !known_targets.contains(t)) {
            errors.push("Invalid cross-selling product".to_owned());
        }
        if errors.is_empty()
            && p.media.as_array().is_some_and(|m| !m.is_empty())
            && let Err(e) =
                veyndo_catalog::service::model_media::validate(tx, t, &p.id, &p.media).await
        {
            errors.push(e.1);
        }
        if errors.is_empty() {
            kept.push((row_no, c));
        } else {
            rejected.push(Verdict {
                row_no,
                errors: Some(errors),
            });
        }
    }
    Ok(Judged {
        kept,
        rejected,
        channels,
    })
}

/// The shop settings, shared-locked like the editor does for one save.
async fn settings(tx: &mut PgConnection, tenant: &str) -> Result<Settings> {
    let (data, _) = veyndo_shop::store::workspace::share_settings(tx, tenant).await?;
    decode(data)
}

/// One validation step: the next staged rows get their verdicts; with none left the job is prepared.
async fn validate(a: &State, job: &Job, lease: &str) -> Result<()> {
    let t = &job.tenant;
    let mut tx = a.db.begin().await?;
    if !db::hold(&mut tx, t, &job.id, lease).await? {
        return Ok(());
    }
    let rows = db::next_rows(&mut tx, t, &job.id, "staged", VALIDATE_BATCH).await?;
    if rows.is_empty() {
        tx.commit().await?;
        db::transition(a, t, &job.id, &["validating"], "prepared", None).await?;
        let job = db::get(a, t, &job.id)
            .await?
            .ok_or(bad("Import unavailable"))?;
        let mut tx = a.db.begin().await?;
        announce(&mut tx, &job, "catalog.import.progressed").await?;
        tx.commit().await?;
        return Ok(());
    }
    let settings = settings(&mut tx, t).await?;
    let ids: Vec<String> = rows.iter().filter_map(|r| r.product_id.clone()).collect();
    let numbers: Vec<String> = rows
        .iter()
        .filter_map(|r| r.product_number.clone())
        .collect();
    let (first_id, first_number) = db::first_rows(&mut tx, t, &job.id, &ids, &numbers).await?;
    let first_id: HashMap<String, i32> = first_id.into_iter().collect();
    let first_number: HashMap<String, i32> = first_number.into_iter().collect();
    let duplicate: HashSet<i32> = rows
        .iter()
        .filter(|r| {
            let earlier = |first: &HashMap<String, i32>, key: &Option<String>| {
                key.as_ref()
                    .and_then(|k| first.get(k))
                    .is_some_and(|row| *row < r.row_no)
            };
            earlier(&first_id, &r.product_id) || earlier(&first_number, &r.product_number)
        })
        .map(|r| r.row_no)
        .collect();
    let Judged {
        kept,
        rejected: mut verdicts,
        ..
    } = judge(&mut tx, job, &settings, &rows, true).await?;
    for (row_no, _) in kept {
        verdicts.push(Verdict {
            row_no,
            errors: duplicate
                .contains(&row_no)
                .then(|| vec!["Product ID or number repeats an earlier row".to_owned()]),
        });
    }
    db::judge(&mut tx, t, &job.id, &verdicts).await?;
    tx.commit().await?;
    Ok(())
}

/// One publication step: the next valid rows are created in one transaction with their history
/// batch, events and row removal; with none left the job is published.
async fn publish(a: &State, job: &Job, lease: &str) -> Result<()> {
    let t = &job.tenant;
    let mut tx = a.db.begin().await?;
    if !db::hold(&mut tx, t, &job.id, lease).await? {
        return Ok(());
    }
    let rows = db::next_rows(&mut tx, t, &job.id, "valid", PUBLISH_BATCH).await?;
    if rows.is_empty() {
        tx.commit().await?;
        db::transition(a, t, &job.id, &["publishing"], "published", None).await?;
        let job = db::get(a, t, &job.id)
            .await?
            .ok_or(bad("Import unavailable"))?;
        let mut tx = a.db.begin().await?;
        announce(&mut tx, &job, "catalog.import.completed").await?;
        tx.commit().await?;
        return Ok(());
    }
    // A batch holds main products or variants, never both: variants need their parents committed.
    let mut rows = rows;
    if let Some(first_variant) = rows.iter().position(|r| r.parent_id.is_some())
        && first_variant > 0
    {
        rows.truncate(first_variant);
    }
    let actor = job
        .approved_by
        .as_deref()
        .or(job.actor.as_deref())
        .unwrap_or("");
    db::history_context(&mut tx, actor, &job.id).await?;
    // The editor's per-shop product lock keeps numbers and option combinations unique.
    product_edit::lock_numbers(&mut tx, t).await?;
    let settings = settings(&mut tx, t).await?;
    let Judged {
        kept,
        mut rejected,
        channels,
    } = judge(&mut tx, job, &settings, &rows, false).await?;
    let mut languages = HashMap::new();
    let registries = veyndo_catalog::ports::registries()?;
    let mut products = Vec::with_capacity(kept.len());
    let mut row_of = HashMap::new();
    for (row_no, c) in kept {
        let mut product = c.product;
        let mut texts = Vec::new();
        for (locale, name, description) in product.translations.drain(..) {
            if !languages.contains_key(&locale) {
                let id = registries.language_id(&mut tx, &locale).await?;
                languages.insert(locale.clone(), id);
            }
            // An unregistered locale stores nothing, as in the editor.
            if let Some(Some(language)) = languages.get(&locale) {
                texts.push((language.clone(), name, description));
            }
        }
        product.translations = texts;
        row_of.insert(product.id.clone(), row_no);
        products.push(product);
    }
    let created = product_bulk::create(&mut tx, t, &products, &channels).await?;
    let made: HashSet<&str> = created.iter().map(String::as_str).collect();
    let mut published = Vec::with_capacity(created.len());
    for p in &products {
        let row_no = row_of[&p.id];
        if made.contains(p.id.as_str()) {
            published.push(row_no);
            let saved = ProductSaved {
                product_id: &p.id,
                revision: 1,
            };
            veyndo_core::events::emit_as(&mut *tx, t, "product.created", &saved).await?;
        } else {
            rejected.push(Verdict {
                row_no,
                errors: Some(vec!["Product already exists".to_owned()]),
            });
        }
    }
    db::finish_rows(&mut tx, t, &job.id, &published, &rejected).await?;
    let done = job.rows_published + published.len() as i32;
    let percent = if job.rows_total > 0 {
        (done as i64 * 100 / job.rows_total as i64) as i32
    } else {
        100
    };
    // Progress is announced in steps of five percent of the rows.
    if percent / 5 > job.reported_percent / 5 {
        db::reported(&mut tx, t, &job.id, percent).await?;
        let mut current = job.clone();
        current.rows_published = done;
        current.rows_invalid += rejected.len() as i32;
        announce(&mut tx, &current, "catalog.import.progressed").await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Publishes the job's state and counts as an outbox event.
async fn announce(conn: &mut PgConnection, job: &Job, kind: &str) -> Result<()> {
    let event = CatalogImportProgressed {
        import_id: &job.id,
        state: &job.state,
        rows_total: job.rows_total as i64,
        rows_published: job.rows_published as i64,
        rows_invalid: job.rows_invalid as i64,
    };
    veyndo_core::events::emit_as(conn, &job.tenant, kind, &event).await
}

/// Whether a step that was refused is refused the same way every time: the rows, the approval or the settings have to
/// change first. A conflict, a lock, a limit or a fault of the server may be over at the next attempt.
fn lasting(status: StatusCode) -> bool {
    status.is_client_error()
        && !matches!(
            status,
            StatusCode::REQUEST_TIMEOUT
                | StatusCode::CONFLICT
                | StatusCode::LOCKED
                | StatusCode::TOO_EARLY
                | StatusCode::TOO_MANY_REQUESTS
        )
}

/// The pause before the next attempt after `attempts` steps in a row that failed; `None` when the import ends.
fn pause(status: StatusCode, attempts: i32) -> Option<f64> {
    if lasting(status) || attempts >= MAX_ATTEMPTS {
        return None;
    }
    let doubled = FIRST_PAUSE_SECONDS * 2f64.powi(attempts.max(1) - 1);
    Some(doubled.min(LONGEST_PAUSE_SECONDS))
}

/// Records why a step failed: the job waits for its next attempt, or ends as failed and says so.
async fn failed(a: &State, job: &Job, lease: &str, attempts: i32, error: Error) -> Result<()> {
    let (t, id) = (&job.tenant, &job.id);
    if let Some(seconds) = pause(error.0, attempts) {
        return db::retry_later(a, t, id, lease, &error.1, seconds).await;
    }
    let mut tx = a.db.begin().await?;
    if db::fail(&mut tx, t, id, lease, &error.1).await? {
        let mut ended = job.clone();
        ended.state = "failed".into();
        announce(&mut tx, &ended, "catalog.import.progressed").await?;
    }
    tx.commit().await?;
    Ok(())
}

/// One worker step: advances the runnable job whose turn it is by one bounded batch.
pub async fn once(a: &State) -> Result<bool> {
    let lease = uid();
    let Some((job, attempts)) = db::lease(a, &lease).await? else {
        return Ok(false);
    };
    // The import runs with the shop scope of the merchant who approved (or started) it.
    let scope = match job.approved_by.clone().or(job.actor.clone()) {
        Some(actor) if !actor.is_empty() => Scope::Actor {
            tenant: job.tenant.clone(),
            actor,
        },
        _ => Scope::Tenant(job.tenant.clone()),
    };
    let step = async {
        if attempts > MAX_ATTEMPTS {
            return Err(Error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "The worker stopped every time before it finished a step of this import".into(),
            ));
        }
        match job.state.as_str() {
            "validating" => validate(a, &job, &lease).await,
            _ => publish(a, &job, &lease).await,
        }
    };
    // A step that fails is recorded in a transaction of its own; its rows went back.
    let result = tenant_scope::scoped(scope.clone(), step).await;
    let settle = async {
        match result {
            Ok(()) => db::release(a, &job.tenant, &job.id, &lease).await,
            Err(error) => failed(a, &job, &lease, attempts, error).await,
        }
    };
    tenant_scope::scoped(scope, settle).await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::{MAX_ATTEMPTS, channel_error, check, pause};
    use serde_json::json;
    use veyndo_core::StatusCode;
    use veyndo_shop::Settings;

    #[test]
    fn a_refusal_ends_the_import_at_once_and_a_fault_after_ten_attempts() {
        for lasting in [400, 403, 404, 413, 422] {
            assert_eq!(pause(StatusCode::from_u16(lasting).unwrap(), 1), None);
        }
        for passing in [408, 409, 423, 429, 500, 502, 503] {
            let status = StatusCode::from_u16(passing).unwrap();
            assert_eq!(pause(status, 1), Some(30.0), "{passing}");
            assert_eq!(pause(status, 3), Some(120.0), "{passing}");
            assert_eq!(pause(status, MAX_ATTEMPTS - 1), Some(3_600.0), "{passing}");
            assert_eq!(pause(status, MAX_ATTEMPTS), None, "{passing}");
            assert_eq!(pause(status, MAX_ATTEMPTS + 1), None, "{passing}");
        }
    }

    #[test]
    fn a_row_names_the_channels_the_shop_does_not_have() {
        let named = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
        let known = named(&["web", "outlet"]);
        assert_eq!(channel_error(&named(&["outlet", "web"]), &known), None);
        assert_eq!(channel_error(&[], &known), None);
        assert_eq!(
            channel_error(&named(&["web", "fair", "kiosk"]), &known).unwrap(),
            "Unknown product sales channel: fair, kiosk"
        );
        assert_eq!(
            channel_error(&vec!["web".to_owned(); 101], &known).unwrap(),
            "Too many product sales channels"
        );
    }

    fn settings() -> Settings {
        veyndo_shop::domain::defaults::decode(
            serde_json::from_str(include_str!("../../../../fixtures/demo-settings.json")).unwrap(),
        )
        .unwrap()
    }

    fn row() -> serde_json::Value {
        json!({"id":"lamp","translations":{"en":{"name":"Lamp","description":"Light"},"de":{"name":"Lampe"}},"extra":{},
            "catalog":{"active":true,"productNumber":"L-1","categoryIds":["c1"]},
            "commerce":{"price":19.99,"taxRate":19,"stock":5,"minPurchase":1,"purchaseSteps":1,"maxPurchase":null,"deliveryDays":2,"listPrice":null,"advancedPrices":[],"media":[],"properties":{}}})
    }

    #[test]
    fn an_import_row_passes_the_editor_rules_and_keeps_exact_prices() {
        let s = settings();
        let main = s.languages().key(&s.main_locale);
        let mut value = row();
        value["translations"] = json!({ main.clone(): {"name":"Lamp","description":"Light"} });
        let checked = check(&s, &value).unwrap();
        assert_eq!(checked.product.price, "19.99");
        assert_eq!(checked.product.stock, 5);
        assert_eq!(checked.product.category_ids, vec!["c1".to_owned()]);
        assert_eq!(
            checked.product.extra["automation"]["categoryIds"],
            json!(["c1"])
        );
    }

    #[test]
    fn rows_without_id_commerce_main_name_or_variant_options_are_rejected() {
        let s = settings();
        let main = s.languages().key(&s.main_locale);
        let base = || {
            let mut v = row();
            v["translations"] = json!({ main.clone(): {"name":"Lamp"} });
            v
        };
        let mut no_id = base();
        no_id.as_object_mut().unwrap().remove("id");
        assert!(check(&s, &no_id).is_err());
        let mut no_commerce = base();
        no_commerce.as_object_mut().unwrap().remove("commerce");
        assert!(check(&s, &no_commerce).is_err());
        let mut no_name = base();
        no_name["translations"] = json!({ main.clone(): {"description":"x"} });
        assert!(check(&s, &no_name).is_err());
        let mut variant = base();
        variant["catalog"]["parentId"] = json!("parent");
        assert!(check(&s, &variant).is_err());
        variant["catalog"]["options"] = json!({"size":"M"});
        assert!(check(&s, &variant).is_ok());
        let mut own = base();
        own["catalog"]["parentId"] = json!("lamp");
        own["catalog"]["options"] = json!({"size":"M"});
        assert!(check(&s, &own).is_err());
        let mut stale = base();
        stale["revision"] = json!(3);
        assert!(check(&s, &stale).is_err());
        let mut negative = base();
        negative["commerce"]["stock"] = json!(-1);
        assert!(check(&s, &negative).is_err());
    }
}
