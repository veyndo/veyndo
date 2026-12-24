//! What the shop needs from components that depend on it: the guarded cart of a buyer, the cross-component settings guards and the customers, orders, apps and rules its operator and settings views read.
use crate::types::cart::StoredCart;
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{PortFuture, RequestContext};
use veyndo_pricing::domain::cart::Item;

pub trait Carts: Send + Sync {
    /// The cart of the request after the POS, company and sales channel guards.
    fn load<'a>(&'a self, h: &'a RequestContext) -> PortFuture<'a, StoredCart>;
    /// The priced cart as the storefront receives it.
    fn view<'a>(&'a self, cart: &'a StoredCart) -> PortFuture<'a, Value>;
    /// Admits a cart row the caller locked itself: the cashier, sales channel and company guards on that connection.
    fn admit<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        h: &'a RequestContext,
        cart: &'a StoredCart,
    ) -> PortFuture<'a, ()>;
    /// Replaces the lines of the request's cart when the expected revision still holds.
    fn replace<'a>(
        &'a self,
        h: &'a RequestContext,
        items: Vec<Item>,
        expected: Option<i64>,
    ) -> PortFuture<'a, StoredCart>;
}

/// Independent namespaces for method identifiers in shop settings.
#[derive(Clone, Copy)]
pub enum MethodArea {
    Shipping,
    Payments,
}

/// What settings writes need from components that depend on the shop: rule conditions, payment capture configuration, the marketing configuration lock, app lifecycle locales, published business models and the documents that refer to a removed currency or method.
pub trait SettingsGuards: veyndo_pricing::ports::References {
    /// Check references to the removed method under the settings write lock.
    fn can_remove_method<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        area: MethodArea,
        id: &'a str,
        channel: Option<&'a str>,
    ) -> PortFuture<'a, bool>;
    /// Checks one rule condition of the native rule engine.
    fn condition(&self, v: &Value) -> veyndo_core::Result<()>;
    /// Takes the marketing configuration lock that orders settings with rules, flows and promotions.
    fn lock<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
    ) -> PortFuture<'a, ()>;
    /// Checks the payment capture configuration of resolved settings, and that a cart can answer the rules they name.
    fn capture<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        settings: &'a crate::Settings,
    ) -> PortFuture<'a, ()>;
    /// Puts newly named versions of business models on sale. Refuses one that neither the shop's published definitions nor this release declare.
    fn business_models<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        t: &'a str,
        models: &'a [crate::types::settings::BusinessModelRef],
    ) -> PortFuture<'a, ()>;
    /// Refuses a main language that an active app lifecycle does not support.
    fn locale<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        locale: &'a str,
    ) -> PortFuture<'a, ()>;
}

/// The state settings handlers run with: the shared state and the server's guards.
#[derive(Clone)]
pub struct SettingsHost {
    /// Database pool and HTTP client.
    pub core: veyndo_core::State,
    /// The cross-component checks of a settings write.
    pub guards: std::sync::Arc<dyn SettingsGuards>,
}

/// What one shop holds in the components above the shop, for the operator shop list.
#[derive(Default, Clone, Copy)]
pub struct Activity {
    pub customers: i64,
    pub orders: i64,
    pub apps: i64,
    pub sources: i64,
}

/// What the operator views, the settings view and the settings guards read from components that depend on the shop: customers, orders, apps, rules, flows, promotions and carts.
/// The review of a withdrawal, carried over to the order the reviewer matched it with.
#[derive(Clone, Copy, Debug)]
pub struct WithdrawalReview<'a> {
    pub request: &'a str,
    /// The order number or id the reviewer named.
    pub order_reference: &'a str,
    pub state: &'a str,
    pub reviewer: &'a str,
    /// The withdrawn pieces by article; without any the withdrawal covers everything that is left of the order.
    pub positions: &'a [(String, u64)],
    /// Whether the goods that had left are back already.
    pub goods_received: bool,
}

/// The order a withdrawal belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WithdrawnOrder {
    pub id: String,
    pub number: String,
}

pub trait Dependants: Send + Sync {
    /// Records the review of a withdrawal on its order in the caller's transaction: an accepted one keeps the goods
    /// that did not leave, opens the return and refund of what was delivered and paid, and cancels an order nothing is
    /// left of. An unknown order is refused.
    fn review_withdrawal<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        h: &'a RequestContext,
        tenant: &'a str,
        review: WithdrawalReview<'a>,
    ) -> PortFuture<'a, WithdrawnOrder>;
    /// Customers of all shops outside `excluded`, on the caller's connection.
    fn customers_outside<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        excluded: &'a [String],
    ) -> PortFuture<'a, i64>;
    /// Orders of the last `days` days of all shops outside `excluded`, on the caller's connection.
    fn orders_outside<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        days: i64,
        excluded: &'a [String],
    ) -> PortFuture<'a, i64>;
    /// The amounts per currency of all shops outside `excluded`, or of `tenant`, for a window of `days`.
    fn amounts<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        days: i64,
        tenant: Option<&'a str>,
        excluded: &'a [String],
    ) -> PortFuture<'a, Vec<crate::store::operator_metrics::Amounts>>;
    /// Customers, orders of the last `days` days, active apps and evidence sources per shop among `tenants`.
    fn activity<'a>(
        &'a self,
        tenants: &'a [String],
        days: i64,
    ) -> PortFuture<'a, std::collections::HashMap<String, Activity>>;
    /// The orders of a shop per day for the last `days` days, oldest first.
    fn timeline<'a>(
        &'a self,
        tenant: &'a str,
        days: i64,
    ) -> PortFuture<'a, Vec<crate::store::operator_metrics::Day>>;
    /// The newest thirty order documents without their cart token.
    fn recent_orders<'a>(&'a self, tenant: &'a str) -> PortFuture<'a, Vec<Value>>;
    /// The validated business identity of a shop's receipts.
    fn receipt_identity<'a>(&'a self, tenant: &'a str) -> PortFuture<'a, Option<Value>>;
    /// Locks a cart of the shop until the transaction ends; an unknown cart is an error.
    fn lock_cart<'a>(
        &'a self,
        tx: &'a mut PgConnection,
        tenant: &'a str,
        id: &'a str,
    ) -> PortFuture<'a, ()>;
    /// Whether a customer of the shop belongs to a group outside `groups`.
    fn customers_outside_groups<'a>(
        &'a self,
        tx: &'a mut PgConnection,
        tenant: &'a str,
        groups: &'a [String],
    ) -> PortFuture<'a, bool>;
    /// The rule conditions, flow definitions and promotion definitions of the shop.
    fn marketing_documents<'a>(
        &'a self,
        tx: &'a mut PgConnection,
        tenant: &'a str,
    ) -> PortFuture<'a, Vec<Value>>;
}

static DEPENDANTS: std::sync::OnceLock<std::sync::Arc<dyn Dependants>> = std::sync::OnceLock::new();

/// Registers the server's dependants at startup; the first registration wins.
pub fn register_dependants(dependants: std::sync::Arc<dyn Dependants>) {
    let _ = DEPENDANTS.set(dependants);
}

/// The registered dependants; before registration every call fails.
pub fn dependants() -> veyndo_core::Result<&'static dyn Dependants> {
    DEPENDANTS.get().map(|d| &**d).ok_or_else(|| {
        veyndo_core::Error(
            veyndo_core::StatusCode::SERVICE_UNAVAILABLE,
            "Customers, orders, apps and rules are unavailable".into(),
        )
    })
}
