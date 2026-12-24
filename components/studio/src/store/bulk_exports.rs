//! Bulk export jobs (`bulk_exports`) and their encoded batches (`bulk_export_chunks`): create, list, cancel, lease the least recently advanced job, commit one batch with its cursor and counts, release, fail, read chunks for a download and expire old jobs. Columns checked at compile time.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::Result;

/// A stored export job.
pub struct Export {
    pub tenant: String,
    pub id: String,
    pub resource: String,
    pub format: String,
    pub state: String,
    pub actor: String,
    pub filter: Value,
    pub cursor: Option<String>,
    pub rows_written: i64,
    pub chunks: i32,
    pub bytes: i64,
    pub error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub finished_at: Option<String>,
    pub expires_at: String,
}

/// A job to create.
pub struct New<'a> {
    pub tenant: &'a str,
    pub id: &'a str,
    pub resource: &'a str,
    pub format: &'a str,
    pub actor: &'a str,
    pub filter: &'a Value,
}

pub async fn insert(conn: &mut PgConnection, n: New<'_>) -> Result<()> {
    sqlx::query!(
        "INSERT INTO bulk_exports(tenant,id,resource,format,actor,filter) VALUES($1,$2,$3,$4,$5,$6)",
        n.tenant,
        n.id,
        n.resource,
        n.format,
        n.actor,
        n.filter
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// How many jobs of the shop are still queued or running.
pub async fn active(conn: &mut PgConnection, tenant: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM bulk_exports WHERE tenant=$1 AND state IN ('queued','running')"#,
        tenant
    )
    .fetch_one(conn)
    .await?)
}

pub async fn list(conn: &mut PgConnection, tenant: &str) -> Result<Vec<Export>> {
    Ok(sqlx::query_as!(
        Export,
        r#"SELECT tenant,id,resource,format,state,actor,filter,cursor,rows_written,chunks,bytes,error,created_at::text AS "created_at!",updated_at::text AS "updated_at!",finished_at::text AS finished_at,expires_at::text AS "expires_at!" FROM bulk_exports WHERE tenant=$1 ORDER BY created_at DESC,id LIMIT 50"#,
        tenant
    )
    .fetch_all(conn)
    .await?)
}

pub async fn get(conn: &mut PgConnection, tenant: &str, id: &str) -> Result<Option<Export>> {
    Ok(sqlx::query_as!(
        Export,
        r#"SELECT tenant,id,resource,format,state,actor,filter,cursor,rows_written,chunks,bytes,error,created_at::text AS "created_at!",updated_at::text AS "updated_at!",finished_at::text AS finished_at,expires_at::text AS "expires_at!" FROM bulk_exports WHERE tenant=$1 AND id=$2"#,
        tenant,
        id
    )
    .fetch_optional(conn)
    .await?)
}

/// Cancels a queued or running job; false when it already ended.
pub async fn cancel(conn: &mut PgConnection, tenant: &str, id: &str) -> Result<bool> {
    Ok(sqlx::query!(
        "UPDATE bulk_exports SET state='cancelled',lease=NULL,lease_until=NULL,updated_at=now(),finished_at=now() WHERE tenant=$1 AND id=$2 AND state IN ('queued','running')",
        tenant,
        id
    )
    .execute(conn)
    .await?
    .rows_affected()
        == 1)
}

/// Leases the least recently advanced runnable job of any live shop for two minutes (system scope).
pub async fn lease(conn: &mut PgConnection, lease: &str) -> Result<Option<Export>> {
    let active = veyndo_core::store::tenants::active_live_ids(&mut *conn).await?;
    Ok(sqlx::query_as!(
        Export,
        r#"WITH next AS MATERIALIZED (SELECT e.tenant,e.id FROM bulk_exports e WHERE e.tenant=ANY($2) AND e.state IN ('queued','running') AND (e.lease_until IS NULL OR e.lease_until<now()) ORDER BY e.updated_at LIMIT 1 FOR UPDATE OF e SKIP LOCKED)
UPDATE bulk_exports j SET state='running',lease=$1,lease_until=now()+interval '2 minutes' FROM next WHERE j.tenant=next.tenant AND j.id=next.id
RETURNING j.tenant,j.id,j.resource,j.format,j.state,j.actor,j.filter,j.cursor,j.rows_written,j.chunks,j.bytes,j.error,j.created_at::text AS "created_at!",j.updated_at::text AS "updated_at!",j.finished_at::text AS finished_at,j.expires_at::text AS "expires_at!""#,
        lease,
        &active
    )
    .fetch_optional(conn)
    .await?)
}

/// One committed batch; an empty body stores no chunk.
pub struct Batch<'a> {
    pub rows: i32,
    pub body: &'a str,
    pub cursor: Option<&'a str>,
    pub done: bool,
}

/// Stores the next chunk and advances the job in the same transaction; false when the lease was lost or the job was cancelled.
pub async fn advance(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    lease: &str,
    b: Batch<'_>,
) -> Result<bool> {
    let seq = sqlx::query_scalar!(
        "UPDATE bulk_exports SET cursor=coalesce($4,cursor),rows_written=rows_written+$5::int4,chunks=chunks+CASE WHEN octet_length($6)>0 THEN 1 ELSE 0 END,bytes=bytes+octet_length($6),updated_at=now(),state=CASE WHEN $7 THEN 'completed' ELSE state END,finished_at=CASE WHEN $7 THEN now() END,lease=CASE WHEN $7 THEN NULL ELSE lease END,lease_until=CASE WHEN $7 THEN NULL ELSE lease_until END WHERE tenant=$1 AND id=$2 AND lease=$3 AND state='running' RETURNING chunks",
        tenant,
        id,
        lease,
        b.cursor,
        b.rows,
        b.body,
        b.done
    )
    .fetch_optional(&mut *conn)
    .await?;
    let Some(chunks) = seq else {
        return Ok(false);
    };
    if !b.body.is_empty() {
        sqlx::query!(
            "INSERT INTO bulk_export_chunks(tenant,export_id,seq,rows,body) VALUES($1,$2,$3,$4,$5)",
            tenant,
            id,
            chunks - 1,
            b.rows,
            b.body
        )
        .execute(conn)
        .await?;
    }
    Ok(true)
}

/// Ends a leased job with an error.
pub async fn fail(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    lease: &str,
    error: &str,
) -> Result<()> {
    sqlx::query!(
        "UPDATE bulk_exports SET state='failed',error=$4,lease=NULL,lease_until=NULL,updated_at=now(),finished_at=now() WHERE tenant=$1 AND id=$2 AND lease=$3",
        tenant,
        id,
        lease,
        error
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Releases a lease so another shop's job can advance next; a transient error delays this job by half a minute.
pub async fn release(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    lease: &str,
    delay: bool,
) -> Result<()> {
    sqlx::query!(
        "UPDATE bulk_exports SET lease=NULL,lease_until=CASE WHEN $4 THEN now()+interval '30 seconds' END WHERE tenant=$1 AND id=$2 AND lease=$3",
        tenant,
        id,
        lease,
        delay
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Chunks after `after` in order, at most `limit`.
pub async fn chunks(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    after: i32,
    limit: i64,
) -> Result<Vec<(i32, String)>> {
    Ok(sqlx::query!(
        "SELECT seq,body FROM bulk_export_chunks WHERE tenant=$1 AND export_id=$2 AND seq>$3 ORDER BY seq LIMIT $4",
        tenant,
        id,
        after,
        limit
    )
    .fetch_all(conn)
    .await?
    .into_iter()
    .map(|r| (r.seq, r.body))
    .collect())
}

/// Deletes expired jobs with their chunks (system scope), a bounded number per call.
pub async fn expire(conn: &mut PgConnection) -> Result<u64> {
    Ok(sqlx::query!(
        "DELETE FROM bulk_exports WHERE (tenant,id) IN (SELECT tenant,id FROM bulk_exports WHERE expires_at<now() LIMIT 20)"
    )
    .execute(conn)
    .await?
    .rows_affected())
}
