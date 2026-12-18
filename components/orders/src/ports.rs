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

/// Scoped checkout cart operations delegated through the server so `orders` never touches `carts` SQL.
pub trait OrderCarts: Send + Sync {
    fn insert_completed<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        id: &'a str,
        tenant: &'a str,
        token: &'a str,
        cart: &'a Value,
    ) -> PortFuture<'a, ()>;
    fn mirror_order_if_not_compact<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        cart: &'a str,
        order: &'a Value,
    ) -> PortFuture<'a, ()>;
    fn custom<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        cart: &'a str,
    ) -> PortFuture<'a, Option<Value>>;
    fn email_of<'a>(
        &'a self,
        a: &'a veyndo_core::State,
        tenant: &'a str,
        cart: &'a str,
    ) -> PortFuture<'a, Option<String>>;
    fn emails_of<'a>(
        &'a self,
        a: &'a veyndo_core::State,
        tenant: &'a str,
        carts: &'a [String],
    ) -> PortFuture<'a, Vec<(String, Option<String>)>>;
    fn ids_matching_email<'a>(
        &'a self,
        a: &'a veyndo_core::State,
        tenant: &'a str,
        text: &'a str,
    ) -> PortFuture<'a, Vec<String>>;
    fn ids_in_sales_channel<'a>(
        &'a self,
        a: &'a veyndo_core::State,
        tenant: &'a str,
        channel: &'a str,
    ) -> PortFuture<'a, Vec<String>>;
    fn count_in_channel<'a>(
        &'a self,
        tx: &'a mut PgConnection,
        tenant: &'a str,
        carts: &'a [String],
        channel: &'a str,
    ) -> PortFuture<'a, i64>;
    fn is_storefront_guest_token<'a>(
        &'a self,
        a: &'a veyndo_core::State,
        tenant: &'a str,
        cart: &'a str,
        token: &'a str,
    ) -> PortFuture<'a, bool>;
}

static CARTS: std::sync::OnceLock<Box<dyn OrderCarts>> = std::sync::OnceLock::new();
pub fn install_carts(provider: Box<dyn OrderCarts>) {
    let _ = CARTS.set(provider);
}
pub(crate) fn carts() -> veyndo_core::Result<&'static dyn OrderCarts> {
    CARTS
        .get()
        .map(Box::as_ref)
        .ok_or_else(|| veyndo_core::conflict("Checkout carts provider unavailable"))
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

/// Shipping operations are supplied by the selected provider.
pub trait ParcelAllocation: Send + Sync {
    fn allocate(
        &self,
        source: &Value,
        requested: &Value,
        terminal: bool,
        id: &str,
    ) -> veyndo_core::Result<(Value, Value)>;
}
static ALLOCATION: std::sync::OnceLock<Box<dyn ParcelAllocation>> = std::sync::OnceLock::new();
pub fn install_allocation(provider: Box<dyn ParcelAllocation>) {
    let _ = ALLOCATION.set(provider);
}
pub(crate) fn allocation() -> veyndo_core::Result<&'static dyn ParcelAllocation> {
    ALLOCATION
        .get()
        .map(Box::as_ref)
        .ok_or_else(|| veyndo_core::conflict("Parcel allocation unavailable"))
}
#[test]
fn missing_allocation_provider_refuses_shipping() {
    assert!(allocation().is_err());
}

/// Port delegating compiled ModelLock persistence and Agreement projection assembly to the Ring-0 kernel store.
pub trait OrderKernelProjection: Send + Sync {
    fn store_model_lock<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        lock: &'a veyndo_kernel::binding::ModelLock,
    ) -> PortFuture<'a, ()>;

    fn rebuild_order_projection<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        agreement_or_idempotency: &'a str,
    ) -> PortFuture<'a, Option<veyndo_kernel::binding::AgreementProjection>>;
}

static KERNEL_PROJECTION: std::sync::OnceLock<Box<dyn OrderKernelProjection>> =
    std::sync::OnceLock::new();

pub fn install_kernel_projection(provider: Box<dyn OrderKernelProjection>) {
    let _ = KERNEL_PROJECTION.set(provider);
}

pub fn kernel_projection() -> veyndo_core::Result<&'static dyn OrderKernelProjection> {
    KERNEL_PROJECTION
        .get()
        .map(Box::as_ref)
        .ok_or_else(|| veyndo_core::conflict("Kernel order projection provider unavailable"))
}
