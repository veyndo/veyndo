//! Autonomous agent development, ephemeral sandboxes, goal-based tool discovery, secret-free portable handover and client distribution (F01–F08, N08, K05–K06).
use crate::Catalog;
use crate::Check;
use crate::plan::{self, Frozen};
use crate::profile::BusinessModelProfile;
use crate::tasks::{ActionBinding, SurfaceChannel, compile_surface_plan};
use serde::{Deserialize, Serialize};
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
    profile: &BusinessModelProfile,
    goal_keyword: &str,
    granted_permissions: &BTreeSet<String>,
) -> Check<Vec<DiscoveredTool>> {
    let plan = compile_surface_plan(profile, SurfaceChannel::Agent, &[])?;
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
    Ok(out)
}

/// A portable model without workspace data or credentials. Signing and release
/// authority belong to the authenticated adapter, never to a field on this type.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PortableProjectBundle {
    pub format: u32,
    pub profile: BusinessModelProfile,
    pub definitions: Vec<crate::composition::ModelDefinition>,
    pub lock: Frozen,
    pub digest: String,
    pub surface_task_counts: BTreeMap<String, usize>,
}

/// Reject secret-bearing parameter names and common credential/PII encodings.
/// This scan is defense in depth on a typed allowlist, not a proof about arbitrary code.
pub fn scan_portable(value: &serde_json::Value) -> Check<()> {
    use serde_json::Value;
    fn unsafe_text(text: &str) -> bool {
        let lower = text.to_ascii_lowercase();
        [
            "-----begin ",
            "bearer ",
            "rac_",
            "sk_live_",
            "sk_test_",
            "sk-proj-",
            "ghp_",
            "github_pat_",
            "akia",
            "postgres://",
            "postgresql://",
            "xoxb-",
            "password=",
            "client_secret=",
            "api_key=",
            "authorization:",
        ]
        .iter()
        .any(|marker| lower.contains(marker))
            || text
                .split(|c: char| !c.is_alphanumeric() && !".@+_-".contains(c))
                .any(|token| {
                    token.split_once('@').is_some_and(|(user, domain)| {
                        !user.is_empty()
                            && domain.trim_end_matches('.').split_once('.').is_some_and(
                                |(host, suffix)| {
                                    !host.is_empty()
                                        && suffix.rsplit('.').next().is_some_and(|tld| {
                                            tld.chars().any(|c| c.is_alphabetic())
                                        })
                                },
                            )
                    })
                })
    }
    let reject = || "Credential or personal data marker in handover".to_owned();
    match value {
        Value::Array(values) => {
            for child in values {
                scan_portable(child)?;
            }
        }
        Value::Object(map) => {
            for (key, child) in map {
                let normalized = key.to_ascii_lowercase().replace(['-', '_'], "");
                if [
                    "secret",
                    "password",
                    "apikey",
                    "accesstoken",
                    "refreshtoken",
                    "privatekey",
                    "credential",
                    "authorization",
                    "sessiontoken",
                ]
                .iter()
                .any(|s| normalized.contains(s))
                    || normalized == "token"
                    || unsafe_text(key)
                {
                    return Err(reject());
                }
                scan_portable(child)?;
            }
        }
        Value::String(s) if unsafe_text(s) => return Err(reject()),
        _ => (),
    }
    Ok(())
}

/// Preserve each selected installation, including explicit port targets, instead of
/// collapsing multiple instances of one capability into a default provider.
fn freeze_selected(
    catalog: &Catalog,
    project: &plan::ProjectLock,
    model: &crate::composition::ModelLock,
) -> Check<Frozen> {
    model.verify(project)?;
    let mut keys = BTreeSet::new();
    let mut todo: Vec<_> = model.provider_digests.keys().collect();
    while let Some(key) = todo.pop() {
        if keys.insert(key) {
            let provider = project
                .providers
                .get(key)
                .ok_or("Missing dependency in installed project")?;
            todo.extend(provider.bound.keys());
        }
    }
    let capabilities = keys
        .into_iter()
        .map(|key| {
            let p = &project.providers[key];
            plan::Requirement {
                id: p.capability.clone(),
                version: format!("={}", p.version),
                provider: Some(p.provider_name(key).to_owned()),
                instance: p.instance.clone(),
            }
        })
        .collect();
    let spec = plan::ProjectSpec {
        format: 1,
        capabilities,
    };
    let resolved = plan::resolve(catalog, spec.clone())?;
    model.verify(&resolved)?;
    plan::freeze(catalog, spec)
}

/// Select only the versions in the persisted graph, even if a newer matching
/// dependency has since been installed. Recompilation rejects incomplete graphs.
pub fn portable_project(
    catalog: &Catalog,
    profile: &BusinessModelProfile,
    all: Vec<crate::composition::ModelDefinition>,
    installed: Option<&plan::ProjectLock>,
) -> Check<PortableProjectBundle> {
    let mut definitions = Vec::new();
    let lock = if let Some(value) = profile.parameters.get("modelLock") {
        let model: crate::composition::ModelLock =
            serde_json::from_value(value.clone()).map_err(|_| "Invalid model lock")?;
        if model.graph.root_id != profile.id || model.graph.root_version != profile.version {
            return Err("Wrong root model".into());
        }
        let mut versions: BTreeSet<_> = model.graph.instance_models.values().cloned().collect();
        versions.insert(format!("{}@{}", profile.id, profile.version));
        let mut registry = crate::composition::ModelRegistry::default();
        for def in all {
            if versions.remove(&format!("{}@{}", def.id, def.version)) {
                registry.register(def.clone())?;
                definitions.push(def);
            }
        }
        if !versions.is_empty() {
            return Err("Missing pinned model definition".into());
        }
        definitions.sort_by(|a, b| (&a.id, &a.version).cmp(&(&b.id, &b.version)));
        let graph = registry.compile(&profile.id, &format!("={}", profile.version))?;
        if graph.instance_models != model.graph.instance_models
            || graph.parameter_bindings != model.graph.parameter_bindings
        {
            return Err("Model no longer reproduces the pinned graph".into());
        }
        freeze_selected(
            catalog,
            installed.ok_or("Custom handover requires an installed project")?,
            &model,
        )?
    } else {
        profile.freeze(catalog)?
    };
    let mut checked = serde_json::json!(profile);
    // Compiler-generated id@semver pins were matched against the exact normalized
    // dependency graph above. Scan the underlying model IDs and versions separately.
    if let Some(pins) = checked.pointer_mut("/parameters/modelLock/instanceModels") {
        *pins = serde_json::Value::Null;
    }
    scan_portable(&serde_json::json!([checked, definitions]))?;
    let digest = plan::digest(&("veyndo/portable-project/v2", profile, &lock, &definitions));
    let mut surface_task_counts = BTreeMap::new();
    for (name, ch) in [
        ("agent", SurfaceChannel::Agent),
        ("storefront", SurfaceChannel::Storefront),
        ("admin", SurfaceChannel::Admin),
    ] {
        let surface = compile_surface_plan(profile, ch, &[])?;
        surface_task_counts.insert(name.into(), surface.tasks.len());
    }
    Ok(PortableProjectBundle {
        format: 2,
        profile: profile.clone(),
        definitions,
        lock,
        digest,
        surface_task_counts,
    })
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
pub fn run(catalog: &Catalog, args: Vec<String>) -> Check<String> {
    let [file] = args.as_slice() else {
        return Err("usage: --handover-check PROFILE_JSON".into());
    };
    let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let profile: BusinessModelProfile =
        serde_json::from_slice(&bytes).map_err(|e| format!("{file}: {e}"))?;
    let bundle = portable_project(catalog, &profile, Vec::new(), None)?;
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
    use crate::{Binding, Module};

    #[test]
    fn signed_handover_no_secrets() {
        for marker in [
            serde_json::json!({"values":{"apiKey":"test"}}),
            serde_json::json!({"keys":["Bearer test"]}),
            serde_json::json!("someone@example.test"),
            serde_json::json!("<p>other+tag@1.example.test</p>"),
        ] {
            assert!(scan_portable(&marker).is_err());
        }
        assert!(scan_portable(&serde_json::json!({"period":"month"})).is_ok());
        assert!(scan_portable(&serde_json::json!("pinned-model@1.2.3")).is_ok());
        assert!(
            scan_portable(&serde_json::json!(
                "p{color:red}@media(max-width:700px){.hero{display:block}}"
            ))
            .is_ok()
        );
    }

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
            migration_digests: Default::default(),
            surfaces: vec![],
            studio: vec![],
            tables: vec![],
            tests: vec![],
            contract_hash: "a".repeat(64),
            source_hash: "b".repeat(64),
            ring: crate::module::CompositionRing::Primitives,
            package: None,
            release: None,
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
        for raw in derived_files {
            let profile: BusinessModelProfile = serde_json::from_str(raw).unwrap();
            let bundle = portable_project(&catalog, &profile, Vec::new(), None).unwrap();
            assert!(bundle.definitions.is_empty());
            assert_eq!(bundle.surface_task_counts.len(), 3);
            assert!(bundle.surface_task_counts.values().all(|&c| c > 0));

            // Tool discovery respects permissions (F03).
            let unprivileged =
                discover_tools_for_goal(&profile, "payments", &BTreeSet::new()).unwrap();
            assert!(unprivileged.iter().all(|t| t.action_id != "release_payout"));
            let privileged = discover_tools_for_goal(
                &profile,
                "payments",
                &BTreeSet::from(["payments.manage".into()]),
            )
            .unwrap();
            assert!(privileged.iter().any(|t| t.action_id == "release_payout"));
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
