//! The bounded shop overview snapshot: order counts, revenue per currency, recent orders and activity, the learning timeline (from checkout's exposure owner), experiment variants, the semantic index state, proposal counts and channel traffic.
use serde_json::{Value, json};
use veyndo_core::document::merge;
use veyndo_core::{Result, State};

/// The overview facts document of a shop, as `overview.sql` builds it plus checkout's learning timeline. A merchant
/// report: it may come from the read replica within the configured lag bound.
pub async fn facts(a: &State, tenant: &str) -> Result<Value> {
    let mut facts: Value = sqlx::query_file_scalar!("src/store/overview.sql", tenant)
        .fetch_one(&a.db.replica_reads())
        .await?;
    let learning =
        veyndo_checkout::store::cart_signals::learning_timeline(&a.db.replica_reads(), tenant)
            .await?;
    merge(&mut facts, json!({ "learningTimeline": learning }))?;
    Ok(facts)
}
