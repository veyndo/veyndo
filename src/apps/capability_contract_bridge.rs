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
    pub ring: String,
    pub permissions: Vec<String>,
    pub events: Vec<String>,
    pub surfaces: Vec<String>,
    pub contracts: Vec<CapabilityContract>,
    pub unmapped_gaps: Vec<String>,
}

/// Cross-app capability inventory for a tenant (V5 INV2), surfacing duplicate capability providers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityInventoryReport {
    pub apps: Vec<ManifestContractReport>,
    pub duplicate_capabilities: BTreeMap<String, Vec<String>>,
    pub total_contracts: usize,
    pub total_gaps: usize,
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

fn build_action_contract(
    manifest: &Manifest,
    runtime: RuntimeKind,
    channels: &[SurfaceChannel],
    base_locales: &BTreeMap<String, BTreeMap<String, String>>,
    tests: &CapabilityTestSuite,
    gaps: &mut Vec<String>,
) -> Option<CapabilityContract> {
    if manifest.actions.is_empty() {
        return None;
    }
    let mut perms: BTreeSet<String> = manifest.permissions.iter().cloned().collect();
    let mut input_props = serde_json::Map::new();
    let mut output_props = serde_json::Map::new();
    let mut transitions = Vec::new();
    for act in &manifest.actions {
        for p in &act.required_permissions {
            perms.insert(p.clone());
        }
        if let Some(p) = &act.permission {
            perms.insert(p.clone());
        }
        input_props.insert(act.name.clone(), act.input_schema.clone());
        if let Some(out_schema) = &act.output_schema {
            output_props.insert(act.name.clone(), out_schema.clone());
        }
        transitions.push(StateTransition {
            action: act.name.clone(),
            operation: format!("app.{}.{}", manifest.id, act.name),
            label_key: "title".into(),
            from_states: vec!["ready".into()],
            to_state: "executed".into(),
            requires_approval: !act.read_only && !act.public,
        });
    }
    let cap_id = format!("app.{}", manifest.id);
    let contract = CapabilityContract {
        id: cap_id.clone(),
        version: manifest.version.clone(),
        provider_id: manifest.id.clone(),
        runtime,
        ring: CompositionRing::Verticals.label().into(),
        function: primary_function(manifest),
        eis_verb: None,
        inputs: json!({"type": "object", "properties": Value::Object(input_props)}),
        outputs: json!({"type": "object", "properties": Value::Object(output_props)}),
        preconditions: perms.iter().map(|p| format!("permission:{p}")).collect(),
        states: vec!["ready".into(), "executed".into()],
        initial_state: "ready".into(),
        transitions,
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
        Ok(()) => Some(contract),
        Err(err) => {
            gaps.push(format!("validation_failed:{cap_id}:{err}"));
            None
        }
    }
}

/// Map one real native App `Manifest` into validated `CapabilityContract`s while reporting every gap explicitly.
pub fn manifest_to_capability_report(manifest: &Manifest) -> ManifestContractReport {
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
    if let Some(action_contract) =
        build_action_contract(manifest, runtime, &channels, &locales, &tests, &mut gaps)
    {
        contracts.push(action_contract);
    }
    if manifest.lifecycles.is_empty() && manifest.actions.is_empty() {
        gaps.push("no_actions_or_lifecycles_declared".into());
    }
    ManifestContractReport {
        app_id: manifest.id.clone(),
        version: manifest.version.clone(),
        runtime: manifest.runtime.clone(),
        ring: CompositionRing::Verticals.label().into(),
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

/// Build a cross-app capability inventory and flag duplicate capability IDs provided by more than one app.
pub fn build_inventory(manifests: &[Manifest]) -> CapabilityInventoryReport {
    let mut apps = Vec::with_capacity(manifests.len());
    let mut owners: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut total_contracts = 0usize;
    let mut total_gaps = 0usize;
    for manifest in manifests {
        let report = manifest_to_capability_report(manifest);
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
        total_contracts,
        total_gaps,
    }
}

pub(crate) async fn load_tenant_manifests(a: &App, t: &str) -> Result<Vec<Manifest>> {
    let rows = veyndo_app_platform::store::app_host_reads::packages(a, t).await?;
    let mut manifests = Vec::new();
    for row in rows {
        if let Some(raw) = row.get("manifest")
            && let Ok(m) = serde_json::from_value::<Manifest>(raw.clone())
        {
            manifests.push(m);
        }
    }
    Ok(manifests)
}

async fn capability_inventory_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let manifests = load_tenant_manifests(&a, &t).await?;
    let report = build_inventory(&manifests);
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
    let manifests = load_tenant_manifests(&a, &t).await?;
    let manifest = manifests.into_iter().find(|m| m.id == id).ok_or_else(|| {
        Error(
            axum::http::StatusCode::NOT_FOUND,
            "App not installed".into(),
        )
    })?;
    let report = manifest_to_capability_report(&manifest);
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

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/apps/capability-inventory",
            &[("GET", "apps.read")],
            get(capability_inventory_http),
        )
        .secure_route(
            "/api/apps/capability-contracts/to-manifest-action",
            &[("POST", "apps.manage")],
            post(contract_to_manifest_action_http),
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
        assert!(inv.total_contracts >= 30, "got {}", inv.total_contracts);

        // Reverse direction works on a real converted manifest contract (furniture_configurator).
        let furn = inv
            .apps
            .iter()
            .find(|a| a.app_id == "furniture_configurator")
            .expect("furniture_configurator present");
        assert!(!furn.contracts.is_empty());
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
    }

    #[test]
    fn inv1_negative_controls_missing_locale_and_duplicate_detection() {
        let mut missing_es: Manifest = serde_json::from_str(include_str!(
            "../../extensions/apps/order-alerts/manifest.json"
        ))
        .unwrap();
        missing_es.name.remove("es");
        let report = manifest_to_capability_report(&missing_es);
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
        let inv = build_inventory(&[a.clone(), a]);
        assert!(inv.duplicate_capabilities.contains_key("app.order_alerts"));
    }
}
