//! The names orders were sold under: each line of an offer keeps the one its cart showed.
use sqlx::PgConnection;
use veyndo_core::Result;

/// An offer in an order with the name the buyer read.
#[derive(Clone, Debug)]
pub struct SoldOffer {
    pub order_id: String,
    /// The offer as its line names it: `offer:<model>`, for a composition with `@<version>`; the prefix can be missing.
    pub offer_id: String,
    pub name: String,
}

impl SoldOffer {
    /// Whether this offer sold the model.
    pub fn sells(&self, model: &str) -> bool {
        let offer = self
            .offer_id
            .strip_prefix("offer:")
            .unwrap_or(&self.offer_id);
        offer.split_once('@').map_or(offer, |(id, _)| id) == model
    }
}

/// A line of an offer in an order with the label its buyer read.
#[derive(Clone, Debug)]
pub struct SoldLine {
    pub order_id: String,
    pub line_id: String,
    pub label: String,
}

pub async fn lines_in_orders(
    conn: &mut PgConnection,
    tenant: &str,
    orders: &[String],
) -> Result<Vec<SoldLine>> {
    if orders.is_empty() {
        return Ok(Vec::new());
    }
    Ok(sqlx::query_as!(
        SoldLine,
        r#"SELECT o.id AS "order_id!", l->'offer'->>'lineId' AS "line_id!", l->>'label' AS "label!"
           FROM orders o CROSS JOIN LATERAL jsonb_array_elements(
             CASE WHEN jsonb_typeof(o.data->'cart'->'lineItems')='array' THEN o.data->'cart'->'lineItems' ELSE '[]'::jsonb END) l
           WHERE o.tenant=$1 AND o.id=ANY($2) AND l->'offer'->>'lineId' IS NOT NULL AND l->>'label' IS NOT NULL"#,
        tenant,
        orders
    )
    .fetch_all(conn)
    .await?)
}

pub async fn names_in_orders(
    conn: &mut PgConnection,
    tenant: &str,
    orders: &[String],
) -> Result<Vec<SoldOffer>> {
    if orders.is_empty() {
        return Ok(Vec::new());
    }
    Ok(sqlx::query_as!(
        SoldOffer,
        r#"SELECT DISTINCT o.id AS "order_id!", l->'offer'->>'offerId' AS "offer_id!", l->'offer'->>'name' AS "name!"
           FROM orders o CROSS JOIN LATERAL jsonb_array_elements(
             CASE WHEN jsonb_typeof(o.data->'cart'->'lineItems')='array' THEN o.data->'cart'->'lineItems' ELSE '[]'::jsonb END) l
           WHERE o.tenant=$1 AND o.id=ANY($2) AND l->'offer'->>'offerId' IS NOT NULL AND l->'offer'->>'name' IS NOT NULL"#,
        tenant,
        orders
    )
    .fetch_all(conn)
    .await?)
}
