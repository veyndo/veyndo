//! Order table queries exposed to `veyndo-payments` without direct foreign-table SQL in payments.
use serde_json::Value;
use sqlx::{PgConnection, PgExecutor};
use std::collections::HashMap;
use veyndo_core::Result;

/// The order document of an order (`RowNotFound` when missing).
pub async fn order_document<'e>(
    db: impl PgExecutor<'e>,
    tenant: &str,
    order: &str,
) -> Result<Value> {
    Ok(sqlx::query_scalar!(
        "SELECT data FROM orders WHERE tenant=$1 AND id=$2",
        tenant,
        order
    )
    .fetch_one(db)
    .await?)
}

/// The order document of an order, or `None` for an id that is not an order.
pub async fn find_order_document(
    db: impl PgExecutor<'_>,
    tenant: &str,
    order: &str,
) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar!(
        "SELECT data FROM orders WHERE tenant=$1 AND id=$2",
        tenant,
        order
    )
    .fetch_optional(db)
    .await?)
}

/// Locks and returns the order document `FOR UPDATE`.
pub async fn order_document_locked(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
) -> Result<Value> {
    Ok(sqlx::query_scalar!(
        "SELECT data FROM orders WHERE tenant=$1 AND id=$2 FOR UPDATE",
        tenant,
        order
    )
    .fetch_one(conn)
    .await?)
}

/// Saves the updated order document in the active transaction.
pub async fn save_order_document(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    data: &Value,
) -> Result<()> {
    sqlx::query!(
        "UPDATE orders SET data=$1 WHERE tenant=$2 AND id=$3",
        data,
        tenant,
        order
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// The active `payment.attemptId` referenced by `order`, if present.
pub async fn order_attempt_id<'e>(
    db: impl PgExecutor<'e>,
    tenant: &str,
    order: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT data->'payment'->>'attemptId' FROM orders WHERE tenant=$1 AND id=$2",
        tenant,
        order
    )
    .fetch_optional(db)
    .await?
    .flatten())
}

/// The cart ID an order was placed from.
pub async fn order_cart_id<'e>(
    db: impl PgExecutor<'e>,
    tenant: &str,
    order: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT cart_id FROM orders WHERE tenant=$1 AND id=$2",
        tenant,
        order
    )
    .fetch_optional(db)
    .await?)
}

/// Returns the order document if `order` belongs to `cart`.
pub async fn order_for_cart<'e>(
    db: impl PgExecutor<'e>,
    tenant: &str,
    order: &str,
    cart: &str,
) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar!(
        "SELECT data FROM orders WHERE tenant=$1 AND id=$2 AND cart_id=$3",
        tenant,
        order,
        cart
    )
    .fetch_optional(db)
    .await?)
}

/// Maps order IDs to their `orderNumber` strings.
pub async fn order_numbers<'e>(
    db: impl PgExecutor<'e>,
    tenant: &str,
    order_ids: &[String],
) -> Result<HashMap<String, Option<String>>> {
    if order_ids.is_empty() {
        return Ok(HashMap::new());
    }
    Ok(sqlx::query!(
        "SELECT id, data->>'orderNumber' AS order_number FROM orders WHERE tenant=$1 AND id=ANY($2)",
        tenant,
        order_ids
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| (r.id, r.order_number))
    .collect())
}

/// What names an order and says where it stands, for a reader who sees nothing else of it.
pub struct OrderHead {
    pub id: String,
    pub number: Option<String>,
    pub state: Option<String>,
    pub created_at: i64,
}

pub async fn order_heads<'e>(
    db: impl PgExecutor<'e>,
    tenant: &str,
    order_ids: &[String],
) -> Result<Vec<OrderHead>> {
    Ok(sqlx::query_as!(
        OrderHead,
        r#"SELECT id, data->>'orderNumber' AS number, data->>'state' AS state,
                  extract(epoch FROM created_at)::bigint AS "created_at!"
           FROM orders WHERE tenant=$1 AND id=ANY($2)"#,
        tenant,
        order_ids
    )
    .fetch_all(db)
    .await?)
}
