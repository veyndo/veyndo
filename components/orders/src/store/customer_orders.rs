//! Orders of a buyer for the customers component: the account's totals, the newest guest order of an email and the copies an erasure removes.
pub struct OrderTotals {
    pub count: i64,
    pub amount: f64,
    pub last_order: Option<String>,
}

use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Result, State};

/// Orders bound to the account's stable ID; a guest order with the same email does not count.
pub async fn account_totals(a: &State, t: &str, customer: Option<&str>) -> Result<OrderTotals> {
    Ok(sqlx::query_as!(
        OrderTotals,
        r#"SELECT count(*) AS "count!",coalesce(sum((data->'cart'->'price'->>'totalPrice')::numeric),0)::double precision AS "amount!",max(created_at)::text AS last_order FROM orders WHERE tenant=$1 AND data->'orderCustomer'->>'customerId'=$2"#,
        t,
        customer
    )
    .fetch_one(&a.db)
    .await?)
}

/// The newest guest order of an email whose guest was not erased: its snapshot and creation time.
pub async fn latest_guest(a: &State, t: &str, email: &str) -> Result<Option<(Value, String)>> {
    Ok(sqlx::query!(
        r#"SELECT data,created_at::text AS "created!" FROM orders WHERE tenant=$1 AND data->'orderCustomer'->>'email'=$2 AND data->'orderCustomer'->>'guest'='true' AND data->'orderCustomer'->>'erasedAt' IS NULL ORDER BY created_at DESC,id DESC LIMIT 1"#,
        t,
        email
    )
    .fetch_optional(&a.db)
    .await?
    .map(|r| (r.data, r.created)))
}

/// Drops the answers kept for repeated order changes of an account, each a copy of the order with its buyer, and
/// returns the IDs of its orders. A change that is repeated later meets the revision of the order instead.
pub async fn forget_answers(
    conn: &mut PgConnection,
    tenant: &str,
    customer: &str,
) -> Result<Vec<String>> {
    let orders = sqlx::query_scalar!(
        "SELECT id FROM orders WHERE tenant=$1 AND (data->'orderCustomer'->>'customerId')=$2",
        tenant,
        customer
    )
    .fetch_all(&mut *conn)
    .await?;
    drop_answers(conn, tenant, &orders).await?;
    Ok(orders)
}

async fn drop_answers(conn: &mut PgConnection, tenant: &str, orders: &[String]) -> Result<()> {
    sqlx::query!(
        "DELETE FROM order_transition_requests WHERE tenant=$1 AND order_id=ANY($2)",
        tenant,
        orders
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// An order a guest placed, and the cart it came from.
pub struct GuestOrder {
    pub id: String,
    pub cart: String,
}

/// Ends the contact a shop has through the guest orders of an address and drops the answers kept for their repeated
/// changes. The orders stay as business records and note when their guest was erased.
pub async fn forget_guest(
    conn: &mut PgConnection,
    tenant: &str,
    email: &str,
) -> Result<Vec<GuestOrder>> {
    let orders = sqlx::query_as!(
        GuestOrder,
        r#"UPDATE orders SET data=jsonb_set(jsonb_set(data,'{orderCustomer,erasedAt}',to_jsonb(now()::text)),'{revision}',to_jsonb(coalesce((data->>'revision')::bigint,0)+1))
           WHERE tenant=$1 AND data->'orderCustomer'->>'guest'='true' AND lower(data->'orderCustomer'->>'email')=$2 AND data->'orderCustomer'->>'erasedAt' IS NULL
           RETURNING id,cart_id AS "cart""#,
        tenant,
        email
    )
    .fetch_all(&mut *conn)
    .await?;
    let ids: Vec<String> = orders.iter().map(|order| order.id.clone()).collect();
    drop_answers(conn, tenant, &ids).await?;
    Ok(orders)
}
