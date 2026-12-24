//! PostgreSQL store for crash-resumable Glass build runs, signed immutable ExperienceArtifacts, and CAS deployments.
use super::glass_quality::require_verified_audit;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Error, Result, bad, conflict};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlassBuildRun {
    pub tenant: String,
    pub id: String,
    pub role: String,
    pub state: String,
    pub step_cursor: String,
    pub lease_owner: Option<String>,
    pub lease_until: Option<String>,
    pub model_lock_id: String,
    pub model_lock_digest: String,
    pub project_lock_digest: String,
    pub contract_digest: String,
    pub direction_id: String,
    pub surface: String,
    pub sandbox_driver: String,
    pub checks: Value,
    pub candidate_digest: Option<String>,
    pub error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlassArtifactRow {
    pub tenant: String,
    pub digest: String,
    pub build_run_id: String,
    pub project_lock_digest: String,
    pub model_lock_digest: String,
    pub contract_digest: String,
    pub sdk_version: String,
    pub surface: String,
    pub direction_id: String,
    pub locked_regions: Value,
    pub source_files: Value,
    pub sbom: Value,
    pub audit_report: Value,
    pub signature: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlassDeploymentRow {
    pub tenant: String,
    pub surface: String,
    pub active_digest: String,
    pub previous_digest: Option<String>,
    pub promoted_by: String,
    pub promoted_at: String,
    pub revision: i64,
}

pub struct NewBuildRun<'a> {
    pub tenant: &'a str,
    pub id: &'a str,
    pub role: &'a str,
    pub step_cursor: &'a str,
    pub lease_owner: &'a str,
    pub lease_ttl_secs: i64,
    pub model_lock_id: &'a str,
    pub model_lock_digest: &'a str,
    pub project_lock_digest: &'a str,
    pub contract_digest: &'a str,
    pub direction_id: &'a str,
    pub surface: &'a str,
    pub sandbox_driver: &'a str,
    pub checks: &'a Value,
}

pub async fn insert_build_run(
    conn: &mut PgConnection,
    n: NewBuildRun<'_>,
) -> Result<GlassBuildRun> {
    let ttl_secs = n.lease_ttl_secs.max(1) as f64;
    Ok(sqlx::query_as!(
        GlassBuildRun,
        r#"
        INSERT INTO public.glass_build_runs (
            tenant, id, role, state, step_cursor, lease_owner, lease_until,
            model_lock_id, model_lock_digest, project_lock_digest, contract_digest,
            direction_id, surface, sandbox_driver, checks
        )
        VALUES (
            $1, $2, $3, 'running', $4, $5, now() + make_interval(secs => $14),
            $6, $7, $8, $9,
            $10, $11, $12, $13
        )
        RETURNING
            tenant, id, role, state, step_cursor, lease_owner,
            lease_until::text AS lease_until,
            model_lock_id, model_lock_digest, project_lock_digest, contract_digest,
            direction_id, surface, sandbox_driver, checks, candidate_digest, error,
            created_at::text AS "created_at!",
            updated_at::text AS "updated_at!"
        "#,
        n.tenant,
        n.id,
        n.role,
        n.step_cursor,
        n.lease_owner,
        n.model_lock_id,
        n.model_lock_digest,
        n.project_lock_digest,
        n.contract_digest,
        n.direction_id,
        n.surface,
        n.sandbox_driver,
        n.checks,
        ttl_secs
    )
    .fetch_one(conn)
    .await?)
}

/// Takes over a run whose request ended before its sources were stored. Runs that wait for the quality runner are not touched.
pub async fn acquire_resume_lease(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    lease_owner: &str,
) -> Result<Option<GlassBuildRun>> {
    Ok(sqlx::query_as!(
        GlassBuildRun,
        r#"
        UPDATE public.glass_build_runs
        SET lease_owner = $3,
            lease_until = now() + interval '120 seconds',
            state = 'running',
            updated_at = now()
        WHERE tenant = $1 AND id = $2
          AND step_cursor NOT IN ('awaiting_build', 'awaiting_browser_qa')
          AND (
            state IN ('queued', 'failed')
            OR (state = 'running' AND (lease_until IS NULL OR lease_until <= now()))
          )
        RETURNING
            tenant, id, role, state, step_cursor, lease_owner,
            lease_until::text AS lease_until,
            model_lock_id, model_lock_digest, project_lock_digest, contract_digest,
            direction_id, surface, sandbox_driver, checks, candidate_digest, error,
            created_at::text AS "created_at!",
            updated_at::text AS "updated_at!"
        "#,
        tenant,
        id,
        lease_owner
    )
    .fetch_optional(conn)
    .await?)
}

/// Hands a run with stored sources to the quality runner.
pub async fn queue_build_run(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    checks: &Value,
    candidate_digest: &str,
) -> Result<GlassBuildRun> {
    Ok(sqlx::query_as!(
        GlassBuildRun,
        r#"
        UPDATE public.glass_build_runs
        SET state = 'queued',
            step_cursor = 'awaiting_build',
            lease_owner = NULL,
            lease_until = NULL,
            attempts = 0,
            checks = $3,
            candidate_digest = $4,
            error = NULL,
            updated_at = now()
        WHERE tenant = $1 AND id = $2
        RETURNING
            tenant, id, role, state, step_cursor, lease_owner,
            lease_until::text AS lease_until,
            model_lock_id, model_lock_digest, project_lock_digest, contract_digest,
            direction_id, surface, sandbox_driver, checks, candidate_digest, error,
            created_at::text AS "created_at!",
            updated_at::text AS "updated_at!"
        "#,
        tenant,
        id,
        checks,
        candidate_digest
    )
    .fetch_one(conn)
    .await?)
}

pub async fn complete_build_run(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    step_cursor: &str,
    checks: &Value,
    candidate_digest: &str,
) -> Result<GlassBuildRun> {
    Ok(sqlx::query_as!(
        GlassBuildRun,
        r#"
        UPDATE public.glass_build_runs
        SET state = 'verified',
            step_cursor = $3,
            lease_owner = NULL,
            lease_until = NULL,
            checks = $4,
            candidate_digest = $5,
            error = NULL,
            updated_at = now()
        WHERE tenant = $1 AND id = $2
        RETURNING
            tenant, id, role, state, step_cursor, lease_owner,
            lease_until::text AS lease_until,
            model_lock_id, model_lock_digest, project_lock_digest, contract_digest,
            direction_id, surface, sandbox_driver, checks, candidate_digest, error,
            created_at::text AS "created_at!",
            updated_at::text AS "updated_at!"
        "#,
        tenant,
        id,
        step_cursor,
        checks,
        candidate_digest
    )
    .fetch_one(conn)
    .await?)
}

pub async fn fail_build_run(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    step_cursor: &str,
    checks: &Value,
    error_msg: &str,
) -> Result<Option<GlassBuildRun>> {
    Ok(sqlx::query_as!(
        GlassBuildRun,
        r#"
        UPDATE public.glass_build_runs
        SET state = 'failed',
            step_cursor = $3,
            lease_owner = NULL,
            lease_until = NULL,
            checks = $4,
            error = $5,
            updated_at = now()
        WHERE tenant = $1 AND id = $2
        RETURNING
            tenant, id, role, state, step_cursor, lease_owner,
            lease_until::text AS lease_until,
            model_lock_id, model_lock_digest, project_lock_digest, contract_digest,
            direction_id, surface, sandbox_driver, checks, candidate_digest, error,
            created_at::text AS "created_at!",
            updated_at::text AS "updated_at!"
        "#,
        tenant,
        id,
        step_cursor,
        checks,
        error_msg
    )
    .fetch_optional(conn)
    .await?)
}

pub async fn get_build_run(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
) -> Result<Option<GlassBuildRun>> {
    Ok(sqlx::query_as!(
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
        WHERE tenant = $1 AND id = $2
        "#,
        tenant,
        id
    )
    .fetch_optional(conn)
    .await?)
}

/// The last run that built a page from the definition a business brought.
pub async fn brought_run(
    conn: &mut PgConnection,
    tenant: &str,
    definition: &str,
) -> Result<Option<GlassBuildRun>> {
    Ok(sqlx::query_as!(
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
        WHERE tenant = $1 AND checks->'importedFrom'->>'digest' = $2
        ORDER BY created_at DESC, id DESC
        LIMIT 1
        "#,
        tenant,
        definition
    )
    .fetch_optional(conn)
    .await?)
}

pub struct NewArtifact<'a> {
    pub tenant: &'a str,
    pub digest: &'a str,
    pub build_run_id: &'a str,
    pub project_lock_digest: &'a str,
    pub model_lock_digest: &'a str,
    pub contract_digest: &'a str,
    pub sdk_version: &'a str,
    pub surface: &'a str,
    pub direction_id: &'a str,
    pub locked_regions: &'a Value,
    pub source_files: &'a Value,
    pub sbom: &'a Value,
    pub audit_report: &'a Value,
    pub signature: &'a str,
}

pub async fn upsert_artifact(
    conn: &mut PgConnection,
    a: NewArtifact<'_>,
) -> Result<GlassArtifactRow> {
    sqlx::query!(
        r#"
        INSERT INTO public.glass_experience_artifacts (
            tenant, digest, build_run_id, project_lock_digest, model_lock_digest,
            contract_digest, sdk_version, surface, direction_id,
            locked_regions, source_files, sbom, audit_report, signature
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
        ON CONFLICT (tenant, digest) DO NOTHING
        "#,
        a.tenant,
        a.digest,
        a.build_run_id,
        a.project_lock_digest,
        a.model_lock_digest,
        a.contract_digest,
        a.sdk_version,
        a.surface,
        a.direction_id,
        a.locked_regions,
        a.source_files,
        a.sbom,
        a.audit_report,
        a.signature
    )
    .execute(&mut *conn)
    .await?;
    get_artifact(conn, a.tenant, a.digest)
        .await?
        .ok_or_else(|| bad("inserted glass artifact not found"))
}

pub async fn get_artifact(
    conn: &mut PgConnection,
    tenant: &str,
    digest: &str,
) -> Result<Option<GlassArtifactRow>> {
    Ok(sqlx::query_as!(
        GlassArtifactRow,
        r#"
        SELECT
            tenant, digest, build_run_id, project_lock_digest, model_lock_digest,
            contract_digest, sdk_version, surface, direction_id,
            locked_regions, source_files, sbom, audit_report, signature,
            created_at::text AS "created_at!"
        FROM public.glass_experience_artifacts
        WHERE tenant = $1 AND digest = $2
        "#,
        tenant,
        digest
    )
    .fetch_optional(conn)
    .await?)
}

pub async fn list_artifacts(
    conn: &mut PgConnection,
    tenant: &str,
) -> Result<Vec<GlassArtifactRow>> {
    Ok(sqlx::query_as!(
        GlassArtifactRow,
        r#"
        SELECT
            tenant, digest, build_run_id, project_lock_digest, model_lock_digest,
            contract_digest, sdk_version, surface, direction_id,
            locked_regions, source_files, sbom, audit_report, signature,
            created_at::text AS "created_at!"
        FROM public.glass_experience_artifacts
        WHERE tenant = $1
        ORDER BY created_at DESC, digest
        LIMIT 50
        "#,
        tenant
    )
    .fetch_all(conn)
    .await?)
}

/// Puts a measured page on a surface when `expected_active_digest` is what stands there.
///
/// `gives_way` decides whether the live page may give way to the next one. It is asked while the deployment is locked,
/// and what it answers is returned; the first page of a surface replaces nothing.
pub async fn promote_deployment_cas<T>(
    conn: &mut PgConnection,
    tenant: &str,
    surface: &str,
    candidate_digest: &str,
    expected_active_digest: Option<&str>,
    promoted_by: &str,
    gives_way: impl FnOnce(&GlassArtifactRow, &GlassArtifactRow) -> Result<Option<T>>,
) -> Result<(GlassDeploymentRow, Option<T>)> {
    let artifact = get_artifact(conn, tenant, candidate_digest)
        .await?
        .ok_or_else(|| bad("candidate experience artifact not found for tenant"))?;
    if artifact.surface != surface {
        return Err(bad(
            "experience artifact surface does not match promotion target",
        ));
    }
    require_verified_audit(conn, &artifact).await?;
    let current = sqlx::query!(
        r#"
        SELECT active_digest, revision
        FROM public.glass_deployments
        WHERE tenant = $1 AND surface = $2
        FOR UPDATE
        "#,
        tenant,
        surface
    )
    .fetch_optional(&mut *conn)
    .await?;

    match current {
        None => {
            if let Some(exp) = expected_active_digest
                && !exp.trim().is_empty()
            {
                return Err(conflict(
                    "expectedActiveDigest provided but no active deployment exists",
                ));
            }
            let first = sqlx::query_as!(
                GlassDeploymentRow,
                r#"
                INSERT INTO public.glass_deployments (
                    tenant, surface, active_digest, previous_digest, promoted_by, promoted_at, revision
                )
                VALUES ($1, $2, $3, NULL, $4, now(), 1)
                ON CONFLICT (tenant, surface) DO NOTHING
                RETURNING
                    tenant, surface, active_digest, previous_digest, promoted_by,
                    promoted_at::text AS "promoted_at!", revision
                "#,
                tenant,
                surface,
                candidate_digest,
                promoted_by
            )
            .fetch_optional(conn)
            .await?;
            // Somebody else put the first page here in the meantime; there was no row to wait for.
            let first = first.ok_or_else(changed_meanwhile)?;
            Ok((first, None))
        }
        Some(cur) => {
            let expected = expected_active_digest
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| {
                    conflict(
                        "expectedActiveDigest required when an active deployment already exists",
                    )
                })?;
            if cur.active_digest != expected {
                return Err(changed_meanwhile());
            }
            let live = live_artifact(&mut *conn, tenant, &cur.active_digest).await?;
            let said = gives_way(&live, &artifact)?;
            let next = sqlx::query_as!(
                GlassDeploymentRow,
                r#"
                UPDATE public.glass_deployments
                SET previous_digest = active_digest,
                    active_digest = $3,
                    promoted_by = $4,
                    promoted_at = now(),
                    revision = revision + 1
                WHERE tenant = $1 AND surface = $2 AND revision = $5
                RETURNING
                    tenant, surface, active_digest, previous_digest, promoted_by,
                    promoted_at::text AS "promoted_at!", revision
                "#,
                tenant,
                surface,
                candidate_digest,
                promoted_by,
                cur.revision
            )
            .fetch_one(conn)
            .await?;
            Ok((next, said))
        }
    }
}

/// Goes back to the page before the live one, or to the one named. `gives_way` decides as it does for a promotion.
pub async fn rollback_deployment<T>(
    conn: &mut PgConnection,
    tenant: &str,
    surface: &str,
    target_digest: Option<&str>,
    promoted_by: &str,
    gives_way: impl FnOnce(&GlassArtifactRow, &GlassArtifactRow) -> Result<Option<T>>,
) -> Result<(GlassDeploymentRow, Option<T>)> {
    let cur = sqlx::query!(
        r#"
        SELECT active_digest, previous_digest, revision
        FROM public.glass_deployments
        WHERE tenant = $1 AND surface = $2
        FOR UPDATE
        "#,
        tenant,
        surface
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| bad("no active deployment to roll back"))?;

    let target = target_digest
        .map(str::to_owned)
        .or(cur.previous_digest.clone())
        .ok_or_else(|| bad("no previous digest or explicit targetDigest to roll back to"))?;
    let artifact = get_artifact(conn, tenant, &target)
        .await?
        .ok_or_else(|| bad("rollback target artifact not found"))?;
    if artifact.surface != surface {
        return Err(bad("rollback target surface mismatch"));
    }
    require_verified_audit(conn, &artifact).await?;
    let live = live_artifact(&mut *conn, tenant, &cur.active_digest).await?;
    let said = gives_way(&live, &artifact)?;

    let back = sqlx::query_as!(
        GlassDeploymentRow,
        r#"
        UPDATE public.glass_deployments
        SET previous_digest = active_digest,
            active_digest = $3,
            promoted_by = $4,
            promoted_at = now(),
            revision = revision + 1
        WHERE tenant = $1 AND surface = $2 AND revision = $5
        RETURNING
            tenant, surface, active_digest, previous_digest, promoted_by,
            promoted_at::text AS "promoted_at!", revision
        "#,
        tenant,
        surface,
        target,
        promoted_by,
        cur.revision
    )
    .fetch_one(conn)
    .await?;
    Ok((back, said))
}

/// Adds to what a run knows about its page. State, steps and lease of the run stay as they are.
pub async fn note_on_run(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    note: &Value,
) -> Result<()> {
    sqlx::query!(
        "UPDATE public.glass_build_runs SET checks = checks || $3 WHERE tenant = $1 AND id = $2",
        tenant,
        id,
        note
    )
    .execute(conn)
    .await?;
    Ok(())
}

fn changed_meanwhile() -> Error {
    conflict("promotion CAS conflict: active digest changed concurrently")
}

async fn live_artifact(
    conn: &mut PgConnection,
    tenant: &str,
    digest: &str,
) -> Result<GlassArtifactRow> {
    get_artifact(conn, tenant, digest)
        .await?
        .ok_or_else(|| bad("active deployment references missing artifact"))
}

pub async fn get_active_deployment(
    conn: &mut PgConnection,
    tenant: &str,
    surface: &str,
) -> Result<Option<(GlassDeploymentRow, GlassArtifactRow)>> {
    let dep = sqlx::query_as!(
        GlassDeploymentRow,
        r#"
        SELECT
            tenant, surface, active_digest, previous_digest, promoted_by,
            promoted_at::text AS "promoted_at!", revision
        FROM public.glass_deployments
        WHERE tenant = $1 AND surface = $2
        "#,
        tenant,
        surface
    )
    .fetch_optional(&mut *conn)
    .await?;
    let Some(dep) = dep else {
        return Ok(None);
    };
    let artifact = live_artifact(conn, tenant, &dep.active_digest).await?;
    Ok(Some((dep, artifact)))
}

pub async fn list_active_deployments(
    conn: &mut PgConnection,
    tenant: &str,
) -> Result<Vec<GlassDeploymentRow>> {
    Ok(sqlx::query_as!(
        GlassDeploymentRow,
        r#"
        SELECT
            tenant, surface, active_digest, previous_digest, promoted_by,
            promoted_at::text AS "promoted_at!", revision
        FROM public.glass_deployments
        WHERE tenant = $1
        ORDER BY surface
        "#,
        tenant
    )
    .fetch_all(conn)
    .await?)
}

pub async fn update_artifact_audit(
    conn: &mut PgConnection,
    tenant: &str,
    digest: &str,
    audit_report: &Value,
) -> Result<Option<GlassArtifactRow>> {
    Ok(sqlx::query_as!(
        GlassArtifactRow,
        r#"
        UPDATE public.glass_experience_artifacts
        SET audit_report = $3
        WHERE tenant = $1 AND digest = $2
        RETURNING
            tenant, digest, build_run_id, project_lock_digest, model_lock_digest,
            contract_digest, sdk_version, surface, direction_id,
            locked_regions, source_files, sbom, audit_report, signature,
            created_at::text AS "created_at!"
        "#,
        tenant,
        digest,
        audit_report
    )
    .fetch_optional(conn)
    .await?)
}
