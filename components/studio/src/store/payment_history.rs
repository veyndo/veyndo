//! The payment changes of an order in the native entity history, on the caller's read snapshot. Columns checked at compile time.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::Result;

/// One finalized change of the order's payment.
pub struct PaymentChange {
    pub id: i64,
    pub created_at: String,
    pub state: Option<String>,
    pub captured: Option<Value>,
    pub refunded: Option<Value>,
}

/// The latest 100 finalized changes of the order's payment, newest first.
pub async fn changes(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
) -> Result<Vec<PaymentChange>> {
    Ok(sqlx::query_as!(
        PaymentChange,
        r#"SELECT s.id AS "id!",to_jsonb(s.created_at)#>>'{}' AS "created_at!",s.after_state#>>'{payment,state}' AS state,s.after_state#>'{payment,capturedMinor}' AS captured,s.after_state#>'{payment,refundedMinor}' AS refunded FROM entity_history_states($1,'order',$2,9223372036854775807,1000,true) s WHERE (s.before_state->'payment') IS DISTINCT FROM (s.after_state->'payment') ORDER BY s.id DESC LIMIT 100"#,
        tenant,
        order
    )
    .fetch_all(conn)
    .await?)
}
