//! The purchase records of components that build on checkout: the business policy digest (apps), promotions, inventory and entitlements, on the purchase connection.
use crate::checkout::purchase::Server;
use veyndo_checkout::ports::PurchaseRecords;
use veyndo_core::PortFuture;

impl PurchaseRecords for Server<'_> {
    fn payments(&self) -> Option<&dyn veyndo_checkout::ports::PurchasePayments> {
        Some(self)
    }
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

pub(crate) struct OrderCartAdapter;

impl veyndo_orders::ports::OrderCarts for OrderCartAdapter {
    fn insert_completed<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        id: &'a str,
        tenant: &'a str,
        token: &'a str,
        cart: &'a serde_json::Value,
    ) -> PortFuture<'a, ()> {
        Box::pin(veyndo_checkout::store::app_carts::insert_completed(
            conn, id, tenant, token, cart,
        ))
    }
    fn mirror_order_if_not_compact<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        cart: &'a str,
        order: &'a serde_json::Value,
    ) -> PortFuture<'a, ()> {
        Box::pin(
            veyndo_checkout::store::order_snapshot::mirror_if_not_compact(
                conn, tenant, cart, order,
            ),
        )
    }
    fn custom<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        cart: &'a str,
    ) -> PortFuture<'a, Option<serde_json::Value>> {
        Box::pin(veyndo_checkout::store::order_snapshot::custom(
            conn, tenant, cart,
        ))
    }
    fn email_of<'a>(
        &'a self,
        a: &'a veyndo_core::State,
        tenant: &'a str,
        cart: &'a str,
    ) -> PortFuture<'a, Option<String>> {
        Box::pin(veyndo_checkout::store::order_snapshot::email_of(
            a, tenant, cart,
        ))
    }
    fn emails_of<'a>(
        &'a self,
        a: &'a veyndo_core::State,
        tenant: &'a str,
        carts: &'a [String],
    ) -> PortFuture<'a, Vec<(String, Option<String>)>> {
        Box::pin(veyndo_checkout::store::order_snapshot::emails_of(
            a, tenant, carts,
        ))
    }
    fn ids_matching_email<'a>(
        &'a self,
        a: &'a veyndo_core::State,
        tenant: &'a str,
        text: &'a str,
    ) -> PortFuture<'a, Vec<String>> {
        Box::pin(veyndo_checkout::store::order_snapshot::ids_matching_email(
            a, tenant, text,
        ))
    }
    fn ids_in_sales_channel<'a>(
        &'a self,
        a: &'a veyndo_core::State,
        tenant: &'a str,
        channel: &'a str,
    ) -> PortFuture<'a, Vec<String>> {
        Box::pin(veyndo_checkout::store::order_snapshot::ids_in_sales_channel(a, tenant, channel))
    }
    fn count_in_channel<'a>(
        &'a self,
        tx: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        carts: &'a [String],
        channel: &'a str,
    ) -> PortFuture<'a, i64> {
        Box::pin(veyndo_checkout::store::order_snapshot::count_in_channel(
            tx, tenant, carts, channel,
        ))
    }
    fn is_storefront_guest_token<'a>(
        &'a self,
        a: &'a veyndo_core::State,
        tenant: &'a str,
        cart: &'a str,
        token: &'a str,
    ) -> PortFuture<'a, bool> {
        Box::pin(
            veyndo_checkout::store::order_snapshot::is_storefront_guest_token(
                a, tenant, cart, token,
            ),
        )
    }
}
