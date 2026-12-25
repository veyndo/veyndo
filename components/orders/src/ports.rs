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
    /// Frees some pieces of what an order holds, never more than it still holds of an article, and says how many it was.
    fn release_part<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        order: &'a str,
        parts: &'a [crate::domain::returns::Quantity],
    ) -> PortFuture<'a, Vec<crate::domain::returns::Quantity>>;
    /// The pieces an order took from the stock and has not given back.
    fn held<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        order: &'a str,
    ) -> PortFuture<'a, Vec<crate::domain::returns::Quantity>>;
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
mod sold_offers;
pub(crate) use accounts::accounts;
pub use accounts::{OrderAccounts, RedactedBuyer, install_accounts};
pub(crate) use sold_offers::offers;
pub use sold_offers::{SoldOffers, install_offers};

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

/// The record of an order a fact belongs to: an entitlement, a rental, a booking or a return.
///
/// The first fact of a record claims the obligations of one line of its kind, all later facts find them again.
#[derive(Clone, Copy, Debug)]
pub struct OrderRecord<'a> {
    pub id: &'a str,
    /// The line of a composed offer the record was sold as, when the caller knows it.
    pub line: Option<&'a str>,
    /// Whether an order without a free line of that kind gets the obligations through an accepted amendment.
    /// Otherwise the fact has nothing to attest there.
    pub may_add: bool,
}

/// Evidence about one obligation of an order, named by its type from `domain::kernel_steps`.
#[derive(Clone, Debug)]
pub struct OrderFact<'a> {
    pub obligation: &'a str,
    /// `None` means the step the order has once, or the first open one of that type.
    /// All parcels of an order share one delivery; only a composed offer has one per line, named by `record.line`.
    pub record: Option<OrderRecord<'a>>,
    /// `Settle` needs all earlier steps, `SettleWhenReady` waits for them, `Evidence` changes no state.
    /// A fact about an obligation that is satisfied or cancelled already is kept as evidence.
    pub mode: veyndo_kernel::effects::AttestationMode,
    /// What happened, such as `parcel.delivered`.
    pub event: &'a str,
    pub evidence: Value,
    /// Unique within the order. A repeat returns the first attestation and writes nothing.
    pub key: &'a str,
}

/// The stored evidence and what it did to the obligation.
#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderAttestation {
    pub agreement_id: String,
    pub attestation_id: String,
    pub obligation_id: String,
    pub node_key: String,
    pub state: veyndo_kernel::obligation_dag::ObligationState,
    /// Obligations of the agreement that are neither satisfied nor cancelled.
    pub open_obligations: usize,
    /// Whether this call wrote the evidence.
    pub created: bool,
}

/// A money event of an order with its currency and the key that makes it happen once.
#[derive(Clone, Copy, Debug)]
pub struct OrderPosting<'a> {
    pub event: crate::domain::kernel_ledger::OrderLedgerEvent<'a>,
    pub currency: &'a str,
    /// The receipt, refund or dispute behind the event; unique per order and event.
    pub key: &'a str,
}

/// The ledger transaction behind an event.
#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderPosted {
    pub agreement_id: String,
    /// `None` when the event moved nothing, such as the cancellation of a paid order.
    pub ledger_transaction_id: Option<String>,
    pub amount_minor: i64,
    /// What the buyer still owes afterwards; negative when more was paid than owed.
    pub open_receivable_minor: i64,
    /// Whether this call posted it.
    pub created: bool,
}

/// One money event the kernel ledger already holds for an order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookedMoney {
    /// The name of the event from `domain::kernel_ledger`, such as `capture`.
    pub event: String,
    pub key: String,
    pub amount_minor: i64,
}

/// What the named events of an order add up to.
pub fn booked_total(booked: &[BookedMoney], event: &str) -> i64 {
    booked
        .iter()
        .filter(|money| money.event == event)
        .map(|money| money.amount_minor)
        .sum()
}

/// The agreement of an order and whether this call committed it.
#[derive(Clone, Debug)]
pub struct EnsuredAgreement {
    pub agreement: veyndo_kernel::binding::Agreement,
    pub created: bool,
}

const CHECKOUT_KEY: &str = "checkout:order:";

/// The key the agreement of an order is committed under.
pub fn agreement_key(order: &str) -> String {
    format!("{CHECKOUT_KEY}{order}")
}

/// Whether the agreement is the one of an order, whose money its payment books.
pub fn is_order(agreement: &veyndo_kernel::binding::Agreement) -> bool {
    agreement.idempotency_key.starts_with(CHECKOUT_KEY)
}

/// The order an agreement belongs to; for one the merchant bound directly, the id it was bound under.
pub fn order_of(agreement: &veyndo_kernel::binding::Agreement) -> &str {
    checkout_order_of(agreement).unwrap_or(&agreement.idempotency_key)
}

/// The order whose checkout opened an agreement; `None` for one the merchant bound directly.
pub fn checkout_order_of(agreement: &veyndo_kernel::binding::Agreement) -> Option<&str> {
    agreement.idempotency_key.strip_prefix(CHECKOUT_KEY)
}

/// The id of the row in `business_model_agreements` that mirrors an agreement for older readers.
pub fn mirror_of(agreement: &veyndo_kernel::binding::Agreement) -> String {
    let key = agreement.idempotency_key.as_str();
    key.strip_prefix(CHECKOUT_KEY)
        .map_or_else(|| key.to_string(), |order| format!("agr_{order}"))
}

/// What somebody names when something leaves an order.
#[derive(Clone, Copy, Debug)]
pub enum Leaving<'a> {
    /// Articles and their pieces. A part of an offer is named when everything that is left of it is.
    Articles(&'a [crate::domain::returns::Quantity]),
    /// One part of the offer the order was sold as.
    Part(&'a str),
}

/// A part of a composed order that ends because it is withdrawn, or because the part it belongs to is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EndingPart {
    pub part: String,
    /// The part it goes with; none for one that was named.
    pub because: Option<String>,
    /// Whether it had started. What was used up to now stays owed then.
    pub started: bool,
    /// Whether its price goes back. A part that started and only ends stays paid.
    pub refunded: bool,
    /// Whether the buyer still has something it lent.
    pub out: bool,
    /// The articles its lines were sold as.
    pub articles: Vec<String>,
    /// Its loans that never left the shop.
    pub kept: Vec<String>,
}

/// The kernel agreement of an order: its obligations, evidence and ledger.
///
/// Every method works on the caller's connection and opens no transaction of its own, so a kernel fact
/// commits or rolls back together with the order, payment or return write it belongs to.
pub trait OrderKernel: Send + Sync {
    /// The parts of a composed order that end when something leaves it, the named ones first. Empty for an order without
    /// parts and for goods that are only pieces of their part.
    fn ending_parts<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a Value,
        leaving: Leaving<'a>,
    ) -> PortFuture<'a, Vec<EndingPart>>;

    /// Takes back the access of parts that end, whether it has started or still waits.
    fn stop_access<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        parts: &'a [EndingPart],
    ) -> PortFuture<'a, ()>;

    /// Settles what is still open of parts that end, so that nothing waits for them, and frees the times they booked.
    fn end_parts<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        parts: &'a [EndingPart],
    ) -> PortFuture<'a, ()>;

    fn store_model_lock<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        lock: &'a veyndo_kernel::binding::ModelLock,
    ) -> PortFuture<'a, ()>;

    /// The agreement behind an order id, `agr_<order id>`, an agreement id or the key it was bound under.
    fn find_agreement<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        reference: &'a str,
    ) -> PortFuture<'a, Option<veyndo_kernel::binding::Agreement>>;

    /// The agreement a metered subscription is billed under: its own, or that of the order it was signed up with.
    fn find_subscription_agreement<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        subscription: &'a str,
    ) -> PortFuture<'a, Option<veyndo_kernel::binding::Agreement>>;

    /// The agreement of an order that did not come through checkout, committed from the order document when missing.
    ///
    /// The document is the order as it was before the event the caller is about to record: what it shows as
    /// captured, refunded, cancelled, shipped or delivered is recorded right away, also when the agreement exists
    /// and lacks it. An order imported as history opens settled. The order row need not exist yet.
    fn ensure_agreement<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a Value,
    ) -> PortFuture<'a, EnsuredAgreement>;

    /// Record a fact about one obligation. `None`: the agreement has no obligation of that type.
    /// An order without an agreement is a conflict; call `ensure_agreement` first.
    fn attest<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        fact: OrderFact<'a>,
    ) -> PortFuture<'a, Option<OrderAttestation>>;

    /// Post a money event of an order as balanced ledger entries, once per key.
    /// An order without an agreement is a conflict; call `ensure_agreement` first.
    fn post_ledger<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        posting: OrderPosting<'a>,
    ) -> PortFuture<'a, OrderPosted>;

    /// The money events posted for an order so far, oldest first. The entry that opened its books is not one of them.
    fn booked_money<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
    ) -> PortFuture<'a, Vec<BookedMoney>>;

    /// Free what an ended order holds, and return how many time windows that nobody uses yet there were.
    /// A window that belongs to a handed over rental stays until the rental comes back. What the order counted against
    /// the limit of a personal agent and the budget of a purchasing unit is given back once.
    fn release_windows<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
    ) -> PortFuture<'a, usize>;

    /// Cancel the obligations of an order that are still open, once per key, and return how many there were.
    /// The money of a cancelled order is a separate `post_ledger`, its windows are a separate `release_windows`.
    fn cancel_open_obligations<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        key: &'a str,
    ) -> PortFuture<'a, usize>;

    fn rebuild_order_projection<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        reference: &'a str,
    ) -> PortFuture<'a, Option<veyndo_kernel::binding::AgreementProjection>>;

    /// Rebuild the agreement and everything it rests on from the kernel history and compare every row.
    fn replay<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        agreement: &'a str,
    ) -> PortFuture<'a, veyndo_kernel::replay::ReplayReport>;
}

static KERNEL: std::sync::OnceLock<Box<dyn OrderKernel>> = std::sync::OnceLock::new();

pub fn install_kernel(provider: Box<dyn OrderKernel>) {
    let _ = KERNEL.set(provider);
}

pub fn kernel() -> veyndo_core::Result<&'static dyn OrderKernel> {
    KERNEL
        .get()
        .map(Box::as_ref)
        .ok_or_else(|| veyndo_core::conflict("Order kernel provider unavailable"))
}
