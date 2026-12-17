//! What the orders component needs from the server.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::PortFuture;

pub trait Payments: Send + Sync {
    /// The recipient instructions an invoice prints for an order paid by transfer; `None` for every other payment.
    fn document_instructions<'a>(
        &'a self,
        tx: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a Value,
    ) -> PortFuture<'a, Option<Value>>;
}

/// Release a purchase allocation in the order cancellation transaction.
pub trait PurchaseBudgets: Send + Sync {
    fn release<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        h: &'a veyndo_core::RequestContext,
        tenant: &'a str,
        order: &'a str,
    ) -> PortFuture<'a, ()>;
}

static BUDGETS: std::sync::OnceLock<Box<dyn PurchaseBudgets>> = std::sync::OnceLock::new();
pub fn install_budgets(budgets: Box<dyn PurchaseBudgets>) {
    let _ = BUDGETS.set(budgets);
}
pub(crate) fn budgets() -> veyndo_core::Result<&'static dyn PurchaseBudgets> {
    BUDGETS.get().map(Box::as_ref).ok_or(veyndo_core::conflict(
        "Company budget provider required for cancellation",
    ))
}

/// Inventory obligations stay within the caller's transaction.
pub trait OrderReservations: Send + Sync {
    fn release<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        order: &'a str,
    ) -> PortFuture<'a, ()>;
}

static RESERVATIONS: std::sync::OnceLock<Box<dyn OrderReservations>> = std::sync::OnceLock::new();
pub fn install_reservations(provider: Box<dyn OrderReservations>) {
    let _ = RESERVATIONS.set(provider);
}
pub(crate) fn reservations() -> veyndo_core::Result<&'static dyn OrderReservations> {
    RESERVATIONS
        .get()
        .map(Box::as_ref)
        .ok_or(veyndo_core::conflict(
            "Inventory provider required for reservations",
        ))
}

mod accounts;
pub(crate) use accounts::accounts;
pub use accounts::{OrderAccounts, RedactedBuyer, install_accounts};
