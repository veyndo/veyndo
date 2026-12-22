//! Reads of the staging registry (`shop_environments`): the live parent of a stage and a stage's baseline.
use crate::{Error, Result, StatusCode};

/// The live shop a staging environment belongs to; `None` for a live shop.
pub async fn live_parent(conn: &mut sqlx::PgConnection, t: &str) -> Result<Option<String>> {
    live_parent_exec(conn, t).await
}

/// Executor-generic variant of [`live_parent`].
pub async fn live_parent_exec<'e>(
    conn: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    t: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT live_tenant FROM shop_environments WHERE tenant=$1",
        t
    )
    .fetch_optional(conn)
    .await?)
}
/// The baseline of a shared stage that belongs to a live shop; personal previews and foreign stages are unavailable.
pub async fn owned_stage<'e>(
    db: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    live: &str,
    stage: &str,
) -> Result<serde_json::Value> {
    sqlx::query_scalar!("SELECT baseline FROM shop_environments WHERE tenant=$1 AND live_tenant=$2 AND preview_owner IS NULL", stage, live)
        .fetch_optional(db)
        .await?
        .ok_or(Error(
            StatusCode::NOT_FOUND,
            "Environment unavailable".into(),
        ))
}
/// The live shop a staging environment belongs to, read on the pooled connection; `None` for a live shop.
pub async fn parent(a: &crate::State, t: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT live_tenant FROM shop_environments WHERE tenant=$1",
        t
    )
    .fetch_optional(&a.db)
    .await?)
}

/// The private sandboxes of a live shop. They are shops of their own, so only a privileged transaction sees them.
pub async fn sandboxes(e: impl sqlx::PgExecutor<'_>, live: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT tenant FROM shop_environments WHERE live_tenant=$1 ORDER BY tenant",
        live
    )
    .fetch_all(e)
    .await?)
}

/// Resolved environment & tenant status for access control snapshots.
pub struct AccessScopeRow {
    pub parent: Option<String>,
    pub status: Option<String>,
    pub exists: bool,
}

pub async fn resolve_access<'e>(
    db: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    tenant: &str,
) -> Result<AccessScopeRow> {
    Ok(sqlx::query_as!(
        AccessScopeRow,
        r#"SELECT e.live_tenant AS "parent?", t.status AS "status?", EXISTS(SELECT 1 FROM tenants WHERE id=$1) AS "exists!"
           FROM (SELECT $1::text AS tenant) s
           LEFT JOIN shop_environments e ON e.tenant=s.tenant
           LEFT JOIN tenants t ON t.id=coalesce(e.live_tenant,s.tenant)"#,
        tenant
    )
    .fetch_one(db)
    .await?)
}

/// Resolved live tenant status, optional parent link, and personal preview ownership.
pub struct PreviewAccessRow {
    pub parent: Option<String>,
    pub status: String,
    pub preview_owner: Option<String>,
    pub preview_valid: Option<bool>,
}

pub async fn resolve_preview_access<'e>(
    db: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    tenant: &str,
) -> Result<Option<PreviewAccessRow>> {
    Ok(sqlx::query_as!(
        PreviewAccessRow,
        r#"SELECT e.live_tenant AS "parent?", t.status AS "status!", e.preview_owner, e.preview_until>statement_timestamp() AS preview_valid
           FROM (SELECT $1::text AS tenant) s
           LEFT JOIN shop_environments e ON e.tenant=s.tenant
           JOIN tenants t ON t.id=coalesce(e.live_tenant,s.tenant)"#,
        tenant
    )
    .fetch_optional(db)
    .await?)
}

/// Environment-local preview ownership without reading the parent `tenants` row under forced RLS.
pub struct PreviewScopeRow {
    pub live_tenant: String,
    pub preview_owner: Option<String>,
    pub preview_valid: Option<bool>,
}

/// Reads a private or personal preview environment row owned by `tenant`.
pub async fn preview_scope(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
) -> Result<Option<PreviewScopeRow>> {
    Ok(sqlx::query_as!(
        PreviewScopeRow,
        r#"SELECT live_tenant, preview_owner, preview_until>statement_timestamp() AS preview_valid
           FROM shop_environments
           WHERE tenant=$1"#,
        tenant
    )
    .fetch_optional(conn)
    .await?)
}

/// Non-preview private environments of a live shop, newest first.
pub struct PrivateEnvironment {
    pub tenant: String,
    pub name: String,
    pub created_at: String,
}

pub async fn private_environments<'e>(
    db: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    live: &str,
) -> Result<Vec<PrivateEnvironment>> {
    Ok(sqlx::query_as!(
        PrivateEnvironment,
        r#"SELECT tenant,name,created_at::text AS "created_at!" FROM shop_environments WHERE live_tenant=$1 AND preview_owner IS NULL ORDER BY created_at DESC"#,
        live
    )
    .fetch_all(db)
    .await?)
}

/// The environment's baseline locked `FOR UPDATE`.
pub async fn baseline_locked(
    conn: &mut sqlx::PgConnection,
    id: &str,
    live: &str,
) -> Result<serde_json::Value> {
    Ok(sqlx::query_scalar!(
        "SELECT baseline FROM shop_environments WHERE tenant=$1 AND live_tenant=$2 FOR UPDATE",
        id,
        live
    )
    .fetch_one(conn)
    .await?)
}

/// Count of staging/preview environments owned by `live`.
pub async fn count_for_live(conn: &mut sqlx::PgConnection, live: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM shop_environments WHERE live_tenant=$1"#,
        live
    )
    .fetch_one(conn)
    .await?)
}

/// Name of a private (non-preview) environment.
pub async fn private_name<'e>(
    db: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    tenant: &str,
) -> Result<String> {
    Ok(sqlx::query_scalar!(
        "SELECT name FROM shop_environments WHERE tenant=$1 AND preview_owner IS NULL",
        tenant
    )
    .fetch_one(db)
    .await?)
}

/// Live shop plus all its sibling environment tenant IDs for cascading agent control stops.
pub async fn scope_siblings<'e>(
    db: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    tenant: &str,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT id AS "id!" FROM (
               SELECT $1::text AS id
               UNION ALL
               SELECT live_tenant AS id FROM shop_environments WHERE tenant=$1
               UNION ALL
               SELECT tenant AS id FROM shop_environments WHERE live_tenant=coalesce((SELECT live_tenant FROM shop_environments WHERE tenant=$1),$1)
           ) s"#,
        tenant
    )
    .fetch_all(db)
    .await?)
}
