//! A shop's request rate plan and operator overrides (`tenant_rate_limits`); a shop without a row uses the default plan, and an override past its expiry no longer applies.
use crate::Result;
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_runtime::scoped_pool::ScopedPool;

/// The stored plan, the overrides that currently apply and the revision of a shop.
pub struct Stored {
    pub plan: String,
    /// Empty once `expires_at` has passed.
    pub overrides: Value,
    pub revision: i64,
    /// When the overrides stop applying (RFC 3339); none keeps them until changed.
    pub expires_at: Option<String>,
    /// The overrides as saved, also after they expired.
    pub saved_overrides: Value,
}

/// The stored rate plan of a shop; none while it uses the default plan.
pub async fn read(db: &ScopedPool, tenant: &str) -> Result<Option<Stored>> {
    Ok(sqlx::query_as!(
        Stored,
        r#"SELECT plan,CASE WHEN overrides_expire_at<=now() THEN '{}'::jsonb ELSE overrides END AS "overrides!",revision,
           to_char(overrides_expire_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"') AS expires_at,overrides AS saved_overrides
           FROM tenant_rate_limits WHERE tenant=$1"#,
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
    // A validated RFC 3339 time.
    expires_at: Option<&str>,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO tenant_rate_limits(tenant,plan,overrides,revision,overrides_expire_at) VALUES($1,$2,$3,2,$4::text::timestamptz) ON CONFLICT(tenant) DO UPDATE SET plan=excluded.plan,overrides=excluded.overrides,overrides_expire_at=excluded.overrides_expire_at,revision=tenant_rate_limits.revision+1,updated_at=now()",
        tenant,
        plan,
        overrides,
        expires_at
    )
    .execute(conn)
    .await?;
    Ok(())
}
