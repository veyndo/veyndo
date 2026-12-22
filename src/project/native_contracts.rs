//! Presents a compiled native module as the same `CapabilityContract` an installed app gets: title, states and primary operation from its reviewed declaration, rights, approval, effects and schemas from the operation registry.
use super::{Binding, COMPILED, Module};
use crate::apps::capability_contract_bridge::{CallFacts, ManifestContractReport};
use crate::capabilities::operation;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use veyndo_host::capability_contract::{
    CapabilityContract, CapabilityDependency, CapabilityTestSuite, CompensationContract,
    ImplementationRef, RuntimeKind, StateTransition, UiRequirements,
};
use veyndo_host::module::CompositionRing;
use veyndo_host::tasks::SurfaceChannel;
use veyndo_host::{ModuleCapability, OperationRef};
use veyndo_kernel::eis::buyer::BUYER_VERBS;

/// The module that owns a native operation, by module name and contract.
pub(crate) fn module_of(operation: &str) -> Option<(&'static str, &'static Module)> {
    COMPILED
        .iter()
        .find(|(_, module)| module.operations.contains_key(operation))
        .map(|(name, module)| (name.as_str(), module))
}
/// The contract each native module of this build declares, by module name. A module without operations declares none.
pub(crate) fn declared_contracts() -> &'static [(String, CapabilityContract)] {
    static DECLARED: LazyLock<Vec<(String, CapabilityContract)>> = LazyLock::new(|| {
        COMPILED
            .iter()
            .flat_map(|(name, module)| {
                native_report(name, module, true)
                    .contracts
                    .into_iter()
                    .map(|contract| (name.clone(), contract))
            })
            .collect()
    });
    &DECLARED
}
/// The agreement verb through which people use a capability of a native module, when it declares one.
pub(crate) fn agreement_verb(capability: &str) -> Option<&'static str> {
    COMPILED
        .values()
        .find(|module| module.id == capability)?
        .capability
        .as_ref()?
        .agreement_verb
        .as_deref()
}
/// Whether a shopper calls a native operation without a merchant right: declared for shoppers, or an agreement verb open to buyers.
pub(crate) fn shopper_operation(name: &str) -> bool {
    name.strip_prefix("commerce.eis.")
        .is_some_and(|verb| BUYER_VERBS.contains(&verb))
        || CallFacts::native(name).is_some_and(|facts| facts.shopper())
}
fn ring(name: &str) -> &'static str {
    CompositionRing::of(name)
        .unwrap_or(CompositionRing::Experience)
        .label()
}
/// The report of one native module: at most one contract, and every fact it cannot state as a gap.
pub(crate) fn native_report(name: &str, module: &Module, active: bool) -> ManifestContractReport {
    let mut gaps = Vec::new();
    let contracts: Vec<_> = match &module.capability {
        Some(capability) => match contract(name, module, capability) {
            Ok(contract) => vec![contract],
            Err(reason) => {
                gaps.push(format!("validation_failed:{}:{reason}", module.id));
                Vec::new()
            }
        },
        None => {
            gaps.push("no_callable_operation".into());
            Vec::new()
        }
    };
    if contracts.iter().all(|c| c.tests.examples.is_empty()) {
        gaps.push("missing_executable_examples".into());
    }
    // One contract presents the primary task; the index lists every operation with its own facts.
    let shown: BTreeSet<_> = contracts
        .iter()
        .flat_map(|c| c.transitions.iter().map(|t| t.operation.as_str()))
        .collect();
    gaps.extend(
        module
            .operations
            .keys()
            .filter(|operation| !shown.contains(operation.as_str()))
            .map(|operation| format!("operation_without_transition:{operation}")),
    );
    let permissions: BTreeSet<_> = module
        .operations
        .values()
        .flat_map(|o: &OperationRef| o.permissions.iter().cloned())
        .collect();
    ManifestContractReport {
        app_id: name.into(),
        version: module.version.clone(),
        core_api: String::new(),
        runtime: "native".into(),
        substrate: "native".into(),
        ring: ring(name).into(),
        active,
        permissions: permissions.into_iter().collect(),
        events: Vec::new(),
        surfaces: module.surfaces.clone(),
        contracts,
        unmapped_gaps: gaps,
        binding: None,
    }
}
fn contract(
    name: &str,
    module: &Module,
    capability: &ModuleCapability,
) -> Result<CapabilityContract, String> {
    let known = |operation: &str| {
        CallFacts::native(operation).ok_or_else(|| format!("unknown operation {operation}"))
    };
    let primary = known(&capability.primary_operation)?;
    let served = operation(&capability.primary_operation).ok_or("unknown primary operation")?;
    let mut permissions = BTreeSet::new();
    let mut transitions = Vec::new();
    for step in &capability.transitions {
        let facts = known(&step.operation)?;
        permissions.extend(facts.permissions.iter().cloned());
        transitions.push(StateTransition {
            action: format!("{}_to_{}", step.from.join("_or_"), step.to),
            operation: step.operation.clone(),
            label_key: "title".into(),
            from_states: step.from.clone(),
            to_state: step.to.clone(),
            requires_approval: facts.requires_approval,
        });
    }
    let schema = |value: Option<serde_json::Value>| {
        value
            .filter(|v| v.get("type").is_some_and(|kind| kind == "object"))
            .unwrap_or_else(|| json!({"type":"object"}))
    };
    let contract = CapabilityContract {
        id: module.id.clone(),
        version: module.version.clone(),
        provider_id: name.into(),
        runtime: RuntimeKind::NativeRust,
        ring: ring(name).into(),
        function: served.summary().into(),
        eis_verb: capability.agreement_verb.clone().or_else(|| {
            capability
                .primary_operation
                .strip_prefix("commerce.eis.")
                .map(str::to_owned)
        }),
        inputs: schema(Some(served.input_schema())),
        outputs: schema(served.output_schema().cloned()),
        preconditions: primary.preconditions(),
        states: capability.states.clone(),
        initial_state: capability.initial_state.clone(),
        compensation: compensation(capability),
        transitions,
        permissions: permissions.into_iter().collect(),
        dependencies: dependencies(module),
        ui_requirements: UiRequirements {
            channels: channels(capability, &primary),
            pattern: capability.pattern.clone(),
            required_controls: vec![],
            locales: capability
                .title
                .iter()
                .map(|(language, title)| {
                    (
                        language.clone(),
                        BTreeMap::from([("title".into(), title.clone())]),
                    )
                })
                .collect(),
        },
        events: module
            .events
            .iter()
            .filter_map(|file| file.rsplit_once(".v").map(|(kind, _)| kind.to_owned()))
            .collect(),
        cost_model: primary.cost_model(),
        tests: CapabilityTestSuite {
            invariants: primary.invariants(),
            examples: vec![],
        },
        implementation: Some(ImplementationRef {
            binding: format!("native:{name}"),
            digest: module.source_hash.clone(),
        }),
    };
    contract.validate()?;
    Ok(contract)
}
/// Required modules are hard dependencies; every other declared relationship may be absent. A module
/// without operations offers nothing to depend on: it is part of the process, not of a plan.
fn dependencies(module: &Module) -> Vec<CapabilityDependency> {
    module
        .bindings
        .iter()
        .filter(|(_, kind)| matches!(kind, Binding::Required | Binding::Optional))
        .filter_map(|(name, kind)| {
            COMPILED
                .get(name)
                .filter(|provider| provider.capability.is_some())
                .map(|provider| CapabilityDependency {
                    capability_id: provider.id.clone(),
                    version_req: format!("^{}", provider.version),
                    optional: *kind == Binding::Optional,
                })
        })
        .collect()
}
/// A declared transition that undoes the primary one, when the operation names it as its compensation.
fn compensation(capability: &ModuleCapability) -> CompensationContract {
    let undo = operation(&capability.primary_operation)
        .and_then(|primary| primary.facts().compensation())
        .and_then(|by| {
            capability
                .transitions
                .iter()
                .find(|step| step.operation == by)
        });
    CompensationContract {
        supported: undo.is_some(),
        action: undo.map(|step| step.operation.clone()),
        from_states: undo.map(|step| step.from.clone()).unwrap_or_default(),
        to_state: undo.map(|step| step.to.clone()),
        side_effects: undo
            .and_then(|step| CallFacts::native(&step.operation))
            .map(|facts| facts.effects)
            .unwrap_or_default(),
    }
}
/// Every native operation is an agent tool; shoppers reach the ones open to them, merchants the ones not made for shoppers.
fn channels(capability: &ModuleCapability, primary: &CallFacts) -> Vec<SurfaceChannel> {
    let shopper = capability
        .transitions
        .iter()
        .any(|step| shopper_operation(&step.operation));
    let merchant = !primary.shopper();
    [
        (shopper, SurfaceChannel::Storefront),
        (shopper, SurfaceChannel::Embed),
        (merchant, SurfaceChannel::Admin),
        (true, SurfaceChannel::Agent),
    ]
    .into_iter()
    .filter_map(|(reachable, channel)| reachable.then_some(channel))
    .collect()
}
