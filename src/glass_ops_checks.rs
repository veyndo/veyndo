//! What is known about a Glass build run: the request, the source guard, the measured build and the browser audit.
//! The store keeps it as the `checks` of the run; every module reads and writes it through this type.
use crate::glass_ops_build::RunRequest;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use veyndo_core::{Result, bad};
use veyndo_studio::store::glass::{GlassArtifactRow, GlassBuildRun};
use veyndo_studio::store::glass_quality::Promotion;

/// A step that nobody has carried out yet, or its measured result. Nothing counts as passed before it was measured.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum Step<T> {
    Measured(T),
    Open(Open),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Open {
    NotRun,
}

impl<T> Default for Step<T> {
    fn default() -> Self {
        Self::Open(Open::NotRun)
    }
}

impl<T> Step<T> {
    pub(crate) fn measured(&self) -> Option<&T> {
        match self {
            Self::Measured(result) => Some(result),
            Self::Open(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Verdict {
    Passed,
    Refused,
    Failed,
}

/// What the build container found when it tried to reach a network.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct NetworkProbe {
    pub denied: bool,
    connect_outcome: Option<String>,
    external_interfaces: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct BuildTools {
    node: Option<String>,
    pub typescript: Option<String>,
}

/// The stored result of one isolated build.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BuildRecord {
    pub status: Verdict,
    pub reason: Option<String>,
    pub driver: String,
    pub image: String,
    pub image_id: String,
    pub container_exit_code: i32,
    pub typecheck_exit_code: Option<i32>,
    pub linked: bool,
    pub log_sha256: Option<String>,
    pub log: String,
    pub network: NetworkProbe,
    pub tools: BuildTools,
    pub document_sha256: String,
    pub duration_ms: u64,
}

/// Which browser audit decided about the run.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AuditRecord {
    pub id: String,
    pub passed: bool,
    /// The digest had been measured before this run.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reused: bool,
}

/// Who changed regions that a merchant had locked.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RegionOverride {
    pub by: String,
    pub regions: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StudioEditNote {
    pub from: String,
    pub region: String,
    pub instruction: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpgradeNote {
    pub digest: String,
    pub sdk_version: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportNote {
    pub bundle: String,
    pub digest: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RunChecks {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request: Option<RunRequest>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_guard: Option<Verdict>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub mandatory_operations: Vec<String>,
    pub protected_regions: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region_override: Option<RegionOverride>,
    /// Who put the page online in place of one with locked regions this page lacks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub online_override: Option<RegionOverride>,
    pub build: Step<BuildRecord>,
    pub browser_audit: Step<AuditRecord>,
    /// Digest of the sources from which the build made a custom frontend.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sources_digest: Option<String>,
    /// Digest that somebody wants to have measured again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remeasured: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub custom_frontend: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub studio_edit: Option<StudioEditNote>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upgraded_from: Option<UpgradeNote>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imported_from: Option<ImportNote>,
    /// Earlier releases kept the brand here instead of in the page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brand_name: Option<String>,
    /// Whatever else an earlier release noted.
    #[serde(flatten)]
    pub earlier: Map<String, Value>,
}

impl RunChecks {
    pub(crate) fn of(run: &GlassBuildRun) -> Result<Self> {
        serde_json::from_value(run.checks.clone()).map_err(|e| bad(e.to_string()))
    }

    pub(crate) fn json(&self) -> Result<Value> {
        serde_json::to_value(self).map_err(|e| bad(e.to_string()))
    }

    /// Forgets the results of an earlier measurement.
    pub(crate) fn reopen(&mut self) {
        self.build = Step::default();
        self.browser_audit = Step::default();
    }
}

/// The build that belongs to a stored audit.
#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct AuditedBuild {
    pub build: Step<BuildRecord>,
}

/// Answer of every route that starts, resumes or derives a run.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QueuedRun {
    pub run: GlassBuildRun,
    pub artifact: Option<GlassArtifactRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub promotion: Option<Promotion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resumed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_digest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preserved_locked_regions: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audit_invalidated: Option<bool>,
}

impl QueuedRun {
    pub(crate) fn new(
        run: GlassBuildRun,
        artifact: Option<GlassArtifactRow>,
        promotion: Option<Promotion>,
    ) -> Self {
        Self {
            run,
            artifact,
            promotion,
            resumed: None,
            previous_digest: None,
            preserved_locked_regions: None,
            audit_invalidated: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{RunChecks, Verdict};
    use serde_json::json;

    #[test]
    fn an_open_run_states_that_nothing_was_measured() {
        let checks = serde_json::to_value(RunChecks::default()).unwrap();
        assert_eq!(checks["build"], "not_run");
        assert_eq!(checks["browserAudit"], "not_run");
    }

    #[test]
    fn stored_checks_keep_results_and_the_notes_of_earlier_releases() {
        let stored = json!({
            "brandName": "Classic",
            "typecheckPassed": true,
            "mandatoryOperations": ["request_quote"],
            "protectedRegions": [],
            "build": {
                "status": "passed", "reason": null, "driver": "local-docker", "image": "i", "imageId": "sha256:1",
                "containerExitCode": 0, "typecheckExitCode": 0, "linked": true, "logSha256": null, "log": "",
                "network": { "denied": true, "connectOutcome": "ENETUNREACH", "externalInterfaces": [] },
                "tools": { "node": "v24", "typescript": "5.9.3" }, "documentSha256": "d", "durationMs": 5,
            },
            "browserAudit": { "id": "gaud-1", "passed": true },
        });
        let checks: RunChecks = serde_json::from_value(stored.clone()).unwrap();
        assert_eq!(checks.build.measured().unwrap().status, Verdict::Passed);
        assert_eq!(checks.brand_name.as_deref(), Some("Classic"));
        assert_eq!(serde_json::to_value(&checks).unwrap(), stored);
    }
}
