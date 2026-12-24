//! Store of the Glass quality runner: leases on builds waiting for it, the audits it measured with their screenshots, and the rule that only a passed audit lets an artifact go live.
use super::glass::{GlassArtifactRow, GlassBuildRun};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use std::collections::BTreeMap;
use veyndo_core::{Result, conflict};

/// How often a run may be claimed before it counts as failed.
const MAX_ATTEMPTS: i32 = 5;

/// One signed measurement of one artifact.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlassAuditRow {
    pub id: String,
    pub artifact_digest: String,
    pub build_run_id: String,
    pub passed: bool,
    pub report: Value,
    pub payload_sha256: String,
    pub runner_signature: String,
    pub runner_id: String,
    pub created_at: String,
}

pub struct NewAudit<'a> {
    pub tenant: &'a str,
    pub id: &'a str,
    pub artifact_digest: &'a str,
    pub build_run_id: &'a str,
    pub passed: bool,
    pub report: &'a Value,
    pub payload_sha256: &'a str,
    pub runner_signature: &'a str,
    pub runner_id: &'a str,
}

pub struct NewScreenshot<'a> {
    pub viewport: &'a str,
    pub sha256: &'a str,
    pub width_px: i32,
    pub height_px: i32,
    pub image: &'a [u8],
}

/// Whether an artifact may go live, and if not, why.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Promotion {
    pub allowed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<PromotionBlock>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PromotionBlock {
    /// Nobody measured this digest.
    AuditMissing,
    /// The latest measurement of this digest found faults.
    AuditFailed,
}

impl PromotionBlock {
    fn message(self) -> &'static str {
        match self {
            Self::AuditMissing => {
                "this experience has no verified browser audit for its digest; run the Glass quality runner first"
            }
            Self::AuditFailed => {
                "the latest browser audit of this experience failed; fix the findings and measure it again"
            }
        }
    }
}

/// What the audit report of an artifact claims about itself.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct AuditStatement {
    passed: bool,
    status: String,
    artifact_digest: String,
}

/// The promotion rule: the latest signed audit of exactly this digest passed, and the artifact states the same.
pub fn promotion_of(artifact: &GlassArtifactRow, latest_passed: Option<bool>) -> Promotion {
    let report = AuditStatement::deserialize(&artifact.audit_report).unwrap_or_default();
    let states_it = report.passed
        && report.status == "browser_verified"
        && report.artifact_digest == artifact.digest;
    let reason = match latest_passed {
        Some(true) if states_it => None,
        Some(false) => Some(PromotionBlock::AuditFailed),
        _ => Some(PromotionBlock::AuditMissing),
    };
    Promotion {
        allowed: reason.is_none(),
        reason,
    }
}

/// Refuses an artifact without a verified audit with 409 and the reason.
pub async fn require_verified_audit(
    conn: &mut PgConnection,
    artifact: &GlassArtifactRow,
) -> Result<()> {
    let latest = latest_audit(conn, &artifact.tenant, &artifact.digest).await?;
    match promotion_of(artifact, latest.map(|a| a.passed)).reason {
        Some(block) => Err(conflict(block.message())),
        None => Ok(()),
    }
}

/// Since when measurements wait although no verifier works on any; `None` while one works or nothing waits.
/// The verifier asks every few seconds, so two minutes without a claim mean that it does not run. Needs system scope.
pub async fn unanswered_since(conn: &mut PgConnection) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        r#"
        SELECT to_char(min(waiting.updated_at) AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"')
        FROM public.glass_build_runs waiting
        WHERE waiting.step_cursor IN ('awaiting_build', 'awaiting_browser_qa')
          AND ((waiting.state = 'queued' AND waiting.updated_at < now() - interval '2 minutes')
               OR (waiting.state = 'running' AND waiting.lease_until <= now()))
          AND NOT EXISTS (
              SELECT 1 FROM public.glass_build_runs held
              WHERE held.step_cursor IN ('awaiting_build', 'awaiting_browser_qa')
                AND held.state = 'running' AND held.lease_until > now())
        "#
    )
    .fetch_one(conn)
    .await?)
}

/// Whether a runner builds or measures a page of any shop right now.
pub async fn page_check_in_hand(conn: &mut PgConnection) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM public.glass_build_runs WHERE step_cursor IN ('awaiting_build', 'awaiting_browser_qa') AND state = 'running' AND lease_until > now()) AS "held!""#
    )
    .fetch_one(conn)
    .await?)
}

/// Leases the oldest waiting run for the quality runner. Runs that were claimed too often fail instead.
pub async fn claim_quality_run(
    conn: &mut PgConnection,
    lease_owner: &str,
    tenant: Option<&str>,
) -> Result<Option<GlassBuildRun>> {
    sqlx::query!(
        r#"
        UPDATE public.glass_build_runs
        SET state = 'failed', lease_owner = NULL, lease_until = NULL, updated_at = now(),
            error = 'the quality runner stopped before it finished; the run was given up'
        WHERE step_cursor IN ('awaiting_build', 'awaiting_browser_qa') AND attempts >= $1
          AND (state = 'queued' OR (state = 'running' AND lease_until <= now())) AND public.veyndo_shop_open(tenant)
        "#,
        MAX_ATTEMPTS
    )
    .execute(&mut *conn)
    .await?;
    Ok(sqlx::query_as!(
        GlassBuildRun,
        r#"
        WITH next AS MATERIALIZED (
            SELECT tenant, id
            FROM public.glass_build_runs
            WHERE step_cursor IN ('awaiting_build', 'awaiting_browser_qa')
              AND (state = 'queued' OR (state = 'running' AND lease_until <= now()))
              AND ($2::text IS NULL OR tenant = $2) AND public.veyndo_shop_open(tenant)
            ORDER BY created_at, id
            LIMIT 1
            FOR UPDATE SKIP LOCKED
        )
        UPDATE public.glass_build_runs run
        SET state = 'running', lease_owner = $1, lease_until = now() + interval '10 minutes',
            attempts = run.attempts + 1, updated_at = now()
        FROM next
        WHERE run.tenant = next.tenant AND run.id = next.id
        RETURNING
            run.tenant, run.id, run.role, run.state, run.step_cursor, run.lease_owner,
            run.lease_until::text AS lease_until,
            run.model_lock_id, run.model_lock_digest, run.project_lock_digest, run.contract_digest,
            run.direction_id, run.surface, run.sandbox_driver, run.checks, run.candidate_digest, run.error,
            run.created_at::text AS "created_at!",
            run.updated_at::text AS "updated_at!"
        "#,
        lease_owner,
        tenant
    )
    .fetch_optional(conn)
    .await?)
}

/// The run a runner holds at a certain step, locked until the transaction ends.
pub async fn held_quality_run(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    lease_owner: &str,
    step_cursor: &str,
) -> Result<GlassBuildRun> {
    sqlx::query_as!(
        GlassBuildRun,
        r#"
        SELECT
            tenant, id, role, state, step_cursor, lease_owner,
            lease_until::text AS lease_until,
            model_lock_id, model_lock_digest, project_lock_digest, contract_digest,
            direction_id, surface, sandbox_driver, checks, candidate_digest, error,
            created_at::text AS "created_at!",
            updated_at::text AS "updated_at!"
        FROM public.glass_build_runs
        WHERE tenant = $1 AND id = $2 AND lease_owner = $3 AND step_cursor = $4
          AND state = 'running' AND lease_until > now()
        FOR UPDATE
        "#,
        tenant,
        id,
        lease_owner,
        step_cursor
    )
    .fetch_optional(conn)
    .await?
    .ok_or_else(|| conflict("this runner does not hold the build run at this step"))
}

/// Records the measured build and moves the held run on to the browser checks.
pub async fn record_build(
    conn: &mut PgConnection,
    run: &GlassBuildRun,
    sandbox_driver: &str,
    checks: &Value,
    candidate_digest: &str,
) -> Result<GlassBuildRun> {
    Ok(sqlx::query_as!(
        GlassBuildRun,
        r#"
        UPDATE public.glass_build_runs
        SET step_cursor = 'awaiting_browser_qa', sandbox_driver = $3, checks = $4,
            candidate_digest = $5, lease_until = now() + interval '10 minutes', updated_at = now()
        WHERE tenant = $1 AND id = $2
        RETURNING
            tenant, id, role, state, step_cursor, lease_owner,
            lease_until::text AS lease_until,
            model_lock_id, model_lock_digest, project_lock_digest, contract_digest,
            direction_id, surface, sandbox_driver, checks, candidate_digest, error,
            created_at::text AS "created_at!",
            updated_at::text AS "updated_at!"
        "#,
        run.tenant,
        run.id,
        sandbox_driver,
        checks,
        candidate_digest
    )
    .fetch_one(conn)
    .await?)
}

pub async fn insert_audit(conn: &mut PgConnection, a: NewAudit<'_>) -> Result<()> {
    sqlx::query!(
        r#"
        INSERT INTO public.glass_browser_audits (
            tenant, id, artifact_digest, build_run_id, passed, report,
            payload_sha256, runner_signature, runner_id
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        "#,
        a.tenant,
        a.id,
        a.artifact_digest,
        a.build_run_id,
        a.passed,
        a.report,
        a.payload_sha256,
        a.runner_signature,
        a.runner_id
    )
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn insert_screenshot(
    conn: &mut PgConnection,
    tenant: &str,
    audit_id: &str,
    shot: &NewScreenshot<'_>,
) -> Result<()> {
    sqlx::query!(
        r#"
        INSERT INTO public.glass_audit_screenshots (
            tenant, audit_id, viewport, sha256, width_px, height_px, image
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
        tenant,
        audit_id,
        shot.viewport,
        shot.sha256,
        shot.width_px,
        shot.height_px,
        shot.image
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// PNG bytes of one stored screenshot.
pub async fn screenshot(
    conn: &mut PgConnection,
    tenant: &str,
    audit_id: &str,
    viewport: &str,
) -> Result<Option<Vec<u8>>> {
    Ok(sqlx::query_scalar!(
        r#"
        SELECT image
        FROM public.glass_audit_screenshots
        WHERE tenant = $1 AND audit_id = $2 AND viewport = $3
        "#,
        tenant,
        audit_id,
        viewport
    )
    .fetch_optional(conn)
    .await?)
}

pub async fn latest_audit(
    conn: &mut PgConnection,
    tenant: &str,
    digest: &str,
) -> Result<Option<GlassAuditRow>> {
    Ok(sqlx::query_as!(
        GlassAuditRow,
        r#"
        SELECT id, artifact_digest, build_run_id, passed, report, payload_sha256,
               runner_signature, runner_id, created_at::text AS "created_at!"
        FROM public.glass_browser_audits
        WHERE tenant = $1 AND artifact_digest = $2
        ORDER BY created_at DESC, id DESC
        LIMIT 1
        "#,
        tenant,
        digest
    )
    .fetch_optional(conn)
    .await?)
}

/// Whether the latest audit of each measured digest passed.
pub async fn latest_outcomes(
    conn: &mut PgConnection,
    tenant: &str,
) -> Result<BTreeMap<String, bool>> {
    Ok(sqlx::query!(
        r#"
        SELECT DISTINCT ON (artifact_digest) artifact_digest, passed
        FROM public.glass_browser_audits
        WHERE tenant = $1
        ORDER BY artifact_digest, created_at DESC, id DESC
        "#,
        tenant
    )
    .fetch_all(conn)
    .await?
    .into_iter()
    .map(|row| (row.artifact_digest, row.passed))
    .collect())
}

/// How many experiences are live and how many of them lack a passed audit; all shops when no tenant is named.
pub async fn active_audit_counts(
    conn: &mut PgConnection,
    tenant: Option<&str>,
) -> Result<(i64, i64)> {
    let row = sqlx::query!(
        r#"
        SELECT count(*) AS "active!",
               count(*) FILTER (WHERE NOT (
                   COALESCE(latest.passed, false)
                   AND artifact.audit_report->>'status' = 'browser_verified'
                   AND artifact.audit_report->>'artifactDigest' = live.active_digest
               )) AS "unverified!"
        FROM public.glass_deployments live
        JOIN public.glass_experience_artifacts artifact
          ON artifact.tenant = live.tenant AND artifact.digest = live.active_digest
        LEFT JOIN LATERAL (
            SELECT audit.passed
            FROM public.glass_browser_audits audit
            WHERE audit.tenant = live.tenant AND audit.artifact_digest = live.active_digest
            ORDER BY audit.created_at DESC, audit.id DESC
            LIMIT 1
        ) latest ON true
        WHERE $1::text IS NULL OR live.tenant = $1
        "#,
        tenant
    )
    .fetch_one(conn)
    .await?;
    Ok((row.active, row.unverified))
}

#[cfg(test)]
mod tests {
    use super::{GlassArtifactRow, PromotionBlock, promotion_of};
    use serde_json::json;

    fn artifact(report: serde_json::Value) -> GlassArtifactRow {
        serde_json::from_value(json!({
            "tenant": "t", "digest": "d1", "buildRunId": "r", "projectLockDigest": "p",
            "modelLockDigest": "m", "contractDigest": "c", "sdkVersion": "1.0.0",
            "surface": "storefront", "directionId": "editorial", "lockedRegions": {},
            "sourceFiles": {}, "sbom": {}, "auditReport": report, "signature": "s",
            "createdAt": "now",
        }))
        .unwrap()
    }

    #[test]
    fn only_a_passed_audit_of_the_same_digest_allows_promotion() {
        let passed = json!({"passed": true, "status": "browser_verified", "artifactDigest": "d1"});
        assert!(promotion_of(&artifact(passed.clone()), Some(true)).allowed);
        // A report without a signed audit behind it is only a claim.
        assert_eq!(
            promotion_of(&artifact(passed.clone()), None).reason,
            Some(PromotionBlock::AuditMissing)
        );
        assert_eq!(
            promotion_of(&artifact(passed), Some(false)).reason,
            Some(PromotionBlock::AuditFailed)
        );
        let other = json!({"passed": true, "status": "browser_verified", "artifactDigest": "d0"});
        assert!(!promotion_of(&artifact(other), Some(true)).allowed);
    }
}
