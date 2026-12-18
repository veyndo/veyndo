//! Modular capacity placement, hot-path isolation, version recovery and structured release-acceptance gates (K01–K03, K07, L01–L06).
use crate::Check;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// K01: Explicit tenant placement, budgets, load profile and upgrade track for independent operational groups.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TenantPlacement {
    pub tenant_id: String,
    pub operational_group: String,
    pub shard_region: String,
    pub max_rps: u32,
    pub upgrade_track: String,
}

impl TenantPlacement {
    pub fn validate(&self) -> Check<()> {
        if self.tenant_id.trim().is_empty()
            || self.operational_group.trim().is_empty()
            || self.shard_region.trim().is_empty()
            || self.max_rps == 0
        {
            return Err("tenant placement requires tenant_id, operational_group, shard_region and max_rps > 0".into());
        }
        Ok(())
    }
}

/// K02: Hot-path isolation invariant proving checkout/reads never depend on inference or generation queues.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HotPathIsolation {
    pub checkout_requires_inference: bool,
    pub checkout_requires_generation_queue: bool,
    pub domain_load_counters: BTreeMap<String, u64>,
}

impl HotPathIsolation {
    pub fn verify(&self) -> Check<()> {
        if self.checkout_requires_inference || self.checkout_requires_generation_queue {
            return Err(
                "hot commerce path must never require inference or generation queues".into(),
            );
        }
        if self.domain_load_counters.is_empty() {
            return Err("separate per-domain load telemetry is required".into());
        }
        Ok(())
    }
}

/// K03: Executable recovery and version-switch readiness report for every installed module and open obligation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryStatus {
    pub installed_versions: BTreeMap<String, String>,
    pub open_obligations: u64,
    pub rollback_command: String,
    pub can_switch_version_safely: bool,
}

mod evidence;

/// Metrics for the exact active project. Fulfilled obligations are distinct from CI readiness.
#[derive(Default)]
pub struct ReleaseInputs {
    pub project_digest: String,
    pub registered_operations: usize,
    pub checked_profiles: usize,
    pub unmapped_task_actions: Vec<String>,
    pub custom_models_stored: usize,
    pub open_obligations: u64,
    pub database_checked: bool,
}

pub fn evaluate_release_status(inputs: ReleaseInputs) -> Check<serde_json::Value> {
    let mut reasons = Vec::new();
    let artifacts = evidence::deployed(&inputs.project_digest);
    if let Err(reason) = &artifacts {
        reasons.push(reason.clone());
    }
    if !inputs.database_checked {
        reasons.push("Tenant database not checked".into());
    }
    if inputs.registered_operations == 0 || inputs.checked_profiles == 0 {
        reasons.push("No live profile bindings checked".into());
    }
    if !inputs.unmapped_task_actions.is_empty() {
        reasons.push("Invalid task bindings".into());
    }
    let verified = reasons.is_empty();
    Ok(serde_json::json!({
        "status": if verified {"Verified"} else {"Unverified"},
        "reasons":reasons,
        "projectDigest":inputs.project_digest,
        "commit":option_env!("VEYNDO_BUILD_COMMIT"),
        "recovery":{
            "openObligations":inputs.open_obligations,
            "canSwitchVersionSafely":verified && inputs.open_obligations==0,
        },
        "releaseLedger":{
            "hostVersion":env!("CARGO_PKG_VERSION"),
            "builtinProfilesChecked":inputs.checked_profiles,
            "registeredOperations":inputs.registered_operations,
            "unmappedTaskActions":inputs.unmapped_task_actions,
            "customModelsStored":inputs.custom_models_stored,
            "databaseChecked":inputs.database_checked,
            "openObligations":inputs.open_obligations,
            "designAuditsPassed":artifacts.is_ok(),
            "externalBenchmarkStatus":if artifacts.is_ok() {"verified"} else {"unverified"},
        },
    }))
}

pub fn run() -> Check<String> {
    serde_json::to_string_pretty(&evaluate_release_status(ReleaseInputs::default())?)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_and_unmapped_are_never_green() {
        assert!(run().unwrap().contains("Unverified"));
        let val = evaluate_release_status(ReleaseInputs {
            registered_operations: 246,
            checked_profiles: 12,
            custom_models_stored: 3,
            open_obligations: 4,
            database_checked: true,
            unmapped_task_actions: vec!["missing".into()],
            ..Default::default()
        })
        .unwrap();
        assert_eq!(val["status"], "Unverified");
        assert_eq!(val["recovery"]["openObligations"], 4);
        assert_eq!(val["recovery"]["canSwitchVersionSafely"], false);
        assert_eq!(val["releaseLedger"]["customModelsStored"], 3);
        let invalid = HotPathIsolation {
            checkout_requires_inference: true,
            checkout_requires_generation_queue: false,
            domain_load_counters: BTreeMap::from([("checkout".into(), 1)]),
        };
        assert!(invalid.verify().is_err());
    }
}
