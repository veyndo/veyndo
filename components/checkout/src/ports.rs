//! What checkout needs from the server: records of components that build on checkout, cart products, provider payment methods, app hooks and configurations, the cashier, the built-in payment provider and the agent run fence.
mod fulfilment;
pub(crate) mod payments;
pub(crate) use fulfilment::without_promotions;
pub use fulfilment::{Downloads, Pricing, Promotions, Stock};
pub use payments::PurchasePayments;
use serde_json::Value;
use veyndo_core::{PortFuture, RequestContext, Result};
use veyndo_pricing::catalog::Product;
use veyndo_pricing::domain::cart::Item;
use veyndo_shop::Settings;
use veyndo_shop::types::cart::StoredCart;

/// Shared, revision-checked checkout for an operator acting on behalf of a customer.
/// Cashier devices, receipts and register permissions belong to the separate register adapter.
pub trait AssistedCheckout: Send + Sync {
    /// The cart of the request after its guards, its priced view and revision-checked line replacement.
    fn carts(&self) -> &dyn veyndo_shop::ports::Carts;
    /// The server side of a cart quote, for the checkout options of an assisted order.
    fn quotes(&self) -> &dyn Quotes;
    /// One currency capability (`currency.list`, `currency.select`) on the request.
    fn currency<'a>(
        &'a self,
        h: &'a RequestContext,
        name: &'a str,
        v: &'a Value,
    ) -> PortFuture<'a, Value>;
    /// Changes the checkout selection of the request's cart under its revision.
    fn select<'a>(&'a self, h: &'a RequestContext, v: Value) -> PortFuture<'a, Value>;
    /// Places the order of the request's cart with the reviewed revision and total.
    fn checkout<'a>(&'a self, h: &'a RequestContext, key: &'a str) -> PortFuture<'a, Value>;
}

/// The server side of a cart quote; the native calculation itself stays in this component.
pub trait Quotes: Send + Sync {
    fn promotions(&self) -> Option<&dyn Promotions>;
    /// The products of the cart lines, translated along the language chain.
    fn products<'a>(
        &'a self,
        tenant: &'a str,
        chain: &'a [String],
        items: &'a [Item],
    ) -> PortFuture<'a, Vec<Product>>;
    /// The settings with only the payment methods the installed providers admit for the currency, plus the PayPal environment.
    fn methods<'a>(
        &'a self,
        tenant: &'a str,
        channel: &'a str,
        currency: &'a str,
        settings: Settings,
    ) -> PortFuture<'a, (Settings, Option<String>)>;
    /// The provider and method pairs the installed payment providers offer for the currency.
    fn available<'a>(
        &'a self,
        tenant: &'a str,
        channel: &'a str,
        currency: &'a str,
    ) -> PortFuture<'a, std::collections::HashSet<(String, String)>>;
    /// App commerce hooks on the previewed cart, then the cashier discount on the stored cart.
    fn adjust<'a>(
        &'a self,
        cart: &'a StoredCart,
        preview: &'a StoredCart,
        products: &'a [Product],
        quote: Value,
        settings: &'a Settings,
        revision: i64,
    ) -> PortFuture<'a, Value>;
}

/// What a cart edit needs from the server around the native revision check: app configurations, protocol consent and the agent run fence.
pub trait CartEdits: Send + Sync {
    /// The priced cart as the storefront receives it.
    fn view<'a>(&'a self, cart: &'a StoredCart) -> PortFuture<'a, Value>;
    /// The products of the cart lines, which tell whether anything of the cart travels.
    fn products<'a>(&'a self, cart: &'a StoredCart) -> PortFuture<'a, Vec<Product>>;
    /// Applies the edit's app configuration selections to the candidate before it is priced.
    fn configure<'a>(&'a self, cart: &'a mut StoredCart) -> PortFuture<'a, ()>;
    /// Checks the configurations under the cart lock, before the new revision is written.
    fn locked<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        cart: &'a StoredCart,
    ) -> PortFuture<'a, ()>;
    /// Configuration events, consent and the agent run fence, in the transaction that wrote the revision. `removed` names
    /// the offer subjects no line of the cart has any more.
    fn committed<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        cart: &'a StoredCart,
        removed: &'a [String],
    ) -> PortFuture<'a, ()>;
}

/// One cart line set priced under the purchase locks, as the server-side adjustments receive it.
pub struct LockedQuote<'a> {
    pub cart: &'a StoredCart,
    pub products: &'a [Product],
    pub settings: &'a Settings,
    pub revision: i64,
}

/// Records of components that build on checkout, read or written on the purchase connection.
pub trait PurchaseRecords: Send + Sync {
    fn payments(&self) -> Option<&dyn PurchasePayments>;
    fn promotions(&self) -> Option<&dyn Promotions>;
    fn stock(&self) -> &dyn Stock;
    fn downloads(&self) -> &dyn Downloads;
    /// The tenant's business policy module digest, share-locked for the purchase sandbox.
    fn policy_digest<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
    ) -> PortFuture<'a, String>;
}

/// What the purchase transaction needs from the server: app sandboxes and hooks, the cashier, payment providers and the agent run fence.
pub trait Purchase: PurchaseRecords + Send + Sync {
    /// App configuration modules, commerce hooks and, for a business cart, the tenant policy, prepared before any lock.
    type Prepared: Send + Sync;
    /// Prepares the app modules of the admitted cart.
    fn prepare<'a>(
        &'a self,
        cart: &'a StoredCart,
        business: bool,
    ) -> PortFuture<'a, Self::Prepared>;
    /// The cashier's register checks of a POS purchase under the locks.
    fn register_locked<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        h: &'a RequestContext,
        cart: &'a StoredCart,
    ) -> PortFuture<'a, ()>;
    /// Checks the cart's app configurations against the prepared modules.
    fn configurations_locked<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        cart: &'a StoredCart,
        prepared: &'a Self::Prepared,
    ) -> PortFuture<'a, ()>;
    /// App commerce hooks, then the cashier discount, on the locked quote.
    fn adjust_locked<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        locked: LockedQuote<'a>,
        quote: Value,
        prepared: &'a Self::Prepared,
    ) -> PortFuture<'a, Value>;
    /// The prepared tenant policy approves a business purchase at the current extension digest.
    fn approve(&self, prepared: &Self::Prepared, digest: &str, minor: i64) -> Result<()>;
    /// The cash tender and settlement rules of a POS purchase.
    fn settlement(
        &self,
        h: &RequestContext,
        cart: &StoredCart,
        quote: &Value,
        settings: &Settings,
        minor: i64,
    ) -> Result<()>;
    /// Binds the order to the native lifecycle of its apps.
    fn bind_order<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        tenant: &'a str,
        order: &'a mut Value,
    ) -> PortFuture<'a, ()>;
    /// The cashier's settlement annotation of a POS order.
    fn settle<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        h: &'a RequestContext,
        cart: &'a StoredCart,
        order: &'a mut Value,
    ) -> PortFuture<'a, ()>;
    /// Joins the commit to a running agent run, or does nothing outside one.
    fn fence<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
    ) -> PortFuture<'a, ()>;
}

pub(crate) mod procurement;
pub use procurement::{
    CompanyPurchase, Procurement, guard_conn as guard_company_cart, install_procurement,
};

/// Look up the active buyer under the same shared locks as session admission.
pub trait BuyerSessions: Send + Sync {
    fn session_customer<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        digest: &'a str,
    ) -> PortFuture<'a, Option<String>>;
}
static SESSIONS: std::sync::OnceLock<Box<dyn BuyerSessions>> = std::sync::OnceLock::new();

pub fn install_sessions(sessions: Box<dyn BuyerSessions>) {
    let _ = SESSIONS.set(sessions);
}

pub async fn identity(conn: &mut sqlx::PgConnection, h: &RequestContext) -> Result<String> {
    use veyndo_core::shop_scope::{session_buyer, session_digest, tenant};
    let digest = session_digest(h)?;
    let sessions = SESSIONS.get().ok_or(veyndo_core::Error(
        veyndo_core::StatusCode::INTERNAL_SERVER_ERROR,
        "Checkout buyer sessions are unavailable".into(),
    ))?;
    let customer = sessions
        .session_customer(conn, &tenant(h)?, &digest)
        .await?;
    session_buyer(h, customer)
}

mod policy;
pub use policy::{CheckoutPolicy, install_policy};
pub(crate) use policy::{offer_terms, policy, validate_condition};
mod accounts;
pub(crate) use accounts::accounts;
pub use accounts::{BuyerAccounts, BuyerSnapshot, CartDefaults, SelectedBuyer, install_accounts};

/// Shipping operations are supplied by the selected provider.
pub trait DeliveryCalendar: Send + Sync {
    fn window<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        min: i32,
        max: i32,
    ) -> veyndo_core::PortFuture<'a, (String, String)>;
}
static CALENDAR: std::sync::OnceLock<Box<dyn DeliveryCalendar>> = std::sync::OnceLock::new();
pub fn install_calendar(provider: Box<dyn DeliveryCalendar>) {
    let _ = CALENDAR.set(provider);
}
pub(crate) fn calendar() -> veyndo_core::Result<&'static dyn DeliveryCalendar> {
    CALENDAR
        .get()
        .map(Box::as_ref)
        .ok_or_else(|| veyndo_core::conflict("Delivery calendar unavailable"))
}
#[test]
fn missing_calendar_provider_refuses_shipping() {
    assert!(calendar().is_err());
}
