//! Access rights that waited for the payment of their order: they become usable in the transaction that books it.
use crate::domain::kernel_steps::GRANT_ACCESS;
use crate::ports::{OrderFact, OrderRecord, kernel};
use crate::store::commerce_models::activate_waiting;
use sqlx::PgConnection;
use veyndo_core::Result;
use veyndo_kernel::effects::AttestationMode;

/// Activate what waits and attest each right on the agreement of the order. The caller holds the order.
pub async fn unlock(conn: &mut PgConnection, tenant: &str, order: &str) -> Result<()> {
    for right in activate_waiting(&mut *conn, tenant, order).await? {
        kernel()?
            .attest(
                &mut *conn,
                tenant,
                order,
                OrderFact {
                    obligation: GRANT_ACCESS,
                    record: Some(OrderRecord {
                        id: &right.id,
                        line: None,
                        may_add: true,
                    }),
                    mode: AttestationMode::Settle,
                    event: "access.granted",
                    evidence: right.evidence("activate"),
                    key: &right.granted_key(),
                },
            )
            .await?;
    }
    Ok(())
}
