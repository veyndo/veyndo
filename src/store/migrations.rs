//! The migration ledger and runner statements: trusted context, the session lock, ledger reads and writes, applying a migration script or one separately committed step, what the setup waits for and behind whom, and the demo-seed marker. Static statements are checked at compile time. A statement that can wait for a lock answers with the database's own error, because the runner tries only a lost lock again.
use sqlx::{PgConnection, PgPool};
use std::time::Duration;
use veyndo_core::Result;

type Raw<T> = std::result::Result<T, sqlx::Error>;

/// Marks the setup session as the trusted migration context.
pub(crate) async fn enter_trusted(pool: &PgPool) -> Raw<()> {
    sqlx::query_scalar!("SELECT set_config('rac.system','on',false)")
        .fetch_one(pool)
        .await?;
    Ok(())
}

/// The session-wide migration lock; the one-connection setup pool keeps it through setup and seed.
pub(crate) async fn lock(pool: &PgPool) -> Raw<()> {
    sqlx::query!("SELECT pg_advisory_lock(7193511)")
        .execute(pool)
        .await?;
    Ok(())
}

pub(crate) async fn ensure_ledger(pool: &PgPool) -> Raw<()> {
    sqlx::query!("CREATE TABLE IF NOT EXISTS public.commerce_migrations(version text PRIMARY KEY,checksum text NOT NULL,applied_at timestamptz NOT NULL DEFAULT now())")
        .execute(pool)
        .await?;
    Ok(())
}

/// The checksum recorded for an applied migration, if it is applied.
pub(crate) async fn applied_checksum<'e>(
    db: impl sqlx::PgExecutor<'e>,
    version: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT checksum FROM public.commerce_migrations WHERE version=$1",
        version
    )
    .fetch_optional(db)
    .await?)
}

/// Runs one migration script in the public schema of the open transaction.
pub(crate) async fn run_script(conn: &mut PgConnection, source: &'static str) -> Raw<()> {
    sqlx::query!("SET LOCAL search_path=public")
        .execute(&mut *conn)
        .await?;
    // A migration script is many statements, applied as written: no single query to check.
    sqlx::raw_sql(source).execute(conn).await?;
    Ok(())
}

/// Runs one separately committed step of a no-transaction migration in the public schema; the step's
/// own statements decide its transactions (a batched backfill commits between batches).
pub(crate) async fn run_step(conn: &mut PgConnection, source: &'static str) -> Raw<()> {
    sqlx::query!("SET search_path=public")
        .execute(&mut *conn)
        .await?;
    // A migration step is one or more statements, applied as written: no single query to check.
    let result = sqlx::raw_sql(source).execute(&mut *conn).await;
    let reset = sqlx::query!("RESET search_path").execute(&mut *conn).await;
    result.and(reset)?;
    Ok(())
}

/// How long one statement of this session waits for a lock from now on, and the process id of the session.
pub(crate) async fn limit_waits(pool: &PgPool, wait: Duration) -> Raw<i32> {
    sqlx::query_scalar!(
        r#"SELECT pg_backend_pid() AS "session!" FROM set_config('lock_timeout',$1,false)"#,
        format!("{}ms", wait.as_millis())
    )
    .fetch_one(pool)
    .await
}

/// Lets the server look every second, during a statement, whether the client of this session is still there.
pub(crate) async fn notice_a_lost_client(pool: &PgPool) -> Raw<()> {
    sqlx::query_scalar!("SELECT set_config('client_connection_check_interval','1s',false)")
        .fetch_one(pool)
        .await?;
    Ok(())
}

/// What a session does at this moment: when its transaction began, and whether it waits for a lock.
pub(crate) struct Moment {
    pub transaction: Option<String>,
    pub waits: bool,
}

pub(crate) async fn moment(conn: &mut PgConnection, session: i32) -> Raw<Option<Moment>> {
    sqlx::query_as!(
        Moment,
        r#"SELECT a.xact_start::text AS "transaction?",coalesce(a.wait_event_type='Lock',false) AS "waits!" FROM pg_catalog.pg_stat_activity a WHERE a.pid=$1"#,
        session
    )
    .fetch_optional(conn)
    .await
}

/// The lock a session waits for. A row lock names its table while the session holds the place for that row, a wait for older transactions the table whose index is being built.
pub(crate) struct Obstacle {
    pub kind: String,
    pub mode: String,
    pub table: Option<String>,
}

pub(crate) async fn obstacle(conn: &mut PgConnection, session: i32) -> Raw<Option<Obstacle>> {
    sqlx::query_as!(
        Obstacle,
        r#"SELECT l.locktype AS "kind!",l.mode AS "mode!",(SELECT c.relname::text FROM pg_catalog.pg_class c WHERE c.oid=coalesce(l.relation,
            (SELECT t.relation FROM pg_catalog.pg_locks t WHERE t.pid=l.pid AND t.locktype='tuple' AND t.granted LIMIT 1),
            (SELECT p.relid FROM pg_catalog.pg_stat_progress_create_index p WHERE p.pid=l.pid))) AS "table?"
           FROM pg_catalog.pg_locks l WHERE l.pid=$1 AND NOT l.granted LIMIT 1"#,
        session
    )
    .fetch_optional(conn)
    .await
}

/// A session in front of another one, the longest open transaction first. Process id 0 is a prepared transaction. What this login may not see is empty.
pub(crate) struct Holder {
    pub session: i32,
    pub state: Option<String>,
    pub age: Option<f64>,
    /// It waits for the asking session in turn.
    pub waits_for_us: bool,
}

pub(crate) async fn holders(conn: &mut PgConnection, session: i32) -> Raw<Vec<Holder>> {
    sqlx::query_as!(
        Holder,
        r#"SELECT b.pid AS "session!",a.state AS "state?",extract(epoch FROM clock_timestamp()-a.xact_start)::float8 AS "age?",
            coalesce($1=ANY(pg_blocking_pids(b.pid)),false) AS "waits_for_us!"
           FROM (SELECT DISTINCT unnest(pg_blocking_pids($1)) AS pid) b LEFT JOIN pg_catalog.pg_stat_activity a ON a.pid=b.pid
           ORDER BY a.xact_start NULLS LAST,b.pid"#,
        session
    )
    .fetch_all(conn)
    .await
}

/// Ends the statement a session of this login is in; the session itself stays.
pub(crate) async fn stop_statement(conn: &mut PgConnection, session: i32) -> Raw<()> {
    sqlx::query_scalar!("SELECT pg_cancel_backend($1)", session)
        .fetch_one(conn)
        .await?;
    Ok(())
}

/// Which of these indexes exist without being complete: an interrupted concurrent build leaves one that no query uses, and `IF NOT EXISTS` would keep it.
pub(crate) async fn unfinished_indexes(pool: &PgPool, names: &[String]) -> Raw<Vec<String>> {
    sqlx::query_scalar!(
        r#"SELECT c.relname::text AS "name!" FROM pg_catalog.pg_index i JOIN pg_catalog.pg_class c ON c.oid=i.indexrelid
           WHERE c.relnamespace='public'::regnamespace AND NOT i.indisvalid AND c.relname::text=ANY($1) ORDER BY 1"#,
        names
    )
    .fetch_all(pool)
    .await
}

/// Removes the unfinished ones among these indexes without locking their tables, so that they are built again.
pub(crate) async fn clear_unfinished_indexes(pool: &PgPool, names: &[String]) -> Raw<()> {
    for name in unfinished_indexes(pool, names).await? {
        // DROP INDEX takes no parameter. The name comes from the catalogue and matched a name in a shipped file.
        let statement = format!(
            "DROP INDEX CONCURRENTLY IF EXISTS public.\"{}\"",
            name.replace('"', "\"\"")
        );
        sqlx::raw_sql(sqlx::AssertSqlSafe(statement))
            .execute(pool)
            .await?;
    }
    Ok(())
}

/// Runs a bounded built-in demo metadata script.
pub(crate) async fn run_fixture<'e>(
    db: impl sqlx::PgExecutor<'e>,
    source: &'static str,
) -> Result<()> {
    // A fixture script is many statements, applied as written: no single query to check.
    sqlx::raw_sql(source).execute(db).await?;
    Ok(())
}

pub(crate) async fn record(conn: &mut PgConnection, version: &str, checksum: &str) -> Raw<()> {
    sqlx::query!(
        "INSERT INTO public.commerce_migrations(version,checksum) VALUES($1,$2)",
        version,
        checksum
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Whether the built-in demo seed already ran.
pub(crate) async fn demo_seeded<'e>(db: impl sqlx::PgExecutor<'e>) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM public.commerce_migrations WHERE version='demo-v1') AS "seeded!""#
    )
    .fetch_one(db)
    .await?)
}

pub(crate) async fn record_demo_seed(pool: &PgPool) -> Result<()> {
    sqlx::query!("INSERT INTO public.commerce_migrations(version,checksum) VALUES('demo-v1','bounded-built-in-fixtures')")
        .execute(pool)
        .await?;
    Ok(())
}
