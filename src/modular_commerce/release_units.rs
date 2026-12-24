//! The business model of a shop as release units: the published models with their locks, the offers made on them, the capacity pool definitions and the price rules the shop registered itself. A release publishes them through the native writers. What was sold, booked, measured or stocked on them is never a unit. `docs/model-digests.md` names the value of each unit.
use super::plans::ShopCapabilities;
use super::published::{is_built_in, published_definitions, registry_of};
use super::publishing::store_definitions;
use super::{
    BusinessModelProfile, BusinessModelRef, Error, KernelModelLock, KernelOfferVersion,
    PgKernelStore, RequestContext, Result, bad, build_custom_profile_version, cap_store,
    host_kernel_registry, json, map_kernel_err, order_store, published_model, relations, sale,
    write_pool,
};
use crate::project::{self, Package};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_platform::service::price_rules::{Compiled, PREFIX, registered_name};
use veyndo_core::document::view;
use veyndo_host::composition::{ModelDefinition, ModelEntry};
use veyndo_host::plan::digest;
use veyndo_host::resolved_plan::{AppBinding, BOUND_APPS, bound_apps, parse_bindings};
use veyndo_kernel::eis::store_wasm_evaluator_in_conn;
use veyndo_kernel::store::StoredEvaluator;
use veyndo_kernel::traits::{PortRuntimeKind, VersionedPortId, canonical_sha256};
use veyndo_studio::ports::Sale;

/// Where a refusal states its reason and the model, offer or product it concerns, so that a client can explain it in the
/// reader's language.
fn pointer(reason: &str, name: &str) -> String {
    let name = name.replace('~', "~0").replace('/', "~1");
    format!("/release/{reason}/{name}")
}

fn refused(reason: &str, name: &str, detail: String) -> Error {
    Error::conflict_at(&pointer(reason, name), detail)
}

/// The refusal of a composition, naming the offer it would sell: several can arrive at once, and one refuses them all. If only
/// the subscription plans of the shop stand in its way, the pointer states that as the reason.
pub(super) fn refused_offer(def: &ModelDefinition, mut refusal: Error) -> Error {
    let offer = format!("{}@{}", def.id, def.version);
    refusal.1 = format!(
        "Offer {offer} cannot go on sale in this shop: {}",
        refusal.1
    );
    let refusal = refusal.about(&format!("{MODEL}{offer}"));
    if relations::admit_definition(def, &BTreeSet::new()).is_ok() {
        refusal.at(&pointer("renews", &offer))
    } else {
        refusal
    }
}

const MODEL: &str = "model:";
const OFFER: &str = "offer:";
const POOL: &str = "pool:";
const APP: &str = "app:";
const PRODUCT: &str = "product:";
const PRICE_RULE: &str = "price-rule:";
const SETTINGS: &str = "settings";

/// One published version of a model: the definition as the shop stores it and the lock agreements are made on. A model
/// that only occurs inside others has no lock; one an agent published through the kernel has no definition.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModelUnit {
    id: String,
    version: String,
    digest: String,
    definition: Option<Value>,
    lock: Option<Value>,
}

impl ModelUnit {
    fn name(&self) -> String {
        format!("{}@{}", self.id, self.version)
    }

    fn key(&self) -> String {
        format!("{MODEL}{}", self.name())
    }

    /// The lock agreements on this version are made on.
    fn locked(&self) -> Option<KernelModelLock> {
        serde_json::from_value(self.lock.clone()?).ok()
    }

    /// The model versions this one contains.
    fn contains(&self) -> Vec<String> {
        self.definition
            .clone()
            .and_then(|document| serde_json::from_value::<ModelDefinition>(document).ok())
            .map(|definition| parts(&definition).collect())
            .unwrap_or_default()
    }

    fn value(&self, name: &str) -> Option<&Value> {
        self.definition.as_ref()?.get("values")?.get(name)
    }

    /// The code this version is priced by, as far as it is no part of the host.
    fn priced_by(&self) -> Result<Vec<VersionedPortId>> {
        let pins = self
            .lock
            .as_ref()
            .and_then(|lock| lock.pointer("/definition/parameters/_pinnedPorts"));
        let Some(pins) = pins else {
            return Ok(Vec::new());
        };
        let pins: BTreeMap<String, VersionedPortId> =
            serde_json::from_value(pins.clone()).map_err(|e| bad(e.to_string()))?;
        Ok(pins
            .into_values()
            .filter(|pin| pin.runtime_kind == PortRuntimeKind::WasmComponent)
            .collect())
    }

    /// The units of the price rules the shop registered itself that this version is priced by. An app brings its own.
    fn price_rules(&self) -> impl Iterator<Item = String> {
        let pins = self.priced_by().unwrap_or_default().into_iter();
        pins.filter(|pin| !pin.port_id.starts_with(PREFIX))
            .map(|pin| rule_key(&pin.port_id, &pin.version))
    }

    /// The units of the apps this version is bound to that `shop` does not run in a version it accepts.
    fn stopped(&self, shop: &Selling) -> impl Iterator<Item = String> {
        let apps = self.value(BOUND_APPS).map(parse_bindings);
        let apps = apps.and_then(|apps| apps.ok()).unwrap_or_default();
        let missing = apps.into_iter().filter(|app| !shop.runs(app));
        missing.map(|app| format!("{APP}{}", app.app))
    }

    /// The units of apps, price rules and price products this version cannot be sold without and that `shop` does not have.
    fn lacks(&self, shop: &Selling) -> Vec<String> {
        let products: BTreeMap<String, String> = self
            .value("priceProducts")
            .and_then(|products| serde_json::from_value(products.clone()).ok())
            .unwrap_or_default();
        self.stopped(shop)
            .chain(products.into_values().map(|id| format!("{PRODUCT}{id}")))
            .chain(self.price_rules())
            .filter(|key| !shop.has.contains(key))
            .collect()
    }
}

/// The newest version of an offer.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OfferUnit {
    id: String,
    version: i32,
    model_lock_id: String,
    digest: String,
    parameters: BTreeMap<String, Value>,
    active: bool,
}

impl OfferUnit {
    fn read(value: &Value) -> Result<Self> {
        serde_json::from_value(value.clone()).map_err(|_| bad("Invalid offer"))
    }

    /// The digest of a version that states terms of its own, as the kernel computes it.
    fn content_digest(&self) -> Result<String> {
        canonical_sha256(&(
            &self.id,
            &self.model_lock_id,
            self.version,
            &self.parameters,
        ))
        .map_err(bad)
    }

    /// Whether this offer is `other` or a later version of it.
    fn covers(&self, other: &Self) -> bool {
        self == other
            || (&self.id, &self.model_lock_id) == (&other.id, &other.model_lock_id)
                && self.version > other.version
    }
}

impl From<KernelOfferVersion> for OfferUnit {
    fn from(offer: KernelOfferVersion) -> Self {
        Self {
            id: offer.id,
            version: offer.offer_version,
            model_lock_id: offer.model_lock_id,
            digest: offer.digest,
            parameters: offer.parameters,
            active: offer.active,
        }
    }
}

/// `offer` as it follows the one a shop has. Numbers only go forward, so an earlier price that comes back, or one from a
/// sandbox that counted less, is a new version. The end of a sale is none.
pub(crate) fn next_offer(offer: &Value, live: &Value) -> Result<Value> {
    let (mut next, live) = (OfferUnit::read(offer)?, OfferUnit::read(live)?);
    if (&next.model_lock_id, &next.parameters) == (&live.model_lock_id, &live.parameters)
        && !next.active
    {
        return Ok(json!(OfferUnit {
            active: false,
            ..live
        }));
    }
    next.version = live.version + 1;
    next.digest = next.content_digest()?;
    Ok(json!(next))
}

/// Writes the digest of an offer over what it says now: with the names of inputs when it leaves a shop, with the values of
/// the other shop once they stand in their places.
pub(crate) fn state_digest(offer: &mut Value) -> Result<()> {
    let digest = OfferUnit::read(offer)?.content_digest()?;
    if let Some(fields) = offer.as_object_mut() {
        fields.insert("digest".into(), json!(digest));
    }
    Ok(())
}

/// The code of a price rule the shop registered itself. The text of one version never changes; `active` says whether it
/// takes new quotes.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PriceRuleUnit {
    name: String,
    version: String,
    digest: String,
    source: String,
    unit_schema: Value,
    active: bool,
}

impl PriceRuleUnit {
    /// `None` for a rule of the host or of an installed app.
    fn of(stored: StoredEvaluator) -> Option<Self> {
        #[derive(Default, Deserialize)]
        #[serde(default, rename_all = "camelCase")]
        struct Kept {
            source_wat: String,
        }
        let own = stored.runtime_kind == "wasm" && !stored.port_id.starts_with(PREFIX);
        own.then(|| Self {
            source: view::<Kept>(&stored.metadata).source_wat,
            name: stored.port_id,
            version: stored.version,
            digest: stored.artifact_digest,
            unit_schema: stored.unit_schema,
            active: stored.status == "active",
        })
    }
}

fn rule_key(name: &str, version: &str) -> String {
    format!("{PRICE_RULE}{name}@{version}")
}

/// Reads the units of the shop into `result`.
pub(crate) async fn snapshot(
    conn: &mut PgConnection,
    t: &str,
    result: &mut Map<String, Value>,
) -> Result<()> {
    let stored = order_store::list_model_definitions(conn, t).await?;
    let names: Vec<String> = stored
        .iter()
        .map(|row| format!("{}@{}", row.model_id, row.version))
        .collect();
    let mut models: BTreeMap<String, ModelUnit> = BTreeMap::new();
    for row in stored {
        let unit = ModelUnit {
            id: row.model_id,
            version: row.version,
            digest: row.compiled_digest,
            definition: Some(row.definition),
            lock: None,
        };
        models.insert(unit.name(), unit);
    }
    for document in PgKernelStore::sold_model_locks_in_conn(&mut *conn, t, &names)
        .await
        .map_err(map_kernel_err)?
    {
        let lock: KernelModelLock =
            serde_json::from_value(document.clone()).map_err(|e| bad(e.to_string()))?;
        models
            .entry(format!("{}@{}", lock.model_id, lock.version))
            .or_insert_with(|| ModelUnit {
                id: lock.model_id,
                version: lock.version,
                digest: lock.digest,
                definition: None,
                lock: None,
            })
            .lock = Some(document);
    }
    for (name, unit) in models {
        result.insert(format!("{MODEL}{name}"), json!(unit));
    }
    for offer in live_offers(&mut *conn, t).await? {
        result.insert(format!("{OFFER}{}", offer.id), json!(offer));
    }
    for pool in cap_store::every_pool(&mut *conn, t).await? {
        result.insert(format!("{POOL}{}", pool.resource_key), json!(pool));
    }
    for stored in PgKernelStore::list_evaluators_in_conn(conn, t)
        .await
        .map_err(map_kernel_err)?
    {
        if let Some(rule) = PriceRuleUnit::of(stored) {
            result.insert(rule_key(&rule.name, &rule.version), json!(rule));
        }
    }
    Ok(())
}

async fn live_offers(conn: &mut PgConnection, t: &str) -> Result<Vec<OfferUnit>> {
    Ok(PgKernelStore::latest_offers_in_conn(conn, t)
        .await
        .map_err(map_kernel_err)?
        .into_iter()
        .map(OfferUnit::from)
        .collect())
}

/// The selected units of one kind.
fn selected<T: DeserializeOwned>(keys: &[String], values: &Value, kind: &str) -> Result<Vec<T>> {
    keys.iter()
        .filter(|key| key.starts_with(kind))
        .map(|key| {
            serde_json::from_value(values[key].clone())
                .map_err(|_| bad(format!("Invalid release unit {key}")))
        })
        .collect()
}

/// Publishes the selected units in the shop `t`: price rules and models before the offers that sell them. The definitions
/// are read from the sandbox `stage` they were published in; the units of a package state them themselves.
pub(crate) async fn publish(
    conn: &mut PgConnection,
    (t, stage): (&str, Option<&str>),
    keys: &[String],
    values: &Value,
) -> Result<()> {
    for rule in selected::<PriceRuleUnit>(keys, values, PRICE_RULE)? {
        publish_price_rule(&mut *conn, t, rule).await?;
    }
    let models: Vec<ModelUnit> = selected(keys, values, MODEL)?;
    if !models.is_empty() {
        publish_models(&mut *conn, (t, stage), &models).await?;
    }
    let offers: Vec<OfferUnit> = selected(keys, values, OFFER)?;
    if !offers.is_empty() {
        publish_offers(&mut *conn, t, offers).await?;
    }
    for pool in selected::<cap_store::CapacityPoolRow>(keys, values, POOL)? {
        write_pool(&mut *conn, t, &pool).await?;
    }
    Ok(())
}

/// Registers a price rule of the shop with the code the unit states, and lets it take quotes or not.
async fn publish_price_rule(conn: &mut PgConnection, t: &str, rule: PriceRuleUnit) -> Result<()> {
    crate::apps::price_rules::free_name(&rule.name)?;
    let known = PgKernelStore::evaluator_digest_in_conn(&mut *conn, t, &rule.name, &rule.version)
        .await
        .map_err(map_kernel_err)?;
    if known.is_none() {
        store_wasm_evaluator_in_conn(
            &mut *conn,
            host_kernel_registry(),
            t,
            &rule.name,
            &rule.version,
            &rule.source,
            rule.unit_schema.clone(),
        )
        .await
        .map_err(map_kernel_err)?;
    }
    let stored = PgKernelStore::evaluator_digest_in_conn(&mut *conn, t, &rule.name, &rule.version)
        .await
        .map_err(map_kernel_err)?;
    if stored.as_deref() != Some(rule.digest.as_str()) {
        let name = format!("{}@{}", rule.name, rule.version);
        return Err(refused(
            "code",
            &name,
            format!(
                "Price rule {name} exists with other code than this release brings; give the changed rule a new version"
            ),
        )
        .about(&rule_key(&rule.name, &rule.version)));
    }
    let (name, version) = (&rule.name, &rule.version);
    if rule.active {
        PgKernelStore::reactivate_evaluator_in_conn(conn, t, name, version).await
    } else {
        PgKernelStore::retire_evaluator_in_conn(conn, t, name, version).await
    }
    .map_err(map_kernel_err)
}

/// The model versions a definition contains, in the exact version it was published with.
fn parts(definition: &ModelDefinition) -> impl Iterator<Item = String> + '_ {
    definition.entries.iter().filter_map(|entry| match entry {
        ModelEntry::SubModel {
            model_id, version, ..
        } => Some(format!("{model_id}@{}", version.trim_start_matches('='))),
        ModelEntry::Capability { .. } => None,
    })
}

async fn publish_models(
    conn: &mut PgConnection,
    (t, stage): (&str, Option<&str>),
    models: &[ModelUnit],
) -> Result<()> {
    let chosen: BTreeSet<String> = models
        .iter()
        .filter(|unit| unit.definition.is_some())
        .map(ModelUnit::name)
        .collect();
    let name = |def: &ModelDefinition| format!("{}@{}", def.id, def.version);
    let mut released = match stage {
        Some(stage) => {
            let staged = order_store::list_model_definitions(&mut *conn, stage).await?;
            published_definitions(&staged)?
        }
        None => {
            let stated = models.iter().filter_map(|unit| unit.definition.clone());
            stated
                .map(|definition| {
                    serde_json::from_value(definition).map_err(|e| bad(e.to_string()))
                })
                .collect::<Result<_>>()?
        }
    };
    released.retain(|def| chosen.contains(&name(def)));
    let live = order_store::list_model_definitions(&mut *conn, t).await?;
    let mut known = published_definitions(&live)?;
    known.retain(|def| !chosen.contains(&name(def)));
    let present: BTreeSet<String> = known.iter().map(name).chain(chosen).collect();
    for def in &released {
        if let Some(part) = parts(def).find(|part| !present.contains(part)) {
            let model = name(def);
            return Err(refused(
                "model",
                &part,
                format!(
                    "Business model {model} contains {part}, which is neither live nor part of this release"
                ),
            )
            .about(&format!("{MODEL}{model}")));
        }
    }
    let registry = registry_of(known.iter().chain(&released))?;
    store_definitions(&mut *conn, t, &registry, &released).await?;
    for unit in models {
        let Some(document) = &unit.lock else {
            continue;
        };
        let lock: KernelModelLock =
            serde_json::from_value(document.clone()).map_err(|e| bad(e.to_string()))?;
        if unit.definition.is_some() {
            let compiled = registry
                .compile(&unit.id, &format!("={}", unit.version))
                .map_err(bad)?;
            if compiled.digest != lock.digest {
                let model = unit.name();
                return Err(refused(
                    "version",
                    &model,
                    format!(
                        "Business model {model} does not match the digest it is sold under; publish it in the sandbox as a new version"
                    ),
                )
                .about(&unit.key()));
            }
        }
        veyndo_orders::ports::kernel()?
            .store_model_lock(&mut *conn, t, &lock)
            .await?;
    }
    Ok(())
}

async fn publish_offers(conn: &mut PgConnection, t: &str, offers: Vec<OfferUnit>) -> Result<()> {
    for offer in &offers {
        let key = format!("{OFFER}{}", offer.id);
        match PgKernelStore::get_model_lock_in_conn(&mut *conn, t, &offer.model_lock_id).await {
            Ok(_) => {}
            Err(missing) if missing.code == "validation_error" => {
                return Err(refused(
                    "model",
                    &offer.model_lock_id,
                    format!(
                        "Offer {} sells {}, which is neither live nor part of this release",
                        offer.id, offer.model_lock_id
                    ),
                )
                .about(&key));
            }
            Err(failed) => return Err(map_kernel_err(failed)),
        }
        let other = || {
            refused(
                "version",
                &offer.id,
                format!(
                    "Offer {} version {} is already published in the live shop with other content; publish it in the sandbox as a new version",
                    offer.id, offer.version
                ),
            )
            .about(&key)
        };
        let version = KernelOfferVersion {
            tenant: t.to_owned(),
            id: offer.id.clone(),
            model_lock_id: offer.model_lock_id.clone(),
            offer_version: offer.version,
            digest: offer.digest.clone(),
            parameters: offer.parameters.clone(),
            active: offer.active,
        };
        PgKernelStore::publish_offer_in_conn(&mut *conn, &version)
            .await
            .map_err(|failed| match failed.code.as_str() {
                "conflict" => other(),
                _ => map_kernel_err(failed),
            })?;
        if !offer.active {
            // The sandbox ended the sale, so the version before ends with it.
            PgKernelStore::withdraw_offer_in_conn(&mut *conn, t, &offer.id, None)
                .await
                .map_err(map_kernel_err)?;
        }
        // The kernel keeps a published version as it is, so what is live now decides.
        let live = PgKernelStore::offer_versions_in_conn(&mut *conn, t, &offer.id)
            .await
            .map_err(map_kernel_err)?;
        if live.last().cloned().map(OfferUnit::from).as_ref() != Some(offer) {
            return Err(other());
        }
    }
    Ok(())
}

/// The part of the settings that says which version of a model the shop sells.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SalesSettings {
    active_business_models: Vec<BusinessModelRef>,
}

/// The models a settings document activates.
fn activated(settings: Option<&Value>) -> Vec<BusinessModelRef> {
    settings
        .map(|document| view::<SalesSettings>(document).active_business_models)
        .unwrap_or_default()
}

/// The models, offers, apps and settings of a shop after a release of `keys` with the staged `values`.
fn released(live: &Value, keys: &[String], values: &Value) -> Value {
    let concerns = |key: &str| {
        key == "settings" || [MODEL, OFFER, APP].iter().any(|kind| key.starts_with(kind))
    };
    let kept = live.as_object().into_iter().flatten();
    let new = keys.iter().map(|key| (key, &values[key]));
    kept.chain(new)
        .filter(|(key, _)| concerns(key))
        .map(|(key, unit)| (key.clone(), unit.clone()))
        .collect::<Map<_, _>>()
        .into()
}

fn name_of(model: &BusinessModelRef) -> String {
    format!("{}@{}", model.id, model.version)
}

/// The profile of exactly this version.
fn exact_profile(
    stored: &[order_store::StoredModelDefinition],
    model: &BusinessModelRef,
) -> Option<BusinessModelProfile> {
    published_model(stored, model)
        .map(|(_, profile)| profile)
        .filter(|profile| profile.version == model.version)
}

/// The models on sale in a shop with these units that it can run as it is.
pub(crate) async fn running(
    conn: &mut PgConnection,
    h: &RequestContext,
    t: &str,
    units: &Value,
) -> Result<BTreeSet<String>> {
    let sold = Selling::of(units)?.on_sale();
    if sold.is_empty() {
        return Ok(BTreeSet::new());
    }
    let stored = order_store::list_model_definitions(&mut *conn, t).await?;
    let packages = project::packages_in(conn, t).await?;
    let shop = ShopCapabilities::with_packages(h, &packages);
    let runs = |model: &BusinessModelRef| {
        exact_profile(&stored, model)
            .and_then(|profile| shop.plan(&profile).ok())
            .is_some_and(|plan| plan.missing_bindings().is_empty())
    };
    Ok(sold
        .iter()
        .filter(|model| runs(model))
        .map(name_of)
        .collect())
}

/// Refuses a release that leaves the live shop with a model it cannot sell. `values` holds the staged units, `before` the
/// live ones of before the release and `ran` the models that could run then; everything selected is already written in this
/// transaction.
pub(crate) async fn admit(
    conn: &mut PgConnection,
    h: &RequestContext,
    t: &str,
    keys: &[String],
    values: &Value,
    (before, ran): (&Value, &BTreeSet<String>),
) -> Result<()> {
    let mut activating = Vec::new();
    if keys.iter().any(|key| key == "settings") {
        let old = activated(before.get("settings"));
        activating = activated(values.get("settings"));
        activating.retain(|model| !old.contains(model));
    }
    let models: Vec<ModelUnit> = selected(keys, values, MODEL)?;
    let sold: Vec<&ModelUnit> = models.iter().filter(|unit| unit.lock.is_some()).collect();
    let after = released(before, keys, values);
    if !activating.is_empty() || !sold.is_empty() {
        admit_models(&mut *conn, h, t, &activating, &sold).await?;
        let names = activating
            .iter()
            .map(|model| (name_of(model), SETTINGS.into()));
        let names = names.chain(sold.iter().map(|unit| (unit.name(), unit.key())));
        offered(&mut *conn, t, &names.collect(), values).await?;
    }
    sold_as_named(&Selling::of(before)?, &Selling::of(&after)?)?;
    if ran.is_empty() {
        return Ok(());
    }
    let runs = running(conn, h, t, &after).await?;
    let next = Selling::of(&after)?;
    let still: BTreeSet<String> = next.on_sale().iter().map(name_of).collect();
    match ran
        .iter()
        .find(|name| still.contains(*name) && !runs.contains(*name))
    {
        Some(stopped) => {
            let refusal = refused(
                "app",
                stopped,
                format!(
                    "Business model {stopped} is on sale and could not run after this release, because an app it needs changes; release a version of the model that fits the app too"
                ),
            );
            Err(match next.stopped_by(stopped, keys) {
                Some(app) => refusal.about(&app),
                None => refusal,
            })
        }
        None => Ok(()),
    }
}

/// The settings and the offer of a model have to say the same version, or nobody could buy it. The offer follows what this
/// release names.
fn sold_as_named(before: &Selling, after: &Selling) -> Result<()> {
    let renamed = after.renamed(before);
    let other = after.active.iter().find(|named| {
        !renamed.contains(named.id.as_str())
            && after
                .offered(&named.id)
                .is_some_and(|sold| sold != named.version)
    });
    match other {
        Some(named) => {
            let name = name_of(named);
            Err(refused(
                "sale",
                &name,
                format!(
                    "The settings of the live shop sell {name} and an offer of this release sells another version; release the settings with it"
                ),
            )
            .about(&own_offer(&named.id)))
        }
        None => Ok(()),
    }
}

/// Buyers accept the offer of a model, so a model is released together with the offers the sandbox sells it by. Without
/// them the first order would record an offer of its own that nobody reviewed. A newer version of an offer in the live
/// shop stands. `names` has each model with the unit that puts it on sale.
async fn offered(
    conn: &mut PgConnection,
    t: &str,
    names: &BTreeMap<String, String>,
    values: &Value,
) -> Result<()> {
    let stage = Selling::of(values)?;
    let live = live_offers(conn, t).await?;
    for (name, unit) in names {
        for key in stage.offers_of(&format!("{MODEL}{name}")) {
            let offer: OfferUnit = serde_json::from_value(values[&key].clone())
                .map_err(|_| bad(format!("Invalid release unit {key}")))?;
            if !live.iter().any(|sold| sold.covers(&offer)) {
                return Err(refused(
                    "offer",
                    name,
                    format!(
                        "Business model {name} is sold by offer {}, which is neither live nor part of this release",
                        offer.id
                    ),
                )
                .about(unit));
            }
        }
    }
    Ok(())
}

/// Refuses released and newly sold models that miss a definition, an app, an operation, a price rule or a price product.
async fn admit_models(
    conn: &mut PgConnection,
    h: &RequestContext,
    t: &str,
    activating: &[BusinessModelRef],
    sold: &[&ModelUnit],
) -> Result<()> {
    let stored = order_store::list_model_definitions(&mut *conn, t).await?;
    // Each with the unit that puts it on sale.
    let mut profiles: BTreeMap<String, (String, BusinessModelProfile)> = BTreeMap::new();
    for model in activating {
        let name = name_of(model);
        let profile = exact_profile(&stored, model).ok_or_else(|| {
            refused(
                "model",
                &name,
                format!(
                    "The settings sell business model {name}, which is neither live nor part of this release"
                ),
            )
            .about(SETTINGS)
        })?;
        profiles.insert(name, (SETTINGS.into(), profile));
    }
    for unit in sold {
        let exact = format!("={}", unit.version);
        if let Some(profile) = build_custom_profile_version(&stored, &unit.id, &exact)? {
            profiles.insert(unit.name(), (unit.key(), profile));
        }
    }
    let packages = project::packages_in(&mut *conn, t).await?;
    for unit in sold {
        price_rules(&mut *conn, t, unit, &packages).await?;
    }
    let shop = ShopCapabilities::with_packages(h, &packages);
    for (name, (unit, profile)) in profiles {
        let plan = shop
            .plan(&profile)
            .map_err(|refusal| refusal.at(&pointer("binding", &name)).about(&unit))?;
        let missing = plan.missing_bindings();
        if !missing.is_empty() {
            let missing: Vec<_> = missing.into_iter().collect();
            return Err(refused(
                "binding",
                &name,
                format!(
                    "Business model {name} needs {}, which no module or app of the live shop provides after this release",
                    missing.join(", ")
                ),
            )
            .about(&unit));
        }
        priced_products(&mut *conn, t, &name, &profile)
            .await
            .map_err(|refusal| refusal.about(&unit))?;
    }
    Ok(())
}

/// A price rule a shop registered is code of that shop. The live shop has to know the exact rule a model pins.
async fn price_rules(
    conn: &mut PgConnection,
    t: &str,
    unit: &ModelUnit,
    packages: &[Package],
) -> Result<()> {
    for pin in unit.priced_by()? {
        let known =
            PgKernelStore::evaluator_digest_in_conn(&mut *conn, t, &pin.port_id, &pin.version)
                .await
                .map_err(map_kernel_err)?;
        // The rules of an app released together are registered right after the release.
        let mut brought = false;
        for package in packages.iter().filter(|package| package.active) {
            let app = &package.manifest;
            for rule in &app.price_rules {
                brought |= registered_name(&app.id, rule) == pin.port_id
                    && rule.version == pin.version
                    && Compiled::new(&app.id, rule)?.digest() == pin.digest;
            }
        }
        if known.as_deref() != Some(pin.digest.as_str()) && !brought {
            let model = unit.name();
            return Err(refused(
                "rule",
                &model,
                format!(
                    "Business model {model} is priced by rule {}@{}, which the live shop does not have after this release",
                    pin.port_id, pin.version
                ),
            )
            .about(&unit.key()));
        }
    }
    Ok(())
}

/// The products a composition takes its prices from have to be in the live shop.
async fn priced_products(
    conn: &mut PgConnection,
    t: &str,
    name: &str,
    profile: &BusinessModelProfile,
) -> Result<()> {
    let products: BTreeMap<String, String> = profile
        .parameters
        .get("priceProducts")
        .and_then(|products| serde_json::from_value(products.clone()).ok())
        .unwrap_or_default();
    for product in products.values().collect::<BTreeSet<_>>() {
        if !veyndo_catalog::store::products::exists(&mut *conn, t, product).await? {
            return Err(refused(
                "product",
                name,
                format!(
                    "Business model {name} takes its price from product {product}, which is neither live nor part of this release"
                ),
            ));
        }
    }
    Ok(())
}

/// A version of a model that a change replaces in the live shop, and the agreements that stay on it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Replaced {
    model: String,
    version: String,
    /// Agreements with an obligation that still waits or is due. They keep the terms they were made on.
    open: i64,
}

/// What a reviewer has to know about a change to the business model.
#[derive(Default, Serialize)]
pub(crate) struct Consequences {
    /// The versions this change replaces.
    pub(crate) agreements: Vec<Replaced>,
    /// Other changes of the sandbox that this one cannot be released without.
    pub(crate) needs: Vec<String>,
    /// For a new version: the unit sold now, to compare the new one with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) replaces: Option<Unit>,
}

/// A unit with its value.
#[derive(Serialize)]
pub(crate) struct Unit {
    key: String,
    value: Value,
}

/// The key of the one offer that sells a model which is no composition.
fn own_offer(model: &str) -> String {
    format!("{OFFER}{}", sale::offer_id(model))
}

/// What a business sells, read from its units.
struct Selling {
    /// Every model unit by its key with the id of its lock.
    models: BTreeMap<String, (ModelUnit, Option<String>)>,
    /// The lock each offer sells, by the key of the offer.
    offers: BTreeMap<String, String>,
    /// The keys of the offers that take orders.
    open: BTreeSet<String>,
    active: Vec<BusinessModelRef>,
    /// The version of every active app.
    apps: BTreeMap<String, semver::Version>,
    /// The keys of the products and the price rules.
    has: BTreeSet<String>,
}

/// The part of an app unit that says which version runs.
#[derive(Deserialize)]
struct AppUnit {
    manifest: AppVersion,
    active: bool,
}

#[derive(Deserialize)]
struct AppVersion {
    version: semver::Version,
}

impl Selling {
    fn of(snapshot: &Value) -> Result<Self> {
        let units = snapshot
            .as_object()
            .ok_or_else(|| bad("Invalid snapshot"))?;
        let of_kind = |kind: &'static str| -> Vec<String> {
            let keys = units.keys().filter(|key| key.starts_with(kind));
            keys.cloned().collect()
        };
        let (models, offers) = (of_kind(MODEL), of_kind(OFFER));
        let read: Vec<ModelUnit> = selected(&models, snapshot, MODEL)?;
        let made: Vec<OfferUnit> = selected(&offers, snapshot, OFFER)?;
        Ok(Self {
            models: models
                .into_iter()
                .zip(read)
                .map(|(key, unit)| {
                    let lock = unit.locked().map(|lock| lock.id);
                    (key, (unit, lock))
                })
                .collect(),
            open: offers
                .iter()
                .zip(&made)
                .filter(|(_, offer)| offer.active)
                .map(|(key, _)| key.clone())
                .collect(),
            offers: offers
                .into_iter()
                .zip(made)
                .map(|(key, offer)| (key, offer.model_lock_id))
                .collect(),
            active: activated(units.get("settings")),
            apps: units
                .iter()
                .filter_map(|(key, unit)| {
                    let id = key.strip_prefix(APP)?;
                    let app: AppUnit = serde_json::from_value(unit.clone()).ok()?;
                    app.active.then(|| (id.to_owned(), app.manifest.version))
                })
                .collect(),
            has: of_kind(PRODUCT)
                .into_iter()
                .chain(of_kind(PRICE_RULE))
                .collect(),
        })
    }

    /// Whether the shop has the app active in a version the model accepts.
    fn runs(&self, binding: &AppBinding) -> bool {
        let version = self.apps.get(&binding.app);
        version.is_some_and(|version| {
            semver::VersionReq::parse(&binding.version).is_ok_and(|req| req.matches(version))
        })
    }

    /// The app among `keys` that the version of a model no longer runs with. If the model does not say which one it needs,
    /// it is the only app that changed.
    fn stopped_by(&self, model: &str, keys: &[String]) -> Option<String> {
        let bound = self.models.get(&format!("{MODEL}{model}"));
        let mut bound = bound
            .into_iter()
            .flat_map(|(unit, _)| unit.stopped(self))
            .filter(|app| keys.contains(app));
        bound.next().or_else(|| {
            let mut apps = keys.iter().filter(|key| key.starts_with(APP));
            let only = apps.next().cloned();
            only.filter(|_| apps.next().is_none())
        })
    }

    /// The keys of the offers that sell the model unit `key`.
    fn offers_of(&self, key: &str) -> Vec<String> {
        let lock = self.models.get(key).and_then(|(_, lock)| lock.as_ref());
        let sold = |made: &String| Some(made) == lock;
        let offers = self.offers.iter().filter(|(_, made)| sold(made));
        offers.map(|(offer, _)| offer.clone()).collect()
    }

    /// The published version an agreement was made in. An order that adds lines to a model pins `<version>+<shape>`, and
    /// the version itself can carry build data after a plus sign.
    fn agreed_version(&self, model: &str, pinned: &str) -> String {
        let mut version = pinned;
        while !self
            .models
            .contains_key(&format!("{MODEL}{model}@{version}"))
        {
            match version.rsplit_once('+') {
                Some((shorter, _)) => version = shorter,
                None => break,
            }
        }
        version.to_owned()
    }

    /// The unit of the same kind as `key` that the shop has for this version of the model.
    fn counterpart(&self, key: &str, model: &str, version: &str) -> Option<String> {
        let sold = format!("{MODEL}{model}@{version}");
        let (_, lock) = self.models.get(&sold)?;
        if key.starts_with(MODEL) {
            return Some(sold);
        }
        lock.as_ref()?;
        self.offers_of(&sold).into_iter().next()
    }

    /// The models of which the settings name another version than in `other`, or none any more.
    fn renamed<'a>(&'a self, other: &'a Self) -> BTreeSet<&'a str> {
        let both = self.active.iter().chain(&other.active);
        both.map(|named| named.id.as_str())
            .filter(|model| self.named(model) != other.named(model))
            .collect()
    }

    /// The models the shop sells, each in the version on sale.
    fn on_sale(&self) -> Vec<BusinessModelRef> {
        let own = self.models.values().filter(|(_, lock)| lock.is_some());
        let own = own.map(|(unit, _)| &unit.id);
        let ids: BTreeSet<&String> = self.active.iter().map(|sold| &sold.id).chain(own).collect();
        ids.into_iter()
            .filter_map(|id| {
                Some(BusinessModelRef {
                    id: id.clone(),
                    version: self.version(id)?,
                })
            })
            .collect()
    }

    /// The version the settings name.
    fn named(&self, model: &str) -> Option<&str> {
        let named = self.active.iter().find(|named| named.id == model);
        named.map(|named| named.version.as_str())
    }

    /// The version the one offer of a model sells. Each version of a composition has an offer of its own.
    fn offered(&self, model: &str) -> Option<&str> {
        let lock = self.offers.get(&own_offer(model))?;
        lock.strip_prefix(model)?.strip_prefix('@')
    }

    /// The version of a model the shop sells: the one its settings name, else the one its offer sells, else the highest
    /// published one that is not a pre-release.
    fn version(&self, model: &str) -> Option<String> {
        let sold = self.named(model).or_else(|| self.offered(model));
        sold.map(str::to_owned).or_else(|| {
            self.models
                .values()
                .filter(|(unit, lock)| unit.id == model && lock.is_some())
                .filter_map(|(unit, _)| semver::Version::parse(&unit.version).ok())
                .filter(|version| semver::VersionReq::STAR.matches(version))
                .max()
                .map(|highest| highest.to_string())
        })
    }

    /// The version somebody can order: the one the shop sells, unless every offer of it is switched off.
    fn ordered(&self, model: &str) -> Option<String> {
        let version = self.version(model)?;
        let lock = format!("{model}@{version}");
        let mut offers = self
            .offers
            .iter()
            .filter(|(_, made)| **made == lock)
            .peekable();
        let closed = offers.peek().is_some() && !offers.any(|(key, _)| self.open.contains(key));
        (!closed).then_some(version)
    }
}

/// The models a shop with the units `after` would go on selling in the version a release brought, only because it is the
/// highest: each with the version its offer sold before the release. Whoever chose a version since is heard.
pub(crate) fn sold_again(
    (before, released): (&Value, &Value),
    own: &Value,
    after: &Value,
) -> Result<Vec<(String, String)>> {
    let (then, brought) = (Selling::of(before)?, Selling::of(released)?);
    let (now, next) = (Selling::of(own)?, Selling::of(after)?);
    let took_orders = |model: &str, version: &str| {
        let offers = then.offers_of(&format!("{MODEL}{model}@{version}"));
        offers.iter().any(|offer| then.open.contains(offer))
    };
    Ok(brought
        .on_sale()
        .into_iter()
        .filter_map(|model| {
            let earlier = then.version(&model.id)?;
            let brought = Some(model.version);
            let only_highest = next.named(&model.id).is_none()
                && next.offered(&model.id).is_none()
                && now.version(&model.id) == brought
                && next.version(&model.id) == brought;
            (only_highest && brought.as_ref() != Some(&earlier) && took_orders(&model.id, &earlier))
                .then_some((model.id, earlier))
        })
        .collect())
}

/// The models a shop sells in another version with the units `after`, or on one of both sides only.
pub(crate) fn sales(own: &Value, after: &Value) -> Result<Vec<Sale>> {
    let (now, next) = (Selling::of(own)?, Selling::of(after)?);
    let models: BTreeSet<String> = [&now, &next]
        .into_iter()
        .flat_map(Selling::on_sale)
        .map(|sold| sold.id)
        .collect();
    Ok(models
        .into_iter()
        .filter_map(|model| {
            let (from, to) = (now.ordered(&model), next.ordered(&model));
            (from != to).then_some(Sale { model, from, to })
        })
        .collect())
}

/// A model as a shop with certain units sells it. The version, its price rules and its offer only work together, so whoever
/// compares two shops compares them as one thing.
pub(crate) struct Choice {
    /// The unit of the model, which a built-in one does not have.
    pub model: String,
    /// The price rules and the offers of this version.
    pub sold_by: Vec<String>,
    pub value: Value,
}

/// What a shop with these units sells as `model`; `None` when it has no version of it on sale.
pub(crate) fn choice(units: &Value, model: &str) -> Result<Option<Choice>> {
    let selling = Selling::of(units)?;
    let Some(version) = selling.version(model) else {
        return Ok(None);
    };
    let key = format!("{MODEL}{model}@{version}");
    if is_built_in(model, &version) {
        let value = json!({"model": model, "version": version});
        let sold_by = Vec::new();
        return Ok(Some(Choice {
            model: key,
            sold_by,
            value,
        }));
    }
    let Some((unit, _)) = selling.models.get(&key) else {
        return Ok(None);
    };
    let offers = selling.offers_of(&key);
    if offers.is_empty() && selling.named(model).is_none() {
        return Ok(None);
    }
    let rules: Vec<String> = unit
        .price_rules()
        .filter(|rule| selling.has.contains(rule))
        .collect();
    let made: Vec<Value> = offers
        .iter()
        .map(|offer| {
            let of = |name: &str| units[offer].get(name).cloned();
            json!({"parameters": of("parameters"), "active": of("active")})
        })
        .collect();
    let priced: BTreeMap<&String, Option<&Value>> = rules
        .iter()
        .map(|rule| (rule, units[rule].get("digest")))
        .collect();
    let value = json!({
        "model": model, "version": version, "digest": unit.digest, "priceRules": priced, "offers": made,
    });
    Ok(Some(Choice {
        model: key,
        sold_by: rules.into_iter().chain(offers).collect(),
        value,
    }))
}

/// The models a change concerns, each with the version sold after it, and the units it needs.
#[derive(Default)]
struct Concern {
    models: BTreeMap<String, Option<String>>,
    needs: BTreeSet<String>,
}

impl Concern {
    fn of(key: &str, stage: &Selling, shop: &Selling) -> Option<Self> {
        let mut concern = Self::default();
        if key.starts_with(MODEL) {
            let (unit, _) = stage.models.get(key)?;
            concern
                .models
                .insert(unit.id.clone(), Some(unit.version.clone()));
            let contained = unit.contains().into_iter();
            concern
                .needs
                .extend(contained.map(|part| format!("{MODEL}{part}")));
            concern.needs.extend(stage.offers_of(key));
            concern.needs.extend(unit.lacks(shop));
        } else if key.starts_with(OFFER) {
            let sold = Some(stage.offers.get(key)?);
            let (model, (unit, _)) = stage
                .models
                .iter()
                .find(|(_, (_, lock))| lock.as_ref() == sold)?;
            concern
                .models
                .insert(unit.id.clone(), Some(unit.version.clone()));
            concern.needs.insert(model.clone());
            // The one offer of a model sells the version the settings name.
            if key == own_offer(&unit.id) && stage.named(&unit.id) != shop.named(&unit.id) {
                concern.needs.insert("settings".into());
            }
        } else if key == "settings" {
            for changed in stage.renamed(shop) {
                let version = stage.version(changed);
                if let Some(version) = &version {
                    let model = format!("{MODEL}{changed}@{version}");
                    concern.needs.extend(stage.offers_of(&model));
                    concern.needs.insert(model);
                }
                concern.models.insert(changed.to_owned(), version);
            }
        } else {
            return None;
        }
        Some(concern)
    }
}

/// For each changed key of the business model or the settings: the versions it replaces and the changes it needs.
pub(crate) async fn consequences(
    conn: &mut PgConnection,
    t: &str,
    changed: &[String],
    (staged, live): (&Value, &Value),
) -> Result<BTreeMap<String, Consequences>> {
    let (stage, shop) = (Selling::of(staged)?, Selling::of(live)?);
    let concerns: BTreeMap<&String, Concern> = changed
        .iter()
        .filter_map(|key| Some((key, Concern::of(key, &stage, &shop)?)))
        .collect();
    let ids: BTreeSet<&String> = concerns.values().flat_map(|c| c.models.keys()).collect();
    let ids: Vec<String> = ids.into_iter().cloned().collect();
    let mut open: BTreeMap<(String, String), i64> = BTreeMap::new();
    for row in PgKernelStore::open_agreements_in_conn(conn, t, &ids)
        .await
        .map_err(map_kernel_err)?
    {
        let version = shop.agreed_version(&row.model_id, &row.version);
        *open.entry((row.model_id, version)).or_default() += row.open;
    }
    Ok(concerns
        .into_iter()
        .map(|(key, concern)| {
            let agreements: Vec<Replaced> = concern
                .models
                .into_iter()
                .filter_map(|(model, next)| {
                    let version = shop.version(&model)?;
                    if next.as_ref() == Some(&version) {
                        return None;
                    }
                    let sold = (model, version);
                    let open = open.get(&sold).copied().unwrap_or(0);
                    let (model, version) = sold;
                    Some(Replaced {
                        model,
                        version,
                        open,
                    })
                })
                .collect();
            let mut needs: Vec<String> = concern.needs.into_iter().collect();
            needs.retain(|need| changed.contains(need));
            let new = key != "settings" && live.get(key).is_none();
            let replaces = agreements.first().filter(|_| new).and_then(|sold| {
                let unit = shop.counterpart(key, &sold.model, &sold.version)?;
                let value = live.get(&unit)?.clone();
                Some(Unit { key: unit, value })
            });
            let found = Consequences {
                agreements,
                needs,
                replaces,
            };
            (key.clone(), found)
        })
        .collect())
}

/// A model the shop sells, with what it takes to sell it elsewhere.
pub(crate) struct Sold {
    pub id: String,
    pub version: String,
    pub digest: String,
    /// Whether the settings of the shop name it. Otherwise only its offer sells it.
    pub named: bool,
    /// The unit of the definition. A built-in model has none, because every installation brings it.
    pub unit: Option<String>,
    /// The units this shop sells the model with: its offers, pools, price products and price rules.
    pub needs: BTreeSet<String>,
    pub apps: Vec<AppBinding>,
    /// Capabilities with the version the model asks for.
    pub capabilities: Vec<(String, String)>,
}

/// The models a shop with these units sells: those its settings name and its own ones with an offer that takes orders. The
/// second list names models an agent published through the kernel; they have no definition another shop could check.
pub(crate) async fn sold(
    conn: &mut PgConnection,
    t: &str,
    units: &Value,
) -> Result<(Vec<Sold>, Vec<String>)> {
    let stored = order_store::list_model_definitions(conn, t).await?;
    let selling = Selling::of(units)?;
    let (mut found, mut undefined) = (Vec::new(), Vec::new());
    for model in selling.on_sale() {
        let key = format!("{MODEL}{}", name_of(&model));
        let offers: Vec<String> = selling
            .offers_of(&key)
            .into_iter()
            .filter(|offer| {
                let active = units.get(offer).and_then(|offer| offer.get("active"));
                active == Some(&Value::Bool(true))
            })
            .collect();
        let named = selling.named(&model.id).is_some();
        let built_in = is_built_in(&model.id, &model.version);
        if !named && (built_in || offers.is_empty()) {
            continue;
        }
        let unit = selling.models.get(&key).map(|(unit, _)| unit);
        let defined = unit.filter(|unit| unit.definition.is_some());
        let Some((_, profile)) =
            published_model(&stored, &model).filter(|_| built_in || defined.is_some())
        else {
            undefined.push(key);
            continue;
        };
        let mut needs = BTreeSet::new();
        if !built_in {
            let products = |stated: Option<&Value>| -> Vec<String> {
                let stated: BTreeMap<String, String> = stated
                    .and_then(|products| serde_json::from_value(products.clone()).ok())
                    .unwrap_or_default();
                stated
                    .into_values()
                    .map(|id| format!("{PRODUCT}{id}"))
                    .collect()
            };
            for offer in &offers {
                needs.extend(products(units[offer].pointer("/parameters/priceProducts")));
            }
            needs.extend(products(profile.parameters.get("priceProducts")));
            needs.extend(unit.into_iter().flat_map(ModelUnit::price_rules));
            needs.extend(offers);
            let keys = profile
                .commitments
                .iter()
                .filter_map(|line| line.resource_key.as_ref());
            needs.extend(keys.map(|key| format!("{POOL}{key}")));
            needs.retain(|key| units.get(key).is_some());
        }
        found.push(Sold {
            digest: match defined.filter(|_| !built_in) {
                Some(unit) => unit.digest.clone(),
                None => digest(&profile),
            },
            unit: (!built_in).then_some(key),
            named,
            needs,
            apps: bound_apps(&profile).map_err(bad)?,
            capabilities: profile
                .capabilities
                .into_iter()
                .map(|capability| (capability.id, capability.version))
                .collect(),
            id: model.id,
            version: model.version,
        });
    }
    Ok((found, undefined))
}

/// What a shop with these units has to offer so that the models on sale can run: capabilities and apps with their versions.
pub(crate) async fn requirements(conn: &mut PgConnection, t: &str, units: &Value) -> Result<Value> {
    let stored = order_store::list_model_definitions(conn, t).await?;
    let (mut capabilities, mut apps) = (BTreeSet::new(), BTreeSet::new());
    for model in Selling::of(units)?.on_sale() {
        let Some((_, profile)) = published_model(&stored, &model) else {
            continue;
        };
        for binding in bound_apps(&profile).map_err(bad)? {
            apps.insert((binding.app, binding.version));
        }
        for capability in profile.capabilities {
            capabilities.insert((capability.id, capability.version));
        }
    }
    let listed = |found: BTreeSet<(String, String)>| -> Vec<Value> {
        found
            .into_iter()
            .map(|(id, version)| json!({"id": id, "version": version}))
            .collect()
    };
    Ok(json!({"capabilities": listed(capabilities), "apps": listed(apps)}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(version: &str, price: u32) -> Value {
        json!({
            "id": "fleet", "version": version, "digest": version,
            "definition": {
                "id": "fleet", "version": version, "parameters": {}, "values": {"price": price}, "exports": [],
                "entries": [{"kind": "sub_model", "instanceId": "rental", "modelId": "rental", "version": "=1.0.0"}],
            },
            "lock": {
                "id": format!("fleet@{version}"), "modelId": "fleet", "version": version, "projectLockDigest": "",
                "digest": version, "definition": {"modelId": "fleet", "version": version},
            },
        })
    }

    fn offer(version: &str) -> Value {
        json!({"id": format!("offer:fleet@{version}"), "version": 1, "modelLockId": format!("fleet@{version}"), "digest": "", "parameters": {}, "active": true})
    }

    fn shop(versions: &[&str], sold: Option<&str>) -> Value {
        let mut units = Map::new();
        for (price, version) in versions.iter().enumerate() {
            units.insert(
                format!("model:fleet@{version}"),
                model(version, price as u32),
            );
            units.insert(format!("offer:offer:fleet@{version}"), offer(version));
        }
        let active: Vec<Value> = sold
            .iter()
            .map(|version| json!({"id": "fleet", "version": version}))
            .collect();
        units.insert("settings".into(), json!({"activeBusinessModels": active}));
        Value::Object(units)
    }

    #[test]
    fn a_sale_ends_with_the_last_offer_of_its_version_and_starts_again_with_it() {
        let versions = ["1.0.0", "2.0.0"];
        let closed = |version: &str, sold: Option<&str>| {
            let mut units = shop(&versions, sold);
            units[format!("offer:offer:fleet@{version}")]["active"] = json!(false);
            units
        };
        let told = |own: &Value, after: &Value| -> Value { json!(sales(own, after).unwrap()) };
        let (first, second) = (
            shop(&versions, Some("1.0.0")),
            shop(&versions, Some("2.0.0")),
        );
        assert_eq!(
            told(&second, &first),
            json!([{"model": "fleet", "from": "2.0.0", "to": "1.0.0"}])
        );
        let ended = closed("2.0.0", Some("2.0.0"));
        assert_eq!(
            told(&second, &ended),
            json!([{"model": "fleet", "from": "2.0.0", "to": null}])
        );
        assert_eq!(
            told(&ended, &second),
            json!([{"model": "fleet", "from": null, "to": "2.0.0"}])
        );
        // The offer of a version nobody sells changes nothing for buyers.
        assert_eq!(told(&first, &closed("2.0.0", Some("1.0.0"))), json!([]));
        assert_eq!(told(&second, &closed("2.0.0", None))[0]["to"], json!(null));
    }

    #[test]
    fn the_version_on_sale_is_the_activated_one_otherwise_the_highest() {
        let sold = |shop: &Value| Selling::of(shop).unwrap().version("fleet");
        let versions = ["10.0.0", "9.0.0"];
        assert_eq!(
            sold(&shop(&versions, Some("9.0.0"))).as_deref(),
            Some("9.0.0")
        );
        assert_eq!(sold(&shop(&versions, None)).as_deref(), Some("10.0.0"));
        // The storefront sells a pre-release only when the settings name it.
        let early = ["1.0.0", "2.0.0-rc.1"];
        assert_eq!(sold(&shop(&early, None)).as_deref(), Some("1.0.0"));
        assert_eq!(
            sold(&shop(&early, Some("2.0.0-rc.1"))).as_deref(),
            Some("2.0.0-rc.1")
        );
        assert_eq!(sold(&shop(&[], None)), None);
    }

    #[test]
    fn a_change_names_what_it_replaces_and_what_it_needs() {
        let live = Selling::of(&shop(&["1.0.0"], Some("1.0.0"))).unwrap();
        let stage = Selling::of(&shop(&["1.0.0", "2.0.0"], Some("2.0.0"))).unwrap();
        let (new, made) = ("model:fleet@2.0.0", "offer:offer:fleet@2.0.0");
        let of = |key: &str| {
            let concern = Concern::of(key, &stage, &live).unwrap();
            let needs: Vec<String> = concern.needs.into_iter().collect();
            (concern.models["fleet"].clone(), needs)
        };
        let sold = Some("2.0.0".to_owned());
        let parts = vec!["model:rental@1.0.0".into(), made.into()];
        assert_eq!(of(new), (sold.clone(), parts));
        assert_eq!(of(made), (sold.clone(), vec![new.into()]));
        assert_eq!(of("settings"), (sold, vec![new.into(), made.into()]));
        assert!(Concern::of("pool:bicycle", &stage, &live).is_none());
        assert_eq!(
            live.counterpart(new, "fleet", "1.0.0").as_deref(),
            Some("model:fleet@1.0.0")
        );
        assert_eq!(
            live.counterpart(made, "fleet", "1.0.0").as_deref(),
            Some("offer:offer:fleet@1.0.0")
        );
        assert_eq!(live.counterpart(made, "fleet", "3.0.0"), None);
    }

    /// A shop whose model is no composition, so that one offer sells the version on sale.
    fn plain(versions: &[&str], named: Option<&str>, offered: &str) -> Value {
        let mut units = shop(versions, named);
        let kept = units.as_object_mut().unwrap();
        kept.retain(|key, _| !key.starts_with(OFFER));
        let mut sold = offer(offered);
        sold["id"] = json!("offer:fleet");
        kept.insert(own_offer("fleet"), sold);
        units
    }

    #[test]
    fn the_one_offer_of_a_model_says_what_is_on_sale_unless_the_settings_name_a_version() {
        let sold = |units: &Value| Selling::of(units).unwrap().version("fleet");
        let versions = ["1.0.0", "2.0.0"];
        assert_eq!(
            sold(&plain(&versions, None, "1.0.0")).as_deref(),
            Some("1.0.0")
        );
        assert_eq!(
            sold(&plain(&versions, Some("2.0.0"), "1.0.0")).as_deref(),
            Some("2.0.0")
        );
    }

    #[test]
    fn an_offer_is_released_with_the_settings_that_name_its_version() {
        let live = plain(&["1.0.0"], Some("1.0.0"), "1.0.0");
        let stage = plain(&["1.0.0", "2.0.0"], Some("2.0.0"), "2.0.0");
        let made = own_offer("fleet");
        let (staged, shop) = (Selling::of(&stage).unwrap(), Selling::of(&live).unwrap());
        let needs = Concern::of(&made, &staged, &shop).unwrap().needs;
        assert!(needs.contains("settings") && needs.contains("model:fleet@2.0.0"));
        let release = |keys: &[&str]| {
            let keys: Vec<String> = keys.iter().map(|key| (*key).into()).collect();
            sold_as_named(
                &shop,
                &Selling::of(&released(&live, &keys, &stage)).unwrap(),
            )
        };
        let refused = release(&[&made, "model:fleet@2.0.0"]).unwrap_err();
        assert_eq!(refused.problem()["pointer"], "/release/sale/fleet@1.0.0");
        assert_eq!(refused.unit(), Some(made.as_str()));
        assert!(release(&[&made, "model:fleet@2.0.0", "settings"]).is_ok());
        assert!(release(&["model:fleet@2.0.0"]).is_ok());
    }

    #[test]
    fn the_app_a_model_no_longer_runs_with_is_the_one_it_is_bound_to() {
        let bound = |app: &str| json!([{"app": app, "version": "^2.0.0"}]);
        let app = |version: &str| json!({"manifest": {"version": version}, "active": true});
        let shop = |model: Value| {
            let units = json!({"model:gifts@1.0.0": {"id": "gifts", "version": "1.0.0", "digest": "d", "definition": model, "lock": null},
                "app:cards": app("1.0.0"), "app:notes": app("1.0.0")});
            Selling::of(&units).unwrap()
        };
        let keys = ["app:cards", "app:notes", "settings"].map(String::from);
        let stated = shop(json!({"values": {BOUND_APPS: bound("notes")}}));
        assert_eq!(
            stated.stopped_by("gifts@1.0.0", &keys).as_deref(),
            Some("app:notes")
        );
        assert_eq!(stated.stopped_by("gifts@1.0.0", &keys[2..]), None);
        // Without a name only the one app that changed can be it.
        let silent = shop(json!({"values": {}}));
        assert_eq!(silent.stopped_by("gifts@1.0.0", &keys), None);
        assert_eq!(
            silent.stopped_by("gifts@1.0.0", &keys[1..]).as_deref(),
            Some("app:notes")
        );
    }

    #[test]
    fn settings_that_name_no_version_any_more_keep_what_the_offer_sells() {
        let live = Selling::of(&plain(&["1.0.0", "2.0.0"], Some("1.0.0"), "1.0.0")).unwrap();
        let stage = Selling::of(&plain(&["1.0.0", "2.0.0"], None, "1.0.0")).unwrap();
        let concern = Concern::of("settings", &stage, &live).unwrap();
        assert_eq!(concern.models["fleet"].as_deref(), Some("1.0.0"));
        // A composition is sold in its highest version then.
        let live = Selling::of(&shop(&["1.0.0", "2.0.0"], Some("1.0.0"))).unwrap();
        let stage = Selling::of(&shop(&["1.0.0", "2.0.0"], None)).unwrap();
        let concern = Concern::of("settings", &stage, &live).unwrap();
        assert_eq!(concern.models["fleet"].as_deref(), Some("2.0.0"));
    }

    #[test]
    fn a_release_changes_what_is_on_sale() {
        let sold = |units: &Value| {
            let sold = Selling::of(units).unwrap().on_sale();
            sold.iter().map(name_of).collect::<Vec<_>>()
        };
        let live = shop(&["1.0.0"], None);
        let stage = shop(&["1.0.0", "2.0.0"], Some("1.0.0"));
        let after = |keys: &[&str]| {
            let keys: Vec<String> = keys.iter().map(|key| (*key).into()).collect();
            sold(&released(&live, &keys, &stage))
        };
        assert_eq!(sold(&live), ["fleet@1.0.0"]);
        assert_eq!(after(&["product:bag"]), ["fleet@1.0.0"]);
        assert_eq!(after(&["model:fleet@2.0.0"]), ["fleet@2.0.0"]);
        let named = ["model:fleet@2.0.0", "settings"];
        assert_eq!(after(&named), ["fleet@1.0.0"]);
    }

    #[test]
    fn an_offer_in_the_shop_covers_the_reviewed_one_and_its_earlier_versions() {
        let offer = |version: i32, lock: &str, price: i32| OfferUnit {
            id: "plan".into(),
            version,
            model_lock_id: lock.into(),
            digest: price.to_string(),
            parameters: BTreeMap::from([("unitMinor".into(), json!(price))]),
            active: true,
        };
        let reviewed = offer(2, "plan@2.0.0", 5);
        for (live, covers) in [
            (offer(2, "plan@2.0.0", 5), true),
            (offer(3, "plan@2.0.0", 6), true),
            (offer(1, "plan@2.0.0", 5), false),
            (offer(2, "plan@2.0.0", 6), false),
            (offer(3, "plan@1.0.0", 5), false),
        ] {
            assert_eq!(live.covers(&reviewed), covers, "{live:?}");
        }
    }

    #[test]
    fn an_agreement_counts_for_the_version_it_was_made_in() {
        let sold = Selling::of(&shop(&["1.0.0", "1.0.0+eu"], None)).unwrap();
        for (pinned, version) in [
            ("1.0.0", "1.0.0"),
            ("1.0.0+named.1", "1.0.0"),
            ("1.0.0+eu", "1.0.0+eu"),
            ("3.0.0+named.1", "3.0.0"),
        ] {
            assert_eq!(sold.agreed_version("fleet", pinned), version);
        }
    }

    #[test]
    fn a_model_needs_the_apps_and_products_the_shop_lacks() {
        let mut stage = shop(&["1.0.0"], None);
        stage["model:fleet@1.0.0"]["definition"]["values"] = json!({
            "boundApps": [{"app": "engraving", "version": "^1.2.0"}],
            "priceProducts": {"rental:loan": "bicycle"},
        });
        let app = |version: &str, active: bool| json!({"manifest": {"version": version}, "active": active});
        let needs = |live: &Value| {
            let concern = Concern::of(
                "model:fleet@1.0.0",
                &Selling::of(&stage).unwrap(),
                &Selling::of(live).unwrap(),
            );
            let mut needs = concern.unwrap().needs;
            needs.retain(|key| key.starts_with(APP) || key.starts_with(PRODUCT));
            needs.into_iter().collect::<Vec<_>>()
        };
        let mut live = shop(&[], None);
        assert_eq!(needs(&live), ["app:engraving", "product:bicycle"]);
        live["product:bicycle"] = json!({"id": "bicycle"});
        for (unit, runs) in [
            (app("1.1.0", true), false),
            (app("1.3.0", false), false),
            (app("1.3.0", true), true),
        ] {
            live["app:engraving"] = unit;
            let expected: &[&str] = if runs { &[] } else { &["app:engraving"] };
            assert_eq!(needs(&live), expected);
        }
    }

    #[test]
    fn a_refusal_names_its_unit_as_data() {
        let error = refused("model", "a/b~c@1.0.0", "Server text".into());
        assert_eq!(error.problem()["pointer"], "/release/model/a~1b~0c@1.0.0");
        assert_eq!(error.0, super::super::StatusCode::CONFLICT);
    }
}
