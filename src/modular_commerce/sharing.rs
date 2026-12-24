//! A published business model as another shop of this installation gets it: the root with its own parts, read from where
//! they are published, and the publication of such a set in a private environment with the values of that shop.
use super::plans::{ShopCapabilities, wire};
use super::published::{admit_handover, is_built_in, portable, published_definitions, registry_of};
use super::publishing::{admit_terms, kernel_lock, publish_model, store_definitions};
use super::{
    App, RequestContext, Result, Value, bad, check_published, compiled_profile, conflict, json,
    order_store, relations,
};
use crate::project;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use veyndo_app_platform::domain::shared_review::Compiled;
use veyndo_core::document_release::input;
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
    /// Stated by a package over the document as it leaves, so that both installations read the same model.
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
    admit_handover(&omitted, &format!("{id}@{version}"))?;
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

/// Writes the digest of a model document that leaves over what it says then. With the name of an input in the place of a
/// value of this shop, the digest of the published model would still tell that value to whoever tries some.
pub(crate) fn state_digest(document: &mut Value) -> Result<String> {
    let (_, compiled) = read(document)?;
    if let Some(root) = document.get_mut("root").and_then(Value::as_object_mut) {
        root.insert("digest".into(), json!(compiled.digest));
    }
    Ok(compiled.digest)
}

/// What a model gives a partner of every payment, as the shop that takes the model over reads it.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Share {
    /// The model that states it, as `id@version`.
    pub model: String,
    /// The input this shop names its partner under, until it did.
    pub input: Option<String>,
    pub role: String,
    pub share_bps: u32,
}

/// Every share the models of a document state.
pub(crate) fn shares(document: &Value) -> Result<Vec<Share>> {
    let (shared, _) = read(document)?;
    let mut found = Vec::new();
    for def in &shared.definitions {
        for share in relations::shares(def)? {
            found.push(Share {
                model: format!("{}@{}", def.id, def.version),
                input: input(&share.party_id).map(|(_, name)| name.to_owned()),
                role: share.role,
                share_bps: share.share_bps,
            });
        }
    }
    Ok(found)
}

/// The units a release publishes for a model document of a package, once `fill` put the values of this shop in the places of
/// its inputs: every part, and the root with the lock agreements are made on. Refused when this installation takes another
/// digest of what was signed than the one that packed it, and when the shop could not publish what it says then.
pub(crate) fn release_units(
    document: &Value,
    fill: &dyn Fn(&mut Value),
) -> Result<Vec<(String, Value)>> {
    let (signed, compiled) = read(document)?;
    let root = format!("{}@{}", signed.root.id, signed.root.version);
    if signed.root.digest.as_ref() != Some(&compiled.digest) {
        return Err(conflict(&format!(
            "This installation reads business model {root} as another one than the package states"
        )));
    }
    let mut document = document.clone();
    fill(&mut document);
    let (shared, compiled) = read(&document)?;
    admit_terms(&shared.definitions)?;
    // While a partner is still to be named, the review shows the model as it was signed.
    if shares(&document)?.iter().all(|share| share.input.is_none()) {
        for def in &shared.definitions {
            relations::admit_definition(def, &BTreeSet::new())?;
        }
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
    publish_model(&mut tx, t, &compiled, None).await?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modular_commerce::sale::{AccessTerms, AfterFullRefund};
    use veyndo_core::document_release::{Kind, Own, Reason, release};
    use veyndo_host::model_relations::{
        CompensationPolicy, GroupShare, ModelRelation, RelationKind, TemporalAnchor,
    };

    fn document(values: Value) -> Value {
        json!({
            "root": {"id": "hire", "version": "1.0.0"},
            "definitions": [{"id": "hire", "version": "1.0.0", "parameters": {"relations": {"valueType": "array", "required": false}, "composedOf": {"valueType": "object", "required": false}}, "values": values, "entries": [], "exports": []}],
        })
    }

    /// Written without a rest, so a field that is added later has to be named here and gets a class.
    #[test]
    fn every_field_of_a_relation_and_of_the_terms_of_access_has_a_class() {
        let relation = ModelRelation {
            kind: RelationKind::SharedSettlement,
            from: "goods".into(),
            to: "access".into(),
            condition: Some("later".into()),
            resource_key: Some("hall".into()),
            settlement_group: Some("bill".into()),
            compensation_policy: Some(CompensationPolicy::Terminate),
            offset_secs: Some(60),
            temporal_anchor: Some(TemporalAnchor::BeforeEnd),
            shares: vec![GroupShare {
                party_id: "workshop".into(),
                role: "service".into(),
                share_bps: 1500,
            }],
        };
        let terms = AccessTerms {
            days: Some(7),
            max_uses: Some(3),
            after_full_refund: Some(AfterFullRefund::Ends),
        };
        let stated = json!({"relations": [relation], "accessTerms": {"digital-access": terms}});
        let model = document(stated.clone());
        let around =
            document(json!({"composedOf": {"day": {"version": "1.0.0", "parameters": stated}}}));
        // An offer states the terms of a part under the name of that part.
        let offer = json!({"parameters": {"hire::relations": stated["relations"], "hire::accessTerms": stated["accessTerms"]}});
        for (kind, document, at) in [
            (Kind::Model, model, "/definitions/0/values/relations/0"),
            (
                Kind::Model,
                around,
                "/definitions/0/values/composedOf/day/parameters/relations/0",
            ),
            (Kind::Offer, offer, "/parameters/hire::relations/0"),
        ] {
            let found = release(kind, &document, &[], &Own::default());
            let of = |reason: Reason| {
                let found = found.findings.iter().filter(|one| one.reason == reason);
                found.map(|one| one.pointer.clone()).collect::<Vec<_>>()
            };
            assert_eq!(of(Reason::UnknownField), Vec::<String>::new());
            // The shop that sells says who is paid and which pool it has; neither can be let go as it is.
            let held = [
                format!("{at}/resourceKey"),
                format!("{at}/shares/0/partyId"),
            ];
            assert_eq!(of(Reason::ShopValue), held);
            let mut held = found
                .findings
                .iter()
                .filter(|one| held.contains(&one.pointer));
            assert!(held.all(|one| !one.releasable && one.input.is_some()));
            let terms = of(Reason::Terms);
            assert!(
                terms.contains(&format!("{at}/shares/0/shareBps")),
                "{terms:?}"
            );
            assert_eq!(terms.len(), 4, "{terms:?}");
        }
    }

    #[test]
    fn the_shares_of_a_model_name_the_input_until_the_shop_named_its_partner() {
        let of = |party: &str| {
            json!({"composedOf": {"a": {}, "b": {}},
                "relations": [{"kind": "shared_settlement", "from": "a", "to": "b", "settlementGroup": "bill",
                "shares": [{"partyId": party, "role": "service", "shareBps": 1500}]}]})
        };
        let [asked] = &shares(&document(of("input:partner:service"))).unwrap()[..] else {
            panic!("one share");
        };
        assert_eq!(
            json!(asked),
            json!({"model": "hire@1.0.0", "input": "service", "role": "service", "shareBps": 1500})
        );
        let [named] = &shares(&document(of("workshop"))).unwrap()[..] else {
            panic!("one share");
        };
        assert_eq!((named.input.as_ref(), named.share_bps), (None, 1500));
        // A composition among the parts pays its partners in the model around it as well.
        let around = json!({"composedOf": {"day": {"version": "1.0.0", "parameters": of("input:partner:service")}}});
        let [inner] = &shares(&document(around)).unwrap()[..] else {
            panic!("one share");
        };
        assert_eq!(inner.input.as_deref(), Some("service"));
    }

    #[test]
    fn a_model_says_nothing_about_a_value_of_the_shop_through_its_digest() {
        let of = |party: &str| {
            document(
                json!({"relations": [{"kind": "shared_settlement", "from": "a", "to": "b", "settlementGroup": "bill",
                "shares": [{"partyId": party, "role": "service", "shareBps": 1500}]}]}),
            )
        };
        let mut leaving = of("input:partner:service");
        let stated = state_digest(&mut leaving).unwrap();
        assert_eq!(leaving["root"]["digest"], json!(stated));
        let published = read(&of("workshop")).unwrap().1.digest;
        assert_ne!(stated, published);
        // A document that says something else than its digest is none its publisher signed.
        leaving["definitions"][0]["values"]["relations"][0]["shares"][0]["shareBps"] = json!(9000);
        assert!(release_units(&leaving, &|_| {}).is_err());
    }
}
