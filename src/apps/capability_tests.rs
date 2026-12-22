//! Proves that contracts and packages describe the same thing: every shipped manifest and one that fills every field survive the way into contracts and back, and a contract that claims more than its package is refused.
use super::capability_binding::{CONTRADICTS, IMPLEMENTATION_CHANGED, WITHOUT_ACTION};
use super::capability_binding::{Implementation, contracts_to_manifest, unchanged};
use super::capability_contract_bridge::{
    BINDING_ONLY, ManifestContractReport, classify_substrate, package_report,
};
use super::capability_projection::{
    contract_to_manifest_action, merge_action_preserving_human_edits, merged, projected,
};
use crate::project::Package;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use veyndo_app_model::Action;
use veyndo_app_model::manifest::{Manifest, canonical_digest};
use veyndo_app_platform::domain::manifest_validation::validate;
use veyndo_app_platform::domain::{distribution, package_contract};
use veyndo_core::Error;
use veyndo_host::capability_contract::{CapabilityContract, RuntimeKind};
use veyndo_host::tasks::SurfaceChannel;

/// Manifest fields a report or its contracts state themselves.
const EXPRESSED: &[&str] = &[
    "id",
    "version",
    "coreApi",
    "runtime",
    "name",
    "capability",
    "lifecycles",
    "permissions",
    "commerceHooks",
    "paymentProvider",
    "actions",
    "events",
    "surfaces",
];

fn extensions() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("extensions/apps")
}
pub(super) fn json_file(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}
pub(super) fn package(manifest: Value, contract: Option<Value>) -> Package {
    let manifest: Manifest = serde_json::from_value(manifest).unwrap();
    Package {
        digest: canonical_digest(&manifest),
        manifest,
        active: true,
        contract: contract.map(|c| serde_json::from_value(c).unwrap()),
    }
}
pub(super) fn bundled(directory: &str) -> Package {
    let path = extensions().join(directory);
    let contract = path.join("contract.json");
    package(
        json_file(&path.join("manifest.json")),
        contract.is_file().then(|| json_file(&contract)),
    )
}
/// The 40 bundled packages and the 13 packages the app assistant shows as examples.
pub(super) fn shipped() -> Vec<Package> {
    let entries = |path: PathBuf| {
        let mut found: Vec<_> = std::fs::read_dir(path)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        found.sort();
        found
    };
    let bundled = entries(extensions())
        .into_iter()
        .filter(|path| path.join("manifest.json").is_file())
        .map(|path| bundled(path.file_name().unwrap().to_str().unwrap()));
    let examples = entries(extensions().join("assistant-examples"))
        .into_iter()
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .filter(|path| !path.to_string_lossy().ends_with(".contract.json"))
        .map(|path| {
            let contract = path.with_extension("contract.json");
            package(
                json_file(&path),
                contract.is_file().then(|| json_file(&contract)),
            )
        });
    let all: Vec<_> = bundled.chain(examples).collect();
    assert_eq!(all.len(), 53, "40 bundled and 13 example packages");
    all
}
/// The fixture that uses every manifest field, signed by a test publisher, with that publisher's key.
pub(super) fn every_field() -> (Package, Value) {
    let fixture =
        json_file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/app-every-field.json"));
    let mut package = package(
        fixture["manifest"].clone(),
        Some(fixture["contract"].clone()),
    );
    let key = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
    let signature = STANDARD.encode(key.sign(&distribution::message(&package.manifest)).as_ref());
    package.manifest.distribution.as_mut().unwrap().signature = signature;
    let contract = package.contract.as_mut().unwrap();
    let message = package_contract::message(&package.manifest, contract);
    contract.signature = Some(STANDARD.encode(key.sign(&message).as_ref()));
    package.digest = canonical_digest(&package.manifest);
    let public = STANDARD.encode(key.public_key().as_ref());
    (package, json!({"fixture":{"first":public}}))
}
/// The report as another process would read it.
fn wire(report: &ManifestContractReport) -> ManifestContractReport {
    serde_json::from_value(json!(report)).unwrap()
}
/// Status, reason code and named field of a refusal.
fn refusal<T>(result: Result<T, Error>) -> (u16, String, Value) {
    let error = result.err().expect("expected a refusal");
    let pointer = error.problem()["pointer"].clone();
    (error.0.as_u16(), error.1, pointer)
}
fn contract_mut<'a>(
    report: &'a mut ManifestContractReport,
    id: &str,
) -> &'a mut CapabilityContract {
    report.contracts.iter_mut().find(|c| c.id == id).unwrap()
}

#[test]
fn every_shipped_package_and_every_field_survive_the_way_into_contracts_and_back() {
    let mut packages = shipped();
    let (full, publishers) = every_field();
    let fields: BTreeSet<_> = json!(full.manifest)
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    let listed: BTreeSet<_> = EXPRESSED
        .iter()
        .chain(BINDING_ONLY)
        .map(|f| (*f).to_owned())
        .collect();
    assert_eq!(listed.len(), EXPRESSED.len() + BINDING_ONLY.len());
    assert_eq!(fields, listed, "the fixture fills every manifest field");
    packages.push(full);
    for package in &packages {
        let id = &package.manifest.id;
        let compiled =
            |m: &Manifest| validate(m, &publishers).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        compiled(&package.manifest);
        let report = wire(&package_report(package, &packages));
        let rebuilt = contracts_to_manifest(&report).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        assert_eq!(canonical_digest(&rebuilt), package.digest, "{id}");
        assert!(unchanged(&report, &rebuilt), "{id}");
        compiled(&rebuilt);
        let binding = report.binding.as_ref().unwrap();
        assert_eq!(binding.contract, package.contract, "{id}");
        if let Some(contract) = &binding.contract {
            package_contract::validate(&rebuilt, contract, &publishers).unwrap();
        }
        let refused: Vec<_> = report
            .unmapped_gaps
            .iter()
            .filter(|g| g.starts_with("validation_failed"))
            .collect();
        assert!(refused.is_empty(), "{id}: {refused:?}");
    }
}

#[test]
fn a_report_that_lost_or_changed_package_facts_never_passes_as_the_original() {
    let (full, _) = every_field();
    let report = package_report(&full, std::slice::from_ref(&full));
    let original = json!(report);
    // Dropping any single binding field is either unreadable or changes the package digest.
    let facts = original["binding"]["package"].as_object().unwrap();
    assert_eq!(facts.len(), 17);
    for field in facts.keys() {
        let mut lossy = original.clone();
        lossy["binding"]["package"]
            .as_object_mut()
            .unwrap()
            .remove(field);
        if let Ok(lossy) = serde_json::from_value::<ManifestContractReport>(lossy) {
            let same = contracts_to_manifest(&lossy).is_ok_and(|m| unchanged(&lossy, &m));
            assert!(!same, "{field}");
        }
    }
    let changed = |change: &dyn Fn(&mut ManifestContractReport)| {
        let mut report = wire(&report);
        change(&mut report);
        contracts_to_manifest(&report)
    };
    let sync = "app.fixture_every_field.synchronize";
    // A contract that claims other rights, approval or effects than the package has is refused by name.
    for (field, change) in [
        (
            "permissions",
            (|c| c.permissions.clear()) as fn(&mut CapabilityContract),
        ),
        ("transitions", |c| {
            c.transitions[0].requires_approval = false
        }),
        ("compensation", |c| {
            c.compensation.action = Some("other".into())
        }),
        ("runtime", |c| c.runtime = RuntimeKind::Declarative),
        ("dependencies", |c| c.dependencies.clear()),
    ] {
        let refused = refusal(changed(&|r| change(contract_mut(r, sync))));
        let pointer = json!(format!("/contracts/{sync}/{field}"));
        assert_eq!(refused, (400, CONTRADICTS.into(), pointer));
    }
    let gone = refusal(changed(&|r| r.contracts.retain(|c| c.id != sync)));
    assert_eq!(gone.0, 409);
    let swapped = refusal(changed(&|r| {
        let binding = r.binding.as_mut().unwrap();
        let Some(Implementation::Action { handler, .. }) = binding.implementations.get_mut(sync)
        else {
            panic!("an action implementation");
        };
        *handler = "emit".into();
    }));
    assert_eq!(
        (swapped.0, swapped.1.as_str()),
        (409, IMPLEMENTATION_CHANGED)
    );
    let invented = refusal(changed(&|r| {
        let mut extra = r.contracts[0].clone();
        extra.id = "app.fixture_every_field.invented".into();
        r.contracts.push(extra);
    }));
    assert_eq!((invented.0, invented.1.as_str()), (400, WITHOUT_ACTION));
    // A text the contract owns is a real edit: it reaches the manifest and changes its digest.
    let edited = changed(&|r| contract_mut(r, sync).function = "Send the order".into()).unwrap();
    assert!(!unchanged(&report, &edited));
    let action = edited.actions.iter().find(|a| a.name == "synchronize");
    assert_eq!(action.unwrap().description, "Send the order");
}

#[test]
fn contracts_state_the_rights_approval_and_channels_the_package_owner_states() {
    let packages = shipped();
    let mut actions = 0;
    for package in &packages {
        let report = package_report(package, &packages);
        for action in &package.manifest.actions {
            let name = package_contract::tool_name(&package.manifest, action);
            let contract = report.contracts.iter().find(|c| c.id == name).unwrap();
            let signed = package.contract.as_ref();
            let (facts, declared) = package_contract::facts(&package.manifest, action, signed);
            assert_eq!(contract.permissions, package_contract::permissions(action));
            assert_eq!(
                contract.transitions[0].requires_approval,
                facts.requires_approval()
            );
            assert_eq!(contract.cost_model.compute_class, json!(facts.cost()));
            let channels = &contract.ui_requirements.channels;
            assert_eq!(
                channels.contains(&SurfaceChannel::Agent),
                action.mcp != Some(false)
            );
            assert!(!action.public || channels.contains(&SurfaceChannel::Storefront));
            let gap = format!("undeclared_tool_facts:{}", action.name);
            assert_eq!(
                report.unmapped_gaps.contains(&gap),
                facts.writes && !declared
            );
            actions += 1;
        }
    }
    assert!(actions > 100, "{actions}");
    let engraving = package_report(&bundled("engraving"), &[]);
    let save = engraving
        .contracts
        .iter()
        .find(|c| c.id == "app.engraving.save_rules")
        .unwrap();
    assert_eq!(save.permissions, ["catalog"]);
    assert!(!save.transitions[0].requires_approval);
    assert!(!save.compensation.supported);
    // The same package without its contract is a writing tool nobody described.
    let mut undescribed = bundled("engraving");
    undescribed.contract = None;
    let report = package_report(&undescribed, &[]);
    let save = report
        .contracts
        .iter()
        .find(|c| c.id.ends_with(".save_rules"));
    assert!(save.unwrap().transitions[0].requires_approval);
    assert!(
        report
            .unmapped_gaps
            .contains(&"undeclared_tool_facts:save_rules".into())
    );
}

#[test]
fn workflows_and_lifecycles_use_the_rights_of_the_operation_that_runs_them() {
    let returns = package_report(&bundled("returns-workspace"), &[]);
    let of = |id: &str, r: &ManifestContractReport| {
        r.contracts.iter().find(|c| c.id == id).unwrap().clone()
    };
    let workflow = of("app.returns_workspace.workflow.entries", &returns);
    let save = of("app.returns_workspace.save_entries", &returns);
    assert_eq!(workflow.permissions, save.permissions);
    assert_eq!(workflow.initial_state, "new");
    assert!(workflow.transitions.iter().all(|t| {
        t.operation == save.id && t.requires_approval == save.transitions[0].requires_approval
    }));
    let review = package_report(&bundled("production-review"), &[]);
    let order = of("app.production_review.lifecycle.order", &review);
    let native = crate::capabilities::operation("merchant.order.transition").unwrap();
    let facts = json!(native.facts());
    assert_eq!(json!(order.permissions), facts["permissions"]);
    let approval = native.facts().requires_approval();
    assert!(
        order
            .transitions
            .iter()
            .all(|t| t.requires_approval == approval)
    );
    assert_eq!(order.inputs, native.input_schema());
    assert_eq!(order.dependencies[0].capability_id, "orders.fulfilment");
    let guard = "transition.approve:guard:payment.ready".to_owned();
    assert!(
        order.preconditions.contains(&guard),
        "{:?}",
        order.preconditions
    );
    let locales = &order.ui_requirements.locales;
    assert_eq!(locales["de"]["state.quality"], "Qualit\u{e4}tspr\u{fc}fung");
}

#[test]
fn a_package_is_classified_by_what_executes_it() {
    let substrate = |directory: &str| {
        let package = bundled(directory);
        let report = package_report(&package, &[]);
        let runtime = report.contracts.first().map(|c| c.runtime);
        assert_eq!(report.substrate, classify_substrate(&package.manifest));
        (report.substrate, runtime)
    };
    let wasm = Some(RuntimeKind::WasmComponent);
    assert_eq!(substrate("snapshot-pricing"), ("wasm".into(), wasm));
    assert_eq!(substrate("engraving"), ("wasm".into(), wasm));
    let service = Some(RuntimeKind::ExternalAdapter);
    assert_eq!(substrate("stripe"), ("service".into(), service));
    let declarative = Some(RuntimeKind::Declarative);
    assert_eq!(
        substrate("returns-workspace"),
        ("declarative".into(), declarative)
    );
    let hooks = package_report(&bundled("snapshot-pricing"), &[]);
    assert_eq!(hooks.contracts.len(), 4);
    let price = &hooks.contracts[0];
    assert_eq!(price.id, "app.snapshot_pricing.hook.price");
    assert_eq!(price.tests.examples.len(), 2);
    assert!(
        !hooks
            .unmapped_gaps
            .contains(&"missing_executable_examples".into())
    );
    // A hook of a service package still runs in the sandbox, not in the service.
    let (full, _) = every_field();
    let report = package_report(&full, &[]);
    assert_eq!(report.substrate, "service");
    let of = |id: &str| {
        report
            .contracts
            .iter()
            .find(|c| c.id.ends_with(id))
            .unwrap()
    };
    assert_eq!(of(".hook.price").runtime, RuntimeKind::WasmComponent);
    assert_eq!(of(".synchronize").runtime, RuntimeKind::ExternalAdapter);
}

#[test]
fn every_action_returns_from_its_contract_unchanged_and_nothing_else_becomes_one() {
    let mut packages = shipped();
    packages.push(every_field().0);
    let (mut restored, mut refused) = (0, 0);
    for package in &packages {
        for contract in package_report(package, &packages).contracts {
            let source = package
                .manifest
                .actions
                .iter()
                .find(|a| package_contract::tool_name(&package.manifest, a) == contract.id);
            let result = contract_to_manifest_action(&contract, &packages);
            match source {
                Some(source) => {
                    assert_eq!(json!(result.unwrap()), json!(source), "{}", contract.id);
                    restored += 1;
                }
                None => {
                    let pointer = json!("/contract/implementation");
                    assert_eq!(refusal(result), (400, WITHOUT_ACTION.into(), pointer));
                    refused += 1;
                }
            }
        }
    }
    assert!(restored > 100 && refused > 10, "{restored} {refused}");
    let package = bundled("engraving");
    let packages = [package];
    let mut contract = package_report(&packages[0], &packages).contracts.remove(1);
    let unbound = CapabilityContract {
        implementation: None,
        ..contract.clone()
    };
    let result = refusal(contract_to_manifest_action(&unbound, &packages));
    assert_eq!((result.0, result.1.as_str()), (400, WITHOUT_ACTION));
    // The provider was upgraded or removed since the contract was read.
    let result = refusal(contract_to_manifest_action(&contract, &[]));
    assert_eq!((result.0, result.1.as_str()), (409, IMPLEMENTATION_CHANGED));
    contract.implementation.as_mut().unwrap().digest = "0".repeat(64);
    let result = refusal(contract_to_manifest_action(&contract, &packages));
    assert_eq!((result.0, result.1.as_str()), (409, IMPLEMENTATION_CHANGED));
}

#[test]
fn a_merge_keeps_what_the_draft_decided_and_reports_technical_disagreement() {
    let packages = [bundled("engraving")];
    let contract = package_report(&packages[0], &packages)
        .contracts
        .into_iter()
        .find(|c| c.id == "app.engraving.save_rules")
        .unwrap();
    let incoming = contract_to_manifest_action(&contract, &packages).unwrap();
    let merged = merge_action_preserving_human_edits(&incoming, &incoming);
    assert_eq!(json!(merged.action), json!(incoming));
    assert!(merged.preserved_fields.is_empty() && merged.conflicts.is_empty());

    let mut existing = incoming.clone();
    existing.description = "Preise der Gravur pflegen".into();
    existing.permission = Some("settings.write".into());
    existing.required_permissions = vec!["documents.read".into()];
    existing.flow_allowed = !incoming.flow_allowed;
    existing.mcp = Some(false);
    existing.input_schema["properties"]["note"] = json!({"type":"string"});
    existing.output_schema = Some(json!({"type":"object","properties":{"id":{"type":"string"}}}));
    let merged = merge_action_preserving_human_edits(&existing, &incoming);
    assert_eq!(json!(merged.action), json!(existing), "the draft wins");
    assert_eq!(
        merged.preserved_fields,
        [
            "description",
            "flowAllowed",
            "permission",
            "requiredPermissions",
            "mcp"
        ]
    );
    let conflicts: Vec<_> = merged.conflicts.iter().map(|c| c.field).collect();
    assert_eq!(conflicts, ["inputSchema", "outputSchema"]);

    // Another handler is never replaced, nor given the output of the contract's implementation.
    let mut other = incoming.clone();
    other.handler = "emit".into();
    other.entity = None;
    other.description = " ".into();
    other.output_schema = None;
    let mut described = incoming.clone();
    described.output_schema = Some(json!({"type":"object"}));
    let merged = merge_action_preserving_human_edits(&other, &described);
    assert_eq!(merged.action.handler, "emit");
    assert!(merged.action.entity.is_none() && merged.action.output_schema.is_none());
    assert_eq!(merged.action.description, incoming.description);
    let conflicts: Vec<_> = merged.conflicts.iter().map(|c| c.field).collect();
    assert_eq!(conflicts, ["handler", "entity", "outputSchema"]);
    let same = Action {
        output_schema: None,
        ..incoming.clone()
    };
    let merged = merge_action_preserving_human_edits(&same, &described);
    assert_eq!(merged.action.output_schema, described.output_schema);
    assert!(merged.conflicts.is_empty());
}

#[test]
fn a_draft_that_would_not_install_is_refused_as_a_whole() {
    let packages = [bundled("returns-workspace")];
    let source = &packages[0].manifest;
    let save = package_report(&packages[0], &packages)
        .contracts
        .into_iter()
        .find(|c| c.id == "app.returns_workspace.save_entries")
        .unwrap();
    let mut draft = Manifest {
        actions: vec![],
        surfaces: vec![],
        api_routes: vec![],
        views: vec![],
        ..source.clone()
    };
    let added = projected(&save, draft.clone(), &packages);
    assert_eq!(json!(added.unwrap())["action"]["name"], "save_entries");
    // The same action without the records it writes: the compiler decides, not the projection.
    draft.entities.clear();
    assert_eq!(
        refusal(projected(&save, draft.clone(), &packages)).0,
        400,
        "added"
    );
    draft.actions.clone_from(&source.actions);
    assert_eq!(refusal(merged(&save, draft, &packages)).0, 400, "merged");
}
