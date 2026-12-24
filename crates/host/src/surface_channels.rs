//! Deterministic Storefront, Embedded Web Component and Admin surface derivation from TaskSpec (I03–I05, J01–J05).
use crate::resolved_plan::ResolvedPlan;
use crate::tasks::{SurfaceChannel, SurfacePlan};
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
    pub profile_version: String,
    /// The digest every channel of the same plan carries.
    pub plan_digest: String,
    pub requires_ai_session: bool,
    pub blocks: Vec<EditorBlock>,
    pub embed_tag: String,
    pub preserves_host_chrome: bool,
}

/// What a shop's page or another website shows of a model; `tenant` is the shop the embedded element reads.
pub fn build_storefront_bundle(plan: &ResolvedPlan, tenant: &str) -> StorefrontBundle {
    let plan = plan.surface(SurfaceChannel::Storefront);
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
    StorefrontBundle {
        requires_ai_session: false,
        blocks,
        embed_tag: format!(
            "<veyndo-commerce-flow tenant=\"{tenant}\" profile=\"{}\"></veyndo-commerce-flow>",
            plan.profile_id
        ),
        preserves_host_chrome: true,
        profile_id: plan.profile_id,
        profile_version: plan.profile_version,
        plan_digest: plan.plan_digest,
    }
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
    plan: &ResolvedPlan,
    configured_modules: &BTreeSet<String>,
) -> AdminSurfaceBundle {
    let plan = plan.surface(SurfaceChannel::Admin);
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

    AdminSurfaceBundle {
        profile_id: plan.profile_id.clone(),
        navigation,
        forms,
        metrics,
        readiness,
        standalone_mount: format!("/admin/{}", plan.profile_id),
        embedded_mount: format!(
            "<veyndo-admin-panel profile=\"{}\"></veyndo-admin-panel>",
            plan.profile_id
        ),
        plan,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::BusinessModelProfile;
    use crate::resolved_plan::tests::resolve;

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
            let plan = resolve(&BusinessModelProfile::builtin(id).unwrap());
            let sf = build_storefront_bundle(&plan, "tenant-1");
            assert_eq!(sf.plan_digest, plan.digest);
            assert!(!sf.requires_ai_session);
            assert!(sf.preserves_host_chrome);
            assert!(!sf.blocks.is_empty());
            assert_eq!(
                sf.embed_tag,
                format!(
                    "<veyndo-commerce-flow tenant=\"tenant-1\" profile=\"{id}\"></veyndo-commerce-flow>"
                )
            );

            let admin = build_admin_bundle(&plan, &configured);
            assert!(!admin.navigation.is_empty());
            assert!(!admin.forms.is_empty());
            assert!(admin.forms.iter().all(|f| f.stages.len() == 4));
            assert!(admin.readiness.iter().any(|r| !r.setup_complete));
        }
    }
}
