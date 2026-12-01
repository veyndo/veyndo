//! onX partner event fan-out: the apps outbox lane queues each order event for the partners subscribed to its onX type.
use crate::domain::onx_partner;
use crate::store::onx_partners as stored;
use serde_json::Value;
use veyndo_core::Result;

/// Queues one outbox event for the shop's subscribed partners inside the apps lane's transaction.
pub async fn project(
    tx: &mut sqlx::PgConnection,
    tenant: &str,
    event: i64,
    kind: &str,
    data: &Value,
) -> Result<()> {
    let Some((kind, order)) = onx_partner::event(kind, data) else {
        return Ok(());
    };
    stored::project(tx, tenant, event, kind, order.as_deref()).await
}
