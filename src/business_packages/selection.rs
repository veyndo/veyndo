//! What of a shop makes up its business: the models it sells with their offers, pools, price rules and the products they
//! take prices from, its own apps, flows, rules, promotions and published pages, and everything these cannot work without.
//! A product goes along only when an offer or a rule names it. What the platform or another publisher brings is named as
//! something the business needs.
use super::export::refusal;
use super::origin::Base;
use super::pages::{self, Pages};
use super::units::{self, Locales, apps, document, kind};
use crate::modular_commerce::release_units::{self, Sold};
use crate::modular_commerce::sharing::shared_document;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_model::manifest::Manifest;
use veyndo_app_platform::domain::approval::bundled_ids;
use veyndo_app_platform::domain::package_contract::{Contract, apart};
use veyndo_app_platform::domain::port_wiring::{Installed, resolve};
use veyndo_app_storage::build_versions::digest as package_digest;
use veyndo_core::document::view;
use veyndo_core::document_release::{Kind, Own, release};
use veyndo_core::{Error, Result, bad};
use veyndo_host::business_package::{Needed, Requires};
use veyndo_marketing::store::staging::untouched;

/// A unit that leaves, with the units that cannot do without it.
pub(super) struct Chosen {
    pub kind: Kind,
    pub value: Value,
    pub needed_by: BTreeSet<String>,
}

/// A unit that stays although it belongs to what the shop does.
#[derive(Debug, PartialEq, Serialize)]
pub(super) struct Left {
    pub key: String,
    /// `inactive`, `undefined` for a model without a definition, `standard` for what every shop starts with, or `chosen`
    /// by the owner. A page made with Glass is `unsealed` when this installation did not sign it as it is stored,
    /// `undescribed` when an earlier release kept no description of it, `unreadable` when nobody can read a source of it,
    /// and `unsold` when the model it sells does not leave with it.
    pub reason: &'static str,
}

#[derive(Default)]
pub(super) struct Business {
    pub units: BTreeMap<String, Chosen>,
    pub requires: Requires,
    pub sells: Vec<Needed>,
    pub left: Vec<Left>,
    /// Units of the package this business came from that the shop no longer has.
    pub gone: Vec<String>,
}

/// What the owner said about the selection.
#[derive(Default)]
pub(super) struct Wish<'a> {
    pub with: &'a [String],
    pub without: &'a [String],
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Switched {
    active: bool,
    status: String,
}

/// The values of the inputs a shop has, by name.
fn inputs(shop: &Map<String, Value>) -> BTreeMap<String, String> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Input {
        value: Option<String>,
    }
    shop.iter()
        .filter_map(|(key, value)| {
            let name = key.strip_prefix("input:")?;
            Some((name.to_owned(), view::<Input>(value).value?))
        })
        .collect()
}

/// Whether the shop made this app itself, so that its definition may leave. Another publisher's app and one that needs a
/// service of its own are named instead.
fn own_app(manifest: &Manifest) -> bool {
    manifest.runtime == "declarative"
        && manifest.distribution.is_none()
        && !bundled_ids().any(|id| id == manifest.id)
}

struct Reader<'a> {
    shop: &'a Map<String, Value>,
    inputs: BTreeMap<String, String>,
    locales: Locales,
    models: BTreeMap<String, Value>,
    sold: &'a [Sold],
    apps: BTreeMap<String, Manifest>,
    /// What the apps that run state about their ports.
    contracts: Vec<(String, Contract)>,
    /// The definitions of the pages made with Glass.
    pages: BTreeMap<String, Value>,
}

impl Reader<'_> {
    /// Remembers an app of the shop, with its contract if the app runs.
    fn know(&mut self, app: &Value) -> Result<()> {
        let (manifest, contract) = apart(document(Kind::App, app, &self.locales));
        let manifest: Manifest =
            serde_json::from_value(manifest).map_err(|_| bad("Invalid app"))?;
        if let Some(contract) = contract
            && view::<Switched>(app).active
        {
            let contract =
                serde_json::from_value(contract).map_err(|_| bad("Invalid contract of an app"))?;
            self.contracts.push((manifest.id.clone(), contract));
        }
        self.apps.insert(manifest.id.clone(), manifest);
        Ok(())
    }

    /// The apps that answer the ports an app calls.
    fn answer(&self, app: &str) -> Vec<String> {
        let running: Vec<Installed<'_>> = self
            .contracts
            .iter()
            .map(|(app, contract)| Installed { app, contract })
            .collect();
        let own = running.iter().filter(|installed| installed.app == app);
        let called = own.flat_map(|installed| &installed.contract.consumes);
        called
            .filter_map(|port| Some(resolve(app, port, &running)?.0.to_owned()))
            .collect()
    }

    /// The document of a unit with the products its inputs stand for in place.
    fn read(&self, key: &str) -> Option<(Kind, Value)> {
        let kind = kind(key)?;
        if kind == Kind::Model {
            return Some((kind, self.models.get(key)?.clone()));
        }
        if kind == Kind::Surface {
            return Some((kind, self.pages.get(key)?.clone()));
        }
        let mut value = document(kind, self.shop.get(key)?, &self.locales);
        if [Kind::Rule, Kind::Promotion].contains(&kind) {
            units::replace(&mut value, &|of, name| {
                self.inputs.get(name).filter(|_| of == "product").cloned()
            });
        }
        Some((kind, value))
    }

    /// The units a unit cannot work without, as far as the shop has them, and the apps it runs.
    fn needs(&self, key: &str, kind: Kind, value: &Value) -> (Vec<String>, Vec<String>) {
        let named = release(kind, value, &[], &Own::default()).unnamed;
        let mut needs: Vec<String> = named
            .into_iter()
            .filter_map(|(of, id)| match of.as_str() {
                "rule" => Some(format!("rule:{id}")),
                "resource" => Some(format!("pool:{id}")),
                "product" if ![Kind::Flow, Kind::Page].contains(&kind) => {
                    Some(format!("product:{id}"))
                }
                _ => None,
            })
            .collect();
        let sold = self.sold.iter();
        let sold = sold.filter(|model| {
            model.unit.as_deref() == Some(key) || kind == Kind::Offer && model.needs.contains(key)
        });
        let mut run = apps(kind, value);
        run.extend(
            key.strip_prefix("app:")
                .map_or_else(Vec::new, |app| self.answer(app)),
        );
        if kind == Kind::Surface {
            needs.push(format!("model:{}", pages::model(value)));
        }
        for model in sold {
            needs.extend(model.unit.clone());
            needs.extend(model.needs.iter().cloned());
            run.extend(model.apps.iter().map(|binding| binding.app.clone()));
        }
        needs.retain(|need| need != key && self.shop.contains_key(need));
        (needs, run)
    }
}

/// Why a unit of the shop is no part of its business on its own.
fn stays(key: &str, value: &Value) -> Option<&'static str> {
    let switched: Switched = view(value);
    let runs = match kind(key)? {
        Kind::App | Kind::Flow | Kind::Rule | Kind::Promotion | Kind::PriceRule => switched.active,
        Kind::Page => switched.status == "published",
        _ => true,
    };
    (!runs).then_some("inactive")
}

/// Collects the business of a shop from its units. A business that came in a package consists of what the package
/// brought; the owner adds or leaves out units by their keys.
pub(super) async fn collect(
    tx: &mut sqlx::PgConnection,
    t: &str,
    (shop, pages): (&Value, Pages),
    base: Option<&Base>,
    wish: &Wish<'_>,
) -> Result<Business> {
    let (sold, undefined) = release_units::sold(&mut *tx, t, shop).await?;
    let shop = shop.as_object().ok_or_else(|| bad("Invalid snapshot"))?;
    let locales = Locales::of(&mut *tx, shop).await?;
    let mut reader = Reader {
        shop,
        inputs: inputs(shop),
        locales,
        models: BTreeMap::new(),
        sold: &sold,
        apps: BTreeMap::new(),
        contracts: Vec::new(),
        pages: BTreeMap::new(),
    };
    for (key, value) in shop {
        if let Some((_, name)) = key
            .split_once("model:")
            .filter(|(start, _)| start.is_empty())
        {
            let (id, version) = name.split_once('@').unwrap_or((name, ""));
            if let Some((_, document)) = shared_document(&mut *tx, t, id, version)
                .await
                .unwrap_or(None)
            {
                reader.models.insert(key.clone(), document);
            }
        } else if key.starts_with("app:") {
            reader.know(value)?;
        }
    }
    // A page leaves with its model: a published one as a unit, a built-in one as what the business sells.
    let pages = pages.selling(base.map(|base| &base.units), |model| {
        let built_in =
            |sold: &&Sold| sold.unit.is_none() && format!("{}@{}", sold.id, sold.version) == model;
        reader.models.contains_key(&format!("model:{model}"))
            || sold.iter().filter(built_in).any(|sold| on_sale(sold, base))
    });
    reader.pages = pages.made;
    let mut business = Business::default();
    let mut roots: BTreeSet<String> = wish.with.iter().cloned().collect();
    if let Some(missing) = roots.iter().find(|key| reader.read(key).is_none()) {
        return Err(Error::validation(
            "/with",
            format!("This shop has no unit {missing} that a package can hold"),
        ));
    }
    if let Some(base) = base {
        for unit in &base.head.units {
            if reader.read(&unit.key).is_some() {
                roots.insert(unit.key.clone());
            } else {
                business.gone.push(unit.key.clone());
            }
        }
    } else {
        for key in undefined {
            let reason = "undefined";
            business.left.push(Left { key, reason });
        }
        let standard = untouched(&mut *tx, t).await?;
        for (key, value) in shop {
            let own = match kind(key) {
                // Models with everything they are sold by come from what is on sale, products from what names them.
                None | Some(Kind::Model | Kind::Offer | Kind::Pool | Kind::Product) => false,
                Some(Kind::App) => {
                    let id = key.trim_start_matches("app:");
                    reader.apps.get(id).is_some_and(own_app)
                }
                Some(_) => true,
            };
            if !own {
                continue;
            }
            let standard = standard.contains(key).then_some("standard");
            match standard.or_else(|| stays(key, value)) {
                Some(reason) => business.left.push(Left {
                    key: key.clone(),
                    reason,
                }),
                None => {
                    roots.insert(key.clone());
                }
            }
        }
        roots.extend(sold.iter().filter_map(|model| model.unit.clone()));
        roots.extend(reader.pages.keys().cloned());
        business.left.extend(pages.left);
    }
    for key in wish.without {
        if roots.remove(key) {
            business.left.push(Left {
                key: key.clone(),
                reason: "chosen",
            });
        }
    }
    let mut needed: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut run: BTreeSet<String> = BTreeSet::new();
    let mut open: Vec<String> = roots.into_iter().collect();
    while let Some(key) = open.pop() {
        if business.units.contains_key(&key) {
            continue;
        }
        let Some((kind, value)) = reader.read(&key) else {
            continue;
        };
        let (mut needs, apps) = reader.needs(&key, kind, &value);
        for app in apps {
            let own = reader.apps.get(&app).is_some_and(own_app);
            if own && key != format!("app:{app}") {
                needs.push(format!("app:{app}"));
            } else if !own {
                run.insert(app);
            }
        }
        for need in needs {
            needed.entry(need.clone()).or_default().insert(key.clone());
            open.push(need);
        }
        let needed_by = BTreeSet::new();
        business.units.insert(
            key,
            Chosen {
                kind,
                value,
                needed_by,
            },
        );
    }
    for (key, by) in needed {
        if wish.without.contains(&key) {
            let by: Vec<_> = by.into_iter().collect();
            return Err(Error::validation(
                &refusal("needed", &key),
                format!("{key} cannot stay behind; {} needs it", by.join(", ")),
            ));
        }
        if let Some(unit) = business.units.get_mut(&key) {
            unit.needed_by = by;
        }
    }
    states_its_products(&mut business, &reader.inputs);
    business.sells = sells(&business, &sold, base);
    business.requires = requires(&business, &sold, &run, &reader.apps);
    business.left.sort_by(|a, b| a.key.cmp(&b.key));
    Ok(business)
}

/// A product that goes along is the same one in every shop, so what names it says so itself.
fn states_its_products(business: &mut Business, inputs: &BTreeMap<String, String>) {
    let products: BTreeSet<String> = business
        .units
        .keys()
        .filter_map(|key| key.strip_prefix("product:").map(str::to_owned))
        .collect();
    for unit in business.units.values_mut() {
        units::replace(&mut unit.value, &|of, name| {
            let id = inputs.get(name).filter(|_| of == "product")?;
            products.contains(id).then(|| id.clone())
        });
    }
}

/// Whether the settings of the shop put a built-in model on sale that belongs to the business.
fn on_sale(model: &Sold, base: Option<&Base>) -> bool {
    let brought = |base: &Base| base.head.sells.iter().any(|sold| sold.id == model.id);
    model.named && base.is_none_or(brought)
}

/// The models of the package the settings of the shop put on sale. A built-in one has no unit.
fn sells(business: &Business, sold: &[Sold], base: Option<&Base>) -> Vec<Needed> {
    let brought = |model: &Sold| match &model.unit {
        Some(unit) => model.named && business.units.contains_key(unit),
        None => on_sale(model, base),
    };
    let mut sells: Vec<Needed> = sold
        .iter()
        .filter(|model| brought(model))
        .map(|model| Needed {
            id: model.id.clone(),
            version: model.version.clone(),
            digest: Some(model.digest.clone()),
        })
        .collect();
    sells.sort();
    sells
}

fn requires(
    business: &Business,
    sold: &[Sold],
    run: &BTreeSet<String>,
    apps: &BTreeMap<String, Manifest>,
) -> Requires {
    let mut capabilities = BTreeSet::new();
    let brought = |model: &&Sold| match &model.unit {
        Some(unit) => business.units.contains_key(unit),
        None => business.sells.iter().any(|sold| sold.id == model.id),
    };
    for model in sold.iter().filter(brought) {
        for (id, version) in &model.capabilities {
            capabilities.insert(Needed {
                id: id.clone(),
                version: version.clone(),
                digest: None,
            });
        }
    }
    let apps = run.iter().map(|app| {
        let known = apps.get(app);
        Needed {
            id: app.clone(),
            version: known.map_or_else(String::new, |app| app.version.clone()),
            digest: known.map(|app| package_digest(&serde_json::json!(app))),
        }
    });
    Requires {
        capabilities: capabilities.into_iter().collect(),
        apps: apps.collect(),
    }
}
