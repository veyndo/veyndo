//! Work of App Studio the signed runner does outside of the server: hook builds in the locked container and browser
//! measurements of native views. Equal requests share one row, so a finished result is reused.
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Result, conflict, uid};

/// How often a job may be leased before it counts as failed.
const MAX_ATTEMPTS: i32 = 3;
/// How long a runner that reports itself alive keeps its job after each report. One that never does keeps the lease of
/// `claim`, because nothing tells whether it still works.
pub const RENEWED_SECONDS: i32 = 120;

/// What the runner is asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Compile a hook program without network and with the pinned toolchain.
    HookBuild,
    /// Render the native views of a build in Chromium and check them.
    InterfaceReview,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::HookBuild => "hook_build",
            Kind::InterfaceReview => "interface_review",
        }
    }
}

/// A stored job.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub tenant: String,
    pub id: String,
    pub kind: String,
    pub subject: String,
    pub request: Value,
    pub state: String,
    pub attempts: i32,
    pub lease_owner: Option<String>,
    pub result: Option<Value>,
    pub error: Option<String>,
    pub runner_id: Option<String>,
    pub created_by: String,
}
impl Job {
    /// Whether the job still waits for or runs in the runner.
    pub fn open(&self) -> bool {
        matches!(self.state.as_str(), "queued" | "running")
    }
}

/// Queues a job or returns the one that already answers the same subject. A job that was given up starts again.
pub async fn request(
    conn: &mut PgConnection,
    t: &str,
    kind: Kind,
    subject: &str,
    request: &Value,
    created_by: &str,
) -> Result<Job> {
    Ok(sqlx::query_as!(
        Job,
        r#"
        INSERT INTO public.developer_jobs AS job (tenant, id, kind, subject, request, created_by)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (tenant, kind, subject) DO UPDATE
        SET state = CASE WHEN job.state = 'failed' THEN 'queued' ELSE job.state END,
            attempts = CASE WHEN job.state = 'failed' THEN 0 ELSE job.attempts END,
            error = CASE WHEN job.state = 'failed' THEN NULL ELSE job.error END,
            request = CASE WHEN job.state = 'failed' THEN excluded.request ELSE job.request END,
            updated_at = now()
        RETURNING tenant, id, kind, subject, request, state, attempts, lease_owner, result, error, runner_id, created_by
        "#,
        t,
        uid(),
        kind.name(),
        subject,
        request,
        created_by
    )
    .fetch_one(conn)
    .await?)
}

/// The job that answers a subject, if one was asked for.
pub async fn of_subject(
    conn: &mut PgConnection,
    t: &str,
    kind: Kind,
    subject: &str,
) -> Result<Option<Job>> {
    Ok(sqlx::query_as!(
        Job,
        "SELECT tenant,id,kind,subject,request,state,attempts,lease_owner,result,error,runner_id,created_by FROM public.developer_jobs WHERE tenant=$1 AND kind=$2 AND subject=$3",
        t,
        kind.name(),
        subject
    )
    .fetch_optional(conn)
    .await?)
}

/// Leases the oldest waiting job for the runner. Jobs that were leased too often are given up.
pub async fn claim(
    conn: &mut PgConnection,
    lease_owner: &str,
    tenant: Option<&str>,
) -> Result<Option<Job>> {
    sqlx::query!(
        r#"
        UPDATE public.developer_jobs
        SET state = 'failed', lease_owner = NULL, lease_until = NULL, updated_at = now(),
            error = 'the runner stopped before it finished; the job was given up'
        WHERE attempts >= $1 AND state = 'running' AND lease_until <= now()
        "#,
        MAX_ATTEMPTS
    )
    .execute(&mut *conn)
    .await?;
    Ok(sqlx::query_as!(
        Job,
        r#"
        WITH next AS MATERIALIZED (
            SELECT tenant, id
            FROM public.developer_jobs
            WHERE (state = 'queued' OR (state = 'running' AND lease_until <= now()))
              AND ($2::text IS NULL OR tenant = $2)
            ORDER BY created_at, id
            LIMIT 1
            FOR UPDATE SKIP LOCKED
        )
        UPDATE public.developer_jobs job
        SET state = 'running', lease_owner = $1, lease_until = now() + interval '15 minutes',
            attempts = job.attempts + 1, updated_at = now()
        FROM next
        WHERE job.tenant = next.tenant AND job.id = next.id
        RETURNING job.tenant, job.id, job.kind, job.subject, job.request, job.state, job.attempts,
                  job.lease_owner, job.result, job.error, job.runner_id, job.created_by
        "#,
        lease_owner,
        tenant
    )
    .fetch_optional(conn)
    .await?)
}

/// Whether a runner holds a job of any shop right now.
pub async fn in_hand(conn: &mut PgConnection) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM public.developer_jobs WHERE state = 'running' AND lease_until > now()) AS "held!""#
    )
    .fetch_one(conn)
    .await?)
}

/// The leased job of a runner; a lease that ran out or belongs to somebody else is refused.
pub async fn held(conn: &mut PgConnection, t: &str, id: &str, lease: &str) -> Result<Job> {
    sqlx::query_as!(
        Job,
        r#"
        SELECT tenant,id,kind,subject,request,state,attempts,lease_owner,result,error,runner_id,created_by
        FROM public.developer_jobs
        WHERE tenant = $1 AND id = $2 AND state = 'running' AND lease_owner = $3 AND lease_until > now()
        FOR UPDATE
        "#,
        t,
        id,
        lease
    )
    .fetch_optional(conn)
    .await?
    .ok_or_else(|| conflict("This job is not leased to the runner"))
}

/// Notes that the runner still works on its job. From the first report on, the job goes to another runner soon after the
/// reports end; a lease that ran out or belongs to somebody else is refused.
pub async fn renew(conn: &mut PgConnection, t: &str, id: &str, lease: &str) -> Result<()> {
    let renewed = sqlx::query!(
        r#"
        UPDATE public.developer_jobs
        SET lease_until = now() + make_interval(secs => $4::int4), updated_at = now()
        WHERE tenant = $1 AND id = $2 AND state = 'running' AND lease_owner = $3 AND lease_until > now()
        "#,
        t,
        id,
        lease,
        RENEWED_SECONDS
    )
    .execute(conn)
    .await?;
    if renewed.rows_affected() == 0 {
        return Err(conflict("This job is not leased to the runner"));
    }
    Ok(())
}

/// Stores the measured result with the runner that signed it.
pub async fn finish(
    conn: &mut PgConnection,
    job: &Job,
    result: &Value,
    runner_id: &str,
    signature: &str,
) -> Result<()> {
    sqlx::query!(
        r#"
        UPDATE public.developer_jobs
        SET state = 'done', result = $3, runner_id = $4, runner_signature = $5, error = NULL,
            lease_owner = NULL, lease_until = NULL, updated_at = now()
        WHERE tenant = $1 AND id = $2
        "#,
        job.tenant,
        job.id,
        result,
        runner_id,
        signature
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Gives a job up with the reason; the next request for the same subject starts it again.
pub async fn fail(conn: &mut PgConnection, job: &Job, reason: &str) -> Result<()> {
    sqlx::query!(
        r#"
        UPDATE public.developer_jobs
        SET state = 'failed', error = $3, lease_owner = NULL, lease_until = NULL, updated_at = now()
        WHERE tenant = $1 AND id = $2
        "#,
        job.tenant,
        job.id,
        reason
    )
    .execute(conn)
    .await?;
    Ok(())
}
