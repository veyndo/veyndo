//! Host HTTP routes uniting PostgreSQL-backed modular commerce primitives (models, agreements, capacities, entitlements, rentals, metered usage, settlement splits, reconciliation, live TaskSpecs, design plans, handover and release checks).
use crate::auth::SecureRoutes;
use crate::foundation::{App, merchant};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock, RwLock};
use veyndo_checkout::domain::draft_selection::DraftSelection;
use veyndo_core::document::lenient;
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::{header as req_header, tenant};
use veyndo_core::{Error, Result, StatusCode, bad, conflict, uid};
use veyndo_host::autonomous::{DeveloperRolePolicy, handover_to_production_with_definitions};
use veyndo_host::composition::{ModelDefinition, ModelRegistry};
use veyndo_host::design_system::{
    apply_scoped_region_patch, audit_direction, plan_site_from_tasks, propose_three_directions,
    publish_site,
};
use veyndo_host::profile::BusinessModelProfile;
use veyndo_host::tasks::{
    SurfaceChannel, SurfacePlan, compile_surface_plan, compile_surface_plan_from_contracts,
};
use veyndo_host::templates::TemplateCatalog;
use veyndo_identity::permit;
use veyndo_inventory::store::allocations as cap_store;
use veyndo_kernel::algebra::{AlgebraicBlueprint, compile_algebraic_model};
use veyndo_kernel::allocation::{
    ResourcePool as KernelResourcePool, ResourceRef as KernelResourceRef,
    TimeWindow as KernelTimeWindow,
};
use veyndo_kernel::binding::{
    ModelDefinition as KernelModelDef, ModelLock as KernelModelLock,
    OfferVersion as KernelOfferVersion,
};
use veyndo_kernel::effects::{
    Attestation as KernelAttestation, DeterministicEffectAdapter,
    MeterReading as KernelMeterReading,
};
use veyndo_kernel::eis::{
    EisExecutionTrace, all_eis_verbs, build_action_space_report, execute_eis_verb_traced,
    normalize_eis_verb_name, register_wasm_evaluator_persistent, sync_and_collect_evaluators,
};
use veyndo_kernel::ledger::{
    LedgerAccount as KernelLedgerAccount, LedgerEntry as KernelLedgerEntry,
    LedgerTransaction as KernelLedgerTransaction,
};
use veyndo_kernel::obligation_dag::{
    ObligationNode as KernelObligationNode, ObligationState as KernelObligationState,
};
use veyndo_kernel::principal::{Mandate as KernelMandate, Principal as KernelPrincipal};
use veyndo_kernel::store::PgKernelStore;
use veyndo_kernel::traits::{
    IdempotencyKey as KernelIdempotencyKey, KernelRegistry as KernelPortRegistry,
    ProjectLock as KernelProjectLock, RequestScope as KernelRequestScope, ValuationPort,
    canonical_sha256,
};
use veyndo_kernel::valuation::{ReferenceLinearValuation, ValuationInput};
use veyndo_orders::domain::obligations::{FulfilmentKind, Obligation, ObligationState};
use veyndo_orders::domain::reconciliation::ReconciliationPlan;
use veyndo_orders::store::commerce_models as order_store;
use veyndo_payments::domain::payouts::SettlementSplit;
use veyndo_payments::domain::subscriptions::{Outcome as CycleOutcome, entitlement_directive};
use veyndo_payments::store::settlement_splits as split_store;
use veyndo_pricing::domain::metering::UsageTariff;
use veyndo_pricing::domain::offer::SubjectRef;
use veyndo_pricing::store::metering as meter_store;
use veyndo_shop::service::read_cache::config as shop_settings;
use veyndo_shop::types::settings::BusinessModelRef;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResourceBinding {
    line_id: String,
    resource_key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfileReference {
    id: String,
    version: String,
    #[serde(default)]
    resources: Vec<ResourceBinding>,
    #[serde(default)]
    products: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CompileModelReq {
    #[serde(default)]
    compose_profiles: Vec<ProfileReference>,
    #[serde(default)]
    preview_only: bool,
    #[serde(default)]
    reviewed_digest: Option<String>,
    root_id: String,
    #[serde(default = "star")]
    version_req: String,
    definitions: Vec<ModelDefinition>,
}
fn star() -> String {
    "*".into()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BindAgreementReq {
    agreement_id: Option<String>,
    model_id: String,
    model_version: String,
    compiled_digest: String,
    #[serde(default)]
    providers: Value,
    #[serde(default)]
    obligations: Value,
    open_obligations: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettleAgreementReq {
    agreement_id: String,
    revision: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RetireCheckReq {
    provider: String,
    version: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PoolReq {
    resource_key: String,
    total_capacity: i32,
    #[serde(default = "unit_default")]
    unit: String,
}
fn unit_default() -> String {
    "unit".into()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReserveCapReq {
    id: Option<String>,
    resource_key: String,
    order_id: Option<String>,
    starts_at: i64,
    ends_at: i64,
    quantity: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReleaseCapReq {
    id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GrantEntitlementReq {
    id: Option<String>,
    order_id: String,
    subject_id: String,
    holder_id: String,
    #[serde(default)]
    paid: bool,
    valid_from: Option<i64>,
    valid_until: Option<i64>,
    max_uses: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TransitionEntitlementReq {
    id: String,
    action: String,
    revision: i64,
    new_valid_until: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CycleDriveReq {
    entitlement_id: String,
    revision: i64,
    subscription_status: String,
    cycle_outcome: String,
    new_valid_until: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateRentalReq {
    id: Option<String>,
    order_id: String,
    resource_key: String,
    allocation_id: Option<String>,
    #[serde(default)]
    deposit_minor: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TransitionRentalReq {
    id: String,
    action: String,
    revision: i64,
    #[serde(default)]
    damage_minor: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecordMeterReq {
    subscription_id: String,
    external_event_id: String,
    source: String,
    meter_unit: String,
    quantity: i64,
    period_key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RateMeterReq {
    subscription_id: String,
    period_key: String,
    tariff_version: String,
    currency: String,
    meter_unit: String,
    tariff: UsageTariff,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecordSplitReq {
    order_id: String,
    split: SettlementSplit,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReleasePayoutReq {
    order_id: String,
    party_id: String,
    revision: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RefundSplitReq {
    order_id: String,
    refund_minor: i64,
    revision: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReconcileReq {
    order_id: String,
    #[serde(default)]
    open_balance_minor: i64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct DiscoverQuery {
    #[serde(deserialize_with = "lenient")]
    q: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DesignPlanReq {
    profile_id: String,
    brand_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HandoverExportReq {
    profile: Option<BusinessModelProfile>,
    profile_id: Option<String>,
    #[serde(default)]
    operator_approved: bool,
}

/// Freeze a composition into an ordinary model definition, so Studio, agents and
/// storefronts consume the same version even after a source profile changes.
fn compose_definition(
    id: &str,
    version: &str,
    mut profiles: Vec<BusinessModelProfile>,
) -> Result<ModelDefinition> {
    use veyndo_host::composition::{ModelEntry, ParameterSpec};
    if profiles.is_empty() || profiles.len() > 64 || load_builtin_profile(id).is_ok() {
        return Err(bad("choose 1–64 models and a new business model id"));
    }
    profiles.sort_by(|a, b| a.id.cmp(&b.id));
    let mut entries = Vec::new();
    let mut lines = Vec::new();
    let mut sources = BTreeMap::new();
    let mut requirements = BTreeMap::new();
    let mut parameters = BTreeMap::new();
    for p in &profiles {
        let plan = p.compile_offer_plan().map_err(bad)?;
        if p.id == id || plan.lines.is_empty() || sources.contains_key(&p.id) {
            return Err(bad(format!(
                "invalid, duplicate or undeclared model {}",
                p.id
            )));
        }
        let mut source_params = p.parameters.clone();
        source_params.remove("bindings");
        sources.insert(
            p.id.clone(),
            json!({"version":p.version,"parameters":source_params}),
        );
        for req in &p.capabilities {
            if let Some(prev) = requirements.insert(req.id.clone(), req.version.clone())
                && prev != req.version
            {
                return Err(bad(format!("conflicting ranges for {}", req.id)));
            }
        }
        for mut line in plan.lines {
            line.line_id = format!("{}:{}", p.id, line.line_id);
            if line.resource_key.is_none() {
                line.resource_key = p
                    .parameters
                    .get("resourceKey")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
            }
            if line.resource_key.is_none() && line.resource_type == "capacity_window" {
                line.resource_key = Some(p.id.clone());
            }
            lines.push(line);
        }
    }
    for (i, (capability, version)) in requirements.into_iter().enumerate() {
        entries.push(ModelEntry::Capability {
            entry_id: format!("c{i}"),
            capability,
            version,
            unit: None,
        });
    }
    let mut values = BTreeMap::new();
    for (name, kind, value) in [
        ("commitments", "array", json!(lines)),
        ("composedOf", "object", json!(sources)),
    ] {
        parameters.insert(
            name.to_string(),
            ParameterSpec {
                value_type: kind.into(),
                required: true,
                unit: None,
                default: None,
            },
        );
        values.insert(name.to_string(), value);
    }
    let definition = ModelDefinition {
        id: id.into(),
        version: version.into(),
        parameters,
        values,
        entries,
        exports: Vec::new(),
    };
    let row = order_store::StoredModelDefinition {
        model_id: id.into(),
        version: version.into(),
        compiled_digest: String::new(),
        definition: json!(&definition),
    };
    build_custom_profile_from_stored(&[row], id)?;
    Ok(definition)
}

async fn expand_composition(a: &App, t: &str, req: &mut CompileModelReq) -> Result<()> {
    if req.compose_profiles.is_empty() {
        return Ok(());
    }
    if !req.definitions.is_empty() || req.compose_profiles.len() > 64 {
        return Err(bad(
            "composeProfiles requires an empty definitions array and at most 64 references",
        ));
    }
    let version = req
        .version_req
        .strip_prefix('=')
        .ok_or_else(|| bad("composition requires an exact =x.y.z version"))?;
    semver::Version::parse(version).map_err(|e| bad(e.to_string()))?;
    let mut tx = a.core.db.begin().await?;
    let defs = order_store::list_model_definitions(&mut tx, t).await?;
    tx.commit().await?;
    let mut profiles = Vec::new();
    let mut products = BTreeMap::new();
    for reference in &req.compose_profiles {
        let mut profile = match build_custom_profile_from_stored(&defs, &reference.id)? {
            Some(p) => p,
            None => load_builtin_profile(&reference.id)?,
        };
        if profile.version != reference.version {
            return Err(conflict("source model changed; reload before composing"));
        }
        let mut bound = BTreeSet::new();
        for binding in &reference.resources {
            let key = binding.resource_key.trim();
            if key.is_empty() || key.len() > 128 || !bound.insert(&binding.line_id) {
                return Err(bad("invalid or duplicate resource binding"));
            }
            let line = profile
                .commitments
                .iter_mut()
                .find(|line| {
                    line.line_id == binding.line_id && line.resource_type == "capacity_window"
                })
                .ok_or_else(|| bad("unknown capacity commitment"))?;
            line.resource_key = Some(key.to_owned());
        }
        for (line, product) in &reference.products {
            if product.trim().is_empty()
                || product.len() > 160
                || !profile.commitments.iter().any(|c| &c.line_id == line)
            {
                return Err(bad("invalid price product binding"));
            }
            products.insert(format!("{}:{line}", profile.id), product.trim().to_owned());
        }
        profiles.push(profile);
    }
    let mut def = compose_definition(&req.root_id, version, profiles)?;
    if !products.is_empty() {
        def.parameters.insert(
            "priceProducts".into(),
            veyndo_host::composition::ParameterSpec {
                value_type: "object".into(),
                required: true,
                unit: None,
                default: None,
            },
        );
        def.values.insert("priceProducts".into(), json!(products));
    }
    req.definitions.push(def);
    Ok(())
}

fn composition_obligations(value: &Value) -> Result<Vec<KernelObligationNode>> {
    let lines: Vec<veyndo_host::profile::CommitmentSpec> =
        serde_json::from_value(value.clone()).map_err(|e| bad(e.to_string()))?;
    if lines.is_empty() {
        return Err(bad("empty composition"));
    }
    Ok(lines
        .into_iter()
        .map(|line| KernelObligationNode {
            node_key: line.line_id.clone(),
            debtor_party: "merchant".into(),
            creditor_party: "buyer".into(),
            type_uri: format!("veyndo:commitment:{}", line.commitment),
            payload: json!(line),
            state: KernelObligationState::Ready,
            trigger_kind: "manual".into(),
        })
        .collect())
}

async fn review_composition(
    a: &App,
    t: &str,
    req: &CompileModelReq,
    compiled: &veyndo_host::composition::CompiledModel,
) -> Result<Option<Value>> {
    if !req.compose_profiles.is_empty() || req.preview_only || req.reviewed_digest.is_some() {
        if req.compose_profiles.is_empty() {
            return Err(bad("preview requires composeProfiles"));
        }
        let row = order_store::StoredModelDefinition {
            model_id: req.root_id.clone(),
            version: compiled.root_version.clone(),
            compiled_digest: compiled.digest.clone(),
            definition: json!(&req.definitions[0]),
        };
        let profile = build_custom_profile_from_stored(&[row], &req.root_id)?
            .ok_or_else(|| bad("missing composition"))?;
        let manifests =
            crate::apps::capability_contract_bridge::load_active_tenant_manifests(a, t).await?;
        let inventory = crate::apps::capability_contract_bridge::build_inventory(&manifests);
        let contracts = filter_relevant_app_contracts(
            &profile,
            inventory
                .apps
                .into_iter()
                .flat_map(|app| app.contracts)
                .collect(),
        );
        let mut surfaces = Vec::new();
        for channel in [
            SurfaceChannel::Storefront,
            SurfaceChannel::Admin,
            SurfaceChannel::Agent,
            SurfaceChannel::Embed,
        ] {
            let resolved = resolve_contracts_with_m3(&profile, channel, contracts.clone())?;
            if !resolved.m3_conflicts.is_empty()
                || resolved.plan.tasks.is_empty()
                || !resolved.plan.missing_bindings.is_empty()
            {
                return Err(conflict(&format!(
                    "unresolved channel {channel:?}: {:?}",
                    resolved.m3_conflicts
                )));
            }
            surfaces.push(resolved.plan);
        }
        let review = canonical_sha256(&(&compiled.digest, &surfaces)).map_err(bad)?;
        if req.preview_only {
            return Ok(Some(
                json!({"rootId":req.root_id,"digest":compiled.digest,"reviewedDigest":review,"surfaces":surfaces,"offerPlan":profile.compile_offer_plan().map_err(bad)?}),
            ));
        }
        if req.reviewed_digest.as_deref() != Some(&review) {
            return Err(conflict("offer or surface changed; preview again"));
        }
    }
    Ok(None)
}

async fn exec_compile_models(a: &App, t: &str, mut req: CompileModelReq) -> Result<Value> {
    if req
        .definitions
        .iter()
        .any(|d| d.parameters.contains_key("composedOf") || d.values.contains_key("composedOf"))
    {
        return Err(bad("composedOf is reserved; use composeProfiles"));
    }
    expand_composition(a, t, &mut req).await?;
    let mut reg = ModelRegistry::default();
    for def in &req.definitions {
        reg.register(def.clone()).map_err(bad)?;
    }
    let compiled = reg.compile(&req.root_id, &req.version_req).map_err(bad)?;
    if let Some(preview) = review_composition(a, t, &req, &compiled).await? {
        return Ok(preview);
    }
    let mut kernel_nodes: Vec<KernelObligationNode> = compiled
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
        .collect();
    let mut kernel_params: BTreeMap<String, Value> = BTreeMap::new();
    for (ns, map) in &compiled.parameter_bindings {
        for (k, v) in map {
            let scoped = if ns.is_empty() {
                k.clone()
            } else {
                format!("{ns}::{k}")
            };
            kernel_params.insert(scoped, v.clone());
        }
    }
    if !req.compose_profiles.is_empty() {
        // A shared capability can serve several independent promises. Bind each
        // commercial line once, regardless of provider deduplication.
        kernel_nodes = composition_obligations(
            kernel_params
                .get("commitments")
                .ok_or_else(|| bad("missing commitments"))?,
        )?;
    }
    let required_capabilities: Vec<String> = compiled
        .entries
        .values()
        .map(|e| e.capability.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let lock_digest = canonical_sha256(&required_capabilities).map_err(bad)?;
    let kernel_lock = KernelModelLock {
        id: format!("{}@{}", compiled.root_id, compiled.root_version),
        model_id: compiled.root_id.clone(),
        version: compiled.root_version.clone(),
        project_lock_digest: lock_digest,
        digest: compiled.digest.clone(),
        definition: KernelModelDef {
            model_id: compiled.root_id.clone(),
            version: compiled.root_version.clone(),
            required_capabilities,
            parameters: kernel_params,
            obligations: kernel_nodes,
            edges: Vec::new(),
        },
    };
    let mut tx = a.core.db.begin().await?;
    veyndo_orders::ports::kernel_projection()?
        .store_model_lock(&mut tx, t, &kernel_lock)
        .await?;
    let default_offer = KernelOfferVersion {
        tenant: t.to_string(),
        id: format!(
            "offer:{}",
            if req.compose_profiles.is_empty() {
                &kernel_lock.model_id
            } else {
                &kernel_lock.id
            }
        ),
        model_lock_id: kernel_lock.id.clone(),
        offer_version: 1,
        digest: kernel_lock.digest.clone(),
        parameters: kernel_lock.definition.parameters.clone(),
        active: true,
    };
    PgKernelStore::publish_offer_in_conn(&mut tx, &default_offer)
        .await
        .map_err(map_kernel_err)?;
    for def in &req.definitions {
        let def_val = serde_json::to_value(def).map_err(|e| bad(e.to_string()))?;
        order_store::save_model_definition(
            &mut tx,
            t,
            &def.id,
            &def.version,
            &compiled.digest,
            &def_val,
        )
        .await?;
    }
    tx.commit().await?;
    serde_json::to_value(compiled).map_err(|e| bad(e.to_string()))
}

async fn compile_models(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<CompileModelReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_compile_models(&a, &t, req).await?))
}

fn build_agreement_model_lock(
    model_id: &str,
    model_version: &str,
    compiled_digest: &str,
    obligations: &Value,
    open_obligations: i64,
) -> Result<KernelModelLock> {
    if compiled_digest.trim().is_empty() {
        return Err(bad("Agreement compiledDigest must not be empty"));
    }
    let mut keys: Vec<String> = obligations
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .filter(|s| !s.trim().is_empty())
                .collect()
        })
        .unwrap_or_default();
    let target = usize::try_from(open_obligations.max(0)).unwrap_or(0);
    while keys.len() < target {
        keys.push(format!("ob-{}", keys.len() + 1));
    }
    let nodes: Vec<KernelObligationNode> = keys
        .iter()
        .map(|k| KernelObligationNode {
            node_key: k.clone(),
            debtor_party: "merchant".into(),
            creditor_party: "buyer".into(),
            type_uri: "veyndo:agreement:obligation".into(),
            payload: json!({ "obligation": k, "modelId": model_id }),
            state: KernelObligationState::Ready,
            trigger_kind: "manual".into(),
        })
        .collect();
    let project_lock_digest = canonical_sha256(&keys).map_err(bad)?;
    Ok(KernelModelLock {
        id: format!("{model_id}@{model_version}"),
        model_id: model_id.into(),
        version: model_version.into(),
        project_lock_digest,
        digest: compiled_digest.into(),
        definition: KernelModelDef {
            model_id: model_id.into(),
            version: model_version.into(),
            required_capabilities: Vec::new(),
            parameters: BTreeMap::new(),
            obligations: nodes,
            edges: Vec::new(),
        },
    })
}

async fn commit_merchant_agreement_in_kernel(
    tx: &mut sqlx::PgConnection,
    tenant: &str,
    agreement_id: &str,
    req: &BindAgreementReq,
) -> Result<(veyndo_kernel::binding::Agreement, usize)> {
    let lock = build_agreement_model_lock(
        &req.model_id,
        &req.model_version,
        &req.compiled_digest,
        &req.obligations,
        req.open_obligations,
    )?;
    PgKernelStore::upsert_principal_in_conn(
        &mut *tx,
        &KernelPrincipal {
            tenant: tenant.into(),
            id: "principal:merchant".into(),
            party_ref: "merchant".into(),
            display_kind: "merchant".into(),
            active: true,
            revision: 1,
        },
    )
    .await
    .map_err(map_kernel_err)?;
    PgKernelStore::publish_model_lock_in_conn(&mut *tx, tenant, &lock)
        .await
        .map_err(map_kernel_err)?;
    let offer_id = format!("offer:{}", lock.id);
    let offer_digest = canonical_sha256(&(&lock.digest, 1_i32)).map_err(bad)?;
    PgKernelStore::publish_offer_in_conn(
        &mut *tx,
        &KernelOfferVersion {
            tenant: tenant.into(),
            id: offer_id.clone(),
            model_lock_id: lock.id.clone(),
            offer_version: 1,
            digest: offer_digest,
            parameters: BTreeMap::new(),
            active: true,
        },
    )
    .await
    .map_err(map_kernel_err)?;
    let val_port = ReferenceLinearValuation::new("veyndo.linear.valuation", "1.0.0");
    let quote_id = format!("quote:agr:{agreement_id}");
    let quote = PgKernelStore::create_quote_in_conn(
        &mut *tx,
        tenant,
        &quote_id,
        &offer_id,
        1,
        "principal:merchant",
        &val_port,
        ValuationInput {
            selection_key: format!("agreement:{agreement_id}"),
            unit_minor: 0,
            quantity: 1,
            usage_units: 0,
            tax_bps: 0,
            currency: "EUR".into(),
            time_epoch_secs: 0,
            context: BTreeMap::from([("modelId".into(), lock.id.clone())]),
        },
        300,
    )
    .await
    .map_err(map_kernel_err)?;
    let mut pinned = BTreeMap::new();
    pinned.insert(
        val_port.port_id().port_id.clone(),
        val_port.port_id().digest.clone(),
    );
    if let Some(map) = req.providers.as_object() {
        for (k, v) in map {
            if let Some(ver) = v.as_str() {
                pinned.insert(format!("provider:{k}"), ver.into());
            }
        }
    }
    let agr = PgKernelStore::commit_agreement_in_conn(
        &mut *tx,
        tenant,
        &quote.id,
        &[],
        vec!["principal:merchant".into()],
        pinned,
        None,
        Vec::new(),
        agreement_id,
    )
    .await
    .map_err(map_kernel_err)?;
    let obligations = PgKernelStore::list_obligations_in_conn(&mut *tx, tenant, &agr.id)
        .await
        .map_err(map_kernel_err)?;
    let open_count = obligations
        .iter()
        .filter(|(_, node)| node.state != KernelObligationState::Satisfied)
        .count();
    Ok((agr, open_count))
}

async fn exec_bind_agreement(a: &App, t: &str, mut req: BindAgreementReq) -> Result<Value> {
    let id = req.agreement_id.clone().unwrap_or_else(uid);
    let mut tx = a.core.db.begin().await?;
    // Verify that the bound agreement version & compiled digest correspond to an actual compiled definition or builtin snapshot.
    let defs = order_store::list_model_definitions(&mut tx, t).await?;
    let defs_for_model: Vec<_> = defs.iter().filter(|d| d.model_id == req.model_id).collect();
    if !defs_for_model.is_empty() {
        let matched = defs_for_model
            .iter()
            .find(|d| d.version == req.model_version)
            .ok_or_else(|| {
                Error(
                    StatusCode::CONFLICT,
                    format!(
                        "Model version {}@{} is not compiled for this tenant",
                        req.model_id, req.model_version
                    ),
                )
            })?;
        if matched.definition.pointer("/values/composedOf").is_some() {
            let lines = matched
                .definition
                .pointer("/values/commitments")
                .ok_or_else(|| bad("composition has no commitments"))?;
            let keys: Vec<_> = composition_obligations(lines)?
                .into_iter()
                .map(|n| n.node_key)
                .collect();
            if (!req.obligations.is_null() && req.obligations != json!(keys))
                || req.open_obligations != keys.len() as i64
            {
                return Err(conflict("agreement must bind every published commitment"));
            }
            req.obligations = json!(keys);
        }
        if matched.compiled_digest != req.compiled_digest {
            return Err(Error(
                StatusCode::CONFLICT,
                format!(
                    "Agreement digest mismatch for {}@{}: expected {}",
                    req.model_id, req.model_version, matched.compiled_digest
                ),
            ));
        }
    } else {
        let builtin = load_builtin_profile(&req.model_id).map_err(|_| {
            Error(
                StatusCode::BAD_REQUEST,
                format!(
                    "Model {}@{} has not been compiled",
                    req.model_id, req.model_version
                ),
            )
        })?;
        if builtin.version != req.model_version {
            return Err(Error(
                StatusCode::CONFLICT,
                format!(
                    "Model version {}@{} does not exist (active builtin version is {})",
                    req.model_id, req.model_version, builtin.version
                ),
            ));
        }
        let expected_digest = veyndo_host::plan::digest(&builtin);
        if req.compiled_digest != expected_digest {
            return Err(Error(
                StatusCode::CONFLICT,
                format!(
                    "Agreement digest mismatch for builtin {}@{}",
                    req.model_id, req.model_version
                ),
            ));
        }
    }
    let (kernel_agr, kernel_open_obligations) =
        commit_merchant_agreement_in_kernel(&mut tx, t, &id, &req).await?;
    let stored = order_store::bind_agreement(
        &mut tx,
        t,
        &id,
        &req.model_id,
        &req.model_version,
        &req.compiled_digest,
        &req.providers,
        &req.obligations,
        req.open_obligations,
    )
    .await?;
    tx.commit().await?;
    let mut val = serde_json::to_value(stored).map_err(|e| bad(e.to_string()))?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert("authority".into(), json!("kernel"));
        obj.insert("kernelAgreementId".into(), json!(kernel_agr.id));
        obj.insert("kernelDigest".into(), json!(kernel_agr.agreement_digest));
        obj.insert(
            "kernelOpenObligations".into(),
            json!(kernel_open_obligations),
        );
    }
    Ok(val)
}

async fn bind_agreement(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<BindAgreementReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_bind_agreement(&a, &t, req).await?))
}

fn strict_kernel_only_enabled_from(raw: Option<&str>) -> bool {
    matches!(raw.map(str::trim), Some("1" | "true" | "TRUE" | "yes"))
}

fn strict_kernel_only_enabled() -> bool {
    strict_kernel_only_enabled_from(std::env::var("VEYNDO_STRICT_KERNEL_ONLY").ok().as_deref())
}

/// Fail-closed gate for `VEYNDO_STRICT_KERNEL_ONLY=1` deployments requiring kernel authority (V5 A1).
fn enforce_kernel_authority(has_kernel: bool, op: &str, strict: bool) -> Result<()> {
    if strict && !has_kernel {
        return Err(Error(
            StatusCode::CONFLICT,
            format!(
                "Strict kernel-only mode rejected '{op}': no backing kernel agreement/allocation"
            ),
        ));
    }
    Ok(())
}

async fn exec_settle_agreement(a: &App, t: &str, req: SettleAgreementReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let mut kernel_meta: Option<(String, String, String, usize)> = None;
    let mut has_kernel_agr = false;
    if let Some(agr) =
        PgKernelStore::find_agreement_by_idempotency_in_conn(&mut tx, t, &req.agreement_id)
            .await
            .map_err(map_kernel_err)?
    {
        has_kernel_agr = true;
        let obs = PgKernelStore::list_obligations_in_conn(&mut tx, t, &agr.id)
            .await
            .map_err(map_kernel_err)?;
        if let Some((ob_id, _)) = obs
            .iter()
            .find(|(_, node)| node.state == KernelObligationState::Ready)
        {
            let evidence = json!({
                "source": "merchant_settle_agreement",
                "agreementId": req.agreement_id,
                "revision": req.revision,
            });
            let proof_digest = canonical_sha256(&evidence).map_err(bad)?;
            let att_id = format!("att_{}_{}", agr.id, ob_id);
            let idem_key = format!("settle:{}:{}:{}", agr.id, ob_id, req.revision);
            let (att, _) = PgKernelStore::submit_attestation_in_conn(
                &mut tx,
                &KernelAttestation {
                    tenant: t.into(),
                    id: att_id,
                    agreement_id: agr.id.clone(),
                    obligation_id: ob_id.clone(),
                    attester_principal_id: "principal:merchant".into(),
                    attestation_type: "merchant_settlement".into(),
                    proof_digest,
                    evidence,
                    idempotency_key: idem_key,
                },
            )
            .await
            .map_err(map_kernel_err)?;
            let remaining = PgKernelStore::list_obligations_in_conn(&mut tx, t, &agr.id)
                .await
                .map_err(map_kernel_err)?
                .iter()
                .filter(|(_, node)| node.state != KernelObligationState::Satisfied)
                .count();
            kernel_meta = Some((agr.id, att.id, ob_id.clone(), remaining));
        }
    }
    enforce_kernel_authority(
        has_kernel_agr,
        "settle_agreement",
        strict_kernel_only_enabled(),
    )?;
    let stored =
        order_store::settle_agreement_obligation(&mut tx, t, &req.agreement_id, req.revision)
            .await?;
    tx.commit().await?;
    let mut val = serde_json::to_value(stored).map_err(|e| bad(e.to_string()))?;
    if let Some(obj) = val.as_object_mut() {
        if let Some((agr_id, att_id, ob_id, remaining)) = kernel_meta {
            obj.insert("authority".into(), json!("kernel"));
            obj.insert("kernelAgreementId".into(), json!(agr_id));
            obj.insert("kernelAttestationId".into(), json!(att_id));
            obj.insert("kernelObligationId".into(), json!(ob_id));
            obj.insert("kernelOpenObligations".into(), json!(remaining));
        } else {
            obj.insert("authority".into(), json!("legacy_unmigrated"));
        }
    }
    Ok(val)
}

async fn settle_agreement(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<SettleAgreementReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_settle_agreement(&a, &t, req).await?))
}

fn derived_kernel_status(proj: &veyndo_kernel::store::AgreementProjection) -> &str {
    if !proj.obligations.is_empty()
        && proj
            .obligations
            .iter()
            .all(|(_, node)| node.state == KernelObligationState::Satisfied)
    {
        "settled"
    } else {
        proj.agreement.state.as_str()
    }
}

fn agreement_parity_response(
    legacy: Option<veyndo_orders::store::commerce_models::StoredAgreement>,
    kernel_proj: Option<veyndo_kernel::store::AgreementProjection>,
) -> Result<Value> {
    match (legacy, kernel_proj) {
        (Some(agr), Some(proj)) => {
            let mut mismatches = Vec::new();
            let versioned_model = format!("{}@{}", agr.model_id, agr.model_version);
            if proj.agreement.model_lock_id != agr.model_id
                && proj.agreement.model_lock_id != versioned_model
            {
                mismatches.push(format!(
                    "modelId: legacy='{}' kernel='{}'",
                    versioned_model, proj.agreement.model_lock_id
                ));
            }
            if proj.agreement.model_lock_digest != agr.compiled_digest {
                mismatches.push(format!(
                    "compiledDigest: legacy='{}' kernel='{}'",
                    agr.compiled_digest, proj.agreement.model_lock_digest
                ));
            }
            let effective_kernel = derived_kernel_status(&proj);
            let status_matches = effective_kernel.eq_ignore_ascii_case(&agr.status)
                || (effective_kernel.eq_ignore_ascii_case("active")
                    && agr.status.eq_ignore_ascii_case("open"));
            if !status_matches {
                mismatches.push(format!(
                    "status: legacy='{}' kernel='{}'",
                    agr.status, effective_kernel
                ));
            }
            let matches = mismatches.is_empty();
            let mut val = serde_json::to_value(agr).map_err(|e| bad(e.to_string()))?;
            if let Some(obj) = val.as_object_mut() {
                obj.insert(
                    "authority".into(),
                    json!(if matches { "kernel" } else { "dual_drift" }),
                );
                obj.insert(
                    "legacyMirror".into(),
                    json!(if matches { "projected" } else { "drifted" }),
                );
                obj.insert(
                    "parity".into(),
                    json!({
                        "matches": matches,
                        "mismatches": mismatches,
                    }),
                );
                obj.insert(
                    "kernelProjection".into(),
                    serde_json::to_value(proj).map_err(|e| bad(e.to_string()))?,
                );
            }
            Ok(val)
        }
        (Some(agr), None) => {
            let mut val = serde_json::to_value(agr).map_err(|e| bad(e.to_string()))?;
            if let Some(obj) = val.as_object_mut() {
                obj.insert("authority".into(), json!("legacy_unmigrated"));
            }
            Ok(val)
        }
        (None, Some(proj)) => {
            let mut val = serde_json::to_value(proj).map_err(|e| bad(e.to_string()))?;
            if let Some(obj) = val.as_object_mut() {
                obj.insert("authority".into(), json!("kernel"));
            }
            Ok(val)
        }
        (None, None) => Err(Error(StatusCode::NOT_FOUND, "Agreement not found".into())),
    }
}

async fn get_agreement(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let legacy = order_store::get_agreement(&mut tx, &t, &id).await?;
    let port = veyndo_orders::ports::kernel_projection()?;
    let mut kernel_proj = port.rebuild_order_projection(&mut tx, &t, &id).await?;
    if kernel_proj.is_none()
        && let Some(order_id) = id.strip_prefix("agr_")
    {
        let checkout_key = format!("checkout:order:{order_id}");
        kernel_proj = port
            .rebuild_order_projection(&mut tx, &t, &checkout_key)
            .await?;
    }
    tx.commit().await?;
    Ok(Json(agreement_parity_response(legacy, kernel_proj)?))
}

async fn order_kernel_projection(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let key = format!("checkout:order:{id}");
    let proj = veyndo_orders::ports::kernel_projection()?
        .rebuild_order_projection(&mut tx, &t, &key)
        .await?
        .ok_or_else(|| {
            Error(
                StatusCode::NOT_FOUND,
                "Order kernel projection not found".into(),
            )
        })?;
    tx.commit().await?;
    Ok(Json(
        serde_json::to_value(proj).map_err(|e| bad(e.to_string()))?,
    ))
}

async fn retire_check(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<RetireCheckReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let blocking =
        order_store::open_agreements_for_provider(&mut tx, &t, &req.provider, &req.version).await?;
    tx.commit().await?;
    if !blocking.is_empty() {
        return Err(Error(
            StatusCode::CONFLICT,
            format!(
                "Cannot retire {}@{}: pinned by open agreements {}",
                req.provider,
                req.version,
                blocking.join(", ")
            ),
        ));
    }
    Ok(Json(
        json!({"retirable": true, "provider": req.provider, "version": req.version}),
    ))
}

async fn exec_upsert_pool(a: &App, t: &str, req: PoolReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let pool_id = format!("pool:{}", req.resource_key);
    PgKernelStore::upsert_resource_pool_in_conn(
        &mut tx,
        &KernelResourcePool {
            tenant: t.into(),
            id: pool_id.clone(),
            resource: KernelResourceRef {
                owner: "merchant".into(),
                kind: "capacity".into(),
                id: req.resource_key.clone(),
                rev: 1,
            },
            capacity: i64::from(req.total_capacity),
            unit: req.unit.clone(),
        },
    )
    .await
    .map_err(map_kernel_err)?;
    cap_store::upsert_pool(&mut tx, t, &req.resource_key, req.total_capacity, &req.unit).await?;
    tx.commit().await?;
    Ok(json!({
        "resourceKey": req.resource_key,
        "totalCapacity": req.total_capacity,
        "unit": req.unit,
        "authority": "kernel",
        "kernelPoolId": pool_id,
    }))
}

async fn upsert_pool(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<PoolReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_upsert_pool(&a, &t, req).await?))
}

async fn exec_reserve_capacity(a: &App, t: &str, req: ReserveCapReq) -> Result<Value> {
    let id = req.id.unwrap_or_else(uid);
    let mut tx = a.core.db.begin().await?;
    let slot = KernelTimeWindow::new(req.starts_at, req.ends_at).map_err(map_kernel_err)?;
    PgKernelStore::upsert_principal_in_conn(
        &mut tx,
        &KernelPrincipal {
            tenant: t.into(),
            id: "principal:merchant".into(),
            party_ref: "merchant".into(),
            display_kind: "merchant".into(),
            active: true,
            revision: 1,
        },
    )
    .await
    .map_err(map_kernel_err)?;
    let pool_id = format!("pool:{}", req.resource_key);
    let kernel_alloc = PgKernelStore::reserve_allocation_with_id_in_conn(
        &mut tx,
        t,
        &id,
        &pool_id,
        "principal:merchant",
        i64::from(req.quantity),
        365 * 86_400,
        Some(slot),
        &id,
    )
    .await
    .map_err(map_kernel_err)?;
    let alloc = cap_store::reserve_window(
        &mut tx,
        t,
        &id,
        &req.resource_key,
        req.order_id.as_deref(),
        req.starts_at,
        req.ends_at,
        req.quantity,
    )
    .await?;
    tx.commit().await?;
    let mut val = serde_json::to_value(alloc).map_err(|e| bad(e.to_string()))?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert("authority".into(), json!("kernel"));
        obj.insert("kernelAllocationId".into(), json!(kernel_alloc.id));
    }
    Ok(val)
}

async fn reserve_capacity(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<ReserveCapReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_reserve_capacity(&a, &t, req).await?))
}

async fn exec_release_capacity(a: &App, t: &str, req: ReleaseCapReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let kernel_released = PgKernelStore::release_allocation_in_conn(&mut tx, t, &req.id)
        .await
        .map_err(map_kernel_err)?
        .is_some();
    enforce_kernel_authority(
        kernel_released,
        "release_capacity",
        strict_kernel_only_enabled(),
    )?;
    let released = cap_store::release_window(&mut tx, t, &req.id).await?;
    tx.commit().await?;
    Ok(json!({
        "id": req.id,
        "released": released || kernel_released,
        "authority": if kernel_released { "kernel" } else { "legacy_unmigrated" },
    }))
}

async fn release_capacity(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<ReleaseCapReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_release_capacity(&a, &t, req).await?))
}

async fn list_capacity(
    State(a): State<App>,
    h: RequestContext,
    Path(resource_key): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let rows = cap_store::list_for_resource(&mut tx, &t, &resource_key).await?;
    tx.commit().await?;
    Ok(Json(
        json!({"resourceKey": resource_key, "allocations": rows}),
    ))
}

async fn exec_grant_entitlement(a: &App, t: &str, req: GrantEntitlementReq) -> Result<Value> {
    let id = req.id.unwrap_or_else(uid);
    let mut tx = a.core.db.begin().await?;
    let kernel_agr =
        PgKernelStore::find_agreement_by_idempotency_in_conn(&mut tx, t, &req.order_id)
            .await
            .map_err(map_kernel_err)?;
    enforce_kernel_authority(
        kernel_agr.is_some(),
        "grant_entitlement",
        strict_kernel_only_enabled(),
    )?;
    let stored = order_store::grant_entitlement(
        &mut tx,
        t,
        &id,
        &req.order_id,
        &req.subject_id,
        &req.holder_id,
        req.paid,
        req.valid_from,
        req.valid_until,
        req.max_uses,
    )
    .await?;
    tx.commit().await?;
    let mut val = serde_json::to_value(stored).map_err(|e| bad(e.to_string()))?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert(
            "authority".into(),
            json!(if kernel_agr.is_some() {
                "kernel"
            } else {
                "projection_only_no_kernel_agreement"
            }),
        );
        if let Some(agr) = kernel_agr {
            obj.insert("kernelAgreementId".into(), json!(agr.id));
        }
    }
    Ok(val)
}

async fn grant_entitlement(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<GrantEntitlementReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_grant_entitlement(&a, &t, req).await?))
}

async fn exec_transition_entitlement(
    a: &App,
    t: &str,
    req: TransitionEntitlementReq,
) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let stored = order_store::transition_entitlement(
        &mut tx,
        t,
        &req.id,
        &req.action,
        req.revision,
        req.new_valid_until,
    )
    .await?;
    tx.commit().await?;
    serde_json::to_value(stored).map_err(|e| bad(e.to_string()))
}

async fn transition_entitlement(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<TransitionEntitlementReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_transition_entitlement(&a, &t, req).await?))
}

async fn drive_entitlement_from_cycle(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<CycleDriveReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let outcome = match req.cycle_outcome.as_str() {
        "paid" => CycleOutcome::Paid,
        "declined" => CycleOutcome::Declined,
        "action_required" => CycleOutcome::ActionRequired,
        "pending" => CycleOutcome::Pending,
        _ => return Err(bad("Unknown subscription cycle outcome")),
    };
    let directive = entitlement_directive(&req.subscription_status, outcome);
    let mut tx = a.core.db.begin().await?;
    let updated = match directive {
        veyndo_payments::domain::subscriptions::EntitlementDirective::Renew => Some(
            order_store::transition_entitlement(
                &mut tx,
                &t,
                &req.entitlement_id,
                "renew",
                req.revision,
                req.new_valid_until,
            )
            .await?,
        ),
        veyndo_payments::domain::subscriptions::EntitlementDirective::Suspend => Some(
            order_store::transition_entitlement(
                &mut tx,
                &t,
                &req.entitlement_id,
                "suspend",
                req.revision,
                None,
            )
            .await?,
        ),
        veyndo_payments::domain::subscriptions::EntitlementDirective::Revoke => Some(
            order_store::transition_entitlement(
                &mut tx,
                &t,
                &req.entitlement_id,
                "revoke",
                req.revision,
                None,
            )
            .await?,
        ),
        veyndo_payments::domain::subscriptions::EntitlementDirective::NoChange => None,
    };
    tx.commit().await?;
    Ok(Json(
        json!({"directive": directive, "entitlement": updated}),
    ))
}

async fn list_holder_entitlements(
    State(a): State<App>,
    h: RequestContext,
    Path(holder): Path<String>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let mut tx = a.core.db.begin().await?;
    let rows = order_store::list_entitlements_for_holder(&mut tx, &t, &holder).await?;
    tx.commit().await?;
    Ok(Json(json!({"holderId": holder, "entitlements": rows})))
}

async fn exec_create_rental(a: &App, t: &str, req: CreateRentalReq) -> Result<Value> {
    let id = req.id.unwrap_or_else(uid);
    let mut tx = a.core.db.begin().await?;
    let kernel_agr =
        PgKernelStore::find_agreement_by_idempotency_in_conn(&mut tx, t, &req.order_id)
            .await
            .map_err(map_kernel_err)?;
    enforce_kernel_authority(
        kernel_agr.is_some(),
        "create_rental",
        strict_kernel_only_enabled(),
    )?;
    let rental = order_store::create_rental(
        &mut tx,
        t,
        &id,
        &req.order_id,
        &req.resource_key,
        req.allocation_id.as_deref(),
        req.deposit_minor,
    )
    .await?;
    tx.commit().await?;
    let mut val = serde_json::to_value(rental).map_err(|e| bad(e.to_string()))?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert(
            "authority".into(),
            json!(if kernel_agr.is_some() {
                "kernel"
            } else {
                "projection_only_no_kernel_agreement"
            }),
        );
        if let Some(agr) = kernel_agr {
            obj.insert("kernelAgreementId".into(), json!(agr.id));
        }
    }
    Ok(val)
}

async fn create_rental(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<CreateRentalReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_create_rental(&a, &t, req).await?))
}

async fn exec_transition_rental(a: &App, t: &str, req: TransitionRentalReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let rental = order_store::transition_rental(
        &mut tx,
        t,
        &req.id,
        &req.action,
        req.revision,
        req.damage_minor,
    )
    .await?;
    let mut capacity_released = false;
    let mut kernel_released = false;
    if matches!(req.action.as_str(), "return_clean" | "close")
        && let Some(alloc_id) = rental.allocation_id.as_deref()
    {
        kernel_released = PgKernelStore::release_allocation_in_conn(&mut tx, t, alloc_id)
            .await
            .map_err(map_kernel_err)?
            .is_some();
        enforce_kernel_authority(
            kernel_released,
            "transition_rental",
            strict_kernel_only_enabled(),
        )?;
        capacity_released = cap_store::release_window(&mut tx, t, alloc_id).await?;
    }
    tx.commit().await?;
    Ok(json!({
        "rental": rental,
        "capacityReleased": capacity_released,
        "authority": if kernel_released { "kernel" } else { "projection_only_no_kernel_allocation" },
    }))
}

async fn transition_rental(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<TransitionRentalReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_transition_rental(&a, &t, req).await?))
}

async fn exec_record_metering(a: &App, t: &str, req: RecordMeterReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let kernel_agr =
        PgKernelStore::find_agreement_by_idempotency_in_conn(&mut tx, t, &req.subscription_id)
            .await
            .map_err(map_kernel_err)?;
    let kernel_recorded = if let Some(agr) = kernel_agr {
        let reading_id = format!("mtr_{}_{}", agr.id, req.external_event_id);
        PgKernelStore::record_meter_reading_in_conn(
            &mut tx,
            &KernelMeterReading {
                tenant: t.into(),
                id: reading_id,
                agreement_id: agr.id,
                period_key: req.period_key.clone(),
                meter_key: req.source.clone(),
                quantity: req.quantity,
                unit: req.meter_unit.clone(),
                idempotency_key: req.external_event_id.clone(),
                period_closed: false,
            },
        )
        .await
        .map_err(map_kernel_err)?;
        true
    } else {
        false
    };
    enforce_kernel_authority(
        kernel_recorded,
        "record_metering",
        strict_kernel_only_enabled(),
    )?;
    let res = meter_store::record_measurement(
        &mut tx,
        t,
        &req.subscription_id,
        &req.external_event_id,
        &req.source,
        &req.meter_unit,
        req.quantity,
        &req.period_key,
    )
    .await?;
    tx.commit().await?;
    let mut val = serde_json::to_value(res).map_err(|e| bad(e.to_string()))?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert(
            "authority".into(),
            json!(if kernel_recorded {
                "kernel"
            } else {
                "projection_only_no_kernel_agreement"
            }),
        );
    }
    Ok(val)
}

async fn record_metering(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<RecordMeterReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_record_metering(&a, &t, req).await?))
}

async fn exec_rate_metering(a: &App, t: &str, req: RateMeterReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let kernel_agr =
        PgKernelStore::find_agreement_by_idempotency_in_conn(&mut tx, t, &req.subscription_id)
            .await
            .map_err(map_kernel_err)?;
    enforce_kernel_authority(
        kernel_agr.is_some(),
        "rate_metering",
        strict_kernel_only_enabled(),
    )?;
    let kernel_meta = if let Some(ref agr) = kernel_agr {
        let buyer_acct = format!("acct:buyer:{}:{}", agr.id, req.currency);
        let seller_acct = format!("acct:seller:{}:{}", agr.id, req.currency);
        for (acct_id, holder, kind) in [
            (&buyer_acct, "buyer", "receivable"),
            (&seller_acct, "seller", "revenue"),
        ] {
            PgKernelStore::ensure_ledger_account_in_conn(
                &mut tx,
                &KernelLedgerAccount {
                    tenant: t.into(),
                    id: acct_id.clone(),
                    agreement_id: Some(agr.id.clone()),
                    holder_ref: holder.into(),
                    account_kind: kind.into(),
                    unit: req.currency.clone(),
                    balance_minor: 0,
                    revision: 1,
                },
            )
            .await
            .map_err(map_kernel_err)?;
        }
        let val_port = ReferenceLinearValuation::new("veyndo.linear.valuation", "1.0.0");
        let idem_key = format!("rate:{}:{}:{}", agr.id, req.period_key, req.tariff_version);
        let (ltx, qty) = PgKernelStore::close_billing_period_in_conn(
            &mut tx,
            t,
            &agr.id,
            &req.period_key,
            &val_port,
            &buyer_acct,
            &seller_acct,
            req.tariff.minor_per_unit,
            0,
            &req.currency,
            &idem_key,
        )
        .await
        .map_err(map_kernel_err)?;
        Some((agr.id.clone(), qty, ltx.map(|x| x.id)))
    } else {
        None
    };
    let rated = meter_store::rate_period(
        &mut tx,
        t,
        &req.subscription_id,
        &req.period_key,
        &req.tariff_version,
        &req.currency,
        &req.meter_unit,
        &req.tariff,
    )
    .await?;
    tx.commit().await?;
    let mut val = serde_json::to_value(rated).map_err(|e| bad(e.to_string()))?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert(
            "authority".into(),
            json!(if kernel_meta.is_some() {
                "kernel"
            } else {
                "projection_only_no_kernel_agreement"
            }),
        );
        if let Some((agr_id, qty, ltx_id)) = kernel_meta {
            obj.insert("kernelAgreementId".into(), json!(agr_id));
            obj.insert("kernelPeriodQty".into(), json!(qty));
            if let Some(id) = ltx_id {
                obj.insert("kernelLedgerTxId".into(), json!(id));
            }
        }
    }
    Ok(val)
}

async fn rate_metering(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<RateMeterReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_rate_metering(&a, &t, req).await?))
}

fn build_split_ledger_tx(
    tenant: &str,
    agreement_id: &str,
    order_id: &str,
    split: &SettlementSplit,
) -> Result<Option<(Vec<KernelLedgerAccount>, KernelLedgerTransaction)>> {
    split.validate()?;
    let positive: Vec<_> = split.shares.iter().filter(|s| s.share_minor > 0).collect();
    if split.gross_minor == 0 || positive.is_empty() {
        return Ok(None);
    }
    let escrow_id = format!("acct:escrow:{agreement_id}:{}", split.currency);
    let mut accounts = vec![KernelLedgerAccount {
        tenant: tenant.into(),
        id: escrow_id.clone(),
        agreement_id: Some(agreement_id.into()),
        holder_ref: "escrow".into(),
        account_kind: "escrow".into(),
        unit: split.currency.clone(),
        balance_minor: 0,
        revision: 1,
    }];
    let mut entries = vec![KernelLedgerEntry::debit(
        escrow_id,
        split.currency.clone(),
        split.gross_minor,
    )];
    for share in positive {
        let acct_id = format!("acct:party:{}:{}", share.party_id, split.currency);
        accounts.push(KernelLedgerAccount {
            tenant: tenant.into(),
            id: acct_id.clone(),
            agreement_id: Some(agreement_id.into()),
            holder_ref: share.party_id.clone(),
            account_kind: "payable".into(),
            unit: split.currency.clone(),
            balance_minor: 0,
            revision: 1,
        });
        entries.push(KernelLedgerEntry::credit(
            acct_id,
            split.currency.clone(),
            share.share_minor,
        ));
    }
    let tx = KernelLedgerTransaction {
        tenant: tenant.into(),
        id: format!("ltx:split:{agreement_id}:{order_id}"),
        agreement_id: Some(agreement_id.into()),
        idempotency_key: format!("split:{agreement_id}:{order_id}"),
        description: format!("Settlement split for {order_id}"),
        reversals_tx_id: None,
        entries,
    };
    tx.verify_conservation().map_err(map_kernel_err)?;
    Ok(Some((accounts, tx)))
}

fn build_payout_ledger_tx(
    tenant: &str,
    agreement_id: &str,
    order_id: &str,
    currency: &str,
    party_id: &str,
    released_minor: i64,
    revision: i64,
) -> Result<Option<(Vec<KernelLedgerAccount>, KernelLedgerTransaction)>> {
    if released_minor <= 0 {
        return Ok(None);
    }
    let party_acct = format!("acct:party:{party_id}:{currency}");
    let settled_acct = format!("acct:settled:{party_id}:{currency}");
    let accounts = vec![
        KernelLedgerAccount {
            tenant: tenant.into(),
            id: party_acct.clone(),
            agreement_id: Some(agreement_id.into()),
            holder_ref: party_id.into(),
            account_kind: "payable".into(),
            unit: currency.into(),
            balance_minor: 0,
            revision: 1,
        },
        KernelLedgerAccount {
            tenant: tenant.into(),
            id: settled_acct.clone(),
            agreement_id: Some(agreement_id.into()),
            holder_ref: party_id.into(),
            account_kind: "settled".into(),
            unit: currency.into(),
            balance_minor: 0,
            revision: 1,
        },
    ];
    let tx = KernelLedgerTransaction {
        tenant: tenant.into(),
        id: format!("ltx:payout:{agreement_id}:{party_id}:{revision}"),
        agreement_id: Some(agreement_id.into()),
        idempotency_key: format!("payout:{agreement_id}:{order_id}:{party_id}:{revision}"),
        description: format!("Beneficiary payout release for {party_id}"),
        reversals_tx_id: None,
        entries: vec![
            KernelLedgerEntry::debit(party_acct, currency, released_minor),
            KernelLedgerEntry::credit(settled_acct, currency, released_minor),
        ],
    };
    tx.verify_conservation().map_err(map_kernel_err)?;
    Ok(Some((accounts, tx)))
}

fn build_refund_split_ledger_tx(
    tenant: &str,
    agreement_id: &str,
    order_id: &str,
    currency: &str,
    revision: i64,
    parts: &[(String, i64)],
) -> Result<Option<(Vec<KernelLedgerAccount>, KernelLedgerTransaction)>> {
    let positive: Vec<_> = parts.iter().filter(|(_, amt)| *amt > 0).collect();
    let total: i64 = positive.iter().try_fold(0_i64, |acc, (_, amt)| {
        acc.checked_add(*amt)
            .ok_or_else(|| bad("Refund split ledger overflow"))
    })?;
    if total <= 0 || positive.is_empty() {
        return Ok(None);
    }
    let escrow_id = format!("acct:escrow:{agreement_id}:{currency}");
    let mut accounts = vec![KernelLedgerAccount {
        tenant: tenant.into(),
        id: escrow_id.clone(),
        agreement_id: Some(agreement_id.into()),
        holder_ref: "escrow".into(),
        account_kind: "escrow".into(),
        unit: currency.into(),
        balance_minor: 0,
        revision: 1,
    }];
    let mut entries = Vec::with_capacity(positive.len() + 1);
    for (party_id, amt) in positive {
        let acct_id = format!("acct:party:{party_id}:{currency}");
        accounts.push(KernelLedgerAccount {
            tenant: tenant.into(),
            id: acct_id.clone(),
            agreement_id: Some(agreement_id.into()),
            holder_ref: party_id.clone(),
            account_kind: "payable".into(),
            unit: currency.into(),
            balance_minor: 0,
            revision: 1,
        });
        entries.push(KernelLedgerEntry::debit(acct_id, currency, *amt));
    }
    entries.push(KernelLedgerEntry::credit(escrow_id, currency, total));
    let tx = KernelLedgerTransaction {
        tenant: tenant.into(),
        id: format!("ltx:refund:{agreement_id}:{order_id}:{revision}"),
        agreement_id: Some(agreement_id.into()),
        idempotency_key: format!("refund:{agreement_id}:{order_id}:{revision}"),
        description: format!("Proportional refund split for {order_id}"),
        reversals_tx_id: Some(format!("ltx:split:{agreement_id}:{order_id}")),
        entries,
    };
    tx.verify_conservation().map_err(map_kernel_err)?;
    Ok(Some((accounts, tx)))
}

async fn post_accounts_and_tx_in_conn(
    conn: &mut sqlx::PgConnection,
    bundle: Option<(Vec<KernelLedgerAccount>, KernelLedgerTransaction)>,
) -> Result<Option<String>> {
    let Some((accounts, ledger_tx)) = bundle else {
        return Ok(None);
    };
    for acct in &accounts {
        PgKernelStore::ensure_ledger_account_in_conn(&mut *conn, acct)
            .await
            .map_err(map_kernel_err)?;
    }
    PgKernelStore::post_ledger_in_conn(&mut *conn, &ledger_tx)
        .await
        .map_err(map_kernel_err)?;
    Ok(Some(ledger_tx.id))
}

async fn exec_record_split(a: &App, t: &str, req: RecordSplitReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let kernel_agr =
        PgKernelStore::find_agreement_by_idempotency_in_conn(&mut tx, t, &req.order_id)
            .await
            .map_err(map_kernel_err)?;
    enforce_kernel_authority(
        kernel_agr.is_some(),
        "record_split",
        strict_kernel_only_enabled(),
    )?;
    let kernel_tx_id = if let Some(ref agr) = kernel_agr {
        let bundle = build_split_ledger_tx(t, &agr.id, &req.order_id, &req.split)?;
        post_accounts_and_tx_in_conn(&mut tx, bundle).await?
    } else {
        None
    };
    let stored = split_store::record_split(&mut tx, t, &req.order_id, &req.split).await?;
    tx.commit().await?;
    let mut val = serde_json::to_value(stored).map_err(|e| bad(e.to_string()))?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert(
            "authority".into(),
            json!(if kernel_agr.is_some() {
                "kernel"
            } else {
                "projection_only_no_kernel_agreement"
            }),
        );
        if let Some(agr) = kernel_agr {
            obj.insert("kernelAgreementId".into(), json!(agr.id));
        }
        if let Some(tx_id) = kernel_tx_id {
            obj.insert("kernelLedgerTxId".into(), json!(tx_id));
        }
    }
    Ok(val)
}

async fn record_split(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<RecordSplitReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_record_split(&a, &t, req).await?))
}

async fn exec_release_payout(a: &App, t: &str, req: ReleasePayoutReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let (currency, released_minor) =
        split_store::release_party_payout(&mut tx, t, &req.order_id, &req.party_id, req.revision)
            .await?;
    let kernel_agr =
        PgKernelStore::find_agreement_by_idempotency_in_conn(&mut tx, t, &req.order_id)
            .await
            .map_err(map_kernel_err)?;
    enforce_kernel_authority(
        kernel_agr.is_some(),
        "release_payout",
        strict_kernel_only_enabled(),
    )?;
    let kernel_tx_id = if let Some(ref agr) = kernel_agr {
        let bundle = build_payout_ledger_tx(
            t,
            &agr.id,
            &req.order_id,
            &currency,
            &req.party_id,
            released_minor,
            req.revision,
        )?;
        post_accounts_and_tx_in_conn(&mut tx, bundle).await?
    } else {
        None
    };
    tx.commit().await?;
    let mut out = json!({
        "orderId": req.order_id,
        "partyId": req.party_id,
        "releasedMinor": released_minor,
        "authority": if kernel_agr.is_some() { "kernel" } else { "projection_only_no_kernel_agreement" },
    });
    if let Some(obj) = out.as_object_mut() {
        if let Some(agr) = kernel_agr {
            obj.insert("kernelAgreementId".into(), json!(agr.id));
        }
        if let Some(tx_id) = kernel_tx_id {
            obj.insert("kernelLedgerTxId".into(), json!(tx_id));
        }
    }
    Ok(out)
}

async fn release_payout(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<ReleasePayoutReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_release_payout(&a, &t, req).await?))
}

async fn exec_refund_split(a: &App, t: &str, req: RefundSplitReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let (currency, parts) =
        split_store::record_refund_split(&mut tx, t, &req.order_id, req.refund_minor, req.revision)
            .await?;
    let kernel_agr =
        PgKernelStore::find_agreement_by_idempotency_in_conn(&mut tx, t, &req.order_id)
            .await
            .map_err(map_kernel_err)?;
    enforce_kernel_authority(
        kernel_agr.is_some(),
        "refund_split",
        strict_kernel_only_enabled(),
    )?;
    let kernel_tx_id = if let Some(ref agr) = kernel_agr {
        let bundle = build_refund_split_ledger_tx(
            t,
            &agr.id,
            &req.order_id,
            &currency,
            req.revision,
            &parts,
        )?;
        post_accounts_and_tx_in_conn(&mut tx, bundle).await?
    } else {
        None
    };
    tx.commit().await?;
    let mut out = json!({
        "orderId": req.order_id,
        "refundMinor": req.refund_minor,
        "parts": parts,
        "authority": if kernel_agr.is_some() { "kernel" } else { "projection_only_no_kernel_agreement" },
    });
    if let Some(obj) = out.as_object_mut() {
        if let Some(agr) = kernel_agr {
            obj.insert("kernelAgreementId".into(), json!(agr.id));
        }
        if let Some(tx_id) = kernel_tx_id {
            obj.insert("kernelLedgerTxId".into(), json!(tx_id));
        }
    }
    Ok(out)
}

async fn refund_split(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<RefundSplitReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_refund_split(&a, &t, req).await?))
}

async fn exec_reconcile_order(a: &App, t: &str, req: ReconcileReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let kernel_meta = if let Some(agr) =
        PgKernelStore::find_agreement_by_idempotency_in_conn(&mut tx, t, &req.order_id)
            .await
            .map_err(map_kernel_err)?
    {
        let obs = PgKernelStore::list_obligations_in_conn(&mut tx, t, &agr.id)
            .await
            .map_err(map_kernel_err)?;
        let open = obs
            .iter()
            .filter(|(_, node)| node.state != KernelObligationState::Satisfied)
            .count();
        Some((agr.id, obs.len(), open))
    } else {
        None
    };
    let rentals = order_store::list_rentals_for_order(&mut tx, t, &req.order_id).await?;
    let mut entitlements =
        order_store::list_entitlements_for_order(&mut tx, t, &req.order_id).await?;
    if entitlements.is_empty() {
        entitlements = order_store::list_entitlements_for_holder(&mut tx, t, &req.order_id).await?;
    }
    tx.commit().await?;

    let mut obligations = Vec::new();
    for r in rentals {
        let state = if matches!(r.state.as_str(), "closed" | "returned") {
            ObligationState::Fulfilled
        } else if r.state == "handed_over" {
            ObligationState::Active
        } else {
            ObligationState::Pending
        };
        obligations.push(Obligation {
            id: r.id,
            order_id: r.order_id,
            line_id: r.resource_key.clone(),
            subject: SubjectRef {
                tenant: t.into(),
                source: "inventory".into(),
                resource_type: "rental".into(),
                id: r.resource_key,
                version: "1".into(),
            },
            fulfilment: FulfilmentKind::RentalHandover,
            quantity: 1,
            fulfilled_quantity: u32::from(state == ObligationState::Fulfilled),
            state,
            term: None,
        });
    }
    for e in entitlements {
        let state = match e.state.as_str() {
            "active" => ObligationState::Active,
            "revoked" => ObligationState::Cancelled,
            "expired" => ObligationState::Fulfilled,
            _ => ObligationState::Pending,
        };
        obligations.push(Obligation {
            id: e.id,
            order_id: e.order_id,
            line_id: e.subject_id.clone(),
            subject: SubjectRef {
                tenant: t.into(),
                source: "orders".into(),
                resource_type: "entitlement".into(),
                id: e.subject_id,
                version: "1".into(),
            },
            fulfilment: FulfilmentKind::Entitlement,
            quantity: 1,
            fulfilled_quantity: 0,
            state,
            term: None,
        });
    }
    let plan = ReconciliationPlan::evaluate(&obligations, req.open_balance_minor);
    let mut val = serde_json::to_value(plan).map_err(|e| bad(e.to_string()))?;
    if let Some(obj) = val.as_object_mut() {
        if let Some((agr_id, total, open)) = kernel_meta {
            obj.insert("authority".into(), json!("kernel"));
            obj.insert("kernelAgreementId".into(), json!(agr_id));
            obj.insert("kernelObligations".into(), json!(total));
            obj.insert("kernelOpenObligations".into(), json!(open));
        } else {
            obj.insert(
                "authority".into(),
                json!("projection_only_no_kernel_agreement"),
            );
        }
    }
    Ok(val)
}

async fn reconcile_order(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<ReconcileReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_reconcile_order(&a, &t, req).await?))
}

fn exec_discover_tools(a: &App, h: &RequestContext, q: Option<&str>) -> Value {
    let kw = q.unwrap_or_default().to_lowercase();
    let matches: Vec<Value> = crate::capabilities::OPERATIONS
        .iter()
        .filter(|op| {
            crate::project::operation_available(h, op.name)
                && op.admitted(a, h)
                && (kw.is_empty()
                    || op.name.to_lowercase().contains(&kw)
                    || op.description().to_string().to_lowercase().contains(&kw))
        })
        .take(50)
        .map(|op| op.description())
        .collect();
    json!({"query": kw, "tools": matches})
}

fn merge_contract_and_profile_plans(
    profile_plan: SurfacePlan,
    contract_plan: SurfacePlan,
) -> (SurfacePlan, &'static str, usize) {
    let contract_count = contract_plan.tasks.len();
    if contract_count == 0 {
        return (profile_plan, "profile_heuristic", 0);
    }
    let mut merged = contract_plan.tasks;
    let contract_ids: BTreeSet<String> = merged.iter().map(|t| t.id.clone()).collect();
    for task in profile_plan.tasks {
        if !contract_ids.contains(&task.id) {
            merged.push(task);
        }
    }
    (
        SurfacePlan {
            profile_id: profile_plan.profile_id,
            profile_version: profile_plan.profile_version,
            channel: profile_plan.channel,
            tasks: merged,
            missing_bindings: profile_plan.missing_bindings,
        },
        "contracts_plus_profile",
        contract_count,
    )
}

fn filter_relevant_app_contracts(
    profile: &BusinessModelProfile,
    contracts: Vec<veyndo_host::capability_contract::CapabilityContract>,
) -> Vec<veyndo_host::capability_contract::CapabilityContract> {
    let bound_apps: BTreeSet<&str> = profile
        .parameters
        .get("boundApps")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let cap_ids: BTreeSet<&str> = profile.capabilities.iter().map(|c| c.id.as_str()).collect();
    let cap_prefixes: BTreeSet<&str> = cap_ids
        .iter()
        .filter_map(|id| id.split('.').next())
        .collect();
    contracts
        .into_iter()
        .filter(|c| {
            bound_apps.contains(c.provider_id.as_str())
                || cap_ids.contains(c.id.as_str())
                || cap_prefixes.contains(c.provider_id.as_str())
        })
        .collect()
}

struct ResolvedSurfaceResult {
    plan: SurfacePlan,
    resolution_mode: &'static str,
    app_contract_count: usize,
    m3_plan_digest: Option<String>,
    m3_resolved_order: Vec<String>,
    m3_conflicts: Vec<veyndo_host::capability_contract::ResolutionConflict>,
}

fn resolve_contracts_with_m3(
    profile: &BusinessModelProfile,
    channel: SurfaceChannel,
    contracts: Vec<veyndo_host::capability_contract::CapabilityContract>,
) -> Result<ResolvedSurfaceResult> {
    use veyndo_host::capability_contract::{
        CapabilityRegistry, ResolutionConflict, resolve_capabilities,
    };
    let profile_plan = compile_surface_plan(profile, channel, &[]).map_err(bad)?;
    if contracts.is_empty() {
        return Ok(ResolvedSurfaceResult {
            plan: profile_plan,
            resolution_mode: "profile_heuristic",
            app_contract_count: 0,
            m3_plan_digest: None,
            m3_resolved_order: Vec::new(),
            m3_conflicts: Vec::new(),
        });
    }
    let mut registry = CapabilityRegistry::default();
    let mut reg_conflicts = Vec::new();
    let mut requested_ids = BTreeSet::new();
    for c in contracts {
        requested_ids.insert(c.id.clone());
        if let Err(err) = registry.register(c) {
            reg_conflicts.push(ResolutionConflict {
                code: "duplicate_capability".into(),
                capability_id: String::new(),
                message: err,
            });
        }
    }
    let requested_refs: Vec<(&str, &str)> =
        requested_ids.iter().map(|id| (id.as_str(), "*")).collect();
    let resolved = resolve_capabilities(&registry, &requested_refs, &BTreeMap::new());
    let m3 = match resolved {
        Ok(plan) if reg_conflicts.is_empty() => plan,
        Ok(_) => {
            return Ok(ResolvedSurfaceResult {
                plan: profile_plan,
                resolution_mode: "m3_conflict_fallback",
                app_contract_count: 0,
                m3_plan_digest: None,
                m3_resolved_order: Vec::new(),
                m3_conflicts: reg_conflicts,
            });
        }
        Err(mut conflicts) => {
            reg_conflicts.append(&mut conflicts);
            return Ok(ResolvedSurfaceResult {
                plan: profile_plan,
                resolution_mode: "m3_conflict_fallback",
                app_contract_count: 0,
                m3_plan_digest: None,
                m3_resolved_order: Vec::new(),
                m3_conflicts: reg_conflicts,
            });
        }
    };
    let ordered_contracts: Vec<_> = m3
        .order
        .iter()
        .filter_map(|id| {
            let sel = m3.selected.get(id)?;
            registry.get(id, &sel.provider_id).cloned()
        })
        .collect();
    let contract_plan = compile_surface_plan_from_contracts(
        &profile.id,
        &profile.version,
        channel,
        &ordered_contracts,
        &[],
    )
    .map_err(bad)?;
    let (plan, base_mode, count) = merge_contract_and_profile_plans(profile_plan, contract_plan);
    let mode = if base_mode == "contracts_plus_profile" {
        "m3_contracts_plus_profile"
    } else {
        base_mode
    };
    Ok(ResolvedSurfaceResult {
        plan,
        resolution_mode: mode,
        app_contract_count: count,
        m3_plan_digest: Some(m3.plan_digest),
        m3_resolved_order: m3.order,
        m3_conflicts: Vec::new(),
    })
}

async fn resolve_surface_plan_with_apps(
    a: &App,
    t: &str,
    profile: &BusinessModelProfile,
    channel: SurfaceChannel,
) -> Result<ResolvedSurfaceResult> {
    let manifests =
        crate::apps::capability_contract_bridge::load_active_tenant_manifests(a, t).await?;
    let inventory = crate::apps::capability_contract_bridge::build_inventory(&manifests);
    let contracts = filter_relevant_app_contracts(
        profile,
        inventory
            .apps
            .into_iter()
            .flat_map(|report| report.contracts)
            .collect(),
    );
    resolve_contracts_with_m3(profile, channel, contracts)
}

async fn plan_tasks_http(
    State(a): State<App>,
    h: RequestContext,
    Path((profile_id, channel)): Path<(String, String)>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let profile = resolve_profile_for_tenant(&a.core.db, &t, &profile_id).await?;
    let ch = parse_channel(&channel)?;
    let resolved = resolve_surface_plan_with_apps(&a, &t, &profile, ch).await?;
    let mut val = serde_json::to_value(resolved.plan).map_err(|e| bad(e.to_string()))?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert("resolutionMode".into(), json!(resolved.resolution_mode));
        obj.insert(
            "appContractCount".into(),
            json!(resolved.app_contract_count),
        );
        obj.insert("m3PlanDigest".into(), json!(resolved.m3_plan_digest));
        obj.insert("m3ResolvedOrder".into(), json!(resolved.m3_resolved_order));
        obj.insert("m3Conflicts".into(), json!(resolved.m3_conflicts));
    }
    Ok(Json(val))
}

async fn storefront_tasks_http(
    State(a): State<App>,
    h: RequestContext,
    Path(profile_id): Path<String>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let profile = resolve_profile_for_tenant(&a.core.db, &t, &profile_id).await?;
    let bundle =
        veyndo_host::surface_channels::build_storefront_bundle(&profile, &[]).map_err(bad)?;
    Ok(Json(
        serde_json::to_value(bundle).map_err(|e| bad(e.to_string()))?,
    ))
}

fn collect_commitments_from_value(
    val: Option<&Value>,
    out: &mut Vec<veyndo_host::profile::CommitmentSpec>,
    seen: &mut BTreeSet<String>,
) -> Result<()> {
    let Some(raw) = val else { return Ok(()) };
    if raw.is_null() {
        return Ok(());
    }
    let parsed: Vec<veyndo_host::profile::CommitmentSpec> = serde_json::from_value(raw.clone())
        .map_err(|e| bad(format!("invalid commitments: {e}")))?;
    for c in parsed {
        if !seen.insert(c.line_id.clone()) {
            return Err(bad(format!("duplicate commitment {}", c.line_id)));
        }
        out.push(c);
    }
    Ok(())
}

fn builtin_model_summary_json(p: &BusinessModelProfile) -> Result<Value> {
    let capabilities: Vec<&str> = p.capabilities.iter().map(|c| c.id.as_str()).collect();
    Ok(json!({
        "id": p.id,
        "title": p.title,
        "version": p.version,
        "source": "builtin",
        "capabilities": capabilities,
        "commitments": p.commitments,
        "parameters": p.parameters,
        "offerPlan": p.compile_offer_plan().map_err(bad)?,
    }))
}

fn custom_model_summary_json(
    stored: &[order_store::StoredModelDefinition],
    row: &order_store::StoredModelDefinition,
) -> Value {
    match build_custom_profile_from_stored(stored, &row.model_id) {
        Ok(Some(p)) => {
            let capabilities: Vec<&str> = p.capabilities.iter().map(|c| c.id.as_str()).collect();
            let offer_plan = p.compile_offer_plan().ok();
            json!({
                "id": p.id,
                "title": p.title,
                "version": p.version,
                "source": "custom",
                "digest": p.parameters.get("compiledDigest"),
                "capabilities": capabilities,
                "commitments": p.commitments,
                "parameters": p.parameters,
                "offerPlan": offer_plan,
            })
        }
        Ok(None) | Err(_) => {
            let capabilities: Vec<String> = row
                .definition
                .get("entries")
                .and_then(Value::as_array)
                .map(|entries| {
                    entries
                        .iter()
                        .filter_map(|e| e.get("capability").and_then(Value::as_str))
                        .map(str::to_string)
                        .collect::<BTreeSet<_>>()
                        .into_iter()
                        .collect()
                })
                .unwrap_or_default();
            let parameters = row
                .definition
                .get("values")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let mut commitments = Vec::new();
            let mut seen_lines = BTreeSet::new();
            let _ = collect_commitments_from_value(
                row.definition
                    .get("values")
                    .and_then(|v| v.get("commitments")),
                &mut commitments,
                &mut seen_lines,
            );
            let authority = if commitments.is_empty() {
                "undeclared"
            } else {
                "declared_model"
            };
            let requires_catalog_product = commitments
                .iter()
                .any(|c| c.resource_type == "catalog_product");
            json!({
                "id": row.model_id,
                "title": row.model_id,
                "version": row.version,
                "source": "custom",
                "digest": row.compiled_digest,
                "capabilities": capabilities,
                "commitments": commitments,
                "parameters": parameters,
                "offerPlan": {
                    "profileId": row.model_id,
                    "profileVersion": row.version,
                    "authority": authority,
                    "requiresCatalogProduct": requires_catalog_product,
                    "lines": commitments,
                },
            })
        }
    }
}

async fn storefront_models_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let mut tx = a.core.db.begin().await?;
    let stored = order_store::list_model_definitions(&mut tx, &t).await?;
    tx.commit().await?;
    let mut list = Vec::new();
    let mut seen = BTreeSet::new();
    for m in &stored {
        if seen.insert(m.model_id.clone()) {
            list.push(custom_model_summary_json(&stored, m));
        }
    }
    for p in builtin_catalog()? {
        if seen.insert(p.id.clone()) {
            list.push(builtin_model_summary_json(p)?);
        }
    }
    Ok(Json(json!({ "models": list })))
}

/// The commercial profile of an activated model: the shop's definition in exactly the pinned version,
/// otherwise the built-in profile. A definition without commitments sells nothing and never activates.
fn published_model(
    defs: &[order_store::StoredModelDefinition],
    model: &BusinessModelRef,
) -> Option<(&'static str, BusinessModelProfile)> {
    let pinned = defs
        .iter()
        .any(|d| d.model_id == model.id && d.version == model.version);
    let custom = pinned
        .then(|| build_custom_profile_version(defs, &model.id, &format!("={}", model.version)))
        .and_then(|profile| profile.ok().flatten())
        .map(|profile| ("custom", profile));
    let builtin = || load_builtin_profile(&model.id).ok().map(|p| ("builtin", p));
    custom
        .filter(|(_, p)| !p.commitments.is_empty())
        .or_else(|| builtin().filter(|(_, p)| !p.commitments.is_empty()))
}

/// Refuses activating a business model that the shop has not published in exactly this version.
pub(crate) async fn require_published_models(
    conn: &mut sqlx::PgConnection,
    t: &str,
    models: &[BusinessModelRef],
) -> Result<()> {
    let defs = order_store::list_model_definitions(conn, t).await?;
    for model in models {
        if !published_model(&defs, model).is_some_and(|(_, p)| p.version == model.version) {
            return Err(conflict(&format!(
                "Business model {}@{} is not published in this shop",
                model.id, model.version
            )));
        }
    }
    Ok(())
}

/// Gives a new sandbox the shop's published models with their offers, so the models its copied settings
/// activate resolve and can be ordered there.
pub(crate) async fn copy_published_models(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    stage: &str,
) -> Result<()> {
    veyndo_orders::store::staging::copy_business_models(conn, tenant, stage).await?;
    PgKernelStore::copy_published_models_in_conn(conn, tenant, stage)
        .await
        .map_err(map_kernel_err)
}

/// The business models the shop runs with their offer lines. Every member reads them, because Studio
/// derives its navigation from the commitments; a model that no longer resolves is listed separately.
async fn active_models_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let (settings, revision) = shop_settings(&a.core, &t).await?;
    let active = &settings.active_business_models;
    let defs = if active.is_empty() {
        Vec::new()
    } else {
        let mut tx = a.core.db.begin().await?;
        let defs = order_store::list_model_definitions(&mut tx, &t).await?;
        tx.commit().await?;
        defs
    };
    let (mut models, mut unresolved) = (Vec::new(), Vec::new());
    for model in active {
        match published_model(&defs, model) {
            Some((source, p)) => models.push(json!({
                "id": p.id,
                "version": p.version,
                "source": source,
                "offerPlan": p.compile_offer_plan().map_err(bad)?,
            })),
            None => unresolved.push(model),
        }
    }
    Ok(Json(
        json!({"revision": revision, "models": models, "unresolved": unresolved}),
    ))
}

async fn storefront_capacity_http(
    State(a): State<App>,
    h: RequestContext,
    Path(resource_key): Path<String>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let mut tx = a.core.db.begin().await?;
    let pools = cap_store::list_pools(&mut tx, &t).await?;
    let pool = pools
        .iter()
        .find(|p| p.resource_key == resource_key)
        .or_else(|| pools.first())
        .cloned();
    let effective_key = pool
        .as_ref()
        .map(|p| p.resource_key.clone())
        .unwrap_or(resource_key);
    let allocations = cap_store::list_for_resource(&mut tx, &t, &effective_key).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "resourceKey": effective_key,
        "pool": pool,
        "pools": pools,
        "allocations": allocations,
    })))
}

async fn storefront_reserve_capacity_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<ReserveCapReq>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    Ok(Json(exec_reserve_capacity(&a, &t, req).await?))
}

async fn discover_tools_http(
    State(a): State<App>,
    h: RequestContext,
    Query(q): Query<DiscoverQuery>,
) -> Result<Json<Value>> {
    let _t = merchant(&a, &h)?;
    Ok(Json(exec_discover_tools(&a, &h, q.q.as_deref())))
}

async fn design_plan_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<DesignPlanReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let profile = resolve_profile_for_tenant(&a.core.db, &t, &req.profile_id).await?;
    let resolved =
        resolve_surface_plan_with_apps(&a, &t, &profile, SurfaceChannel::Storefront).await?;
    let site_map = plan_site_from_tasks(&resolved.plan).map_err(bad)?;
    let directions = propose_three_directions(&req.brand_name).map_err(bad)?;
    let audits: Vec<_> = directions
        .iter()
        .map(|d| audit_direction(&site_map, d))
        .collect();
    Ok(Json(json!({
        "siteMap": site_map,
        "directions": directions,
        "audits": audits,
        "resolutionMode": resolved.resolution_mode,
        "appContractCount": resolved.app_contract_count,
        "m3PlanDigest": resolved.m3_plan_digest,
        "m3ResolvedOrder": resolved.m3_resolved_order,
        "m3Conflicts": resolved.m3_conflicts,
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DesignPublishReq {
    profile_id: String,
    brand_name: String,
    direction_id: String,
    #[serde(default)]
    region_patches: std::collections::BTreeMap<String, String>,
}

async fn design_publish_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<DesignPublishReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    crate::auth::permit(&h, "channels.manage")?;
    let profile = resolve_profile_for_tenant(&a.core.db, &t, &req.profile_id).await?;
    let mut directions = propose_three_directions(&req.brand_name).map_err(bad)?;
    let mut selected = directions
        .drain(..)
        .find(|d| d.id == req.direction_id)
        .ok_or_else(|| bad("Unknown design direction"))?;
    for (region, patch) in &req.region_patches {
        apply_scoped_region_patch(&mut selected, region, patch).map_err(bad)?;
    }
    let resolved =
        resolve_surface_plan_with_apps(&a, &t, &profile, SurfaceChannel::Storefront).await?;
    let site_map = plan_site_from_tasks(&resolved.plan).map_err(bad)?;
    let audit = audit_direction(&site_map, &selected);
    let perms = BTreeSet::from(["storefront.publish".to_string()]);
    let published = publish_site(&profile, &selected, &perms).map_err(bad)?;
    Ok(Json(json!({
        "published": published,
        "audit": audit,
        "direction": selected,
        "resolutionMode": resolved.resolution_mode,
        "appContractCount": resolved.app_contract_count,
        "m3PlanDigest": resolved.m3_plan_digest,
        "m3ResolvedOrder": resolved.m3_resolved_order,
        "m3Conflicts": resolved.m3_conflicts,
    })))
}

async fn handover_export_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<HandoverExportReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let profile = match (req.profile, req.profile_id.as_deref()) {
        (Some(p), _) => p,
        (None, Some(id)) => resolve_profile_for_tenant(&a.core.db, &t, id).await?,
        (None, None) => return Err(bad("Either profile or profileId is required")),
    };
    let mut tx = a.core.db.begin().await?;
    let stored_defs = order_store::list_model_definitions(&mut tx, &t).await?;
    tx.commit().await?;
    let mut definitions = Vec::with_capacity(stored_defs.len());
    for row in stored_defs {
        let def: ModelDefinition =
            serde_json::from_value(row.definition).map_err(|e| bad(e.to_string()))?;
        definitions.push(def);
    }
    let policy = DeveloperRolePolicy {
        agent_id: h
            .principal
            .user
            .clone()
            .unwrap_or_else(|| "operator".into()),
        project_id: t,
        allowed_sandbox_permissions: BTreeSet::new(),
        requires_operator_approval_for_publish: true,
    };
    let catalog = crate::project::host_catalog();
    let bundle = handover_to_production_with_definitions(
        catalog,
        &profile,
        &policy,
        req.operator_approved,
        definitions,
    )
    .map_err(bad)?;
    Ok(Json(
        serde_json::to_value(bundle).map_err(|e| bad(e.to_string()))?,
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HandoverImportReq {
    profile: BusinessModelProfile,
    #[serde(default)]
    definitions: Vec<ModelDefinition>,
    #[serde(default)]
    contains_secrets: bool,
}

async fn handover_import_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<HandoverImportReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    crate::auth::permit(&h, "settings.write")?;
    if req.contains_secrets {
        return Err(bad(
            "Portable handover bundle must strip all tenant secrets",
        ));
    }
    let _frozen = req
        .profile
        .freeze(crate::project::host_catalog())
        .map_err(bad)?;
    let mut imported_definitions = 0usize;
    if !req.definitions.is_empty() {
        let mut reg = ModelRegistry::default();
        for def in &req.definitions {
            reg.register(def.clone()).map_err(bad)?;
        }
        let mut tx = a.core.db.begin().await?;
        for def in &req.definitions {
            let compiled = reg
                .compile(&def.id, &format!("={}", def.version))
                .map_err(bad)?;
            let def_val = serde_json::to_value(def).map_err(|e| bad(e.to_string()))?;
            order_store::save_model_definition(
                &mut tx,
                &t,
                &def.id,
                &def.version,
                &compiled.digest,
                &def_val,
            )
            .await?;
            imported_definitions += 1;
        }
        tx.commit().await?;
    }
    let resolved = resolve_profile_for_tenant(&a.core.db, &t, &req.profile.id)
        .await
        .unwrap_or_else(|_| req.profile.clone());
    let tasks = compile_surface_plan(&resolved, SurfaceChannel::Storefront, &[]).map_err(bad)?;
    Ok(Json(json!({
        "importedTenant": t,
        "profileId": resolved.id,
        "importedDefinitions": imported_definitions,
        "tasksCount": tasks.tasks.len(),
        "containsSecrets": false,
    })))
}

fn collect_unmapped_task_actions() -> Result<Vec<String>> {
    let registered_ops: BTreeSet<&str> = crate::capabilities::OPERATIONS
        .iter()
        .map(|op| op.name)
        .collect();
    let mut unmapped = BTreeSet::new();
    for profile in builtin_catalog()? {
        for ch in [
            SurfaceChannel::Agent,
            SurfaceChannel::Storefront,
            SurfaceChannel::Admin,
            SurfaceChannel::Embed,
        ] {
            if let Ok(plan) = compile_surface_plan(profile, ch, &[]) {
                for task in plan.tasks {
                    for act in task.actions {
                        if !registered_ops.contains(act.operation.as_str()) {
                            unmapped.insert(act.operation);
                        }
                    }
                }
            }
        }
    }
    Ok(unmapped.into_iter().collect())
}

async fn evaluate_live_release(
    a: &App,
    custom_models_stored: usize,
    open_obligations: u64,
    inline_manifest: Option<Value>,
    strict_commit_match: bool,
) -> Result<veyndo_host::operations::ReleaseStatusReport> {
    let pg_version = crate::store::process::postgres_version(&a.core.db)
        .await
        .map_err(|e| Error(StatusCode::SERVICE_UNAVAILABLE, e.1))?;

    veyndo_host::operations::evaluate_release_status_report(
        veyndo_host::operations::ReleaseInputs {
            registered_operations: crate::capabilities::OPERATIONS.len(),
            unmapped_task_actions: collect_unmapped_task_actions()?,
            custom_models_stored,
            open_obligations,
            database_checked: true,
            design_audits_passed: crate::glass_ops::check_design_audits_passed(a, None).await,
            current_commit: crate::catalog_routes::build_commit().map(str::to_owned),
            postgres_version: Some(pg_version),
            strict_commit_match,
            inline_manifest,
            ..Default::default()
        },
    )
    .map_err(bad)
}

/// Host release readiness gate status (`/release/status`): returns `Unverified` with missing gates or 409 `Blocked` on tampered/stale evidence.
pub(crate) async fn public_release_status_http(
    State(a): State<App>,
) -> Result<(StatusCode, Json<Value>)> {
    let report = evaluate_live_release(&a, 0, 0, None, false).await?;
    let code = if report.status == veyndo_host::operations::ReleaseStatus::Blocked {
        StatusCode::CONFLICT
    } else {
        StatusCode::OK
    };
    let value = serde_json::to_value(&report).map_err(|e| bad(e.to_string()))?;
    Ok((code, Json(value)))
}

async fn release_status_http(
    State(a): State<App>,
    h: RequestContext,
) -> Result<(StatusCode, Json<Value>)> {
    let t = merchant(&a, &h)?;
    let templates = TemplateCatalog::load_embedded().map_err(bad)?;
    let mut tx = a.core.db.begin().await?;
    let models = order_store::list_model_definitions(&mut tx, &t).await?;
    let agreements = order_store::list_agreements(&mut tx, &t).await?;
    tx.commit().await?;

    let open_obligations: u64 = agreements
        .iter()
        .filter(|ag| ag.status == "open")
        .map(|ag| ag.open_obligations.max(0) as u64)
        .sum();

    let report = evaluate_live_release(&a, models.len(), open_obligations, None, false).await?;
    let code = if report.status == veyndo_host::operations::ReleaseStatus::Blocked {
        StatusCode::CONFLICT
    } else {
        StatusCode::OK
    };
    let value = serde_json::to_value(&report).map_err(|e| bad(e.to_string()))?;

    Ok((
        code,
        Json(json!({
            "templatesCount": templates.templates.len(),
            "operationsCount": crate::capabilities::OPERATIONS.len(),
            "modulesCount": crate::project::host_catalog().len(),
            "release": value,
        })),
    ))
}

async fn release_verify_http(
    State(a): State<App>,
    h: RequestContext,
    Json(manifest): Json<Value>,
) -> Result<(StatusCode, Json<Value>)> {
    let _t = merchant(&a, &h)?;
    let report = evaluate_live_release(&a, 0, 0, Some(manifest), true).await?;
    let code = match report.status {
        veyndo_host::operations::ReleaseStatus::Verified => StatusCode::OK,
        veyndo_host::operations::ReleaseStatus::Blocked => StatusCode::CONFLICT,
        veyndo_host::operations::ReleaseStatus::Unverified => StatusCode::UNPROCESSABLE_ENTITY,
    };
    let value = serde_json::to_value(&report).map_err(|e| bad(e.to_string()))?;
    Ok((code, Json(value)))
}

/// The published models and recent records of a business, with the lists the caller's rights leave out.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct BusinessOverview {
    models: Vec<order_store::StoredModelDefinition>,
    agreements: Vec<order_store::StoredAgreement>,
    pools: Vec<cap_store::CapacityPoolRow>,
    reservations: Vec<cap_store::AllocationRow>,
    entitlements: Vec<order_store::StoredEntitlement>,
    rentals: Vec<order_store::StoredRental>,
    usage_periods: Vec<UsagePeriod>,
    splits: Vec<split_store::StoredSettlementSplit>,
    period_ratings: Vec<meter_store::PeriodRatingRow>,
    withheld: Vec<&'static str>,
}

/// A metered period without its price.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UsagePeriod {
    subscription_id: String,
    period_key: String,
    total_units: i64,
}

/// Studio opens the workspace with `orders.read` or `settings.read`: operational records need the former,
/// amounts and payouts also `payments.read`. A list the member may not read is empty and named in
/// `withheld`, so it never passes for an empty business.
async fn commerce_overview_http(
    State(a): State<App>,
    h: RequestContext,
) -> Result<Json<BusinessOverview>> {
    let t = merchant(&a, &h)?;
    let records = permit(&h, "orders.read").is_ok();
    if !records {
        permit(&h, "settings.read")?;
    }
    let amounts = records && permit(&h, "payments.read").is_ok();
    let mut tx = a.core.db.begin().await?;
    let mut view = BusinessOverview {
        models: order_store::list_model_definitions(&mut tx, &t).await?,
        ..Default::default()
    };
    if records {
        view.agreements = order_store::list_agreements(&mut tx, &t).await?;
        view.pools = cap_store::list_pools(&mut tx, &t).await?;
        view.reservations = cap_store::list_recent_reservations(&mut tx, &t).await?;
        view.entitlements = order_store::list_recent_entitlements(&mut tx, &t).await?;
        view.rentals = order_store::list_recent_rentals(&mut tx, &t).await?;
        let ratings = meter_store::list_period_ratings(&mut tx, &t).await?;
        view.usage_periods = ratings
            .iter()
            .map(|r| UsagePeriod {
                subscription_id: r.subscription_id.clone(),
                period_key: r.period_key.clone(),
                total_units: r.total_units,
            })
            .collect();
        if amounts {
            view.period_ratings = ratings;
        }
    } else {
        view.withheld.extend([
            "agreements",
            "pools",
            "reservations",
            "entitlements",
            "rentals",
            "usagePeriods",
        ]);
    }
    if amounts {
        view.splits = split_store::list_splits(&mut tx, &t).await?;
    } else {
        view.withheld.extend(["splits", "periodRatings"]);
    }
    tx.commit().await?;
    Ok(Json(view))
}

/// The newest version of a model the shop published itself; none when it published no such model.
fn build_custom_profile_from_stored(
    defs: &[order_store::StoredModelDefinition],
    id: &str,
) -> Result<Option<BusinessModelProfile>> {
    build_custom_profile_version(defs, id, "*")
}

fn build_custom_profile_version(
    defs: &[order_store::StoredModelDefinition],
    id: &str,
    version_req: &str,
) -> Result<Option<BusinessModelProfile>> {
    if !defs.iter().any(|d| d.model_id == id) {
        return Ok(None);
    }
    let mut reg = ModelRegistry::default();

    for row in defs {
        let def: ModelDefinition =
            serde_json::from_value(row.definition.clone()).map_err(|e| bad(e.to_string()))?;

        reg.register(def).map_err(bad)?;
    }
    let compiled = reg.compile(id, version_req).map_err(bad)?;
    let root_values = compiled
        .parameter_bindings
        .get("")
        .cloned()
        .unwrap_or_default();
    let mut cap_reqs: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    for entry in compiled.entries.values() {
        cap_reqs
            .entry(entry.capability.clone())
            .or_insert_with(|| entry.version.clone());
    }
    let capabilities = cap_reqs
        .into_iter()
        .map(|(cap_id, version)| veyndo_host::plan::Requirement {
            id: cap_id,
            version,
            provider: None,
        })
        .collect();
    let mut commitments = Vec::new();
    let mut seen_lines = BTreeSet::new();
    collect_commitments_from_value(
        root_values.get("commitments"),
        &mut commitments,
        &mut seen_lines,
    )?;
    for (namespace, bindings) in &compiled.parameter_bindings {
        if namespace.is_empty() {
            continue;
        }
        collect_commitments_from_value(
            bindings.get("commitments"),
            &mut commitments,
            &mut seen_lines,
        )?;
    }
    let mut parameters = root_values;
    parameters.insert(
        "compiledDigest".into(),
        Value::String(compiled.digest.clone()),
    );
    parameters.insert(
        "bindings".into(),
        serde_json::to_value(&compiled.parameter_bindings).unwrap_or(Value::Null),
    );
    let custom = BusinessModelProfile {
        id: compiled.root_id,
        version: compiled.root_version,
        title: id.into(),
        capabilities,
        commitments,
        parameters,
    };
    custom.validate().map_err(bad)?;
    Ok(Some(custom))
}

async fn resolve_profile_for_tenant(
    db: &veyndo_runtime::scoped_pool::ScopedPool,
    tenant_id: &str,
    id: &str,
) -> Result<BusinessModelProfile> {
    let mut tx = db.begin().await?;
    let defs = order_store::list_model_definitions(&mut tx, tenant_id).await?;
    tx.commit().await?;

    if let Some(custom) = build_custom_profile_from_stored(&defs, id)? {
        return Ok(custom);
    }

    load_builtin_profile(id)
}

/// Keep the same base profiles for discovery, execution and release validation.
fn builtin_catalog() -> Result<&'static [BusinessModelProfile]> {
    static CATALOG: std::sync::OnceLock<Vec<BusinessModelProfile>> = std::sync::OnceLock::new();
    if let Some(profiles) = CATALOG.get() {
        return Ok(profiles);
    }
    let mut profiles = BusinessModelProfile::embedded_profiles().map_err(bad)?;
    for model in veyndo_host::model_relations::load_base_profiles().map_err(bad)? {
        if !profiles.iter().any(|p| p.id == model.id) {
            profiles.push(model);
        }
    }
    Ok(CATALOG.get_or_init(|| profiles))
}

fn load_builtin_profile(id: &str) -> Result<BusinessModelProfile> {
    builtin_catalog()?
        .iter()
        .find(|p| p.id == id)
        .cloned()
        .ok_or_else(|| bad(format!("Unknown business-model profile {id}")))
}

fn parse_channel(ch: &str) -> Result<SurfaceChannel> {
    match ch {
        "agent" => Ok(SurfaceChannel::Agent),
        "storefront" => Ok(SurfaceChannel::Storefront),
        "admin" => Ok(SurfaceChannel::Admin),
        "embed" => Ok(SurfaceChannel::Embed),
        _ => Err(bad("Unknown surface channel")),
    }
}

const DEFAULT_USERLAND_BLUEPRINT: &str = include_str!("../profiles/dtc-retail/blueprint.json");

fn compile_userland_blueprint_lock(raw: &str) -> Result<KernelModelLock> {
    let bp: AlgebraicBlueprint = serde_json::from_str(raw).map_err(|e| bad(e.to_string()))?;
    compile_blueprint_obj(bp)
}

fn compile_blueprint_obj(bp: AlgebraicBlueprint) -> Result<KernelModelLock> {
    let lock_digest = canonical_sha256(&bp.required_capabilities).map_err(bad)?;
    let project_lock = KernelProjectLock {
        project_id: format!("userland:{}", bp.model_id),
        modules: BTreeMap::new(),
        capabilities: bp.required_capabilities.clone(),
        lock_digest,
    };
    let model_id = bp.model_id.clone();
    let version = bp.version.clone();
    compile_algebraic_model(&model_id, &version, &[bp], &project_lock).map_err(|e| bad(e.0))
}

async fn resolve_checkout_model_lock(
    tx: &mut sqlx::PgConnection,
    tenant: &str,
    model_id: &str,
) -> Result<KernelModelLock> {
    let clean_id = model_id.split('@').next().unwrap_or(model_id);
    if let Ok(defs) = order_store::list_model_definitions(&mut *tx, tenant).await
        && let Some(row) = defs
            .into_iter()
            .find(|r| r.model_id == clean_id || r.model_id == model_id)
        && let Ok(bp) = serde_json::from_value::<AlgebraicBlueprint>(row.definition.clone())
        && let Ok(lock) = compile_blueprint_obj(bp)
    {
        return Ok(lock);
    }
    if let Ok(bp) = serde_json::from_str::<AlgebraicBlueprint>(DEFAULT_USERLAND_BLUEPRINT)
        && bp.model_id == clean_id
    {
        return compile_blueprint_obj(bp);
    }
    if let Ok(profile) = load_builtin_profile(clean_id) {
        let caps: Vec<String> = profile.capabilities.iter().map(|c| c.id.clone()).collect();
        let obligations: Vec<KernelObligationNode> = profile
            .capabilities
            .iter()
            .enumerate()
            .map(|(idx, cap)| KernelObligationNode {
                node_key: format!("cap_{idx}_{}", cap.id.replace('.', "_")),
                debtor_party: "merchant".into(),
                creditor_party: "buyer".into(),
                type_uri: format!("veyndo:capability:{}", cap.id),
                payload: serde_json::json!({ "capability": cap.id }),
                state: KernelObligationState::Ready,
                trigger_kind: "manual".into(),
            })
            .collect();
        let exports = obligations
            .last()
            .map(|o| vec![o.node_key.clone()])
            .unwrap_or_default();
        return compile_blueprint_obj(AlgebraicBlueprint {
            model_id: profile.id,
            version: profile.version,
            required_capabilities: caps,
            pinned_ports: BTreeMap::new(),
            parameters: BTreeMap::new(),
            values: BTreeMap::new(),
            obligations,
            edges: Vec::new(),
            submodels: Vec::new(),
            cross_edges: Vec::new(),
            exports,
        });
    }
    compile_userland_blueprint_lock(DEFAULT_USERLAND_BLUEPRINT)
}

pub(crate) fn map_kernel_err(err: veyndo_kernel::traits::KernelError) -> Error {
    match err.code.as_str() {
        "conflict" => conflict(&err.message),
        "unauthorized" | "forbidden" => Error(StatusCode::FORBIDDEN, err.message),
        "not_found" => Error(StatusCode::NOT_FOUND, err.message),
        _ => bad(err.message),
    }
}

#[derive(Clone, Debug)]
struct ScopedPoolTxProvider(veyndo_runtime::scoped_pool::ScopedPool);

impl ScopedPoolTxProvider {
    fn verify_active_scope(
        tenant: &str,
    ) -> std::result::Result<(), veyndo_kernel::traits::KernelError> {
        use veyndo_kernel::traits::KernelError;
        use veyndo_runtime::tenant_scope::{Scope, current};
        match current() {
            Scope::Tenant(ref active)
            | Scope::Personal {
                tenant: ref active, ..
            }
            | Scope::Actor {
                tenant: ref active, ..
            } => {
                if active != tenant {
                    return Err(KernelError::unauthorized("tenant scope mismatch"));
                }
                Ok(())
            }
            Scope::Denied | Scope::System => Err(KernelError::unauthorized(
                "active tenant database scope required",
            )),
        }
    }
}

impl veyndo_kernel::store::TenantTxProvider for ScopedPoolTxProvider {
    fn begin_tenant_tx<'a>(
        &'a self,
        tenant: &'a str,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<
                    Output = std::result::Result<
                        sqlx::Transaction<'static, sqlx::Postgres>,
                        veyndo_kernel::traits::KernelError,
                    >,
                > + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            use veyndo_kernel::traits::KernelError;
            Self::verify_active_scope(tenant)?;
            self.0
                .begin()
                .await
                .map_err(|e| KernelError::internal(format!("begin scoped tx failed: {e}")))
        })
    }

    fn begin_replica_read_tx<'a>(
        &'a self,
        tenant: &'a str,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<
                    Output = std::result::Result<
                        sqlx::Transaction<'static, sqlx::Postgres>,
                        veyndo_kernel::traits::KernelError,
                    >,
                > + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            use veyndo_kernel::traits::KernelError;
            Self::verify_active_scope(tenant)?;
            self.0
                .begin_replica_read()
                .await
                .map_err(|e| KernelError::internal(format!("begin replica read tx failed: {e}")))
        })
    }
}

pub(crate) fn kernel_store_for_app(a: &App) -> PgKernelStore {
    PgKernelStore::with_tx_provider(Arc::new(ScopedPoolTxProvider(a.core.db.clone())))
}

pub(crate) fn host_kernel_registry() -> &'static Arc<RwLock<KernelPortRegistry>> {
    static REGISTRY: OnceLock<Arc<RwLock<KernelPortRegistry>>> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut reg = KernelPortRegistry::new();
        let _ = reg.register_valuation(Arc::new(ReferenceLinearValuation::new(
            "eval.linear",
            "1.0.0",
        )));
        let _ = reg.register_effect_adapter(Arc::new(DeterministicEffectAdapter::new(
            "payout.webhook",
            "1.0.0",
        )));
        crate::glass_ops::register_psp_effect_adapter(&mut reg);
        Arc::new(RwLock::new(reg))
    })
}

pub(crate) fn host_project_lock(registry: &Arc<RwLock<KernelPortRegistry>>) -> KernelProjectLock {
    host_project_lock_from_registry(registry)
}

fn host_project_lock_from_registry(
    registry: &Arc<RwLock<KernelPortRegistry>>,
) -> KernelProjectLock {
    let mut caps = Vec::new();
    let mut modules = BTreeMap::new();
    if let Ok(guard) = registry.read() {
        for rel in guard.releases.values() {
            modules.insert(rel.id.clone(), rel.clone());
            caps.extend(rel.capabilities.clone());
        }
    }
    caps.sort();
    caps.dedup();
    let digest = canonical_sha256(&caps).unwrap_or_else(|_| "0".repeat(64));
    KernelProjectLock {
        project_id: "veyndo-host".into(),
        modules,
        capabilities: caps,
        lock_digest: digest,
    }
}

fn eis_verb_permission(verb: &str) -> &'static str {
    match verb {
        "inspect_project_lock" => "settings.read",
        "discover_offers" | "inspect_action_space" | "read_ledger_statement" => "orders.read",
        "approve_mandate_action" => "b2b.manage",
        _ => "orders.write",
    }
}

fn is_eis_read_verb(verb: &str) -> bool {
    matches!(
        verb,
        "inspect_project_lock"
            | "discover_offers"
            | "inspect_action_space"
            | "read_ledger_statement"
    )
}

fn is_storefront_buyer_eis_verb(verb: &str) -> bool {
    matches!(
        verb,
        "discover_offers"
            | "inspect_action_space"
            | "read_ledger_statement"
            | "reserve_allocation"
            | "request_quote"
            | "commit_agreement"
            | "submit_attestation"
    )
}

fn resolve_eis_principal(h: &RequestContext, explicit: Option<&str>, fallback: &str) -> String {
    explicit
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "@self")
        .or_else(|| {
            req_header(h, "x-principal-id")
                .map(str::trim)
                .filter(|s| !s.is_empty() && *s != "@self")
        })
        .or_else(|| {
            h.principal
                .user
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or(fallback)
        .to_string()
}

fn resolve_idempotency_key(h: &RequestContext, explicit: Option<&str>) -> String {
    explicit
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            req_header(h, "idempotency-key")
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .or_else(|| {
            req_header(h, "x-idempotency-key")
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .map(ToString::to_string)
        .unwrap_or_default()
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct EisActionSpaceQuery {
    agreement_id: Option<String>,
    principal_id: Option<String>,
    role: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EisExecuteReq {
    verb: String,
    #[serde(default)]
    args: Value,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    principal_id: Option<String>,
    #[serde(default)]
    role: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct EisVerbPathReq {
    #[serde(default)]
    args: Value,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    principal_id: Option<String>,
    #[serde(default)]
    role: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EisRegisterEvaluatorReq {
    port_id: String,
    version: String,
    source_wat: String,
    #[serde(default)]
    unit_schema: Value,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct EisSetupPrincipalInput {
    id: String,
    party_ref: String,
    #[serde(default = "default_display_kind")]
    display_kind: String,
    #[serde(default = "default_true")]
    active: bool,
}
fn default_display_kind() -> String {
    "operator".into()
}
fn default_true() -> bool {
    true
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct EisSetupMandateInput {
    id: String,
    principal_id: String,
    role: String,
    #[serde(default)]
    allowed_actions: BTreeSet<String>,
    delegated_from: Option<String>,
    approval_threshold_minor: Option<i64>,
    budget_ceiling_minor: Option<i64>,
    budget_unit: Option<String>,
    expires_at_epoch_secs: Option<i64>,
    #[serde(default = "default_true")]
    active: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct EisSetupPoolInput {
    id: String,
    owner: String,
    kind: String,
    resource_id: String,
    #[serde(default = "default_rev_one")]
    rev: i64,
    capacity: i64,
    unit: String,
}
fn default_rev_one() -> i64 {
    1
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct EisSetupOfferInput {
    id: String,
    model_lock_id: String,
    #[serde(default = "default_offer_ver_one")]
    offer_version: i32,
    #[serde(default)]
    parameters: BTreeMap<String, Value>,
    #[serde(default = "default_true")]
    active: bool,
}
fn default_offer_ver_one() -> i32 {
    1
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct EisSetupReq {
    #[serde(default)]
    principals: Vec<EisSetupPrincipalInput>,
    #[serde(default)]
    mandates: Vec<EisSetupMandateInput>,
    #[serde(default)]
    revoke_mandates: Vec<String>,
    #[serde(default)]
    pools: Vec<EisSetupPoolInput>,
    #[serde(default)]
    blueprints: Vec<AlgebraicBlueprint>,
    #[serde(default)]
    offers: Vec<EisSetupOfferInput>,
    #[serde(default)]
    evaluators: Vec<EisRegisterEvaluatorReq>,
}

async fn eis_verbs_http(State(_a): State<App>, _h: RequestContext) -> Result<Json<Value>> {
    Ok(Json(json!({ "verbs": all_eis_verbs() })))
}

async fn eis_action_space_http(
    State(a): State<App>,
    h: RequestContext,
    Query(q): Query<EisActionSpaceQuery>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let store = PgKernelStore::with_tx_provider(Arc::new(ScopedPoolTxProvider(a.core.db.clone())));
    let registry = host_kernel_registry();
    let _ = sync_and_collect_evaluators(&store, registry, &t)
        .await
        .map_err(map_kernel_err)?;
    let lock = host_project_lock_from_registry(registry);
    let scope = KernelRequestScope {
        tenant: t,
        principal_id: resolve_eis_principal(&h, q.principal_id.as_deref(), "operator"),
        role: q.role.unwrap_or_else(|| "merchant".into()),
    };
    let report =
        build_action_space_report(&store, registry, &lock, &scope, q.agreement_id.as_deref())
            .await
            .map_err(map_kernel_err)?;
    Ok(Json(
        serde_json::to_value(report).map_err(|e| bad(e.to_string()))?,
    ))
}

#[allow(clippy::too_many_arguments)]
async fn eis_execute_core(
    a: &App,
    h: &RequestContext,
    tenant_id: String,
    principal_id: String,
    role: String,
    verb: &str,
    args: Value,
    idempotency: String,
    enforce_merchant_rbac: bool,
) -> Result<Value> {
    let store = PgKernelStore::with_tx_provider(Arc::new(ScopedPoolTxProvider(a.core.db.clone())));
    let registry = host_kernel_registry();
    let evaluators = sync_and_collect_evaluators(&store, registry, &tenant_id)
        .await
        .map_err(map_kernel_err)?;
    let resolved_canon = normalize_eis_verb_name(verb).or_else(|| {
        veyndo_kernel::eis::match_port_tool_name(verb, &evaluators).map(|_| "request_quote")
    });
    if enforce_merchant_rbac && let Some(canon) = resolved_canon {
        crate::auth::permit(h, eis_verb_permission(canon))?;
    }
    let lock = host_project_lock_from_registry(registry);
    let trace_tenant = tenant_id.clone();
    let scope = KernelRequestScope {
        tenant: tenant_id,
        principal_id,
        role,
    };
    let req_started = std::time::Instant::now();
    let api_started_epoch_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let scrubbed_args = crate::glass_ops::scrub_pii_value(args.clone());
    let trace_id = req_header(h, "x-trace-id")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            let cur = veyndo_runtime::trace::current();
            if cur.is_empty() {
                veyndo_runtime::trace::fresh()
            } else {
                cur
            }
        });
    let pre_exec_us = req_started.elapsed().as_micros() as u64;
    let (receipt, exec_trace): (_, EisExecutionTrace) = execute_eis_verb_traced(
        &store,
        registry,
        &lock,
        scope,
        verb,
        args,
        KernelIdempotencyKey(idempotency),
    )
    .await
    .map_err(map_kernel_err)?;
    let receipt_started = std::time::Instant::now();
    let serialized = serde_json::to_value(&receipt).map_err(|e| bad(e.to_string()))?;
    let receipt_encode_us = receipt_started.elapsed().as_micros() as u64;
    crate::glass_ops::record_eis_trace(
        &trace_id,
        &trace_tenant,
        verb,
        &scrubbed_args,
        &receipt,
        &exec_trace,
        api_started_epoch_ms,
        pre_exec_us,
        receipt_encode_us,
    );
    Ok(serialized)
}

async fn eis_execute_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<EisExecuteReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let principal = resolve_eis_principal(&h, req.principal_id.as_deref(), "operator");
    let role = req.role.unwrap_or_else(|| "merchant".into());
    let idem = resolve_idempotency_key(&h, req.idempotency_key.as_deref());
    let out = eis_execute_core(&a, &h, t, principal, role, &req.verb, req.args, idem, true).await?;
    Ok(Json(out))
}

async fn eis_query_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<EisExecuteReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let canon = normalize_eis_verb_name(&req.verb)
        .filter(|v| is_eis_read_verb(v))
        .ok_or_else(|| {
            Error(
                StatusCode::FORBIDDEN,
                "Read-only EIS query endpoint only permits read verbs".into(),
            )
        })?;
    let principal = resolve_eis_principal(&h, req.principal_id.as_deref(), "operator");
    let role = req.role.unwrap_or_else(|| "merchant".into());
    let out = eis_execute_core(
        &a,
        &h,
        t,
        principal,
        role,
        canon,
        req.args,
        String::new(),
        true,
    )
    .await?;
    Ok(Json(out))
}

async fn eis_execute_verb_path_http(
    State(a): State<App>,
    h: RequestContext,
    Path(verb): Path<String>,
    Json(req): Json<EisVerbPathReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let principal = resolve_eis_principal(&h, req.principal_id.as_deref(), "operator");
    let role = req.role.unwrap_or_else(|| "merchant".into());
    let idem = resolve_idempotency_key(&h, req.idempotency_key.as_deref());
    let out = eis_execute_core(&a, &h, t, principal, role, &verb, req.args, idem, true).await?;
    Ok(Json(out))
}

async fn eis_list_evaluators_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let store = PgKernelStore::with_tx_provider(Arc::new(ScopedPoolTxProvider(a.core.db.clone())));
    let registry = host_kernel_registry();
    let evaluators = sync_and_collect_evaluators(&store, registry, &t)
        .await
        .map_err(map_kernel_err)?;
    Ok(Json(json!({ "evaluators": evaluators })))
}

async fn eis_register_evaluator_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<EisRegisterEvaluatorReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let store = PgKernelStore::with_tx_provider(Arc::new(ScopedPoolTxProvider(a.core.db.clone())));
    let registry = host_kernel_registry();
    let ev = register_wasm_evaluator_persistent(
        &store,
        registry,
        &t,
        &req.port_id,
        &req.version,
        &req.source_wat,
        req.unit_schema,
    )
    .await
    .map_err(map_kernel_err)?;
    Ok(Json(json!({ "evaluator": ev })))
}

async fn eis_setup_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<EisSetupReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let caller_principal = resolve_eis_principal(&h, None, "operator");
    let store = PgKernelStore::with_tx_provider(Arc::new(ScopedPoolTxProvider(a.core.db.clone())));
    let registry = host_kernel_registry();

    let mut evaluator_summaries = Vec::new();
    for ev in req.evaluators {
        let out = register_wasm_evaluator_persistent(
            &store,
            registry,
            &t,
            &ev.port_id,
            &ev.version,
            &ev.source_wat,
            ev.unit_schema,
        )
        .await
        .map_err(map_kernel_err)?;
        evaluator_summaries.push(out);
    }

    for p in &req.principals {
        let resolved_id = if p.id == "@self" {
            caller_principal.clone()
        } else {
            p.id.clone()
        };
        let resolved_party = if p.party_ref == "@self" {
            format!("party:{caller_principal}")
        } else {
            p.party_ref.clone()
        };
        store
            .upsert_principal(&KernelPrincipal {
                tenant: t.clone(),
                id: resolved_id,
                party_ref: resolved_party,
                display_kind: p.display_kind.clone(),
                active: p.active,
                revision: 1,
            })
            .await
            .map_err(map_kernel_err)?;
    }

    for m in &req.mandates {
        let resolved_pid = if m.principal_id == "@self" {
            caller_principal.clone()
        } else {
            m.principal_id.clone()
        };
        store
            .upsert_mandate(&KernelMandate {
                tenant: t.clone(),
                id: m.id.clone(),
                principal_id: resolved_pid,
                role: m.role.clone(),
                allowed_actions: m.allowed_actions.clone(),
                delegated_from: m.delegated_from.clone(),
                approval_threshold_minor: m.approval_threshold_minor,
                budget_ceiling_minor: m.budget_ceiling_minor,
                budget_unit: m.budget_unit.clone(),
                spent_minor: 0,
                expires_at_epoch_secs: m.expires_at_epoch_secs,
                active: m.active,
                revision: 1,
            })
            .await
            .map_err(map_kernel_err)?;
    }

    for mid in &req.revoke_mandates {
        store
            .revoke_mandate(&t, mid)
            .await
            .map_err(map_kernel_err)?;
    }

    for pool in &req.pools {
        store
            .upsert_resource_pool(&KernelResourcePool {
                tenant: t.clone(),
                id: pool.id.clone(),
                resource: KernelResourceRef {
                    owner: pool.owner.clone(),
                    kind: pool.kind.clone(),
                    id: pool.resource_id.clone(),
                    rev: pool.rev,
                },
                capacity: pool.capacity,
                unit: pool.unit.clone(),
            })
            .await
            .map_err(map_kernel_err)?;
    }

    let mut compiled_locks = Vec::new();
    for bp in req.blueprints {
        let model_lock = compile_blueprint_obj(bp)?;
        store
            .publish_model_lock(&t, &model_lock)
            .await
            .map_err(map_kernel_err)?;
        compiled_locks.push(json!({
            "id": model_lock.id,
            "modelId": model_lock.model_id,
            "version": model_lock.version,
            "digest": model_lock.digest,
        }));
    }

    let mut published_offers = Vec::new();
    for o in req.offers {
        let digest = canonical_sha256(&(&o.id, &o.model_lock_id, o.offer_version, &o.parameters))
            .map_err(bad)?;
        let offer = KernelOfferVersion {
            tenant: t.clone(),
            id: o.id.clone(),
            model_lock_id: o.model_lock_id.clone(),
            offer_version: o.offer_version,
            digest,
            parameters: o.parameters,
            active: o.active,
        };
        store.publish_offer(&offer).await.map_err(map_kernel_err)?;
        published_offers.push(json!({
            "id": offer.id,
            "modelLockId": offer.model_lock_id,
            "offerVersion": offer.offer_version,
            "digest": offer.digest,
        }));
    }

    Ok(Json(json!({
        "tenant": t,
        "callerPrincipalId": caller_principal,
        "principalsConfigured": req.principals.len(),
        "mandatesConfigured": req.mandates.len(),
        "mandatesRevoked": req.revoke_mandates.len(),
        "poolsConfigured": req.pools.len(),
        "modelLocks": compiled_locks,
        "offers": published_offers,
        "evaluators": evaluator_summaries,
    })))
}

async fn storefront_eis_action_space_http(
    State(a): State<App>,
    h: RequestContext,
    Query(q): Query<EisActionSpaceQuery>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let store = PgKernelStore::with_tx_provider(Arc::new(ScopedPoolTxProvider(a.core.db.clone())));
    let registry = host_kernel_registry();
    let _ = sync_and_collect_evaluators(&store, registry, &t)
        .await
        .map_err(map_kernel_err)?;
    let lock = host_project_lock_from_registry(registry);
    let scope = KernelRequestScope {
        tenant: t,
        principal_id: resolve_eis_principal(&h, q.principal_id.as_deref(), "buyer"),
        role: "buyer".into(),
    };
    let report =
        build_action_space_report(&store, registry, &lock, &scope, q.agreement_id.as_deref())
            .await
            .map_err(map_kernel_err)?;
    Ok(Json(
        serde_json::to_value(report).map_err(|e| bad(e.to_string()))?,
    ))
}

async fn storefront_eis_execute_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<EisExecuteReq>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let store = PgKernelStore::with_tx_provider(Arc::new(ScopedPoolTxProvider(a.core.db.clone())));
    let registry = host_kernel_registry();
    let evaluators = sync_and_collect_evaluators(&store, registry, &t)
        .await
        .map_err(map_kernel_err)?;
    let canon = normalize_eis_verb_name(&req.verb)
        .or_else(|| {
            veyndo_kernel::eis::match_port_tool_name(&req.verb, &evaluators)
                .map(|_| "request_quote")
        })
        .ok_or_else(|| bad(format!("Unknown EIS verb '{}'", req.verb)))?;
    if !is_storefront_buyer_eis_verb(canon) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            format!("Storefront buyer callers may not execute merchant verb '{canon}'"),
        ));
    }
    let principal = resolve_eis_principal(&h, req.principal_id.as_deref(), "buyer");
    let idem = resolve_idempotency_key(&h, req.idempotency_key.as_deref());
    let out = eis_execute_core(
        &a,
        &h,
        t,
        principal,
        "buyer".into(),
        &req.verb,
        req.args,
        idem,
        false,
    )
    .await?;
    Ok(Json(out))
}

/// Discover dynamic EIS and live registered evaluator tools for MCP `tools/list`.
pub(crate) async fn eis_mcp_tools(a: &App, h: &RequestContext) -> Result<Vec<Value>> {
    if let Ok(t) = merchant(a, h) {
        let store =
            PgKernelStore::with_tx_provider(Arc::new(ScopedPoolTxProvider(a.core.db.clone())));
        let registry = host_kernel_registry();
        let _ = sync_and_collect_evaluators(&store, registry, &t)
            .await
            .map_err(map_kernel_err)?;
        let lock = host_project_lock_from_registry(registry);
        let scope = KernelRequestScope {
            tenant: t,
            principal_id: resolve_eis_principal(h, None, "operator"),
            role: "merchant".into(),
        };
        let report = build_action_space_report(&store, registry, &lock, &scope, None)
            .await
            .map_err(map_kernel_err)?;
        let mut filtered = Vec::new();
        for tool in report.mcp_tools {
            let Some(name) = tool.get("name").and_then(Value::as_str) else {
                continue;
            };
            let allowed_tool = if let Some(verb) = normalize_eis_verb_name(name) {
                crate::auth::allowed(h, eis_verb_permission(verb))
            } else {
                // Dynamic evaluator port tools map to `request_quote` (`orders.write`)
                crate::auth::allowed(h, "orders.write")
            };
            if allowed_tool {
                filtered.push(tool);
            }
        }
        return Ok(filtered);
    }

    if req_header(h, "x-principal-id").is_some()
        && let Ok(t) = tenant(h)
    {
        let store =
            PgKernelStore::with_tx_provider(Arc::new(ScopedPoolTxProvider(a.core.db.clone())));
        let registry = host_kernel_registry();
        let _ = sync_and_collect_evaluators(&store, registry, &t)
            .await
            .map_err(map_kernel_err)?;
        let lock = host_project_lock_from_registry(registry);
        let scope = KernelRequestScope {
            tenant: t,
            principal_id: resolve_eis_principal(h, None, "buyer"),
            role: "buyer".into(),
        };
        let report = build_action_space_report(&store, registry, &lock, &scope, None)
            .await
            .map_err(map_kernel_err)?;
        let buyer_tools = report
            .mcp_tools
            .into_iter()
            .filter(|tool| {
                let Some(name) = tool.get("name").and_then(Value::as_str) else {
                    return false;
                };
                if let Some(v) = normalize_eis_verb_name(name) {
                    is_storefront_buyer_eis_verb(v)
                } else {
                    true
                }
            })
            .collect();
        return Ok(buyer_tools);
    }

    Ok(Vec::new())
}

/// Execute any `eis.<verb>` or dynamic `eis.port.<id>` MCP call via the Ring-0 EIS dispatcher.
pub(crate) async fn invoke_eis_mcp(
    a: &App,
    h: &RequestContext,
    name: &str,
    input: &Value,
) -> Result<Value> {
    let idem = resolve_idempotency_key(h, None);
    let effective_idem = if idem.is_empty() {
        format!("mcp-{}", uuid::Uuid::new_v4())
    } else {
        idem
    };
    if let Ok(t) = merchant(a, h) {
        let principal = resolve_eis_principal(h, None, "operator");
        return eis_execute_core(
            a,
            h,
            t,
            principal,
            "merchant".into(),
            name,
            input.clone(),
            effective_idem,
            true,
        )
        .await;
    }
    let t = tenant(h)?;
    let store = PgKernelStore::with_tx_provider(Arc::new(ScopedPoolTxProvider(a.core.db.clone())));
    let registry = host_kernel_registry();
    let evaluators = sync_and_collect_evaluators(&store, registry, &t)
        .await
        .map_err(map_kernel_err)?;
    let canon = normalize_eis_verb_name(name)
        .or_else(|| {
            veyndo_kernel::eis::match_port_tool_name(name, &evaluators).map(|_| "request_quote")
        })
        .ok_or_else(|| bad(format!("Unknown EIS tool '{name}'")))?;
    if !is_storefront_buyer_eis_verb(canon) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            format!("Storefront buyer MCP caller cannot invoke '{canon}'"),
        ));
    }
    let principal = resolve_eis_principal(h, None, "buyer");
    eis_execute_core(
        a,
        h,
        t,
        principal,
        "buyer".into(),
        name,
        input.clone(),
        effective_idem,
        false,
    )
    .await
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PartyRefView {
    id: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PartyContextView {
    economic_party: PartyRefView,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CheckoutOrderView {
    id: String,
    obligations: Vec<Obligation>,
    party_context: Option<PartyContextView>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AttachedRecord {
    kind: &'static str,
    id: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ModularAttachment {
    modular_commerce: ModularDetails,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ModularDetails {
    agreement_id: String,
    kernel_agreement_id: String,
    agreement_digest: String,
    model_id: String,
    records: Vec<AttachedRecord>,
}

async fn build_checkout_initial_ledger(
    tx: &mut sqlx::PgConnection,
    tenant: &str,
    order_id: &str,
    buyer_ref: &str,
    currency: &str,
    total_minor: i64,
) -> Result<Option<KernelLedgerTransaction>> {
    if total_minor <= 0 {
        return Ok(None);
    }
    let receivable_acct = format!("acct:receivable:{order_id}:{currency}");
    let revenue_acct = format!("acct:revenue:{order_id}:{currency}");
    PgKernelStore::ensure_ledger_account_in_conn(
        &mut *tx,
        &KernelLedgerAccount {
            tenant: tenant.to_string(),
            id: receivable_acct.clone(),
            agreement_id: None,
            holder_ref: buyer_ref.to_string(),
            account_kind: "receivable".into(),
            unit: currency.to_string(),
            balance_minor: 0,
            revision: 1,
        },
    )
    .await
    .map_err(map_kernel_err)?;
    PgKernelStore::ensure_ledger_account_in_conn(
        &mut *tx,
        &KernelLedgerAccount {
            tenant: tenant.to_string(),
            id: revenue_acct.clone(),
            agreement_id: None,
            holder_ref: "merchant".into(),
            account_kind: "revenue".into(),
            unit: currency.to_string(),
            balance_minor: 0,
            revision: 1,
        },
    )
    .await
    .map_err(map_kernel_err)?;
    Ok(Some(KernelLedgerTransaction {
        tenant: tenant.to_string(),
        id: format!("ltx:checkout:{order_id}"),
        agreement_id: None,
        idempotency_key: format!("ledger:checkout:{order_id}"),
        description: format!("Order {order_id} receivable and revenue recognition"),
        reversals_tx_id: None,
        entries: vec![
            KernelLedgerEntry::debit(receivable_acct, currency, total_minor),
            KernelLedgerEntry::credit(revenue_acct, currency, total_minor),
        ],
    }))
}

async fn commit_checkout_kernel_agreement(
    tx: &mut sqlx::PgConnection,
    tenant: &str,
    draft: &DraftSelection,
    order_id: &str,
    model_lock: &veyndo_kernel::binding::ModelLock,
) -> Result<veyndo_kernel::binding::Agreement> {
    let idem_key = format!("checkout:order:{order_id}");
    if let Some(existing) =
        PgKernelStore::find_agreement_by_idempotency_in_conn(&mut *tx, tenant, &idem_key)
            .await
            .map_err(map_kernel_err)?
    {
        return Ok(existing);
    }
    let buyer_ref = if draft.buyer_ref.trim().is_empty() {
        format!("order:{order_id}")
    } else {
        draft.buyer_ref.clone()
    };
    let principal_id = format!("principal:{buyer_ref}");
    PgKernelStore::upsert_principal_in_conn(
        &mut *tx,
        &KernelPrincipal {
            tenant: tenant.to_string(),
            id: principal_id.clone(),
            party_ref: buyer_ref.clone(),
            display_kind: "customer".into(),
            active: true,
            revision: 1,
        },
    )
    .await
    .map_err(map_kernel_err)?;

    PgKernelStore::publish_model_lock_in_conn(&mut *tx, tenant, model_lock)
        .await
        .map_err(map_kernel_err)?;

    let offer_id = format!("offer:{}", model_lock.id);
    let offer_digest = canonical_sha256(&(&model_lock.digest, 1_i32)).map_err(bad)?;
    PgKernelStore::publish_offer_in_conn(
        &mut *tx,
        &KernelOfferVersion {
            tenant: tenant.to_string(),
            id: offer_id.clone(),
            model_lock_id: model_lock.id.clone(),
            offer_version: 1,
            digest: offer_digest,
            parameters: BTreeMap::new(),
            active: true,
        },
    )
    .await
    .map_err(map_kernel_err)?;

    let currency = {
        let up = draft.currency.trim().to_ascii_uppercase();
        if up.len() == 3 && up.bytes().all(|b| b.is_ascii_uppercase()) {
            up
        } else {
            "EUR".to_string()
        }
    };
    let val_port = ReferenceLinearValuation::new("veyndo.linear.valuation", "1.0.0");
    let quote_id = format!("quote:checkout:{order_id}");
    let mut quote_ctx = BTreeMap::new();
    quote_ctx.insert("modelId".to_string(), model_lock.id.clone());
    quote_ctx.insert("cartId".to_string(), draft.cart_id.clone());
    let item_count: i64 = draft.items.iter().map(|i| i.quantity).sum();
    quote_ctx.insert("itemCount".to_string(), item_count.max(1).to_string());
    let quote = PgKernelStore::create_quote_in_conn(
        &mut *tx,
        tenant,
        &quote_id,
        &offer_id,
        1,
        &principal_id,
        &val_port,
        ValuationInput {
            selection_key: format!("order:{order_id}"),
            unit_minor: draft.total_minor.max(0),
            quantity: 1,
            usage_units: 0,
            tax_bps: 0,
            currency: currency.clone(),
            time_epoch_secs: 0,
            context: quote_ctx,
        },
        300,
    )
    .await
    .map_err(map_kernel_err)?;

    let initial_ledger_tx = build_checkout_initial_ledger(
        &mut *tx,
        tenant,
        order_id,
        &buyer_ref,
        &currency,
        draft.total_minor,
    )
    .await?;

    let mut pinned_providers = BTreeMap::new();
    pinned_providers.insert(
        val_port.port_id().port_id.clone(),
        val_port.port_id().digest.clone(),
    );
    PgKernelStore::commit_agreement_in_conn(
        &mut *tx,
        tenant,
        &quote.id,
        &[],
        vec![principal_id, "merchant".into()],
        pinned_providers,
        initial_ledger_tx,
        Vec::new(),
        &idem_key,
    )
    .await
    .map_err(map_kernel_err)
}

async fn attach_fulfilment_records(
    tx: &mut sqlx::PgConnection,
    tenant: &str,
    order_id: &str,
    holder_id: &str,
    obligations: &[Obligation],
) -> Result<Vec<AttachedRecord>> {
    let mut records = Vec::new();
    for ob in obligations {
        let subject_key = format!(
            "{}:{}:{}",
            ob.subject.source, ob.subject.resource_type, ob.subject.id
        );
        match &ob.fulfilment {
            FulfilmentKind::Entitlement => {
                let ent_id = format!("ent_{}_{}", order_id, ob.line_id);
                let ent = order_store::grant_entitlement(
                    &mut *tx,
                    tenant,
                    &ent_id,
                    order_id,
                    &subject_key,
                    holder_id,
                    true,
                    ob.term.map(|t| t.start_epoch_secs),
                    ob.term.map(|t| t.end_epoch_secs),
                    None,
                )
                .await?;
                records.push(AttachedRecord {
                    kind: "entitlement",
                    id: ent.id,
                });
            }
            FulfilmentKind::CapacityReservation => {
                let term = ob
                    .term
                    .ok_or_else(|| bad("Capacity reservation line requires term window"))?;
                let alloc = if let Some(alloc_id) = ob.subject.id.strip_prefix("alloc:") {
                    cap_store::attach_order(&mut *tx, tenant, alloc_id, order_id).await?
                } else {
                    let cap_id = format!("cap_{}_{}", order_id, ob.line_id);
                    let qty = i32::try_from(ob.quantity).unwrap_or(1);
                    cap_store::reserve_window(
                        &mut *tx,
                        tenant,
                        &cap_id,
                        &ob.subject.id,
                        Some(order_id),
                        term.start_epoch_secs,
                        term.end_epoch_secs,
                        qty,
                    )
                    .await?
                };
                records.push(AttachedRecord {
                    kind: "capacity_allocation",
                    id: alloc.id,
                });
            }
            FulfilmentKind::RentalHandover => {
                let alloc_id = if let Some(id) = ob.subject.id.strip_prefix("alloc:") {
                    Some(
                        cap_store::attach_order(&mut *tx, tenant, id, order_id)
                            .await?
                            .id,
                    )
                } else if let Some(term) = ob.term
                    && cap_store::pool_exists(&mut *tx, tenant, &ob.subject.id).await?
                {
                    let cap_id = format!("cap_{}_{}", order_id, ob.line_id);
                    let qty = i32::try_from(ob.quantity).unwrap_or(1);
                    let alloc = cap_store::reserve_window(
                        &mut *tx,
                        tenant,
                        &cap_id,
                        &ob.subject.id,
                        Some(order_id),
                        term.start_epoch_secs,
                        term.end_epoch_secs,
                        qty,
                    )
                    .await?;
                    Some(alloc.id)
                } else {
                    None
                };
                let rent_id = format!("rent_{}_{}", order_id, ob.line_id);
                let rental = order_store::create_rental(
                    &mut *tx,
                    tenant,
                    &rent_id,
                    order_id,
                    &ob.subject.id,
                    alloc_id.as_deref(),
                    0,
                )
                .await?;
                records.push(AttachedRecord {
                    kind: "rental",
                    id: rental.id,
                });
            }
            FulfilmentKind::Shipment
            | FulfilmentKind::MeteredSettlement
            | FulfilmentKind::Extension { .. } => {}
        }
    }
    Ok(records)
}

/// Bind every checkout DraftSelection into Ring-0 kernel atoms (`ModelLock -> OfferVersion -> Quote -> Agreement + DAG + Ledger`) plus userland fulfilment records.
/// A composed order has one immutable lock. Never let a partial selection,
/// different version or changed commercial term fall through to the DTC path.
async fn checkout_composition(
    tx: &mut sqlx::PgConnection,
    tenant: &str,
    items: &[veyndo_pricing::cart::Item],
    order_id: &str,
) -> Result<Option<KernelModelLock>> {
    use veyndo_pricing::offer::{ChargeKind, CommitmentKind};
    let Some(id) = items
        .iter()
        .filter_map(|i| i.offer.as_ref()?.offer_id.strip_prefix("offer:"))
        .find(|id| id.contains('@'))
    else {
        return Ok(None);
    };
    let lock = PgKernelStore::get_model_lock_in_conn(&mut *tx, tenant, id)
        .await
        .map_err(map_kernel_err)?;
    let params = &lock.definition.parameters;
    if !params.contains_key("composedOf") || items.len() != lock.definition.obligations.len() {
        return Err(conflict(
            "checkout requires one complete published composition",
        ));
    }
    let prices: BTreeMap<String, String> = serde_json::from_value(
        params
            .get("priceProducts")
            .cloned()
            .unwrap_or_else(|| json!({})),
    )
    .map_err(|e| bad(e.to_string()))?;
    let mut seen = BTreeSet::new();
    for item in items {
        let offer = item
            .offer
            .as_ref()
            .ok_or_else(|| conflict("unbound item in composed order"))?;
        if offer.offer_id.strip_prefix("offer:") != Some(id)
            || offer.offer_version != 1
            || offer.subject.tenant != tenant
            || !seen.insert(&offer.line_id)
        {
            return Err(conflict("inconsistent offer identity"));
        }
        let node = lock
            .definition
            .obligations
            .iter()
            .find(|node| node.node_key == offer.line_id)
            .ok_or_else(|| conflict("unknown offer line"))?;
        let line: veyndo_host::profile::CommitmentSpec =
            serde_json::from_value(node.payload.clone()).map_err(|e| bad(e.to_string()))?;
        let expected = match line.commitment.as_str() {
            "deliver" => CommitmentKind::Deliver,
            "grant_access" => CommitmentKind::GrantAccess,
            "reserve_window" => CommitmentKind::ReserveWindow,
            "loan_and_return" => CommitmentKind::LoanAndReturn,
            "meter_usage" => CommitmentKind::ProcessUsage,
            code => CommitmentKind::Custom { code: code.into() },
        };
        let timing_matches =
            |t: &veyndo_pricing::offer::ChargeTiming| json!(t) == json!(line.timing);
        let matches_charge = match &offer.charge {
            ChargeKind::Once => line.charge == "once",
            ChargeKind::Recurring { period, timing } => {
                line.charge == "recurring"
                    && line.period.as_ref() == Some(period)
                    && timing_matches(timing)
            }
            ChargeKind::Metered { timing, .. } => line.charge == "usage" && timing_matches(timing),
            ChargeKind::Milestone { schedule } => {
                line.charge == "milestone" && schedule == "acceptance"
            }
        };
        if let Some(product) = prices.get(&line.line_id) {
            if product != &item.id {
                return Err(conflict("price product changed"));
            }
        } else if line.resource_type != "catalog_product" {
            return Err(conflict("bind a price product before storefront checkout"));
        }
        if expected != offer.commitment
            || !matches_charge
            || (line.requires_slot && offer.term.is_none())
            || (line.resource_type == "catalog_product"
                && (offer.subject.source != "catalog" || offer.subject.id != item.id))
        {
            return Err(conflict("order differs from reviewed offer"));
        }
        if line.resource_type == "capacity_window" {
            let alloc_id = offer
                .subject
                .id
                .strip_prefix("alloc:")
                .ok_or_else(|| conflict("reservation required"))?;
            let alloc = cap_store::attach_order(&mut *tx, tenant, alloc_id, order_id).await?;
            let term = offer.term.ok_or_else(|| conflict("time window required"))?;
            if line.resource_key.as_ref() != Some(&alloc.resource_key)
                || alloc.starts_at != term.start_epoch_secs
                || alloc.ends_at != term.end_epoch_secs
                || i64::from(alloc.quantity) != i64::from(item.quantity)
            {
                return Err(conflict(
                    "reservation differs from reviewed resource or term",
                ));
            }
        }
    }
    Ok(Some(lock))
}

pub(crate) async fn bind_checkout_obligations(
    tx: &mut sqlx::PgConnection,
    tenant: &str,
    draft: &DraftSelection,
    items: &[veyndo_pricing::cart::Item],
    order: &mut Value,
) -> Result<()> {
    let parsed: CheckoutOrderView = veyndo_core::document::view(order);
    let order_id = if !draft.order_id.is_empty() {
        draft.order_id.clone()
    } else {
        parsed.id.clone()
    };
    if order_id.is_empty() {
        return Ok(());
    }
    let model_lock = match checkout_composition(tx, tenant, items, &order_id).await? {
        Some(lock) => lock,
        None => resolve_checkout_model_lock(&mut *tx, tenant, &draft.model_id).await?,
    };
    let kernel_agreement =
        commit_checkout_kernel_agreement(&mut *tx, tenant, draft, &order_id, &model_lock).await?;
    if parsed.obligations.is_empty() {
        return Ok(());
    }
    let holder_id = parsed
        .party_context
        .as_ref()
        .map(|p| p.economic_party.id.clone())
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| order_id.clone());
    let records =
        attach_fulfilment_records(&mut *tx, tenant, &order_id, &holder_id, &parsed.obligations)
            .await?;
    let agreement_id = format!("agr_{order_id}");
    let obligations_val =
        serde_json::to_value(&parsed.obligations).map_err(|e| bad(e.to_string()))?;
    order_store::bind_agreement(
        &mut *tx,
        tenant,
        &agreement_id,
        &model_lock.model_id,
        &model_lock.version,
        &model_lock.digest,
        &json!({"catalog": "1"}),
        &obligations_val,
        parsed.obligations.len() as i64,
    )
    .await?;
    veyndo_core::document::merge(
        order,
        ModularAttachment {
            modular_commerce: ModularDetails {
                agreement_id,
                kernel_agreement_id: kernel_agreement.id,
                agreement_digest: kernel_agreement.agreement_digest,
                model_id: model_lock.model_id,
                records,
            },
        },
    )?;
    Ok(())
}

/// Native MCP and SDK operations exposed by modular commerce primitives.
pub(crate) const CAPABILITIES: &[(&str, &str)] = &[
    (
        "commerce.models.compile",
        "Compile versioned business-model definitions, reject dependency cycles, and persist them in PostgreSQL",
    ),
    (
        "commerce.agreements.bind",
        "Bind an immutable version-pinned commercial agreement in PostgreSQL",
    ),
    (
        "commerce.agreements.settle",
        "Settle one obligation on an open version-pinned commercial agreement using optimistic CAS",
    ),
    (
        "commerce.capacity.pool.save",
        "Create or update a divisible resource capacity pool in PostgreSQL",
    ),
    (
        "commerce.capacity.reserve",
        "Atomically reserve a non-overlapping time window capacity allocation with row locking",
    ),
    (
        "commerce.capacity.release",
        "Release a previously reserved capacity allocation idempotently",
    ),
    (
        "commerce.entitlements.grant",
        "Grant a time- or quota-bounded digital entitlement bound to an order and holder",
    ),
    (
        "commerce.entitlements.transition",
        "Transition an entitlement state (activate, redeem, renew, suspend, revoke) with optimistic CAS",
    ),
    (
        "commerce.rentals.create",
        "Create a rental handover record linked to an optional capacity allocation and deposit",
    ),
    (
        "commerce.rentals.transition",
        "Advance a rental handover (handover, record_damage, return_clean, close) and release capacity",
    ),
    (
        "commerce.metering.record",
        "Ingest an idempotent metered usage event with deduplication on externalEventId",
    ),
    (
        "commerce.metering.rate",
        "Rate unrated metered events in a period idempotently using a declared UsageTariff",
    ),
    (
        "commerce.splits.record",
        "Record a multi-party settlement split ledger entry in PostgreSQL",
    ),
    (
        "commerce.splits.release",
        "Release a party payout after verifying KYC/verification gating",
    ),
    (
        "commerce.splits.refund",
        "Record a proportional or party-targeted refund split against an order ledger",
    ),
    (
        "commerce.reconcile",
        "Reconcile an order's PostgreSQL rentals, entitlements and open payment balance into a settlement plan",
    ),
    (
        "commerce.tasks.plan",
        "Compile live UI/agent TaskSpecs from a business-model profile and target surface channel",
    ),
    (
        "commerce.tools.discover",
        "Discover goal-relevant permitted native commerce operations without loading all schemas",
    ),
    (
        "commerce.eis.inspect_project_lock",
        "Read-only EIS verb: inspect active ProjectLock capabilities, ports and ModelLocks",
    ),
    (
        "commerce.eis.discover_offers",
        "Read-only EIS verb: discover published OfferVersions and typed parameter schemas",
    ),
    (
        "commerce.eis.inspect_action_space",
        "Read-only EIS verb: compute deterministic next permitted actions and MCP tools",
    ),
    (
        "commerce.eis.read_ledger_statement",
        "Read-only EIS verb: read unit-exact conserved double-entry Ledger balances and postings",
    ),
    (
        "commerce.eis.reserve_allocation",
        "Mutating EIS verb: idempotently hold scarce pool capacity or time windows with logical TTL",
    ),
    (
        "commerce.eis.request_quote",
        "Mutating EIS verb: evaluate authoritative pricing via pinned Rust or Wasm ValuationPort",
    ),
    (
        "commerce.eis.commit_agreement",
        "Mutating EIS verb: atomically convert Quote into Agreement, Obligation DAG and Ledger",
    ),
    (
        "commerce.eis.propose_amendment",
        "Mutating EIS verb: propose a versioned DAG or ledger amendment against an Agreement",
    ),
    (
        "commerce.eis.accept_amendment",
        "Mutating EIS verb: atomically accept an amendment and extend the Obligation DAG",
    ),
    (
        "commerce.eis.submit_attestation",
        "Mutating EIS verb: record immutable fulfillment attestation and emit OutboxEffect",
    ),
    (
        "commerce.eis.record_meter_reading",
        "Mutating EIS verb: deduplicate and store an immutable usage meter reading",
    ),
    (
        "commerce.eis.close_billing_period",
        "Mutating EIS verb: close a billing period once via pinned ValuationPort into Ledger",
    ),
    (
        "commerce.eis.approve_mandate_action",
        "Mutating EIS verb: record explicit mandate approval digest for threshold-gated actions",
    ),
    (
        "commerce.eis.reconcile_effect",
        "Mutating EIS verb: reconcile an Unknown or AwaitingReconciliation OutboxEffect",
    ),
];

/// Required merchant permission scope for each modular commerce native operation.
pub(crate) fn permission(name: &str) -> Option<&'static str> {
    Some(match name {
        "commerce.models.compile" | "commerce.capacity.pool.save" => "settings.write",
        "commerce.agreements.bind"
        | "commerce.agreements.settle"
        | "commerce.capacity.reserve"
        | "commerce.capacity.release"
        | "commerce.entitlements.grant"
        | "commerce.entitlements.transition"
        | "commerce.rentals.create"
        | "commerce.rentals.transition"
        | "commerce.metering.record"
        | "commerce.metering.rate" => "orders.write",
        "commerce.splits.record" | "commerce.splits.release" | "commerce.splits.refund" => {
            "payments.manage"
        }
        "commerce.reconcile" => "orders.read",
        "commerce.tasks.plan" => "settings.read",
        "commerce.tools.discover" => "apps.read",
        other if other.starts_with("commerce.eis.") => {
            let verb = normalize_eis_verb_name(other)?;
            eis_verb_permission(verb)
        }
        _ => return None,
    })
}

fn schema_core(name: &str) -> Option<Value> {
    Some(match name {
        "commerce.models.compile" => json!({
            "type": "object",
            "properties": {
                "rootId": {"type": "string", "minLength": 1},
                "versionReq": {"type": "string"},
                "composeProfiles":{"type":"array","maxItems":64,"items":{"type":"object","properties":{"id":{"type":"string"},"version":{"type":"string"},"products":{"type":"object","additionalProperties":{"type":"string"}},"resources":{"type":"array","items":{"type":"object","properties":{"lineId":{"type":"string"},"resourceKey":{"type":"string"}},"required":["lineId","resourceKey"]}}},"required":["id","version"]}},
                "previewOnly":{"type":"boolean","description":"Preview a composition and its four generated task plans without publishing."},
                "reviewedDigest":{"type":"string","description":"Bind publication to the reviewed preview."},
                "definitions": {"type": "array", "items": {"type": "object"}}
            },
            "required": ["rootId", "definitions"]
        }),
        "commerce.agreements.bind" => json!({
            "type": "object",
            "properties": {
                "agreementId": {"type": "string"},
                "modelId": {"type": "string", "minLength": 1},
                "modelVersion": {"type": "string", "minLength": 1},
                "compiledDigest": {"type": "string", "minLength": 1},
                "openObligations": {"type": "integer", "minimum": 0}
            },
            "required": ["modelId", "modelVersion", "compiledDigest", "openObligations"]
        }),
        "commerce.agreements.settle" => json!({
            "type": "object",
            "properties": {
                "agreementId": {"type": "string", "minLength": 1},
                "revision": {"type": "integer", "minimum": 1}
            },
            "required": ["agreementId", "revision"]
        }),
        "commerce.capacity.pool.save" => json!({
            "type": "object",
            "properties": {
                "resourceKey": {"type": "string", "minLength": 1},
                "totalCapacity": {"type": "integer", "minimum": 1},
                "unit": {"type": "string"}
            },
            "required": ["resourceKey", "totalCapacity"]
        }),
        "commerce.capacity.reserve" => json!({
            "type": "object",
            "properties": {
                "id": {"type": "string"},
                "resourceKey": {"type": "string", "minLength": 1},
                "orderId": {"type": "string"},
                "startsAt": {"type": "integer"},
                "endsAt": {"type": "integer"},
                "quantity": {"type": "integer", "minimum": 1}
            },
            "required": ["resourceKey", "startsAt", "endsAt", "quantity"]
        }),
        "commerce.capacity.release" => json!({
            "type": "object",
            "properties": {"id": {"type": "string", "minLength": 1}},
            "required": ["id"]
        }),
        "commerce.entitlements.grant" => json!({
            "type": "object",
            "properties": {
                "orderId": {"type": "string", "minLength": 1},
                "subjectId": {"type": "string", "minLength": 1},
                "holderId": {"type": "string", "minLength": 1},
                "paid": {"type": "boolean"},
                "maxUses": {"type": "integer", "minimum": 1}
            },
            "required": ["orderId", "subjectId", "holderId", "paid"]
        }),
        "commerce.entitlements.transition" | "commerce.rentals.transition" => json!({
            "type": "object",
            "properties": {
                "id": {"type": "string", "minLength": 1},
                "action": {"type": "string", "minLength": 1},
                "revision": {"type": "integer", "minimum": 1}
            },
            "required": ["id", "action", "revision"]
        }),
        "commerce.rentals.create" => json!({
            "type": "object",
            "properties": {
                "orderId": {"type": "string", "minLength": 1},
                "resourceKey": {"type": "string", "minLength": 1},
                "allocationId": {"type": "string"},
                "depositMinor": {"type": "integer", "minimum": 0}
            },
            "required": ["orderId", "resourceKey", "depositMinor"]
        }),
        _ => return None,
    })
}

/// JSON Schema input contract for modular commerce native operations.
pub(crate) fn schema(name: &str) -> Option<Value> {
    permission(name)?;
    if let Some(s) = schema_core(name) {
        return Some(s);
    }
    Some(match name {
        "commerce.metering.record" => json!({
            "type": "object",
            "properties": {
                "subscriptionId": {"type": "string", "minLength": 1},
                "externalEventId": {"type": "string", "minLength": 1},
                "source": {"type": "string", "minLength": 1},
                "meterUnit": {"type": "string", "minLength": 1},
                "quantity": {"type": "integer", "minimum": 0},
                "periodKey": {"type": "string", "minLength": 1}
            },
            "required": ["subscriptionId", "externalEventId", "source", "meterUnit", "quantity", "periodKey"]
        }),
        "commerce.metering.rate" => json!({
            "type": "object",
            "properties": {
                "subscriptionId": {"type": "string", "minLength": 1},
                "periodKey": {"type": "string", "minLength": 1},
                "tariffVersion": {"type": "string", "minLength": 1},
                "currency": {"type": "string", "minLength": 1},
                "meterUnit": {"type": "string", "minLength": 1},
                "tariff": {"type": "object"}
            },
            "required": ["subscriptionId", "periodKey", "tariffVersion", "currency", "meterUnit", "tariff"]
        }),
        "commerce.splits.record" => json!({
            "type": "object",
            "properties": {
                "orderId": {"type": "string", "minLength": 1},
                "split": {"type": "object"}
            },
            "required": ["orderId", "split"]
        }),
        "commerce.splits.release" => json!({
            "type": "object",
            "properties": {
                "orderId": {"type": "string", "minLength": 1},
                "partyId": {"type": "string", "minLength": 1},
                "revision": {"type": "integer", "minimum": 1}
            },
            "required": ["orderId", "partyId", "revision"]
        }),
        "commerce.splits.refund" => json!({
            "type": "object",
            "properties": {
                "orderId": {"type": "string", "minLength": 1},
                "refundMinor": {"type": "integer", "minimum": 0},
                "revision": {"type": "integer", "minimum": 1}
            },
            "required": ["orderId", "refundMinor", "revision"]
        }),
        "commerce.reconcile" => json!({
            "type": "object",
            "properties": {
                "orderId": {"type": "string", "minLength": 1},
                "openBalanceMinor": {"type": "integer"}
            },
            "required": ["orderId"]
        }),
        "commerce.tasks.plan" => json!({
            "type": "object",
            "properties": {
                "profileId": {"type": "string", "minLength": 1},
                "channel": {"type": "string", "enum": ["agent", "storefront", "admin", "embed"]}
            },
            "required": ["profileId", "channel"]
        }),
        "commerce.tools.discover" => json!({
            "type": "object",
            "properties": {
                "q": {"type": "string"}
            },
            "additionalProperties": false
        }),
        other if other.starts_with("commerce.eis.") => {
            let verb = normalize_eis_verb_name(other)?;
            all_eis_verbs()
                .into_iter()
                .find(|d| d.verb == verb)?
                .input_schema
        }
        _ => return None,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TaskPlanReq {
    profile_id: String,
    channel: String,
}

/// Dispatch native MCP/SDK invocations to the same PostgreSQL stores as HTTP routes.
pub(crate) async fn invoke_capability(
    a: &App,
    h: &RequestContext,
    name: &str,
    v: &Value,
) -> Result<Value> {
    let t = merchant(a, h)?;
    match name {
        "commerce.models.compile" => {
            exec_compile_models(
                a,
                &t,
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?,
            )
            .await
        }
        "commerce.agreements.bind" => {
            exec_bind_agreement(
                a,
                &t,
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?,
            )
            .await
        }
        "commerce.agreements.settle" => {
            exec_settle_agreement(
                a,
                &t,
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?,
            )
            .await
        }
        "commerce.capacity.pool.save" => {
            exec_upsert_pool(
                a,
                &t,
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?,
            )
            .await
        }
        "commerce.capacity.reserve" => {
            exec_reserve_capacity(
                a,
                &t,
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?,
            )
            .await
        }
        "commerce.capacity.release" => {
            exec_release_capacity(
                a,
                &t,
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?,
            )
            .await
        }
        "commerce.entitlements.grant" => {
            exec_grant_entitlement(
                a,
                &t,
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?,
            )
            .await
        }
        "commerce.entitlements.transition" => {
            exec_transition_entitlement(
                a,
                &t,
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?,
            )
            .await
        }
        "commerce.rentals.create" => {
            exec_create_rental(
                a,
                &t,
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?,
            )
            .await
        }
        "commerce.rentals.transition" => {
            exec_transition_rental(
                a,
                &t,
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?,
            )
            .await
        }
        "commerce.metering.record" => {
            exec_record_metering(
                a,
                &t,
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?,
            )
            .await
        }
        "commerce.metering.rate" => {
            exec_rate_metering(
                a,
                &t,
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?,
            )
            .await
        }
        "commerce.splits.record" => {
            exec_record_split(
                a,
                &t,
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?,
            )
            .await
        }
        "commerce.splits.release" => {
            exec_release_payout(
                a,
                &t,
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?,
            )
            .await
        }
        "commerce.splits.refund" => {
            exec_refund_split(
                a,
                &t,
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?,
            )
            .await
        }
        "commerce.reconcile" => {
            exec_reconcile_order(
                a,
                &t,
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?,
            )
            .await
        }
        "commerce.tasks.plan" => {
            let req: TaskPlanReq =
                serde_json::from_value(v.clone()).map_err(|e| bad(e.to_string()))?;
            let profile = resolve_profile_for_tenant(&a.core.db, &t, &req.profile_id).await?;
            let ch = parse_channel(&req.channel)?;
            let plan = compile_surface_plan(&profile, ch, &[]).map_err(bad)?;
            serde_json::to_value(plan).map_err(|e| bad(e.to_string()))
        }
        "commerce.tools.discover" => {
            let q: DiscoverQuery = veyndo_core::document::view(v);
            Ok(exec_discover_tools(a, h, q.q.as_deref()))
        }
        other if other.starts_with("commerce.eis.") => invoke_eis_mcp(a, h, other, v).await,
        _ => Err(bad("Unknown modular commerce capability")),
    }
}

fn core_router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/models/compile",
            &[("POST", "settings.write")],
            post(compile_models),
        )
        .secure_route(
            "/api/merchant/commerce/agreements",
            &[("POST", "orders.write")],
            post(bind_agreement),
        )
        .secure_route(
            "/api/merchant/commerce/agreements/{id}",
            &[("GET", "orders.read")],
            get(get_agreement),
        )
        .secure_route(
            "/api/merchant/commerce/orders/{id}/projection",
            &[("GET", "orders.read")],
            get(order_kernel_projection),
        )
        .secure_route(
            "/api/merchant/orders/{id}/projection",
            &[("GET", "orders.read")],
            get(order_kernel_projection),
        )
        .secure_route(
            "/api/merchant/commerce/agreements/settle",
            &[("POST", "orders.write")],
            post(settle_agreement),
        )
        .secure_route(
            "/api/merchant/commerce/agreements/retire-check",
            &[("POST", "settings.read")],
            post(retire_check),
        )
        .secure_route(
            "/api/merchant/commerce/capacity/pools",
            &[("POST", "settings.write")],
            post(upsert_pool),
        )
        .secure_route(
            "/api/merchant/commerce/capacity/reserve",
            &[("POST", "orders.write")],
            post(reserve_capacity),
        )
        .secure_route(
            "/api/merchant/commerce/capacity/release",
            &[("POST", "orders.write")],
            post(release_capacity),
        )
        .secure_route(
            "/api/merchant/commerce/capacity/{resourceKey}",
            &[("GET", "orders.read")],
            get(list_capacity),
        )
        .secure_route(
            "/api/merchant/commerce/entitlements",
            &[("POST", "orders.write")],
            post(grant_entitlement),
        )
        .secure_route(
            "/api/merchant/commerce/entitlements/transition",
            &[("POST", "orders.write")],
            post(transition_entitlement),
        )
        .secure_route(
            "/api/merchant/commerce/entitlements/cycle",
            &[("POST", "orders.write")],
            post(drive_entitlement_from_cycle),
        )
        .route(
            "/store-api/commerce/entitlements/{holder}",
            get(list_holder_entitlements),
        )
        .secure_route(
            "/api/merchant/commerce/rentals",
            &[("POST", "orders.write")],
            post(create_rental),
        )
        .secure_route(
            "/api/merchant/commerce/rentals/transition",
            &[("POST", "orders.write")],
            post(transition_rental),
        )
        .secure_route(
            "/api/merchant/commerce/metering/record",
            &[("POST", "orders.write")],
            post(record_metering),
        )
        .secure_route(
            "/api/merchant/commerce/metering/rate",
            &[("POST", "orders.write")],
            post(rate_metering),
        )
        .secure_route(
            "/api/merchant/commerce/splits",
            &[("POST", "payments.manage")],
            post(record_split),
        )
        .secure_route(
            "/api/merchant/commerce/splits/release",
            &[("POST", "payments.manage")],
            post(release_payout),
        )
        .secure_route(
            "/api/merchant/commerce/splits/refund",
            &[("POST", "payments.manage")],
            post(refund_split),
        )
        .secure_route(
            "/api/merchant/commerce/reconcile",
            &[("POST", "orders.read")],
            post(reconcile_order),
        )
}

fn surface_and_eis_router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/tasks/{profile}/{channel}",
            &[("GET", "settings.read")],
            get(plan_tasks_http),
        )
        .route(
            "/store-api/commerce/tasks/{profile}",
            get(storefront_tasks_http),
        )
        .route("/store-api/commerce/models", get(storefront_models_http))
        .route(
            "/store-api/commerce/capacity/{resourceKey}",
            get(storefront_capacity_http),
        )
        .route(
            "/store-api/commerce/capacity/reserve",
            post(storefront_reserve_capacity_http),
        )
        .secure_route(
            "/api/merchant/commerce/tools/discover",
            &[("GET", "apps.read")],
            get(discover_tools_http),
        )
        .secure_route(
            "/api/merchant/commerce/design/plan",
            &[("POST", "settings.read")],
            post(design_plan_http),
        )
        .secure_route(
            "/api/merchant/commerce/design/publish",
            &[("POST", "channels.manage")],
            post(design_publish_http),
        )
        .secure_route(
            "/api/merchant/commerce/handover/export",
            &[("POST", "settings.read")],
            post(handover_export_http),
        )
        .secure_route(
            "/api/merchant/commerce/handover/import",
            &[("POST", "settings.write")],
            post(handover_import_http),
        )
        .secure_route(
            "/api/merchant/commerce/release/status",
            &[("GET", "settings.read")],
            get(release_status_http),
        )
        .secure_route(
            "/api/merchant/commerce/release/verify",
            &[("POST", "settings.read")],
            post(release_verify_http),
        )
        .secure_route(
            "/api/merchant/commerce/overview",
            &[("GET", "read")],
            get(commerce_overview_http),
        )
        .secure_route(
            "/api/merchant/commerce/models/active",
            &[("GET", "read")],
            get(active_models_http),
        )
        .secure_route(
            "/api/merchant/commerce/eis/verbs",
            &[("GET", "settings.read")],
            get(eis_verbs_http),
        )
        .secure_route(
            "/api/merchant/commerce/eis/action-space",
            &[("GET", "orders.read")],
            get(eis_action_space_http),
        )
        .secure_route(
            "/api/merchant/commerce/eis/query",
            &[("POST", "orders.read")],
            post(eis_query_http),
        )
        .secure_route(
            "/api/merchant/commerce/eis/execute",
            &[("POST", "orders.write")],
            post(eis_execute_http),
        )
        .secure_route(
            "/api/merchant/commerce/eis/verbs/{verb}",
            &[("POST", "orders.write")],
            post(eis_execute_verb_path_http),
        )
        .secure_route(
            "/api/merchant/commerce/eis/evaluators",
            &[("GET", "settings.read"), ("POST", "settings.write")],
            get(eis_list_evaluators_http).post(eis_register_evaluator_http),
        )
        .secure_route(
            "/api/merchant/commerce/eis/setup",
            &[("POST", "settings.write")],
            post(eis_setup_http),
        )
        .route(
            "/store-api/commerce/eis/action-space",
            get(storefront_eis_action_space_http),
        )
        .route(
            "/store-api/commerce/eis/execute",
            post(storefront_eis_execute_http),
        )
}

/// Mount all modular commerce routes with explicit RBAC guards.
pub(crate) fn router() -> Router<App> {
    core_router()
        .merge(surface_and_eis_router())
        .merge(crate::modular_commerce_v4::router())
        .merge(crate::glass_ops::router())
}

#[cfg(test)]
mod strangler_tests {
    use super::{
        DEFAULT_USERLAND_BLUEPRINT, SurfaceChannel, SurfacePlan, compile_surface_plan,
        compile_userland_blueprint_lock, load_builtin_profile, merge_contract_and_profile_plans,
    };

    #[test]
    fn dtc_retail_profile_and_blueprint_compile_via_algebra_compiler() {
        let profile = load_builtin_profile("dtc-retail").expect("dtc-retail userland profile");
        assert_eq!(profile.id, "dtc-retail");
        let lock = compile_userland_blueprint_lock(DEFAULT_USERLAND_BLUEPRINT)
            .expect("compile profiles/dtc-retail/blueprint.json");
        assert_eq!(lock.id, "dtc-retail@1.0.0");
        assert_eq!(lock.definition.obligations.len(), 5);
        assert_eq!(lock.definition.edges.len(), 4);
    }

    #[test]
    fn agreement_parity_reports_authority_and_detects_divergence() {
        use super::agreement_parity_response;
        use serde_json::json;
        use std::collections::BTreeMap;
        use veyndo_kernel::binding::Agreement;
        use veyndo_kernel::store::AgreementProjection;
        use veyndo_orders::store::commerce_models::StoredAgreement;

        let legacy = StoredAgreement {
            agreement_id: "agr_1".into(),
            model_id: "dtc-retail".into(),
            model_version: "1.0.0".into(),
            compiled_digest: "abc123".into(),
            providers: json!({}),
            obligations: json!([]),
            open_obligations: 1,
            status: "active".into(),
            revision: 1,
        };
        let proj = |lock_id: &str, digest: &str, state: &str| AgreementProjection {
            agreement: Agreement {
                tenant: "t1".into(),
                id: "agr_1".into(),
                quote_id: "q1".into(),
                offer_id: "o1".into(),
                offer_version: 1,
                offer_digest: "od".into(),
                model_lock_id: lock_id.into(),
                model_lock_digest: digest.into(),
                quote_digest: "qd".into(),
                pinned_provider_digests: BTreeMap::new(),
                agreement_digest: "ad".into(),
                parties: vec!["p1".into()],
                state: state.into(),
                idempotency_key: "ik".into(),
                revision: 1,
            },
            obligations: vec![],
            edges: vec![],
            ledger_accounts: vec![],
            outbox_effects: vec![],
        };

        let legacy_only = agreement_parity_response(Some(legacy.clone()), None).unwrap();
        assert_eq!(legacy_only["authority"], "legacy_unmigrated");

        let kernel_only =
            agreement_parity_response(None, Some(proj("dtc-retail@1.0.0", "abc123", "active")))
                .unwrap();
        assert_eq!(kernel_only["authority"], "kernel");

        let matched = agreement_parity_response(
            Some(legacy.clone()),
            Some(proj("dtc-retail@1.0.0", "abc123", "ACTIVE")),
        )
        .unwrap();
        assert_eq!(matched["authority"], "kernel");
        assert_eq!(matched["legacyMirror"], "projected");
        assert_eq!(matched["parity"]["matches"], true);

        let drifted = agreement_parity_response(
            Some(legacy),
            Some(proj("rental@2.0.0", "zzz999", "settled")),
        )
        .unwrap();
        assert_eq!(drifted["authority"], "dual_drift");
        assert_eq!(drifted["legacyMirror"], "drifted");
        assert_eq!(drifted["parity"]["matches"], false);
        assert_eq!(drifted["parity"]["mismatches"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn build_agreement_model_lock_preserves_version_and_obligations() {
        use super::build_agreement_model_lock;
        use serde_json::json;

        let lock_v1 = build_agreement_model_lock(
            "messdienst-bundle",
            "1.0.0",
            "digest-v1",
            &json!(["ob-deliver"]),
            2,
        )
        .unwrap();
        let lock_v2 =
            build_agreement_model_lock("messdienst-bundle", "2.0.0", "digest-v2", &json!([]), 1)
                .unwrap();
        assert_ne!(lock_v1.id, lock_v2.id);
        assert_eq!(lock_v1.id, "messdienst-bundle@1.0.0");
        assert_eq!(lock_v1.definition.obligations.len(), 2);
        assert_eq!(lock_v1.definition.obligations[0].node_key, "ob-deliver");
        assert_eq!(lock_v2.definition.obligations[0].node_key, "ob-1");
        assert!(build_agreement_model_lock("m", "1.0.0", "", &json!([]), 1).is_err());
    }

    #[test]
    fn rental_and_combined_profiles_declare_loan_and_return_parameter() {
        for id in ["rental", "combined-messdienst"] {
            let p = load_builtin_profile(id).expect("builtin profile");
            assert_eq!(
                p.parameters.get("fulfilmentMode").and_then(|v| v.as_str()),
                Some("loan_and_return"),
                "{id} must declare fulfilmentMode declaratively"
            );
        }
    }

    #[test]
    fn inv3_contract_specs_override_heuristic_tasks_on_matching_id() {
        let profile = load_builtin_profile("physical-goods").unwrap();
        let base = compile_surface_plan(&profile, SurfaceChannel::Storefront, &[]).unwrap();
        let (unchanged, mode_none, count_none) = merge_contract_and_profile_plans(
            base.clone(),
            SurfacePlan {
                profile_id: base.profile_id.clone(),
                profile_version: base.profile_version.clone(),
                channel: base.channel,
                tasks: vec![],
                missing_bindings: vec![],
            },
        );
        assert_eq!(mode_none, "profile_heuristic");
        assert_eq!(count_none, 0);
        assert_eq!(unchanged.tasks.len(), base.tasks.len());

        let mut override_task = base.tasks[0].clone();
        override_task.pattern = "comparison_table".into();
        let (merged, mode_contracts, count_contracts) = merge_contract_and_profile_plans(
            base.clone(),
            SurfacePlan {
                profile_id: base.profile_id.clone(),
                profile_version: base.profile_version.clone(),
                channel: base.channel,
                tasks: vec![override_task.clone()],
                missing_bindings: vec![],
            },
        );
        assert_eq!(mode_contracts, "contracts_plus_profile");
        assert_eq!(count_contracts, 1);
        assert_eq!(merged.tasks[0].pattern, "comparison_table");
        assert_eq!(merged.tasks.len(), base.tasks.len());
    }

    #[test]
    fn filter_relevant_app_contracts_excludes_unrelated_apps_and_honors_bound_apps() {
        use super::filter_relevant_app_contracts;
        use crate::apps::capability_contract_bridge::manifest_to_capability_report_with_state;
        use serde_json::json;
        use veyndo_app_model::manifest::Manifest;

        let erp: Manifest =
            serde_json::from_str(include_str!("../extensions/apps/erp-handoff/manifest.json"))
                .unwrap();
        let marketing: Manifest = serde_json::from_str(include_str!(
            "../extensions/apps/order-alerts/manifest.json"
        ))
        .unwrap();
        let mut all = manifest_to_capability_report_with_state(&erp, true).contracts;
        all.extend(manifest_to_capability_report_with_state(&marketing, true).contracts);
        assert_eq!(all.len(), 6);

        let rental = load_builtin_profile("rental").unwrap();
        assert!(filter_relevant_app_contracts(&rental, all.clone()).is_empty());

        let mut bound_rental = rental;
        bound_rental
            .parameters
            .insert("boundApps".into(), json!(["erp_handoff"]));
        let matched = filter_relevant_app_contracts(&bound_rental, all);
        assert_eq!(matched.len(), 5);
        assert!(matched.iter().all(|c| c.provider_id == "erp_handoff"));
    }

    #[test]
    fn custom_model_summary_exposes_real_capabilities_commitments_and_offer_plan() {
        use super::custom_model_summary_json;
        use serde_json::json;
        use veyndo_orders::store::commerce_models::StoredModelDefinition;

        let stored = vec![StoredModelDefinition {
            model_id: "fleet-lease".into(),
            version: "1.0.0".into(),
            compiled_digest: "deadbeef".into(),
            definition: json!({
                "id": "fleet-lease",
                "version": "1.0.0",
                "parameters": {},
                "values": {
                    "boundApps": ["erp_handoff"],
                    "commitments": [{
                        "lineId": "lease-term",
                        "commitment": "loan_and_return",
                        "charge": "recurring",
                        "period": "month",
                        "timing": "advance",
                        "resourceType": "capacity_window",
                        "requiresSlot": true
                    }]
                },
                "entries": [{
                    "kind": "capability",
                    "entryId": "cap-inv",
                    "capability": "inventory.reservations",
                    "version": "^1.0.0"
                }],
                "exports": []
            }),
        }];
        let summary = custom_model_summary_json(&stored, &stored[0]);
        assert_eq!(summary["capabilities"], json!(["inventory.reservations"]));
        assert_eq!(summary["parameters"]["boundApps"], json!(["erp_handoff"]));
        assert_eq!(summary["offerPlan"]["authority"], "declared_model");
        assert_eq!(summary["offerPlan"]["requiresCatalogProduct"], false);
        assert_eq!(
            summary["offerPlan"]["lines"][0]["commitment"],
            "loan_and_return"
        );
        assert_eq!(summary["offerPlan"]["lines"][0]["period"], "month");
    }

    #[test]
    fn m3_live_resolver_orders_dependencies_and_surfaces_conflicts() {
        use super::resolve_contracts_with_m3;
        use crate::apps::capability_contract_bridge::manifest_to_capability_report_with_state;
        use veyndo_app_model::manifest::Manifest;
        use veyndo_host::capability_contract::CapabilityDependency;

        let erp: Manifest =
            serde_json::from_str(include_str!("../extensions/apps/erp-handoff/manifest.json"))
                .unwrap();
        let mut contracts = manifest_to_capability_report_with_state(&erp, true).contracts;
        let dep_id = contracts[0].id.clone();
        contracts[1].dependencies.push(CapabilityDependency {
            capability_id: dep_id.clone(),
            version_req: "^0.2.0".into(),
            optional: false,
        });
        let dependent_id = contracts[1].id.clone();
        let profile = load_builtin_profile("physical-goods").unwrap();
        let ok =
            resolve_contracts_with_m3(&profile, SurfaceChannel::Admin, contracts.clone()).unwrap();
        assert_eq!(
            ok.resolution_mode, "m3_contracts_plus_profile",
            "unexpected conflicts: {:?}",
            ok.m3_conflicts
        );
        assert!(ok.m3_plan_digest.is_some());
        assert!(ok.m3_conflicts.is_empty());
        let pos_dep = ok
            .m3_resolved_order
            .iter()
            .position(|id| id == &dep_id)
            .unwrap();
        let pos_parent = ok
            .m3_resolved_order
            .iter()
            .position(|id| id == &dependent_id)
            .unwrap();
        assert!(pos_dep < pos_parent);

        let mut bad_semver = contracts.clone();
        bad_semver[1].dependencies[0].version_req = "^1.0.0".into();
        let ver_conflict =
            resolve_contracts_with_m3(&profile, SurfaceChannel::Admin, bad_semver).unwrap();
        assert_eq!(ver_conflict.resolution_mode, "m3_conflict_fallback");
        assert!(
            ver_conflict
                .m3_conflicts
                .iter()
                .any(|c| c.code == "version_conflict")
        );

        contracts[1].dependencies.push(CapabilityDependency {
            capability_id: "missing.capability".into(),
            version_req: "^1.0.0".into(),
            optional: false,
        });
        let conflict =
            resolve_contracts_with_m3(&profile, SurfaceChannel::Admin, contracts).unwrap();
        assert_eq!(conflict.resolution_mode, "m3_conflict_fallback");
        assert!(conflict.m3_plan_digest.is_none());
        assert!(
            conflict
                .m3_conflicts
                .iter()
                .any(|c| c.code == "missing_capability")
        );
    }

    #[test]
    fn split_payout_and_refund_ledger_transactions_strictly_conserve_value() {
        use super::{build_payout_ledger_tx, build_refund_split_ledger_tx, build_split_ledger_tx};
        use veyndo_payments::domain::payouts::{BeneficiaryShare, SettlementSplit};

        let split = SettlementSplit {
            currency: "EUR".into(),
            currency_scale: 2,
            gross_minor: 1000,
            shares: vec![
                BeneficiaryShare {
                    party_id: "merchant".into(),
                    role: "seller".into(),
                    obligation_id: "ob-deliver".into(),
                    share_minor: 850,
                    provider_verified: true,
                },
                BeneficiaryShare {
                    party_id: "platform".into(),
                    role: "marketplace".into(),
                    obligation_id: "ob-fee".into(),
                    share_minor: 150,
                    provider_verified: true,
                },
            ],
        };
        let (accts, tx) = build_split_ledger_tx("shop-a", "agr-1", "ord-1", &split)
            .unwrap()
            .expect("non-zero split tx");
        assert_eq!(accts.len(), 3);
        tx.verify_conservation().expect("split conserved");

        let (p_accts, p_tx) =
            build_payout_ledger_tx("shop-a", "agr-1", "ord-1", "EUR", "merchant", 850, 1)
                .unwrap()
                .expect("non-zero payout tx");
        assert_eq!(p_accts.len(), 2);
        p_tx.verify_conservation().expect("payout conserved");

        let parts = vec![("merchant".to_string(), 425), ("platform".to_string(), 75)];
        let (r_accts, r_tx) =
            build_refund_split_ledger_tx("shop-a", "agr-1", "ord-1", "EUR", 2, &parts)
                .unwrap()
                .expect("non-zero refund tx");
        assert_eq!(r_accts.len(), 3);
        assert_eq!(
            r_tx.reversals_tx_id.as_deref(),
            Some("ltx:split:agr-1:ord-1")
        );
        r_tx.verify_conservation().expect("refund conserved");

        let mut unbalanced = split;
        unbalanced.shares[0].share_minor = 800;
        assert!(build_split_ledger_tx("shop-a", "agr-1", "ord-1", &unbalanced).is_err());
        assert!(
            build_payout_ledger_tx("shop-a", "agr-1", "ord-1", "EUR", "merchant", 0, 1)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn strict_kernel_only_gate_refuses_legacy_fallback_with_conflict() {
        use super::{enforce_kernel_authority, strict_kernel_only_enabled_from};
        assert!(strict_kernel_only_enabled_from(Some("1")));
        assert!(strict_kernel_only_enabled_from(Some("true")));
        assert!(strict_kernel_only_enabled_from(Some("TRUE")));
        assert!(!strict_kernel_only_enabled_from(Some("0")));
        assert!(!strict_kernel_only_enabled_from(None));
        assert!(enforce_kernel_authority(false, "record_split", false).is_ok());
        assert!(enforce_kernel_authority(true, "record_split", true).is_ok());
        let err = enforce_kernel_authority(false, "record_split", true)
            .expect_err("strict mode must reject missing kernel authority");
        assert_eq!(err.0, axum::http::StatusCode::CONFLICT);
    }
    #[test]
    fn composed_profiles_roundtrip_all_subsets() {
        use super::*;
        let models = builtin_catalog().unwrap();
        assert_eq!(models.len(), 13);
        for mask in 1..(1usize << models.len()) {
            let mut selected: Vec<_> = models
                .iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, m)| m.clone())
                .collect();
            let def = compose_definition("portfolio", "1.0.0", selected.clone())
                .unwrap_or_else(|e| panic!("{mask}: {e:?}"));
            let count: usize = selected
                .iter()
                .map(|m| m.compile_offer_plan().unwrap().lines.len())
                .sum();
            assert_eq!(def.values["commitments"].as_array().unwrap().len(), count);
            if selected.len() <= 3 {
                selected.reverse();
                assert_eq!(
                    json!(def),
                    json!(compose_definition("portfolio", "1.0.0", selected).unwrap())
                );
            }
        }
    }
}
