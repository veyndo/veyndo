//! What becomes of the access an order gave once its whole price has gone back while the order goes on: it ends where the
//! terms of its offer say so.
use super::money;
use crate::modular_commerce::sale::{self, AfterFullRefund};
use sqlx::PgConnection;
use veyndo_core::Result;
use veyndo_kernel::binding::Agreement;
use veyndo_orders::domain::access_unlock::costs_something;
use veyndo_orders::domain::entitlements::right_of_line;
use veyndo_orders::ports::order_of;
use veyndo_orders::service::access;
use veyndo_orders::store::payment_ledger::find_order_document;

/// Take back the access that ends with the money. A part of the price that stays with the shop keeps all of it, and so does
/// an order whose rest costs nothing after a withdrawal. The caller holds the agreement.
pub(super) async fn follow(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    currency: &str,
) -> Result<()> {
    let order = order_of(agreement);
    let kept = money::paid_and_open(&mut *conn, tenant, order, currency).await?;
    if kept.is_none_or(|(paid, _)| paid > 0) {
        return Ok(());
    }
    let document = find_order_document(&mut *conn, tenant, order).await?;
    let Some(document) = document.filter(costs_something) else {
        return Ok(());
    };
    for (line, terms) in sale::agreed_access(&mut *conn, tenant, &document).await? {
        if terms.after_full_refund == Some(AfterFullRefund::Ends) {
            let right = right_of_line(order, &line);
            access::take_back(&mut *conn, tenant, order, Some(&right)).await?;
        }
    }
    Ok(())
}
