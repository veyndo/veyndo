//! Host HTTP routes uniting PostgreSQL-backed modular commerce primitives (models, agreements, capacities, entitlements, rentals, metered usage, settlement splits, reconciliation, live TaskSpecs, design plans, handover and release checks).
use crate::auth::SecureRoutes;
use crate::eis_access;
use crate::foundation::{App, merchant};
use crate::ports::orders_kernel::{capacity, facts, opening};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock, RwLock};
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
use veyndo_kernel::algebra::AlgebraicBlueprint;
use veyndo_kernel::allocation::{
    ResourcePool as KernelResourcePool, ResourceRef as KernelResourceRef,
};
use veyndo_kernel::billing::BillingInterval;
use veyndo_kernel::binding::{
    Agreement as KernelAgreement, ModelDefinition as KernelModelDef, ModelLock as KernelModelLock,
    OfferVersion as KernelOfferVersion,
};
use veyndo_kernel::effects::{AttestationMode, DeterministicEffectAdapter};
use veyndo_kernel::eis::buyer::{BUYER_VERBS, Subject as EisSubject, is_storefront};
use veyndo_kernel::eis::{
    EisExecutionTrace, EvaluatorSummary, all_eis_verbs, build_action_space_report, build_mcp_tools,
    execute_eis_verb_traced, normalize_eis_verb_name, published_rule,
    register_wasm_evaluator_persistent, sync_and_collect_evaluators,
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
use veyndo_kernel::terms::{
    PositionAmount, PositionPrice, PublishedPrice, StatedTerms, TermsPosition, UsageTariff,
    check_published,
};
use veyndo_kernel::traits::{
    IdempotencyKey as KernelIdempotencyKey, KernelRegistry as KernelPortRegistry,
    ProjectLock as KernelProjectLock, RequestScope as KernelRequestScope, canonical_sha256,
};
use veyndo_kernel::valuation::{
    ReferenceLinearValuation, SettledTaxValuation, TaxBasis, ValuationInput,
};
use veyndo_orders::domain::kernel_steps::{
    LineKind, PAY_OUT_SHARES, SPLIT_SETTLEMENT, settled_by_word,
};
use veyndo_orders::domain::obligations::{FulfilmentKind, Obligation, ObligationState};
use veyndo_orders::domain::reconciliation::ReconciliationPlan;
use veyndo_orders::domain::record_steps::{ACCESS_STEPS, RENTAL_STEPS};
use veyndo_orders::ports::{OrderFact, mirror_of, order_of};
use veyndo_orders::service::order_stage::{OrderStage, stage};
use veyndo_orders::store::commerce_models as order_store;
use veyndo_orders::store::order_mutation::lock_data;
use veyndo_orders::store::payment_ledger::find_order_document;
use veyndo_payments::domain::payouts::SettlementSplit;
use veyndo_payments::service::payout_provider;
use veyndo_payments::store::settlement_splits as split_store;
use veyndo_pricing::domain::offer::SubjectRef;
use veyndo_pricing::store::metering as meter_store;
use veyndo_shop::service::read_cache::config as shop_settings;
use veyndo_shop::types::settings::BusinessModelRef;

mod checkout;
pub(crate) mod due;
mod duties;
pub(crate) mod figures;
mod listing;
mod metering;
mod offers;
mod records;
mod relations;
pub(crate) use checkout::bind_checkout_obligations;
use metering::{exec_rate_metering, exec_record_metering};
use records::{
    exec_create_rental, exec_drive_entitlement, exec_grant_entitlement,
    exec_transition_entitlement, exec_transition_rental,
};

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
    /// What metered usage of a line costs, by line id.
    #[serde(default)]
    tariffs: BTreeMap<String, UsageTariff>,
    /// How often such a line is billed, by line id. The merchant closes the periods of a line without one.
    #[serde(default)]
    billing_periods: BTreeMap<String, BillingInterval>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CompileModelReq {
    #[serde(default)]
    compose_profiles: Vec<ProfileReference>,
    /// How the parts of the composition follow each other.
    #[serde(default)]
    relations: Vec<veyndo_host::model_relations::ModelRelation>,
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
    /// The agreement, or the order it belongs to.
    agreement_id: String,
    /// The `revision` of the agreement, or the `settlementRevision` of one without a row of its own.
    revision: i64,
    /// Node key or type of the obligation to settle; the first ready one when left out.
    #[serde(default)]
    obligation: Option<String>,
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
    /// When the rental starts and is due back, in seconds since 1970; a held window has its own.
    starts_at: Option<i64>,
    ends_at: Option<i64>,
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

/// A period to bill. The agreement states what it costs, so a price in the request is refused.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RateMeterReq {
    subscription_id: String,
    period_key: String,
    /// The digest a refusal above the caller's approval threshold named, once another person approved it.
    #[serde(default)]
    approval_digest: Option<String>,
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

/// Give the usage lines of a profile the tariffs a composition publishes for them. Unless a tariff says otherwise it is in
/// the shop's own currency and includes tax, like the prices of its products.
fn bind_tariffs(
    profile: &mut BusinessModelProfile,
    tariffs: &BTreeMap<String, UsageTariff>,
    shop_currency: &str,
) -> Result<()> {
    for (line_id, stated) in tariffs {
        let line = profile
            .commitments
            .iter_mut()
            .find(|line| line.line_id == *line_id && line.charge == "usage")
            .ok_or_else(|| bad(format!("'{line_id}' charges no usage a tariff could price")))?;
        let tariff = UsageTariff {
            currency: Some(
                stated
                    .currency
                    .clone()
                    .unwrap_or_else(|| shop_currency.to_string()),
            ),
            tax_basis: Some(stated.tax_basis.unwrap_or(TaxBasis::Gross)),
            ..stated.clone()
        };
        if tariff.unit.is_none() {
            return Err(bad(format!("the tariff of '{line_id}' names no unit")));
        }
        if veyndo_pricing::types::currency::scale(tariff.currency.as_deref().unwrap_or_default())
            .is_none()
        {
            return Err(bad(format!(
                "the tariff of '{line_id}' names an unknown currency"
            )));
        }
        line.tariff = Some(json!(tariff));
    }
    Ok(())
}

/// State how often the usage lines of a profile are billed, next to the tariffs [`bind_tariffs`] gave them.
fn bind_billing_periods(
    profile: &mut BusinessModelProfile,
    periods: &BTreeMap<String, BillingInterval>,
) -> Result<()> {
    for (line_id, interval) in periods {
        let line = profile
            .commitments
            .iter_mut()
            .find(|line| line.line_id == *line_id && line.tariff.is_some())
            .ok_or_else(|| {
                bad(format!(
                    "'{line_id}' has no tariff a period could be billed by"
                ))
            })?;
        line.period = Some(interval.as_str().into());
    }
    Ok(())
}

async fn expand_composition(a: &App, t: &str, req: &mut CompileModelReq) -> Result<()> {
    if req.compose_profiles.is_empty() {
        if !req.relations.is_empty() {
            return Err(bad("relations require composeProfiles"));
        }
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
    let (settings, _) = shop_settings(&a.core, t).await?;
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
        bind_tariffs(
            &mut profile,
            &reference.tariffs,
            &settings.currencies.base_currency,
        )?;
        bind_billing_periods(&mut profile, &reference.billing_periods)?;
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
    relations::state(&mut def, &req.relations)?;
    req.definitions.push(def);
    Ok(())
}

fn composition_obligations(value: &Value) -> Result<Vec<KernelObligationNode>> {
    let lines: Vec<veyndo_host::profile::CommitmentSpec> =
        serde_json::from_value(value.clone()).map_err(|e| bad(e.to_string()))?;
    if lines.is_empty() {
        return Err(bad("empty composition"));
    }
    let nodes: Vec<KernelObligationNode> = lines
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
        .collect();
    check_published(&nodes).map_err(map_kernel_err)?;
    Ok(nodes)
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

/// The kernel form of a compiled model. A composition promises its commercial lines, any other model its capabilities.
fn kernel_model_lock(
    compiled: &veyndo_host::composition::CompiledModel,
    composed: bool,
) -> Result<KernelModelLock> {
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
    let mut edges = Vec::new();
    if composed {
        // A shared capability can serve several independent promises. Bind each
        // commercial line once, regardless of provider deduplication.
        kernel_nodes = composition_obligations(
            kernel_params
                .get("commitments")
                .ok_or_else(|| bad("missing commitments"))?,
        )?;
        edges = relations::edges(&kernel_params, &kernel_nodes)?;
    }
    let required_capabilities: Vec<String> = compiled
        .entries
        .values()
        .map(|e| e.capability.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let lock_digest = canonical_sha256(&required_capabilities).map_err(bad)?;
    Ok(KernelModelLock {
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
            edges,
        },
    })
}

/// Publish a model for the shop: its immutable lock and the offer that sells it.
async fn publish_model(
    tx: &mut sqlx::PgConnection,
    t: &str,
    lock: &KernelModelLock,
    composed: bool,
) -> Result<()> {
    veyndo_orders::ports::kernel()?
        .store_model_lock(&mut *tx, t, lock)
        .await?;
    let default_offer = KernelOfferVersion {
        tenant: t.to_string(),
        id: format!("offer:{}", if composed { &lock.id } else { &lock.model_id }),
        model_lock_id: lock.id.clone(),
        offer_version: 1,
        digest: lock.digest.clone(),
        parameters: lock.definition.parameters.clone(),
        active: true,
    };
    PgKernelStore::publish_offer_in_conn(tx, &default_offer)
        .await
        .map_err(map_kernel_err)
}

/// Whether a definition is a composition of profiles, whose lines are promised one by one.
fn is_composition(definition: &ModelDefinition) -> bool {
    definition.values.contains_key("composedOf")
}

/// Publish a definition the shop keeps without a lock, so that an agreement on it takes over the prices it states. A
/// model that was compiled as part of another one has no digest of its own and stays as it is.
async fn publish_stored_model(
    tx: &mut sqlx::PgConnection,
    t: &str,
    defs: &[order_store::StoredModelDefinition],
    row: &order_store::StoredModelDefinition,
) -> Result<()> {
    let id = format!("{}@{}", row.model_id, row.version);
    match PgKernelStore::get_model_lock_in_conn(&mut *tx, t, &id).await {
        Ok(_) => return Ok(()),
        Err(missing) if missing.code == "validation_error" => {}
        Err(failed) => return Err(map_kernel_err(failed)),
    }
    let mut registry = ModelRegistry::default();
    let mut composed = false;
    for def in defs {
        let Ok(read) = serde_json::from_value::<ModelDefinition>(def.definition.clone()) else {
            continue;
        };
        composed |= std::ptr::eq(def, row) && is_composition(&read);
        registry.register(read).map_err(bad)?;
    }
    match registry.compile(&row.model_id, &format!("={}", row.version)) {
        Ok(compiled) if compiled.digest == row.compiled_digest => {
            publish_model(tx, t, &kernel_model_lock(&compiled, composed)?, composed).await
        }
        _ if composed => Err(conflict(
            "the stored composition does not match its digest; publish it as a new version",
        )),
        _ => Ok(()),
    }
}

async fn exec_compile_models(a: &App, t: &str, mut req: CompileModelReq) -> Result<Value> {
    if req
        .definitions
        .iter()
        .any(|d| d.parameters.contains_key("composedOf") || d.values.contains_key("composedOf"))
    {
        return Err(bad("composedOf is reserved; use composeProfiles"));
    }
    if req.definitions.iter().any(states_tariff) {
        return Err(bad(UNBOUND_TARIFF));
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
    let composed = !req.compose_profiles.is_empty();
    let kernel_lock = kernel_model_lock(&compiled, composed)?;
    let mut tx = a.core.db.begin().await?;
    publish_model(&mut tx, t, &kernel_lock, composed).await?;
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

/// The obligations a merchant declares for an agreement: the named ones, filled up to the number that is open.
fn declared_obligations(obligations: &Value, open_obligations: i64) -> Vec<String> {
    let mut keys: Vec<String> = obligations
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|declared| declared.as_str().or_else(|| declared.get("id")?.as_str()))
        .filter(|key| !key.trim().is_empty())
        .map(str::to_string)
        .collect();
    let mut number = keys.len();
    while i64::try_from(keys.len()).is_ok_and(|count| count < open_obligations) {
        number += 1;
        let key = format!("ob-{number}");
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

fn agreement_obligation(key: &str, model_id: &str) -> KernelObligationNode {
    KernelObligationNode {
        node_key: key.into(),
        debtor_party: "merchant".into(),
        creditor_party: "buyer".into(),
        type_uri: "veyndo:agreement:obligation".into(),
        payload: json!({ "obligation": key, "modelId": model_id }),
        state: KernelObligationState::Ready,
        trigger_kind: "manual".into(),
    }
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
    let keys = declared_obligations(obligations, open_obligations);
    let nodes: Vec<KernelObligationNode> = keys
        .iter()
        .map(|key| agreement_obligation(key, model_id))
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
    shop_currency: &str,
    evaluators: &[EvaluatorSummary],
) -> Result<(veyndo_kernel::binding::Agreement, usize)> {
    let lock = build_agreement_model_lock(
        &req.model_id,
        &req.model_version,
        &req.compiled_digest,
        &req.obligations,
        req.open_obligations,
    )?;
    crate::ports::orders_kernel::ensure_merchant(&mut *tx, tenant).await?;
    PgKernelStore::publish_model_lock_in_conn(&mut *tx, tenant, &lock)
        .await
        .map_err(map_kernel_err)?;
    // The published model states the prices, whatever this request repeats of it.
    let lock = PgKernelStore::get_model_lock_in_conn(&mut *tx, tenant, &lock.id)
        .await
        .map_err(map_kernel_err)?;
    let price = PublishedPrice::of(&lock).map_err(map_kernel_err)?;
    let currency = price.currency.unwrap_or_else(|| shop_currency.to_string());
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
    let val_port = published_rule(host_kernel_registry(), tenant, &lock, evaluators)
        .map_err(map_kernel_err)?;
    let quote_id = format!("quote:agr:{agreement_id}");
    let quote = PgKernelStore::create_quote_in_conn(
        &mut *tx,
        tenant,
        &quote_id,
        &offer_id,
        1,
        "principal:merchant",
        val_port.as_ref(),
        ValuationInput {
            selection_key: format!("agreement:{agreement_id}"),
            unit_minor: price.unit_minor,
            quantity: 1,
            usage_units: 0,
            tax_bps: price.tax_bps,
            currency: currency.clone(),
            // The store puts the server's time here.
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
    // Binding bills nothing by itself: the agreement starts with a line of 0 and the prices per use the model publishes.
    let nothing_due = TermsPosition {
        key: format!("agreement:{agreement_id}"),
        tax_bps: price.tax_bps,
        price: PositionPrice::Amount(PositionAmount {
            unit_minor: 0,
            quantity: 1,
            total_minor: 0,
            tax_minor: 0,
        }),
    };
    let agr = PgKernelStore::commit_agreement_on_terms_in_conn(
        &mut *tx,
        tenant,
        &quote.id,
        &[],
        vec!["principal:merchant".into()],
        pinned,
        None,
        Vec::new(),
        agreement_id,
        StatedTerms {
            positions: vec![nothing_due],
            minor_digits: veyndo_pricing::types::currency::scale(&currency),
            ..StatedTerms::default()
        },
    )
    .await
    .map_err(map_kernel_err)?;
    // The model was published with its own obligations. What this agreement declares instead becomes an amendment,
    // so the kernel holds the same promises as the agreement.
    let declared = declared_obligations(&req.obligations, req.open_obligations);
    let nodes = declared
        .iter()
        .map(|key| agreement_obligation(key, &req.model_id))
        .collect();
    let obligations = facts::declare(&mut *tx, tenant, &agr, nodes).await?;
    Ok((agr, open_count(&obligations)))
}

async fn exec_bind_agreement(a: &App, t: &str, mut req: BindAgreementReq) -> Result<Value> {
    let id = req.agreement_id.clone().unwrap_or_else(uid);
    let (settings, _) = shop_settings(&a.core, t).await?;
    // The model may pin a price rule of the shop that this process has not loaded yet.
    let evaluators =
        sync_and_collect_evaluators(&kernel_store_for_app(a), host_kernel_registry(), t)
            .await
            .map_err(map_kernel_err)?;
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
        publish_stored_model(&mut tx, t, &defs, matched).await?;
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
    let (kernel_agr, kernel_open_obligations) = commit_merchant_agreement_in_kernel(
        &mut tx,
        t,
        &id,
        &req,
        &settings.currencies.base_currency,
        &evaluators,
    )
    .await?;
    let stored = order_store::bind_agreement(
        &mut tx,
        t,
        &id,
        &req.model_id,
        &req.model_version,
        &req.compiled_digest,
        &req.providers,
        &req.obligations,
        i64::try_from(kernel_open_obligations).map_err(|_| bad("Too many obligations"))?,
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

/// The kernel agreement behind a reference. A real order without one gets it in this transaction.
async fn known_agreement(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    reference: &str,
) -> Result<Option<KernelAgreement>> {
    let port = veyndo_orders::ports::kernel()?;
    if let Some(found) = port.find_agreement(&mut *conn, tenant, reference).await? {
        return Ok(Some(found));
    }
    let order = reference.strip_prefix("agr_").unwrap_or(reference);
    // Every change of an order locks its row before its agreement.
    let Some(document) = lock_data(&mut *conn, tenant, order).await? else {
        return Ok(None);
    };
    let ensured = port.ensure_agreement(conn, tenant, &document).await?;
    Ok(Some(ensured.agreement))
}

/// The kernel agreement an operation writes to; strict mode refuses one without.
async fn agreement_for(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    reference: &str,
    op: &str,
) -> Result<Option<KernelAgreement>> {
    let found = known_agreement(conn, tenant, reference).await?;
    enforce_kernel_authority(found.is_some(), op, strict_kernel_only_enabled())?;
    Ok(found)
}

/// The stage of the order behind an agreement. An agreement without an order runs on its own terms.
async fn order_stage(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    agreement: Option<&KernelAgreement>,
) -> Result<OrderStage> {
    let Some(agreement) = agreement else {
        return Ok(OrderStage::Running);
    };
    let known = stage(conn, tenant, order_of(agreement)).await?;
    Ok(known.unwrap_or(OrderStage::Running))
}

fn is_open(state: KernelObligationState) -> bool {
    matches!(
        state,
        KernelObligationState::Ready | KernelObligationState::Pending
    )
}

fn open_count(obligations: &[(String, KernelObligationNode)]) -> usize {
    obligations
        .iter()
        .filter(|(_, node)| is_open(node.state))
        .count()
}

/// The revision a settlement of an agreement without a mirror row has to name; every settled obligation changes it.
fn settlement_revision(
    agreement: &KernelAgreement,
    obligations: &[(String, KernelObligationNode)],
) -> i64 {
    let satisfied = obligations
        .iter()
        .filter(|(_, node)| node.state == KernelObligationState::Satisfied)
        .count();
    agreement.revision + i64::try_from(satisfied).unwrap_or(i64::MAX - agreement.revision)
}

/// The obligation a settlement names, or the first one that is ready.
fn obligation_to_settle(
    obligations: Vec<(String, KernelObligationNode)>,
    wanted: Option<&str>,
) -> Result<(String, KernelObligationNode)> {
    let known = wanted.is_none_or(|wanted| {
        obligations
            .iter()
            .any(|(_, node)| node.node_key == wanted || node.type_uri == wanted)
    });
    if !known {
        return Err(bad("The agreement has no such obligation"));
    }
    obligations
        .into_iter()
        .find(|(_, node)| {
            node.state == KernelObligationState::Ready
                && wanted.is_none_or(|wanted| node.node_key == wanted || node.type_uri == wanted)
        })
        .ok_or_else(|| conflict("Agreement conflict or no remaining open obligations"))
}

/// Partners are paid by releasing their shares, so their obligation ends by no other word while a share waits.
async fn partners_are_paid(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    agreement: &veyndo_kernel::binding::Agreement,
    type_uri: &str,
) -> Result<()> {
    if LineKind::of_obligation(type_uri) == Some(LineKind::Settlement)
        && split_store::share_waits(conn, tenant, order_of(agreement)).await?
    {
        return Err(conflict("The shares of this order are not paid out yet"));
    }
    Ok(())
}

/// A step of an order that a payment, a parcel or another record of the shop settles ends with that record, so nobody's
/// word can call an order paid that has no money. An agreement without an order has no such records, and a business that
/// divides its money elsewhere has no split here.
async fn records_do_not_settle(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    agreement: &KernelAgreement,
    type_uri: &str,
) -> Result<()> {
    if !settled_by_word(type_uri)
        && type_uri != SPLIT_SETTLEMENT
        && find_order_document(conn, tenant, order_of(agreement))
            .await?
            .is_some()
    {
        return Err(conflict(
            "The payment, delivery or record of the order settles this step",
        ));
    }
    Ok(())
}

/// The obligation an attestation names.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AttestedObligation {
    #[serde(alias = "agreement_id")]
    agreement_id: String,
    #[serde(alias = "obligation_id")]
    obligation_id: String,
}

/// An attestation is held to the same rule as a settlement. What it leaves unnamed or unknown is refused by the kernel.
async fn attestation_is_due(a: &App, tenant: &str, args: &Value) -> Result<()> {
    let Ok(named) = AttestedObligation::deserialize(args) else {
        return Ok(());
    };
    let mut tx = a.core.db.begin().await?;
    if let Some(agreement) = veyndo_orders::ports::kernel()?
        .find_agreement(&mut tx, tenant, &named.agreement_id)
        .await?
    {
        let obligations = PgKernelStore::list_obligations_in_conn(&mut tx, tenant, &agreement.id)
            .await
            .map_err(map_kernel_err)?;
        for (_, obligation) in obligations
            .iter()
            .filter(|(id, one)| *id == named.obligation_id || one.node_key == named.obligation_id)
        {
            let step = obligation.type_uri.as_str();
            partners_are_paid(&mut tx, tenant, &agreement, step).await?;
            records_do_not_settle(&mut tx, tenant, &agreement, step).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

async fn exec_settle_agreement(a: &App, t: &str, req: SettleAgreementReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let Some(agreement) = agreement_for(&mut tx, t, &req.agreement_id, "settle_agreement").await?
    else {
        if req.obligation.is_some() {
            return Err(bad("Only a kernel agreement has named obligations"));
        }
        let stored =
            order_store::settle_agreement_obligation(&mut tx, t, &req.agreement_id, req.revision)
                .await?;
        tx.commit().await?;
        let mut val = serde_json::to_value(stored).map_err(|e| bad(e.to_string()))?;
        if let Some(obj) = val.as_object_mut() {
            obj.insert("authority".into(), json!("legacy_unmigrated"));
        }
        return Ok(val);
    };
    PgKernelStore::lock_agreement_in_conn(&mut tx, t, &agreement.id)
        .await
        .map_err(map_kernel_err)?;
    let obligations = PgKernelStore::list_obligations_in_conn(&mut tx, t, &agreement.id)
        .await
        .map_err(map_kernel_err)?;
    let mirror = mirror_of(&agreement);
    let revision = order_store::get_agreement(&mut tx, t, &mirror)
        .await?
        .map_or_else(
            || settlement_revision(&agreement, &obligations),
            |row| row.revision,
        );
    if revision != req.revision {
        return Err(conflict(
            "Agreement conflict or no remaining open obligations",
        ));
    }
    let obligation = obligation_to_settle(obligations, req.obligation.as_deref())?;
    partners_are_paid(&mut tx, t, &agreement, &obligation.1.type_uri).await?;
    records_do_not_settle(&mut tx, t, &agreement, &obligation.1.type_uri).await?;
    let key = format!("settle:{}:{}:{}", agreement.id, obligation.0, req.revision);
    let written = facts::settle(
        &mut tx,
        t,
        &agreement,
        obligation,
        json!({
            "source": "merchant_settle_agreement",
            "agreementId": req.agreement_id,
            "revision": req.revision,
        }),
        key,
    )
    .await?;
    let obligations = PgKernelStore::list_obligations_in_conn(&mut tx, t, &agreement.id)
        .await
        .map_err(map_kernel_err)?;
    let mut val = match order_store::get_agreement(&mut tx, t, &mirror).await? {
        Some(row) => serde_json::to_value(row).map_err(|e| bad(e.to_string()))?,
        None => json!({
            "agreementId": req.agreement_id,
            "openObligations": written.open_obligations,
            "status": if written.open_obligations == 0 { "settled" } else { "open" },
            "revision": settlement_revision(&agreement, &obligations),
        }),
    };
    tx.commit().await?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert("authority".into(), json!("kernel"));
        obj.insert("orderId".into(), json!(order_of(&agreement)));
        obj.insert("kernelAgreementId".into(), json!(agreement.id));
        obj.insert("kernelAttestationId".into(), json!(written.attestation_id));
        obj.insert("kernelObligationId".into(), json!(written.obligation_id));
        obj.insert("kernelNodeKey".into(), json!(written.node_key));
        obj.insert(
            "kernelOpenObligations".into(),
            json!(written.open_obligations),
        );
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
    if !proj.obligations.is_empty() && open_count(&proj.obligations) == 0 {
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
            let open = i64::try_from(open_count(&proj.obligations)).unwrap_or(i64::MAX);
            if !proj.obligations.is_empty() && open != agr.open_obligations {
                mismatches.push(format!(
                    "openObligations: legacy='{}' kernel='{open}'",
                    agr.open_obligations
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

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ProjectionQuery {
    /// `replay` rebuilds every row from the history and reports the comparison.
    verify: Option<String>,
}

impl ProjectionQuery {
    fn wants_replay(&self) -> Result<bool> {
        match self.verify.as_deref() {
            None | Some("") => Ok(false),
            Some("replay") => Ok(true),
            Some(_) => Err(bad("verify accepts only replay")),
        }
    }
}

/// Add the revision a settlement names and, when asked for, the replay of the agreement.
async fn describe_kernel_state(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    projection: &veyndo_kernel::store::AgreementProjection,
    query: &ProjectionQuery,
) -> Result<Vec<(&'static str, Value)>> {
    let agreement = &projection.agreement;
    let mut fields = vec![
        ("orderId", json!(order_of(agreement))),
        (
            "settlementRevision",
            json!(settlement_revision(agreement, &projection.obligations)),
        ),
    ];
    if query.wants_replay()? {
        let report = veyndo_orders::ports::kernel()?
            .replay(conn, tenant, &agreement.id)
            .await?;
        fields.push(("replay", json!(report)));
    }
    Ok(fields)
}

async fn get_agreement(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(q): Query<ProjectionQuery>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let projection = veyndo_orders::ports::kernel()?
        .rebuild_order_projection(&mut tx, &t, &id)
        .await?;
    let mirror = projection
        .as_ref()
        .map_or_else(|| id.clone(), |found| mirror_of(&found.agreement));
    let legacy = order_store::get_agreement(&mut tx, &t, &mirror).await?;
    let fields = match &projection {
        Some(projection) => describe_kernel_state(&mut tx, &t, projection, &q).await?,
        None => Vec::new(),
    };
    tx.commit().await?;
    let mut val = agreement_parity_response(legacy, projection)?;
    if let Some(obj) = val.as_object_mut() {
        obj.extend(fields.into_iter().map(|(k, v)| (k.to_string(), v)));
    }
    Ok(Json(val))
}

async fn order_kernel_projection(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(q): Query<ProjectionQuery>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let projection = veyndo_orders::ports::kernel()?
        .rebuild_order_projection(&mut tx, &t, &id)
        .await?
        .ok_or_else(|| {
            Error(
                StatusCode::NOT_FOUND,
                "Order kernel projection not found".into(),
            )
        })?;
    let fields = describe_kernel_state(&mut tx, &t, &projection, &q).await?;
    tx.commit().await?;
    let mut val = serde_json::to_value(projection).map_err(|e| bad(e.to_string()))?;
    if let Some(obj) = val.as_object_mut() {
        obj.extend(fields.into_iter().map(|(k, v)| (k.to_string(), v)));
    }
    Ok(Json(val))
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
    let pool = capacity::kernel_pool(
        t,
        &cap_store::CapacityPoolRow {
            resource_key: req.resource_key.clone(),
            total_capacity: req.total_capacity,
            unit: req.unit.clone(),
        },
    );
    PgKernelStore::upsert_resource_pool_in_conn(&mut tx, &pool)
        .await
        .map_err(map_kernel_err)?;
    cap_store::upsert_pool(&mut tx, t, &req.resource_key, req.total_capacity, &req.unit).await?;
    tx.commit().await?;
    Ok(json!({
        "resourceKey": req.resource_key,
        "totalCapacity": req.total_capacity,
        "unit": req.unit,
        "authority": "kernel",
        "kernelPoolId": pool.id,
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
    // A window can be booked before its order exists; then it stays held until the order takes it.
    let agreement = match req.order_id.as_deref() {
        Some(order) => known_agreement(&mut tx, t, order).await?,
        None => None,
    };
    order_stage(&mut tx, t, agreement.as_ref())
        .await?
        .takes_promises()?;
    let window = capacity::book(
        &mut tx,
        t,
        &capacity::Booking {
            id: &id,
            resource_key: &req.resource_key,
            order: agreement.as_ref().map(order_of).or(req.order_id.as_deref()),
            starts_at: req.starts_at,
            ends_at: req.ends_at,
            quantity: req.quantity,
        },
    )
    .await?;
    if let Some(agreement) = &agreement {
        PgKernelStore::commit_allocations_in_conn(
            &mut tx,
            t,
            &agreement.id,
            std::slice::from_ref(&window.id),
        )
        .await
        .map_err(map_kernel_err)?;
        checkout::attest_window(&mut tx, t, agreement, &window, None, false).await?;
    }
    tx.commit().await?;
    let mut val = serde_json::to_value(window).map_err(|e| bad(e.to_string()))?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert("authority".into(), json!("kernel"));
        obj.insert("kernelAllocationId".into(), json!(id));
        if let Some(agreement) = agreement {
            obj.insert("kernelAgreementId".into(), json!(agreement.id));
        }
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
    Ok(if kernel_released {
        json!({"id": req.id, "released": true, "authority": "kernel", "kernelAllocationId": req.id})
    } else {
        json!({"id": req.id, "released": released, "authority": "legacy_unmigrated"})
    })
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

async fn grant_entitlement(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<GrantEntitlementReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_grant_entitlement(&a, &t, req).await?))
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
    Ok(Json(exec_drive_entitlement(&a, &t, req).await?))
}

async fn list_holder_entitlements(
    State(a): State<App>,
    h: RequestContext,
    Path(holder): Path<String>,
) -> Result<Json<Value>> {
    let rows = eis_access::entitlements(&a, &h, &holder).await?;
    Ok(Json(json!({"holderId": holder, "entitlements": rows})))
}

async fn create_rental(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<CreateRentalReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_create_rental(&a, &t, req).await?))
}

async fn transition_rental(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<TransitionRentalReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_transition_rental(&a, &t, req).await?))
}

async fn record_metering(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<RecordMeterReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_record_metering(&a, &t, req).await?))
}

async fn rate_metering(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<RateMeterReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(
        exec_rate_metering(&a, &t, eis_access::own(&h), req).await?,
    ))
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
    let receipt = PgKernelStore::post_ledger_in_conn(&mut *conn, &ledger_tx)
        .await
        .map_err(map_kernel_err)?;
    Ok(Some(receipt.transaction_id))
}

/// Name the ledger transaction behind a settlement. Without one the response says why the kernel holds nothing.
fn describe_posting(
    response: &mut Value,
    agreement: Option<&KernelAgreement>,
    transaction: Option<String>,
) {
    let Some(obj) = response.as_object_mut() else {
        return;
    };
    let authority = match (agreement, &transaction) {
        (Some(_), Some(_)) => "kernel",
        (Some(_), None) => "projection_only_no_kernel_posting",
        (None, _) => "projection_only_no_kernel_agreement",
    };
    obj.insert("authority".into(), json!(authority));
    if let Some(agreement) = agreement {
        obj.insert("kernelAgreementId".into(), json!(agreement.id));
    }
    if let Some(id) = transaction {
        obj.insert("kernelLedgerTxId".into(), json!(id));
    }
}

/// Attest a settlement step where the order promised one; other orders have nothing to attest.
async fn attest_settlement(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    agreement: &KernelAgreement,
    (obligation, mode): (&str, AttestationMode),
    (event, evidence): (&str, Value),
    key: &str,
) -> Result<()> {
    veyndo_orders::ports::kernel()?
        .attest(
            conn,
            tenant,
            order_of(agreement),
            OrderFact {
                obligation,
                record: None,
                mode,
                event,
                evidence,
                key,
            },
        )
        .await
        .map(drop)
}

async fn exec_record_split(a: &App, t: &str, req: RecordSplitReq) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let agreement = agreement_for(&mut tx, t, &req.order_id, "record_split").await?;
    let order = agreement
        .as_ref()
        .map_or(req.order_id.as_str(), order_of)
        .to_string();
    let provider = payout_provider::connected(&mut tx, t).await?;
    let stored = split_store::record_split(&mut tx, t, &order, &req.split, provider).await?;
    let mut posted = None;
    if let Some(agreement) = &agreement {
        let bundle = build_split_ledger_tx(t, &agreement.id, &order, &req.split)?;
        posted = post_accounts_and_tx_in_conn(&mut tx, bundle).await?;
        attest_settlement(
            &mut tx,
            t,
            agreement,
            (SPLIT_SETTLEMENT, AttestationMode::SettleWhenReady),
            (
                "settlement.split",
                json!({"grossMinor": req.split.gross_minor, "currency": req.split.currency, "ledgerTransactionId": posted}),
            ),
            "settlement:split",
        )
        .await?;
    }
    tx.commit().await?;
    let mut val = serde_json::to_value(stored).map_err(|e| bad(e.to_string()))?;
    describe_posting(&mut val, agreement.as_ref(), posted);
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
    let agreement = agreement_for(&mut tx, t, &req.order_id, "release_payout").await?;
    let order = agreement
        .as_ref()
        .map_or(req.order_id.as_str(), order_of)
        .to_string();
    let provider = payout_provider::hold(&mut tx, t).await?;
    let split_store::PaidShare {
        currency,
        released_minor,
        last,
    } = split_store::release_party_payout(
        &mut tx,
        t,
        &order,
        &req.party_id,
        req.revision,
        provider,
    )
    .await?;
    let mut posted = None;
    if let Some(agreement) = &agreement {
        let bundle = build_payout_ledger_tx(
            t,
            &agreement.id,
            &order,
            &currency,
            &req.party_id,
            released_minor,
            req.revision,
        )?;
        posted = post_accounts_and_tx_in_conn(&mut tx, bundle).await?;
        attest_settlement(
            &mut tx,
            t,
            agreement,
            // The payout is owed until the last share is paid.
            (
                PAY_OUT_SHARES,
                if last {
                    AttestationMode::SettleWhenReady
                } else {
                    AttestationMode::Evidence
                },
            ),
            (
                "settlement.paid_out",
                json!({"partyId": req.party_id, "releasedMinor": released_minor, "currency": currency, "ledgerTransactionId": posted}),
            ),
            &format!("settlement:payout:{}", req.party_id),
        )
        .await?;
    }
    tx.commit().await?;
    let mut out = json!({
        "orderId": order,
        "partyId": req.party_id,
        "releasedMinor": released_minor,
    });
    describe_posting(&mut out, agreement.as_ref(), posted);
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
    let agreement = agreement_for(&mut tx, t, &req.order_id, "refund_split").await?;
    let order = agreement
        .as_ref()
        .map_or(req.order_id.as_str(), order_of)
        .to_string();
    let (currency, parts) =
        split_store::record_refund_split(&mut tx, t, &order, req.refund_minor, req.revision)
            .await?;
    let posted = match &agreement {
        Some(agreement) => {
            let bundle = build_refund_split_ledger_tx(
                t,
                &agreement.id,
                &order,
                &currency,
                req.revision,
                &parts,
            )?;
            post_accounts_and_tx_in_conn(&mut tx, bundle).await?
        }
        None => None,
    };
    tx.commit().await?;
    let mut out = json!({
        "orderId": order,
        "refundMinor": req.refund_minor,
        "parts": parts,
    });
    describe_posting(&mut out, agreement.as_ref(), posted);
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
    let agreement = veyndo_orders::ports::kernel()?
        .find_agreement(&mut tx, t, &req.order_id)
        .await?;
    let order = agreement
        .as_ref()
        .map_or(req.order_id.as_str(), order_of)
        .to_string();
    let kernel_meta = match agreement {
        Some(agr) => {
            let obs = PgKernelStore::list_obligations_in_conn(&mut tx, t, &agr.id)
                .await
                .map_err(map_kernel_err)?;
            Some((agr.id, obs.len(), open_count(&obs)))
        }
        None => None,
    };
    let rentals = order_store::list_rentals_for_order(&mut tx, t, &order).await?;
    let mut entitlements = order_store::list_entitlements_for_order(&mut tx, t, &order).await?;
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
            // The records alone do not know every step of the agreement, such as a parcel or a service.
            if open > 0 {
                obj.insert("settled".into(), json!(false));
            }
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
    // An unknown key has no pool; another resource's availability is never an answer to it.
    let pool = cap_store::pool(&mut tx, &t, &resource_key).await?;
    let allocations = match &pool {
        Some(_) => cap_store::taken_windows(&mut tx, &t, &resource_key).await?,
        None => Vec::new(),
    };
    tx.commit().await?;
    Ok(Json(json!({
        "resourceKey": resource_key,
        "pool": pool,
        "allocations": allocations,
    })))
}

/// `GET /store-api/account/commerce`: the signed-in customer's own entitlements and metered usage. The owner
/// comes from the customer session alone; no parameter names another buyer.
async fn buyer_commerce_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let (t, email) = crate::accounts::identity(&a, &h).await?;
    let customer = veyndo_customers::store::customers::active_id(&a, &t, &email).await?;
    let mut tx = a.core.db.begin().await?;
    let entitlements = order_store::list_entitlements_for_customer(&mut tx, &t, &customer).await?;
    // Usage is recorded for an order, its checkout agreement or a payment subscription; the reply names the owner's record.
    let mut owned = BTreeMap::new();
    for order in order_store::order_ids_for_customer(&mut tx, &t, &customer).await? {
        owned.insert(format!("checkout:order:{order}"), order.clone());
        owned.insert(order.clone(), order);
    }
    for s in veyndo_payments::store::subscriptions::list(&mut *tx, &t, Some(&customer)).await? {
        owned.insert(s.id.clone(), s.id);
    }
    let meters = owned.keys().cloned().collect::<Vec<_>>();
    let usage = meter_store::list_usage(&mut tx, &t, &meters).await?;
    tx.commit().await?;
    let usage = usage
        .iter()
        .map(|u| {
            json!({
                "reference": owned.get(&u.subscription_id),
                "periodKey": u.period_key,
                "unit": u.meter_unit,
                "consumed": u.total_units,
                "included": u.included_units,
                "totalMinor": u.total_minor,
                "currency": u.currency,
                "currencyScale": u.currency.as_deref().and_then(veyndo_pricing::types::currency::scale),
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(json!({"entitlements": entitlements, "usage": usage})))
}

async fn storefront_reserve_capacity_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<ReserveCapReq>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    if req.id.is_some() || req.order_id.is_some() {
        return Err(bad(
            "A storefront hold takes resourceKey, startsAt, endsAt and quantity; the shop assigns its ID and the order claims it at checkout",
        ));
    }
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
            let composed = is_composition(def);
            if states_tariff(def) && !composed {
                return Err(bad(UNBOUND_TARIFF));
            }
            let compiled = reg
                .compile(&def.id, &format!("={}", def.version))
                .map_err(bad)?;
            if composed {
                let lock = kernel_model_lock(&compiled, composed)?;
                publish_model(&mut tx, &t, &lock, composed).await?;
            }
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
            design_audits_passed: crate::glass_ops_quality::live_audits_passed(a, None).await,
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
    /// How many records of each kind the shop has; the lists above hold only the newest.
    totals: BTreeMap<&'static str, i64>,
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
    let mut tx = a.core.db.begin_read_snapshot().await?;
    let mut view = BusinessOverview {
        models: order_store::list_model_definitions(&mut tx, &t).await?,
        totals: listing::totals(&mut tx, &t, &h).await?,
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

pub(crate) fn load_builtin_profile(id: &str) -> Result<BusinessModelProfile> {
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

pub(crate) fn map_kernel_err(err: veyndo_kernel::traits::KernelError) -> Error {
    if let Some(request) = err.approval {
        return Error::needs_approval(err.message, json!(request));
    }
    match err.code.as_str() {
        "conflict" => conflict(&err.message),
        "unauthorized" | "forbidden" => Error(StatusCode::FORBIDDEN, err.message),
        "unauthenticated" => Error(StatusCode::UNAUTHORIZED, err.message),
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
        let _ = reg.register_valuation(Arc::new(SettledTaxValuation::new()));
        let _ = reg.register_effect_adapter(Arc::new(DeterministicEffectAdapter::new(
            "payout.webhook",
            "1.0.0",
        )));
        crate::glass_ops_psp::register(&mut reg);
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
    /// On the storefront route, the order whose agreement is meant.
    order_id: Option<String>,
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
    let actor = eis_access::merchant(
        &h,
        q.principal_id.as_deref(),
        q.role.as_deref(),
        "inspect_action_space",
    )?;
    let store = PgKernelStore::with_tx_provider(Arc::new(ScopedPoolTxProvider(a.core.db.clone())));
    let registry = host_kernel_registry();
    let _ = sync_and_collect_evaluators(&store, registry, &t)
        .await
        .map_err(map_kernel_err)?;
    let lock = host_project_lock_from_registry(registry);
    let scope = actor.scope(t);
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
    actor: eis_access::Actor,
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
        crate::auth::permit(h, eis_access::permission(canon))?;
    }
    if enforce_merchant_rbac {
        crate::glass_ops_psp::admit_effect_request(h, &args)?;
    }
    let scope = actor.scope(tenant_id.clone());
    // The kernel itself keeps a buyer to the obligations of the buyer side.
    if resolved_canon == Some("submit_attestation") && !is_storefront(&scope) {
        attestation_is_due(a, &tenant_id, &args).await?;
    }
    let lock = host_project_lock_from_registry(registry);
    let trace_tenant = tenant_id;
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
    let actor = eis_access::merchant(
        &h,
        req.principal_id.as_deref(),
        req.role.as_deref(),
        &req.verb,
    )?;
    let idem = resolve_idempotency_key(&h, req.idempotency_key.as_deref());
    let out = eis_execute_core(&a, &h, t, actor, &req.verb, req.args, idem, true).await?;
    Ok(Json(out))
}

async fn eis_query_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<EisExecuteReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let canon = normalize_eis_verb_name(&req.verb)
        .filter(|v| eis_access::reads(v))
        .ok_or_else(|| {
            Error(
                StatusCode::FORBIDDEN,
                "Read-only EIS query endpoint only permits read verbs".into(),
            )
        })?;
    let actor = eis_access::merchant(&h, req.principal_id.as_deref(), req.role.as_deref(), canon)?;
    let out = eis_execute_core(&a, &h, t, actor, canon, req.args, String::new(), true).await?;
    Ok(Json(out))
}

async fn eis_execute_verb_path_http(
    State(a): State<App>,
    h: RequestContext,
    Path(verb): Path<String>,
    Json(req): Json<EisVerbPathReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let actor = eis_access::merchant(&h, req.principal_id.as_deref(), req.role.as_deref(), &verb)?;
    let idem = resolve_idempotency_key(&h, req.idempotency_key.as_deref());
    let out = eis_execute_core(&a, &h, t, actor, &verb, req.args, idem, true).await?;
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
    let caller_principal = eis_access::merchant(&h, None, None, "setup")?.principal;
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
        let model_lock = opening::compile_blueprint(bp)?;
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
    if q.agreement_id.is_some() && q.order_id.is_some() {
        return Err(bad("Name either agreementId or orderId"));
    }
    let agreement = match &q.order_id {
        Some(order) => Some(eis_access::agreement_of(&a, &t, order).await?),
        None => q.agreement_id.filter(|id| !id.trim().is_empty()),
    };
    let claim = eis_access::Claim {
        principal: q.principal_id.as_deref(),
        verb: "inspect_action_space",
        subject: EisSubject {
            agreement: agreement.clone(),
            ..EisSubject::default()
        },
    };
    let actor = eis_access::storefront(&a, &h, &claim).await?;
    let store = PgKernelStore::with_tx_provider(Arc::new(ScopedPoolTxProvider(a.core.db.clone())));
    let registry = host_kernel_registry();
    let _ = sync_and_collect_evaluators(&store, registry, &t)
        .await
        .map_err(map_kernel_err)?;
    let lock = host_project_lock_from_registry(registry);
    let scope = actor.scope(t);
    let report = build_action_space_report(&store, registry, &lock, &scope, agreement.as_deref())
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
    if !BUYER_VERBS.contains(&canon) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            format!("Storefront buyer callers may not execute merchant verb '{canon}'"),
        ));
    }
    let claim = eis_access::Claim {
        principal: req.principal_id.as_deref(),
        verb: canon,
        subject: EisSubject::of(canon, &req.args),
    };
    let actor = eis_access::storefront(&a, &h, &claim).await?;
    let idem = resolve_idempotency_key(&h, req.idempotency_key.as_deref());
    let out = eis_execute_core(&a, &h, t, actor, &req.verb, req.args, idem, false).await?;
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
            principal_id: eis_access::own(h).into(),
            role: "merchant".into(),
            agreement: None,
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
                crate::auth::allowed(h, eis_access::permission(verb))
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

    let Ok(t) = tenant(h) else {
        return Ok(Vec::new());
    };
    let verbs = eis_access::offered_verbs(a, h).await?;
    if verbs.is_empty() {
        return Ok(Vec::new());
    }
    let evaluators =
        sync_and_collect_evaluators(&kernel_store_for_app(a), host_kernel_registry(), &t)
            .await
            .map_err(map_kernel_err)?;
    let active: Vec<_> = evaluators.iter().filter(|e| e.status == "active").collect();
    Ok(build_mcp_tools(&all_eis_verbs(), &active)
        .into_iter()
        .filter(|tool| {
            tool.get("name")
                .and_then(Value::as_str)
                .is_some_and(|name| {
                    verbs.contains(&normalize_eis_verb_name(name).unwrap_or("request_quote"))
                })
        })
        .collect())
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
        let actor = eis_access::merchant(h, None, None, name)?;
        return eis_execute_core(a, h, t, actor, name, input.clone(), effective_idem, true).await;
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
    if !BUYER_VERBS.contains(&canon) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            format!("Storefront buyer MCP caller cannot invoke '{canon}'"),
        ));
    }
    let claim = eis_access::Claim {
        principal: None,
        verb: canon,
        subject: EisSubject::of(canon, input),
    };
    let actor = eis_access::storefront(a, h, &claim).await?;
    eis_execute_core(a, h, t, actor, name, input.clone(), effective_idem, false).await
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
        "Advance a rental (handover, return_clean, claim_damage with damageMinor, close)",
    ),
    (
        "commerce.metering.record",
        "Ingest an idempotent metered usage event with deduplication on externalEventId",
    ),
    (
        "commerce.metering.rate",
        "Close a billing period of a subscription once with the tariff its agreement carries; the request states no price",
    ),
    (
        "commerce.splits.record",
        "Record a multi-party settlement split ledger entry in PostgreSQL",
    ),
    (
        "commerce.splits.release",
        "Release a party payout; the server allows it only while a verified payout provider is connected",
    ),
    (
        "commerce.splits.refund",
        "Record a proportional or party-targeted refund split against an order ledger",
    ),
    (
        "commerce.records.list",
        "List rentals, entitlements, reservations, pools, usage, splits or agreements in pages, filtered by business model, state or order, with the exact total and the steps this member can take on each record",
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
        "Mutating EIS verb: accept the other party's stored amendment by its proposal digest and apply it atomically",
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
        "Mutating EIS verb: close a billing period once with the agreement's own tariff and price rule; the request states no price",
    ),
    (
        "commerce.eis.approve_mandate_action",
        "Mutating EIS verb: approve once, as another person, the one action a refusal above a mandate threshold named",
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
        "commerce.reconcile" | "commerce.records.list" => "orders.read",
        "commerce.tasks.plan" => "settings.read",
        "commerce.tools.discover" => "apps.read",
        other if other.starts_with("commerce.eis.") => {
            let verb = normalize_eis_verb_name(other)?;
            eis_access::permission(verb)
        }
        _ => return None,
    })
}

/// The tariff a composition publishes for a line that charges for usage.
fn tariff_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "unit": {"type": "string", "minLength": 1, "description": "The metered unit, as the readings name it."},
            "currency": {"type": "string", "pattern": "^[A-Z]{3}$", "description": "The shop's own currency when left out."},
            "taxBasis": {"type": "string", "enum": ["net", "gross"], "description": "Whether the amounts include tax; gross when left out."},
            "baseMinor": {"type": "integer", "minimum": 0, "description": "Fee of every period in minor units."},
            "includedUnits": {"type": "integer", "minimum": 0},
            "minorPerUnit": {"type": "integer", "minimum": 0, "description": "Price of every unit beyond the included ones."},
            "capMinor": {"type": "integer", "minimum": 0, "description": "The most a period costs."}
        },
        "required": ["unit", "minorPerUnit"],
        "additionalProperties": false
    })
}

fn schema_core(name: &str) -> Option<Value> {
    Some(match name {
        "commerce.models.compile" => json!({
            "type": "object",
            "properties": {
                "rootId": {"type": "string", "minLength": 1},
                "versionReq": {"type": "string"},
                "composeProfiles":{"type":"array","maxItems":64,"items":{"type":"object","properties":{"id":{"type":"string"},"version":{"type":"string"},"products":{"type":"object","additionalProperties":{"type":"string"}},"tariffs":{"type":"object","description":"What metered usage costs per period, by the id of a line that charges for usage. Agreements on this version keep it.","additionalProperties":tariff_schema()},"billingPeriods":{"type":"object","description":"How often such a line is billed, by its id. The shop closes each period one day after its end; without it the merchant closes them.","additionalProperties":{"type":"string","enum":BillingInterval::ALL}},"resources":{"type":"array","items":{"type":"object","properties":{"lineId":{"type":"string"},"resourceKey":{"type":"string"}},"required":["lineId","resourceKey"]}}},"required":["id","version"]}},
                "relations":{"type":"array","maxItems":256,"description":"How the parts of the composition follow each other, by their ids. With depends_on the obligations of `to` become ready once every obligation of `from` is satisfied; parallel states that they do not wait for each other.","items":{"type":"object","properties":{"kind":{"type":"string","enum":["depends_on","parallel"]},"from":{"type":"string"},"to":{"type":"string"}},"required":["kind","from","to"],"additionalProperties":false}},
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
                "agreementId": {"type": "string", "minLength": 1, "description": "The agreement, or the order it belongs to."},
                "revision": {"type": "integer", "minimum": 1, "description": "The agreement's revision, or its settlementRevision when it has no revision of its own."},
                "obligation": {"type": "string", "minLength": 1, "description": "Node key or type of the obligation; the first ready one when left out."}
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
        "commerce.entitlements.transition" => json!({
            "type": "object",
            "properties": {
                "id": {"type": "string", "minLength": 1},
                "action": {"type": "string", "enum": ACCESS_STEPS},
                "revision": {"type": "integer", "minimum": 1},
                "newValidUntil": {"type": "integer", "description": "The new end of the access when it is renewed, in seconds since 1970."}
            },
            "required": ["id", "action", "revision"]
        }),
        "commerce.rentals.transition" => json!({
            "type": "object",
            "properties": {
                "id": {"type": "string", "minLength": 1},
                "action": {"type": "string", "enum": RENTAL_STEPS},
                "revision": {"type": "integer", "minimum": 1},
                "damageMinor": {"type": "integer", "minimum": 0, "description": "What claim_damage keeps of the deposit, in minor units."}
            },
            "required": ["id", "action", "revision"]
        }),
        "commerce.rentals.create" => json!({
            "type": "object",
            "properties": {
                "orderId": {"type": "string", "minLength": 1},
                "resourceKey": {"type": "string", "minLength": 1},
                "allocationId": {"type": "string"},
                "depositMinor": {"type": "integer", "minimum": 0},
                "startsAt": {"type": "integer"},
                "endsAt": {"type": "integer", "description": "When the rented thing is due back, in seconds since 1970."}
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
                "periodKey": {"type": "string", "minLength": 1, "description": "The period the readings were recorded for, such as 2027-01."},
                "approvalDigest": {"type": ["string", "null"], "description": "Digest a refusal above the approval threshold named, once another person approved it."}
            },
            "required": ["subscriptionId", "periodKey"],
            "additionalProperties": false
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
        "commerce.records.list" => listing::schema(),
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
                eis_access::own(h),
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
        "commerce.records.list" => listing::invoke(a, h, &t, v).await,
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

/// Paged lists of the records behind the business models.
fn records_router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/records/{kind}",
            &[("GET", "orders.read")],
            get(listing::records_http),
        )
        .secure_route(
            "/api/merchant/commerce/orders/{id}/obligations",
            &[("GET", "orders.read")],
            get(duties::obligations_http),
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
        .route("/store-api/account/commerce", get(buyer_commerce_http))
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
        .merge(records_router())
        .merge(surface_and_eis_router())
        .merge(crate::modular_commerce_v4::router())
        .merge(crate::glass_ops::router())
}

#[cfg(test)]
mod strangler_tests {
    use super::{
        SurfaceChannel, SurfacePlan, compile_surface_plan, load_builtin_profile,
        merge_contract_and_profile_plans,
    };

    #[test]
    fn dtc_retail_profile_and_blueprint_compile_via_algebra_compiler() {
        let profile = load_builtin_profile("dtc-retail").expect("dtc-retail userland profile");
        assert_eq!(profile.id, "dtc-retail");
        let blueprint = super::opening::retail_blueprint().expect("retail blueprint");
        let lock = super::opening::compile_blueprint(blueprint)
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
            attestations: vec![],
            agreed: Default::default(),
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
    /// Merchants compose through this path: every source parameter and every commitment field must
    /// survive the stored definition and change the digest that agreements are pinned to.
    #[test]
    fn composed_profiles_keep_every_parameter_and_commitment_field() {
        use super::*;
        use veyndo_host::profile::CommitmentSpec;

        /// The profile as storefront, Studio and agents read it back from the stored definition.
        fn stored(profiles: Vec<BusinessModelProfile>) -> BusinessModelProfile {
            let def = compose_definition("portfolio", "1.0.0", profiles).unwrap();
            let row = order_store::StoredModelDefinition {
                model_id: "portfolio".into(),
                version: "1.0.0".into(),
                compiled_digest: String::new(),
                definition: json!(def),
            };
            build_custom_profile_from_stored(&[row], "portfolio")
                .unwrap()
                .unwrap()
        }
        fn changed(value: &Value) -> Value {
            match value {
                Value::Bool(b) => json!(!b),
                Value::String(s) => json!(format!("{s} changed")),
                Value::Array(items) => {
                    let mut next = items.clone();
                    next.push(json!("added"));
                    json!(next)
                }
                other => panic!("add a changed value for {other}"),
            }
        }
        /// Each commitment field changed once, to another valid value.
        fn changed_lines(line: &CommitmentSpec) -> Vec<CommitmentSpec> {
            // A new field must be handled here to compile.
            let CommitmentSpec {
                line_id,
                commitment,
                charge,
                period,
                timing,
                resource_type,
                resource_key,
                requires_slot,
                tariff,
            } = line.clone();
            let other = |value: &str, a: &str, b: &str| if value == a { b } else { a }.to_string();
            let set = |v: Option<String>| Some(v.map_or("set".into(), |v| format!("{v} changed")));
            let with = |edit: &dyn Fn(&mut CommitmentSpec)| {
                let mut next = line.clone();
                edit(&mut next);
                next
            };
            vec![
                with(&|l| l.line_id = format!("{line_id}-changed")),
                with(&|l| l.commitment = other(&commitment, "deliver", "provide_service")),
                with(&|l| l.charge = other(&charge, "once", "milestone")),
                with(&|l| l.period = set(period.clone())),
                with(&|l| l.timing = set(timing.clone())),
                with(&|l| l.resource_type = other(&resource_type, "meter", "entitlement")),
                with(&|l| l.resource_key = set(resource_key.clone())),
                with(&|l| l.requires_slot = !requires_slot),
                with(&|l| {
                    l.charge = "usage".into();
                    l.tariff = Some(match &tariff {
                        Some(stated) => json!({ "changed": stated }),
                        None => json!({ "minorPerUnit": 1 }),
                    });
                }),
            ]
        }

        let models = builtin_catalog().unwrap();
        assert_eq!(models.len(), 13);
        for model in models {
            let partner = models.iter().find(|m| m.id != model.id).unwrap();
            let compose = |m: &BusinessModelProfile| stored(vec![m.clone(), partner.clone()]);
            let digest = |p: &BusinessModelProfile| p.parameters["compiledDigest"].to_string();
            let mut digests = BTreeSet::from([digest(&compose(model))]);
            for (key, value) in &model.parameters {
                let mut next = model.clone();
                next.parameters.insert(key.clone(), changed(value));
                let read = compose(&next);
                assert_eq!(
                    read.parameters["composedOf"][&model.id]["parameters"],
                    json!(next.parameters),
                    "{} {key}",
                    model.id
                );
                assert!(digests.insert(digest(&read)), "{} {key}", model.id);
            }
            assert!(!model.commitments.is_empty(), "{}", model.id);
            for (i, line) in model.commitments.iter().enumerate() {
                for mut expected in changed_lines(line) {
                    let mut next = model.clone();
                    next.commitments[i] = expected.clone();
                    let read = compose(&next);
                    // The composition only prefixes the line and names the capacity it books.
                    expected.line_id = format!("{}:{}", model.id, expected.line_id);
                    if expected.resource_type == "capacity_window" {
                        expected.resource_key.get_or_insert(model.id.clone());
                    }
                    assert!(
                        read.commitments.contains(&expected),
                        "{} lost {expected:?}",
                        model.id
                    );
                    assert!(digests.insert(digest(&read)), "{expected:?}");
                }
            }
        }
    }
}
