//! The purchase records of components that build on checkout: the business policy digest (apps) and the funding buyer of a payment (customers for payments), on the purchase connection.
use crate::checkout::purchase::Server;
use veyndo_checkout::ports::PurchaseRecords;
use veyndo_core::PortFuture;

impl PurchaseRecords for Server<'_> {
    fn stock(&self) -> &dyn veyndo_checkout::ports::Stock {
        &super::inventory::Inventory
    }
    fn downloads(&self) -> &dyn veyndo_checkout::ports::Downloads {
        &Entitlements
    }
    fn promotions(&self) -> Option<&dyn veyndo_checkout::ports::Promotions> {
        Some(&Offers)
    }
    fn policy_digest<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
    ) -> PortFuture<'a, String> {
        Box::pin(veyndo_app_platform::store::policy_lock::locked_digest(
            conn, tenant,
        ))
    }
}

impl veyndo_payments::ports::Buyers for Server<'_> {
    fn session_customer<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        digest: &'a str,
    ) -> PortFuture<'a, Option<String>> {
        Box::pin(
            veyndo_customers::store::purchase_customers::session_customer(conn, tenant, digest),
        )
    }
}

pub(super) struct Sessions;
impl veyndo_checkout::ports::BuyerSessions for Sessions {
    fn session_customer<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        digest: &'a str,
    ) -> PortFuture<'a, Option<String>> {
        Box::pin(
            veyndo_customers::store::procurement_accounts::session_customer(conn, tenant, digest),
        )
    }
}

pub(crate) struct Offers;

impl veyndo_checkout::ports::Promotions for Offers {
    fn quote<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        cart: &'a veyndo_shop::types::cart::StoredCart,
        quote: serde_json::Value,
        mode: veyndo_checkout::ports::Pricing,
    ) -> PortFuture<'a, serde_json::Value> {
        use veyndo_checkout::ports::Pricing;
        use veyndo_marketing::store::promotions;
        let mode = match mode {
            Pricing::Preview => promotions::Pricing::Preview,
            Pricing::Purchase => promotions::Pricing::Purchase,
        };
        Box::pin(promotions::promote(conn, cart, quote, mode))
    }
    fn record<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        order: &'a str,
        quote: &'a serde_json::Value,
    ) -> PortFuture<'a, ()> {
        Box::pin(veyndo_marketing::store::promotions::record_uses(
            conn, tenant, order, quote,
        ))
    }
}

struct Entitlements;

impl veyndo_checkout::ports::Downloads for Entitlements {
    fn grant<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        products: &'a [String],
        order: &'a str,
    ) -> PortFuture<'a, ()> {
        Box::pin(veyndo_catalog::store::order_downloads::grant(
            conn, tenant, products, order,
        ))
    }
}
