//! The business model of a shop as release units: the published models with their locks, the offers made on them and the capacity pool definitions. A release publishes them through the native writers. What was sold, booked, measured or stocked on them is never a unit. `docs/model-digests.md` names the value of each unit.
use super::plans::ShopCapabilities;
use super::published::{published_definitions, registry_of};
use super::publishing::store_definitions;
use super::{
    BusinessModelProfile, BusinessModelRef, Error, KernelModelLock, KernelOfferVersion,
    PgKernelStore, RequestContext, Result, bad, build_custom_profile_version, cap_store, json,
    map_kernel_err, order_store, published_model, write_pool,
};
use crate::project::{self, Package};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_platform::service::price_rules::{Compiled, registered_name};
use veyndo_core::document::view;
use veyndo_host::composition::{ModelDefinition, ModelEntry};
use veyndo_host::resolved_plan::bound_apps;
use veyndo_kernel::traits::{PortRuntimeKind, VersionedPortId};

/// Refuses a release because of one model, offer or product, so that a client can name it in the reader's language.
fn refused(reason: &str, name: &str, detail: String) -> Error {
    let name = name.replace('~', "~0").replace('/', "~1");
    Error::conflict_at(&format!("/release/{reason}/{name}"), detail)
}

const MODEL: &str = "model:";
const OFFER: &str = "offer:";
const POOL: &str = "pool:";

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
}

/// The newest version of an offer.
#[derive(PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OfferUnit {
    id: String,
    version: i32,
    model_lock_id: String,
    digest: String,
    parameters: BTreeMap<String, Value>,
    active: bool,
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
    for pool in cap_store::every_pool(conn, t).await? {
        result.insert(format!("{POOL}{}", pool.resource_key), json!(pool));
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

/// Publishes the selected units of the sandbox `stage` in the live shop: models before the offers that sell them.
pub(crate) async fn publish(
    conn: &mut PgConnection,
    (t, stage): (&str, &str),
    keys: &[String],
    values: &Value,
) -> Result<()> {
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
    (t, stage): (&str, &str),
    models: &[ModelUnit],
) -> Result<()> {
    let chosen: BTreeSet<String> = models
        .iter()
        .filter(|unit| unit.definition.is_some())
        .map(ModelUnit::name)
        .collect();
    let name = |def: &ModelDefinition| format!("{}@{}", def.id, def.version);
    let staged = order_store::list_model_definitions(&mut *conn, stage).await?;
    let mut released = published_definitions(&staged)?;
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
            ));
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
                ));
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
                ));
            }
            Err(failed) => return Err(map_kernel_err(failed)),
        }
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
            .map_err(map_kernel_err)?;
    }
    // The kernel keeps a published version as it is, so what is live now decides.
    let live = live_offers(conn, t).await?;
    match offers.iter().find(|offer| !live.contains(offer)) {
        Some(other) => Err(refused(
            "version",
            &other.id,
            format!(
                "Offer {} version {} is already published in the live shop with other content; publish it in the sandbox as a new version",
                other.id, other.version
            ),
        )),
        None => Ok(()),
    }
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

/// Refuses a release that leaves the live shop with a model it cannot sell. `values` holds the staged units and
/// `before` the live settings of before the release; everything selected is already written in this transaction.
pub(crate) async fn admit(
    conn: &mut PgConnection,
    h: &RequestContext,
    t: &str,
    keys: &[String],
    (values, before): (&Value, Option<&Value>),
) -> Result<()> {
    let old = activated(before);
    let mut activating = Vec::new();
    if keys.iter().any(|key| key == "settings") {
        activating = activated(values.get("settings"));
        activating.retain(|model| !old.contains(model));
    }
    let models: Vec<ModelUnit> = selected(keys, values, MODEL)?;
    let sold: Vec<&ModelUnit> = models.iter().filter(|unit| unit.lock.is_some()).collect();
    if activating.is_empty() && sold.is_empty() {
        return Ok(());
    }
    let stored = order_store::list_model_definitions(&mut *conn, t).await?;
    let mut profiles: BTreeMap<String, BusinessModelProfile> = BTreeMap::new();
    for model in &activating {
        let name = format!("{}@{}", model.id, model.version);
        let profile = published_model(&stored, model)
            .map(|(_, profile)| profile)
            .filter(|profile| profile.version == model.version)
            .ok_or_else(|| {
                refused(
                    "model",
                    &name,
                    format!(
                        "The settings sell business model {name}, which is neither live nor part of this release"
                    ),
                )
            })?;
        profiles.insert(name, profile);
    }
    for unit in &sold {
        let exact = format!("={}", unit.version);
        if let Some(profile) = build_custom_profile_version(&stored, &unit.id, &exact)? {
            profiles.insert(unit.name(), profile);
        }
    }
    let packages = project::packages_in(&mut *conn, t).await?;
    for unit in sold {
        price_rules(&mut *conn, t, unit, &packages).await?;
    }
    let shop = ShopCapabilities::with_packages(h, &packages);
    for (name, profile) in profiles {
        let plan = shop.plan(&profile)?;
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
            ));
        }
        priced_products(&mut *conn, t, &name, &profile).await?;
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
    let pins = unit
        .lock
        .as_ref()
        .and_then(|lock| lock.pointer("/definition/parameters/_pinnedPorts"));
    let Some(pins) = pins else { return Ok(()) };
    let pins: BTreeMap<String, VersionedPortId> =
        serde_json::from_value(pins.clone()).map_err(|e| bad(e.to_string()))?;
    for pin in pins.into_values() {
        if pin.runtime_kind != PortRuntimeKind::WasmComponent {
            continue;
        }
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
            ));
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

/// What a business sells, read from its units.
struct Selling {
    /// Every model unit by its key with the id of its lock.
    models: BTreeMap<String, (ModelUnit, Option<String>)>,
    /// The lock each offer sells, by the key of the offer.
    offers: BTreeMap<String, String>,
    active: Vec<BusinessModelRef>,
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
            offers: offers
                .into_iter()
                .zip(made)
                .map(|(key, offer)| (key, offer.model_lock_id))
                .collect(),
            active: activated(units.get("settings")),
        })
    }

    /// The unit of the same kind as `key` that the shop has for this version of the model.
    fn counterpart(&self, key: &str, model: &str, version: &str) -> Option<String> {
        let sold = format!("{MODEL}{model}@{version}");
        let (_, lock) = self.models.get(&sold)?;
        if key.starts_with(MODEL) {
            return Some(sold);
        }
        let (offer, _) = self
            .offers
            .iter()
            .find(|(_, made)| Some(*made) == lock.as_ref())?;
        Some(offer.clone())
    }

    /// The version of a model the shop sells: the one its settings activate, otherwise the highest published one.
    fn version(&self, model: &str) -> Option<String> {
        let active = self.active.iter().find(|active| active.id == model);
        active.map(|active| active.version.clone()).or_else(|| {
            self.models
                .values()
                .filter(|(unit, lock)| unit.id == model && lock.is_some())
                .filter_map(|(unit, _)| semver::Version::parse(&unit.version).ok())
                .max()
                .map(|highest| highest.to_string())
        })
    }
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
        } else if key == "settings" {
            for old in shop.active.iter().filter(|m| !stage.active.contains(m)) {
                concern.models.insert(old.id.clone(), None);
            }
            for new in stage.active.iter().filter(|m| !shop.active.contains(m)) {
                let version = Some(new.version.clone());
                concern.models.insert(new.id.clone(), version);
                let model = format!("{MODEL}{}@{}", new.id, new.version);
                if let Some((_, Some(lock))) = stage.models.get(&model) {
                    let made = stage.offers.iter().filter(|(_, sold)| *sold == lock);
                    concern.needs.extend(made.map(|(offer, _)| offer.clone()));
                }
                concern.needs.insert(model);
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
    let open: BTreeMap<(String, String), i64> =
        PgKernelStore::open_agreements_in_conn(conn, t, &ids)
            .await
            .map_err(map_kernel_err)?
            .into_iter()
            .map(|row| ((row.model_id, row.version), row.open))
            .collect();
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

/// What a shop has to offer so that the models its settings sell can run: capabilities and apps with their versions.
pub(crate) async fn requirements(
    conn: &mut PgConnection,
    t: &str,
    settings: Option<&Value>,
) -> Result<Value> {
    let stored = order_store::list_model_definitions(conn, t).await?;
    let (mut capabilities, mut apps) = (BTreeSet::new(), BTreeSet::new());
    for model in activated(settings) {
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
    fn the_version_on_sale_is_the_activated_one_otherwise_the_highest() {
        let sold = |shop: &Value| Selling::of(shop).unwrap().version("fleet");
        let versions = ["10.0.0", "9.0.0"];
        assert_eq!(
            sold(&shop(&versions, Some("9.0.0"))).as_deref(),
            Some("9.0.0")
        );
        assert_eq!(sold(&shop(&versions, None)).as_deref(), Some("10.0.0"));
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
        assert_eq!(of(new), (sold.clone(), vec!["model:rental@1.0.0".into()]));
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

    #[test]
    fn a_refusal_names_its_unit_as_data() {
        let error = refused("model", "a/b~c@1.0.0", "Server text".into());
        assert_eq!(error.problem()["pointer"], "/release/model/a~1b~0c@1.0.0");
        assert_eq!(error.0, super::super::StatusCode::CONFLICT);
    }
}
