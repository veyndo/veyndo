//! The orders behind the shop's own attempts that a provider payout names; an attempt of another shop or provider is not found. Columns checked at compile time.
use veyndo_core::{Result, State};

/// One attempt of the shop and its order.
pub struct AttemptOrder {
    pub id: String,
    pub order_id: String,
    pub order_number: Option<String>,
}

/// The attempts among `ids` that belong to this shop and provider.
pub async fn of_attempts(
    a: &State,
    tenant: &str,
    provider: &str,
    ids: &[String],
) -> Result<Vec<AttemptOrder>> {
    let mut tx = a.db.begin_read_snapshot().await?;
    let mut rows = sqlx::query_as!(
        AttemptOrder,
        "SELECT id,order_id,NULL::text AS order_number FROM payment_attempts WHERE tenant=$1 AND provider=$2 AND id = ANY($3) LIMIT 5000",
        tenant,
        provider,
        ids
    )
    .fetch_all(&mut *tx)
    .await?;
    let order_ids: Vec<String> = rows.iter().map(|r| r.order_id.clone()).collect();
    let numbers =
        veyndo_orders::store::payment_ledger::order_numbers(&mut *tx, tenant, &order_ids).await?;
    for r in &mut rows {
        if let Some(num) = numbers.get(&r.order_id) {
            r.order_number = num.clone();
        }
    }
    Ok(rows)
}
