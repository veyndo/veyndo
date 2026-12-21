//! Bidirectional bridge mapping real native App Manifests (`veyndo_app_model::manifest::Manifest`) to host `CapabilityContract`s (V5 INV1/INV2) without inventing fake transitions or hiding gaps.
use crate::auth::SecureRoutes;
use crate::foundation::{App, merchant};
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_model::Action;
use veyndo_app_model::manifest::Manifest;
use veyndo_core::{Error, RequestContext, Result, bad};
use veyndo_host::capability_contract::{
    CapabilityContract, CapabilityTestSuite, CompensationContract, ContractExample, CostModel,
    RuntimeKind, StateTransition, UiRequirements,
};
use veyndo_host::module::CompositionRing;
use veyndo_host::tasks::SurfaceChannel;

/// Honest conversion report for one real app manifest, separating validated contracts from declared gaps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestContractReport {
    pub app_id: String,
    pub version: String,
    pub runtime: String,
    pub substrate: String,
    pub ring: String,
    #[serde(default)]
    pub active: bool,
    pub permissions: Vec<String>,
    pub events: Vec<String>,
    pub surfaces: Vec<String>,
    pub contracts: Vec<CapabilityContract>,
    pub unmapped_gaps: Vec<String>,
}

/// Cross-app capability inventory for a tenant (V5 INV2), surfacing duplicate capability providers and substrate breakdown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityInventoryReport {
    pub apps: Vec<ManifestContractReport>,
    pub duplicate_capabilities: BTreeMap<String, Vec<String>>,
    pub substrate_counts: BTreeMap<String, usize>,
    pub total_contracts: usize,
    pub total_gaps: usize,
}

/// Machine-readable overview uniting tenant app contracts and native Rust operations (V5 INV2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemOperationsIndex {
    pub inventory: CapabilityInventoryReport,
    pub native_operations_count: usize,
    pub native_operations: Vec<Value>,
}

/// Classify a manifest into one of the four V5 extension substrates (`declarative`, `wasm`, `service`, `native`).
pub fn classify_substrate(manifest: &Manifest) -> &'static str {
    if manifest.runtime == "service" {
        "service"
    } else if manifest.runtime == "wasm"
        || manifest
            .configuration
            .as_ref()
            .is_some_and(|c| !c.wasm_source.trim().is_empty())
    {
        "wasm"
    } else {
        "declarative"
    }
}

fn normalized_locales(
    name: &std::collections::HashMap<String, String>,
    intent: Option<&std::collections::HashMap<String, String>>,
) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut out: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for (raw_key, title) in name {
        if title.trim().is_empty() {
            continue;
        }
        let base = raw_key
            .split('-')
            .next()
            .unwrap_or(raw_key)
            .to_ascii_lowercase();
        let entry = out.entry(base.clone()).or_default();
        entry.entry("title".into()).or_insert_with(|| title.clone());
        if let Some(intent_map) = intent
            && let Some(desc) = intent_map
                .get(raw_key)
                .or_else(|| intent_map.get(&base))
                .filter(|s| !s.trim().is_empty())
        {
            entry
                .entry("description".into())
                .or_insert_with(|| desc.clone());
        }
    }
    out
}

fn map_runtime(runtime: &str, gaps: &mut Vec<String>) -> RuntimeKind {
    match runtime {
        "service" => RuntimeKind::ExternalAdapter,
        "declarative" | "wasm" => RuntimeKind::WasmComponent,
        other => {
            gaps.push(format!("unsupported_runtime:{other}"));
            RuntimeKind::ExternalAdapter
        }
    }
}

fn derive_channels(manifest: &Manifest, gaps: &mut Vec<String>) -> Vec<SurfaceChannel> {
    let mut set = BTreeSet::new();
    for surface in &manifest.surfaces {
        let loc = surface.location.as_str();
        if loc == "admin.assistant" || loc == "storefront.assistant" {
            set.insert(SurfaceChannel::Agent);
        } else if loc.starts_with("admin.") {
            set.insert(SurfaceChannel::Admin);
        } else if loc.starts_with("storefront.") || loc.starts_with("product.") {
            set.insert(SurfaceChannel::Storefront);
        } else {
            set.insert(SurfaceChannel::Embed);
        }
    }
    for slot in &manifest.slots {
        if slot.location.starts_with("admin.") {
            set.insert(SurfaceChannel::Admin);
        } else {
            set.insert(SurfaceChannel::Storefront);
        }
    }
    if set.is_empty() {
        gaps.push("no_declared_surface".into());
        set.insert(SurfaceChannel::Admin);
    }
    set.into_iter().collect()
}

fn primary_function(manifest: &Manifest) -> String {
    manifest
        .capability
        .as_ref()
        .and_then(|c| c.intent.get("en").or_else(|| c.intent.values().next()))
        .cloned()
        .or_else(|| {
            manifest
                .name
                .get("en")
                .or_else(|| manifest.name.values().next())
                .cloned()
        })
        .unwrap_or_else(|| manifest.id.clone())
}

fn collect_tests(manifest: &Manifest, gaps: &mut Vec<String>) -> CapabilityTestSuite {
    let mut invariants = Vec::new();
    let mut examples = Vec::new();
    if let Some(cap) = &manifest.capability {
        for assumption in &cap.assumptions {
            if let Some(text) = assumption.get("en").or_else(|| assumption.values().next())
                && !text.trim().is_empty()
            {
                invariants.push(text.clone());
            }
        }
        for ex in &cap.examples {
            examples.push(ContractExample {
                name: ex.id.clone(),
                input: ex.context.clone(),
                expected_output: json!({
                    "accepted": ex.expected.accepted,
                    "reasonCode": ex.expected.reason_code,
                    "adjustmentMinor": ex.expected.adjustment.minor,
                    "currency": ex.expected.adjustment.currency,
                }),
            });
        }
    }
    if !manifest.permissions.is_empty() {
        invariants.push(format!(
            "requires declared permissions: {}",
            manifest.permissions.join(", ")
        ));
    }
    if examples.is_empty() {
        gaps.push("missing_executable_examples".into());
    }
    if invariants.is_empty() {
        gaps.push("missing_invariants".into());
    }
    CapabilityTestSuite {
        invariants,
        examples,
    }
}

fn record_missing_locales(
    locales: &BTreeMap<String, BTreeMap<String, String>>,
    gaps: &mut Vec<String>,
) {
    for req in ["en", "de", "es"] {
        if !locales.contains_key(req) {
            gaps.push(format!("missing_locale:{req}"));
        }
    }
}

fn build_lifecycle_contracts(
    manifest: &Manifest,
    runtime: RuntimeKind,
    channels: &[SurfaceChannel],
    base_locales: &BTreeMap<String, BTreeMap<String, String>>,
    tests: &CapabilityTestSuite,
    gaps: &mut Vec<String>,
) -> Vec<CapabilityContract> {
    let mut out = Vec::new();
    for lc in &manifest.lifecycles {
        let mut states_set: BTreeSet<String> = lc.states.iter().map(|s| s.id.clone()).collect();
        for tr in &lc.transitions {
            states_set.insert(tr.from.clone());
            states_set.insert(tr.to.clone());
        }
        let initial_state = lc
            .transitions
            .first()
            .map(|t| t.from.clone())
            .or_else(|| states_set.iter().next().cloned())
            .unwrap_or_default();
        let transitions: Vec<StateTransition> = lc
            .transitions
            .iter()
            .map(|tr| StateTransition {
                action: tr.id.clone(),
                operation: format!("app.{}.{}.{}", manifest.id, lc.object, tr.id),
                label_key: "title".into(),
                from_states: vec![tr.from.clone()],
                to_state: tr.to.clone(),
                requires_approval: !tr.required_permissions.is_empty(),
            })
            .collect();
        let cap_id = format!("app.{}.lifecycle.{}", manifest.id, lc.object);
        let contract = CapabilityContract {
            id: cap_id.clone(),
            version: manifest.version.clone(),
            provider_id: manifest.id.clone(),
            runtime,
            ring: CompositionRing::Verticals.label().into(),
            function: format!("Extend {} lifecycle ({})", lc.object, manifest.id),
            eis_verb: None,
            inputs: json!({"type": "object", "properties": {"id": {"type": "string"}}}),
            outputs: json!({"type": "object", "properties": {"state": {"type": "string"}}}),
            preconditions: manifest
                .permissions
                .iter()
                .map(|p| format!("permission:{p}"))
                .collect(),
            states: states_set.into_iter().collect(),
            initial_state,
            transitions,
            permissions: manifest.permissions.clone(),
            dependencies: vec![],
            ui_requirements: UiRequirements {
                channels: channels.to_vec(),
                pattern: "lifecycle_timeline".into(),
                required_controls: vec![],
                locales: base_locales.clone(),
            },
            events: manifest.events.clone(),
            compensation: CompensationContract {
                supported: false,
                action: None,
                from_states: vec![],
                to_state: None,
                side_effects: vec![],
            },
            cost_model: CostModel {
                compute_class: "low".into(),
                estimated_latency_ms: 25,
                external_fee_mode: "none".into(),
            },
            tests: tests.clone(),
        };
        match contract.validate() {
            Ok(()) => out.push(contract),
            Err(err) => gaps.push(format!("validation_failed:{cap_id}:{err}")),
        }
    }
    out
}

fn build_action_contracts(
    manifest: &Manifest,
    runtime: RuntimeKind,
    channels: &[SurfaceChannel],
    base_locales: &BTreeMap<String, BTreeMap<String, String>>,
    tests: &CapabilityTestSuite,
    gaps: &mut Vec<String>,
) -> Vec<CapabilityContract> {
    let mut out = Vec::with_capacity(manifest.actions.len());
    for act in &manifest.actions {
        let mut perms: BTreeSet<String> = manifest.permissions.iter().cloned().collect();
        for p in &act.required_permissions {
            perms.insert(p.clone());
        }
        if let Some(p) = &act.permission {
            perms.insert(p.clone());
        }
        let cap_id = format!("app.{}.{}", manifest.id, act.name);
        let function = if act.description.trim().is_empty() {
            primary_function(manifest)
        } else {
            act.description.clone()
        };
        let outputs = act
            .output_schema
            .clone()
            .unwrap_or_else(|| json!({"type": "object"}));
        let contract = CapabilityContract {
            id: cap_id.clone(),
            version: manifest.version.clone(),
            provider_id: manifest.id.clone(),
            runtime,
            ring: CompositionRing::Verticals.label().into(),
            function,
            eis_verb: None,
            inputs: act.input_schema.clone(),
            outputs,
            preconditions: perms.iter().map(|p| format!("permission:{p}")).collect(),
            states: vec!["ready".into(), "executed".into()],
            initial_state: "ready".into(),
            transitions: vec![StateTransition {
                action: act.name.clone(),
                operation: cap_id.clone(),
                label_key: "title".into(),
                from_states: vec!["ready".into()],
                to_state: "executed".into(),
                requires_approval: !act.read_only && !act.public,
            }],
            permissions: perms.into_iter().collect(),
            dependencies: vec![],
            ui_requirements: UiRequirements {
                channels: channels.to_vec(),
                pattern: manifest
                    .category
                    .clone()
                    .unwrap_or_else(|| "process".into()),
                required_controls: vec![],
                locales: base_locales.clone(),
            },
            events: manifest.events.clone(),
            compensation: CompensationContract {
                supported: false,
                action: None,
                from_states: vec![],
                to_state: None,
                side_effects: vec![],
            },
            cost_model: CostModel {
                compute_class: if runtime == RuntimeKind::ExternalAdapter {
                    "external".into()
                } else {
                    "low".into()
                },
                estimated_latency_ms: if runtime == RuntimeKind::ExternalAdapter {
                    120
                } else {
                    25
                },
                external_fee_mode: if manifest.payment_provider.is_some() {
                    "provider".into()
                } else {
                    "none".into()
                },
            },
            tests: tests.clone(),
        };
        match contract.validate() {
            Ok(()) => out.push(contract),
            Err(err) => gaps.push(format!("validation_failed:{cap_id}:{err}")),
        }
    }
    out
}

fn build_entity_workflow_contracts(
    manifest: &Manifest,
    runtime: RuntimeKind,
    channels: &[SurfaceChannel],
    base_locales: &BTreeMap<String, BTreeMap<String, String>>,
    tests: &CapabilityTestSuite,
    gaps: &mut Vec<String>,
) -> Vec<CapabilityContract> {
    let mut out = Vec::new();
    for entity in &manifest.entities {
        let Some(wf) = &entity.workflow else {
            continue;
        };
        let mut states_set = BTreeSet::new();
        states_set.insert(wf.initial.clone());
        let mut transitions = Vec::with_capacity(wf.transitions.len());
        for tr in &wf.transitions {
            states_set.insert(tr.from.clone());
            states_set.insert(tr.to.clone());
            let action = format!("{}_to_{}", tr.from, tr.to);
            transitions.push(StateTransition {
                operation: format!("app.{}.workflow.{}.{}", manifest.id, entity.name, action),
                action,
                label_key: "title".into(),
                from_states: vec![tr.from.clone()],
                to_state: tr.to.clone(),
                requires_approval: false,
            });
        }
        let mut wf_tests = tests.clone();
        if !wf.immutable_fields.is_empty() {
            wf_tests.invariants.push(format!(
                "immutable fields on {}: {}",
                entity.name,
                wf.immutable_fields.join(", ")
            ));
        }
        let cap_id = format!("app.{}.workflow.{}", manifest.id, entity.name);
        let contract = CapabilityContract {
            id: cap_id.clone(),
            version: manifest.version.clone(),
            provider_id: manifest.id.clone(),
            runtime,
            ring: CompositionRing::Verticals.label().into(),
            function: format!("Entity {} workflow ({})", entity.name, manifest.id),
            eis_verb: None,
            inputs: json!({
                "type": "object",
                "properties": {
                    "id": {"type": "string"},
                    "statusField": {"type": "string", "const": wf.field}
                }
            }),
            outputs: json!({
                "type": "object",
                "properties": {
                    "state": {"type": "string"}
                }
            }),
            preconditions: manifest
                .permissions
                .iter()
                .map(|p| format!("permission:{p}"))
                .collect(),
            states: states_set.into_iter().collect(),
            initial_state: wf.initial.clone(),
            transitions,
            permissions: manifest.permissions.clone(),
            dependencies: vec![],
            ui_requirements: UiRequirements {
                channels: channels.to_vec(),
                pattern: "lifecycle_timeline".into(),
                required_controls: vec![],
                locales: base_locales.clone(),
            },
            events: manifest.events.clone(),
            compensation: CompensationContract {
                supported: false,
                action: None,
                from_states: vec![],
                to_state: None,
                side_effects: vec![],
            },
            cost_model: CostModel {
                compute_class: "low".into(),
                estimated_latency_ms: 25,
                external_fee_mode: "none".into(),
            },
            tests: wf_tests,
        };
        match contract.validate() {
            Ok(()) => out.push(contract),
            Err(err) => gaps.push(format!("validation_failed:{cap_id}:{err}")),
        }
    }
    out
}

/// Map one real native App `Manifest` and its activation state into atomic validated `CapabilityContract`s while reporting every gap explicitly.
pub fn manifest_to_capability_report_with_state(
    manifest: &Manifest,
    active: bool,
) -> ManifestContractReport {
    let mut gaps = Vec::new();
    let runtime = map_runtime(&manifest.runtime, &mut gaps);
    let locales = normalized_locales(
        &manifest.name,
        manifest.capability.as_ref().map(|c| &c.intent),
    );
    record_missing_locales(&locales, &mut gaps);
    let channels = derive_channels(manifest, &mut gaps);
    let tests = collect_tests(manifest, &mut gaps);
    let mut contracts =
        build_lifecycle_contracts(manifest, runtime, &channels, &locales, &tests, &mut gaps);
    contracts.extend(build_entity_workflow_contracts(
        manifest, runtime, &channels, &locales, &tests, &mut gaps,
    ));
    contracts.extend(build_action_contracts(
        manifest, runtime, &channels, &locales, &tests, &mut gaps,
    ));
    let has_workflow = manifest.entities.iter().any(|e| e.workflow.is_some());
    if manifest.lifecycles.is_empty() && manifest.actions.is_empty() && !has_workflow {
        gaps.push("no_actions_or_lifecycles_declared".into());
    }
    ManifestContractReport {
        app_id: manifest.id.clone(),
        version: manifest.version.clone(),
        runtime: manifest.runtime.clone(),
        substrate: classify_substrate(manifest).into(),
        ring: CompositionRing::Verticals.label().into(),
        active,
        permissions: manifest.permissions.clone(),
        events: manifest.events.clone(),
        surfaces: manifest
            .surfaces
            .iter()
            .map(|s| format!("{}:{}", s.location, s.id))
            .collect(),
        contracts,
        unmapped_gaps: gaps,
    }
}

/// Reverse direction: project a validated `CapabilityContract` into a Visual App Studio `Action` definition.
pub fn contract_to_manifest_action(
    contract: &CapabilityContract,
) -> std::result::Result<Action, String> {
    contract.validate()?;
    let first = contract
        .transitions
        .first()
        .ok_or_else(|| format!("contract '{}' has no transitions", contract.id))?;
    Ok(Action {
        name: first.action.clone(),
        description: contract.function.clone(),
        handler: if contract.runtime == RuntimeKind::ExternalAdapter {
            "service".into()
        } else {
            "declarative".into()
        },
        entity: None,
        input_schema: contract.inputs.clone(),
        output_schema: Some(contract.outputs.clone()),
        public: false,
        read_only: false,
        flow_allowed: true,
        permission: contract.permissions.first().cloned(),
        required_permissions: contract.permissions.clone(),
        mcp: Some(true),
    })
}

/// Preserve merchant-customized action fields when re-projecting a contract action into Visual App Studio (V5 APP3).
pub fn merge_action_preserving_human_edits(
    existing: &Action,
    incoming: &Action,
) -> (Action, Vec<String>) {
    let mut merged = incoming.clone();
    let mut preserved = Vec::new();
    if !existing.description.trim().is_empty() && existing.description != incoming.description {
        merged.description = existing.description.clone();
        preserved.push("description".into());
    }
    if existing.permission.is_some() && existing.permission != incoming.permission {
        merged.permission = existing.permission.clone();
        preserved.push("permission".into());
    }
    if !existing.required_permissions.is_empty()
        && existing.required_permissions != incoming.required_permissions
    {
        merged.required_permissions = existing.required_permissions.clone();
        preserved.push("requiredPermissions".into());
    }
    if existing.read_only != incoming.read_only {
        merged.read_only = existing.read_only;
        preserved.push("readOnly".into());
    }
    if existing.public != incoming.public {
        merged.public = existing.public;
        preserved.push("public".into());
    }
    if existing.flow_allowed != incoming.flow_allowed {
        merged.flow_allowed = existing.flow_allowed;
        preserved.push("flowAllowed".into());
    }
    if existing.mcp.is_some() && existing.mcp != incoming.mcp {
        merged.mcp = existing.mcp;
        preserved.push("mcp".into());
    }
    (merged, preserved)
}

/// Build a cross-app capability inventory preserving activation state, substrate counts and duplicate capability IDs.
pub fn build_inventory_with_state(manifests: &[(Manifest, bool)]) -> CapabilityInventoryReport {
    let mut apps = Vec::with_capacity(manifests.len());
    let mut owners: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut substrate_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut total_contracts = 0usize;
    let mut total_gaps = 0usize;
    for (manifest, active) in manifests {
        let report = manifest_to_capability_report_with_state(manifest, *active);
        *substrate_counts
            .entry(report.substrate.clone())
            .or_insert(0) += 1;
        total_contracts += report.contracts.len();
        total_gaps += report.unmapped_gaps.len();
        for c in &report.contracts {
            owners
                .entry(c.id.clone())
                .or_default()
                .push(report.app_id.clone());
        }
        apps.push(report);
    }
    let duplicate_capabilities = owners
        .into_iter()
        .filter(|(_, app_ids)| app_ids.len() > 1)
        .collect();
    CapabilityInventoryReport {
        apps,
        duplicate_capabilities,
        substrate_counts,
        total_contracts,
        total_gaps,
    }
}

/// Build the unified tenant system index from live installed app manifests and native Rust `OPERATIONS`.
pub fn build_system_index(manifests: &[(Manifest, bool)]) -> SystemOperationsIndex {
    let inventory = build_inventory_with_state(manifests);
    let native_operations: Vec<Value> = crate::capabilities::OPERATIONS
        .iter()
        .map(|op| op.description())
        .collect();
    let native_operations_count = native_operations.len();
    SystemOperationsIndex {
        inventory,
        native_operations_count,
        native_operations,
    }
}

/// Build a cross-app capability inventory assuming all provided manifests are active.
pub fn build_inventory(manifests: &[Manifest]) -> CapabilityInventoryReport {
    let entries: Vec<(Manifest, bool)> = manifests.iter().cloned().map(|m| (m, true)).collect();
    build_inventory_with_state(&entries)
}

/// Exclude inactive apps so runtime planning only considers enabled tenant packages.
pub fn filter_active_manifests(entries: Vec<(Manifest, bool)>) -> Vec<Manifest> {
    entries
        .into_iter()
        .filter_map(|(manifest, active)| active.then_some(manifest))
        .collect()
}

pub(crate) async fn load_all_tenant_manifests(a: &App, t: &str) -> Result<Vec<(Manifest, bool)>> {
    let rows = veyndo_app_platform::store::app_host_reads::packages(a, t).await?;
    let mut manifests = Vec::new();
    for row in rows {
        let active = row.get("active").and_then(Value::as_bool).unwrap_or(false);
        if let Some(raw) = row.get("manifest") {
            let m: Manifest = serde_json::from_value(raw.clone())
                .map_err(|e| bad(format!("invalid installed app manifest: {e}")))?;
            manifests.push((m, active));
        }
    }
    Ok(manifests)
}

/// Match identifiers and descriptions locally. Only structured contract facts
/// enter the prompt, never free-form instructions from an installed manifest.
fn planner_matches(
    index: &SystemOperationsIndex,
    query: &str,
    allowed: impl Fn(&str) -> bool,
) -> Vec<Value> {
    fn terms(text: &str) -> BTreeSet<String> {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|s| s.chars().count() > 2)
            .map(str::to_lowercase)
            .collect()
    }
    let wanted = terms(query);
    let mut ranked = Vec::new();
    let mut add = |id: &str, description: &str, facts: Value| {
        let tokens = terms(&format!("{id} {description}"));
        let score =
            wanted.intersection(&tokens).count() + 3 * wanted.intersection(&terms(id)).count();
        if score > 0 {
            ranked.push((std::cmp::Reverse(score), id.to_owned(), facts));
        }
    };
    for app in index.inventory.apps.iter().filter(|app| app.active) {
        for c in &app.contracts {
            if c.permissions.iter().all(|p| allowed(p)) {
                add(
                    &c.id,
                    &c.function,
                    json!({"capability":c.id,"provider":app.app_id,"version":c.version,"requires":c.dependencies,"permissions":c.permissions,"operations":c.transitions.iter().map(|t|&t.operation).collect::<BTreeSet<_>>()}),
                );
            }
        }
    }
    for op in &index.native_operations {
        if let (Some(name), Some(description)) = (
            op.get("name").and_then(Value::as_str),
            op.get("description").and_then(Value::as_str),
        ) {
            add(
                name,
                description,
                json!({"operation":name,"provider":"native"}),
            );
        }
    }
    ranked.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    let mut remaining = 1650usize;
    ranked
        .into_iter()
        .map(|(_, _, facts)| facts)
        .filter(|facts| {
            if let Some(left) = remaining.checked_sub(facts.to_string().len() + 1) {
                remaining = left;
                true
            } else {
                false
            }
        })
        .take(8)
        .collect()
}

/// Tenant-scoped, permission-filtered architecture facts for this planning turn.
pub async fn system_index_summary_for_planner(
    a: &App,
    t: &str,
    h: &RequestContext,
    query: &str,
) -> Result<Value> {
    let manifests = load_active_tenant_manifests(a, t).await?;
    let mut index = build_system_index(
        &manifests
            .iter()
            .cloned()
            .map(|m| (m, true))
            .collect::<Vec<_>>(),
    );
    index.native_operations = crate::capabilities::OPERATIONS
        .iter()
        .filter(|op| op.admitted(a, h))
        .map(|op| op.description())
        .collect();
    Ok(
        json!({"nativeOperationsCount":index.native_operations.len(),"totalContracts":index.inventory.total_contracts,"totalGaps":index.inventory.total_gaps,"matches":planner_matches(&index,query,|p|crate::auth::allowed(h,p))}),
    )
}

pub(crate) async fn load_active_tenant_manifests(a: &App, t: &str) -> Result<Vec<Manifest>> {
    Ok(filter_active_manifests(
        load_all_tenant_manifests(a, t).await?,
    ))
}

async fn capability_inventory_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let manifests = load_all_tenant_manifests(&a, &t).await?;
    let report = build_inventory_with_state(&manifests);
    Ok(Json(
        serde_json::to_value(report).map_err(|e| bad(e.to_string()))?,
    ))
}

async fn app_capability_contracts_http(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let manifests = load_all_tenant_manifests(&a, &t).await?;
    let (manifest, active) = manifests
        .into_iter()
        .find(|(m, _)| m.id == id)
        .ok_or_else(|| {
            Error(
                axum::http::StatusCode::NOT_FOUND,
                "App not installed".into(),
            )
        })?;
    let report = manifest_to_capability_report_with_state(&manifest, active);
    Ok(Json(
        serde_json::to_value(report).map_err(|e| bad(e.to_string()))?,
    ))
}

async fn contract_to_manifest_action_http(
    State(a): State<App>,
    h: RequestContext,
    Json(contract): Json<CapabilityContract>,
) -> Result<Json<Value>> {
    let _t = merchant(&a, &h)?;
    let action = contract_to_manifest_action(&contract).map_err(bad)?;
    Ok(Json(json!({
        "action": action,
        "capabilityId": contract.id,
        "version": contract.version,
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MergeContractActionReq {
    contract: CapabilityContract,
    existing_action: Action,
}

async fn system_index_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let manifests = load_all_tenant_manifests(&a, &t).await?;
    let index = build_system_index(&manifests);
    Ok(Json(
        serde_json::to_value(index).map_err(|e| bad(e.to_string()))?,
    ))
}

async fn merge_contract_action_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<MergeContractActionReq>,
) -> Result<Json<Value>> {
    let _t = merchant(&a, &h)?;
    let incoming = contract_to_manifest_action(&req.contract).map_err(bad)?;
    let (action, preserved_fields) =
        merge_action_preserving_human_edits(&req.existing_action, &incoming);
    Ok(Json(json!({
        "action": action,
        "preservedFields": preserved_fields,
        "capabilityId": req.contract.id,
        "version": req.contract.version,
    })))
}

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/apps/capability-inventory",
            &[("GET", "apps.read")],
            get(capability_inventory_http),
        )
        .secure_route(
            "/api/apps/system-index",
            &[("GET", "apps.read")],
            get(system_index_http),
        )
        .secure_route(
            "/api/apps/capability-contracts/to-manifest-action",
            &[("POST", "apps.manage")],
            post(contract_to_manifest_action_http),
        )
        .secure_route(
            "/api/apps/capability-contracts/merge-action",
            &[("POST", "apps.manage")],
            post(merge_contract_action_http),
        )
        .secure_route(
            "/api/apps/{id}/capability-contracts",
            &[("GET", "apps.read")],
            get(app_capability_contracts_http),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    #[test]
    fn inv1_maps_all_40_real_app_manifests_and_flags_gaps_honestly() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("extensions/apps");
        let mut manifests = Vec::new();
        for entry in fs::read_dir(&dir).unwrap() {
            let p = entry.unwrap().path().join("manifest.json");
            if p.is_file() {
                let raw = fs::read_to_string(&p).unwrap();
                let m: Manifest = serde_json::from_str(&raw)
                    .unwrap_or_else(|e| panic!("failed to parse {}: {e}", p.display()));
                manifests.push(m);
            }
        }
        assert!(manifests.len() >= 35, "got {}", manifests.len());
        let inv = build_inventory(&manifests);
        assert!(inv.total_contracts >= 100, "got {}", inv.total_contracts);

        let erp = inv
            .apps
            .iter()
            .find(|a| a.app_id == "erp_handoff")
            .expect("erp_handoff present");
        assert_eq!(erp.contracts.len(), 5);
        assert!(
            erp.contracts
                .iter()
                .all(|c| c.id.starts_with("app.erp_handoff."))
        );

        // Reverse direction works on a real converted manifest contract (furniture_configurator).
        let furn = inv
            .apps
            .iter()
            .find(|a| a.app_id == "furniture_configurator")
            .expect("furniture_configurator present");
        assert_eq!(furn.contracts.len(), 4);
        let action = contract_to_manifest_action(&furn.contracts[0]).unwrap();
        assert!(action.mcp == Some(true));
        assert_eq!(action.input_schema["type"], "object");

        // Negative control: empty app manifest (paypal has 0 actions/lifecycles) emits an honest gap, never a fake contract.
        let paypal = inv.apps.iter().find(|a| a.app_id == "paypal").unwrap();
        assert!(paypal.contracts.is_empty());
        assert!(
            paypal
                .unmapped_gaps
                .iter()
                .any(|g| g == "no_actions_or_lifecycles_declared")
        );

        // Real BCP-47 locale normalization (production_review uses en-GB / de-DE / fr-FR / es-ES).
        let prod_rev = inv
            .apps
            .iter()
            .find(|a| a.app_id == "production_review")
            .unwrap();
        assert_eq!(prod_rev.contracts.len(), 2);
        assert!(
            !prod_rev
                .unmapped_gaps
                .iter()
                .any(|g| g.starts_with("missing_locale:"))
        );

        // Real entity.workflow mapping (returns_workspace entries workflow + immutable order_id invariant).
        let returns = inv
            .apps
            .iter()
            .find(|a| a.app_id == "returns_workspace")
            .expect("returns_workspace present");
        let wf = returns
            .contracts
            .iter()
            .find(|c| c.id == "app.returns_workspace.workflow.entries")
            .expect("workflow contract emitted");
        assert_eq!(wf.initial_state, "new");
        assert_eq!(wf.transitions.len(), 4);
        assert!(wf.tests.invariants.iter().any(|i| i.contains("order_id")));
    }

    #[test]
    fn inv1_negative_controls_missing_locale_inactive_and_duplicate_detection() {
        let mut missing_es: Manifest = serde_json::from_str(include_str!(
            "../../extensions/apps/order-alerts/manifest.json"
        ))
        .unwrap();
        missing_es.name.remove("es");
        let report = manifest_to_capability_report_with_state(&missing_es, true);
        assert!(report.contracts.is_empty());
        assert!(
            report
                .unmapped_gaps
                .iter()
                .any(|g| g == "missing_locale:es")
        );

        let a: Manifest = serde_json::from_str(include_str!(
            "../../extensions/apps/order-alerts/manifest.json"
        ))
        .unwrap();
        let inv = build_inventory(&[a.clone(), a.clone()]);
        assert!(
            inv.duplicate_capabilities
                .contains_key("app.order_alerts.support_received")
        );

        let active_only = filter_active_manifests(vec![(a.clone(), true), (a, false)]);
        assert_eq!(active_only.len(), 1);
    }

    #[test]
    fn inv2_and_app3_system_index_substrates_and_human_edit_merge() {
        let erp: Manifest = serde_json::from_str(include_str!(
            "../../extensions/apps/erp-handoff/manifest.json"
        ))
        .unwrap();
        let alerts: Manifest = serde_json::from_str(include_str!(
            "../../extensions/apps/order-alerts/manifest.json"
        ))
        .unwrap();
        let mut sample = build_system_index(&[(erp.clone(), true), (alerts.clone(), false)]);
        sample.native_operations.clear();
        let contract = &sample
            .inventory
            .apps
            .iter()
            .find(|app| app.active)
            .unwrap()
            .contracts[0];
        let query = format!("{} order alerts", contract.id);
        let matches = planner_matches(&sample, &query, |_| true);
        assert!(matches.iter().any(|v| v["capability"] == contract.id));
        assert!(matches.iter().all(|v| v["provider"] == erp.id));
        assert!(
            planner_matches(&sample, &query, |_| false)
                .iter()
                .all(|v| v["permissions"] == json!([]))
        );
        assert!(planner_matches(&sample, "", |_| true).is_empty());
        assert_eq!(classify_substrate(&erp), "service");
        assert_eq!(classify_substrate(&alerts), "declarative");

        let index = build_system_index(&[(erp, true), (alerts.clone(), true)]);
        assert!(
            index.native_operations_count > 100,
            "got {}",
            index.native_operations_count
        );
        assert_eq!(index.inventory.substrate_counts.get("service"), Some(&1));
        assert_eq!(
            index.inventory.substrate_counts.get("declarative"),
            Some(&1)
        );

        let report = manifest_to_capability_report_with_state(&alerts, true);
        let incoming = contract_to_manifest_action(&report.contracts[0]).unwrap();
        let mut human_edited = incoming.clone();
        human_edited.description = "Merchant custom wording".into();
        human_edited.permission = Some("orders.manage".into());
        human_edited.read_only = true;
        let (merged, preserved) = merge_action_preserving_human_edits(&human_edited, &incoming);
        assert_eq!(merged.description, "Merchant custom wording");
        assert_eq!(merged.permission.as_deref(), Some("orders.manage"));
        assert!(merged.read_only);
        assert!(preserved.contains(&"description".to_string()));
        assert!(preserved.contains(&"permission".to_string()));
        assert!(preserved.contains(&"readOnly".to_string()));
    }
}
