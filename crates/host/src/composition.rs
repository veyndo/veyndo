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
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parameter_bindings: BTreeMap<String, BTreeMap<String, Value>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parameter_specs: BTreeMap<String, ParameterSpec>,
    pub digest: String,
}

/// Rewrites numbers to the form the database returns them in, so that a digest is the same before and
/// after a definition is stored. `docs/model-digests.md` states the rule.
fn stored_numbers(value: &mut Value) {
    /// From here on a floating-point number is written without a decimal point.
    const WHOLE: f64 = 1e16;
    match value {
        Value::Array(items) => items.iter_mut().for_each(stored_numbers),
        Value::Object(fields) => fields.values_mut().for_each(stored_numbers),
        Value::Number(number) if number.is_f64() => {
            let float = number.as_f64().unwrap_or_default();
            if float == 0.0 {
                *value = 0.0.into();
            } else if float.abs() >= WHOLE {
                // The database keeps the digits that were written, not the exact value of the float.
                let digits = float.to_string();
                if let Ok(whole) = digits.parse::<i64>() {
                    *value = whole.into();
                } else if let Ok(whole) = digits.parse::<u64>() {
                    *value = whole.into();
                }
            }
        }
        _ => {}
    }
}

/// Registry of versioned business-model definitions available for recursive composition.
#[derive(Default)]
pub struct ModelRegistry {
    models: BTreeMap<String, Vec<ModelDefinition>>,
}

impl ModelRegistry {
    pub fn register(&mut self, mut def: ModelDefinition) -> Check<()> {
        if def.id.trim().is_empty() || Version::parse(&def.version).is_err() {
            return Err(format!(
                "invalid model id or semver: {}@{}",
                def.id, def.version
            ));
        }
        let list = self.models.entry(def.id.clone()).or_default();
        if list.iter().any(|m| m.version == def.version) {
            return Err(format!(
                "duplicate model version {}@{}",
                def.id, def.version
            ));
        }
        let defaults = def.parameters.values_mut().flat_map(|p| &mut p.default);
        let bindings = def.entries.iter_mut().flat_map(|entry| match entry {
            ModelEntry::SubModel { bindings, .. } => Some(bindings.values_mut()),
            ModelEntry::Capability { .. } => None,
        });
        defaults
            .chain(def.values.values_mut())
            .chain(bindings.flatten())
            .for_each(stored_numbers);
        list.push(def);
        Ok(())
    }

    fn resolve(&self, id: &str, req: &str) -> Check<&ModelDefinition> {
        let parsed = VersionReq::parse(req)
            .map_err(|e| format!("invalid version requirement {req} for {id}: {e}"))?;
        let known: Vec<(&ModelDefinition, Version)> = self
            .models
            .get(id)
            .into_iter()
            .flatten()
            .filter_map(|m| Some((m, Version::parse(&m.version).ok()?)))
            .collect();
        // `*` names no prerelease, but a model that exists only as one is still a published model.
        let any = parsed == VersionReq::STAR && known.iter().all(|(_, v)| !v.pre.is_empty());
        let mut matches: Vec<_> = known
            .into_iter()
            .filter(|(_, v)| any || parsed.matches(v))
            .collect();
        if matches.is_empty() {
            return Err(format!("no model matching {id} {req}"));
        }
        matches.sort_by(|a, b| b.1.cmp(&a.1));
        Ok(matches[0].0)
    }

    /// The definition with every nested model bound to the exact version it compiles with here. A
    /// published model keeps its content only if no later version of a part can replace that part.
    pub fn pinned(&self, def: &ModelDefinition) -> Check<ModelDefinition> {
        let mut pinned = def.clone();
        for entry in &mut pinned.entries {
            if let ModelEntry::SubModel {
                model_id, version, ..
            } = entry
            {
                *version = format!("={}", self.resolve(model_id, version)?.version);
            }
        }
        Ok(pinned)
    }

    /// Recursively compile `root_id` matching `version_req`, isolating state and parameter values per instance and rejecting cycles.
    pub fn compile(&self, root_id: &str, version_req: &str) -> Check<CompiledModel> {
        let root = self.resolve(root_id, version_req)?;
        let mut entries = BTreeMap::new();
        let mut instances = BTreeSet::new();
        let mut exports = BTreeSet::new();
        let mut parameter_bindings = BTreeMap::new();
        let mut parameter_specs = BTreeMap::new();
        let mut stack = Vec::new();
        self.expand(
            root,
            "",
            &root.values,
            &mut stack,
            &mut entries,
            &mut instances,
            &mut exports,
            &mut parameter_bindings,
            &mut parameter_specs,
        )?;
        let digest = plan::digest(&(
            &root.id,
            &root.version,
            &entries,
            &instances,
            &exports,
            &parameter_bindings,
            &parameter_specs,
        ));
        Ok(CompiledModel {
            root_id: root.id.clone(),
            root_version: root.version.clone(),
            entries,
            instances,
            exports,
            parameter_bindings,
            parameter_specs,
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
        parameter_bindings: &mut BTreeMap<String, BTreeMap<String, Value>>,
        parameter_specs: &mut BTreeMap<String, ParameterSpec>,
    ) -> Check<()> {
        let key = format!("{}@{}", def.id, def.version);
        if stack.contains(&key) {
            return Err(format!(
                "cyclic model composition: {} -> {key}",
                stack.join(" -> ")
            ));
        }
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
                effective.insert(name.clone(), val.clone());
            } else if spec.required && !prefix.is_empty() {
                return Err(format!(
                    "{prefix}: missing required parameter {name} for {}",
                    def.id
                ));
            }
        }
        for (name, val) in bindings {
            let Some(spec) = def.parameters.get(name) else {
                return Err(format!("{prefix}: unknown parameter {name} for {}", def.id));
            };
            validate_param_unit_and_value(name, spec, val)?;
            effective.insert(name.clone(), val.clone());
        }
        for (name, val) in &def.values {
            let Some(spec) = def.parameters.get(name) else {
                return Err(format!(
                    "{prefix}: unknown parameter value {name} for {}",
                    def.id
                ));
            };
            validate_param_unit_and_value(name, spec, val)?;
            effective.entry(name.clone()).or_insert_with(|| val.clone());
        }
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
                    self.expand(
                        child,
                        &child_ns,
                        child_bindings,
                        stack,
                        out,
                        instances,
                        exports,
                        parameter_bindings,
                        parameter_specs,
                    )?;
                }
            }
        }
        for exp in &def.exports {
            let fq = if prefix.is_empty() {
                exp.clone()
            } else {
                format!("{prefix}::{exp}")
            };
            let bound = out.contains_key(&fq)
                || exports.contains(&fq)
                || def.parameters.contains_key(exp.as_str());
            if !bound {
                return Err(format!(
                    "unbound export '{exp}' in {}@{}",
                    def.id, def.version
                ));
            }
            exports.insert(fq);
        }
        stack.pop();
        Ok(())
    }
}

fn validate_param_unit_and_value(name: &str, spec: &ParameterSpec, val: &Value) -> Check<()> {
    if let Some(expected_unit) = spec.unit.as_deref()
        && let Some(actual_unit) = val.get("unit").and_then(|v| v.as_str())
        && !actual_unit.eq_ignore_ascii_case(expected_unit)
    {
        return Err(format!(
            "unit conflict for '{name}': expected '{expected_unit}', got '{actual_unit}'"
        ));
    }
    match spec.value_type.trim().to_ascii_lowercase().as_str() {
        "integer" | "i64" | "money" | "duration" | "quantity" => {
            if val.as_i64().is_none()
                && val.get("amountMinor").and_then(|v| v.as_i64()).is_none()
                && val.get("seconds").and_then(|v| v.as_i64()).is_none()
                && val.get("value").and_then(|v| v.as_i64()).is_none()
            {
                return Err(format!(
                    "parameter '{name}' expects integer value matching type '{}'",
                    spec.value_type
                ));
            }
        }
        "percentage" => {
            let bps = val
                .as_i64()
                .or_else(|| val.get("bps").and_then(|v| v.as_i64()))
                .ok_or_else(|| format!("parameter '{name}' expects percentage bps integer"))?;
            if !(0..=10_000).contains(&bps) {
                return Err(format!(
                    "parameter '{name}' percentage bps {bps} out of 0..=10000"
                ));
            }
        }
        "boolean" | "bool" if val.as_bool().is_none() => {
            return Err(format!("parameter '{name}' expects boolean value"));
        }
        _ => {}
    }
    Ok(())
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
    use super::{ModelDefinition, ModelEntry, ModelRegistry, ParameterSpec};
    use serde_json::json;
    use std::collections::BTreeMap;

    #[test]
    fn unit_conflict_and_unbound_export_fail_at_compile_time() {
        let mut reg = ModelRegistry::default();
        reg.register(ModelDefinition {
            id: "broken-export".into(),
            version: "1.0.0".into(),
            parameters: BTreeMap::new(),
            values: BTreeMap::new(),
            entries: vec![],
            exports: vec!["missing_entry".into()],
        })
        .unwrap();
        let err = reg.compile("broken-export", "^1.0.0").unwrap_err();
        assert!(err.contains("unbound export"), "{err}");

        let mut reg2 = ModelRegistry::default();
        reg2.register(ModelDefinition {
            id: "money-node".into(),
            version: "1.0.0".into(),
            parameters: BTreeMap::from([(
                "deposit".into(),
                ParameterSpec {
                    value_type: "money".into(),
                    unit: Some("EUR".into()),
                    required: true,
                    default: None,
                },
            )]),
            values: BTreeMap::from([(
                "deposit".into(),
                json!({"amountMinor": 500, "unit": "USD"}),
            )]),
            entries: vec![],
            exports: vec![],
        })
        .unwrap();
        let unit_err = reg2.compile("money-node", "^1.0.0").unwrap_err();
        assert!(unit_err.contains("unit conflict"), "{unit_err}");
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
                    default: None,
                },
            )]),
            values: BTreeMap::new(),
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
    fn a_pinned_model_keeps_its_digest_when_a_later_part_appears() {
        let part = |version: &str, capability: &str| ModelDefinition {
            id: "access".into(),
            version: version.into(),
            parameters: BTreeMap::new(),
            values: BTreeMap::new(),
            entries: vec![ModelEntry::Capability {
                entry_id: "main".into(),
                capability: capability.into(),
                version: "^1.0.0".into(),
                unit: None,
            }],
            exports: vec![],
        };
        let offer = |id: &str, version: &str| ModelDefinition {
            id: id.into(),
            entries: vec![ModelEntry::SubModel {
                instance_id: "part".into(),
                model_id: "access".into(),
                version: version.into(),
                bindings: BTreeMap::new(),
            }],
            ..part("1.0.0", "unused")
        };
        let ranged = offer("ranged", "^1.0.0");
        let mut reg = ModelRegistry::default();
        reg.register(part("1.0.0", "orders.fulfilment")).unwrap();
        reg.register(ranged.clone()).unwrap();
        let pinned = reg.pinned(&ranged).unwrap();
        assert_eq!(pinned.entries, offer("ranged", "=1.0.0").entries);
        let published = reg.compile("ranged", "=1.0.0").unwrap().digest;

        let digest = |stored: ModelDefinition| {
            let mut later = ModelRegistry::default();
            for def in [
                part("1.0.0", "orders.fulfilment"),
                part("1.1.0", "payments.settlement"),
                stored,
            ] {
                later.register(def).unwrap();
            }
            later.compile("ranged", "=1.0.0").unwrap().digest
        };
        assert_eq!(digest(pinned), published);
        assert_ne!(digest(ranged), published);
    }

    /// Numbers a caller can write in several ways, and what the database makes of them.
    #[test]
    fn a_number_has_the_digest_it_keeps_after_it_was_stored() {
        let model = |number: serde_json::Value| ModelDefinition {
            id: "numbers".into(),
            version: "1.0.0".into(),
            parameters: BTreeMap::from([(
                "tiers".into(),
                ParameterSpec {
                    value_type: "array".into(),
                    required: true,
                    unit: None,
                    default: Some(json!([number])),
                },
            )]),
            values: BTreeMap::from([("tiers".into(), json!([{ "upTo": number }]))]),
            entries: vec![],
            exports: vec![],
        };
        let digest = |number: serde_json::Value| {
            let mut reg = ModelRegistry::default();
            reg.register(model(number)).unwrap();
            reg.compile("numbers", "*").unwrap().digest
        };
        for (written, stored) in [
            (json!(1e16), json!(10_000_000_000_000_000_i64)),
            (json!(-1.5e16), json!(-15_000_000_000_000_000_i64)),
            (json!(1e19), json!(10_000_000_000_000_000_000_u64)),
            (
                json!(1.234_567_890_123_456_7e19),
                json!(12_345_678_901_234_567_000_u64),
            ),
            (json!(-0.0), json!(0.0)),
        ] {
            assert_eq!(digest(written), digest(stored));
        }
        for (written, other) in [(json!(1.0), json!(1)), (json!(1e15), json!(1e15 as i64))] {
            assert_ne!(digest(written), digest(other));
        }
        assert_ne!(digest(json!(1e20)), digest(json!(u64::MAX)));
    }

    #[test]
    fn any_version_means_a_prerelease_only_while_nothing_else_is_published() {
        let model = |version: &str| ModelDefinition {
            id: "early".into(),
            version: version.into(),
            parameters: BTreeMap::new(),
            values: BTreeMap::new(),
            entries: vec![],
            exports: vec![],
        };
        let mut reg = ModelRegistry::default();
        assert!(reg.compile("early", "*").is_err());
        reg.register(model("1.0.0-beta.1")).unwrap();
        reg.register(model("1.0.0-beta.2")).unwrap();
        let latest = |reg: &ModelRegistry| reg.compile("early", "*").unwrap().root_version;
        assert_eq!(latest(&reg), "1.0.0-beta.2");
        assert!(reg.compile("early", "^1.0.0").is_err());
        reg.register(model("0.9.0")).unwrap();
        assert_eq!(latest(&reg), "0.9.0");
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
                        default: None,
                    },
                )]),
                values: BTreeMap::new(),
                entries: vec![ModelEntry::Capability {
                    entry_id: "seat".into(),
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
