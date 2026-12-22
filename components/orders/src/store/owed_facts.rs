//! What the agreement behind an order or an event owes at this moment, as rules and flows read it: the model, the open and late steps, the rentals and the metered usage.
use sqlx::PgConnection;
use veyndo_core::Result;

/// The state of one agreement.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwedFacts {
    pub status: String,
    pub model_id: String,
    pub model_version: String,
    /// The type of every obligation that is neither done nor cancelled.
    pub open_steps: Vec<String>,
    /// The types of those among them whose due date has passed.
    pub overdue_steps: Vec<String>,
    /// The state of every rental of the order.
    pub rental_states: Vec<String>,
    /// Units reported in billing periods that are not closed yet.
    pub open_units: i64,
    pub closed_periods: i64,
}

/// Read the agreement `agreement`, or else the one of order `order`; none when the shop has no such agreement.
pub async fn owed(
    conn: &mut PgConnection,
    tenant: &str,
    order: Option<&str>,
    agreement: Option<&str>,
) -> Result<Option<OwedFacts>> {
    let row = sqlx::query!(
        r#"SELECT a.state AS status, split_part(a.model_lock_id, '@', 1) AS "model_id!",
                  split_part(split_part(a.model_lock_id, '@', 2), '+', 1) AS "model_version!",
                  COALESCE(due.open, '{}') AS "open_steps!", COALESCE(due.late, '{}') AS "overdue_steps!",
                  ARRAY(SELECT r.state FROM order_rentals r WHERE r.tenant = a.tenant
                        AND r.order_id = substring(a.idempotency_key FROM '^checkout:order:(.+)$')
                        ORDER BY r.id) AS "rental_states!",
                  (SELECT COALESCE(sum(m.quantity) FILTER (WHERE NOT m.period_closed), 0)::bigint
                   FROM kernel_meter_readings m
                   WHERE m.tenant = a.tenant AND m.agreement_id = a.id) AS "open_units!",
                  (SELECT count(*) FROM kernel_state_events e WHERE e.tenant = a.tenant
                   AND e.agreement_id = a.id AND e.event_type = 'meter.closed') AS "closed_periods!"
           FROM kernel_agreements a
           CROSS JOIN LATERAL (SELECT array_agg(o.type_uri ORDER BY o.node_key) AS open,
                      array_agg(o.type_uri ORDER BY o.node_key) FILTER (WHERE o.overdue_at IS NOT NULL) AS late
               FROM kernel_obligations o WHERE o.tenant = a.tenant AND o.agreement_id = a.id
               AND o.state IN ('pending', 'ready')) due
           WHERE a.tenant = $1 AND (a.id = $2 OR ($2::text IS NULL AND a.idempotency_key = 'checkout:order:' || $3))"#,
        tenant,
        agreement,
        order
    )
    .fetch_optional(conn)
    .await?;
    Ok(row.map(|row| OwedFacts {
        status: row.status,
        model_id: row.model_id,
        model_version: row.model_version,
        open_steps: row.open_steps,
        overdue_steps: row.overdue_steps,
        rental_states: row.rental_states,
        open_units: row.open_units,
        closed_periods: row.closed_periods,
    }))
}
