//! A published business model as another shop of this installation gets it: the root with its own parts, read from where
//! they are published, and the publication of such a set in a private environment with the values of that shop.
use super::plans::{ShopCapabilities, wire};
use super::published::{is_built_in, portable, published_definitions, registry_of};
use super::publishing::{admit_terms, kernel_lock, publish_model, store_definitions};
use super::{
    App, RequestContext, Result, Value, bad, check_published, compiled_profile, conflict, json,
    order_store,
};
use crate::project;
use serde::Deserialize;
use std::collections::BTreeSet;
use veyndo_app_platform::domain::shared_review::Compiled;
use veyndo_host::composition::{CompiledModel, ModelDefinition, ModelEntry};
use veyndo_shop::store::settings;

/// A model with every part of its own it needs. A part another release of the platform brings is not repeated.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shared {
    root: Root,
    definitions: Vec<ModelDefinition>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Root {
    id: String,
    version: String,
    /// Stated by a package, so that both installations sell under the same digest.
    #[serde(default)]
    digest: Option<String>,
}

/// The parts of a model by exact version, the root first.
fn closure<'a>(
    definitions: &'a [ModelDefinition],
    id: &str,
    version: &str,
) -> Vec<&'a ModelDefinition> {
    let mut wanted = vec![(id.to_owned(), version.to_owned())];
    let mut found: Vec<&ModelDefinition> = vec![];
    while let Some((id, version)) = wanted.pop() {
        if found.iter().any(|d| d.id == id && d.version == version) {
            continue;
        }
        let Some(def) = definitions
            .iter()
            .find(|d| d.id == id && d.version == version)
        else {
            continue;
        };
        found.push(def);
        wanted.extend(def.entries.iter().filter_map(|entry| match entry {
            ModelEntry::SubModel {
                model_id, version, ..
            } => Some((model_id.clone(), version.trim_start_matches('=').to_owned())),
            ModelEntry::Capability { .. } => None,
        }));
    }
    found
}

/// The versions of the models this shop published itself, the newest first, without the built-in ones.
pub(crate) async fn own_models(
    conn: &mut sqlx::PgConnection,
    t: &str,
) -> Result<Vec<(String, String)>> {
    let stored = order_store::list_model_definitions(conn, t).await?;
    Ok(stored
        .into_iter()
        .filter(|d| !is_built_in(&d.model_id, &d.version))
        .map(|d| (d.model_id, d.version))
        .collect())
}

/// The document and the digest of a model version a shop published. `None` when it did not.
pub(crate) async fn shared_document(
    conn: &mut sqlx::PgConnection,
    t: &str,
    id: &str,
    version: &str,
) -> Result<Option<(String, Value)>> {
    let stored = order_store::list_model_definitions(conn, t).await?;
    if is_built_in(id, version)
        || !stored
            .iter()
            .any(|d| d.model_id == id && d.version == version)
    {
        return Ok(None);
    }
    let (definitions, omitted) = portable(published_definitions(&stored)?);
    if omitted.contains(&format!("{id}@{version}")) {
        return Err(conflict(&format!(
            "{id}@{version} uses the version of a built-in model for other content; publish it under a new version"
        )));
    }
    let parts = closure(&definitions, id, version);
    let compiled = registry_of(parts.iter().copied())?
        .compile(id, &format!("={version}"))
        .map_err(bad)?;
    let document = json!({"root":{"id":id,"version":version},"definitions":parts});
    Ok(Some((compiled.digest, document)))
}

fn read(document: &Value) -> Result<(Shared, CompiledModel)> {
    let shared: Shared = serde_json::from_value(document.clone())
        .map_err(|_| bad("The document is no business model"))?;
    let compiled = registry_of(&shared.definitions)?
        .compile(&shared.root.id, &format!("={}", shared.root.version))
        .map_err(bad)?;
    Ok((shared, compiled))
}

/// The units a release publishes for a model document of a package: every part, and the root with the lock agreements are
/// made on. Refused when this installation takes another digest of it than the one that packed it.
pub(crate) fn release_units(document: &Value) -> Result<Vec<(String, Value)>> {
    let (shared, compiled) = read(document)?;
    admit_terms(&shared.definitions)?;
    let root = format!("{}@{}", shared.root.id, shared.root.version);
    if shared.root.digest.as_ref() != Some(&compiled.digest) {
        return Err(conflict(&format!(
            "This installation reads business model {root} as another one than the package states"
        )));
    }
    let registry = registry_of(&shared.definitions)?;
    let lock = kernel_lock(&compiled)?;
    shared
        .definitions
        .iter()
        .map(|def| {
            let name = format!("{}@{}", def.id, def.version);
            let own = registry
                .compile(&def.id, &format!("={}", def.version))
                .map_err(bad)?;
            let unit = json!({
                "id": def.id,
                "version": def.version,
                "digest": own.digest,
                "definition": wire(registry.pinned(def).map_err(bad)?)?,
                "lock": (name == root).then_some(&lock),
            });
            Ok((format!("model:{name}"), unit))
        })
        .collect()
}

/// The capabilities no active provider of this shop offers in a version the model accepts, as the caller's transaction
/// sees the shop.
pub(crate) async fn lacking<'a>(
    conn: &mut sqlx::PgConnection,
    h: &RequestContext,
    t: &str,
    asked: impl Iterator<Item = (&'a str, &'a str)>,
) -> Result<Vec<(&'a str, &'a str)>> {
    let shop = ShopCapabilities::with_packages(h, &project::packages_in(conn, t).await?);
    Ok(asked
        .filter(|(id, version)| !shop.offers(id, version))
        .collect())
}

/// The digest of a model this software brings itself, if it has this version of it.
pub(crate) fn built_in(id: &str, version: &str) -> Option<String> {
    is_built_in(id, version)
        .then(|| super::load_builtin_profile(id).ok())
        .flatten()
        .map(|profile| veyndo_host::plan::digest(&profile))
}

/// What the compilation of a published model says about it in this shop, for its reviews.
pub(crate) async fn facts(
    a: &App,
    h: &RequestContext,
    t: &str,
    document: &Value,
) -> Result<Compiled> {
    let (_, compiled) = match read(document) {
        Ok(found) => found,
        Err(refused) => {
            return Ok(Compiled {
                refused: Some(refused.1),
                ..Compiled::default()
            });
        }
    };
    let mut found = Compiled {
        priced: document
            .pointer("/definitions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|definition| definition.get("values"))
            .any(states_price),
        ..Compiled::default()
    };
    let lock = kernel_lock(&compiled)?;
    found.price = check_published(&lock.definition.obligations)
        .map(|()| None)
        .unwrap_or_else(|refused| Some(refused.message));
    found.obligations = lock
        .definition
        .obligations
        .iter()
        .map(|node| node.node_key.clone())
        .collect();
    found.capabilities = lock.definition.required_capabilities.clone();
    let shop = ShopCapabilities::load(a, h, t).await?;
    match shop.plan(&compiled_profile(compiled)?) {
        Ok(plan) => {
            found.unbound = plan
                .missing_bindings()
                .into_iter()
                .map(str::to_owned)
                .collect();
            found.apps = plan.bound_apps.iter().map(|b| b.app.clone()).collect();
        }
        Err(refused) => found.refused = Some(refused.1),
    }
    Ok(found)
}
/// Whether the values of a definition name an amount or a tariff.
fn states_price(values: &Value) -> bool {
    match values {
        Value::Object(fields) => fields.iter().any(|(name, value)| {
            ["tariff", "unitMinor", "amountMinor", "currency"].contains(&name.as_str())
                && !value.is_null()
                || states_price(value)
        }),
        Value::Array(items) => items.iter().any(states_price),
        _ => false,
    }
}

/// What a shop needs and does not have before it can use a model: names of capabilities and apps.
pub(crate) struct Taken {
    /// The model as `id@version`.
    pub name: String,
    pub digest: String,
    pub missing: BTreeSet<String>,
    /// Whether exactly this version was published there before.
    pub before: bool,
}

/// Publishes the definitions of a taken model in the shop of the request. A version that exists with other content
/// refuses all of it; a model this shop cannot resolve yet is refused with the reason.
pub(crate) async fn take_over(
    a: &App,
    h: &RequestContext,
    t: &str,
    document: &Value,
) -> Result<Taken> {
    let (shared, compiled) = read(document)?;
    admit_terms(&shared.definitions)?;
    let shop = ShopCapabilities::load(a, h, t).await?;
    let profile = compiled_profile(compiled.clone())?;
    let plan = shop.plan(&profile)?;
    profile
        .freeze(crate::project::host_catalog())
        .map_err(bad)?;
    let registry = registry_of(&shared.definitions)?;
    let mut tx = a.core.db.begin().await?;
    settings::shared(&mut tx, t).await?;
    let before = own_models(&mut tx, t)
        .await?
        .contains(&(shared.root.id.clone(), shared.root.version.clone()));
    store_definitions(&mut tx, t, &registry, &shared.definitions).await?;
    publish_model(&mut tx, t, &compiled).await?;
    tx.commit().await?;
    Ok(Taken {
        name: format!("{}@{}", shared.root.id, shared.root.version),
        digest: compiled.digest,
        missing: plan
            .missing_bindings()
            .into_iter()
            .map(str::to_owned)
            .collect(),
        before,
    })
}
