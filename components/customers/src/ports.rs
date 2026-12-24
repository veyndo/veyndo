//! What the customers component needs from components that depend on it: the cashier guard and priced view of a signed-in cart, and the carts and orders of a buyer.
use serde_json::Value;
use veyndo_core::{PortFuture, RequestContext, Result};
use veyndo_shop::types::cart::StoredCart;

pub trait SignIn: Send + Sync {
    /// Refuses a cart that belongs to a POS register or another cashier.
    fn cashier(&self, h: &RequestContext, cart: &StoredCart) -> Result<()>;
    /// The priced cart as the storefront receives it.
    fn view<'a>(&'a self, cart: &'a StoredCart) -> PortFuture<'a, Value>;
}

/// The account whose person is being removed: the ID that stays and the address that goes.
#[derive(Clone, Copy)]
pub struct Erased<'a> {
    pub id: &'a str,
    pub email: &'a str,
}

/// What an erasure of a guest found: the orders that stay and the number of their carts.
#[derive(Debug, Default)]
pub struct Forgotten {
    pub orders: Vec<String>,
    pub carts: usize,
}

/// What a customer's order metrics, guest contacts, buyer sign-in and erasure need from the components above the customers component.
pub trait Purchases: Send + Sync {
    /// The cart of a context token under an update lock.
    fn lock_cart<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        t: &'a str,
        token: &'a str,
    ) -> PortFuture<'a, StoredCart>;
    /// Binds the cart document to the account and rotates its context token.
    fn bind_cart<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        id: &'a str,
        data: &'a Value,
        token: &'a str,
    ) -> PortFuture<'a, ()>;
    /// Detaches the open carts of an email from its account and rotates their tokens with `salt`.
    fn detach_carts<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        t: &'a str,
        email: &'a str,
        salt: &'a str,
    ) -> PortFuture<'a, ()>;
    /// Locks every cart of the account. A purchase and a sign-in take the cart before the account; so does an erasure.
    fn hold_carts<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        t: &'a str,
        person: Erased<'a>,
    ) -> PortFuture<'a, ()>;
    /// Removes the person from what the components above keep about an account: contact data and choices of its carts,
    /// reviews, observations, company memberships with their quotes and approvals, saved payment methods and the change
    /// history. Refuses while a subscription runs.
    fn forget<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        t: &'a str,
        person: Erased<'a>,
    ) -> PortFuture<'a, ()>;
    /// Removes a guest, who is known by their address only, from what the components above keep: contact data and
    /// choices of their carts, reviews, observations, provider answers and events. The orders stay and are returned.
    fn forget_guest<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        t: &'a str,
        email: &'a str,
    ) -> PortFuture<'a, Forgotten>;
    /// Count, total amount and latest date of the orders bound to the account ID.
    fn order_totals<'a>(
        &'a self,
        t: &'a str,
        customer: Option<&'a str>,
    ) -> PortFuture<'a, crate::store::customers::OrderTotals>;
    /// The newest guest order of an email: its snapshot and creation time.
    fn latest_guest_order<'a>(
        &'a self,
        t: &'a str,
        email: &'a str,
    ) -> PortFuture<'a, Option<(Value, String)>>;
}

static PURCHASES: std::sync::OnceLock<std::sync::Arc<dyn Purchases>> = std::sync::OnceLock::new();

/// Registers the server's carts and orders at startup; the first registration wins.
pub fn register_purchases(purchases: std::sync::Arc<dyn Purchases>) {
    let _ = PURCHASES.set(purchases);
}

/// The registered carts and orders; before registration every call fails.
pub fn purchases() -> Result<&'static dyn Purchases> {
    PURCHASES.get().map(|p| &**p).ok_or_else(|| {
        veyndo_core::Error(
            veyndo_core::StatusCode::SERVICE_UNAVAILABLE,
            "Carts and orders are unavailable".into(),
        )
    })
}
