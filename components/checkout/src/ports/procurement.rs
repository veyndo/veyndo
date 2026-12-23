//! The checkout owns the transaction. An installed provider owns company policy and budget.
use serde_json::Value;
use sqlx::PgConnection;
use std::sync::OnceLock;
use veyndo_core::{Error, PortFuture, RequestContext, Result, State, StatusCode};
use veyndo_pricing::catalog::Product;
use veyndo_shop::types::cart::{BusinessContext, StoredCart};
use veyndo_shop::types::settings::Payment;

/// A reviewed purchase is consumed once, on the connection that admitted it.
pub trait CompanyPurchase: Send + Sync {
    fn company_id(&self) -> &str;
    fn context(&self) -> &BusinessContext;
    fn approval(&self) -> Option<&str>;
    fn record<'a>(
        self: Box<Self>,
        conn: &'a mut PgConnection,
        cart: &'a StoredCart,
        id: &'a str,
    ) -> PortFuture<'a, ()>;
}

pub trait Procurement: Send + Sync {
    fn available(&self, tenant: &str, request: Option<&RequestContext>) -> bool;
    fn lock_unit<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        cart: &'a StoredCart,
    ) -> PortFuture<'a, ()>;
    /// Returns the unit whose private catalog restricts this cart, if any.
    fn guard<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        request: &'a RequestContext,
        cart: &'a StoredCart,
    ) -> PortFuture<'a, Option<String>>;
    fn prices<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        cart: &'a StoredCart,
        products: &'a mut [Product],
    ) -> PortFuture<'a, ()>;
    /// Puts the payment term agreed with the company in place of the one each method grants.
    fn payment_terms<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        cart: &'a StoredCart,
        methods: &'a mut [Payment],
    ) -> PortFuture<'a, ()>;
    fn preview<'a>(
        &'a self,
        state: &'a State,
        cart: &'a StoredCart,
        quote: &'a mut Value,
    ) -> PortFuture<'a, ()>;
    fn check_locked<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        request: &'a RequestContext,
        cart: &'a StoredCart,
        quote: &'a Value,
        total: u64,
    ) -> PortFuture<'a, Box<dyn CompanyPurchase>>;
}

static PROVIDER: OnceLock<Box<dyn Procurement>> = OnceLock::new();

pub fn install_procurement(provider: Box<dyn Procurement>) {
    let _ = PROVIDER.set(provider);
}

// No provider lookup or database access on the ordinary path. An outstanding company
// commitment can never fall back to an ordinary purchase if the provider is missing.
fn select<'a>(
    has_context: bool,
    provider: impl FnOnce() -> Option<&'a dyn Procurement>,
) -> Result<Option<&'a dyn Procurement>> {
    if !has_context {
        return Ok(None);
    }
    provider().map(Some).ok_or(Error(
        StatusCode::FORBIDDEN,
        "Company purchasing is not installed for this project".into(),
    ))
}

pub(crate) fn for_cart(
    cart: &StoredCart,
    request: Option<&RequestContext>,
) -> Result<Option<&'static dyn Procurement>> {
    select(cart.data.b2b.is_some(), || {
        PROVIDER
            .get()
            .map(Box::as_ref)
            .filter(|p| p.available(&cart.tenant, request))
    })
}

pub async fn guard_conn(
    conn: &mut PgConnection,
    request: &RequestContext,
    cart: &StoredCart,
) -> Result<()> {
    if let Some(port) = for_cart(cart, Some(request))? {
        port.guard(conn, request, cart).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::select;
    #[test]
    fn ordinary_carts_skip_the_provider_and_company_carts_cannot_fall_back() {
        assert!(
            select(false, || panic!("unexpected lookup"))
                .unwrap()
                .is_none()
        );
        assert!(select(true, || None).is_err());
    }
}
