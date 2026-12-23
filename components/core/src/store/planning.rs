//! How PostgreSQL plans the statements of one transaction.
use crate::Result;
use sqlx::PgConnection;

/// Plan every statement of this transaction for the values it is called with. A paged list has optional filters; one
/// plan for all of them reads the whole table, a plan for the filters that are set does not.
pub async fn plan_for_values(tx: &mut PgConnection) -> Result<()> {
    sqlx::query_scalar!("SELECT set_config('plan_cache_mode','force_custom_plan',true)")
        .fetch_one(tx)
        .await?;
    Ok(())
}
