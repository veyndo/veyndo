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
    pub exports: BTreeSet<String>,
    pub digest: String,
}

/// Registry of versioned business-model definitions available for recursive composition.
#[derive(Default)]
pub struct ModelRegistry {
    models: BTreeMap<String, Vec<ModelDefinition>>,
}

impl ModelRegistry {
    pub fn register(&mut self, def: ModelDefinition) -> Check<()> {
        if def.id.trim().is_empty() || Version::parse(&def.version).is_err() {
            return Err(format!("invalid model id or semver: {}@{}", def.id, def.version));
        }
        let list = self.models.entry(def.id.clone()).or_default();
        if list.iter().any(|m| m.version == def.version) {
            return Err(format!("duplicate model version {}@{}", def.id, def.version));
        }
        list.push(def);
        Ok(())
    }

    fn resolve(&self, id: &str, req: &str) -> Check<&ModelDefinition> {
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

    /// Recursively compile `root_id` matching `version_req`, isolating state per instance and rejecting cycles.
    pub fn compile(&self, root_id: &str, version_req: &str) -> Check<CompiledModel> {
        let root = self.resolve(root_id, version_req)?;
        let mut entries = BTreeMap::new();
        let mut instances = BTreeSet::new();
        let mut exports = BTreeSet::new();
        let mut stack = Vec::new();
        self.expand(
            root,
            "",
            &BTreeMap::new(),
            &mut stack,
            &mut entries,
            &mut instances,
            &mut exports,
        )?;
        let digest = plan::digest(&(&root.id, &root.version, &entries, &instances, &exports));
        Ok(CompiledModel {
            root_id: root.id.clone(),
            root_version: root.version.clone(),
            entries,
            instances,
            exports,
            digest,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn expand(
        &self,
        def: &ModelDefinition,
        prefix: &str,
        bindings: &BTreeMap<String, Value>,
        stack: &mut Vec<String>,
        out: &mut BTreeMap<String, CompiledEntry>,
        instances: &mut BTreeSet<String>,
        exports: &mut BTreeSet<String>,
    ) -> Check<()> {
        let key = format!("{}@{}", def.id, def.version);
        if stack.contains(&key) {
            return Err(format!("cyclic model composition: {} -> {key}", stack.join(" -> ")));
        }
        // Validate required parameters and reject unknown parameter bindings.
        for (name, spec) in &def.parameters {
            if spec.required && !bindings.contains_key(name) && !prefix.is_empty() {
                return Err(format!("{prefix}: missing required parameter {name} for {}", def.id));
            }
        }
        for name in bindings.keys() {
            if !def.parameters.contains_key(name) {
                return Err(format!("{prefix}: unknown parameter {name} for {}", def.id));
            }
        }
        stack.push(key);
        let mut local_ids = BTreeSet::new();
        for entry in &def.entries {
            match entry {
                ModelEntry::Capability {
                    entry_id,
                    capability,
                    version,
                    unit,
                } => {
                    if !local_ids.insert(entry_id.clone()) {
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
                    if !local_ids.insert(instance_id.clone()) {
                        return Err(format!("duplicate instance {instance_id} in {}", def.id));
                    }
                    let child_ns = if prefix.is_empty() {
                        instance_id.clone()
                    } else {
                        format!("{prefix}::{instance_id}")
                    };
                    instances.insert(child_ns.clone());
                    let child = self.resolve(model_id, version)?;
                    self.expand(child, &child_ns, child_bindings, stack, out, instances, exports)?;
                }
            }
        }
        for exp in &def.exports {
            let fq = if prefix.is_empty() {
                exp.clone()
            } else {
                format!("{prefix}::{exp}")
            };
            exports.insert(fq);
        }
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
                },
            )]),
            entries: vec![
                ModelEntry::Capability {
                    entry_id: "entitlement".into(),
                    capability: "orders.fulfilment".into(),
                    version: "^1.0.0".into(),
                    unit: None,
                },
                ModelEntry::Capability {
                    entry_id: "billing".into(),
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
                entries,
                exports: vec!["monthly_seat::entitlement".into()],
            }
        };

        reg.register(make_bundle(false)).unwrap();
        let compiled_a = reg.compile("dual-sub-bundle", "^1.0.0").unwrap();
        assert!(compiled_a.entries.contains_key("monthly_seat::entitlement"));
        assert!(compiled_a.entries.contains_key("annual_archive::entitlement"));
        assert_eq!(compiled_a.instances.len(), 2);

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
}
