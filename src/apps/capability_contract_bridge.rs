//! Maps one installed app package to the `CapabilityContract`s it really implements: rights, approval, effects and channels come from the package owner's facts, every fact no contract can carry stays in the binding, and whatever is missing is named as a gap.
use super::capability_binding::{
    Element, EntityBinding, HooksBinding, Implementation, LifecycleEdge, PackageBinding,
    PackageFacts, PaymentBinding, Provider, Resolution,
};
use crate::capabilities::operation;
use crate::project::Package;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use veyndo_app_model::lifecycle::Workflow;
use veyndo_app_model::manifest::{Manifest, canonical_digest, value_digest};
use veyndo_app_model::payment_provider::ProviderMethod;
use veyndo_app_model::{Action, Entity, business_capability, native_lifecycle as native};
use veyndo_app_platform::domain::package_contract::{self, Contract as SignedContract};
use veyndo_app_platform::domain::port_wiring::{self, Installed};
use veyndo_core::Result;
use veyndo_host::capability_contract::{
    CapabilityContract, CapabilityDependency, CapabilityTestSuite, CompensationContract,
    ContractExample, CostModel, ImplementationRef, REQUIRED_LOCALES, RuntimeKind, StateTransition,
    UiRequirements,
};
use veyndo_host::module::CompositionRing;
use veyndo_host::tasks::SurfaceChannel;

/// The native operation that advances an order through an app lifecycle.
const ORDER_TRANSITION: &str = "merchant.order.transition";
/// The native operation that advances a quote through an app lifecycle.
const QUOTE_TRANSITION: &str = "b2b.quote.transition";
/// Commerce hooks run while the cart is priced.
const HOOK_CALL: &str = "cart.quote";
/// Provider payment operations of a merchant.
const PAYMENT_CALL: &str = "merchant.payment";

/// Manifest fields only the package binding carries; each present one is reported as a gap. The report or its contracts state every other field.
pub(crate) const BINDING_ONLY: &[&str] = &[
    "category",
    "distribution",
    "presentation",
    "configuration",
    "priceRules",
    "settings",
    "entities",
    "slots",
    "eventFilters",
    "eventDelivery",
    "apiRoutes",
    "intelligence",
    "views",
    "schedules",
    "schemaMigrations",
    "webhooks",
];

/// Honest conversion report for one capability owner: its contracts, what they cannot say, and for apps the binding that restores the package.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManifestContractReport {
    pub app_id: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub core_api: String,
    pub runtime: String,
    pub substrate: String,
    pub ring: String,
    #[serde(default)]
    pub active: bool,
    pub permissions: Vec<String>,
    /// Events the owner subscribes to; a contract lists the events it publishes.
    pub events: Vec<String>,
    pub surfaces: Vec<String>,
    pub contracts: Vec<CapabilityContract>,
    pub unmapped_gaps: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<PackageBinding>,
}

/// Classify a package by what executes it: a service, a sandboxed component or the platform itself.
pub fn classify_substrate(manifest: &Manifest) -> &'static str {
    let component = |source: &str| !source.trim().is_empty();
    if manifest.runtime == "service" {
        "service"
    } else if manifest
        .configuration
        .as_ref()
        .is_some_and(|c| component(&c.wasm_source))
        || manifest
            .commerce_hooks
            .as_ref()
            .is_some_and(|c| component(&c.source))
        || manifest.price_rules.iter().any(|r| component(&r.source))
    {
        "wasm"
    } else {
        "declarative"
    }
}
fn runtime_of(substrate: &str) -> RuntimeKind {
    match substrate {
        "service" => RuntimeKind::ExternalAdapter,
        "wasm" => RuntimeKind::WasmComponent,
        _ => RuntimeKind::Declarative,
    }
}

type Locales = BTreeMap<String, BTreeMap<String, String>>;
/// One text per interface language: the exact base language wins over its regions, regions in order.
fn by_language(text: &HashMap<String, String>) -> BTreeMap<String, String> {
    let mut keys: Vec<_> = text.iter().filter(|(_, v)| !v.trim().is_empty()).collect();
    keys.sort_by_key(|(key, _)| (key.contains('-'), key.to_ascii_lowercase()));
    let mut out = BTreeMap::new();
    for (key, value) in keys {
        let base = key.split('-').next().unwrap_or(key).to_ascii_lowercase();
        out.entry(base).or_insert_with(|| value.clone());
    }
    out
}
/// Adds a localized text under `key` for the languages that have a title; a missing language stays missing.
fn describe(locales: &mut Locales, key: &str, text: &HashMap<String, String>) {
    for (language, value) in by_language(text) {
        if let Some(entry) = locales.get_mut(&language) {
            entry.insert(key.into(), value);
        }
    }
}
/// The transition label key if every required language has it, else the capability title.
fn label_key(locales: &Locales, key: String) -> String {
    let complete = REQUIRED_LOCALES.iter().all(|language| {
        locales
            .get(*language)
            .is_some_and(|texts| texts.contains_key(&key))
    });
    if complete { key } else { "title".into() }
}

/// What the owner of an operation states about one call, in the wire shape native and app facts share.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CallFacts {
    audience: String,
    pub(crate) permissions: Vec<String>,
    writes: bool,
    reversibility: Undo,
    pub(crate) effects: Vec<String>,
    requires: Vec<String>,
    conditions: Vec<String>,
    #[serde(skip)]
    cost: String,
    #[serde(skip)]
    pub(crate) requires_approval: bool,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Undo {
    Reversible,
    Compensatable {
        by: String,
    },
    #[default]
    Irreversible,
}
fn wire(value: impl Serialize) -> String {
    json!(value).as_str().unwrap_or_default().to_owned()
}
impl CallFacts {
    fn read(facts: impl Serialize, cost: impl Serialize, requires_approval: bool) -> Self {
        Self {
            cost: wire(cost),
            requires_approval,
            ..serde_json::from_value(json!(facts)).expect("operation facts share one wire shape")
        }
    }
    pub(crate) fn native(name: &str) -> Option<Self> {
        let facts = operation(name)?.facts();
        Some(Self::read(facts, facts.cost(), facts.requires_approval()))
    }
    fn app(m: &Manifest, action: &Action, c: Option<&SignedContract>) -> (Self, bool) {
        let (facts, declared) = package_contract::facts(m, action, c);
        (
            Self::read(&facts, facts.cost(), facts.requires_approval()),
            declared,
        )
    }
    pub(crate) fn shopper(&self) -> bool {
        self.audience == "shopper"
    }
    /// Facts a reviewer can check against the owner's declaration; never empty.
    pub(crate) fn invariants(&self) -> Vec<String> {
        let mut out = vec![if self.writes {
            match &self.reversibility {
                Undo::Reversible => "saving the previous values restores the prior state".into(),
                Undo::Compensatable { by } => format!("undone by {by}"),
                Undo::Irreversible => "cannot be undone".to_owned(),
            }
        } else {
            "changes no record".into()
        }];
        if self.requires_approval {
            out.push("needs a person's approval".into());
        }
        if !self.permissions.is_empty() {
            out.push(format!(
                "requires permissions: {}",
                self.permissions.join(", ")
            ));
        }
        if !self.effects.is_empty() {
            out.push(format!("has effects: {}", self.effects.join(", ")));
        }
        out
    }
    pub(crate) fn preconditions(&self) -> Vec<String> {
        let named = |kind: &str, values: &[String]| -> Vec<String> {
            values.iter().map(|v| format!("{kind}:{v}")).collect()
        };
        [
            named("permission", &self.permissions),
            named("condition", &self.conditions),
            named("requires", &self.requires),
        ]
        .concat()
    }
    pub(crate) fn cost_model(&self) -> CostModel {
        CostModel {
            compute_class: self.cost.clone(),
            // No measurement exists for a single call; zero means unmeasured.
            estimated_latency_ms: 0,
            external_fee_mode: if ["provider", "model"].contains(&self.cost.as_str()) {
                "provider".into()
            } else {
                "none".into()
            },
        }
    }
}

/// The capability of the native module that owns an operation in this build.
fn native_owner(name: &str) -> Option<Provider> {
    crate::project::module_of(name).map(|(_, module)| Provider {
        capability_id: module.id.clone(),
        version_req: format!("^{}", module.version),
    })
}
/// Resolves consumed ports and required operations against the packages of the same shop, with the installation's own port rule.
pub(crate) fn resolution(package: &Package, packages: &[Package]) -> Resolution {
    let Some(contract) = &package.contract else {
        return Resolution::default();
    };
    let mut resolved = Resolution::default();
    let installed: Vec<_> = packages
        .iter()
        .filter(|p| p.active)
        .filter_map(|p| {
            p.contract.as_ref().map(|contract| Installed {
                app: &p.manifest.id,
                contract,
            })
        })
        .collect();
    let of = |p: &Package, action: &str| {
        p.manifest
            .actions
            .iter()
            .find(|a| a.name == action)
            .map(|a| Provider {
                capability_id: package_contract::tool_name(&p.manifest, a),
                version_req: format!("={}", p.manifest.version),
            })
    };
    for port in &contract.consumes {
        let provider = port_wiring::resolve(&package.manifest.id, port, &installed).and_then(
            |(app, provided)| {
                let owner = packages.iter().find(|p| p.manifest.id == app)?;
                of(owner, &provided.action)
            },
        );
        if let Some(provider) = provider {
            resolved.ports.insert(port.name.clone(), provider);
        }
    }
    for name in contract.tools.values().flat_map(|tool| &tool.requires) {
        let app = name
            .strip_prefix("app.")
            .and_then(|rest| rest.split_once('.'))
            .and_then(|(app, action)| {
                std::iter::once(package)
                    .chain(packages.iter().filter(|p| p.active))
                    .find(|p| p.manifest.id == app)
                    .and_then(|p| of(p, action))
            });
        if let Some(provider) = app.or_else(|| native_owner(name)) {
            resolved.operations.insert(name.clone(), provider);
        }
    }
    resolved
}

/// Issues the contracts of one package and collects what cannot be issued.
struct Issuer<'a> {
    manifest: &'a Manifest,
    signed: Option<&'a SignedContract>,
    resolution: &'a Resolution,
    runtime: RuntimeKind,
    locales: Locales,
    contracts: Vec<CapabilityContract>,
    implementations: BTreeMap<String, Implementation>,
    gaps: Vec<String>,
}
impl<'a> Issuer<'a> {
    fn new(
        manifest: &'a Manifest,
        signed: Option<&'a SignedContract>,
        resolution: &'a Resolution,
    ) -> Self {
        let mut locales: Locales = by_language(&manifest.name)
            .into_iter()
            .map(|(language, title)| (language, BTreeMap::from([("title".into(), title)])))
            .collect();
        let description = manifest
            .capability
            .as_ref()
            .map(|c| &c.intent)
            .or(manifest.presentation.as_ref().map(|p| &p.description));
        if let Some(text) = description {
            describe(&mut locales, "description", text);
        }
        let gaps = REQUIRED_LOCALES
            .iter()
            .filter(|language| !locales.contains_key(**language))
            .map(|language| format!("missing_locale:{language}"))
            .collect();
        Self {
            manifest,
            signed,
            resolution,
            runtime: runtime_of(classify_substrate(manifest)),
            locales,
            contracts: Vec::new(),
            implementations: BTreeMap::new(),
            gaps,
        }
    }
    fn gap(&mut self, gap: String) {
        if !self.gaps.contains(&gap) {
            self.gaps.push(gap);
        }
    }
    fn id(&self, suffix: &str) -> String {
        format!("app.{}.{suffix}", self.manifest.id)
    }
    /// What the whole package is for, in its English or first text.
    fn purpose(&self) -> String {
        let texts = self
            .locales
            .get("en")
            .or_else(|| self.locales.values().next());
        texts
            .and_then(|t| t.get("description").or_else(|| t.get("title")))
            .cloned()
            .unwrap_or_else(|| self.manifest.id.clone())
    }
    /// Ports belong to the package, required operations to the call; both name the capability that serves them.
    fn dependencies(&mut self, requires: &[String]) -> Vec<CapabilityDependency> {
        let mut found = BTreeMap::new();
        let mut open = Vec::new();
        for port in self.signed.map(|c| c.consumes.as_slice()).unwrap_or(&[]) {
            let provider = self.resolution.ports.get(&port.name).cloned();
            let provider = provider.unwrap_or_else(|| {
                open.push(format!("unresolved_port:{}", port.name));
                Provider {
                    capability_id: format!("port.{}", port.name),
                    version_req: port.version.clone(),
                }
            });
            found.insert(provider.capability_id, provider.version_req);
        }
        for name in requires {
            let provider = self.resolution.operations.get(name).cloned();
            let provider = provider.unwrap_or_else(|| {
                open.push(format!("unresolved_requirement:{name}"));
                Provider {
                    capability_id: name.clone(),
                    version_req: "*".into(),
                }
            });
            found.insert(provider.capability_id, provider.version_req);
        }
        for gap in open {
            self.gap(gap);
        }
        found
            .into_iter()
            .map(|(capability_id, version_req)| CapabilityDependency {
                capability_id,
                version_req,
                optional: false,
            })
            .collect()
    }
    /// The effects of the operation that undoes a call, when this package or the server owns it.
    fn effects_of(&self, name: &str) -> Vec<String> {
        let own = self
            .manifest
            .actions
            .iter()
            .find(|a| package_contract::tool_name(self.manifest, a) == name)
            .map(|a| CallFacts::app(self.manifest, a, self.signed).0);
        own.or_else(|| CallFacts::native(name))
            .map(|facts| facts.effects)
            .unwrap_or_default()
    }
    /// A one-step contract of a call; richer contracts replace its states and texts.
    fn call(
        &mut self,
        id: String,
        operation: &str,
        facts: &CallFacts,
        schemas: (Value, Value),
    ) -> CapabilityContract {
        let (before, after) = ("ready".to_owned(), "executed".to_owned());
        let dependencies = self.dependencies(&facts.requires);
        let compensation = match &facts.reversibility {
            Undo::Compensatable { by } => CompensationContract {
                supported: true,
                action: Some(by.clone()),
                from_states: vec![after.clone()],
                to_state: Some(before.clone()),
                side_effects: self.effects_of(by),
            },
            _ => without_compensation(),
        };
        CapabilityContract {
            version: self.manifest.version.clone(),
            provider_id: self.manifest.id.clone(),
            runtime: self.runtime,
            ring: CompositionRing::Verticals.label().into(),
            function: self.purpose(),
            eis_verb: None,
            inputs: schemas.0,
            outputs: schemas.1,
            preconditions: facts.preconditions(),
            states: vec![before.clone(), after.clone()],
            initial_state: before.clone(),
            transitions: vec![StateTransition {
                action: id.rsplit('.').next().unwrap_or_default().into(),
                operation: operation.into(),
                label_key: "title".into(),
                from_states: vec![before],
                to_state: after,
                requires_approval: facts.requires_approval,
            }],
            permissions: facts.permissions.clone(),
            dependencies,
            ui_requirements: UiRequirements {
                channels: vec![SurfaceChannel::Admin, SurfaceChannel::Agent],
                pattern: if facts.writes {
                    "process".into()
                } else {
                    "data_table".into()
                },
                required_controls: vec![],
                locales: self.locales.clone(),
            },
            events: vec![],
            compensation,
            cost_model: facts.cost_model(),
            tests: CapabilityTestSuite {
                invariants: facts.invariants(),
                examples: vec![],
            },
            implementation: None,
            id,
        }
    }
    /// Admits a contract with its implementation; an invalid one stays in the binding as the source it came from.
    fn issue<T>(
        &mut self,
        mut contract: CapabilityContract,
        implementation: Implementation,
        source: T,
    ) -> Element<T> {
        contract.implementation = Some(ImplementationRef {
            binding: contract.id.clone(),
            digest: implementation.digest(),
        });
        let refusal = if self.implementations.contains_key(&contract.id) {
            Some("repeated capability id".to_owned())
        } else {
            contract.validate_structure().err()
        };
        if let Some(reason) = refusal {
            self.gap(format!("validation_failed:{}:{reason}", contract.id));
            return Element::Source(Box::new(source));
        }
        let id = contract.id.clone();
        self.implementations.insert(id.clone(), implementation);
        self.contracts.push(contract);
        Element::Contract(id)
    }

    /// Where a person or agent can reach an action: a public one or one named by a surface there, and agents unless the package opted out.
    fn channels(&mut self, action: &Action) -> Vec<SurfaceChannel> {
        let named = |admin: bool| {
            self.manifest.surfaces.iter().any(|s| {
                s.location.starts_with("admin.") == admin && s.actions.contains(&action.name)
            })
        };
        let mut channels = Vec::new();
        if action.public || named(false) {
            channels.push(SurfaceChannel::Storefront);
        }
        if !action.public || named(true) {
            channels.push(SurfaceChannel::Admin);
        }
        if action.mcp != Some(false) {
            channels.push(SurfaceChannel::Agent);
        }
        channels
    }
    fn action(&mut self, action: Action) -> Element<Action> {
        let (facts, declared) = CallFacts::app(self.manifest, &action, self.signed);
        if facts.writes && !declared {
            self.gap(format!("undeclared_tool_facts:{}", action.name));
        }
        let id = package_contract::tool_name(self.manifest, &action);
        let outputs = action
            .output_schema
            .clone()
            .unwrap_or_else(|| json!({"type":"object"}));
        let schemas = (action.input_schema.clone(), outputs);
        let mut contract = self.call(id.clone(), &id, &facts, schemas);
        let described = !action.description.is_empty();
        if described {
            contract.function = action.description.clone();
        }
        contract.ui_requirements.channels = self.channels(&action);
        contract.events = published(self.manifest, &action);
        let Action {
            name: _,
            description: _,
            handler,
            entity,
            input_schema: _,
            output_schema,
            public,
            read_only,
            flow_allowed,
            permission,
            required_permissions,
            mcp,
        } = action.clone();
        let implementation = Implementation::Action {
            handler,
            entity,
            public,
            read_only,
            flow_allowed,
            permission,
            required_permissions,
            mcp,
            described,
            output_declared: output_schema.is_some(),
        };
        self.issue(contract, implementation, action)
    }
    /// A record workflow advances through the package's own save action, with that action's rights.
    fn workflow(&mut self, entity: &Entity, workflow: Workflow) -> Element<Workflow> {
        let manifest = self.manifest;
        let save = manifest
            .actions
            .iter()
            .find(|a| a.handler == "save" && a.entity.as_deref() == Some(&entity.name));
        let Some(save) = save else {
            self.gap(format!("workflow_without_save_action:{}", entity.name));
            return Element::Source(Box::new(workflow));
        };
        let (facts, _) = CallFacts::app(manifest, save, self.signed);
        let outputs = save
            .output_schema
            .clone()
            .unwrap_or_else(|| json!({"type":"object"}));
        let operation = package_contract::tool_name(manifest, save);
        let id = self.id(&format!("workflow.{}", entity.name));
        let mut contract = self.call(id, &operation, &facts, (save.input_schema.clone(), outputs));
        contract.function = format!("Advance {} through its record workflow", entity.name);
        contract.ui_requirements.channels = self.channels(save);
        contract.ui_requirements.pattern = "lifecycle_timeline".into();
        contract.compensation = without_compensation();
        contract.events = published(manifest, save);
        let mut states = BTreeSet::from([workflow.initial.clone()]);
        for edge in &workflow.transitions {
            states.extend([edge.from.clone(), edge.to.clone()]);
        }
        let locales = &mut contract.ui_requirements.locales;
        for choice in entity
            .fields
            .iter()
            .filter(|f| f.name == workflow.field)
            .flat_map(|f| &f.choices)
        {
            describe(locales, &format!("state.{}", choice.value), &choice.label);
        }
        contract.initial_state = workflow.initial.clone();
        contract.states = states.into_iter().collect();
        contract.transitions = workflow
            .transitions
            .iter()
            .map(|edge| StateTransition {
                action: format!("{}_to_{}", edge.from, edge.to),
                operation: operation.clone(),
                label_key: label_key(locales, format!("state.{}", edge.to)),
                from_states: vec![edge.from.clone()],
                to_state: edge.to.clone(),
                requires_approval: facts.requires_approval,
            })
            .collect();
        if !workflow.immutable_fields.is_empty() {
            contract.tests.invariants.push(format!(
                "immutable fields on {}: {}",
                entity.name,
                workflow.immutable_fields.join(", ")
            ));
        }
        let Workflow {
            field,
            initial: _,
            transitions: _,
            immutable_fields,
        } = workflow.clone();
        let implementation = Implementation::Workflow {
            entity: entity.name.clone(),
            field,
            immutable_fields,
        };
        self.issue(contract, implementation, workflow)
    }
    /// An app lifecycle narrows the native order or quote machine; the native transition operation executes it.
    fn lifecycle(&mut self, lifecycle: native::Contract) -> Element<native::Contract> {
        let name = if lifecycle.object == "quote" {
            QUOTE_TRANSITION
        } else {
            ORDER_TRANSITION
        };
        let Some((mut contract, facts)) =
            self.native_call(&format!("lifecycle.{}", lifecycle.object), name)
        else {
            return Element::Source(Box::new(lifecycle));
        };
        contract.function = format!("Extend the native {} lifecycle", lifecycle.object);
        contract.ui_requirements.pattern = "lifecycle_timeline".into();
        let own: BTreeSet<_> = lifecycle.states.iter().map(|s| s.id.as_str()).collect();
        let entry = lifecycle
            .transitions
            .iter()
            .find(|t| !own.contains(t.from.as_str()))
            .or(lifecycle.transitions.first());
        contract.initial_state = entry.map(|t| t.from.clone()).unwrap_or_default();
        let mut states: BTreeSet<_> = own.iter().map(|s| (*s).to_owned()).collect();
        for edge in &lifecycle.transitions {
            states.extend([edge.from.clone(), edge.to.clone()]);
        }
        contract.states = states.into_iter().collect();
        let locales = &mut contract.ui_requirements.locales;
        for state in &lifecycle.states {
            describe(locales, &format!("state.{}", state.id), &state.label);
        }
        contract.transitions.clear();
        for edge in &lifecycle.transitions {
            let key = format!("transition.{}", edge.id);
            describe(locales, &key, &edge.label);
            contract.transitions.push(StateTransition {
                action: edge.id.clone(),
                operation: name.into(),
                label_key: label_key(locales, key),
                from_states: vec![edge.from.clone()],
                to_state: edge.to.clone(),
                requires_approval: facts.requires_approval,
            });
            let own_rules = |kind: &str, values: &[String]| -> Vec<String> {
                values
                    .iter()
                    .map(|v| format!("transition.{}:{kind}:{v}", edge.id))
                    .collect()
            };
            contract
                .preconditions
                .extend(own_rules("permission", &edge.required_permissions));
            contract
                .preconditions
                .extend(own_rules("guard", &edge.guards));
        }
        let native::Contract {
            version,
            object,
            states,
            transitions,
        } = lifecycle.clone();
        let implementation = Implementation::Lifecycle {
            version,
            object,
            states,
            transitions: transitions
                .into_iter()
                .map(|edge| {
                    let native::Transition {
                        id: _,
                        from: _,
                        to: _,
                        label,
                        replaces,
                        required_permissions,
                        guards,
                    } = edge;
                    LifecycleEdge {
                        label,
                        replaces,
                        required_permissions,
                        guards,
                    }
                })
                .collect(),
        };
        self.issue(contract, implementation, lifecycle)
    }
    /// A contract a package fulfils through a native operation: its rights, effects and schemas are the operation's.
    fn native_call(&mut self, suffix: &str, name: &str) -> Option<(CapabilityContract, CallFacts)> {
        let (Some(facts), Some(served)) = (CallFacts::native(name), operation(name)) else {
            self.gap(format!("unavailable_operation:{name}"));
            return None;
        };
        let outputs = served
            .output_schema()
            .cloned()
            .unwrap_or_else(|| json!({"type":"object"}));
        let id = self.id(suffix);
        let mut contract = self.call(id, name, &facts, (served.input_schema(), outputs));
        // The operation's own prerequisites belong to its module; the package depends on the module.
        contract.dependencies = self.dependencies(&[]);
        contract
            .dependencies
            .extend(native_owner(name).map(|owner| CapabilityDependency {
                capability_id: owner.capability_id,
                version_req: owner.version_req,
                optional: false,
            }));
        contract.compensation = without_compensation();
        contract.ui_requirements.channels = if facts.shopper() {
            vec![SurfaceChannel::Storefront, SurfaceChannel::Agent]
        } else {
            vec![SurfaceChannel::Admin, SurfaceChannel::Agent]
        };
        Some((contract, facts))
    }
    /// A hook adjusts or refuses the priced cart inside the sandbox, whatever else the package runs on.
    fn hook(&mut self, hook: String, component: &str) -> Element<String> {
        let Some((mut contract, facts)) = self.native_call(&format!("hook.{hook}"), HOOK_CALL)
        else {
            return Element::Source(Box::new(hook));
        };
        contract.runtime = RuntimeKind::WasmComponent;
        contract.function = format!("{} ({hook} hook of the priced cart)", self.purpose());
        contract.outputs = json!({"type":"object","required":["accepted","reasonCode","adjustment"],"properties":{
            "accepted":{"type":"boolean"},"reasonCode":{"type":"string"},
            "adjustment":{"type":"object","required":["minor","currency","scale"],"properties":{
                "minor":{"type":"integer"},"currency":{"type":"string"},"scale":{"type":"integer"}}}}});
        contract.ui_requirements.pattern = "valuation".into();
        contract.states = vec!["pending".into(), "accepted".into(), "rejected".into()];
        contract.initial_state = "pending".into();
        contract.transitions = [("accept", "accepted"), ("reject", "rejected")]
            .into_iter()
            .map(|(action, to)| StateTransition {
                action: action.into(),
                operation: HOOK_CALL.into(),
                label_key: "title".into(),
                from_states: vec!["pending".into()],
                to_state: to.into(),
                requires_approval: facts.requires_approval,
            })
            .collect();
        if let Some(capability) = &self.manifest.capability {
            contract.tests = hook_tests(capability, &hook, contract.tests);
        }
        let implementation = Implementation::CommerceHook {
            hook: hook.clone(),
            component_digest: component.into(),
        };
        self.issue(contract, implementation, hook)
    }
    /// The merchant side of a provider payment method; checkout starts the attempt, these operations settle it.
    fn payment_method(&mut self, method: ProviderMethod) -> Element<ProviderMethod> {
        let Some((mut contract, facts)) =
            self.native_call(&format!("payment.{}", method.id), PAYMENT_CALL)
        else {
            return Element::Source(Box::new(method));
        };
        contract.function = format!(
            "Settle {} payments",
            by_language(&method.name).get("en").unwrap_or(&method.id)
        );
        describe(&mut contract.ui_requirements.locales, "title", &method.name);
        contract.ui_requirements.pattern = "settlement".into();
        contract.initial_state = "pending".into();
        contract.transitions = payment_edges(&method)
            .into_iter()
            .map(|(action, from, to)| StateTransition {
                action: action.into(),
                operation: PAYMENT_CALL.into(),
                label_key: "title".into(),
                from_states: from.into_iter().map(str::to_owned).collect(),
                to_state: to.into(),
                requires_approval: facts.requires_approval,
            })
            .collect();
        contract.states = contract
            .transitions
            .iter()
            .flat_map(|t| t.from_states.iter().chain([&t.to_state]))
            .chain([&contract.initial_state])
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let ProviderMethod {
            id: _,
            name,
            currencies,
            countries,
            capabilities,
            checkout,
            intent,
            delegated_credentials,
        } = method.clone();
        contract
            .preconditions
            .push(format!("currency:{}", currencies.join("|")));
        if !countries.is_empty() {
            contract
                .preconditions
                .push(format!("country:{}", countries.join("|")));
        }
        let implementation = Implementation::PaymentMethod {
            name,
            currencies,
            countries,
            capabilities,
            checkout,
            intent,
            delegated_credentials,
        };
        self.issue(contract, implementation, method)
    }
}
/// The merchant's stated assumptions and executable examples of one hook.
fn hook_tests(
    capability: &business_capability::Contract,
    hook: &str,
    mut tests: CapabilityTestSuite,
) -> CapabilityTestSuite {
    let text = |t: &HashMap<String, String>| {
        let mut texts = by_language(t);
        texts
            .remove("en")
            .or_else(|| texts.pop_first().map(|t| t.1))
    };
    tests
        .invariants
        .extend(capability.assumptions.iter().filter_map(text));
    tests.examples = capability
        .examples
        .iter()
        .filter(|example| example.hook == hook)
        .map(|example| ContractExample {
            name: example.id.clone(),
            input: json!({"snapshot":example.snapshot,"context":example.context}),
            expected_output: json!(example.expected),
        })
        .collect();
    tests
}
type PaymentEdge = (&'static str, Vec<&'static str>, &'static str);
/// The attempt transitions a method's declared capabilities allow, in the payment ledger's own states.
fn payment_edges(method: &ProviderMethod) -> Vec<PaymentEdge> {
    let can = |name: &str| method.capabilities.iter().any(|c| c == name);
    let mut edges: Vec<PaymentEdge> =
        vec![("cancel", vec!["pending", "ready", "approved"], "cancelled")];
    let mut captured_from = vec!["approved"];
    if can("authorize") {
        edges.push(("authorize", vec!["approved"], "authorized"));
        captured_from.push("authorized");
    }
    if can("multi_capture") {
        edges.push(("capture_part", vec!["authorized"], "partially_captured"));
        captured_from.push("partially_captured");
    }
    if can("capture") {
        edges.push(("capture", captured_from, "captured"));
    }
    if can("void") {
        edges.push(("void", vec!["authorized"], "cancelled"));
    }
    if can("refund") {
        edges.push(("refund_part", vec!["captured"], "partially_refunded"));
        edges.push(("refund", vec!["captured", "partially_refunded"], "refunded"));
    }
    edges
}
fn without_compensation() -> CompensationContract {
    CompensationContract {
        supported: false,
        action: None,
        from_states: vec![],
        to_state: None,
        side_effects: vec![],
    }
}
/// The event an action publishes through its handler, as the gateway and the record store name it.
fn published(m: &Manifest, action: &Action) -> Vec<String> {
    match action.handler.as_str() {
        "emit" => vec![format!("app.{}.{}", m.id, action.name)],
        "job" => vec![format!("app.{}.job_{}", m.id, action.name)],
        "save" => vec!["app.record.changed".into()],
        _ => vec![],
    }
}

/// Whether a serialized manifest field carries anything.
fn present(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(fields)) => !fields.is_empty(),
        Some(_) => true,
    }
}

/// Issues every contract of a package version against an already resolved environment. Deterministic: the same package and resolution always give the same report.
pub(crate) fn derive(
    manifest: &Manifest,
    signed: Option<&SignedContract>,
    active: bool,
    resolution: &Resolution,
) -> ManifestContractReport {
    // Exhaustive on purpose: a new manifest field must get a contract, a binding entry or both.
    let Manifest {
        id,
        version,
        core_api,
        runtime,
        name,
        category,
        distribution,
        presentation,
        capability,
        lifecycles,
        permissions,
        configuration,
        settings,
        commerce_hooks,
        price_rules,
        payment_provider,
        entities,
        slots,
        actions,
        events,
        event_filters,
        event_delivery,
        surfaces,
        api_routes,
        intelligence,
        views,
        schedules,
        schema_migrations,
        webhooks,
    } = manifest.clone();
    let mut issuer = Issuer::new(manifest, signed, resolution);
    let lifecycles = lifecycles
        .into_iter()
        .map(|l| issuer.lifecycle(l))
        .collect();
    let entities = entities
        .into_iter()
        .map(|mut entity| {
            let workflow = entity.workflow.take();
            let workflow = workflow.map(|w| issuer.workflow(&entity, w));
            EntityBinding { entity, workflow }
        })
        .collect();
    let actions = actions.into_iter().map(|a| issuer.action(a)).collect();
    let commerce_hooks = commerce_hooks.map(|hooks| {
        let component = value_digest(&json!({"source":hooks.source,"records":hooks.records}));
        HooksBinding {
            hooks: hooks
                .hooks
                .into_iter()
                .map(|hook| issuer.hook(hook, &component))
                .collect(),
            source: hooks.source,
            program: hooks.program,
            records: hooks.records,
        }
    });
    let payment_provider = payment_provider.map(|provider| PaymentBinding {
        api_version: provider.api_version,
        methods: provider
            .methods
            .into_iter()
            .map(|method| issuer.payment_method(method))
            .collect(),
    });
    issuer.name_gaps();
    let Issuer {
        contracts,
        implementations,
        gaps,
        ..
    } = issuer;
    ManifestContractReport {
        app_id: id,
        version,
        core_api,
        runtime,
        substrate: classify_substrate(manifest).into(),
        ring: CompositionRing::Verticals.label().into(),
        active,
        permissions,
        events,
        surfaces: surfaces
            .iter()
            .map(|s| format!("{}:{}", s.location, s.id))
            .collect(),
        contracts,
        unmapped_gaps: gaps,
        binding: Some(PackageBinding {
            manifest_digest: canonical_digest(manifest),
            resolution: resolution.clone(),
            contract: signed.cloned(),
            implementations,
            actions,
            lifecycles,
            entities,
            commerce_hooks,
            payment_provider,
            package: PackageFacts {
                name,
                category,
                distribution,
                presentation,
                capability,
                configuration,
                price_rules,
                settings,
                slots,
                event_filters,
                event_delivery,
                surfaces,
                api_routes,
                intelligence,
                views,
                schedules,
                schema_migrations,
                webhooks,
            },
        }),
    }
}
impl Issuer<'_> {
    /// What a reader of the contracts alone would miss.
    fn name_gaps(&mut self) {
        if self.manifest.surfaces.is_empty() && self.manifest.slots.is_empty() {
            self.gap("no_declared_surface".into());
        }
        if self.contracts.iter().all(|c| c.tests.examples.is_empty()) {
            self.gap("missing_executable_examples".into());
        }
        if self.contracts.is_empty() {
            self.gap("no_actions_or_lifecycles_declared".into());
        }
        let fields = json!(self.manifest);
        for field in BINDING_ONLY {
            if present(fields.get(*field)) {
                self.gap(format!("binding_only:{field}"));
            }
        }
    }
}

/// The report of one installed package, resolved against the other packages of its shop.
pub(crate) fn package_report(package: &Package, packages: &[Package]) -> ManifestContractReport {
    derive(
        &package.manifest,
        package.contract.as_ref(),
        package.active,
        &resolution(package, packages),
    )
}

/// The contracts of the active apps as the surface planner registers them.
pub(crate) struct PlanningInventory {
    pub(crate) apps: Vec<ManifestContractReport>,
}
/// Contracts a planner may register: complete interface languages, and native modules as optional dependencies because its registry holds app contracts only.
pub(crate) fn build_inventory(packages: &[Package]) -> PlanningInventory {
    let native: BTreeSet<_> = crate::project::compiled_catalog()
        .values()
        .map(|module| module.id.as_str())
        .collect();
    let apps = packages
        .iter()
        .map(|package| {
            let mut report = package_report(package, packages);
            report.contracts.retain(|c| c.validate().is_ok());
            for dependency in report
                .contracts
                .iter_mut()
                .flat_map(|c| &mut c.dependencies)
            {
                dependency.optional |= native.contains(dependency.capability_id.as_str());
            }
            report
        })
        .collect();
    PlanningInventory { apps }
}
/// The enabled packages of a shop; planning never sees an inactive one.
pub(crate) async fn load_active_tenant_manifests(
    a: &crate::foundation::App,
    t: &str,
) -> Result<Vec<Package>> {
    let mut packages = crate::project::packages(a, t).await?;
    packages.retain(|p| p.active);
    Ok(packages)
}
/// A report of one manifest without a signed contract or neighbours, as the swap check compares two packages.
pub(crate) fn manifest_to_capability_report_with_state(
    manifest: &Manifest,
    active: bool,
) -> ManifestContractReport {
    derive(manifest, None, active, &Resolution::default())
}
