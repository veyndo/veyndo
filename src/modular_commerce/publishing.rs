//! Publishing business models: the apps a merchant binds to one, the immutable stored version with the digest the server computes, and the portable bundle another shop imports. `docs/model-digests.md` states the digest rule.
use super::offer_texts::{self, Reader, Texts};
use super::plans::{ShopCapabilities, wire};
use super::published::{admit_handover, is_built_in, portable, published_definitions, registry_of};
use super::release_units::refused_offer;
use super::sold::Sales;
use super::{
    App, BusinessModelProfile, BusinessModelRef, CompileModelReq, HandoverExportReq, Json,
    KernelModelDef, KernelModelLock, KernelObligationNode, KernelObligationState,
    KernelOfferVersion, PgKernelStore, RequestContext, Result, State, Value, bad,
    build_custom_profile_version, canonical_sha256, compiled_profile, composition_obligations,
    conflict, internal, json, load_builtin_profile, map_kernel_err, merchant, order_store,
    published_model, relations, sale, shop_settings,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::localized::Languages;
use veyndo_host::autonomous::{
    DeveloperRolePolicy, PortableModels, bundle_digest, handover_to_production,
};
use veyndo_host::composition::{CompiledModel, ModelDefinition, ModelRegistry, ParameterSpec};
use veyndo_host::plan::digest;
use veyndo_host::resolved_plan::{AppBinding, BOUND_APPS, bound_apps, parse_bindings};
use veyndo_kernel::store::OfferTerms;
use veyndo_shop::store::settings;

/// An app to bind to a model. Without a version the binding follows the installed one.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct BindAppReq {
    app: String,
    #[serde(default)]
    version: Option<String>,
}

fn requested(binds: &[BindAppReq], shop: &ShopCapabilities) -> Vec<AppBinding> {
    binds
        .iter()
        .map(|bind| {
            let app = bind.app.trim();
            AppBinding {
                app: app.to_owned(),
                version: bind.version.clone().unwrap_or_else(|| {
                    // An app that is not installed stays unbound to a version; the plan refuses it.
                    shop.installed(app)
                        .map_or_else(|| "*".into(), |version| format!("^{version}"))
                }),
            }
        })
        .collect()
}

/// Writes the apps a merchant bound into the model, together with those its sources already carry.
pub(super) fn bind_apps(
    def: &mut ModelDefinition,
    inherited: Vec<AppBinding>,
    binds: &[BindAppReq],
    shop: &ShopCapabilities,
) -> Result<()> {
    let mut bindings = inherited;
    let default = def.parameters.get(BOUND_APPS).map(|spec| &spec.default);
    if let Some(stated) = def
        .values
        .get(BOUND_APPS)
        .or(default.and_then(Option::as_ref))
    {
        bindings.extend(parse_bindings(stated).map_err(bad)?);
    }
    bindings.extend(requested(binds, shop));
    if bindings.is_empty() {
        return Ok(());
    }
    bindings.sort_by(|a, b| (&a.app, &a.version).cmp(&(&b.app, &b.version)));
    bindings.dedup();
    let value = json!(bindings);
    parse_bindings(&value).map_err(bad)?;
    def.parameters
        .entry(BOUND_APPS.into())
        .or_insert_with(|| ParameterSpec {
            value_type: "array".into(),
            required: true,
            unit: None,
            default: None,
        });
    def.values.insert(BOUND_APPS.into(), value);
    Ok(())
}

/// The apps the source models of a composition are bound to.
pub(super) fn inherited_apps(profiles: &[BusinessModelProfile]) -> Result<Vec<AppBinding>> {
    let mut found = Vec::new();
    for profile in profiles {
        found.extend(bound_apps(profile).map_err(bad)?);
    }
    Ok(found)
}

/// The kernel lock of a compiled model: one obligation per commitment of a composition, otherwise one per capability.
pub(super) fn kernel_lock(compiled: &CompiledModel) -> Result<KernelModelLock> {
    let mut parameters: BTreeMap<String, Value> = BTreeMap::new();
    for (namespace, values) in &compiled.parameter_bindings {
        for (name, value) in values {
            let scoped = if namespace.is_empty() {
                name.clone()
            } else {
                format!("{namespace}::{name}")
            };
            parameters.insert(scoped, value.clone());
        }
    }
    let composed = parameters.contains_key("composedOf");
    let obligations = if composed {
        // A shared capability can serve several independent promises. Bind each
        // commercial line once, regardless of provider deduplication.
        let mut lines = composition_obligations(
            parameters
                .get("commitments")
                .ok_or_else(|| bad("missing commitments"))?,
        )?;
        lines.extend(relations::steps(&parameters, &lines)?);
        relations::moments(&parameters, &mut lines)?;
        lines
    } else {
        compiled
            .entries
            .iter()
            .map(|(full_key, entry)| KernelObligationNode {
                node_key: full_key.clone(),
                debtor_party: "merchant".into(),
                creditor_party: "buyer".into(),
                type_uri: format!("veyndo:capability:{}", entry.capability),
                payload: serde_json::to_value(entry).unwrap_or_default(),
                state: KernelObligationState::Ready,
                trigger_kind: "manual".into(),
            })
            .collect()
    };
    let edges = if composed {
        relations::edges(&parameters, &obligations)?
    } else {
        Vec::new()
    };
    let required_capabilities: Vec<String> = compiled
        .entries
        .values()
        .map(|e| e.capability.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    Ok(KernelModelLock {
        id: format!("{}@{}", compiled.root_id, compiled.root_version),
        model_id: compiled.root_id.clone(),
        version: compiled.root_version.clone(),
        project_lock_digest: canonical_sha256(&required_capabilities).map_err(internal)?,
        digest: compiled.digest.clone(),
        definition: KernelModelDef {
            model_id: compiled.root_id.clone(),
            version: compiled.root_version.clone(),
            required_capabilities,
            parameters,
            obligations,
            edges,
        },
    })
}

const UNBOUND_TARIFF: &str = "a tariff is published with composeProfiles";

/// Whether a definition states a tariff on one of its commitments. Only a composition binds commitments one by one.
fn states_tariff(definition: &ModelDefinition) -> bool {
    definition
        .values
        .get("commitments")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .any(|line| line.get("tariff").is_some_and(|tariff| !tariff.is_null()))
}

/// Whether a definition is a composition of profiles, whose lines are promised one by one.
fn is_composition(definition: &ModelDefinition) -> bool {
    definition.values.contains_key("composedOf")
}

/// Refuse a price or a term under a name nobody reads.
pub(super) fn admit_terms(definitions: &[ModelDefinition]) -> Result<()> {
    for def in definitions {
        let defaults =
            (def.parameters.iter()).filter_map(|(name, spec)| Some((name, spec.default.as_ref()?)));
        sale::admit_parameters(def.values.iter().chain(defaults))?;
    }
    Ok(())
}

/// Stores every definition under its own digest. A version that is already published with other content,
/// by this shop or as a built-in model, refuses the whole transaction, and so does a new one whose relations
/// exclude each other or cannot renew by the plans its products have in this shop; the refusal names it. Every publication takes
/// the rows in the same order, so two that share parts wait for each other and both succeed.
pub(super) async fn store_definitions(
    tx: &mut sqlx::PgConnection,
    t: &str,
    registry: &ModelRegistry,
    definitions: &[ModelDefinition],
) -> Result<()> {
    let stored = order_store::list_model_definitions(tx, t).await?;
    let published = registry_of(&published_definitions(&stored)?)?;
    let mut definitions: Vec<_> = definitions.iter().collect();
    definitions.sort_by_key(|def| (&def.id, &def.version));
    for def in definitions {
        if states_tariff(def) && !is_composition(def) {
            return Err(bad(UNBOUND_TARIFF));
        }
        if is_built_in(&def.id, &def.version) {
            return Err(order_store::published_with_other_content(
                &def.id,
                &def.version,
            ));
        }
        let exact = format!("={}", def.version);
        let own = registry.compile(&def.id, &exact).map_err(bad)?;
        // A row of an earlier release can carry the digest of another model, so its content decides.
        if published
            .compile(&def.id, &exact)
            .is_ok_and(|known| known.digest == own.digest)
        {
            continue;
        }
        // A product of this shop can have a plan that the caller, or the shop a bundle comes from, does not know.
        let products = relations::products_of(def)?;
        let renewing = sale::renewing(&mut *tx, t, &products).await?;
        relations::admit_definition(def, &renewing).map_err(|e| refused_offer(def, e))?;
        let pinned = wire(registry.pinned(def).map_err(bad)?)?;
        order_store::save_model_definition(tx, t, &def.id, &def.version, &own.digest, &pinned)
            .await?;
    }
    Ok(())
}

/// Publishes a compiled model, so that an agreement can bind it, and puts it on sale unless the shop sells another version.
/// Each version of a composition has an offer of its own. `texts` are what the caller states about the offer.
pub(super) async fn publish_model(
    tx: &mut sqlx::PgConnection,
    t: &str,
    compiled: &CompiledModel,
    texts: Option<(&Texts, Languages<'_>)>,
) -> Result<()> {
    let lock = kernel_lock(compiled)?;
    veyndo_orders::ports::kernel()?
        .store_model_lock(&mut *tx, t, &lock)
        .await?;
    let settings = settings::shared(&mut *tx, t).await?;
    let versions = held_versions(&mut *tx, t, &lock).await?;
    if !lock.is_composition() {
        let stored = order_store::list_model_definitions(&mut *tx, t).await?;
        let sales = Sales::new(&settings.active_business_models, &versions);
        if !sales.takes_over(&stored, &lock.model_id, &lock.version) {
            return match texts {
                Some((stated, _)) if !stated.is_empty() => Err(conflict(
                    "This shop sells another version of the model; activate this one before you name its offer",
                )),
                _ => Ok(()),
            };
        }
    }
    put_on_sale(tx, t, &lock, &versions, texts).await
}

/// The name of the offer that sells a lock.
fn offer_name(lock: &KernelModelLock) -> String {
    sale::offer_id(if lock.is_composition() {
        &lock.id
    } else {
        &lock.model_id
    })
}

async fn versions_of(
    tx: &mut sqlx::PgConnection,
    t: &str,
    lock: &KernelModelLock,
) -> Result<Vec<KernelOfferVersion>> {
    PgKernelStore::offer_versions_in_conn(tx, t, &offer_name(lock))
        .await
        .map_err(map_kernel_err)
}

/// The versions of the offer that sells a lock, held for a change: a new price or name another request is just storing is
/// taken over instead of lost.
async fn held_versions(
    tx: &mut sqlx::PgConnection,
    t: &str,
    lock: &KernelModelLock,
) -> Result<Vec<KernelOfferVersion>> {
    PgKernelStore::lock_offer_in_conn(&mut *tx, t, &offer_name(lock))
        .await
        .map_err(map_kernel_err)?;
    versions_of(tx, t, lock).await
}

/// What the offer of a composition was called before: each version has an offer of its own, and a new one keeps the texts
/// of the version published last.
async fn earlier_terms(
    tx: &mut sqlx::PgConnection,
    t: &str,
    lock: &KernelModelLock,
) -> Result<Option<BTreeMap<String, Value>>> {
    let mut earlier: Vec<_> = order_store::list_model_definitions(&mut *tx, t)
        .await?
        .into_iter()
        .filter(|row| row.model_id == lock.model_id && row.version != lock.version)
        .collect();
    earlier.sort_by_key(|row| std::cmp::Reverse(row.published_at));
    let ids: Vec<String> = earlier
        .iter()
        .map(|row| sale::offer_id(&format!("{}@{}", row.model_id, row.version)))
        .collect();
    let mut newest: BTreeMap<String, BTreeMap<String, Value>> =
        PgKernelStore::versions_of_offers_in_conn(tx, t, &ids)
            .await
            .map_err(map_kernel_err)?
            .into_iter()
            .map(|offer| (offer.id, offer.parameters))
            .collect();
    Ok(ids.iter().find_map(|id| newest.remove(id)))
}

/// The version of an offer that is on sale, else its newest one.
fn sold_version(versions: &[KernelOfferVersion]) -> Option<&KernelOfferVersion> {
    (versions.iter().find(|offer| offer.active)).or_else(|| versions.last())
}

/// What the offer of a model states once it sells this version: the prices and terms it last had for it, the name it has
/// now, and the texts stated here.
async fn terms_on_sale(
    tx: &mut sqlx::PgConnection,
    t: &str,
    lock: &KernelModelLock,
    versions: &[KernelOfferVersion],
    texts: Option<(&Texts, Languages<'_>)>,
) -> Result<BTreeMap<String, Value>> {
    let sold = sold_version(versions);
    let same = sold.filter(|offer| offer.model_lock_id == lock.id);
    let before = (versions.iter().rev()).find(|offer| offer.model_lock_id == lock.id);
    let terms = same.or(before).map(|offer| &offer.parameters);
    let mut parameters = terms.unwrap_or(&lock.definition.parameters).clone();
    if let Some(sold) = sold {
        offer_texts::carry(&mut parameters, &sold.parameters)?;
    } else if lock.is_composition()
        && let Some(earlier) = earlier_terms(tx, t, lock).await?
    {
        offer_texts::carry(&mut parameters, &earlier)?;
    }
    if let Some((texts, languages)) = texts {
        offer_texts::state(&mut parameters, texts, languages)?;
    }
    Ok(parameters)
}

/// The name buyers will read in the main language once this model is published with these texts; the texts are checked.
async fn name_on_sale(
    a: &App,
    t: &str,
    compiled: &CompiledModel,
    stated: &Texts,
) -> Result<Option<String>> {
    let lock = kernel_lock(compiled)?;
    let mut tx = a.core.db.begin().await?;
    let settings = settings::shared(&mut tx, t).await?;
    let versions = versions_of(&mut tx, t, &lock).await?;
    let texts = Some((stated, settings.languages()));
    let terms = terms_on_sale(&mut tx, t, &lock, &versions, texts).await?;
    let main = &settings.main_locale;
    Ok(offer_texts::shown(&terms, Reader { locale: main, main }).name)
}

/// Lets the offer of a model sell this version of it, with the prices and terms it last had for that version and under the
/// name it has now, or the one stated here. An offer that sells the version already keeps its state, also when it was
/// withdrawn; another name makes a new version of it.
async fn put_on_sale(
    tx: &mut sqlx::PgConnection,
    t: &str,
    lock: &KernelModelLock,
    versions: &[KernelOfferVersion],
    texts: Option<(&Texts, Languages<'_>)>,
) -> Result<()> {
    let parameters = terms_on_sale(&mut *tx, t, lock, versions, texts).await?;
    let sold = sold_version(versions);
    if let Some(same) = sold.filter(|offer| offer.model_lock_id == lock.id) {
        if parameters == same.parameters {
            return Ok(());
        }
        if !same.active {
            return Err(conflict(
                "This offer is withdrawn; put it on sale again before you name it",
            ));
        }
    }
    if sold.is_none() && parameters == lock.definition.parameters {
        let first = KernelOfferVersion {
            tenant: t.to_string(),
            id: offer_name(lock),
            model_lock_id: lock.id.clone(),
            offer_version: 1,
            digest: lock.digest.clone(),
            parameters,
            active: true,
        };
        return PgKernelStore::publish_offer_in_conn(tx, &first)
            .await
            .map_err(map_kernel_err);
    }
    let terms = OfferTerms {
        model_lock_id: &lock.id,
        parameters,
    };
    PgKernelStore::publish_next_offer_in_conn(tx, t, &offer_name(lock), None, terms)
        .await
        .map(drop)
        .map_err(map_kernel_err)
}

/// A stored definition as it compiles today. None when its digest is another one, as for a model that was compiled as part
/// of another one.
fn as_published(
    stored: &[order_store::StoredModelDefinition],
    row: &order_store::StoredModelDefinition,
) -> Result<Option<CompiledModel>> {
    let compiled = registry_of(&published_definitions(stored)?)?
        .compile(&row.model_id, &format!("={}", row.version));
    Ok(compiled
        .ok()
        .filter(|compiled| compiled.digest == row.compiled_digest))
}

/// Publish a definition the shop keeps without a lock, so that an agreement on it takes over the prices it states. A
/// model that was compiled as part of another one has no digest of its own and stays as it is.
pub(super) async fn publish_stored_model(
    tx: &mut sqlx::PgConnection,
    t: &str,
    stored: &[order_store::StoredModelDefinition],
    row: &order_store::StoredModelDefinition,
) -> Result<()> {
    let id = format!("{}@{}", row.model_id, row.version);
    match PgKernelStore::get_model_lock_in_conn(&mut *tx, t, &id).await {
        Ok(_) => return Ok(()),
        Err(missing) if missing.code == "validation_error" => {}
        Err(failed) => return Err(map_kernel_err(failed)),
    }
    let composed = row.definition.pointer("/values/composedOf").is_some();
    match as_published(stored, row)? {
        Some(compiled) => publish_model(tx, t, &compiled, None).await,
        None if composed => Err(conflict(
            "the stored composition does not match its digest; publish it as a new version",
        )),
        None => Ok(()),
    }
}

/// Puts the versions on sale that the settings name now. Refuses one the shop has not published in exactly this version.
pub(crate) async fn activate_models(
    tx: &mut sqlx::PgConnection,
    t: &str,
    models: &[BusinessModelRef],
) -> Result<()> {
    let stored = order_store::list_model_definitions(&mut *tx, t).await?;
    for model in models {
        if !published_model(&stored, model).is_some_and(|(_, p)| p.version == model.version) {
            return Err(conflict(&format!(
                "Business model {}@{} is not published in this shop",
                model.id, model.version
            )));
        }
        let own = (stored.iter())
            .find(|row| (&row.model_id, &row.version) == (&model.id, &model.version));
        let compiled = own.map_or(Ok(None), |row| as_published(&stored, row))?;
        let Some(compiled) = compiled else {
            let id = sale::offer_id(&model.id);
            let offers = PgKernelStore::offer_versions_in_conn(&mut *tx, t, &id)
                .await
                .map_err(map_kernel_err)?;
            if offers.is_empty() {
                continue;
            }
            return Err(conflict(&format!(
                "Business model {}@{} cannot replace the version the shop sells; publish it as a version of its own first",
                model.id, model.version
            )));
        };
        // Each version of a composition keeps the lock and the offer it was published with.
        if own.is_some_and(|row| row.definition.pointer("/values/composedOf").is_some()) {
            continue;
        }
        let lock = kernel_lock(&compiled)?;
        veyndo_orders::ports::kernel()?
            .store_model_lock(&mut *tx, t, &lock)
            .await?;
        let versions = held_versions(&mut *tx, t, &lock).await?;
        put_on_sale(&mut *tx, t, &lock, &versions, None).await?;
    }
    Ok(())
}

/// Compiles, resolves and publishes business models. A preview returns the plan a person reviews; its
/// digest names exactly what publishing will do.
pub(super) async fn exec_compile_models(
    a: &App,
    h: &RequestContext,
    t: &str,
    mut req: CompileModelReq,
) -> Result<Value> {
    if req
        .definitions
        .iter()
        .any(|d| d.parameters.contains_key("composedOf") || d.values.contains_key("composedOf"))
    {
        return Err(bad("composedOf is reserved; use composeProfiles"));
    }
    admit_terms(&req.definitions)?;
    let composed = !req.compose_profiles.is_empty();
    if !composed && (req.preview_only || req.reviewed_digest.is_some()) {
        return Err(bad("preview requires composeProfiles"));
    }
    let shop = ShopCapabilities::load(a, h, t).await?;
    let judged = super::expand_composition(a, t, &mut req, &shop).await?;
    if !composed && !req.bind_apps.is_empty() {
        // The request can bring several versions of the root; the one it asks for gets the apps.
        let version = registry_of(&req.definitions)?
            .compile(&req.root_id, &req.version_req)
            .map_err(bad)?
            .root_version;
        let root = req
            .definitions
            .iter_mut()
            .find(|d| d.id == req.root_id && d.version == version)
            .ok_or_else(|| bad("bindApps needs the definition of the root model"))?;
        bind_apps(root, Vec::new(), &req.bind_apps, &shop)?;
    }
    let registry = registry_of(&req.definitions)?;
    let compiled = registry
        .compile(&req.root_id, &req.version_req)
        .map_err(bad)?;
    let profile = compiled_profile(compiled.clone())?;
    let plan = shop.plan(&profile)?;
    let reviewed = offer_texts::reviewed(&plan.digest, &req.translations)?;
    if req.preview_only {
        let name = name_on_sale(a, t, &compiled, &req.translations).await?;
        let surfaces: Vec<_> = veyndo_host::tasks::SurfaceChannel::ALL
            .into_iter()
            .map(|channel| plan.surface(channel))
            .collect();
        let mut preview = json!({
            "rootId": req.root_id,
            "offerName": name,
            "digest": compiled.digest,
            "reviewedDigest": reviewed,
            "planDigest": plan.digest,
            "boundApps": plan.bound_apps,
            "missingBindings": plan.missing_bindings(),
            "surfaces": surfaces,
            "offerPlan": profile.compile_offer_plan().map_err(bad)?,
        });
        if let (Some(fields), Some(judged)) = (preview.as_object_mut(), &judged) {
            fields.insert("relations".into(), json!(judged.relations));
            fields.insert("implied".into(), json!(judged.implied));
            fields.insert("choices".into(), json!(judged.choices));
            fields.insert("later".into(), json!(judged.later));
        }
        return Ok(preview);
    }
    if composed && req.reviewed_digest.as_deref() != Some(&reviewed) {
        return Err(conflict("offer or surface changed; preview again"));
    }
    let mut tx = a.core.db.begin().await?;
    // The settings first, as a release takes them, so that the two wait for each other.
    let settings = settings::shared(&mut tx, t).await?;
    store_definitions(&mut tx, t, &registry, &req.definitions).await?;
    let texts = Some((&req.translations, settings.languages()));
    publish_model(&mut tx, t, &compiled, texts).await?;
    tx.commit().await?;
    let name = name_on_sale(a, t, &compiled, &Texts::new()).await?;
    let mut published = wire(&compiled)?;
    if let Some(fields) = published.as_object_mut() {
        fields.insert("offerName".into(), json!(name));
        fields.insert("planDigest".into(), json!(plan.digest));
        fields.insert("boundApps".into(), json!(plan.bound_apps));
        fields.insert("missingBindings".into(), json!(plan.missing_bindings()));
    }
    Ok(published)
}

/// The published model a caller names, by its id or as the complete profile. A stated profile has to be
/// the published one: another content or digest would leave the shop under a name it never published.
fn exported_profile(
    req: &HandoverExportReq,
    stored: &[order_store::StoredModelDefinition],
    sales: &Sales,
) -> Result<BusinessModelProfile> {
    let (id, version) = match (&req.profile, &req.profile_id) {
        (Some(stated), _) => (&stated.id, Some(&stated.version)),
        (None, Some(id)) => (id, None),
        (None, None) => return Err(bad("Either profile or profileId is required")),
    };
    let own = match version {
        None => sales.profile(stored, id)?,
        Some(v) if stored.iter().any(|d| (&d.model_id, &d.version) == (id, v)) => {
            build_custom_profile_version(stored, id, &format!("={v}"))?
        }
        Some(_) => None,
    };
    let published = own.map_or_else(|| load_builtin_profile(id), Ok);
    let Some(stated) = &req.profile else {
        return published;
    };
    published
        .ok()
        .filter(|published| digest(published) == digest(stated))
        .ok_or_else(|| {
            conflict(&format!(
                "{id}@{} is not published in this shop with this content",
                stated.version
            ))
        })
}

pub(super) async fn handover_export_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<HandoverExportReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let policy = DeveloperRolePolicy {
        agent_id: h
            .principal
            .user
            .clone()
            .unwrap_or_else(|| "operator".into()),
        project_id: t.clone(),
        allowed_sandbox_permissions: BTreeSet::new(),
        requires_operator_approval_for_publish: true,
    };
    policy
        .can_publish_production(req.operator_approved)
        .map_err(bad)?;
    let (settings, _) = shop_settings(&a.core, &t).await?;
    let mut tx = a.core.db.begin().await?;
    let stored = order_store::list_model_definitions(&mut tx, &t).await?;
    let sales = Sales::read(&mut tx, &t, &stored, &settings.active_business_models).await?;
    tx.commit().await?;
    let profile = exported_profile(&req, &stored, &sales)?;
    let plan = ShopCapabilities::load(&a, &h, &t).await?.plan(&profile)?;
    let (portable, omitted) = portable(published_definitions(&stored)?);
    let name = format!("{}@{}", profile.id, profile.version);
    admit_handover(&omitted, &name)?;
    let registry = registry_of(&portable)?;
    let mut definitions = Vec::with_capacity(portable.len());
    for def in portable {
        // The importer computes the same digests from the bundle.
        let compiled = registry
            .compile(&def.id, &format!("={}", def.version))
            .map_err(bad)?;
        definitions.push((def, compiled.digest));
    }
    let bundle = handover_to_production(
        crate::project::host_catalog(),
        &profile,
        &plan,
        &policy,
        req.operator_approved,
        PortableModels {
            definitions,
            omitted: omitted.into_keys().collect(),
        },
    )
    .map_err(bad)?;
    Ok(Json(wire(bundle)?))
}

/// The parts of a bundle the import reads. Everything else is covered by the bundle's own digest.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HandoverImport {
    profile: BusinessModelProfile,
    #[serde(default)]
    definitions: Vec<ModelDefinition>,
    #[serde(default)]
    model_digests: BTreeMap<String, String>,
    #[serde(default)]
    digest: Option<String>,
    #[serde(default)]
    contains_secrets: bool,
}

/// The model a bundle hands over, compiled from its own definitions or recognised as a built-in one.
/// Nothing in the bundle is believed: each digest is computed again and has to match what it states.
fn verified_model(
    import: &HandoverImport,
    registry: &ModelRegistry,
) -> Result<(BusinessModelProfile, Option<CompiledModel>)> {
    let differs = |what: &str| {
        conflict(&format!(
            "The digest of {what} does not match its content; export the bundle again"
        ))
    };
    for def in &import.definitions {
        let key = format!("{}@{}", def.id, def.version);
        let compiled = registry
            .compile(&def.id, &format!("={}", def.version))
            .map_err(bad)?;
        if import
            .model_digests
            .get(&key)
            .is_some_and(|stated| *stated != compiled.digest)
        {
            return Err(differs(&key));
        }
    }
    let stated = &import.profile;
    let key = format!("{}@{}", stated.id, stated.version);
    let included = import
        .definitions
        .iter()
        .any(|d| d.id == stated.id && d.version == stated.version);
    if included {
        let compiled = registry
            .compile(&stated.id, &format!("={}", stated.version))
            .map_err(bad)?;
        let profile = compiled_profile(compiled.clone())?;
        if digest(&profile) != digest(stated) {
            return Err(differs(&key));
        }
        return Ok((profile, Some(compiled)));
    }
    let builtin = load_builtin_profile(&stated.id)
        .map_err(|_| conflict(&format!("The bundle does not contain the model {key}")))?;
    if digest(&builtin) != digest(stated) {
        return Err(differs(&key));
    }
    Ok((builtin, None))
}

/// The other combined offers of a bundle that have a plan in this shop. The rest is stored and can be
/// published once the shop has what it needs.
fn runnable_compositions(
    definitions: &[ModelDefinition],
    registry: &ModelRegistry,
    shop: &ShopCapabilities,
    exported: &BusinessModelProfile,
) -> Result<Vec<CompiledModel>> {
    let mut runnable = Vec::new();
    for def in definitions {
        if (&def.id, &def.version) == (&exported.id, &exported.version) || !is_composition(def) {
            continue;
        }
        let compiled = registry
            .compile(&def.id, &format!("={}", def.version))
            .map_err(bad)?;
        if shop.plan(&compiled_profile(compiled.clone())?).is_ok() {
            runnable.push(compiled);
        }
    }
    Ok(runnable)
}

pub(super) async fn handover_import_http(
    State(a): State<App>,
    h: RequestContext,
    Json(bundle): Json<Value>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    crate::auth::permit(&h, "settings.write")?;
    let import: HandoverImport =
        serde_json::from_value(bundle.clone()).map_err(|e| bad(e.to_string()))?;
    if import.contains_secrets {
        return Err(bad(
            "This bundle states that it contains secrets, so it is not imported. The format has no field for them, and nobody looks at its values",
        ));
    }
    if import
        .digest
        .as_ref()
        .is_some_and(|stated| *stated != bundle_digest(&bundle))
    {
        return Err(conflict(
            "The digest of the bundle does not match its content; export the bundle again",
        ));
    }
    admit_terms(&import.definitions)?;
    let registry = registry_of(&import.definitions)?;
    let (profile, compiled) = verified_model(&import, &registry)?;
    let shop = ShopCapabilities::load(&a, &h, &t).await?;
    let plan = shop.plan(&profile)?;
    let mut offered = runnable_compositions(&import.definitions, &registry, &shop, &profile)?;
    offered.extend(compiled);
    offered.sort_by(|a, b| (&a.root_id, &a.root_version).cmp(&(&b.root_id, &b.root_version)));
    profile
        .freeze(crate::project::host_catalog())
        .map_err(bad)?;
    let mut tx = a.core.db.begin().await?;
    settings::shared(&mut tx, &t).await?;
    store_definitions(&mut tx, &t, &registry, &import.definitions).await?;
    for model in &offered {
        publish_model(&mut tx, &t, model, None).await?;
    }
    tx.commit().await?;
    let storefront = plan.surface(veyndo_host::tasks::SurfaceChannel::Storefront);
    Ok(Json(json!({
        "importedTenant": t,
        "profileId": profile.id,
        "importedDefinitions": import.definitions.len(),
        "planDigest": plan.digest,
        "missingBindings": plan.missing_bindings(),
        "tasksCount": storefront.tasks.len(),
        "containsSecrets": false,
    })))
}
