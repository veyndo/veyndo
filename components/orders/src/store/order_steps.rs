//! The steps of orders with the line and the record each one stands for: they say what a rental or a booked time is about and what is still to do.
use sqlx::PgConnection;
use veyndo_core::Result;

/// A step an order was agreed with.
#[derive(Clone, Debug, Default)]
pub struct OrderStep {
    pub order_id: String,
    /// The line of the offer the step belongs to.
    pub line_id: String,
    pub type_uri: String,
    /// Whether it is still to do.
    pub open: bool,
    /// The rental or the booked time that stands for the line, if one does.
    pub record: Option<String>,
}

pub async fn steps_of_orders(
    conn: &mut PgConnection,
    tenant: &str,
    orders: &[String],
) -> Result<Vec<OrderStep>> {
    if orders.is_empty() {
        return Ok(Vec::new());
    }
    Ok(sqlx::query_as!(
        OrderStep,
        r#"SELECT m.name AS "order_id!", coalesce(f.evidence->>'line', n.node_key) AS "line_id!", n.type_uri,
                  n.state IN ('ready','pending') AS "open!", f.evidence->>'record' AS record
           FROM kernel_agreement_names m
           JOIN kernel_obligations n ON n.tenant=$1 AND n.agreement_id=m.agreement_id
           LEFT JOIN kernel_attestations f ON f.tenant=$1 AND f.agreement_id=m.agreement_id AND f.obligation_id=n.id
             AND f.attestation_type='line.claimed'
           WHERE m.tenant=$1 AND m.name=ANY($2) AND m.rank<=1
           ORDER BY m.name, n.node_key"#,
        tenant,
        orders
    )
    .fetch_all(conn)
    .await?)
}
