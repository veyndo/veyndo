//! The purchase records of components that build on checkout: the business policy digest (apps), promotions, inventory and entitlements, on the purchase connection.
use crate::checkout::purchase::Server;
use veyndo_checkout::ports::PurchaseRecords;
use veyndo_core::PortFuture;

impl PurchaseRecords for Server<'_> {
    fn payments(&self, tenant: &str) -> Option<&dyn veyndo_checkout::ports::PurchasePayments> {
        crate::project::module_for_shop(tenant, "payments").then_some(self)
    }
    fn stock(&self) -> &dyn veyndo_checkout::ports::Stock {
        &super::inventory::Inventory
    }
    fn downloads(&self) -> &dyn veyndo_checkout::ports::Downloads {
        &Entitlements
    }
    fn promotions(&self, tenant: &str) -> Option<&dyn veyndo_checkout::ports::Promotions> {
        offers(tenant)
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
        if !crate::project::module_for_shop(tenant, "customers") {
            return Box::pin(async { Ok(None) });
        }
        Box::pin(
            veyndo_customers::store::procurement_accounts::session_customer(conn, tenant, digest),
        )
    }
}

struct Offers;

/// Resolve the same provider for both previews and the locked purchase.
pub(crate) fn offers(tenant: &str) -> Option<&'static dyn veyndo_checkout::ports::Promotions> {
    crate::project::module_for_shop(tenant, "marketing").then_some(&Offers)
}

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
        if products.is_empty() {
            return Box::pin(async { Ok(()) });
        }
        if !crate::project::module_for_shop(tenant, "catalog") {
            return Box::pin(async {
                Err(veyndo_core::conflict(
                    "Product entitlements require a catalog",
                ))
            });
        }
        Box::pin(veyndo_catalog::store::order_downloads::grant(
            conn, tenant, products, order,
        ))
    }
}
