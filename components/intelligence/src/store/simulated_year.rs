//! The rows of simulated years (`simulated_bookings`) and what makes a year run share the installation: one of them works at a time, in slices.
use super::agent_runs::Lease;
use serde_json::Value;
use sqlx::PgExecutor;
use veyndo_core::{Result, State, conflict};

/// A recorded booking with what the run needs to go on.
pub struct BookingRow {
    pub record: Value,
    pub work: Option<Value>,
}

/// Every booking a run recorded, in the order the customers came.
pub async fn bookings(e: impl PgExecutor<'_>, tenant: &str, run: &str) -> Result<Vec<BookingRow>> {
    Ok(sqlx::query_as!(
        BookingRow,
        "SELECT record,work FROM simulated_bookings WHERE tenant=$1 AND run_id=$2 ORDER BY number",
        tenant,
        run
    )
    .fetch_all(e)
    .await?)
}

/// Records a booking and extends the lease in one statement, so a run that was stopped or lost its lease records nothing.
pub async fn record(
    a: &State,
    r: Lease<'_>,
    number: i32,
    record: &Value,
    work: Option<&Value>,
) -> Result<()> {
    let written = sqlx::query!(
        "WITH held AS (UPDATE tasks SET run_until=now()+interval '240 seconds' WHERE tenant=$1 AND id=$2 AND run_lease=$3 AND run_state='running' AND run_until>now() RETURNING tenant,id)
         INSERT INTO simulated_bookings(tenant,run_id,number,record,work) SELECT tenant,id,$4,$5,$6 FROM held
         ON CONFLICT(tenant,run_id,number) DO UPDATE SET record=EXCLUDED.record,work=EXCLUDED.work",
        r.tenant,
        r.id,
        r.lease,
        number,
        record,
        work
    )
    .execute(&a.db)
    .await?
    .rows_affected();
    if written == 1 {
        Ok(())
    } else {
        Err(conflict("Agent run cancelled or lease lost"))
    }
}

/// Removes the sessions and carts of a run that is over; the evidence stays.
pub async fn forget_work(e: impl PgExecutor<'_>, tenant: &str, run: &str) -> Result<()> {
    sqlx::query!(
        "UPDATE simulated_bookings SET work=NULL WHERE tenant=$1 AND run_id=$2 AND work IS NOT NULL",
        tenant,
        run
    )
    .execute(e)
    .await?;
    Ok(())
}

/// Whether a year run of the sandbox is not over yet.
pub async fn unfinished(e: impl PgExecutor<'_>, tenant: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM tasks WHERE tenant=$1 AND run_state IN ('queued','running','paused','uncertain') AND run_request->'scenario'->>'kind'='year') AS "unfinished!""#,
        tenant
    )
    .fetch_one(e)
    .await?)
}

/// Gives the worker back after a slice of a long run: the run waits its turn behind everything that is queued, or rests
/// when somebody asked for a pause. False when the lease is lost.
pub async fn give_way(a: &State, r: Lease<'_>) -> Result<bool> {
    let queued = sqlx::query!(
        "UPDATE tasks SET run_state=CASE WHEN run_pause THEN 'paused' ELSE 'queued' END,run_pause=false,run_after=now(),run_lease=NULL,run_until=NULL,run_updated=now() WHERE tenant=$1 AND id=$2 AND run_lease=$3 AND run_state='running' AND run_until>now()",
        r.tenant,
        r.id,
        r.lease
    )
    .execute(&a.db)
    .await?
    .rows_affected()
        == 1;
    if queued {
        super::agent_runs::notify_ready(&a.db).await?;
    }
    Ok(queued)
}

/// Whether another year run works anywhere in the installation. Holds the admission of year runs until the transaction
/// ends; while another worker holds it, the answer is yes.
pub async fn another_works(conn: &mut sqlx::PgConnection) -> Result<bool> {
    let admitted = sqlx::query_scalar!(
        r#"SELECT pg_try_advisory_xact_lock(hashtextextended('simulated-year',2)) AS "admitted!""#
    )
    .fetch_one(&mut *conn)
    .await?;
    if !admitted {
        return Ok(true);
    }
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM tasks WHERE run_state='running' AND run_until>now() AND run_request->'scenario'->>'kind'='year') AS "works!""#
    )
    .fetch_one(conn)
    .await?)
}
