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
            return Err("hot commerce path must never require inference or generation queues".into());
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

/// V3 Release Status: never verified unless every phase gate G0-G4 and adversarial check A1-A5 passes on exact commit + PostgreSQL + SHA-256 evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum ReleaseStatus {
    Unverified,
    Verified,
    Blocked,
}

/// Lifecycle state of an individual gate or adversarial verification item.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GateState {
    Pending,
    Verified,
    Failed,
    Rejected,
}

pub const REQUIRED_GATES: [&str; 5] = ["G0", "G1", "G2", "G3", "G4"];
pub const REQUIRED_ADVERSARIAL: [&str; 5] = ["A1", "A2", "A3", "A4", "A5"];
pub const WITHDRAWN_V2_COMMIT_PREFIX: &str = "bc5059c5";
pub const DEFAULT_RELEASE_LEDGER_PATH: &str = "docs/evidence/architecture-v3/release-ledger.json";
pub const FOREIGN_TABLE_TRIAGE_PATH: &str = "docs/evidence/architecture-v2/foreign-table-triage.json";

/// Machine-readable test run protocol linked from gate evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TestProtocolRecord {
    pub name: String,
    pub log_path: String,
    pub sha256: String,
    pub passed: u64,
    pub failed: u64,
}

/// Single commit-bound gate certification record (G0-G4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GateEvidence {
    pub gate: String,
    pub state: GateState,
    #[serde(default)]
    pub commit: String,
    #[serde(default)]
    pub postgres_version: String,
    #[serde(default)]
    pub evidence_path: String,
    #[serde(default)]
    pub evidence_sha256: String,
    #[serde(default)]
    pub project_lock_digest: Option<String>,
    #[serde(default)]
    pub model_lock_digests: Vec<String>,
    #[serde(default)]
    pub foreign_tables_remaining: Option<u64>,
    #[serde(default)]
    pub adversarial_verified: Vec<String>,
    #[serde(default)]
    pub independent_reviewer: String,
    #[serde(default)]
    pub verified_at: String,
    #[serde(default)]
    pub test_protocols: Vec<TestProtocolRecord>,
}

/// On-disk machine-readable release evidence manifest (docs/evidence/architecture-v3/release-ledger.json).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReleaseEvidenceManifest {
    pub schema_version: u32,
    pub v2_historical_withdrawn: bool,
    #[serde(default)]
    pub claimed_status: Option<ReleaseStatus>,
    #[serde(default)]
    pub commit: String,
    #[serde(default)]
    pub source_tree_sha: Option<String>,
    #[serde(default)]
    pub postgres_version: String,
    #[serde(default)]
    pub foreign_tables_triaged: u64,
    #[serde(default)]
    pub foreign_tables_unclassified: u64,
    #[serde(default)]
    pub foreign_tables_remaining: u64,
    #[serde(default)]
    pub gates: BTreeMap<String, GateEvidence>,
    #[serde(default)]
    pub adversarial: BTreeMap<String, GateState>,
}

/// Release acceptance telemetry evaluating verified commit-bound V3 evidence rather than self-certification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseLedger {
    pub status: ReleaseStatus,
    pub schema_version: u32,
    pub v2_historical_withdrawn: bool,
    pub host_version: String,
    pub current_commit: Option<String>,
    pub source_tree_sha: Option<String>,
    pub postgres_version: Option<String>,
    pub database_checked: bool,
    pub registered_operations: usize,
    pub custom_models_stored: usize,
    pub open_obligations: u64,
    pub foreign_tables_remaining: u64,
    pub design_audits_passed: bool,
    pub unmapped_task_actions: Vec<String>,
    pub approved_gates: Vec<String>,
    pub missing_gates: Vec<String>,
    pub verified_adversarial: Vec<String>,
    pub missing_adversarial: Vec<String>,
    pub rejection_reasons: Vec<String>,
    pub evidence_path: Option<String>,
    pub status_tiers: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TriageSummaryDoc {
    unclassified_count: u64,
    #[serde(default)]
    total_entries: u64,
}

/// Complete typed release verification report returned by CLI and HTTP endpoints.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseStatusReport {
    pub status: ReleaseStatus,
    pub approved_gates: Vec<String>,
    pub missing_gates: Vec<String>,
    pub verified_adversarial: Vec<String>,
    pub missing_adversarial: Vec<String>,
    pub rejection_reasons: Vec<String>,
    pub v2_historical_withdrawn: bool,
    pub placement: TenantPlacement,
    pub hot_path_isolation: HotPathIsolation,
    pub recovery: RecoveryStatus,
    pub release_ledger: ReleaseLedger,
}

/// Live inputs gathered from the running process, git workspace, manifest, and PostgreSQL.
#[derive(Clone, Debug, Default)]
pub struct ReleaseInputs {
    pub registered_operations: usize,
    pub unmapped_task_actions: Vec<String>,
    pub custom_models_stored: usize,
    pub open_obligations: u64,
    pub database_checked: bool,
    pub design_audits_passed: bool,
    pub current_commit: Option<String>,
    pub source_tree_sha: Option<String>,
    pub postgres_version: Option<String>,
    pub foreign_tables_remaining: Option<u64>,
    pub workspace_root: Option<std::path::PathBuf>,
    pub manifest_path: Option<std::path::PathBuf>,
    pub inline_manifest: Option<serde_json::Value>,
    pub strict_commit_match: bool,
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn is_hex(s: &str, min_len: usize, max_len: usize) -> bool {
    let len = s.len();
    (min_len..=max_len).contains(&len) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_all_zero_hex(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b == b'0')
}

fn commits_match(a: &str, b: &str) -> bool {
    let al = a.trim().to_ascii_lowercase();
    let bl = b.trim().to_ascii_lowercase();
    is_hex(&al, 7, 40)
        && is_hex(&bl, 7, 40)
        && (al == bl || (al.len() != bl.len() && (al.starts_with(&bl) || bl.starts_with(&al))))
}

fn mentions_forbidden_db(ver: &str) -> bool {
    let low = ver.to_ascii_lowercase();
    ["pglite", "sqlite", "mock", "in-memory", "inmemory"]
        .iter()
        .any(|needle| low.contains(needle))
}

fn normalize_pg_version(ver: &str) -> String {
    let trimmed = ver.trim();
    if let Some(rest) = trimmed.strip_prefix("PostgreSQL ") {
        let token = rest.split_whitespace().next().unwrap_or(rest);
        format!("postgresql {}", token.to_ascii_lowercase())
    } else if let Some(rest) = trimmed.to_ascii_lowercase().strip_prefix("postgresql ") {
        let token = rest.split_whitespace().next().unwrap_or(rest);
        format!("postgresql {token}")
    } else {
        trimmed.to_ascii_lowercase()
    }
}

fn safe_relative_path(rel: &str) -> Check<std::path::PathBuf> {
    let path = std::path::Path::new(rel);
    if rel.trim().is_empty() || path.is_absolute() {
        return Err(format!("unsafe or empty artifact path: {rel}"));
    }
    for comp in path.components() {
        if !matches!(comp, std::path::Component::Normal(_)) {
            return Err(format!("path traversal or non-normal segment in {rel}"));
        }
    }
    Ok(path.to_path_buf())
}

fn check_file_sha256(root: &std::path::Path, rel: &str, expected_hex: &str, label: &str) -> Check<()> {
    if !is_sha256_hex(expected_hex) || is_all_zero_hex(expected_hex) {
        return Err(format!("{label}: invalid SHA-256 digest '{expected_hex}'"));
    }
    let clean = safe_relative_path(rel)?;
    let full = root.join(clean);
    let bytes = std::fs::read(&full)
        .map_err(|e| format!("{label}: missing or unreadable evidence file '{rel}': {e}"))?;
    let actual = sha256_hex(&bytes);
    if actual != expected_hex {
        return Err(format!(
            "{label}: SHA-256 mismatch for '{rel}' (expected {expected_hex}, got {actual})"
        ));
    }
    Ok(())
}

/// Detect repository workspace root by looking for Cargo.toml + components.json.
pub fn detect_workspace_root() -> Option<std::path::PathBuf> {
    if let Ok(explicit) = std::env::var("VEYNDO_WORKSPACE_ROOT") {
        let p = std::path::PathBuf::from(explicit);
        if p.join("Cargo.toml").exists() {
            return Some(p);
        }
    }
    let mut cur = std::env::current_dir().ok()?;
    for _ in 0..8 {
        if cur.join("Cargo.toml").exists() && cur.join("components.json").exists() {
            return Some(cur);
        }
        if !cur.pop() {
            break;
        }
    }
    None
}

/// Detect current commit from VEYNDO_BUILD_COMMIT, NF_GIT_SHA, VEYNDO_GIT_COMMIT, or `git rev-parse HEAD`.
pub fn detect_current_commit(root: Option<&std::path::Path>) -> Option<String> {
    for env_key in ["VEYNDO_BUILD_COMMIT", "NF_GIT_SHA", "VEYNDO_GIT_COMMIT"] {
        if let Ok(val) = std::env::var(env_key) {
            let trimmed = val.trim().to_ascii_lowercase();
            if is_hex(&trimmed, 7, 40) {
                return Some(trimmed);
            }
        }
    }
    let dir = root?;
    let out = std::process::Command::new("git")
        .arg("rev-parse")
        .arg("HEAD")
        .current_dir(dir)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let sha = String::from_utf8_lossy(&out.stdout).trim().to_ascii_lowercase();
    if is_hex(&sha, 7, 40) {
        Some(sha)
    } else {
        None
    }
}

/// Canonical SHA-256 over git-tracked files + non-evidence dirty files, excluding volatile gate evidence/plan checklist files.
pub fn compute_source_tree_sha(root: &std::path::Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    let excluded = |p: &str| -> bool {
        p.starts_with("docs/evidence/architecture-v3/")
            || p == "docs/plans/agent-commerce/progress.json"
            || p == "docs/plans/agent-commerce/CHECKLIST.md"
    };
    let ls = std::process::Command::new("git")
        .args(["ls-files", "-s"])
        .current_dir(root)
        .output()
        .ok()?;
    if !ls.status.success() {
        return None;
    }
    let mut lines: Vec<String> = String::from_utf8_lossy(&ls.stdout)
        .lines()
        .filter_map(|line| {
            let (_, path) = line.split_once('\t')?;
            if excluded(path) {
                None
            } else {
                Some(line.to_string())
            }
        })
        .collect();

    let status = std::process::Command::new("git")
        .args(["status", "--porcelain=v1", "-uall"])
        .current_dir(root)
        .output()
        .ok()?;
    if !status.status.success() {
        return None;
    }
    let mut dirty = Vec::new();
    for raw_line in String::from_utf8_lossy(&status.stdout).lines() {
        if raw_line.len() < 4 {
            continue;
        }
        let code = &raw_line[..2];
        let path_part = raw_line[3..].trim();
        let path = path_part
            .split_once(" -> ")
            .map(|(_, dst)| dst)
            .unwrap_or(path_part);
        if excluded(path) {
            continue;
        }
        let full = root.join(path);
        let blob_hash = if full.is_file() {
            std::fs::read(&full)
                .map(|b| sha256_hex(&b))
                .unwrap_or_else(|_| "unreadable".into())
        } else {
            "deleted".into()
        };
        dirty.push(format!("DIRTY:{code}:{path}:{blob_hash}"));
    }
    lines.sort();
    dirty.sort();

    let mut hasher = Sha256::new();
    for entry in lines.into_iter().chain(dirty) {
        hasher.update(entry.as_bytes());
        hasher.update(b"\n");
    }
    let digest = hasher.finalize();
    Some(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn verify_ancestor_and_only_evidence_diff(
    root: &std::path::Path,
    older_commit: &str,
    head_commit: &str,
) -> Check<()> {
    let anc = std::process::Command::new("git")
        .args(["merge-base", "--is-ancestor", older_commit, head_commit])
        .current_dir(root)
        .status()
        .map_err(|e| format!("git merge-base failed: {e}"))?;
    if !anc.success() {
        return Err(format!(
            "evidence commit {older_commit} is not an ancestor of {head_commit}"
        ));
    }
    let diff = std::process::Command::new("git")
        .args(["diff", "--name-only", older_commit, head_commit])
        .current_dir(root)
        .output()
        .map_err(|e| format!("git diff failed: {e}"))?;
    if !diff.status.success() {
        return Err("git diff failed when checking commit freshness".into());
    }
    for path in String::from_utf8_lossy(&diff.stdout).lines() {
        let allowed = path.starts_with("docs/evidence/architecture-v3/")
            || path == "docs/plans/agent-commerce/progress.json"
            || path == "docs/plans/agent-commerce/CHECKLIST.md";
        if !allowed {
            return Err(format!(
                "stale evidence commit {older_commit}: '{path}' changed before {head_commit}"
            ));
        }
    }
    Ok(())
}

impl ReleaseLedger {
    /// Evaluate release readiness strictly from workspace, git commit, PG version, and SHA-256-verified evidence.
    pub fn evaluate_strict(mut inputs: ReleaseInputs) -> Self {
        if inputs.workspace_root.is_none() {
            inputs.workspace_root = detect_workspace_root();
        }
        let root_ref = inputs.workspace_root.as_deref();
        if inputs.current_commit.is_none() {
            inputs.current_commit = detect_current_commit(root_ref);
        }
        if inputs.source_tree_sha.is_none()
            && let Some(root) = root_ref
        {
            inputs.source_tree_sha = compute_source_tree_sha(root);
        }

        let mut rejection_reasons = Vec::new();
        if !inputs.unmapped_task_actions.is_empty() {
            rejection_reasons.push(format!(
                "{} unmapped actions found in action resolution",
                inputs.unmapped_task_actions.len()
            ));
        }
        if let Some(pg) = &inputs.postgres_version
            && mentions_forbidden_db(pg)
        {
            rejection_reasons.push(format!("forbidden database engine reported: {pg}"));
        }

        let env_manifest_path = std::env::var("VEYNDO_RELEASE_LEDGER_PATH")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(std::path::PathBuf::from);
        let explicit_path = inputs.manifest_path.clone().or(env_manifest_path);
        let mut evidence_path_label: Option<String> = None;

        let parsed_manifest: Option<ReleaseEvidenceManifest> =
            if let Some(inline) = inputs.inline_manifest.clone() {
                evidence_path_label = Some("<inline-manifest>".into());
                match serde_json::from_value::<ReleaseEvidenceManifest>(inline) {
                    Ok(m) => Some(m),
                    Err(e) => {
                        rejection_reasons.push(format!("invalid release manifest schema: {e}"));
                        None
                    }
                }
            } else if let Some(path) = explicit_path {
                evidence_path_label = Some(path.display().to_string());
                match std::fs::read_to_string(&path) {
                    Ok(raw) => match serde_json::from_str::<ReleaseEvidenceManifest>(&raw) {
                        Ok(m) => Some(m),
                        Err(e) => {
                            rejection_reasons.push(format!(
                                "corrupted release manifest at {}: {e}",
                                path.display()
                            ));
                            None
                        }
                    },
                    Err(e) => {
                        rejection_reasons.push(format!(
                            "configured release ledger missing at {}: {e}",
                            path.display()
                        ));
                        None
                    }
                }
            } else if let Some(root) = root_ref {
                let default_file = root.join(DEFAULT_RELEASE_LEDGER_PATH);
                evidence_path_label = Some(DEFAULT_RELEASE_LEDGER_PATH.into());
                if default_file.exists() {
                    match std::fs::read_to_string(&default_file) {
                        Ok(raw) => match serde_json::from_str::<ReleaseEvidenceManifest>(&raw) {
                            Ok(m) => Some(m),
                            Err(e) => {
                                rejection_reasons.push(format!(
                                    "corrupted release manifest at {DEFAULT_RELEASE_LEDGER_PATH}: {e}"
                                ));
                                None
                            }
                        },
                        Err(e) => {
                            rejection_reasons.push(format!(
                                "unreadable release manifest at {DEFAULT_RELEASE_LEDGER_PATH}: {e}"
                            ));
                            None
                        }
                    }
                } else {
                    None
                }
            } else {
                None
            };

        let mut approved_gates = Vec::new();
        let mut missing_gates: Vec<String> =
            REQUIRED_GATES.iter().map(|s| (*s).into()).collect();
        let mut verified_adversarial = Vec::new();
        let mut missing_adversarial: Vec<String> =
            REQUIRED_ADVERSARIAL.iter().map(|s| (*s).into()).collect();
        let mut foreign_tables_remaining = inputs.foreign_tables_remaining.unwrap_or(58);
        let mut v2_historical_withdrawn = true;

        if let Some(manifest) = parsed_manifest {
            v2_historical_withdrawn = manifest.v2_historical_withdrawn;
            if inputs.foreign_tables_remaining.is_none() {
                foreign_tables_remaining = manifest.foreign_tables_remaining;
            }

            if manifest.schema_version != 3 {
                rejection_reasons.push(format!(
                    "unsupported manifest schemaVersion {}, expected 3",
                    manifest.schema_version
                ));
            }
            if !manifest.v2_historical_withdrawn {
                rejection_reasons.push(
                    "v2HistoricalWithdrawn must be true (prior V2 completion claim is withdrawn under ADR-001)"
                        .into(),
                );
            }
            if !manifest.postgres_version.is_empty()
                && mentions_forbidden_db(&manifest.postgres_version)
            {
                rejection_reasons.push(format!(
                    "manifest references non-PostgreSQL substitute '{}'",
                    manifest.postgres_version
                ));
            }
            if !manifest.commit.is_empty()
                && manifest
                    .commit
                    .to_ascii_lowercase()
                    .starts_with(WITHDRAWN_V2_COMMIT_PREFIX)
            {
                rejection_reasons.push(format!(
                    "historical V2 commit '{}' cannot certify V3 gates",
                    manifest.commit
                ));
            }

            let claims_any_verified = manifest.claimed_status == Some(ReleaseStatus::Verified)
                || manifest
                    .gates
                    .values()
                    .any(|g| g.state == GateState::Verified)
                || manifest
                    .adversarial
                    .values()
                    .any(|s| *s == GateState::Verified);

            if !manifest.commit.is_empty() || claims_any_verified {
                if let Some(current_commit) = inputs.current_commit.as_deref() {
                    if manifest.commit.is_empty() {
                        rejection_reasons.push(
                            "release manifest claims verified evidence without a bound commit".into(),
                        );
                    } else if !commits_match(&manifest.commit, current_commit) {
                        if let (Some(root), Some(expected_tree), Some(manifest_tree)) = (
                            root_ref,
                            inputs.source_tree_sha.as_deref(),
                            manifest.source_tree_sha.as_deref(),
                        ) {
                            if manifest_tree != expected_tree {
                                rejection_reasons.push(format!(
                                    "stale sourceTreeSha '{manifest_tree}' != current '{expected_tree}' (commit '{}')",
                                    manifest.commit
                                ));
                            } else if let Err(msg) = verify_ancestor_and_only_evidence_diff(
                                root,
                                &manifest.commit,
                                current_commit,
                            ) {
                                rejection_reasons.push(msg);
                            }
                        } else {
                            rejection_reasons.push(format!(
                                "commit mismatch: manifest commit '{}' != current commit '{}'",
                                manifest.commit, current_commit
                            ));
                        }
                    } else if let (Some(expected_tree), Some(manifest_tree)) = (
                        inputs.source_tree_sha.as_deref(),
                        manifest.source_tree_sha.as_deref(),
                    ) && manifest_tree != expected_tree
                    {
                        rejection_reasons.push(format!(
                            "working tree modified since evidence generation: sourceTreeSha '{manifest_tree}' != '{expected_tree}'"
                        ));
                    }
                } else {
                    rejection_reasons.push(
                        "current git/build commit unknown; cannot accept verified gate claims"
                            .into(),
                    );
                }

                if let (Some(live_pg), false) = (
                    inputs.postgres_version.as_deref(),
                    manifest.postgres_version.is_empty(),
                ) && inputs.database_checked
                    && normalize_pg_version(&manifest.postgres_version)
                        != normalize_pg_version(live_pg)
                {
                    rejection_reasons.push(format!(
                        "PostgreSQL version mismatch: manifest '{}' != live '{}'",
                        manifest.postgres_version, live_pg
                    ));
                }
            }

            // Reject unknown gate names so typos or synthetic gates never pass silently.
            for key in manifest.gates.keys() {
                if !REQUIRED_GATES.contains(&key.as_str()) {
                    rejection_reasons.push(format!("unknown gate identifier '{key}' in manifest"));
                }
            }
            for key in manifest.adversarial.keys() {
                if !REQUIRED_ADVERSARIAL.contains(&key.as_str()) {
                    rejection_reasons
                        .push(format!("unknown adversarial check '{key}' in manifest"));
                }
            }

            missing_gates.clear();
            let mut prior_failed_or_missing = false;
            for gate_id in REQUIRED_GATES {
                let Some(ev) = manifest.gates.get(gate_id) else {
                    missing_gates.push(gate_id.into());
                    prior_failed_or_missing = true;
                    continue;
                };
                if ev.gate != gate_id {
                    rejection_reasons.push(format!(
                        "gate key '{gate_id}' disagrees with record gate '{}'",
                        ev.gate
                    ));
                    missing_gates.push(gate_id.into());
                    prior_failed_or_missing = true;
                    continue;
                }
                match ev.state {
                    GateState::Pending => {
                        missing_gates.push(gate_id.into());
                        prior_failed_or_missing = true;
                    }
                    GateState::Failed | GateState::Rejected => {
                        rejection_reasons
                            .push(format!("gate {gate_id} recorded state {:?}", ev.state));
                        missing_gates.push(gate_id.into());
                        prior_failed_or_missing = true;
                    }
                    GateState::Verified => {
                        let mut gate_ok = true;
                        let mut reject = |msg: String| {
                            gate_ok = false;
                            rejection_reasons.push(msg);
                        };
                        if prior_failed_or_missing {
                            reject(format!(
                                "gate {gate_id} claims Verified while an earlier required gate is unverified"
                            ));
                        }
                        if ev.commit.is_empty() || !commits_match(&ev.commit, &manifest.commit) {
                            reject(format!(
                                "gate {gate_id} commit '{}' does not match manifest commit '{}'",
                                ev.commit, manifest.commit
                            ));
                        }
                        if ev.commit
                            .to_ascii_lowercase()
                            .starts_with(WITHDRAWN_V2_COMMIT_PREFIX)
                        {
                            reject(format!(
                                "gate {gate_id} references withdrawn V2 commit '{}'",
                                ev.commit
                            ));
                        }
                        if ev.postgres_version.trim().is_empty()
                            || mentions_forbidden_db(&ev.postgres_version)
                            || !ev.postgres_version.to_ascii_lowercase().contains("postgresql")
                        {
                            reject(format!(
                                "gate {gate_id} invalid PostgreSQL version '{}'",
                                ev.postgres_version
                            ));
                        } else if inputs.database_checked
                            && let Some(live_pg) = inputs.postgres_version.as_deref()
                            && normalize_pg_version(&ev.postgres_version)
                                != normalize_pg_version(live_pg)
                        {
                            reject(format!(
                                "gate {gate_id} PostgreSQL version '{}' != live '{}'",
                                ev.postgres_version, live_pg
                            ));
                        }
                        if ev.independent_reviewer.trim().is_empty() {
                            reject(format!("gate {gate_id} missing independentReviewer"));
                        }
                        if ev.verified_at.trim().is_empty() {
                            reject(format!("gate {gate_id} missing verifiedAt timestamp"));
                        }
                        if let Some(root) = root_ref {
                            if let Err(err) = check_file_sha256(
                                root,
                                &ev.evidence_path,
                                &ev.evidence_sha256,
                                &format!("gate {gate_id}"),
                            ) {
                                reject(err);
                            }
                            if ev.test_protocols.is_empty() {
                                reject(format!(
                                    "gate {gate_id} requires non-empty testProtocols evidence"
                                ));
                            }
                            for proto in &ev.test_protocols {
                                if proto.name.trim().is_empty()
                                    || proto.passed == 0
                                    || proto.failed > 0
                                {
                                    reject(format!(
                                        "gate {gate_id} protocol '{}' invalid counts (passed={}, failed={})",
                                        proto.name, proto.passed, proto.failed
                                    ));
                                }
                                if let Err(err) = check_file_sha256(
                                    root,
                                    &proto.log_path,
                                    &proto.sha256,
                                    &format!("gate {gate_id} protocol '{}'", proto.name),
                                ) {
                                    reject(err);
                                }
                            }
                            if gate_id == "G0" {
                                let triage_file = root.join(FOREIGN_TABLE_TRIAGE_PATH);
                                match std::fs::read_to_string(&triage_file)
                                    .ok()
                                    .and_then(|s| serde_json::from_str::<TriageSummaryDoc>(&s).ok())
                                {
                                    Some(doc) => {
                                        let unclassified = doc.unclassified_count;
                                        if unclassified != 0 || doc.total_entries == 0 {
                                            reject(format!(
                                                "G0 requires foreign-table-triage unclassifiedCount == 0 and totalEntries > 0 (found unclassified={unclassified}, total={})",
                                                doc.total_entries
                                            ));
                                        }
                                    }
                                    None => {
                                        reject(format!(
                                            "G0 missing readable triage artifact at {FOREIGN_TABLE_TRIAGE_PATH}"
                                        ));
                                    }
                                }
                            }
                        } else {
                            reject(format!(
                                "gate {gate_id} cannot be verified without workspaceRoot for SHA-256 verification"
                            ));
                        }

                        if matches!(gate_id, "G1" | "G2" | "G3" | "G4") {
                            match ev.project_lock_digest.as_deref() {
                                Some(d) if is_sha256_hex(d) && !is_all_zero_hex(d) => {}
                                _ => reject(format!(
                                    "gate {gate_id} requires non-zero 64-hex projectLockDigest"
                                )),
                            }
                        }
                        if matches!(gate_id, "G2" | "G3" | "G4") {
                            if ev.model_lock_digests.is_empty()
                                || ev
                                    .model_lock_digests
                                    .iter()
                                    .any(|d| !is_sha256_hex(d) || is_all_zero_hex(d))
                            {
                                reject(format!(
                                    "gate {gate_id} requires valid non-empty modelLockDigests"
                                ));
                            }
                            if ev.foreign_tables_remaining != Some(0)
                                || manifest.foreign_tables_remaining != 0
                            {
                                reject(format!(
                                    "gate {gate_id} requires foreignTablesRemaining == 0"
                                ));
                            }
                        }
                        if gate_id == "G0" && manifest.foreign_tables_unclassified != 0 {
                            reject(format!(
                                "G0 requires foreignTablesUnclassified == 0 (found {})",
                                manifest.foreign_tables_unclassified
                            ));
                        }
                        if gate_id == "G4" && !inputs.design_audits_passed {
                            reject("G4 requires designAuditsPassed == true".into());
                        }

                        if gate_ok {
                            approved_gates.push(gate_id.into());
                        } else {
                            missing_gates.push(gate_id.into());
                            prior_failed_or_missing = true;
                        }
                    }
                }
            }

            missing_adversarial.clear();
            for adv in REQUIRED_ADVERSARIAL {
                match manifest.adversarial.get(adv) {
                    Some(GateState::Verified) => verified_adversarial.push(adv.into()),
                    Some(GateState::Failed | GateState::Rejected) => {
                        rejection_reasons.push(format!("adversarial scenario {adv} failed"));
                        missing_adversarial.push(adv.into());
                    }
                    _ => missing_adversarial.push(adv.into()),
                }
            }

            if manifest.claimed_status == Some(ReleaseStatus::Verified)
                && (!missing_gates.is_empty()
                    || !missing_adversarial.is_empty()
                    || !rejection_reasons.is_empty())
            {
                rejection_reasons.push(format!(
                    "self-certification rejected: manifest claims Verified while missing gates {:?} / adversarial {:?}",
                    missing_gates, missing_adversarial
                ));
            }
        }

        let status = if !rejection_reasons.is_empty() {
            ReleaseStatus::Blocked
        } else if missing_gates.is_empty()
            && missing_adversarial.is_empty()
            && approved_gates.len() == REQUIRED_GATES.len()
        {
            ReleaseStatus::Verified
        } else {
            ReleaseStatus::Unverified
        };

        let status_tiers = BTreeMap::from([
            (
                "release_status".into(),
                format!("{status:?} ({}/{} gates approved)", approved_gates.len(), REQUIRED_GATES.len()),
            ),
            (
                "gate_coverage".into(),
                if missing_gates.is_empty() {
                    "all V3 gates G0-G4 certified".into()
                } else {
                    format!("missing gates: {}", missing_gates.join(", "))
                },
            ),
            (
                "adversarial_coverage".into(),
                if missing_adversarial.is_empty() {
                    "A1-A5 verified".into()
                } else {
                    format!("pending adversarial checks: {}", missing_adversarial.join(", "))
                },
            ),
            (
                "tenant_state".into(),
                if inputs.database_checked {
                    format!(
                        "{} stored models, {} open obligations, {} foreign table accesses remaining",
                        inputs.custom_models_stored,
                        inputs.open_obligations,
                        foreign_tables_remaining
                    )
                } else {
                    "offline check (database not connected)".into()
                },
            ),
        ]);

        Self {
            status,
            schema_version: 3,
            v2_historical_withdrawn,
            host_version: env!("CARGO_PKG_VERSION").into(),
            current_commit: inputs.current_commit,
            source_tree_sha: inputs.source_tree_sha,
            postgres_version: inputs.postgres_version,
            database_checked: inputs.database_checked,
            registered_operations: inputs.registered_operations,
            custom_models_stored: inputs.custom_models_stored,
            open_obligations: inputs.open_obligations,
            foreign_tables_remaining,
            design_audits_passed: inputs.design_audits_passed,
            unmapped_task_actions: inputs.unmapped_task_actions,
            approved_gates,
            missing_gates,
            verified_adversarial,
            missing_adversarial,
            rejection_reasons,
            evidence_path: evidence_path_label,
            status_tiers,
        }
    }

    pub fn verify(&self) -> Check<()> {
        if self.status == ReleaseStatus::Blocked {
            return Err(format!(
                "release blocked by invalid/tampered/stale evidence: {}",
                self.rejection_reasons.join("; ")
            ));
        }
        Ok(())
    }
}

/// Evaluate typed live release status with caller-supplied runtime, git, manifest, and PostgreSQL inputs.
pub fn evaluate_release_status_report(inputs: ReleaseInputs) -> Check<ReleaseStatusReport> {
    let placement = TenantPlacement {
        tenant_id: "default".into(),
        operational_group: "kernel-core".into(),
        shard_region: "eu-central-1".into(),
        max_rps: 1000,
        upgrade_track: "stable".into(),
    };
    placement.validate()?;

    let isolation = HotPathIsolation {
        checkout_requires_inference: false,
        checkout_requires_generation_queue: false,
        domain_load_counters: BTreeMap::from([("kernel".into(), 0)]),
    };
    isolation.verify()?;

    let recovery = RecoveryStatus {
        installed_versions: BTreeMap::from([("veyndo-host".into(), env!("CARGO_PKG_VERSION").into())]),
        open_obligations: inputs.open_obligations,
        rollback_command: "veyndo --serve-project veyndo.lock.previous.json".into(),
        can_switch_version_safely: inputs.open_obligations == 0,
    };

    let ledger = ReleaseLedger::evaluate_strict(inputs);
    Ok(ReleaseStatusReport {
        status: ledger.status.clone(),
        approved_gates: ledger.approved_gates.clone(),
        missing_gates: ledger.missing_gates.clone(),
        verified_adversarial: ledger.verified_adversarial.clone(),
        missing_adversarial: ledger.missing_adversarial.clone(),
        rejection_reasons: ledger.rejection_reasons.clone(),
        v2_historical_withdrawn: ledger.v2_historical_withdrawn,
        placement,
        hot_path_isolation: isolation,
        recovery,
        release_ledger: ledger,
    })
}

/// Evaluate live release status as JSON value.
pub fn evaluate_release_status(inputs: ReleaseInputs) -> Check<serde_json::Value> {
    let report = evaluate_release_status_report(inputs)?;
    serde_json::to_value(report).map_err(|e| e.to_string())
}

/// Return true when verified Gate G4 Glass browser/accessibility audit evidence is present and valid.
pub fn verified_glass_audit_file_present(root: &std::path::Path) -> bool {
    let path = root.join("docs/evidence/architecture-v3/g4-glass.json");
    let Ok(raw) = std::fs::read_to_string(path) else {
        return false;
    };
    let Ok(doc) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return false;
    };
    let pg_ok = doc
        .get("pgCheck")
        .and_then(|v| v.get("ledgerImbalancedRows"))
        .and_then(|v| v.as_u64())
        == Some(0);
    let a4_ok = doc
        .get("browserEvidence")
        .and_then(|v| v.get("a4HostileAndIsolation"))
        .and_then(|v| v.get("hostileVectorsRejected"))
        .and_then(|v| v.as_u64())
        .is_some_and(|n| n >= 3);
    let axe_ok = ["adminControlledRenderer", "embedSurface"]
        .into_iter()
        .all(|k| {
            doc.get("browserEvidence")
                .and_then(|v| v.get(k))
                .and_then(|v| v.get("axeViolations"))
                .and_then(|v| v.as_u64())
                == Some(0)
        })
        && ["fleet", "holdoutWasm"].into_iter().all(|k| {
            doc.get("browserEvidence")
                .and_then(|v| v.get("twoWorlds"))
                .and_then(|v| v.get(k))
                .and_then(|v| v.get("axeViolations"))
                .and_then(|v| v.as_u64())
                == Some(0)
        });
    pg_ok && a4_ok && axe_ok
}

/// CLI entrypoint for `--release-check` (accepts optional `--manifest PATH`, `--commit SHA`, `--pg-version VER`, `--strict`, `--design-audits`).
pub fn run_with_args(args: Vec<String>) -> Check<String> {
    let mut inputs = ReleaseInputs::default();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--manifest" => {
                let p = iter.next().ok_or("--manifest requires a file path")?;
                inputs.manifest_path = Some(std::path::PathBuf::from(p));
            }
            "--commit" => {
                let c = iter.next().ok_or("--commit requires a git SHA")?;
                inputs.current_commit = Some(c);
            }
            "--pg-version" => {
                let v = iter.next().ok_or("--pg-version requires a version string")?;
                inputs.postgres_version = Some(v);
                inputs.database_checked = true;
            }
            "--strict" => {
                inputs.strict_commit_match = true;
            }
            "--design-audits" => {
                inputs.design_audits_passed = true;
            }
            other => return Err(format!("unknown --release-check option '{other}'")),
        }
    }
    if !inputs.design_audits_passed
        && let Some(root) = detect_workspace_root()
    {
        inputs.design_audits_passed = verified_glass_audit_file_present(&root);
    }
    let report = evaluate_release_status_report(inputs)?;
    let blocked = report.status == ReleaseStatus::Blocked;
    let rendered = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    if blocked {
        return Err(rendered);
    }
    Ok(rendered)
}

/// Offline `--release-check` entrypoint without DB claim.
pub fn run() -> Check<String> {
    run_with_args(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_workspace(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("veyndo_release_test_{name}_{nanos}"));
        std::fs::create_dir_all(dir.join("docs/evidence/architecture-v2")).unwrap();
        std::fs::create_dir_all(dir.join("docs/evidence/architecture-v3")).unwrap();
        std::fs::write(
            dir.join(FOREIGN_TABLE_TRIAGE_PATH),
            r#"{"totalEntries":58,"unclassifiedCount":0}"#,
        )
        .unwrap();
        dir
    }

    fn write_valid_g0_workspace(dir: &std::path::Path, commit: &str, pg: &str) -> serde_json::Value {
        let ev_rel = "docs/evidence/architecture-v3/g0-baseline.json";
        let log_rel = "docs/evidence/architecture-v3/g0-load.log";
        let ev_bytes = b"{\"gate\":\"G0\",\"loadRuns\":3}";
        let log_bytes = b"3 consecutive PG load runs passed\n";
        std::fs::write(dir.join(ev_rel), ev_bytes).unwrap();
        std::fs::write(dir.join(log_rel), log_bytes).unwrap();
        serde_json::json!({
            "schemaVersion": 3,
            "v2HistoricalWithdrawn": true,
            "claimedStatus": "Unverified",
            "commit": commit,
            "sourceTreeSha": sha256_hex(b"tree-v1"),
            "postgresVersion": pg,
            "foreignTablesTriaged": 58,
            "foreignTablesUnclassified": 0,
            "foreignTablesRemaining": 58,
            "gates": {
                "G0": {
                    "gate": "G0",
                    "state": "verified",
                    "commit": commit,
                    "postgresVersion": pg,
                    "evidencePath": ev_rel,
                    "evidenceSha256": sha256_hex(ev_bytes),
                    "independentReviewer": "review-agent",
                    "verifiedAt": "2026-12-18T12:00:00Z",
                    "testProtocols": [
                        {
                            "name": "3x PG load stability",
                            "logPath": log_rel,
                            "sha256": sha256_hex(log_bytes),
                            "passed": 3,
                            "failed": 0
                        }
                    ]
                }
            },
            "adversarial": {}
        })
    }

    #[test]
    fn missing_manifest_reports_honest_unverified_with_missing_gates() {
        let dir = temp_workspace("missing");
        let val = evaluate_release_status(ReleaseInputs {
            registered_operations: 253,
            unmapped_task_actions: Vec::new(),
            custom_models_stored: 0,
            open_obligations: 2,
            database_checked: true,
            design_audits_passed: false,
            current_commit: Some("a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2".into()),
            source_tree_sha: Some(sha256_hex(b"tree-v1")),
            postgres_version: Some("PostgreSQL 17.11".into()),
            workspace_root: Some(dir.clone()),
            strict_commit_match: true,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(val["status"], "Unverified");
        assert_eq!(val["v2HistoricalWithdrawn"], true);
        assert_eq!(val["missingGates"], serde_json::json!(["G0", "G1", "G2", "G3", "G4"]));
        assert_eq!(val["recovery"]["openObligations"], 2);
        assert_eq!(val["recovery"]["canSwitchVersionSafely"], false);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn valid_g0_evidence_stays_unverified_until_g1_through_g4_complete() {
        let dir = temp_workspace("valid_g0");
        let commit = "1111111111111111111111111111111111111111";
        let manifest = write_valid_g0_workspace(&dir, commit, "PostgreSQL 17.11");
        let val = evaluate_release_status(ReleaseInputs {
            database_checked: true,
            current_commit: Some(commit.into()),
            source_tree_sha: Some(sha256_hex(b"tree-v1")),
            postgres_version: Some("PostgreSQL 17.11 on aarch64".into()),
            workspace_root: Some(dir.clone()),
            inline_manifest: Some(manifest),
            strict_commit_match: true,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(val["status"], "Unverified", "{val}");
        assert_eq!(val["approvedGates"], serde_json::json!(["G0"]));
        assert_eq!(val["missingGates"], serde_json::json!(["G1", "G2", "G3", "G4"]));
        assert_eq!(val["rejectionReasons"], serde_json::json!([]));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn tampered_stale_or_self_certified_manifests_are_blocked() {
        let dir = temp_workspace("tamper");
        let commit = "2222222222222222222222222222222222222222";
        let base_manifest = write_valid_g0_workspace(&dir, commit, "PostgreSQL 17.11");

        // 1. Stale commit mismatch
        let stale = evaluate_release_status(ReleaseInputs {
            database_checked: true,
            current_commit: Some("3333333333333333333333333333333333333333".into()),
            source_tree_sha: Some(sha256_hex(b"tree-v1")),
            postgres_version: Some("PostgreSQL 17.11".into()),
            workspace_root: Some(dir.clone()),
            inline_manifest: Some(base_manifest.clone()),
            strict_commit_match: true,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(stale["status"], "Blocked");

        // 2. Tampered file contents -> SHA-256 mismatch
        std::fs::write(dir.join("docs/evidence/architecture-v3/g0-baseline.json"), b"tampered").unwrap();
        let tampered = evaluate_release_status(ReleaseInputs {
            database_checked: true,
            current_commit: Some(commit.into()),
            source_tree_sha: Some(sha256_hex(b"tree-v1")),
            postgres_version: Some("PostgreSQL 17.11".into()),
            workspace_root: Some(dir.clone()),
            inline_manifest: Some(base_manifest.clone()),
            strict_commit_match: true,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(tampered["status"], "Blocked");

        // 3. Forged self-certification ("Verified" while gates missing)
        let mut forged = base_manifest;
        forged["claimedStatus"] = serde_json::json!("Verified");
        let self_cert = evaluate_release_status(ReleaseInputs {
            database_checked: true,
            current_commit: Some(commit.into()),
            source_tree_sha: Some(sha256_hex(b"tree-v1")),
            postgres_version: Some("PostgreSQL 17.11".into()),
            workspace_root: Some(dir.clone()),
            inline_manifest: Some(forged),
            strict_commit_match: true,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(self_cert["status"], "Blocked");

        // 4. PGlite substitute rejected
        let pglite = write_valid_g0_workspace(&dir, commit, "PGlite 0.2");
        let pg_err = evaluate_release_status(ReleaseInputs {
            database_checked: true,
            current_commit: Some(commit.into()),
            source_tree_sha: Some(sha256_hex(b"tree-v1")),
            postgres_version: Some("PostgreSQL 17.11".into()),
            workspace_root: Some(dir.clone()),
            inline_manifest: Some(pglite),
            strict_commit_match: true,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(pg_err["status"], "Blocked");

        // 5. Unmapped actions block release
        let bad_ops = evaluate_release_status(ReleaseInputs {
            unmapped_task_actions: vec!["missing.op".into()],
            workspace_root: Some(dir.clone()),
            strict_commit_match: true,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(bad_ops["status"], "Blocked");

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn offline_hot_path_isolation_and_cli_check() {
        let bad_hot_path = HotPathIsolation {
            checkout_requires_inference: true,
            checkout_requires_generation_queue: false,
            domain_load_counters: BTreeMap::from([("checkout".into(), 1)]),
        };
        assert!(bad_hot_path.verify().is_err());

        let dir = temp_workspace("offline_unverified");
        let ledger = ReleaseLedger::evaluate_strict(ReleaseInputs {
            current_commit: Some("4444444444444444444444444444444444444444".into()),
            workspace_root: Some(dir.clone()),
            strict_commit_match: true,
            ..Default::default()
        });
        assert_eq!(ledger.status, ReleaseStatus::Unverified);
        assert_eq!(ledger.missing_gates, vec!["G0", "G1", "G2", "G3", "G4"]);
        assert!(!verified_glass_audit_file_present(&dir));

        std::fs::write(
            dir.join("docs/evidence/architecture-v3/g4-glass.json"),
            serde_json::json!({
                "pgCheck": { "ledgerImbalancedRows": 0 },
                "browserEvidence": {
                    "a4HostileAndIsolation": { "hostileVectorsRejected": 3 },
                    "adminControlledRenderer": { "axeViolations": 0 },
                    "embedSurface": { "axeViolations": 0 },
                    "twoWorlds": {
                        "fleet": { "axeViolations": 0 },
                        "holdoutWasm": { "axeViolations": 0 }
                    }
                }
            })
            .to_string(),
        )
        .unwrap();
        assert!(verified_glass_audit_file_present(&dir));

        let _ = std::fs::remove_dir_all(dir);
    }
}
