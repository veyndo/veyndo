//! The expiry of personal preview environments that app previews keep alive.
use sqlx::PgConnection;
use veyndo_core::Result;

/// Keeps a preview environment for another hour.
pub async fn extend(conn: &mut PgConnection, environment: &str) -> Result<()> {
    veyndo_core::store::environments_write::extend_preview(conn, environment).await
}
