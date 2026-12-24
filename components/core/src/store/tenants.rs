//! Reads and locks of the shop registry every component shares: existence, name, lifecycle status, the lifecycle lock and the agent stop switch of the live shop.
use crate::Result;
use sqlx::{Executor, Postgres};

/// Locks the shop row; every membership, key and lifecycle change of the shop serializes on it. A missing shop is an error.
///
/// Shop row locks are `FOR NO KEY UPDATE`: they exclude each other, but not the reference check of a row another
/// transaction inserts for this shop, which would otherwise wait here while holding its own locks. A transaction
/// that also needs an app package locks the shop row first, then the package fence, then records.
pub async fn lock<'e>(db: impl Executor<'e, Database = Postgres>, tenant: &str) -> Result<()> {
    sqlx::query!(
        "SELECT id FROM tenants WHERE id=$1 FOR NO KEY UPDATE",
        tenant
    )
    .fetch_one(db)
    .await?;
    Ok(())
}

/// Locks the shop row when the shop exists.
pub async fn lock_if_exists<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM tenants WHERE id=$1 FOR NO KEY UPDATE",
        tenant
    )
    .fetch_optional(db)
    .await?)
}

/// Keeps the shop row for writers that reach it by a foreign key only after they locked other rows. Taken first, it
/// makes them wait for a transaction that holds [`lock`] instead of waiting for each other.
pub async fn keep<'e>(db: impl Executor<'e, Database = Postgres>, tenant: &str) -> Result<()> {
    sqlx::query!("SELECT id FROM tenants WHERE id=$1 FOR KEY SHARE", tenant)
        .fetch_optional(db)
        .await?;
    Ok(())
}

/// Whether a shop with this ID exists.
pub async fn exists<'e>(db: impl Executor<'e, Database = Postgres>, tenant: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM tenants WHERE id=$1) AS "exists!""#,
        tenant
    )
    .fetch_one(db)
    .await?)
}

/// The display name of a shop.
pub async fn name<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar!("SELECT name FROM tenants WHERE id=$1", tenant)
            .fetch_optional(db)
            .await?,
    )
}

/// The lifecycle status of a shop (`active`, `paused`, `archived`; while it moves `leaving`, `moving`, `moved`, `arriving`).
pub async fn status<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar!("SELECT status FROM tenants WHERE id=$1", tenant)
            .fetch_optional(db)
            .await?,
    )
}

/// Whether an administrator stopped the agents of the live shop behind this shop or sandbox; holds the switch until the transaction ends.
pub async fn agents_stopped_locked<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
) -> Result<bool> {
    Ok(sqlx::query_scalar!("SELECT agents_stopped FROM tenants WHERE id=coalesce((SELECT live_tenant FROM shop_environments WHERE tenant=$1),$1) FOR NO KEY UPDATE", tenant).fetch_one(db).await?)
}

/// Whether an administrator stopped the agents of the live shop behind this shop or sandbox.
pub async fn agents_stopped<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
) -> Result<bool> {
    Ok(sqlx::query_scalar!("SELECT agents_stopped FROM tenants WHERE id=coalesce((SELECT live_tenant FROM shop_environments WHERE tenant=$1),$1)", tenant).fetch_one(db).await?)
}

/// Every shop's ID and name, by name (the instance administrator's workspace list).
pub async fn all<'e>(db: impl Executor<'e, Database = Postgres>) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query!("SELECT id,name FROM tenants ORDER BY name")
        .fetch_all(db)
        .await?
        .into_iter()
        .map(|row| (row.id, row.name))
        .collect())
}

/// Whether work of a shop may be started. A shop on its way to another installation starts none.
pub async fn takes_work<'e>(db: impl Executor<'e, Database = Postgres>, id: &str) -> Result<bool> {
    Ok(
        sqlx::query_scalar!(r#"SELECT public.veyndo_shop_open($1) AS "open!""#, id)
            .fetch_one(db)
            .await?,
    )
}

/// Active live shop IDs (excluding sandboxes/previews).
pub async fn active_live_ids<'e>(
    db: impl Executor<'e, Database = Postgres>,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT t.id AS "id!" FROM tenants t WHERE t.status='active' AND NOT EXISTS(SELECT 1 FROM shop_environments e WHERE e.tenant=t.id) ORDER BY t.id"#
    )
    .fetch_all(db)
    .await?)
}

/// All active tenant IDs (live shops and active environments).
pub async fn active_all_ids<'e>(db: impl Executor<'e, Database = Postgres>) -> Result<Vec<String>> {
    Ok(
        sqlx::query_scalar!(r#"SELECT id AS "id!" FROM tenants WHERE status='active' ORDER BY id"#)
            .fetch_all(db)
            .await?,
    )
}

/// Active shop IDs plus all sandboxes/previews belonging to active live shops.
pub async fn active_scope_ids<'e>(
    db: impl Executor<'e, Database = Postgres>,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT t.id AS "id!" FROM tenants t WHERE t.status='active' AND NOT EXISTS(SELECT 1 FROM shop_environments e WHERE e.tenant=t.id)
           UNION ALL
           SELECT e.tenant AS "id!" FROM shop_environments e JOIN tenants t ON t.id=e.live_tenant WHERE t.status='active'"#
    )
    .fetch_all(db)
    .await?)
}

/// Active `(scope_tenant, live_owner)` pairs for jobs keyed on live-shop configuration/generations.
pub async fn active_scope_owners<'e>(
    db: impl Executor<'e, Database = Postgres>,
) -> Result<(Vec<String>, Vec<String>)> {
    let rows = sqlx::query!(
        r#"SELECT t.id AS "scope!", t.id AS "owner!" FROM tenants t WHERE t.status='active' AND NOT EXISTS(SELECT 1 FROM shop_environments e WHERE e.tenant=t.id)
           UNION ALL
           SELECT e.tenant AS "scope!", e.live_tenant AS "owner!" FROM shop_environments e JOIN tenants t ON t.id=e.live_tenant WHERE t.status='active'"#
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.scope, r.owner)).unzip())
}

/// Whether `tenant` is an active live shop (not a sandbox/preview).
pub async fn is_active_live<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM tenants t WHERE t.id=$1 AND t.status='active' AND NOT EXISTS(SELECT 1 FROM shop_environments e WHERE e.tenant=t.id)) AS "ok!""#,
        tenant
    )
    .fetch_one(db)
    .await?)
}

/// Lifecycle status of the live shop owning `tenant` (resolves sandboxes to `live_tenant`).
pub async fn status_for_scope<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT t.status FROM tenants t WHERE t.id=coalesce((SELECT live_tenant FROM shop_environments WHERE tenant=$1),$1)"#,
        tenant
    )
    .fetch_optional(db)
    .await?)
}

/// A live shop's lifecycle status and revision under an update lock (excluding sandboxes).
pub struct LiveStatus {
    pub status: String,
    pub status_revision: i64,
}

pub async fn live_status_locked<'e>(
    db: impl Executor<'e, Database = Postgres>,
    id: &str,
) -> Result<Option<LiveStatus>> {
    Ok(sqlx::query_as!(
        LiveStatus,
        "SELECT status,status_revision FROM tenants t WHERE id=$1 AND NOT EXISTS(SELECT 1 FROM shop_environments e WHERE e.tenant=t.id) FOR NO KEY UPDATE",
        id
    )
    .fetch_optional(db)
    .await?)
}

/// Updates a tenant lifecycle status and advances its status revision.
pub async fn set_status<'e>(
    db: impl Executor<'e, Database = Postgres>,
    id: &str,
    status: &str,
) -> Result<()> {
    sqlx::query!(
        "UPDATE tenants SET status=$2,status_revision=status_revision+1,status_updated_at=now() WHERE id=$1",
        id,
        status
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Platform-wide live shop totals: `(live_shop_count, sandbox_tenant_ids, now_timestamp_text)`.
pub struct LiveTotals {
    pub shops: i64,
    pub sandboxes: Vec<String>,
    pub generated: String,
}

pub async fn live_totals<'e>(db: impl Executor<'e, Database = Postgres>) -> Result<LiveTotals> {
    Ok(sqlx::query_as!(
        LiveTotals,
        r#"SELECT (SELECT count(*) FROM tenants t WHERE NOT EXISTS(SELECT 1 FROM shop_environments e WHERE e.tenant=t.id)) AS "shops!",
                  array(SELECT tenant FROM shop_environments) AS "sandboxes!",
                  now()::text AS "generated!""#
    )
    .fetch_one(db)
    .await?)
}

/// All sandbox/preview tenant identifiers.
pub async fn sandbox_ids<'e>(db: impl Executor<'e, Database = Postgres>) -> Result<Vec<String>> {
    Ok(
        sqlx::query_scalar!(r#"SELECT tenant AS "tenant!" FROM shop_environments"#)
            .fetch_all(db)
            .await?,
    )
}

/// Metadata row for cursor-paginated operator shop listing.
pub struct LiveShopMeta {
    pub id: String,
    pub name: String,
    pub status: String,
    pub status_revision: i64,
    pub created: String,
}

pub async fn live_page<'e>(
    db: impl Executor<'e, Database = Postgres>,
    after: &str,
    search: &str,
    limit: i64,
) -> Result<Vec<LiveShopMeta>> {
    Ok(sqlx::query_as!(
        LiveShopMeta,
        r#"SELECT t.id,t.name,t.status,t.status_revision,t.created_at::text AS "created!"
           FROM tenants t
           WHERE t.id>$1
             AND (strpos(lower(t.name),lower($2))>0 OR strpos(t.id,lower($2))>0)
             AND NOT EXISTS(SELECT 1 FROM shop_environments e WHERE e.tenant=t.id)
           ORDER BY t.id
           LIMIT $3"#,
        after,
        search,
        limit
    )
    .fetch_all(db)
    .await?)
}

/// All non-sandboxed tenant IDs (or resolved live owner IDs) in deterministic order.
pub async fn live_tenant_ids<'e>(
    db: impl Executor<'e, Database = Postgres>,
) -> Result<Vec<String>> {
    Ok(
        sqlx::query_scalar!(r#"SELECT id AS "id!" FROM tenants ORDER BY id"#)
            .fetch_all(db)
            .await?,
    )
}

/// Whether agents are enabled for the live shop behind `tenant` (resolving staging environments).
pub async fn agents_active_for_scope<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM tenants WHERE id=coalesce((SELECT live_tenant FROM shop_environments WHERE tenant=$1),$1) AND NOT agents_stopped) AS "ok!""#,
        tenant
    )
    .fetch_one(db)
    .await?)
}

/// Name and status metadata for a list of tenant IDs.
pub struct TenantMeta {
    pub id: String,
    pub name: String,
    pub status: String,
}

pub async fn meta_for_ids<'e>(
    db: impl Executor<'e, Database = Postgres>,
    ids: &[String],
) -> Result<Vec<TenantMeta>> {
    Ok(sqlx::query_as!(
        TenantMeta,
        "SELECT id,name,status FROM tenants WHERE id=ANY($1) ORDER BY name,id",
        ids
    )
    .fetch_all(db)
    .await?)
}

/// Live shop summary row (excluding sandboxes).
pub struct LiveShopRow {
    pub id: String,
    pub name: String,
    pub status: String,
}

/// Up to `limit` live shops (sandboxes excluded) ordered by ID.
pub async fn live_list<'e>(
    db: impl Executor<'e, Database = Postgres>,
    limit: i64,
) -> Result<Vec<LiveShopRow>> {
    Ok(sqlx::query_as!(
        LiveShopRow,
        "SELECT id,name,status FROM tenants t WHERE NOT EXISTS(SELECT 1 FROM shop_environments e WHERE e.tenant=t.id) ORDER BY id LIMIT $1",
        limit
    )
    .fetch_all(db)
    .await?)
}

/// The name of a live shop; `None` for an unknown shop or sandbox.
pub async fn live_name<'e>(
    db: impl Executor<'e, Database = Postgres>,
    id: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT name FROM tenants t WHERE id=$1 AND NOT EXISTS(SELECT 1 FROM shop_environments e WHERE e.tenant=t.id)",
        id
    )
    .fetch_optional(db)
    .await?)
}

/// Registration timestamp and status metadata for a tenant.
pub struct TenantRegistration {
    pub registered: String,
    pub status: String,
    pub status_revision: i64,
}

/// Reads registration metadata for `id`.
pub async fn registration<'e>(
    db: impl Executor<'e, Database = Postgres>,
    id: &str,
) -> Result<TenantRegistration> {
    Ok(sqlx::query_as!(
        TenantRegistration,
        r#"SELECT created_at::text AS "registered!",status,status_revision FROM tenants WHERE id=$1"#,
        id
    )
    .fetch_one(db)
    .await?)
}
