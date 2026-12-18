//! One stock owner for checkout, cancellation, payment attempts and subscription renewals.
//! Every operation runs on the caller's connection. The owner never opens a nested transaction.
use sqlx::PgConnection;
use veyndo_checkout::ports::Stock;
use veyndo_core::PortFuture;
use veyndo_inventory::{
    InventoryLines,
    store::{attempt_reservations, reservations},
};
use veyndo_orders::ports::OrderReservations;
use veyndo_payments::ports::PaymentReservations;
use veyndo_pricing::cart::Item;

pub(crate) struct Inventory;

impl Stock for Inventory {
    fn reserve<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        items: &'a [Item],
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            let stock_items: Vec<_> = items
                .iter()
                .filter(|i| i.requires_stock_reservation())
                .map(|i| (i.id.as_str(), i.quantity))
                .collect();
            if stock_items.is_empty() {
                return Ok(());
            }
            if !crate::project::module_for_shop(tenant, "inventory") {
                return Err(veyndo_core::conflict(
                    "Stock reservation requires inventory",
                ));
            }
            let lines = InventoryLines::new(stock_items.into_iter())?;
            reservations::allocate(conn, tenant, &lines, order).await?;
            reservations::consume(conn, tenant, &lines).await
        })
    }
}

impl OrderReservations for Inventory {
    fn release<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
    ) -> PortFuture<'a, ()> {
        Box::pin(reservations::release(conn, tenant, order))
    }
}

impl PaymentReservations for Inventory {
    fn reserve<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        attempt: &'a str,
        product: &'a str,
        quantity: i32,
    ) -> PortFuture<'a, ()> {
        Box::pin(attempt_reservations::reserve(
            conn, tenant, attempt, product, quantity,
        ))
    }
    fn release<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        attempt: &'a str,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            reservations::release(conn, tenant, order).await?;
            attempt_reservations::release_attempt(conn, tenant, attempt).await
        })
    }
}
