//! Keeps the overview's order totals incremental: folds pending deltas and advances per-shop rebuilds in bounded batches.
use crate::store::order_totals as store;
use veyndo_core::{Result, State};

/// One pass in system scope: one rebuild batch per rebuilding shop, then one bounded fold per
/// shop with pending deltas. Returns whether there was work, so the caller polls again at once.
pub async fn once(a: &State) -> Result<bool> {
    let mut worked = false;
    for tenant in store::rebuilding_shops(a).await? {
        store::rebuild_batch(a, &tenant).await?;
        worked = true;
    }
    let mut after = String::new();
    loop {
        let shops = store::pending_shops(a, &after).await?;
        for tenant in &shops {
            worked |= store::fold(a, tenant).await? > 0;
        }
        match shops.last() {
            Some(last) if shops.len() == 50 => after = last.clone(),
            _ => break,
        }
    }
    Ok(worked)
}

/// Starts the bounded rebuild of one shop; the memory worker completes it batch by batch.
pub async fn rebuild(a: &State, tenant: &str) -> Result<()> {
    store::start_rebuild(a, tenant).await
}
