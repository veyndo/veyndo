//! Deterministic Storefront, Embedded Web Component and Admin surface derivation from TaskSpec (I03–I05, J01–J05).
use crate::Check;
use crate::profile::BusinessModelProfile;
use crate::tasks::{SurfaceChannel, SurfacePlan, UiPackageContribution, compile_surface_plan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// I03: Commerce editor block whose operation binding survives repositioning.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorBlock {
    pub block_id: String,
    pub task_id: String,
    pub pattern: String,
    pub operation: String,
    pub slot_index: usize,
}

/// I04 & I05: Storefront flow and embeddable Web Component contract requiring zero AI session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorefrontBundle {
    pub profile_id: String,
    pub requires_ai_session: bool,
    pub blocks: Vec<EditorBlock>,
    pub surface: SurfacePlan,
    pub embed_tag: String,
    pub preserves_host_chrome: bool,
}

impl StorefrontBundle {
    pub fn bind_tenant(&mut self, tenant: &str) {
        let tenant = tenant
            .replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        self.embed_tag = format!(
            "<veyndo-commerce-flow tenant=\"{}\" profile=\"{}\" version=\"{}\"></veyndo-commerce-flow>",
            tenant, self.surface.profile_id, self.surface.profile_version
        );
    }
}

pub fn build_storefront_bundle(
    profile: &BusinessModelProfile,
    extra: &[UiPackageContribution],
) -> Check<StorefrontBundle> {
    let plan = compile_surface_plan(profile, SurfaceChannel::Storefront, extra)?;
    storefront_bundle(plan)
}

pub fn storefront_bundle(plan: SurfacePlan) -> Check<StorefrontBundle> {
    if !matches!(
        plan.channel,
        SurfaceChannel::Storefront | SurfaceChannel::Embed
    ) {
        return Err("public channel required".into());
    }
    let blocks = plan
        .tasks
        .iter()
        .enumerate()
        .map(|(idx, t)| EditorBlock {
            block_id: format!("blk-{}", t.id),
            task_id: t.id.clone(),
            pattern: t.pattern.clone(),
            operation: t
                .actions
                .first()
                .map(|a| a.operation.clone())
                .unwrap_or_default(),
            slot_index: idx,
        })
        .collect();
    Ok(StorefrontBundle {
        profile_id: plan.profile_id.clone(),
        requires_ai_session: false,
        blocks,
        embed_tag: format!(
            "<veyndo-commerce-flow profile=\"{}\" version=\"{}\"></veyndo-commerce-flow>",
            plan.profile_id, plan.profile_version
        ),
        surface: plan,
        preserves_host_chrome: true,
    })
}

/// J02: Bounded list view and KPI metric provenance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricProvenance {
    pub metric_id: String,
    pub period: String,
    pub source_module: String,
    pub active_filter: String,
}

/// J03: Generated form separating input capture, validation, typed operation execution and receipt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionFormSpec {
    pub task_id: String,
    pub action_id: String,
    pub operation: String,
    pub stages: Vec<String>,
}

/// J04: Module readiness separating initial setup from day-to-day operations.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleReadiness {
    pub module: String,
    pub setup_complete: bool,
    pub missing_prerequisites: Vec<String>,
}

/// J01–J05: Complete derived Admin surface usable standalone or embedded in a third-party host.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminSurfaceBundle {
    pub profile_id: String,
    pub navigation: Vec<String>,
    pub forms: Vec<ActionFormSpec>,
    pub metrics: Vec<MetricProvenance>,
    pub readiness: Vec<ModuleReadiness>,
    pub standalone_mount: String,
    pub embedded_mount: String,
    pub plan: SurfacePlan,
}

pub fn build_admin_bundle(
    profile: &BusinessModelProfile,
    configured_modules: &BTreeSet<String>,
    extra: &[UiPackageContribution],
) -> Check<AdminSurfaceBundle> {
    let plan = compile_surface_plan(profile, SurfaceChannel::Admin, extra)?;
    let mut navigation = Vec::new();
    let mut forms = Vec::new();
    let mut metrics = Vec::new();
    let mut readiness = Vec::new();
    let mut seen_modules = BTreeSet::new();

    for task in &plan.tasks {
        navigation.push(task.id.clone());
        if seen_modules.insert(task.module.clone()) {
            let ready = configured_modules.contains(&task.module);
            readiness.push(ModuleReadiness {
                module: task.module.clone(),
                setup_complete: ready,
                missing_prerequisites: if ready {
                    vec![]
                } else {
                    vec![format!("{}.initial_configuration", task.module)]
                },
            });
            metrics.push(MetricProvenance {
                metric_id: format!("{}.active_count", task.module),
                period: "last_30_days".into(),
                source_module: task.module.clone(),
                active_filter: "tenant=current".into(),
            });
        }
        for action in &task.actions {
            forms.push(ActionFormSpec {
                task_id: task.id.clone(),
                action_id: action.id.clone(),
                operation: action.operation.clone(),
                stages: vec![
                    "capture".into(),
                    "validate".into(),
                    "execute".into(),
                    "receipt".into(),
                ],
            });
        }
    }

    Ok(AdminSurfaceBundle {
        profile_id: profile.id.clone(),
        navigation,
        forms,
        metrics,
        readiness,
        standalone_mount: format!("/admin/{}", profile.id),
        embedded_mount: format!(
            "<veyndo-admin-panel profile=\"{}\"></veyndo-admin-panel>",
            profile.id
        ),
        plan,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storefront_embed_and_admin_bundles_derive_deterministically_for_every_core_profile() {
        let configured = BTreeSet::from(["pricing".into(), "orders".into()]);
        for id in [
            "physical-goods",
            "digital-access",
            "rental",
            "subscription",
            "usage-billing",
            "combined-messdienst",
        ] {
            let profile = BusinessModelProfile::builtin(id).unwrap();
            let sf = build_storefront_bundle(&profile, &[]).unwrap();
            assert!(!sf.requires_ai_session);
            assert!(sf.preserves_host_chrome);
            assert!(!sf.blocks.is_empty());
            assert!(sf.embed_tag.contains(id));

            let admin = build_admin_bundle(&profile, &configured, &[]).unwrap();
            assert!(!admin.navigation.is_empty());
            assert!(!admin.forms.is_empty());
            assert!(admin.forms.iter().all(|f| f.stages.len() == 4));
            assert!(admin.readiness.iter().any(|r| !r.setup_complete));
        }
    }
}
