//! Recursive business-model compiler with isolated sub-model instances, cycle detection, unit checks and order-invariant digests (N05).
use crate::{Check, plan};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Typed parameter declared by a reusable business model.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ParameterSpec {
    pub value_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximum: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
}

/// One entry inside a model definition: either a capability leaf or a nested sub-model instance.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ModelEntry {
    Capability {
        entry_id: String,
        capability: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        provider: Option<String>,
        version: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
    },
    SubModel {
        instance_id: String,
        model_id: String,
        version: String,
        #[serde(default)]
        bindings: BTreeMap<String, Value>,
    },
}

/// Reusable, versioned business-model module that can be nested inside other models.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelDefinition {
    pub id: String,
    pub version: String,
    #[serde(default)]
    pub parameters: BTreeMap<String, ParameterSpec>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, Value>,
    pub entries: Vec<ModelEntry>,
    #[serde(default)]
    pub exports: Vec<String>,
}

/// Flattened, namespace-isolated entry produced by the recursive compiler.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompiledEntry {
    pub namespace: String,
    pub entry_id: String,
    pub capability: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

/// Deterministic, order-invariant compiled representation of a recursive model graph.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompiledModel {
    pub root_id: String,
    pub root_version: String,
    pub entries: BTreeMap<String, CompiledEntry>,
    pub instances: BTreeSet<String>,
    #[serde(default)]
    pub instance_models: BTreeMap<String, String>,
    pub exports: BTreeSet<String>,
    #[serde(default)]
    pub instance_exports: BTreeMap<String, BTreeSet<String>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parameter_bindings: BTreeMap<String, BTreeMap<String, Value>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parameter_specs: BTreeMap<String, ParameterSpec>,
    pub digest: String,
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

fn known_unit(unit: &str) -> bool {
    matches!(
        unit,
        "calendar_period"
            | "second"
            | "minute"
            | "hour"
            | "day"
            | "month"
            | "year"
            | "seat"
            | "unit"
            | "slot"
            | "device"
            | "reading"
            | "request"
            | "kwh"
            | "kg"
            | "minor"
            | "basis_points"
            | "EUR"
            | "USD"
            | "GBP"
            | "JPY"
            | "CHF"
    )
}

impl ParameterSpec {
    fn validate(&self, value: Option<&Value>) -> Check<()> {
        let integer = self.value_type == "integer";
        if !matches!(self.value_type.as_str(), "integer" | "string" | "boolean")
            || self
                .minimum
                .zip(self.maximum)
                .is_some_and(|(lo, hi)| lo > hi)
            || (!integer && (self.minimum.is_some() || self.maximum.is_some()))
            || self.unit.as_deref().is_some_and(|u| {
                !known_unit(u)
                    || if u == "calendar_period" {
                        self.value_type != "string"
                    } else {
                        !integer
                    }
            })
        {
            return Err("unknown parameter type, incompatible unit or invalid limits".into());
        }
        let Some(v) = value else { return Ok(()) };
        let valid = match self.value_type.as_str() {
            "integer" => v.as_i64().is_some_and(|n| {
                self.minimum.is_none_or(|m| n >= m) && self.maximum.is_none_or(|m| n <= m)
            }),
            "boolean" => v.is_boolean(),
            "string" => v.as_str().is_some_and(|s| {
                s.len() <= 512
                    && !s.contains("${")
                    && !s.starts_with('=')
                    && (self.unit.as_deref() != Some("calendar_period")
                        || matches!(s, "day" | "week" | "month" | "quarter" | "year"))
            }),
            _ => false,
        };
        if !valid {
            return Err("invalid typed parameter value".into());
        }
        Ok(())
    }
}

/// The fully resolved model. Each entry points at an exact installation and version.
/// Contracts and provider source digests are part of the content address.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelLock {
    #[serde(flatten)]
    pub graph: CompiledModel,
    pub provider_digests: BTreeMap<String, String>,
    pub requirements: BTreeMap<String, BTreeSet<String>>,
    pub task_graph: BTreeMap<String, BTreeMap<String, TaskBinding>>,
    pub composition_digest: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskBinding {
    pub digest: String,
    pub operations: BTreeSet<String>,
}

impl ModelLock {
    pub fn providers(&self) -> BTreeMap<String, String> {
        self.graph
            .entries
            .values()
            .filter_map(|e| Some((e.provider.clone()?, e.version.clone())))
            .collect()
    }
    pub fn verify(&self, project: &plan::ProjectLock) -> Check<()> {
        let mut canonical = self.clone();
        canonical.graph.digest.clear();
        if self.graph.digest != plan::digest(&canonical) {
            return Err("model lock digest mismatch".into());
        }
        for (key, digest) in &self.provider_digests {
            if project
                .providers
                .get(key)
                .is_none_or(|p| plan::digest(p) != *digest)
            {
                return Err(format!("installation changed for {key}"));
            }
        }
        Ok(())
    }
}

pub fn compile_model(mut graph: CompiledModel, project: &plan::ProjectLock) -> Check<ModelLock> {
    let mut provider_digests = BTreeMap::new();
    let mut requirements = BTreeMap::new();
    let mut task_graph = BTreeMap::new();
    for (name, entry) in &mut graph.entries {
        let mut candidates = project.providers.iter().filter(|(k, p)| {
            p.capability == entry.capability && entry.provider.as_ref().is_none_or(|key| key == *k)
        });
        let (key, p) = candidates
            .next()
            .ok_or_else(|| format!("{name}: no installed provider"))?;
        let req = VersionReq::parse(&entry.version).map_err(|e| e.to_string())?;
        if candidates.next().is_some()
            || !req.matches(&Version::parse(&p.version).map_err(|e| e.to_string())?)
        {
            return Err(format!("{name}: ambiguous provider or unsatisfied version"));
        }
        let unit = p.instance.as_ref().and_then(|i| i.unit.as_ref());
        if entry
            .unit
            .as_ref()
            .is_some_and(|u| unit.map_or_else(|| !known_unit(u), |v| v != u))
        {
            return Err(format!("{name}: unknown or incompatible unit"));
        }
        entry.unit = entry.unit.clone().or_else(|| unit.cloned());
        entry.provider = Some(key.clone());
        entry.version = p.version.clone();
        provider_digests.insert(key.clone(), plan::digest(p));
        requirements.insert(name.clone(), p.bound.keys().cloned().collect());
        let tasks = if p.tasks.is_empty() {
            crate::tasks::default_tasks(&entry.capability)
        } else {
            p.tasks.clone()
        };
        let mut nodes = BTreeMap::new();
        for task in tasks {
            let operations = task
                .actions
                .iter()
                .map(|action| action.operation.clone())
                .collect();
            let node = TaskBinding {
                digest: plan::digest(&task),
                operations,
            };
            if nodes.insert(task.id, node).is_some() {
                return Err(format!("{name}: duplicate task"));
            }
        }
        task_graph.insert(name.clone(), nodes);
    }
    let mut lock = ModelLock {
        composition_digest: std::mem::take(&mut graph.digest),
        graph,
        provider_digests,
        requirements,
        task_graph,
    };
    lock.graph.digest = plan::digest(&lock);
    Ok(lock)
}

/// Registry of versioned business-model definitions available for recursive composition.
#[derive(Default)]
pub struct ModelRegistry {
    models: BTreeMap<String, Vec<ModelDefinition>>,
}

impl ModelRegistry {
    pub fn register(&mut self, def: ModelDefinition) -> Check<()> {
        if def.id.bytes().any(|b| b.is_ascii_uppercase())
            || !Version::parse(&def.version).is_ok_and(|v| v.build.is_empty())
        {
            return Err(format!(
                "invalid model id or semver: {}@{}",
                def.id, def.version
            ));
        }
        if !identifier(&def.id)
            || def.entries.is_empty()
            || def.entries.len() > 128
            || def.parameters.len() > 64
        {
            return Err("invalid model id or size".into());
        }
        for (name, spec) in &def.parameters {
            if !identifier(name) {
                return Err(format!("invalid parameter {name}"));
            }
            spec.validate(spec.default.as_ref())?;
            spec.validate(def.values.get(name))?;
        }
        let list = self.models.entry(def.id.clone()).or_default();
        if list.iter().any(|m| m.version == def.version) {
            return Err(format!(
                "duplicate model version {}@{}",
                def.id, def.version
            ));
        }
        list.push(def);
        Ok(())
    }

    pub fn resolve(&self, id: &str, req: &str) -> Check<&ModelDefinition> {
        let parsed = VersionReq::parse(req)
            .map_err(|e| format!("invalid version requirement {req} for {id}: {e}"))?;
        let mut matches: Vec<(&ModelDefinition, Version)> = self
            .models
            .get(id)
            .into_iter()
            .flatten()
            .filter_map(|m| {
                let v = Version::parse(&m.version).ok()?;
                parsed.matches(&v).then_some((m, v))
            })
            .collect();
        if matches.is_empty() {
            return Err(format!("no model matching {id} {req}"));
        }
        matches.sort_by(|a, b| b.1.cmp(&a.1));
        Ok(matches[0].0)
    }

    /// Recursively compile `root_id` matching `version_req`, isolating state and parameter values per instance and rejecting cycles.
    pub fn compile(&self, root_id: &str, version_req: &str) -> Check<CompiledModel> {
        let root = self.resolve(root_id, version_req)?;
        let mut entries = BTreeMap::new();
        let mut instances = BTreeSet::new();
        let mut instance_exports = BTreeMap::new();
        let mut parameter_bindings = BTreeMap::new();
        let mut parameter_specs = BTreeMap::new();
        let mut stack = Vec::new();
        let mut instance_models = BTreeMap::new();
        self.expand(
            root,
            "",
            &root.values,
            &mut stack,
            &mut instance_models,
            &mut entries,
            &mut instances,
            &mut instance_exports,
            &mut parameter_bindings,
            &mut parameter_specs,
        )?;
        let digest = plan::digest(&(
            &root.id,
            &root.version,
            &entries,
            &instances,
            &instance_models,
            &instance_exports,
            &parameter_bindings,
            &parameter_specs,
        ));
        Ok(CompiledModel {
            root_id: root.id.clone(),
            root_version: root.version.clone(),
            entries,
            instances,
            instance_models,
            exports: instance_exports.get("").cloned().unwrap_or_default(),
            instance_exports,
            parameter_bindings,
            parameter_specs,
            digest,
        })
    }

    fn resolve_parameters(
        def: &ModelDefinition,
        prefix: &str,
        bindings: &BTreeMap<String, Value>,
        parameter_specs: &mut BTreeMap<String, ParameterSpec>,
    ) -> Check<BTreeMap<String, Value>> {
        // Validate required parameters and reject unknown parameter bindings.
        let mut effective = BTreeMap::new();
        for (name, spec) in &def.parameters {
            let scoped_name = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}::{name}")
            };
            parameter_specs.insert(scoped_name, spec.clone());
            if let Some(val) = bindings
                .get(name)
                .or_else(|| def.values.get(name))
                .or(spec.default.as_ref())
            {
                spec.validate(Some(val))?;
                effective.insert(name.clone(), val.clone());
            } else if spec.required && !prefix.is_empty() {
                return Err(format!(
                    "{prefix}: missing required parameter {name} for {}",
                    def.id
                ));
            }
        }
        for (name, val) in bindings {
            if !def.parameters.contains_key(name) {
                return Err(format!("{prefix}: unknown parameter {name} for {}", def.id));
            }
            effective.insert(name.clone(), val.clone());
        }
        for (name, val) in &def.values {
            if !def.parameters.contains_key(name) {
                return Err(format!(
                    "{prefix}: unknown parameter value {name} for {}",
                    def.id
                ));
            }
            effective.entry(name.clone()).or_insert_with(|| val.clone());
        }
        Ok(effective)
    }

    #[allow(clippy::too_many_arguments)]
    fn expand(
        &self,
        def: &ModelDefinition,
        prefix: &str,
        bindings: &BTreeMap<String, Value>,
        stack: &mut Vec<String>,
        instance_models: &mut BTreeMap<String, String>,
        out: &mut BTreeMap<String, CompiledEntry>,
        instances: &mut BTreeSet<String>,
        instance_exports: &mut BTreeMap<String, BTreeSet<String>>,
        parameter_bindings: &mut BTreeMap<String, BTreeMap<String, Value>>,
        parameter_specs: &mut BTreeMap<String, ParameterSpec>,
    ) -> Check<()> {
        let key = format!("{}@{}", def.id, def.version);
        if stack.len() >= 32 || instances.len() > 1024 || out.len() > 4096 {
            return Err("model expansion exceeds limits".into());
        }
        instance_models.insert(prefix.to_owned(), key.clone());
        if stack.contains(&key) {
            return Err(format!(
                "cyclic model composition: {} -> {key}",
                stack.join(" -> ")
            ));
        }
        let effective = Self::resolve_parameters(def, prefix, bindings, parameter_specs)?;
        if !effective.is_empty() {
            parameter_bindings.insert(prefix.to_string(), effective);
        }
        stack.push(key);
        let mut local_ids = BTreeSet::new();
        for entry in &def.entries {
            match entry {
                ModelEntry::Capability {
                    entry_id,
                    capability,
                    provider,
                    version,
                    unit,
                } => {
                    if !identifier(entry_id)
                        || capability.is_empty()
                        || VersionReq::parse(version).is_err()
                        || !local_ids.insert(entry_id.clone())
                    {
                        return Err(format!("duplicate entry {entry_id} in {}", def.id));
                    }
                    let fq = if prefix.is_empty() {
                        entry_id.clone()
                    } else {
                        format!("{prefix}::{entry_id}")
                    };
                    out.insert(
                        fq,
                        CompiledEntry {
                            namespace: prefix.into(),
                            entry_id: entry_id.clone(),
                            capability: capability.clone(),
                            provider: provider.clone(),
                            version: version.clone(),
                            unit: unit.clone(),
                        },
                    );
                }
                ModelEntry::SubModel {
                    instance_id,
                    model_id,
                    version,
                    bindings: child_bindings,
                } => {
                    if !identifier(instance_id) || !local_ids.insert(instance_id.clone()) {
                        return Err(format!("duplicate instance {instance_id} in {}", def.id));
                    }
                    let child_ns = if prefix.is_empty() {
                        instance_id.clone()
                    } else {
                        format!("{prefix}::{instance_id}")
                    };
                    instances.insert(child_ns.clone());
                    let child = self.resolve(model_id, version)?;
                    self.expand(
                        child,
                        &child_ns,
                        child_bindings,
                        stack,
                        instance_models,
                        out,
                        instances,
                        instance_exports,
                        parameter_bindings,
                        parameter_specs,
                    )?;
                }
            }
        }
        let mut exported = BTreeSet::new();
        for exp in &def.exports {
            let fq = if prefix.is_empty() {
                exp.clone()
            } else {
                format!("{prefix}::{exp}")
            };
            if !out.contains_key(&fq) {
                return Err(format!("unknown export {fq}"));
            }
            if let Some((child, rest)) = exp.split_once("::") {
                let child = if prefix.is_empty() {
                    child.to_string()
                } else {
                    format!("{prefix}::{child}")
                };
                if !instance_exports
                    .get(&child)
                    .is_some_and(|visible| visible.contains(rest))
                {
                    return Err(format!("private child export {fq}"));
                }
            }
            if !exported.insert(exp.clone()) {
                return Err(format!("duplicate export {fq}"));
            }
        }
        // Unrestricted leaf-only definitions predate explicit exports. They expose
        // their local capability entries but never re-export a nested dependency.
        if def.exports.is_empty() {
            exported.extend(def.entries.iter().filter_map(|e| match e {
                ModelEntry::Capability { entry_id, .. } => Some(entry_id.clone()),
                _ => None,
            }));
        }
        instance_exports.insert(prefix.to_owned(), exported);
        stack.pop();
        Ok(())
    }
}

/// CLI entrypoint for `--model-compile FILE ROOT [VERSION_REQ]`.
pub fn run(args: Vec<String>) -> Check<String> {
    let [file, root, rest @ ..] = args.as_slice() else {
        return Err("usage: --model-compile MODELS_JSON ROOT_ID [VERSION_REQ]".into());
    };
    let version_req = rest.first().map(String::as_str).unwrap_or("*");
    let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let defs: Vec<ModelDefinition> =
        serde_json::from_slice(&bytes).map_err(|e| format!("{file}: {e}"))?;
    let mut reg = ModelRegistry::default();
    for def in defs {
        reg.register(def)?;
    }
    let compiled = reg.compile(root, version_req)?;
    serde_json::to_string_pretty(&compiled).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn exact_provider_unit_and_task_provenance_are_frozen() {
        let mut registry = ModelRegistry::default();
        let model = json!({"id":"desk","version":"1.0.0","parameters":{"seats":{"required":true,"valueType":"integer","minimum":1,"maximum":8,"unit":"seat"}},"values":{"seats":3},
            "entries":[{"kind":"capability","entryId":"grant","capability":"orders.fulfilment","provider":"alternate","unit":"seat","version":"^1"}]});
        for invalid in [json!("3"), json!({"eval":"3"}), json!(9), json!(0)] {
            let mut def = model.clone();
            def["values"]["seats"] = invalid;
            assert!(
                registry
                    .register(serde_json::from_value(def).unwrap())
                    .is_err()
            );
        }
        registry
            .register(serde_json::from_value(model).unwrap())
            .unwrap();
        let graph = registry.compile("desk", "*").unwrap();
        let mut project:plan::ProjectLock=serde_json::from_value(json!({"format":1,"source":"test","roots":["alternate"],"order":["alternate"],"providers":{"alternate":{"capability":"orders.fulfilment","version":"1.8.2","contractHash":"c","sourceHash":"s","bound":{},"instance":{"name":"alternate","unit":"seat"}}},"selected":plan::Contributions::default()})).unwrap();
        let lock = compile_model(graph.clone(), &project).unwrap();
        assert_eq!(lock.providers()["alternate"], "1.8.2");
        assert!(!lock.task_graph["grant"].is_empty());
        lock.verify(&project).unwrap();
        let mut altered = lock.clone();
        altered
            .graph
            .parameter_bindings
            .get_mut("")
            .unwrap()
            .insert("seats".into(), json!(1));
        assert!(altered.verify(&project).is_err());
        project.providers.get_mut("alternate").unwrap().source_hash = "changed".into();
        assert!(lock.verify(&project).is_err());
        assert_ne!(
            lock.graph.digest,
            compile_model(graph.clone(), &project).unwrap().graph.digest
        );
        project
            .providers
            .get_mut("alternate")
            .unwrap()
            .instance
            .as_mut()
            .unwrap()
            .unit = Some("hour".into());
        assert!(compile_model(graph, &project).is_err());
    }

    #[test]
    fn recursive_models_isolate_multiple_instances_and_are_order_invariant() {
        let mut reg = ModelRegistry::default();
        reg.register(ModelDefinition {
            id: "recurring-access".into(),
            version: "1.0.0".into(),
            parameters: BTreeMap::from([(
                "period".into(),
                ParameterSpec {
                    value_type: "string".into(),
                    unit: Some("calendar_period".into()),
                    required: true,
                    minimum: None,
                    maximum: None,
                    default: None,
                },
            )]),
            values: BTreeMap::new(),
            entries: vec![
                ModelEntry::Capability {
                    entry_id: "entitlement".into(),
                    provider: None,
                    capability: "orders.fulfilment".into(),
                    version: "^1.0.0".into(),
                    unit: None,
                },
                ModelEntry::Capability {
                    entry_id: "billing".into(),
                    provider: None,
                    capability: "payments.settlement".into(),
                    version: "^1.0.0".into(),
                    unit: Some("EUR".into()),
                },
            ],
            exports: vec!["entitlement".into()],
        })
        .unwrap();

        let make_bundle = |reversed: bool| {
            let mut entries = vec![
                ModelEntry::SubModel {
                    instance_id: "monthly_seat".into(),
                    model_id: "recurring-access".into(),
                    version: "^1.0.0".into(),
                    bindings: BTreeMap::from([("period".into(), json!("month"))]),
                },
                ModelEntry::SubModel {
                    instance_id: "annual_archive".into(),
                    model_id: "recurring-access".into(),
                    version: "^1.0.0".into(),
                    bindings: BTreeMap::from([("period".into(), json!("year"))]),
                },
            ];
            if reversed {
                entries.reverse();
            }
            ModelDefinition {
                id: "dual-sub-bundle".into(),
                version: "1.0.0".into(),
                parameters: BTreeMap::new(),
                values: BTreeMap::new(),
                entries,
                exports: vec!["monthly_seat::entitlement".into()],
            }
        };

        reg.register(make_bundle(false)).unwrap();
        let compiled_a = reg.compile("dual-sub-bundle", "^1.0.0").unwrap();
        assert!(compiled_a.entries.contains_key("monthly_seat::entitlement"));
        assert!(
            compiled_a
                .entries
                .contains_key("annual_archive::entitlement")
        );
        assert_eq!(compiled_a.instances.len(), 2);

        assert!(compiled_a.exports.contains("monthly_seat::entitlement"));
        assert!(!compiled_a.exports.contains("annual_archive::entitlement"));
        let mut hidden = make_bundle(false);
        hidden.exports.clear();
        let mut scoped = ModelRegistry::default();
        scoped
            .register(reg.models["recurring-access"][0].clone())
            .unwrap();
        scoped.register(hidden).unwrap();
        assert_ne!(
            compiled_a.digest,
            scoped.compile("dual-sub-bundle", "*").unwrap().digest
        );
        let mut reg_b = ModelRegistry::default();
        reg_b
            .register(reg.models["recurring-access"][0].clone())
            .unwrap();
        reg_b.register(make_bundle(true)).unwrap();
        let compiled_b = reg_b.compile("dual-sub-bundle", "^1.0.0").unwrap();
        assert_eq!(compiled_a.digest, compiled_b.digest);
    }

    #[test]
    fn cyclic_models_fail_with_explicit_path() {
        let mut reg = ModelRegistry::default();
        reg.register(ModelDefinition {
            id: "a".into(),
            version: "1.0.0".into(),
            parameters: BTreeMap::new(),
            values: BTreeMap::new(),
            entries: vec![ModelEntry::SubModel {
                instance_id: "b1".into(),
                model_id: "b".into(),
                version: "^1.0.0".into(),
                bindings: BTreeMap::new(),
            }],
            exports: vec![],
        })
        .unwrap();
        reg.register(ModelDefinition {
            id: "b".into(),
            version: "1.0.0".into(),
            parameters: BTreeMap::new(),
            values: BTreeMap::new(),
            entries: vec![ModelEntry::SubModel {
                instance_id: "a1".into(),
                model_id: "a".into(),
                version: "^1.0.0".into(),
                bindings: BTreeMap::new(),
            }],
            exports: vec![],
        })
        .unwrap();
        let err = reg.compile("a", "^1.0.0").unwrap_err();
        assert!(err.contains("cyclic model composition"));
    }

    #[test]
    fn parameter_values_change_compiled_representation_and_digest() {
        let make = |period: &str| {
            let mut reg = ModelRegistry::default();
            reg.register(ModelDefinition {
                id: "child".into(),
                version: "1.0.0".into(),
                parameters: BTreeMap::from([(
                    "period".into(),
                    ParameterSpec {
                        value_type: "string".into(),
                        unit: None,
                        required: true,
                        minimum: None,
                        maximum: None,
                        default: None,
                    },
                )]),
                values: BTreeMap::new(),
                entries: vec![ModelEntry::Capability {
                    entry_id: "seat".into(),
                    provider: None,
                    capability: "orders.fulfilment".into(),
                    version: "^1.0.0".into(),
                    unit: None,
                }],
                exports: vec!["seat".into()],
            })
            .unwrap();
            reg.register(ModelDefinition {
                id: "parent".into(),
                version: "1.0.0".into(),
                parameters: BTreeMap::new(),
                values: BTreeMap::new(),
                entries: vec![ModelEntry::SubModel {
                    instance_id: "plan".into(),
                    model_id: "child".into(),
                    version: "^1.0.0".into(),
                    bindings: BTreeMap::from([("period".into(), json!(period))]),
                }],
                exports: vec!["plan::seat".into()],
            })
            .unwrap();
            reg.compile("parent", "^1.0.0").unwrap()
        };

        let monthly = make("month");
        let yearly = make("year");
        assert_ne!(monthly.parameter_bindings, yearly.parameter_bindings);
        assert_ne!(monthly.digest, yearly.digest);
    }
}
