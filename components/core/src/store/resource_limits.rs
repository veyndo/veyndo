//! Per-shop resource limits that admission enforces: the stored daily AI limit, the catalogue import size and their revision.
use crate::{Result, State};
use sqlx::PgConnection;

/// A shop's daily interactive AI limit, import row limit and their revision.
pub struct Limit {
    pub daily_ai: i64,
    pub revision: i64,
    /// Rows one catalogue import may hold; none uses [`DEFAULT_IMPORT_ROWS`].
    pub import_rows: Option<i64>,
}

/// Rows one catalogue import may hold unless an operator set another limit for the shop.
pub const DEFAULT_IMPORT_ROWS: i64 = 2_000_000;
/// The range an operator may set.
pub const IMPORT_ROWS_RANGE: std::ops::RangeInclusive<i64> = 1..=50_000_000;

/// The import row limit that applies to a shop.
pub async fn import_rows(
    db: &veyndo_runtime::scoped_pool::ScopedPool,
    tenant: &str,
) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        "SELECT import_rows FROM tenant_resource_limits WHERE tenant=$1",
        tenant
    )
    .fetch_optional(db)
    .await?
    .flatten()
    .unwrap_or(DEFAULT_IMPORT_ROWS))
}

/// The stored AI limit of a shop; none while it uses the defaults.
pub async fn limit(a: &State, tenant: &str) -> Result<Option<Limit>> {
    Ok(sqlx::query_as!(
        Limit,
        "SELECT daily_ai,revision,import_rows FROM tenant_resource_limits WHERE tenant=$1",
        tenant
    )
    .fetch_optional(&a.db)
    .await?)
}

/// The revision of a shop's stored AI limit, on the caller's connection.
pub async fn revision(conn: &mut PgConnection, tenant: &str) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar!(
        "SELECT revision FROM tenant_resource_limits WHERE tenant=$1",
        tenant
    )
    .fetch_optional(conn)
    .await?)
}

/// Inserts the limit at `revision`, or replaces it and advances the stored revision.
pub async fn upsert(
    conn: &mut PgConnection,
    tenant: &str,
    daily_ai: i64,
    revision: i64,
    import_rows: Option<i64>,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO tenant_resource_limits(tenant,daily_ai,revision,import_rows) VALUES($1,$2,$3,$4) ON CONFLICT(tenant) DO UPDATE SET daily_ai=excluded.daily_ai,import_rows=excluded.import_rows,revision=tenant_resource_limits.revision+1",
        tenant,
        daily_ai,
        revision,
        import_rows
    )
    .execute(conn)
    .await?;
    Ok(())
}
