//! Public TaskSpec contract, deterministic channel planner, protected manual-region merge and UI package contributions (N07, G01–G03, G06–G07, E05).
mod bindings;
use crate::Check;
use crate::profile::BusinessModelProfile;
pub use bindings::{OperationContract, compile_locked_surface};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Supported interaction channels compiled from the same TaskSpec without LLM calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceChannel {
    Agent,
    Storefront,
    Admin,
    Embed,
}

/// Typed action binding connecting a UI/agent affordance to a host operation (N07, G03).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActionBinding {
    pub id: String,
    pub operation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract: Option<OperationContract>,
    pub label_key: String,
    pub required_permissions: Vec<String>,
    pub from_states: Vec<String>,
    pub to_state: String,
    #[serde(default)]
    pub requires_approval: bool,
}

/// Versioned task specification published once by a module and reused by every channel (N07).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TaskSpec {
    pub id: String,
    pub version: String,
    pub module: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub instance_id: String,
    pub goal_key: String,
    pub channels: Vec<SurfaceChannel>,
    pub roles: Vec<String>,
    pub states: Vec<String>,
    pub initial_state: String,
    pub pattern: String,
    pub data_schema: Value,
    pub actions: Vec<ActionBinding>,
    /// Localized labels (EN, DE, ES, FR) so business logic stays language-independent (G07).
    pub locales: BTreeMap<String, BTreeMap<String, String>>,
}

impl TaskSpec {
    /// Rejects incomplete bindings, unknown states or missing mandatory locales before release (N07, G07).
    pub fn validate(&self) -> Check<()> {
        if self.id.trim().is_empty()
            || self.module.trim().is_empty()
            || self.channels.is_empty()
            || self.pattern.trim().is_empty()
            || self.data_schema.get("type").and_then(Value::as_str) != Some("object")
            || self.roles.is_empty()
            || self.roles.iter().any(|role| role.trim().is_empty())
            || semver::Version::parse(&self.version).is_err()
            || self.states.is_empty()
            || self.actions.is_empty()
        {
            return Err(format!(
                "TaskSpec {} is missing required contract fields",
                self.id
            ));
        }
        let state_set: BTreeSet<&str> = self.states.iter().map(String::as_str).collect();
        let mut ids = BTreeSet::new();
        if state_set.len() != self.states.len()
            || state_set.iter().any(|s| s.trim().is_empty())
            || !state_set.contains(self.initial_state.as_str())
        {
            return Err(format!(
                "TaskSpec {} initial_state {} not in states",
                self.id, self.initial_state
            ));
        }
        for action in &self.actions {
            if action.id.trim().is_empty()
                || !ids.insert(&action.id)
                || action.operation.trim().is_empty()
                || action.from_states.is_empty()
            {
                return Err(format!(
                    "TaskSpec {} action {} missing operation or from_states",
                    self.id, action.id
                ));
            }
            if !state_set.contains(action.to_state.as_str()) {
                return Err(format!(
                    "TaskSpec {} action {} targets unknown state {}",
                    self.id, action.id, action.to_state
                ));
            }
            for from in &action.from_states {
                if !state_set.contains(from.as_str()) {
                    return Err(format!(
                        "TaskSpec {} action {} references unknown from_state {from}",
                        self.id, action.id
                    ));
                }
            }
        }
        for required_locale in ["en", "de", "es"] {
            if self.locales.get(required_locale).is_none_or(|keys| {
                std::iter::once(&self.goal_key)
                    .chain(self.actions.iter().map(|a| &a.label_key))
                    .any(|k| keys.get(k).is_none_or(|v| v.trim().is_empty()))
            }) {
                return Err(format!(
                    "TaskSpec {} missing required locale {required_locale}",
                    self.id
                ));
            }
        }
        Ok(())
    }

    pub fn allowed_actions_for<'a>(
        &'a self,
        state: &str,
        granted_permissions: &BTreeSet<String>,
    ) -> Vec<&'a ActionBinding> {
        self.actions
            .iter()
            .filter(|a| {
                a.from_states.iter().any(|s| s == state)
                    && a.required_permissions
                        .iter()
                        .all(|p| granted_permissions.contains(p))
            })
            .collect()
    }
}

/// Deterministic surface plan compiled for one channel from installed capabilities (G01, G02, G03).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurfacePlan {
    pub profile_id: String,
    pub profile_version: String,
    pub channel: SurfaceChannel,
    pub tasks: Vec<TaskSpec>,
    pub missing_bindings: Vec<String>,
}

impl SurfacePlan {
    fn new(profile: &BusinessModelProfile, channel: SurfaceChannel, tasks: Vec<TaskSpec>) -> Self {
        let missing_bindings = tasks
            .iter()
            .flat_map(|task| task.actions.iter())
            .filter(|action| action.contract.is_none())
            .map(|action| action.operation.clone())
            .collect();
        Self {
            profile_id: profile.id.clone(),
            profile_version: profile.version.clone(),
            channel,
            tasks,
            missing_bindings,
        }
    }
}

/// Offline layout preview. Only compile_locked_surface supplies dispatchable bindings.
pub fn compile_surface_plan(
    profile: &BusinessModelProfile,
    channel: SurfaceChannel,
    extra_contributions: &[UiPackageContribution],
) -> Check<SurfacePlan> {
    profile.validate()?;
    let mut tasks = Vec::new();
    let cap_ids: BTreeSet<&str> = profile.capabilities.iter().map(|c| c.id.as_str()).collect();

    for cap in &cap_ids {
        for mut spec in default_tasks(cap) {
            spec.validate()?;
            if spec.channels.contains(&channel) {
                spec.instance_id = spec.module.clone();
                tasks.push(spec);
            }
        }
    }
    for contrib in extra_contributions {
        contrib.validate()?;
        for spec in &contrib.tasks {
            if spec.channels.contains(&channel) {
                tasks.push(spec.clone());
            }
        }
    }
    Ok(SurfacePlan::new(profile, channel, tasks))
}

/// Built-in declarations are independent of model names. External providers contribute TaskSpecs
/// directly through their releases. A module only declares actions that it actually owns.
pub(crate) fn default_tasks(cap: &str) -> Vec<TaskSpec> {
    let Some((module, _)) = cap.split_once('.') else {
        return vec![];
    };
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Declaration {
        action: String,
        operation: String,
        permissions: Vec<String>,
        approval: bool,
        pattern: String,
        end: String,
        labels: [String; 4],
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Contribution {
        capabilities: Vec<String>,
        tasks: Vec<Declaration>,
    }
    static BUILTINS: std::sync::LazyLock<Vec<Contribution>> = std::sync::LazyLock::new(|| {
        let sources: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/tasks.rs"));
        sources
            .iter()
            .map(|(owner, raw)| {
                let item: Contribution =
                    serde_json::from_str(raw).expect("invalid bundled task declarations");
                assert!(
                    item.capabilities
                        .iter()
                        .all(|cap| cap.split_once('.').is_some_and(|(m, _)| m == *owner))
                );
                item
            })
            .collect()
    });
    let mut tasks = Vec::new();
    for spec in BUILTINS
        .iter()
        .filter(|item| item.capabilities.iter().any(|id| id == cap))
        .flat_map(|item| &item.tasks)
    {
        let Declaration {
            action,
            operation,
            permissions,
            approval,
            pattern,
            end,
            labels,
        } = spec;
        let public = permissions.is_empty();
        let mut roles = vec!["operator".to_owned(), "agent".into()];
        let mut channels = vec![SurfaceChannel::Agent, SurfaceChannel::Admin];
        if public {
            channels.extend([SurfaceChannel::Storefront, SurfaceChannel::Embed]);
            roles.push("customer".into());
        }
        let locales = ["en", "de", "es", "fr"]
            .into_iter()
            .zip(labels.iter().map(String::as_str))
            .map(|(locale, label)| {
                (
                    locale.into(),
                    BTreeMap::from([("title".into(), label.into())]),
                )
            })
            .collect();
        tasks.push(TaskSpec {
            id: format!("{module}.{action}"),
            version: "1.0.0".into(),
            module: module.into(),
            instance_id: String::new(),
            goal_key: "title".into(),
            channels,
            roles,
            states: vec!["ready".into(), end.into()],
            initial_state: "ready".into(),
            pattern: pattern.into(),
            data_schema: serde_json::json!({"type":"object"}),
            actions: vec![ActionBinding {
                id: action.into(),
                operation: operation.into(),
                contract: None,
                label_key: "title".into(),
                required_permissions: permissions.clone(),
                from_states: vec!["ready".into()],
                to_state: end.into(),
                requires_approval: *approval,
            }],
            locales,
        });
    }
    tasks
}

/// E05: Third-party / app UI package contributing typed TaskSpecs to permitted channels.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiPackageContribution {
    pub package_id: String,
    pub version: String,
    pub tasks: Vec<TaskSpec>,
}

impl UiPackageContribution {
    pub fn validate(&self) -> Check<()> {
        if self.package_id.trim().is_empty() || self.tasks.is_empty() {
            return Err(
                "UI package contribution requires package_id and at least one TaskSpec".into(),
            );
        }
        for t in &self.tasks {
            t.validate()?;
        }
        Ok(())
    }
}

/// G06: Surface revision uniting generated sections with manually protected regions and independent rollback.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceRevision {
    pub revision: u64,
    pub generated_blocks: BTreeMap<String, String>,
    pub manual_protected: BTreeMap<String, String>,
}

impl SurfaceRevision {
    /// Regenerates all non-protected blocks while guaranteeing every manual protected block survives intact.
    pub fn regenerate(&self, fresh_generated: BTreeMap<String, String>) -> Self {
        let mut merged = fresh_generated;
        for (slot, custom_markup) in &self.manual_protected {
            merged.insert(slot.clone(), custom_markup.clone());
        }
        Self {
            revision: self.revision + 1,
            generated_blocks: merged,
            manual_protected: self.manual_protected.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_core_profiles_compile_deterministically_across_agent_storefront_and_admin() {
        let profiles = [
            BusinessModelProfile::physical_goods(),
            BusinessModelProfile::digital_access(),
            BusinessModelProfile::rental(),
            BusinessModelProfile::subscription(),
            BusinessModelProfile::usage_billing(),
            BusinessModelProfile::combined_messdienst(),
        ];
        for profile in &profiles {
            for channel in [
                SurfaceChannel::Agent,
                SurfaceChannel::Storefront,
                SurfaceChannel::Admin,
            ] {
                let plan = compile_surface_plan(profile, channel, &[]).unwrap();
                assert!(
                    !plan.tasks.is_empty(),
                    "profile {} channel {:?} produced no tasks",
                    profile.id,
                    channel
                );
                assert_eq!(
                    plan.missing_bindings.len(),
                    plan.tasks.iter().map(|t| t.actions.len()).sum::<usize>()
                );
            }
        }
    }

    #[test]
    fn manual_protected_regions_survive_regeneration_and_permissions_filter_actions() {
        let rev1 = SurfaceRevision {
            revision: 1,
            generated_blocks: BTreeMap::from([
                ("hero".into(), "generated-hero-v1".into()),
                ("checkout".into(), "generated-checkout-v1".into()),
            ]),
            manual_protected: BTreeMap::from([("hero".into(), "custom-brand-hero".into())]),
        };
        let rev2 = rev1.regenerate(BTreeMap::from([
            ("hero".into(), "generated-hero-v2".into()),
            ("checkout".into(), "generated-checkout-v2".into()),
        ]));
        assert_eq!(rev2.revision, 2);
        assert_eq!(rev2.generated_blocks["hero"], "custom-brand-hero");
        assert_eq!(rev2.generated_blocks["checkout"], "generated-checkout-v2");

        let spec = default_tasks("payments.settlement").remove(1);
        let customer_perms = BTreeSet::new();
        assert!(
            spec.allowed_actions_for("ready", &customer_perms)
                .is_empty()
        );
        let finance_perms = BTreeSet::from(["payments.manage".into()]);
        assert_eq!(spec.allowed_actions_for("ready", &finance_perms).len(), 1);
    }
}
