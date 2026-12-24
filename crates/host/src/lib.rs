//! Domain-independent module contracts and deterministic dependency traversal.
pub mod action_space;
pub mod agent_surface;
pub mod agreement;
pub mod autonomous;
pub mod business_package;
pub mod capability_contract;
pub mod composition;
pub mod design_system;
mod edit;
pub mod glass;
pub mod glass_definition;
pub mod glass_operations;
pub mod glass_regions;
mod glass_render;
pub mod glass_studio;
pub mod glass_text;
pub mod goal_spec;
pub mod lifecycle;
pub mod local;
pub mod model_relations;
pub mod module;
pub mod operations;
pub mod plan;
pub mod process;
pub mod profile;
#[cfg(feature = "kernel")]
pub mod registry;
pub mod resolved_plan;
pub mod surface_channels;
pub mod tasks;
pub mod templates;
pub mod ui_generator;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub type Catalog = BTreeMap<String, Module>;
pub type Check<T> = Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Binding {
    Required,
    Optional,
    Projection,
    Host,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OperationRef {
    pub has_output: bool,
    pub requires_approval: bool,
    pub schema_hash: String,
    pub permissions: Vec<String>,
    pub requires: Vec<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Module {
    pub id: String,
    pub version: String,
    pub bindings: BTreeMap<String, Binding>,
    pub operations: BTreeMap<String, OperationRef>,
    pub ports: Vec<String>,
    pub routes: Vec<String>,
    pub events: Vec<String>,
    pub migrations: Vec<String>,
    pub surfaces: Vec<String>,
    pub studio: Vec<String>,
    pub tables: Vec<String>,
    pub tests: Vec<String>,
    pub contract_hash: String,
    pub source_hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<PackageRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capability: Option<ModuleCapability>,
}

/// What a native module is for: its localized title and the states its own operations move between.
/// A module without operations has none, so nothing can present it as a callable capability.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModuleCapability {
    /// Title by interface language.
    pub title: BTreeMap<String, String>,
    pub pattern: String,
    pub states: Vec<String>,
    pub initial_state: String,
    pub primary_operation: String,
    pub transitions: Vec<ModuleTransition>,
    /// The agreement verb (`commerce.eis.<verb>`) through which a buyer or merchant uses this capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agreement_verb: Option<String>,
}

/// One state change and the module operation that performs it.
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleTransition {
    pub operation: String,
    pub from: Vec<String>,
    pub to: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PackageRef {
    pub digest: String,
    pub contract_digest: Option<String>,
    pub permissions: BTreeSet<String>,
    pub ports: BTreeMap<String, PortRef>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PortRef {
    pub provider: String,
    pub version: String,
    pub action: String,
    pub schema_hash: String,
}

pub fn visit<'a>(
    modules: &'a Catalog,
    name: &'a str,
    visiting: &mut BTreeSet<&'a str>,
    ordered: &mut Vec<&'a str>,
) -> Check<()> {
    if ordered.contains(&name) {
        return Ok(());
    }
    if !visiting.insert(name) {
        return Err(format!("required module cycle through {name}"));
    }
    let module = modules
        .get(name)
        .ok_or_else(|| format!("unknown module {name}"))?;
    for (provider, binding) in &module.bindings {
        if *binding == Binding::Required {
            visit(modules, provider, visiting, ordered)?;
        }
    }
    visiting.remove(name);
    ordered.push(name);
    Ok(())
}
