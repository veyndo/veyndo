//! Attach authoritative operation schemas and verify the live project and model before rendering.
use super::{ActionBinding, SurfaceChannel, SurfacePlan, TaskSpec, default_tasks};
use crate::{Check, composition::ModelLock, plan::ProjectLock, profile::BusinessModelProfile};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OperationContract {
    pub name: String,
    pub input_schema: Value,
    pub output_schema: Value,
    pub facts: Value,
    pub preconditions: Value,
    pub requires_approval: bool,
}

impl OperationContract {
    pub fn bind(self, action: &mut ActionBinding) -> Check<()> {
        let concrete = |schema: &Value, result: bool| {
            schema.get("type").and_then(Value::as_str) == Some("object")
                && schema.get("properties").is_some_and(Value::is_object)
                && (!result
                    || schema
                        .get("required")
                        .and_then(Value::as_array)
                        .is_some_and(|r| !r.is_empty()))
                && schema.get("required").is_none_or(|fields| {
                    fields.as_array().is_some_and(|r| {
                        r.iter().all(|field| {
                            field.as_str().is_some_and(|key| {
                                schema
                                    .get("properties")
                                    .and_then(|props| props.get(key))
                                    .is_some_and(Value::is_object)
                            })
                        })
                    })
                })
        };
        if self.name != action.operation
            || !concrete(&self.input_schema, false)
            || !concrete(&self.output_schema, true)
            || self.facts.get("permissions")
                != Some(&serde_json::json!(action.required_permissions))
            || self.requires_approval != action.requires_approval
            || action.contract.as_ref().is_some_and(|c| c != &self)
        {
            return Err(format!(
                "{}: operation, schema, permission or approval mismatch",
                action.operation
            ));
        }
        action.contract = Some(self);
        Ok(())
    }
}

struct Instance {
    id: String,
    provider: String,
    capability: String,
    qualified: bool,
}

fn instances(project: &ProjectLock, profile: &BusinessModelProfile) -> Check<Vec<Instance>> {
    if let Some(value) = profile.parameters.get("modelLock") {
        let model: ModelLock = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
        model.verify(project)?;
        if model.graph.root_id != profile.id
            || model.graph.root_version != profile.version
            || model.graph.entries.is_empty()
            || profile
                .parameters
                .get("compiledDigest")
                .and_then(Value::as_str)
                != Some(&model.graph.digest)
        {
            return Err("model and profile identity mismatch".into());
        }
        return model
            .graph
            .entries
            .into_iter()
            .map(|(id, entry)| {
                let key = entry
                    .provider
                    .ok_or_else(|| format!("{id}: missing provider"))?;
                if !model.provider_digests.contains_key(&key)
                    || project.providers.get(&key).is_none_or(|p| {
                        p.capability != entry.capability || p.version != entry.version
                    })
                {
                    return Err(format!("{id}: missing or stale provider {key}"));
                }
                let installed = &project.providers[&key].tasks;
                let specs = if installed.is_empty() {
                    default_tasks(&entry.capability)
                } else {
                    installed.clone()
                };
                let expected = model
                    .task_graph
                    .get(&id)
                    .ok_or_else(|| format!("{id}: missing locked tasks"))?;
                if expected.len() != specs.len()
                    || specs.iter().any(|task| {
                        expected.get(&task.id).is_none_or(|node| {
                            node.digest != crate::plan::digest(task)
                                || node.operations
                                    != task.actions.iter().map(|a| a.operation.clone()).collect()
                        })
                    })
                {
                    return Err(format!(
                        "{id}: task declarations changed since model publication"
                    ));
                }
                Ok(Instance {
                    id,
                    provider: key,
                    capability: entry.capability,
                    qualified: true,
                })
            })
            .collect();
    }
    profile
        .capabilities
        .iter()
        .map(|req| {
            let capability = if req.id == "pricing.metering" {
                "pricing.quote"
            } else {
                &req.id
            };
            let version = VersionReq::parse(&req.version).map_err(|e| e.to_string())?;
            let mut candidates = project.providers.iter().filter(|(key, p)| {
                p.capability == capability
                    && req
                        .provider
                        .as_ref()
                        .is_none_or(|name| p.provider_name(key) == name)
                    && req
                        .instance
                        .as_ref()
                        .is_none_or(|i| p.instance.as_ref() == Some(i))
                    && Version::parse(&p.version).is_ok_and(|v| version.matches(&v))
            });
            let (key, _) = candidates.next().ok_or_else(|| {
                format!("{}: inactive capability or incompatible version", req.id)
            })?;
            if candidates.next().is_some() {
                return Err(format!("{}: explicit instance binding required", req.id));
            }
            Ok(Instance {
                id: key.clone(),
                provider: key.clone(),
                capability: req.id.clone(),
                qualified: req.instance.is_some(),
            })
        })
        .collect()
}

/// Only installed owners supply contributions. A denied operation is hidden, an unresolved one
/// prevents compilation. Calling code must still recheck admission at the moment of dispatch.
pub fn compile_locked_surface(
    project: &ProjectLock,
    profile: &BusinessModelProfile,
    channel: SurfaceChannel,
    roles: &BTreeSet<String>,
    lookup: impl Fn(&str) -> Option<(OperationContract, bool)>,
) -> Check<SurfacePlan> {
    profile.validate()?;
    let profile_digest = crate::plan::digest(profile);
    let mut tasks = Vec::<TaskSpec>::new();
    let mut ids = BTreeSet::new();
    for instance in instances(project, profile)? {
        let p = &project.providers[&instance.provider];
        let owner = &instance.provider;
        let specs = if p.tasks.is_empty() {
            default_tasks(&instance.capability)
        } else {
            p.tasks.clone()
        };
        if specs.is_empty() {
            return Err(format!(
                "{}: no task contribution for {}",
                instance.id, instance.capability
            ));
        }
        for mut task in specs {
            task.validate()?;
            if &task.module != owner
                || (!task.instance_id.is_empty() && task.instance_id != instance.id)
            {
                return Err(format!("{}: wrong task owner or instance", task.id));
            }
            task.instance_id.clone_from(&instance.id);
            if instance.qualified {
                task.id = format!("{}.{}", instance.id, task.id);
            }
            if !ids.insert(task.id.clone()) {
                return Err(format!("{}: duplicate task id", task.id));
            }
            let mut allowed = Vec::new();
            for mut action in task.actions {
                if !project.selected.operations.contains(&action.operation) {
                    return Err(format!(
                        "{}: inactive operation {}",
                        task.id, action.operation
                    ));
                }
                let (contract, admitted) = lookup(&action.operation).ok_or_else(|| {
                    format!("{}: unresolved operation {}", task.id, action.operation)
                })?;
                let public =
                    contract.facts.get("audience").and_then(Value::as_str) == Some("shopper");
                contract.bind(&mut action)?;
                if admitted
                    && (public
                        || !matches!(channel, SurfaceChannel::Storefront | SurfaceChannel::Embed))
                {
                    // A client echoes the compiled action ID on confirmation. Changing the
                    // model, instance, transition or owner contract invalidates the old ID.
                    let binding = crate::plan::digest(&(
                        &profile_digest,
                        &task.id,
                        &task.instance_id,
                        &task.version,
                        &action,
                    ));
                    action.id = format!("{}.{binding}", action.id);
                    allowed.push(action);
                }
            }
            if !allowed.is_empty()
                && task.channels.contains(&channel)
                && task.roles.iter().any(|r| roles.contains(r))
            {
                if let [action] = allowed.as_slice()
                    && p.tasks.is_empty()
                {
                    task.data_schema = action
                        .contract
                        .as_ref()
                        .expect("bound action")
                        .input_schema
                        .clone();
                }
                task.actions = allowed;
                tasks.push(task);
            }
        }
    }
    let plan = SurfacePlan::new(profile, channel, tasks);
    if !plan.missing_bindings.is_empty() {
        return Err(format!(
            "unresolved task operations: {:?}",
            plan.missing_bindings
        ));
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Catalog,
        composition::{ModelRegistry, compile_model},
        plan,
        registry::{ModuleRelease, Registry},
    };
    use serde_json::json;

    fn contract(name: &str) -> OperationContract {
        OperationContract {
            name: name.into(),
            input_schema: json!({"type":"object","properties":{"areas":{"type":"integer"}},"required":["areas"]}),
            output_schema: json!({"type":"object","properties":{"cost":{"type":"integer"}},"required":["cost"]}),
            facts: json!({"permissions":[],"audience":"shopper","writes":false}),
            preconditions: json!({}),
            requires_approval: false,
        }
    }

    #[test]
    fn unknown_plugin_contributes_task_and_instance_binding_required() {
        let mut catalog = Catalog::new();
        let mut registry = Registry::default();
        let c = contract("survey.estimate");
        let binary = b"separate survey source";
        let mut task = default_tasks("catalog.resources").remove(0);
        task.id = "survey.calculate".into();
        task.module = "survey".into();
        task.pattern = "form".into();
        task.actions[0].operation.clone_from(&c.name);
        task.data_schema.clone_from(&c.input_schema);
        let release:ModuleRelease=serde_json::from_value(json!({
            "provider":"survey","publisher":"agency","artifactDigest":ModuleRelease::artifact_digest(binary),
            "capability":{"id":c.name,"version":"1.0.0","description":"Estimate survey cost",
                "inputSchema":c.input_schema,"outputSchema":c.output_schema,"tasks":[task]}
        })).unwrap();
        registry
            .register_release(
                &mut catalog,
                release,
                binary,
                || Ok(()),
                |ctx, v: Value| {
                    Ok(json!({"cost":v["areas"].as_u64().unwrap()*15,"instance":ctx.instance}))
                },
            )
            .unwrap();
        let project = plan::resolve(
            &catalog,
            serde_json::from_value(json!({"format":1,"capabilities":[
                {"id":"survey.estimate","version":"*","instance":{"name":"north"}},
                {"id":"survey.estimate","version":"*","instance":{"name":"south"}}
            ]}))
            .unwrap(),
        )
        .unwrap();
        let mut profile: BusinessModelProfile =
            serde_json::from_value(json!({"id":"estimate","title":"Estimate","version":"1.0.0",
            "capabilities":[{"id":"survey.estimate","version":"*"}]}))
            .unwrap();
        let roles = BTreeSet::from(["customer".into()]);
        let compile = |profile: &BusinessModelProfile| {
            compile_locked_surface(&project, profile, SurfaceChannel::Embed, &roles, |op| {
                Some((contract(op), true))
            })
        };
        assert!(compile(&profile).unwrap_err().contains("explicit instance"));
        let mut models = ModelRegistry::default();
        models.register(serde_json::from_value(json!({"id":"estimate","version":"1.0.0","entries":[
            {"kind":"capability","entryId":"garden","capability":"survey.estimate","provider":"north","version":"*"},
            {"kind":"capability","entryId":"field","capability":"survey.estimate","provider":"south","version":"*"}
        ]})).unwrap()).unwrap();
        let locked = compile_model(models.compile("estimate", "*").unwrap(), &project).unwrap();
        profile
            .parameters
            .insert("compiledDigest".into(), json!(locked.graph.digest));
        profile.parameters.insert("modelLock".into(), json!(locked));
        let plan = compile(&profile).unwrap();
        let mut changed = profile.clone();
        changed.parameters.insert("limit".into(), json!(2));
        let updated = compile(&changed).unwrap();
        assert_eq!(plan.tasks[0].id, updated.tasks[0].id);
        assert_ne!(plan.tasks[0].actions[0].id, updated.tasks[0].actions[0].id);
        assert_eq!(plan.tasks.len(), 2);
        assert_ne!(plan.tasks[0].instance_id, plan.tasks[1].instance_id);
        assert_ne!(plan.tasks[0].id, plan.tasks[1].id);
        let installed = registry.bind_verified(&catalog, &project).unwrap();
        for spec in plan.tasks {
            let name = &spec.actions[0].operation;
            let response = installed.call(name, json!({"areas":3})).unwrap();
            assert_eq!(response["cost"], 45);
            assert_eq!(response["instance"], spec.module);
        }
        let mut inactive = project.clone();
        inactive.selected.operations.remove("south.survey.estimate");
        assert!(
            compile_locked_surface(
                &inactive,
                &profile,
                SurfaceChannel::Embed,
                &roles,
                |n| Some((contract(n), true))
            )
            .is_err()
        );
    }

    #[test]
    fn no_catchall_result() {
        let mut task = default_tasks("catalog.resources").remove(0);
        let action = &mut task.actions[0];
        let op = contract(&action.operation);
        assert!(contract("typo").bind(action).is_err());
        for malformed in [
            Value::Null,
            json!({"type":"object"}),
            json!({"type":"object","properties":{},"required":["absent"]}),
        ] {
            let mut invalid = op.clone();
            invalid.output_schema = malformed;
            assert!(invalid.bind(action).is_err());
        }
        op.clone().bind(action).unwrap();
        action.required_permissions.push("fake".into());
        assert!(op.bind(action).is_err());
    }
}
