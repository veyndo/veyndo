//! App Studio work for the signed runner (`scripts/glass_qa_runner.py`): it leases hook builds and interface
//! measurements of any shop, reports that it still works on them and sends back what it measured. Only its signature is accepted; no API user has one.
use super::reviews;
use crate::auth::SecureRoutes;
use crate::foundation::App;
use crate::glass_ops_quality::{check_runner_id, parsed, runner_signature};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_app_platform::domain::hook_program::Measured;
use veyndo_app_platform::store::developer_jobs::{self, Job, Kind};
use veyndo_core::shop_scope::tenant;
use veyndo_core::{Error, RequestContext, Result, bad};
use veyndo_runtime::tenant_scope::{Scope, scoped};

const CLAIM: &str = "/api/developer/runner/claim";
/// A component with its log, or a measurement with one screenshot of each size.
const RESULT_LIMIT: usize = 24 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Claim {
    runner_id: String,
    /// Limits the runner to one shop.
    #[serde(default)]
    tenant: Option<String>,
}

/// Leases the oldest waiting job of any shop; the runner works for the whole installation.
async fn claim(State(a): State<App>, h: RequestContext, raw: Bytes) -> Result<Json<Value>> {
    runner_signature(&h, "", CLAIM, &raw)?;
    let input: Claim = parsed(&raw)?;
    check_runner_id(&input.runner_id)?;
    let lease = format!("{}:{}", input.runner_id, veyndo_core::uid());
    let job = scoped(Scope::System, async {
        let mut tx = a.core.db.begin().await?;
        let job = developer_jobs::claim(&mut tx, &lease, input.tenant.as_deref()).await?;
        tx.commit().await?;
        Ok::<_, Error>(job)
    })
    .await?;
    let Some(job) = job else {
        return Ok(Json(json!({ "work": null })));
    };
    let mut work = json!({
        "tenant": job.tenant, "id": job.id, "kind": job.kind, "lease": job.lease_owner, "request": job.request,
    });
    if job.kind == Kind::InterfaceReview.name() {
        reviews::add_page(&a, &job, &mut work)?;
    }
    Ok(Json(json!({ "work": work })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Alive {
    lease: String,
    runner_id: String,
}

/// A runner reports that it still works on a job and learns how long it keeps the job without another report. The call is
/// optional: a runner that never reports keeps its first, longer lease.
async fn renew(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    raw: Bytes,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    runner_signature(&h, &t, &format!("/api/developer/runner/{id}/renew"), &raw)?;
    let input: Alive = parsed(&raw)?;
    check_runner_id(&input.runner_id)?;
    let mut tx = a.core.db.begin().await?;
    developer_jobs::renew(&mut tx, &t, &id, &input.lease).await?;
    tx.commit().await?;
    Ok(Json(
        json!({ "leaseSeconds": developer_jobs::RENEWED_SECONDS }),
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Finished {
    lease: String,
    runner_id: String,
    #[serde(default)]
    result: Value,
    /// Why the runner could not do the work at all.
    #[serde(default)]
    failure: Option<String>,
}

/// Gives a job up. What the installation has to correct is no result: the next request starts it again.
async fn given_up(
    mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
    job: &Job,
    reason: &str,
) -> Result<Json<Value>> {
    let reason: String = reason.chars().take(500).collect();
    developer_jobs::fail(&mut tx, job, &reason).await?;
    tx.commit().await?;
    Ok(Json(json!({"state": "failed", "reason": reason})))
}

/// Stores a measured result.
async fn result(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    raw: Bytes,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let signature = runner_signature(&h, &t, &format!("/api/developer/runner/{id}/result"), &raw)?;
    let input: Finished = parsed(&raw)?;
    check_runner_id(&input.runner_id)?;
    let mut tx = a.core.db.begin().await?;
    let job = developer_jobs::held(&mut tx, &t, &id, &input.lease).await?;
    if let Some(reason) = &input.failure {
        return given_up(tx, &job, reason).await;
    }
    if job.kind == Kind::InterfaceReview.name() {
        reviews::measured(&mut tx, &job, &input.result, &input.runner_id).await?;
    } else {
        let build: Measured = serde_json::from_value(input.result.clone())
            .map_err(|e| bad(format!("invalid hook build: {e}")))?;
        if let Err(problem) = build.component()
            && !problem.author
        {
            return given_up(tx, &job, &problem.detail).await;
        }
    }
    developer_jobs::finish(&mut tx, &job, &input.result, &input.runner_id, &signature).await?;
    tx.commit().await?;
    Ok(Json(json!({ "state": "done" })))
}

pub(crate) fn router() -> Router<App> {
    Router::new()
        // The signature of the runner replaces a login; see `runner_signature`.
        .secure_route(CLAIM, &[("POST", "public")], post(claim))
        .secure_route(
            "/api/developer/runner/{id}/renew",
            &[("POST", "public")],
            post(renew),
        )
        .secure_route(
            "/api/developer/runner/{id}/result",
            &[("POST", "public")],
            post(result).layer(DefaultBodyLimit::max(RESULT_LIMIT)),
        )
}
