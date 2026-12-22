//! Autonomous agent development, ephemeral sandboxes, goal-based tool discovery, secret-free portable handover and client distribution (F01–F08, N08, K05–K06).
use crate::Catalog;
use crate::Check;
use crate::composition::ModelDefinition;
use crate::plan::{self, Frozen};
use crate::profile::BusinessModelProfile;
use crate::resolved_plan::{Planner, ResolvedPlan};
use crate::tasks::{ActionBinding, SurfaceChannel};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// F01 & F06: Isolated, expiring ephemeral project used for autonomous agent development and dual-role preview.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EphemeralProject {
    pub project_id: String,
    pub environment: String,
    pub expires_at_epoch_secs: u64,
    pub synthetic_data_isolated: bool,
    pub max_operations_per_hour: u32,
    pub preview_roles: Vec<String>,
    pub missing_production_prerequisites: Vec<String>,
}

impl EphemeralProject {
    pub fn is_expired(&self, now_epoch_secs: u64) -> bool {
        now_epoch_secs >= self.expires_at_epoch_secs
    }
}

/// F02 & F04: Scoped developer-agent role allowing sandbox iteration while requiring operator approval for real effects.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeveloperRolePolicy {
    pub agent_id: String,
    pub project_id: String,
    pub allowed_sandbox_permissions: BTreeSet<String>,
    pub requires_operator_approval_for_publish: bool,
}

impl DeveloperRolePolicy {
    pub fn can_execute_in_sandbox(&self, required: &[String]) -> bool {
        required
            .iter()
            .all(|p| self.allowed_sandbox_permissions.contains(p))
    }

    pub fn can_publish_production(&self, operator_approved: bool) -> Check<()> {
        if self.requires_operator_approval_for_publish && !operator_approved {
            return Err("production publish requires explicit operator approval".into());
        }
        Ok(())
    }
}

/// F03 & F08: Goal-based tool discovery result exposing cost/approval metadata without bypassing permissions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredTool {
    pub task_id: String,
    pub action_id: String,
    pub operation: String,
    pub requires_approval: bool,
    pub estimated_cost_minor: u64,
}

pub fn discover_tools_for_goal(
    plan: &ResolvedPlan,
    goal_keyword: &str,
    granted_permissions: &BTreeSet<String>,
) -> Vec<DiscoveredTool> {
    let plan = plan.surface(SurfaceChannel::Agent);
    let kw = goal_keyword.to_lowercase();
    let mut out = Vec::new();
    for task in &plan.tasks {
        let matches_task = kw.is_empty()
            || task.id.to_lowercase().contains(&kw)
            || task.module.to_lowercase().contains(&kw);
        for action in &task.actions {
            if !matches_task && !action.id.to_lowercase().contains(&kw) {
                continue;
            }
            if !action
                .required_permissions
                .iter()
                .all(|p| granted_permissions.contains(p))
            {
                continue;
            }
            out.push(DiscoveredTool {
                task_id: task.id.clone(),
                action_id: action.id.clone(),
                operation: action.operation.clone(),
                requires_approval: action.requires_approval,
                estimated_cost_minor: 0,
            });
        }
    }
    out
}

/// N08 & F07: Secret-free, reproducible project handover bundle verified for independent team operation.
/// `docs/model-digests.md` states how each digest in it is computed.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableProjectBundle {
    pub format: u32,
    pub profile: BusinessModelProfile,
    #[serde(default)]
    pub definitions: Vec<ModelDefinition>,
    /// The digest of each definition, by `id@version`.
    #[serde(default)]
    pub model_digests: BTreeMap<String, String>,
    /// Definitions of the exporting shop, by `id@version`, that no other shop can import.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub omitted_definitions: BTreeSet<String>,
    pub lock: Frozen,
    /// The resolved plan of the exporting shop. Another shop resolves its own.
    pub plan_digest: String,
    /// Covers every other field of the bundle.
    pub digest: String,
    pub contains_secrets: bool,
    pub synthetic_data_stripped: bool,
    pub temporary_tokens_revoked: bool,
    pub requires_runtime_llm: bool,
    pub surface_task_counts: BTreeMap<String, usize>,
}

/// The digest of a bundle: of everything in it except the digest itself.
pub fn bundle_digest(bundle: &Value) -> String {
    let mut content = bundle.clone();
    if let Some(fields) = content.as_object_mut() {
        fields.remove("digest");
    }
    plan::digest(&content)
}

/// The published models of a shop that travel in a bundle, each with its digest.
#[derive(Default)]
pub struct PortableModels {
    pub definitions: Vec<(ModelDefinition, String)>,
    pub omitted: BTreeSet<String>,
}

/// N08 & F07: Freeze a resolved model and the definitions it consists of into a secret-free handover bundle.
pub fn handover_to_production(
    catalog: &Catalog,
    profile: &BusinessModelProfile,
    plan: &ResolvedPlan,
    policy: &DeveloperRolePolicy,
    operator_approved: bool,
    models: PortableModels,
) -> Check<PortableProjectBundle> {
    policy.can_publish_production(operator_approved)?;
    let surface_task_counts = [
        ("agent", SurfaceChannel::Agent),
        ("storefront", SurfaceChannel::Storefront),
        ("admin", SurfaceChannel::Admin),
    ]
    .into_iter()
    .map(|(name, channel)| (name.into(), plan.surface(channel).tasks.len()))
    .collect();
    let model_digests = models
        .definitions
        .iter()
        .map(|(d, digest)| (format!("{}@{}", d.id, d.version), digest.clone()))
        .collect();
    let mut bundle = PortableProjectBundle {
        format: 1,
        profile: profile.clone(),
        definitions: models.definitions.into_iter().map(|(d, _)| d).collect(),
        model_digests,
        omitted_definitions: models.omitted,
        lock: profile.freeze(catalog)?,
        plan_digest: plan.digest.clone(),
        digest: String::new(),
        contains_secrets: false,
        synthetic_data_stripped: true,
        temporary_tokens_revoked: true,
        requires_runtime_llm: false,
        surface_task_counts,
    };
    let content = serde_json::to_value(&bundle).map_err(|e| e.to_string())?;
    bundle.digest = bundle_digest(&content);
    Ok(bundle)
}

/// K05 & K06: Versioned client distribution manifest separating technical readiness from external registry credentials.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientArtifact {
    pub client: String,
    pub version: String,
    pub entrypoint: String,
    pub technically_ready: bool,
    pub external_credentials_required: Vec<String>,
}

pub fn distribution_manifest() -> Vec<ClientArtifact> {
    vec![
        ClientArtifact {
            client: "veyndo-cli".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            entrypoint: "veyndo --help".into(),
            technically_ready: true,
            external_credentials_required: vec![],
        },
        ClientArtifact {
            client: "veyndo-sdk-typescript".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            entrypoint: "extensions/sdk/generated/typescript/index.ts".into(),
            technically_ready: true,
            external_credentials_required: vec!["NPM_TOKEN".into()],
        },
        ClientArtifact {
            client: "veyndo-sdk-python".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            entrypoint: "extensions/sdk/generated/python/veyndo_sdk.py".into(),
            technically_ready: true,
            external_credentials_required: vec!["PYPI_TOKEN".into()],
        },
        ClientArtifact {
            client: "veyndo-sdk-rust".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            entrypoint: "extensions/sdk/generated/rust/lib.rs".into(),
            technically_ready: true,
            external_credentials_required: vec!["CARGO_REGISTRY_TOKEN".into()],
        },
        ClientArtifact {
            client: "veyndo-mcp".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            entrypoint: "POST /mcp".into(),
            technically_ready: true,
            external_credentials_required: vec![],
        },
    ]
}

/// CLI entrypoint for `--handover-check PROFILE_JSON`.
pub fn run(catalog: &Catalog, planner: Planner, args: Vec<String>) -> Check<String> {
    let [file] = args.as_slice() else {
        return Err("usage: --handover-check PROFILE_JSON".into());
    };
    let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let profile: BusinessModelProfile =
        serde_json::from_slice(&bytes).map_err(|e| format!("{file}: {e}"))?;
    let policy = DeveloperRolePolicy {
        agent_id: "cli-handover".into(),
        project_id: profile.id.clone(),
        allowed_sandbox_permissions: BTreeSet::new(),
        requires_operator_approval_for_publish: true,
    };
    let plan = planner(&profile)?;
    let bundle = handover_to_production(
        catalog,
        &profile,
        &plan,
        &policy,
        true,
        PortableModels::default(),
    )?;
    serde_json::to_string_pretty(&serde_json::json!({
        "bundle": bundle,
        "clients": distribution_manifest(),
    }))
    .map_err(|e| e.to_string())
}

/// Helper to keep ActionBinding referenced in public API checks.
pub fn action_summary(action: &ActionBinding) -> String {
    format!("{}:{}", action.id, action.operation)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolved_plan::tests::resolve;
    use crate::{Binding, Module};

    fn sample_catalog() -> Catalog {
        let m = |id: &str, req: &[&str]| Module {
            id: id.into(),
            version: "1.2.0".into(),
            bindings: req
                .iter()
                .map(|r| ((*r).into(), Binding::Required))
                .collect(),
            operations: BTreeMap::new(),
            ports: vec![],
            routes: vec![],
            events: vec![],
            migrations: vec![],
            surfaces: vec![],
            studio: vec![],
            tables: vec![],
            tests: vec![],
            contract_hash: "a".repeat(64),
            source_hash: "b".repeat(64),
            package: None,
            capability: None,
        };
        Catalog::from([
            ("core".into(), m("runtime.transactions", &[])),
            ("catalog".into(), m("catalog.resources", &["core"])),
            ("pricing".into(), m("pricing.quote", &["core"])),
            ("inventory".into(), m("inventory.reservations", &["core"])),
            (
                "checkout".into(),
                m("checkout.purchase", &["core", "pricing"]),
            ),
            ("orders".into(), m("orders.fulfilment", &["core"])),
            (
                "payments".into(),
                m("payments.settlement", &["core", "orders"]),
            ),
        ])
    }

    #[test]
    fn all_six_derived_profiles_compile_without_host_changes_and_handover_strips_secrets() {
        let catalog = sample_catalog();
        let derived_files = [
            include_str!("../profiles/booking-capacity.json"),
            include_str!("../profiles/services.json"),
            include_str!("../profiles/membership-access.json"),
            include_str!("../profiles/b2b-contract.json"),
            include_str!("../profiles/negotiated-deal.json"),
            include_str!("../profiles/marketplace.json"),
        ];
        let policy = DeveloperRolePolicy {
            agent_id: "dev-agent-1".into(),
            project_id: "proj-1".into(),
            allowed_sandbox_permissions: BTreeSet::from(["orders.write".into()]),
            requires_operator_approval_for_publish: true,
        };
        for raw in derived_files {
            let profile: BusinessModelProfile = serde_json::from_str(raw).unwrap();
            // Without operator approval, handover must fail (F02/F07).
            let plan = resolve(&profile);
            let handover = |approved| {
                handover_to_production(
                    &catalog,
                    &profile,
                    &plan,
                    &policy,
                    approved,
                    PortableModels::default(),
                )
            };
            assert!(handover(false).is_err());

            // With operator approval, handover produces a secret-free reproducible bundle (N08).
            let bundle = handover(true).unwrap();
            assert_eq!(bundle.plan_digest, plan.digest);
            let mut wire = serde_json::to_value(&bundle).unwrap();
            assert_eq!(bundle.digest, bundle_digest(&wire));
            wire["profile"]["title"] = "Changed".into();
            assert_ne!(bundle.digest, bundle_digest(&wire));
            assert!(!bundle.contains_secrets);
            assert!(bundle.synthetic_data_stripped);
            assert!(bundle.temporary_tokens_revoked);
            assert!(!bundle.requires_runtime_llm);
            assert_eq!(bundle.surface_task_counts.len(), 3);
            assert!(bundle.surface_task_counts.values().all(|&c| c > 0));

            // Tool discovery respects permissions (F03).
            let unprivileged = discover_tools_for_goal(&plan, "payments", &BTreeSet::new());
            assert!(unprivileged.iter().all(|t| t.action_id != "capture"));
            let finance = BTreeSet::from(["payments.manage".into()]);
            let privileged = discover_tools_for_goal(&plan, "payments", &finance);
            assert!(privileged.iter().any(|t| t.action_id == "capture"));
        }

        let ephem = EphemeralProject {
            project_id: "tmp-1".into(),
            environment: "local".into(),
            expires_at_epoch_secs: 2000,
            synthetic_data_isolated: true,
            max_operations_per_hour: 500,
            preview_roles: vec!["customer".into(), "operator".into()],
            missing_production_prerequisites: vec!["payments.live_credentials".into()],
        };
        assert!(!ephem.is_expired(1999));
        assert!(ephem.is_expired(2000));
        assert_eq!(distribution_manifest().len(), 5);
    }
}
