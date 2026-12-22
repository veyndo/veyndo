//! The package side of a capability report: every manifest fact no contract field can carry, keyed by contract id, and the inverse that rebuilds the exact manifest from contracts plus that binding.
use super::capability_contract_bridge::{ManifestContractReport, derive};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use veyndo_app_model::lifecycle::{Transition as RecordTransition, Workflow};
use veyndo_app_model::manifest::{Manifest, canonical_digest, value_digest};
use veyndo_app_model::native_lifecycle as native;
use veyndo_app_model::payment_provider::{ProviderContract, ProviderMethod};
use veyndo_app_model::{Action, Entity, Slot as UiSlot, commerce_hooks};
use veyndo_app_platform::domain::package_contract;
use veyndo_core::{Error, Result, conflict};
use veyndo_host::capability_contract::{CapabilityContract, StateTransition};

/// A contract names no package implementation, so nothing can be restored from it.
pub(crate) const WITHOUT_ACTION: &str = "capabilityWithoutAction";
/// The implementation the contract was issued for is not the one the package has now.
pub(crate) const IMPLEMENTATION_CHANGED: &str = "capabilityImplementationChanged";
/// The contract states something its implementation does not do.
pub(crate) const CONTRADICTS: &str = "capabilityContradictsImplementation";
/// The report was read without the package binding.
pub(crate) const WITHOUT_BINDING: &str = "capabilityBindingMissing";

/// A manifest element either lives in a contract (by id) or, when no valid contract could be issued for it, unchanged here.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Element<T> {
    Contract(String),
    Source(Box<T>),
}

/// How the package's ports and required operations resolved when the contracts were issued. Recorded, so the same package yields the same contracts wherever they are rebuilt.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Resolution {
    /// Consumed port name to the capability that serves it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ports: BTreeMap<String, Provider>,
    /// Required operation name to the capability that owns it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub operations: BTreeMap<String, Provider>,
}
/// A capability another package or the server provides, with the accepted version range.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Provider {
    pub capability_id: String,
    pub version_req: String,
}

/// What implements one contract inside the package. The contract carries the name, description, schemas and states; this carries the rest.
#[derive(Clone, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Implementation {
    Action {
        handler: String,
        entity: Option<String>,
        public: bool,
        read_only: bool,
        flow_allowed: bool,
        permission: Option<String>,
        required_permissions: Vec<String>,
        mcp: Option<bool>,
        /// The package wrote a description; otherwise the contract speaks for the whole package.
        described: bool,
        /// The package declared an output schema; otherwise the contract only knows it is an object.
        output_declared: bool,
    },
    Workflow {
        entity: String,
        field: String,
        immutable_fields: Vec<String>,
    },
    Lifecycle {
        version: u8,
        object: String,
        states: Vec<native::State>,
        transitions: Vec<LifecycleEdge>,
    },
    CommerceHook {
        hook: String,
        /// Fingerprint of the package's hook component and the records it reads.
        component_digest: String,
    },
    PaymentMethod {
        name: HashMap<String, String>,
        currencies: Vec<String>,
        countries: Vec<String>,
        capabilities: Vec<String>,
        checkout: String,
        intent: String,
        delegated_credentials: Option<Vec<String>>,
    },
}
/// The part of a native lifecycle transition no contract transition can hold.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LifecycleEdge {
    pub label: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_permissions: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guards: Vec<String>,
}
impl Implementation {
    pub(crate) fn digest(&self) -> String {
        value_digest(&json!(self))
    }
}

/// An app entity whose workflow, if any, moved into its own contract.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EntityBinding {
    pub entity: Entity,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<Element<Workflow>>,
}
/// The hook component of a package and the order of its hook contracts.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HooksBinding {
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<commerce_hooks::Program>,
    pub records: Vec<commerce_hooks::Record>,
    pub hooks: Vec<Element<String>>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PaymentBinding {
    pub api_version: String,
    pub methods: Vec<Element<ProviderMethod>>,
}

/// Everything needed to turn the contracts of one package version back into its manifest.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PackageBinding {
    /// Canonical digest of the manifest these contracts were issued from.
    pub manifest_digest: String,
    #[serde(default)]
    pub resolution: Resolution,
    /// The signed package contract the facts were read from, if the package has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract: Option<package_contract::Contract>,
    pub implementations: BTreeMap<String, Implementation>,
    pub actions: Vec<Element<Action>>,
    pub lifecycles: Vec<Element<native::Contract>>,
    pub entities: Vec<EntityBinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commerce_hooks: Option<HooksBinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_provider: Option<PaymentBinding>,
    pub package: PackageFacts,
}
/// Manifest fields without any contract counterpart, in their own wire types.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PackageFacts {
    pub name: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<veyndo_app_model::origin::Origin>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distribution: Option<veyndo_app_model::distribution::Distribution>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presentation: Option<veyndo_app_model::presentation::Presentation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capability: Option<veyndo_app_model::business_capability::Contract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub configuration: Option<veyndo_app_model::configuration::Contract>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub price_rules: Vec<veyndo_app_model::price_rules::PriceRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<veyndo_app_model::settings::Setting>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slots: Vec<UiSlot>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub event_filters: Vec<veyndo_app_model::events::EventFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_delivery: Option<veyndo_app_model::events::EventDelivery>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surfaces: Vec<veyndo_app_model::surfaces::Surface>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub api_routes: Vec<veyndo_app_model::surfaces::ApiRoute>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intelligence: Option<veyndo_app_model::intelligence::Contract>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<veyndo_app_model::views::NativeView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schedules: Vec<veyndo_app_model::triggers::AppSchedule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schema_migrations: Vec<veyndo_app_model::evolution::Migration>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub webhooks: Vec<veyndo_app_model::triggers::AppWebhook>,
}

/// A refusal that names the contract field it is about.
pub(crate) fn refuse(pointer: &str, code: &str) -> Error {
    Error::validation(pointer, code.into())
}
/// Looks up the implementation a contract was issued for and proves it is still the same one.
pub(crate) fn implementation<'a>(
    contract: &CapabilityContract,
    implementations: &'a BTreeMap<String, Implementation>,
) -> Result<&'a Implementation> {
    let named = contract
        .implementation
        .as_ref()
        .ok_or_else(|| refuse("/contract/implementation", WITHOUT_ACTION))?;
    let found = implementations
        .get(&named.binding)
        .ok_or_else(|| conflict(IMPLEMENTATION_CHANGED))?;
    if named.binding != contract.id || found.digest() != named.digest {
        return Err(conflict(IMPLEMENTATION_CHANGED));
    }
    Ok(found)
}
/// The transition of a contract that leaves exactly one state.
fn edge(c: &CapabilityContract, index: usize) -> Result<(&StateTransition, &String)> {
    let at = c.transitions.get(index);
    at.zip(at.and_then(|t| t.from_states.first()))
        .filter(|(t, _)| t.from_states.len() == 1)
        .ok_or_else(|| refuse("/contract/transitions", CONTRADICTS))
}
/// Rebuilds the package action a contract was issued for: expressed fields come from the contract, everything else from its implementation.
pub(crate) fn action(c: &CapabilityContract, implementation: &Implementation) -> Result<Action> {
    let Implementation::Action {
        handler,
        entity,
        public,
        read_only,
        flow_allowed,
        permission,
        required_permissions,
        mcp,
        described,
        output_declared,
    } = implementation
    else {
        return Err(refuse("/contract/implementation", WITHOUT_ACTION));
    };
    Ok(Action {
        name: edge(c, 0)?.0.action.clone(),
        description: if *described {
            c.function.clone()
        } else {
            String::new()
        },
        handler: handler.clone(),
        entity: entity.clone(),
        input_schema: c.inputs.clone(),
        output_schema: output_declared.then(|| c.outputs.clone()),
        public: *public,
        read_only: *read_only,
        flow_allowed: *flow_allowed,
        permission: permission.clone(),
        required_permissions: required_permissions.clone(),
        mcp: *mcp,
    })
}
fn workflow(c: &CapabilityContract, implementation: &Implementation) -> Result<Workflow> {
    let Implementation::Workflow {
        entity: _,
        field,
        immutable_fields,
    } = implementation
    else {
        return Err(conflict(IMPLEMENTATION_CHANGED));
    };
    Ok(Workflow {
        field: field.clone(),
        initial: c.initial_state.clone(),
        transitions: (0..c.transitions.len())
            .map(|n| {
                edge(c, n).map(|(t, from)| RecordTransition {
                    from: from.clone(),
                    to: t.to_state.clone(),
                })
            })
            .collect::<Result<_>>()?,
        immutable_fields: immutable_fields.clone(),
    })
}
fn lifecycle(c: &CapabilityContract, implementation: &Implementation) -> Result<native::Contract> {
    let Implementation::Lifecycle {
        version,
        object,
        states,
        transitions,
    } = implementation
    else {
        return Err(conflict(IMPLEMENTATION_CHANGED));
    };
    if transitions.len() != c.transitions.len() {
        return Err(refuse("/contract/transitions", CONTRADICTS));
    }
    Ok(native::Contract {
        version: *version,
        object: object.clone(),
        states: states.clone(),
        transitions: transitions
            .iter()
            .enumerate()
            .map(|(n, bound)| {
                let LifecycleEdge {
                    label,
                    replaces,
                    required_permissions,
                    guards,
                } = bound.clone();
                edge(c, n).map(|(t, from)| native::Transition {
                    id: t.action.clone(),
                    from: from.clone(),
                    to: t.to_state.clone(),
                    label,
                    replaces,
                    required_permissions,
                    guards,
                })
            })
            .collect::<Result<_>>()?,
    })
}
fn hook(_: &CapabilityContract, implementation: &Implementation) -> Result<String> {
    match implementation {
        Implementation::CommerceHook { hook, .. } => Ok(hook.clone()),
        _ => Err(conflict(IMPLEMENTATION_CHANGED)),
    }
}
fn payment_method(
    c: &CapabilityContract,
    implementation: &Implementation,
) -> Result<ProviderMethod> {
    let Implementation::PaymentMethod {
        name,
        currencies,
        countries,
        capabilities,
        checkout,
        intent,
        delegated_credentials,
    } = implementation
    else {
        return Err(conflict(IMPLEMENTATION_CHANGED));
    };
    Ok(ProviderMethod {
        id: c.id.rsplit('.').next().unwrap_or_default().into(),
        name: name.clone(),
        currencies: currencies.clone(),
        countries: countries.clone(),
        capabilities: capabilities.clone(),
        checkout: checkout.clone(),
        intent: intent.clone(),
        delegated_credentials: delegated_credentials.clone(),
    })
}

/// The contracts of one report by id; every one of them must be used exactly once.
struct Contracts<'a> {
    by_id: BTreeMap<&'a str, &'a CapabilityContract>,
    binding: &'a PackageBinding,
    used: BTreeSet<&'a str>,
}
impl<'a> Contracts<'a> {
    fn of(report: &'a ManifestContractReport, binding: &'a PackageBinding) -> Result<Self> {
        let mut by_id = BTreeMap::new();
        for contract in &report.contracts {
            contract
                .validate_structure()
                .map_err(|e| refuse("/contracts", &e))?;
            if by_id.insert(contract.id.as_str(), contract).is_some() {
                return Err(refuse("/contracts", "Repeated capability contract"));
            }
        }
        Ok(Self {
            by_id,
            binding,
            used: BTreeSet::new(),
        })
    }
    fn restore<T: Clone>(
        &mut self,
        element: &'a Element<T>,
        rebuild: impl Fn(&CapabilityContract, &Implementation) -> Result<T>,
    ) -> Result<T> {
        match element {
            Element::Source(value) => Ok((**value).clone()),
            Element::Contract(id) => {
                let contract = *self
                    .by_id
                    .get(id.as_str())
                    .ok_or_else(|| conflict(IMPLEMENTATION_CHANGED))?;
                if !self.used.insert(id.as_str()) {
                    return Err(conflict(IMPLEMENTATION_CHANGED));
                }
                rebuild(
                    contract,
                    implementation(contract, &self.binding.implementations)?,
                )
            }
        }
    }
    fn restore_all<T: Clone>(
        &mut self,
        elements: &'a [Element<T>],
        rebuild: impl Fn(&CapabilityContract, &Implementation) -> Result<T>,
    ) -> Result<Vec<T>> {
        elements
            .iter()
            .map(|element| self.restore(element, &rebuild))
            .collect()
    }
    /// A contract nothing in the package implements cannot disappear silently.
    fn finish(&self) -> Result<()> {
        match self.by_id.keys().find(|id| !self.used.contains(*id)) {
            Some(id) => Err(refuse(&format!("/contracts/{id}"), WITHOUT_ACTION)),
            None => Ok(()),
        }
    }
}

/// Rebuilds the manifest a report was issued from. Contract fields win where a contract can express the fact; the contracts derived from the result must equal the given ones, so a change the package cannot carry is refused instead of being dropped.
pub(crate) fn contracts_to_manifest(report: &ManifestContractReport) -> Result<Manifest> {
    let binding = report
        .binding
        .as_ref()
        .ok_or_else(|| refuse("/binding", WITHOUT_BINDING))?;
    let mut contracts = Contracts::of(report, binding)?;
    let PackageFacts {
        name,
        category,
        license,
        origin,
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
    } = binding.package.clone();
    let manifest = Manifest {
        id: report.app_id.clone(),
        version: report.version.clone(),
        core_api: report.core_api.clone(),
        runtime: report.runtime.clone(),
        name,
        category,
        license,
        origin,
        distribution,
        presentation,
        capability,
        lifecycles: contracts.restore_all(&binding.lifecycles, lifecycle)?,
        permissions: report.permissions.clone(),
        configuration,
        price_rules,
        settings,
        commerce_hooks: binding
            .commerce_hooks
            .as_ref()
            .map(|bound| {
                Ok::<_, Error>(commerce_hooks::Contract {
                    source: bound.source.clone(),
                    hooks: contracts.restore_all(&bound.hooks, hook)?,
                    records: bound.records.clone(),
                    program: bound.program.clone(),
                })
            })
            .transpose()?,
        payment_provider: binding
            .payment_provider
            .as_ref()
            .map(|bound| {
                Ok::<_, Error>(ProviderContract {
                    api_version: bound.api_version.clone(),
                    methods: contracts.restore_all(&bound.methods, payment_method)?,
                })
            })
            .transpose()?,
        entities: binding
            .entities
            .iter()
            .map(|bound| {
                let mut entity = bound.entity.clone();
                entity.workflow = bound
                    .workflow
                    .as_ref()
                    .map(|w| contracts.restore(w, workflow))
                    .transpose()?;
                Ok(entity)
            })
            .collect::<Result<_>>()?,
        slots,
        actions: contracts.restore_all(&binding.actions, action)?,
        events: report.events.clone(),
        event_filters,
        event_delivery,
        surfaces,
        api_routes,
        intelligence,
        views,
        schedules,
        schema_migrations,
        webhooks,
    };
    contracts.finish()?;
    agree(report, &manifest, binding)?;
    Ok(manifest)
}
/// Derives the report again and names the first field of the given one the package would not produce.
fn agree(
    report: &ManifestContractReport,
    manifest: &Manifest,
    binding: &PackageBinding,
) -> Result<()> {
    let again = derive(
        manifest,
        binding.contract.as_ref(),
        report.active,
        &binding.resolution,
    );
    for given in &report.contracts {
        let derived = again.contracts.iter().find(|c| c.id == given.id);
        let difference = match derived {
            Some(derived) => first_difference(given, derived),
            None => Some("id".into()),
        };
        if let Some(field) = difference {
            return Err(refuse(
                &format!("/contracts/{}/{field}", given.id),
                CONTRADICTS,
            ));
        }
    }
    let summary = |r: &ManifestContractReport| {
        json!([
            r.contracts.len(),
            r.substrate,
            r.ring,
            r.surfaces,
            r.unmapped_gaps
        ])
    };
    if summary(report) != summary(&again) {
        return Err(refuse("/contracts", CONTRADICTS));
    }
    Ok(())
}
/// The first contract field, in wire order, two contracts disagree on.
pub(crate) fn first_difference(a: &CapabilityContract, b: &CapabilityContract) -> Option<String> {
    let (a, b) = (json!(a), json!(b));
    let fields = |v: &Value| v.as_object().cloned().unwrap_or_default();
    let (a, b) = (fields(&a), fields(&b));
    a.keys()
        .chain(b.keys())
        .find(|key| a.get(*key) != b.get(*key))
        .cloned()
}
/// Whether the rebuilt manifest is the one the report was issued from.
pub(crate) fn unchanged(report: &ManifestContractReport, manifest: &Manifest) -> bool {
    report
        .binding
        .as_ref()
        .is_some_and(|b| b.manifest_digest == canonical_digest(manifest))
}
