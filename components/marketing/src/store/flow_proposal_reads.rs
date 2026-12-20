//! Flow job state that flow-template proposals check: whether the job still holds its lease and sibling job IDs of the same flow.
use sqlx::{PgConnection, PgExecutor};
use veyndo_core::Result;

/// Whether the flow job is still running under an unexpired lease, row-locked; None when the job is gone.
pub async fn lease_held(e: impl PgExecutor<'_>, tenant: &str, job: &str) -> Result<Option<bool>> {
    Ok(sqlx::query_scalar!(r#"WITH held AS MATERIALIZED (SELECT state,lease_until FROM flow_jobs WHERE tenant=$1 AND id=$2 FOR UPDATE) SELECT state='running' AND lease_until>clock_timestamp() AS "held!" FROM held"#,
        tenant, job).fetch_optional(e).await?)
}

/// Job IDs belonging to the same tenant and flow as `job`.
pub async fn flow_job_ids(conn: &mut PgConnection, tenant: &str, job: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM flow_jobs WHERE tenant=$1 AND flow=(SELECT flow FROM flow_jobs WHERE tenant=$1 AND id=$2)",
        tenant,
        job
    )
    .fetch_all(conn)
    .await?)
}
