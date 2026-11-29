//! The orders behind the shop's own attempts that a provider payout names; an attempt of another shop or provider is not found. Columns checked at compile time.
use sqlx::{Executor, Postgres};
use veyndo_core::Result;

/// One attempt of the shop and its order.
pub struct AttemptOrder {
    pub id: String,
    pub order_id: String,
    pub order_number: Option<String>,
}

/// The attempts among `ids` that belong to this shop and provider.
pub async fn of_attempts<'e>(
    db: impl Executor<'e, Database = Postgres>,
    tenant: &str,
    provider: &str,
    ids: &[String],
) -> Result<Vec<AttemptOrder>> {
    Ok(sqlx::query_as!(
        AttemptOrder,
        "SELECT p.id,p.order_id,o.data->>'orderNumber' AS order_number FROM payment_attempts p LEFT JOIN orders o ON o.tenant=p.tenant AND o.id=p.order_id WHERE p.tenant=$1 AND p.provider=$2 AND p.id = ANY($3) LIMIT 5000",
        tenant,
        provider,
        ids
    )
    .fetch_all(db)
    .await?)
}
