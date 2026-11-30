//! Task-local per-request database cost counter: counts scoped transactions begun, never SQL text or parameters.
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
tokio::task_local! { static TRANSACTIONS: Arc<AtomicU32>; }

/// Runs `future` with a fresh counter and returns its output with the number of
/// database transactions it began on the scoped pool. Work spawned onto other
/// tasks is not attributed; the count is a lower bound, not a statement audit.
pub async fn measured<T>(future: impl Future<Output = T>) -> (T, u32) {
    let counter = Arc::new(AtomicU32::new(0));
    let output = TRANSACTIONS.scope(counter.clone(), future).await;
    (output, counter.load(Ordering::Relaxed))
}

/// Called by the scoped pool for every transaction it opens, including the
/// implicit transaction of a direct query. Outside a measured request it is a no-op.
pub fn note_transaction() {
    let _ = TRANSACTIONS.try_with(|c| c.fetch_add(1, Ordering::Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn counts_only_inside_the_measured_task() {
        note_transaction();
        let ((), count) = measured(async {
            note_transaction();
            note_transaction();
        })
        .await;
        assert_eq!(count, 2);
        let ((), nested) = measured(async {}).await;
        assert_eq!(nested, 0);
    }
}
