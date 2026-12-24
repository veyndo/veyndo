//! The records of shops that leave this installation or arrive in it, and the sealed pieces of their archives. Every change states the state it starts from, so two callers never take the same step twice.
use crate::Result;
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

/// The side of a move this installation is on.
pub const OUT: &str = "out";
pub const IN: &str = "in";

/// One move as its record states it.
#[derive(Clone)]
pub struct Move {
    pub tenant: String,
    pub id: String,
    pub direction: String,
    pub state: String,
    pub target_key: String,
    pub digest: Option<String>,
    pub size: i64,
    pub fence: Option<i64>,
    pub status_before: String,
    pub owner_account: Option<String>,
    pub retention_days: i32,
    pub report: Value,
    pub error: Option<String>,
    pub created_by: String,
    pub created_at: String,
    pub confirmed_at: Option<String>,
    pub opened_at: Option<String>,
    pub delete_after: Option<String>,
    pub deleted_at: Option<String>,
    pub attempts: i32,
}

/// What the start of a move fixes.
pub struct NewMove<'a> {
    pub tenant: &'a str,
    pub id: &'a str,
    pub direction: &'a str,
    pub state: &'a str,
    pub target_key: &'a str,
    pub digest: Option<&'a str>,
    pub size: i64,
    pub status_before: &'a str,
    pub owner_account: Option<&'a str>,
    pub retention_days: i32,
    pub report: Value,
    pub created_by: &'a str,
}

pub async fn insert(conn: &mut PgConnection, m: NewMove<'_>) -> Result<()> {
    sqlx::query!(
        "INSERT INTO shop_moves(tenant,id,direction,state,target_key,digest,size,status_before,owner_account,retention_days,report,created_by) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
        m.tenant,
        m.id,
        m.direction,
        m.state,
        m.target_key,
        m.digest,
        m.size,
        m.status_before,
        m.owner_account,
        m.retention_days,
        m.report,
        m.created_by
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// The record of a move under an update lock.
pub async fn lock(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    direction: &str,
) -> Result<Option<Move>> {
    Ok(sqlx::query_as!(
        Move,
        r#"SELECT tenant,id,direction,state,target_key,digest,size,fence,status_before,owner_account,retention_days,report,error,created_by,
           created_at::text AS "created_at!",confirmed_at::text,opened_at::text,delete_after::text,deleted_at::text,attempts
           FROM shop_moves WHERE tenant=$1 AND id=$2 AND direction=$3 FOR UPDATE"#,
        tenant,
        id,
        direction
    )
    .fetch_optional(conn)
    .await?)
}

/// The moves of one shop on one side, newest first.
pub async fn of_shop(conn: &mut PgConnection, tenant: &str, direction: &str) -> Result<Vec<Move>> {
    Ok(sqlx::query_as!(
        Move,
        r#"SELECT tenant,id,direction,state,target_key,digest,size,fence,status_before,owner_account,retention_days,report,error,created_by,
           created_at::text AS "created_at!",confirmed_at::text,opened_at::text,delete_after::text,deleted_at::text,attempts
           FROM shop_moves WHERE tenant=$1 AND direction=$2 ORDER BY shop_moves.created_at DESC,id LIMIT 20"#,
        tenant,
        direction
    )
    .fetch_all(conn)
    .await?)
}

/// The latest moves of every shop, for the operator.
pub async fn all(conn: &mut PgConnection) -> Result<Vec<Move>> {
    Ok(sqlx::query_as!(
        Move,
        r#"SELECT tenant,id,direction,state,target_key,digest,size,fence,status_before,owner_account,retention_days,report,error,created_by,
           created_at::text AS "created_at!",confirmed_at::text,opened_at::text,delete_after::text,deleted_at::text,attempts
           FROM shop_moves ORDER BY shop_moves.created_at DESC,id LIMIT 100"#
    )
    .fetch_all(conn)
    .await?)
}

/// Takes the next move a worker has to go on with, for `seconds`. A confirmed move is due when its copy has been kept long enough.
pub async fn claim(conn: &mut PgConnection, lease: Uuid, seconds: f64) -> Result<Option<Move>> {
    Ok(sqlx::query_as!(
        Move,
        r#"WITH due AS MATERIALIZED (SELECT tenant,id,direction FROM shop_moves WHERE state IN ('freezing','packing','checking','confirmed','deleting')
             AND available_at<=now() AND (state<>'confirmed' OR delete_after<=now()) AND (lease_until IS NULL OR lease_until<now())
             ORDER BY available_at,tenant,id LIMIT 1 FOR UPDATE SKIP LOCKED)
           UPDATE shop_moves m SET lease=$1,lease_until=clock_timestamp()+make_interval(secs=>$2),updated_at=now() FROM due
           WHERE m.tenant=due.tenant AND m.id=due.id AND m.direction=due.direction
           RETURNING m.tenant,m.id,m.direction,m.state,m.target_key,m.digest,m.size,m.fence,m.status_before,m.owner_account,m.retention_days,m.report,m.error,m.created_by,
           m.created_at::text AS "created_at!",m.confirmed_at::text,m.opened_at::text,m.delete_after::text,m.deleted_at::text,m.attempts"#,
        lease,
        seconds
    )
    .fetch_optional(conn)
    .await?)
}

/// Whether the worker still holds the move, and holds it for another `seconds`.
pub async fn hold(conn: &mut PgConnection, m: &Move, lease: Uuid, seconds: f64) -> Result<bool> {
    Ok(sqlx::query!(
        "UPDATE shop_moves SET lease_until=clock_timestamp()+make_interval(secs=>$5) WHERE tenant=$1 AND id=$2 AND direction=$3 AND lease=$4",
        m.tenant,
        m.id,
        m.direction,
        lease,
        seconds
    )
    .execute(conn)
    .await?
    .rows_affected()
        == 1)
}

/// Gives a move back to be picked up again after `seconds`; `error` counts as a failed attempt.
pub async fn later(
    conn: &mut PgConnection,
    m: &Move,
    lease: Uuid,
    seconds: f64,
    error: Option<&str>,
) -> Result<()> {
    sqlx::query!(
        "UPDATE shop_moves SET lease=NULL,lease_until=NULL,available_at=now()+make_interval(secs=>$5),error=$6,attempts=attempts+($6::text IS NOT NULL)::int,updated_at=now() WHERE tenant=$1 AND id=$2 AND direction=$3 AND lease=$4",
        m.tenant,
        m.id,
        m.direction,
        lease,
        seconds,
        error
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Puts a move into its next state and frees it. `false` when it is no longer in the state the caller read.
pub async fn advance(
    conn: &mut PgConnection,
    m: &Move,
    state: &str,
    error: Option<&str>,
) -> Result<bool> {
    Ok(sqlx::query!(
        "UPDATE shop_moves SET state=$5,error=$6,lease=NULL,lease_until=NULL,available_at=now(),attempts=0,updated_at=now() WHERE tenant=$1 AND id=$2 AND direction=$3 AND state=$4",
        m.tenant,
        m.id,
        m.direction,
        m.state,
        state,
        error
    )
    .execute(conn)
    .await?
    .rows_affected()
        == 1)
}

/// The number of the transaction every earlier writer has to be finished for.
pub async fn set_fence(conn: &mut PgConnection, m: &Move) -> Result<()> {
    sqlx::query!(
        "UPDATE shop_moves SET fence=pg_current_xact_id()::text::bigint,updated_at=now() WHERE tenant=$1 AND id=$2 AND direction=$3",
        m.tenant,
        m.id,
        m.direction
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Whether every transaction that began before `fence` has ended.
pub async fn fence_passed(conn: &mut PgConnection, fence: i64) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT pg_snapshot_xmin(pg_current_snapshot())::text::bigint>=$1 AS "passed!""#,
        fence
    )
    .fetch_one(conn)
    .await?)
}

/// The finished archive: its digest, its size and what it holds.
pub async fn packed(
    conn: &mut PgConnection,
    m: &Move,
    digest: &str,
    size: i64,
    report: &Value,
) -> Result<()> {
    sqlx::query!(
        "UPDATE shop_moves SET digest=$4,size=$5,report=report||$6,updated_at=now() WHERE tenant=$1 AND id=$2 AND direction=$3",
        m.tenant,
        m.id,
        m.direction,
        digest,
        size,
        report
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Adds to what the record reports.
pub async fn report(conn: &mut PgConnection, m: &Move, add: &Value) -> Result<()> {
    sqlx::query!(
        "UPDATE shop_moves SET report=report||$4,updated_at=now() WHERE tenant=$1 AND id=$2 AND direction=$3",
        m.tenant,
        m.id,
        m.direction,
        add
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// What an arrived shop brought along, and the status it gets back when it opens.
pub async fn arrived(
    conn: &mut PgConnection,
    m: &Move,
    status: &str,
    report: &Value,
) -> Result<()> {
    sqlx::query!(
        "UPDATE shop_moves SET status_before=$4,report=$5,updated_at=now() WHERE tenant=$1 AND id=$2 AND direction=$3",
        m.tenant,
        m.id,
        m.direction,
        status,
        report
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Notes the moment the target took over and the day the locked copy ends.
pub async fn confirmed(conn: &mut PgConnection, m: &Move) -> Result<()> {
    sqlx::query!(
        "UPDATE shop_moves SET confirmed_at=now(),delete_after=now()+make_interval(days=>retention_days) WHERE tenant=$1 AND id=$2 AND direction=$3",
        m.tenant,
        m.id,
        m.direction
    )
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn opened(conn: &mut PgConnection, m: &Move) -> Result<()> {
    sqlx::query!(
        "UPDATE shop_moves SET opened_at=now() WHERE tenant=$1 AND id=$2 AND direction=$3",
        m.tenant,
        m.id,
        m.direction
    )
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn deleted(conn: &mut PgConnection, m: &Move) -> Result<()> {
    sqlx::query!(
        "UPDATE shop_moves SET deleted_at=now() WHERE tenant=$1 AND id=$2 AND direction=$3",
        m.tenant,
        m.id,
        m.direction
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// The generated pages a shop brought along, until they are built again here.
pub async fn keep_pages(conn: &mut PgConnection, m: &Move, pages: &Value) -> Result<()> {
    sqlx::query!(
        "UPDATE shop_moves SET pages=$4 WHERE tenant=$1 AND id=$2 AND direction=$3",
        m.tenant,
        m.id,
        m.direction,
        pages
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// The pages of the move that brought this shop here.
pub async fn pages(conn: &mut PgConnection, tenant: &str) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT pages AS "pages!" FROM shop_moves WHERE tenant=$1 AND direction='in' AND state='open' AND pages IS NOT NULL ORDER BY opened_at DESC LIMIT 1"#,
        tenant
    )
    .fetch_optional(conn)
    .await?)
}

/// Forgets an arrival that did not happen, with its pieces.
pub async fn forget_arrival(conn: &mut PgConnection, tenant: &str, id: &str) -> Result<()> {
    sqlx::query!(
        "DELETE FROM shop_moves WHERE tenant=$1 AND id=$2 AND direction='in' AND state IN ('receiving','refused')",
        tenant,
        id
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Stores one piece of an archive; the same piece again replaces it.
pub async fn put_part(conn: &mut PgConnection, m: &Move, seq: i32, content: &[u8]) -> Result<()> {
    sqlx::query!(
        "INSERT INTO shop_move_parts(tenant,move_id,direction,seq,content) VALUES($1,$2,$3,$4,$5) ON CONFLICT(tenant,move_id,direction,seq) DO UPDATE SET content=EXCLUDED.content",
        m.tenant,
        m.id,
        m.direction,
        seq,
        content
    )
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn part(
    conn: &mut PgConnection,
    tenant: &str,
    id: &str,
    direction: &str,
    seq: i32,
) -> Result<Option<Vec<u8>>> {
    Ok(sqlx::query_scalar!(
        "SELECT content FROM shop_move_parts WHERE tenant=$1 AND move_id=$2 AND direction=$3 AND seq=$4",
        tenant,
        id,
        direction,
        seq
    )
    .fetch_optional(conn)
    .await?)
}

/// How many pieces are here without a gap from the first, and their size.
pub async fn received(conn: &mut PgConnection, m: &Move) -> Result<(i64, i64)> {
    let row = sqlx::query!(
        r#"SELECT count(*) AS "parts!",coalesce(sum(size),0)::bigint AS "size!" FROM (SELECT seq,octet_length(content) AS size,row_number() OVER (ORDER BY seq)-1 AS place FROM shop_move_parts WHERE tenant=$1 AND move_id=$2 AND direction=$3) p WHERE p.seq=p.place"#,
        m.tenant,
        m.id,
        m.direction
    )
    .fetch_one(conn)
    .await?;
    Ok((row.parts, row.size))
}

pub async fn drop_parts(conn: &mut PgConnection, m: &Move) -> Result<()> {
    sqlx::query!(
        "DELETE FROM shop_move_parts WHERE tenant=$1 AND move_id=$2 AND direction=$3",
        m.tenant,
        m.id,
        m.direction
    )
    .execute(conn)
    .await?;
    Ok(())
}
