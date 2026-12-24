//! The runtime's SQL: the database scope functions (key, ticket, configure, activate, rotate, status) and the replica lag probes. Pools and signing stay in their modules. `economic_time` is the clock a shop does business by.
use sqlx::{PgConnection, PgPool, Postgres};

pub mod economic_time;

/// The tenant login role of the current scope key.
pub async fn scope_login<'e>(
    db: impl sqlx::Executor<'e, Database = Postgres>,
) -> Result<String, sqlx::Error> {
    sqlx::query_scalar!(r#"SELECT tenant_login::text AS "login!" FROM public.veyndo_scope_key()"#)
        .fetch_one(db)
        .await
}

/// Binds the signed scope ticket to the open transaction; a bound parameter keeps it out of `pg_stat_activity`.
pub async fn bind_ticket(conn: &mut PgConnection, ticket: String) -> Result<(), sqlx::Error> {
    sqlx::query_scalar!("SELECT set_config('veyndo.scope_ticket',$1,true)", ticket)
        .fetch_one(conn)
        .await?;
    Ok(())
}

/// Binds the ticket on a replica transaction and reports whether that server accepts the scope
/// for `tenant` (or the scope is not enforced there); a lagging key makes it answer false.
pub async fn bind_replica_ticket(
    conn: &mut PgConnection,
    ticket: String,
    tenant: &str,
) -> Result<bool, sqlx::Error> {
    // CASE fixes the order: the ticket is set before the guard reads it.
    sqlx::query_scalar!(
        r#"SELECT coalesce((g->>'system')::boolean OR g->>'tenant'=$2,false) AS "accepted!" FROM (SELECT CASE WHEN set_config('veyndo.scope_ticket',$1,true) IS NOT NULL THEN public.veyndo_scope_guard() END AS g) s"#,
        ticket,
        tenant
    )
    .fetch_one(conn)
    .await
}

/// The login of a pool's connections (the replica must use the tenant login).
pub async fn session_login(pool: &PgPool) -> Result<String, sqlx::Error> {
    sqlx::query_scalar!(r#"SELECT session_user::text AS "login!""#)
        .fetch_one(pool)
        .await
}

/// The primary's current WAL write position.
pub async fn wal_position(pool: &PgPool) -> Result<String, sqlx::Error> {
    sqlx::query_scalar!(r#"SELECT pg_current_wal_lsn()::text AS "lsn!""#)
        .fetch_one(pool)
        .await
}

/// Whether a server replays WAL, and the position it has replayed.
pub async fn replay_position(pool: &PgPool) -> Result<(bool, Option<String>), sqlx::Error> {
    let row = sqlx::query!(
        r#"SELECT pg_is_in_recovery() AS "recovery!", pg_last_wal_replay_lsn()::text AS replayed"#
    )
    .fetch_one(pool)
    .await?;
    Ok((row.recovery, row.replayed))
}

pub async fn configure_scope(pool: &PgPool, system: &str, tenant: &str) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "SELECT public.veyndo_configure_scope($1::name,$2::name)",
        system,
        tenant
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn activate_scope(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query!("SELECT public.veyndo_activate_scope()")
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn rotate_scope_key(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query_scalar!("SELECT public.veyndo_rotate_scope_key()")
        .fetch_one(pool)
        .await?;
    Ok(())
}

pub async fn scope_status(pool: &PgPool) -> Result<serde_json::Value, sqlx::Error> {
    sqlx::query_scalar!(r#"SELECT public.veyndo_scope_status() AS "status!""#)
        .fetch_one(pool)
        .await
}
