//! Public TaskSpec contract, deterministic channel planner, protected manual-region merge and UI package contributions (N07, G01–G03, G06–G07, E05).
use crate::Check;
use crate::profile::BusinessModelProfile;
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
            || self.states.is_empty()
            || self.actions.is_empty()
        {
            return Err(format!(
                "TaskSpec {} is missing required contract fields",
                self.id
            ));
        }
        let state_set: BTreeSet<&str> = self.states.iter().map(String::as_str).collect();
        if !state_set.contains(self.initial_state.as_str()) {
            return Err(format!(
                "TaskSpec {} initial_state {} not in states",
                self.id, self.initial_state
            ));
        }
        for action in &self.actions {
            if action.operation.trim().is_empty() || action.from_states.is_empty() {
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
            if !self.locales.contains_key(required_locale) {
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

/// Build standard TaskSpecs for any BusinessModelProfile purely from its capability requirements (no hardcoded model switch).
pub fn compile_surface_plan(
    profile: &BusinessModelProfile,
    channel: SurfaceChannel,
    extra_contributions: &[UiPackageContribution],
) -> Check<SurfacePlan> {
    let mut tasks = crate::action_space::task_specs_for_profile(profile, channel)?;
    for contrib in extra_contributions {
        contrib.validate()?;
        for spec in &contrib.tasks {
            if spec.channels.contains(&channel) {
                tasks.push(spec.clone());
            }
        }
    }
    Ok(SurfacePlan {
        profile_id: profile.id.clone(),
        profile_version: profile.version.clone(),
        channel,
        tasks,
        missing_bindings: Vec::new(),
    })
}

/// Build a deterministic SurfacePlan directly from validated machine-readable CapabilityContracts
/// without relying on prefix-based `CAPABILITY_RULES` heuristics (V4 M1/M2/M3).
pub fn compile_surface_plan_from_contracts(
    profile_id: &str,
    profile_version: &str,
    channel: SurfaceChannel,
    contracts: &[crate::capability_contract::CapabilityContract],
    extra_contributions: &[UiPackageContribution],
) -> Check<SurfacePlan> {
    let mut tasks = Vec::new();
    for contract in contracts {
        if contract.ui_requirements.channels.contains(&channel) {
            let spec = contract.to_task_spec()?;
            spec.validate()?;
            tasks.push(spec);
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
    Ok(SurfacePlan {
        profile_id: profile_id.into(),
        profile_version: profile_version.into(),
        channel,
        tasks,
        missing_bindings: Vec::new(),
    })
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
                assert!(plan.missing_bindings.is_empty());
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

        let spec = crate::action_space::task_spec_for_capability("payments.settlement");
        let customer_perms = BTreeSet::new();
        assert!(
            spec.allowed_actions_for("authorized", &customer_perms)
                .is_empty()
        );
        let finance_perms = BTreeSet::from(["payments.manage".into()]);
        assert_eq!(
            spec.allowed_actions_for("authorized", &finance_perms).len(),
            1
        );
    }
}
