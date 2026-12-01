//! The incremental order totals of the merchant overview: folding pending deltas and rebuilding one shop in bounded batches.
use veyndo_core::{Result, State};

/// Deltas folded per shop and call; rows rebuilt per batch.
pub const FOLD_LIMIT: i32 = 5000;
pub const REBUILD_LIMIT: i32 = 5000;

/// Up to 50 shops with pending deltas, after `after` in shop order (system scope).
pub async fn pending_shops(a: &State, after: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT tenant AS "tenant!" FROM order_total_deltas WHERE tenant>$1 ORDER BY 1 LIMIT 50"#,
        after
    )
    .fetch_all(&a.db)
    .await?)
}

/// Folds at most [`FOLD_LIMIT`] deltas of one shop; returns how many were folded.
pub async fn fold(a: &State, tenant: &str) -> Result<i32> {
    let mut tx = a.db.begin().await?;
    let folded = sqlx::query_scalar!(
        r#"SELECT public.order_totals_fold($1,$2) AS "folded!""#,
        tenant,
        FOLD_LIMIT
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(folded)
}

/// Shops whose rebuild is unfinished (at most 20, system scope).
pub async fn rebuilding_shops(a: &State) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT tenant FROM order_projection_state WHERE status='rebuilding' ORDER BY updated_at LIMIT 20"
    )
    .fetch_all(&a.db)
    .await?)
}

/// Clears one shop's folded totals and starts its rebuild.
pub async fn start_rebuild(a: &State, tenant: &str) -> Result<()> {
    let mut tx = a.db.begin().await?;
    sqlx::query!("SELECT public.order_totals_rebuild_start($1)", tenant)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// One bounded rebuild batch of a shop; returns `ready` or `rebuilding`.
pub async fn rebuild_batch(a: &State, tenant: &str) -> Result<String> {
    let mut tx = a.db.begin().await?;
    let status = sqlx::query_scalar!(
        r#"SELECT public.order_totals_rebuild_batch($1,$2) AS "status!""#,
        tenant,
        REBUILD_LIMIT
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(status)
}
