//! The one resolved plan of a business model in a shop: the capabilities, versions, providers and bound apps it runs on, and the tasks each channel offers from them. Every route, agent tool and release check reads this plan and names it by the same digest.
use crate::Check;
use crate::action_space::commitment_task_spec;
use crate::capability_contract::{
    CapabilityContract, CapabilityRegistry, ResolutionConflict, SelectedProvider,
    resolve_capabilities,
};
use crate::plan::{self, Requirement};
use crate::profile::{BusinessModelProfile, owning_capability};
use crate::tasks::{SurfaceChannel, SurfacePlan, TaskSpec};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The operation that binds buyer and merchant. Every published model is sold through it, so the
/// capability that serves it belongs to every plan.
const AGREEMENT: &str = "commerce.eis.commit_agreement";
/// The model parameter that names the apps a merchant bound to a model.
pub const BOUND_APPS: &str = "boundApps";

/// The widest circle of people an operation answers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caller {
    /// Anyone in the shop's storefront, without a merchant right.
    Shopper,
    /// Members and agents of the merchant with the operation's rights.
    Merchant,
}

/// An app a merchant bound to a model on purpose, with the versions that binding accepts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppBinding {
    pub app: String,
    pub version: String,
}

/// An installed package as the resolver sees it.
#[derive(Clone, Debug, Default)]
pub struct InstalledApp {
    pub version: String,
    pub active: bool,
    /// The capabilities of the package in the registry.
    pub capabilities: Vec<String>,
    /// Operations of the package that no surface can present, for example without a Spanish text.
    pub withheld: Vec<String>,
}

/// What one shop can do: its registered contracts, its packages and who may call which operation.
pub struct Shop<'a> {
    pub registry: &'a CapabilityRegistry,
    pub apps: &'a BTreeMap<String, InstalledApp>,
    /// `None` for an operation this shop cannot call at all.
    pub caller: &'a dyn Fn(&str) -> Option<Caller>,
}

/// What one channel offers of a plan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Surface {
    pub tasks: Vec<TaskSpec>,
    /// Operations a declaration names for this channel although the shop cannot call them.
    pub missing_bindings: Vec<String>,
}

/// The complete plan. The digest covers everything else in it and nothing about the caller or the channel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedPlan {
    pub model_id: String,
    pub model_version: String,
    pub model_digest: String,
    pub requirements: Vec<Requirement>,
    pub bound_apps: Vec<AppBinding>,
    /// Selected capabilities, providers before the capabilities that need them.
    pub order: Vec<String>,
    pub selected: BTreeMap<String, SelectedProvider>,
    /// Installed package versions that selected capabilities depend on.
    pub packages: BTreeMap<String, String>,
    pub surfaces: BTreeMap<SurfaceChannel, Surface>,
    pub digest: String,
}

/// Resolves a profile against the build a command runs in; the embedding application supplies it.
pub type Planner = fn(&BusinessModelProfile) -> Check<ResolvedPlan>;

/// The reasons of a refused plan in one line, for commands and checks without a structured answer.
pub fn explain(conflicts: &[ResolutionConflict]) -> String {
    conflicts
        .iter()
        .map(|c| match &c.required_by {
            Some(by) => format!("{}: {} (needed by {by})", c.code, c.message),
            None => format!("{}: {}", c.code, c.message),
        })
        .collect::<Vec<_>>()
        .join("; ")
}

impl ResolvedPlan {
    /// The part of the plan one channel shows, named by the digest of the whole.
    pub fn surface(&self, channel: SurfaceChannel) -> SurfacePlan {
        let surface = self.surfaces.get(&channel);
        SurfacePlan {
            profile_id: self.model_id.clone(),
            profile_version: self.model_version.clone(),
            channel,
            plan_digest: self.digest.clone(),
            tasks: surface.map(|s| s.tasks.clone()).unwrap_or_default(),
            missing_bindings: surface
                .map(|s| s.missing_bindings.clone())
                .unwrap_or_default(),
        }
    }

    /// Every operation some channel should offer and the shop cannot call.
    pub fn missing_bindings(&self) -> BTreeSet<&str> {
        self.surfaces
            .values()
            .flat_map(|s| s.missing_bindings.iter().map(String::as_str))
            .collect()
    }

    fn seal(mut self) -> Self {
        self.digest = String::new();
        self.digest = plan::digest(&self);
        self
    }
}

/// The apps a model names. A list entry is `{"app", "version"}`; a bare app id accepts every version.
/// Nested models keep their own bindings, so the plan reads those of every instance.
pub fn bound_apps(profile: &BusinessModelProfile) -> Check<Vec<AppBinding>> {
    let nested = profile
        .parameters
        .get("bindings")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(namespace, _)| !namespace.is_empty())
        .filter_map(|(_, values)| values.get(BOUND_APPS));
    let mut found: Vec<AppBinding> = Vec::new();
    for list in profile.parameters.get(BOUND_APPS).into_iter().chain(nested) {
        for binding in parse_bindings(list)? {
            if !found.contains(&binding) {
                found.push(binding);
            }
        }
    }
    found.sort_by(|a, b| (&a.app, &a.version).cmp(&(&b.app, &b.version)));
    Ok(found)
}

/// Reads one `boundApps` list.
pub fn parse_bindings(list: &Value) -> Check<Vec<AppBinding>> {
    let entries = list
        .as_array()
        .ok_or_else(|| format!("{BOUND_APPS} must be a list of apps"))?;
    entries
        .iter()
        .map(|entry| {
            let binding = match entry.as_str() {
                Some(app) => AppBinding {
                    app: app.into(),
                    version: "*".into(),
                },
                None => serde_json::from_value(entry.clone())
                    .map_err(|e| format!("invalid entry in {BOUND_APPS}: {e}"))?,
            };
            if binding.app.trim().is_empty() || VersionReq::parse(&binding.version).is_err() {
                return Err(format!(
                    "{BOUND_APPS} needs an app id and a version range, not '{}' '{}'",
                    binding.app, binding.version
                ));
            }
            Ok(binding)
        })
        .collect()
}

/// The capabilities of a bound app at its installed version, or why the binding does not hold.
fn bound<'a>(
    shop: &Shop<'a>,
    binding: &AppBinding,
) -> Result<&'a InstalledApp, ResolutionConflict> {
    let id = format!("app.{}", binding.app);
    let app = shop
        .apps
        .get(&binding.app)
        .filter(|app| app.active)
        .ok_or_else(|| {
            let state = if shop.apps.contains_key(&binding.app) {
                "is installed but not active"
            } else {
                "is not installed"
            };
            ResolutionConflict::new(
                "missing_capability",
                &id,
                format!("the bound app '{}' {state}", binding.app),
            )
        })?;
    let fits = VersionReq::parse(&binding.version)
        .ok()
        .zip(Version::parse(&app.version).ok())
        .is_some_and(|(range, version)| range.matches(&version));
    if !fits {
        return Err(ResolutionConflict::new(
            "version_conflict",
            &id,
            format!(
                "the model is bound to '{} {}'; installed is {}",
                binding.app, binding.version, app.version
            ),
        ));
    }
    Ok(app)
}

/// Resolves a model against the declarations of one shop. Either every requirement, every bound app
/// and every dependency has an active provider in a fitting version, or the plan does not exist.
pub fn resolve_model(
    profile: &BusinessModelProfile,
    model_digest: &str,
    shop: &Shop<'_>,
) -> Result<ResolvedPlan, Vec<ResolutionConflict>> {
    let invalid = |reason: String| {
        vec![ResolutionConflict::new(
            "invalid_model",
            &profile.id,
            reason,
        )]
    };
    profile.validate().map_err(invalid)?;
    let bindings = bound_apps(profile).map_err(invalid)?;
    let mut conflicts = Vec::new();
    // What the plan offers: the model's own capabilities, the agreement, then the bound apps.
    let mut offered: Vec<(String, String)> = Vec::new();
    let mut preferred = BTreeMap::new();
    let mut requirements: Vec<Requirement> = Vec::new();
    for requirement in &profile.capabilities {
        let id = owning_capability(&requirement.id);
        if let Some(provider) = &requirement.provider {
            preferred.insert(id.to_owned(), provider.clone());
        }
        offered.push((id.into(), requirement.version.clone()));
        requirements.push(Requirement {
            id: id.into(),
            ..requirement.clone()
        });
    }
    match shop.registry.serving(AGREEMENT) {
        Some(contract) => offered.push((contract.id.clone(), format!("^{}", contract.version))),
        None => conflicts.push(ResolutionConflict::new(
            "missing_capability",
            AGREEMENT,
            "no active provider binds an agreement between buyer and merchant",
        )),
    }
    let mut withheld = Vec::new();
    for binding in &bindings {
        match bound(shop, binding) {
            Ok(app) => {
                for capability in &app.capabilities {
                    offered.push((capability.clone(), format!("={}", app.version)));
                    preferred.insert(capability.clone(), binding.app.clone());
                }
                withheld.extend(app.withheld.iter().cloned());
            }
            Err(conflict) => conflicts.push(conflict),
        }
    }
    let requested: Vec<(&str, &str)> = offered
        .iter()
        .map(|(id, version)| (id.as_str(), version.as_str()))
        .collect();
    let resolved = match resolve_capabilities(shop.registry, &requested, &preferred) {
        Ok(resolved) if conflicts.is_empty() => resolved,
        Ok(_) => return Err(conflicts),
        Err(found) => {
            conflicts.extend(found);
            let mut seen = Vec::new();
            conflicts.retain(|c| {
                let new = !seen.contains(c);
                if new {
                    seen.push(c.clone());
                }
                new
            });
            return Err(conflicts);
        }
    };
    let mut shown = BTreeSet::new();
    let contracts: Vec<&CapabilityContract> = offered
        .iter()
        .filter(|(id, _)| shown.insert(id.as_str()))
        .filter_map(|(id, _)| {
            let chosen = resolved.selected.get(id)?;
            shop.registry.get(id, &chosen.provider_id)
        })
        .collect();
    let mut surfaces = BTreeMap::new();
    for channel in SurfaceChannel::ALL {
        let surface = surface(channel, &contracts, profile, &withheld, shop).map_err(invalid)?;
        surfaces.insert(channel, surface);
    }
    Ok(ResolvedPlan {
        model_id: profile.id.clone(),
        model_version: profile.version.clone(),
        model_digest: model_digest.into(),
        requirements,
        bound_apps: bindings,
        order: resolved.order,
        selected: resolved.selected,
        packages: resolved.packages,
        surfaces,
        digest: String::new(),
    }
    .seal())
}

/// The tasks of one channel: only actions somebody on that channel can call are offered.
fn surface(
    channel: SurfaceChannel,
    contracts: &[&CapabilityContract],
    profile: &BusinessModelProfile,
    withheld: &[String],
    shop: &Shop<'_>,
) -> Check<Surface> {
    let shopping = matches!(channel, SurfaceChannel::Storefront | SurfaceChannel::Embed);
    let mut candidates = Vec::new();
    for contract in contracts {
        if contract.ui_requirements.channels.contains(&channel) {
            candidates.push(contract.to_task_spec()?);
        }
    }
    candidates.extend(
        profile
            .commitments
            .iter()
            .map(|commitment| commitment_task_spec(commitment, channel)),
    );
    let mut missing: BTreeSet<String> = if shopping {
        BTreeSet::new()
    } else {
        withheld.iter().cloned().collect()
    };
    let mut seen = BTreeSet::new();
    let mut tasks = Vec::new();
    for mut task in candidates {
        if !seen.insert(task.id.clone()) {
            continue;
        }
        task.actions.retain_mut(|action| {
            let caller = (shop.caller)(&action.operation);
            if caller.is_none() {
                missing.insert(action.operation.clone());
            }
            if shopping && caller == Some(Caller::Shopper) {
                // The operation admits shoppers itself; a merchant right would hide it from them.
                action.required_permissions.clear();
            }
            caller.is_some_and(|caller| !shopping || caller == Caller::Shopper)
        });
        if !task.actions.is_empty() {
            task.validate()?;
            tasks.push(task);
        }
    }
    Ok(Surface {
        tasks,
        missing_bindings: missing.into_iter().collect(),
    })
}

#[cfg(test)]
#[path = "resolved_plan_tests.rs"]
pub(crate) mod tests;
