//! A shop's request rate plan and operator overrides (`tenant_rate_limits`); a shop without a row uses the default plan.
use crate::Result;
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_runtime::scoped_pool::ScopedPool;

/// The stored plan, overrides and revision of a shop.
pub struct Stored {
    pub plan: String,
    pub overrides: Value,
    pub revision: i64,
}

/// The stored rate plan of a shop; none while it uses the default plan.
pub async fn read(db: &ScopedPool, tenant: &str) -> Result<Option<Stored>> {
    Ok(sqlx::query_as!(
        Stored,
        "SELECT plan,overrides,revision FROM tenant_rate_limits WHERE tenant=$1",
        tenant
    )
    .fetch_optional(db)
    .await?)
}

/// The revision of a shop's stored rate plan, on the caller's connection.
pub async fn revision(conn: &mut PgConnection, tenant: &str) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar!(
        "SELECT revision FROM tenant_rate_limits WHERE tenant=$1",
        tenant
    )
    .fetch_optional(conn)
    .await?)
}

/// Inserts the plan at revision 2 (1 is the implicit default) or replaces it and advances the revision.
pub async fn upsert(
    conn: &mut PgConnection,
    tenant: &str,
    plan: &str,
    overrides: &Value,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO tenant_rate_limits(tenant,plan,overrides,revision) VALUES($1,$2,$3,2) ON CONFLICT(tenant) DO UPDATE SET plan=excluded.plan,overrides=excluded.overrides,revision=tenant_rate_limits.revision+1,updated_at=now()",
        tenant,
        plan,
        overrides
    )
    .execute(conn)
    .await?;
    Ok(())
}
