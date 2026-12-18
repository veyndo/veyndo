//! Check deployment-pinned CI receipts. No request parameter can supply evidence or a trust anchor.
use super::Check;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

const REQUIRED: &[&str] = &[
    "moduleIsolation",
    "checkout",
    "tasks",
    "browser",
    "accessibility",
    "handover",
    "experiments",
    "recovery",
    "providers",
    "independentReview",
    "pilots",
];

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Receipt {
    suite: String,
    commit: String,
    environment: String,
    project_digest: String,
    finished_at: u64,
    expires_at: u64,
    exit_code: i32,
    checks: u64,
    log_sha256: String,
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn hex(value: &str, n: usize) -> bool {
    value.len() == n && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn validate(
    raw: &[u8],
    pin: &str,
    commit: &str,
    environment: &str,
    project: &str,
    now: u64,
) -> Check<()> {
    if !hex(commit, 40) || !hex(project, 64) || environment.trim().is_empty() {
        return Err("Missing build commit, environment or project digest".into());
    }
    if sha(raw) != pin {
        return Err("Release evidence does not match the deployment pin".into());
    }
    let report: BTreeMap<String, Receipt> =
        serde_json::from_slice(raw).map_err(|_| "Invalid release evidence")?;
    let mut logs = std::collections::BTreeSet::new();
    if report.len() != REQUIRED.len() {
        return Err("Unexpected release suite set".into());
    }
    for &suite in REQUIRED {
        let r = report
            .get(suite)
            .ok_or_else(|| format!("Missing {suite} evidence"))?;
        if r.suite != suite
            || r.commit != commit
            || r.environment != environment
            || r.project_digest != project
        {
            return Err(format!("{suite} evidence belongs to another deployment"));
        }
        if r.finished_at > now
            || r.expires_at <= now
            || r.expires_at.saturating_sub(r.finished_at) > 7 * 86400
        {
            return Err(format!("{suite} evidence expired or invalid"));
        }
        if !logs.insert(r.log_sha256.as_str())
            || r.exit_code != 0
            || r.checks == 0
            || !hex(&r.log_sha256, 64)
            || r.log_sha256 == sha(b"")
        {
            return Err(format!("{suite} failed or lacks test results"));
        }
    }
    Ok(())
}

pub(super) fn deployed(project: &str) -> Check<()> {
    // Metadata is injected alongside the image by the deployment controller. Keep raw CI logs outside the application.
    let get = |key: &str| std::env::var(key).map_err(|_| format!("Missing {key}"));
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "Invalid local clock")?
        .as_secs();
    validate(
        get("VEYNDO_RELEASE_EVIDENCE")?.as_bytes(),
        &get("VEYNDO_RELEASE_SHA256")?,
        option_env!("VEYNDO_BUILD_COMMIT").unwrap_or_default(),
        &get("VEYNDO_ENVIRONMENT")?,
        project,
        now,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_status_requires_artifact() {
        let commit = "b".repeat(40);
        let lock = sha(b"lock");
        let mut r: BTreeMap<_, _> = REQUIRED
            .iter()
            .map(|&s| {
                (
                    s,
                    Receipt {
                        suite: s.into(),
                        commit: commit.clone(),
                        environment: "staging".into(),
                        project_digest: lock.clone(),
                        finished_at: 550,
                        expires_at: 700,
                        exit_code: 0,
                        checks: 1,
                        log_sha256: sha(s.as_bytes()),
                    },
                )
            })
            .collect();
        let raw = serde_json::to_vec(&r).unwrap();
        let pin = sha(&raw);
        assert!(validate(&raw, &pin, &commit, "staging", &lock, 600).is_ok());
        for (c, e, p, t) in [
            ("a".repeat(40), "staging", lock.clone(), 600),
            (commit.clone(), "prod", lock.clone(), 600),
            (commit.clone(), "staging", sha(b"other"), 600),
            (commit.clone(), "staging", lock.clone(), 700),
        ] {
            assert!(validate(&raw, &pin, &c, e, &p, t).is_err());
        }
        assert!(validate(&raw, "", &commit, "staging", &lock, 600).is_err());
        r.get_mut("browser").unwrap().exit_code = 1;
        for remove in [false, true] {
            if remove {
                r.remove("browser");
            }
            let raw = serde_json::to_vec(&r).unwrap();
            assert!(validate(&raw, &sha(&raw), &commit, "staging", &lock, 600).is_err());
        }
    }
}
