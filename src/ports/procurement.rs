//! Install the company purchasing adapter when supported by this process.
#[cfg(feature = "b2b")]
use serde_json::Value;
use sqlx::PgConnection;
#[cfg(feature = "b2b")]
use veyndo_b2b::{
    service::quote_contract,
    store::{access, purchase},
};
#[cfg(feature = "b2b")]
use veyndo_checkout::ports::{CompanyPurchase, Procurement};
use veyndo_core::{PortFuture, RequestContext, State, bad};
#[cfg(feature = "b2b")]
use veyndo_pricing::catalog::Product;
#[cfg(feature = "b2b")]
use veyndo_shop::types::cart::{BusinessContext, StoredCart};
#[cfg(feature = "b2b")]
use veyndo_shop::types::settings::Payment;

pub(super) struct Companies;

#[cfg(feature = "b2b")]
impl Procurement for Companies {
    fn available(&self, tenant: &str, request: Option<&RequestContext>) -> bool {
        crate::project::module_for_shop(tenant, "b2b")
            && request.is_none_or(|h| crate::project::module_available(h, "b2b"))
    }

    fn lock_unit<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        cart: &'a StoredCart,
    ) -> PortFuture<'a, ()> {
        Box::pin(purchase::lock_unit(conn, cart))
    }

    fn guard<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        request: &'a RequestContext,
        cart: &'a StoredCart,
    ) -> PortFuture<'a, Option<String>> {
        Box::pin(async move {
            let policy = access::guard_conn(conn, request, cart)
                .await?
                .ok_or(bad("Company context required"))?;
            let context = cart
                .data
                .b2b
                .as_ref()
                .ok_or(bad("Company context required"))?;
            Ok(policy
                .unit
                .restricted_catalog
                .then(|| context.unit_id.clone()))
        })
    }

    fn prices<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        cart: &'a StoredCart,
        products: &'a mut [Product],
    ) -> PortFuture<'a, ()> {
        Box::pin(quote_contract::prices(conn, cart, products))
    }

    fn payment_terms<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        cart: &'a StoredCart,
        methods: &'a mut [Payment],
    ) -> PortFuture<'a, ()> {
        Box::pin(purchase::payment_terms(conn, cart, methods))
    }

    fn preview<'a>(
        &'a self,
        state: &'a State,
        cart: &'a StoredCart,
        quote: &'a mut Value,
    ) -> PortFuture<'a, ()> {
        Box::pin(purchase::preview(state, cart, quote))
    }

    fn check_locked<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        request: &'a RequestContext,
        cart: &'a StoredCart,
        quote: &'a Value,
        total: u64,
    ) -> PortFuture<'a, Box<dyn CompanyPurchase>> {
        Box::pin(async move {
            let admitted = purchase::check_locked(conn, request, cart, quote, total)
                .await?
                .ok_or(bad("Company context required"))?;
            Ok(Box::new(Admitted(admitted)) as Box<dyn CompanyPurchase>)
        })
    }
}

#[cfg(feature = "b2b")]
struct Admitted(purchase::Purchase);

#[cfg(feature = "b2b")]
impl CompanyPurchase for Admitted {
    fn company_id(&self) -> &str {
        &self.0.company_id
    }
    fn context(&self) -> &BusinessContext {
        &self.0.context
    }
    fn approval(&self) -> Option<&str> {
        self.0.approval.as_deref()
    }
    fn record<'a>(
        self: Box<Self>,
        conn: &'a mut PgConnection,
        cart: &'a StoredCart,
        id: &'a str,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            purchase::record(conn, cart, id, Some(&self.0)).await?;
            quote_contract::consume(conn, cart, id).await
        })
    }
}

#[cfg(feature = "b2b")]
impl veyndo_orders::ports::PurchaseBudgets for Companies {
    fn release<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        h: &'a RequestContext,
        tenant: &'a str,
        order: &'a str,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            crate::project::require(h, "b2b")?;
            purchase::release_budget(conn, tenant, order).await
        })
    }
}

/// A disabled tenant has no company catalog. A saved company context must still fail closed.
async fn catalog_enabled(a: &State, h: &RequestContext) -> veyndo_core::Result<bool> {
    use veyndo_core::shop_scope::{header, tenant};
    if crate::project::module_available(h, "b2b") {
        return Ok(true);
    }
    if let Some(token) = header(h, "sw-context-token")
        && let Some(cart) =
            veyndo_checkout::store::procurement_carts::by_token(a, &tenant(h)?, token).await?
        && cart.into_cart()?.data.b2b.is_some()
    {
        crate::project::require(h, "b2b")?;
    }
    Ok(false)
}

impl veyndo_marketing::ports::CompanyCatalog for Companies {
    fn admit<'a>(
        &'a self,
        a: &'a State,
        h: &'a RequestContext,
        ids: &'a [String],
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            if catalog_enabled(a, h).await? {
                crate::b2b::catalog::admit(a, h, ids).await?;
            }
            Ok(())
        })
    }
    fn scope<'a>(&'a self, a: &'a State, h: &'a RequestContext) -> PortFuture<'a, Option<String>> {
        Box::pin(async move {
            if catalog_enabled(a, h).await? {
                crate::b2b::catalog::scope(a, h).await
            } else {
                Ok(None)
            }
        })
    }
    fn listed<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        unit: &'a str,
    ) -> PortFuture<'a, Vec<String>> {
        Box::pin(async move {
            if !crate::project::module_for_shop(tenant, "b2b") {
                return Err(bad("Company catalog is unavailable"));
            }
            crate::b2b::catalog::listed(conn, tenant, unit).await
        })
    }
}
