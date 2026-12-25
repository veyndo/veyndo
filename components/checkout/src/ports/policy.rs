//! Admission and rule checks required by checkout. Locked reads must use the caller's connection.
use serde_json::Value;
use sqlx::PgConnection;
use std::sync::OnceLock;
use veyndo_core::conflict;
use veyndo_core::{PortFuture, RequestContext, Result, State};
use veyndo_orders::domain::sold_parts::OfferTerms;
use veyndo_pricing::catalog::Product;
use veyndo_shop::types::cart::{Item, StoredCart};
pub trait CheckoutPolicy: Send + Sync {
    fn channel<'a>(
        &'a self,
        a: &'a State,
        h: &'a RequestContext,
        id: &'a str,
        locale: &'a str,
    ) -> PortFuture<'a, ()>;
    fn admit_product<'a>(
        &'a self,
        a: &'a State,
        h: &'a RequestContext,
        id: &'a str,
    ) -> PortFuture<'a, ()>;
    /// Refuses a cart that got a line or more of one and does not fit together, for example an offer that is ordered on its
    /// own beside other articles. `stored` are the lines before the edit, `items` the ones after it. An edit that only takes
    /// something out passes.
    fn admit_lines<'a>(
        &'a self,
        a: &'a State,
        tenant: &'a str,
        stored: &'a [Item],
        items: &'a [Item],
    ) -> PortFuture<'a, ()>;
    /// What the shop calls the offers these lines buy, in the language of the cart and otherwise in its main language, and what
    /// usage of their counted lines costs. An offer without a name and a line without a tariff are left out.
    fn offer_terms<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        items: &'a [Item],
        locale: &'a str,
        main: &'a str,
    ) -> PortFuture<'a, OfferTerms>;
    fn catalog_scope<'a>(
        &'a self,
        a: &'a State,
        h: &'a RequestContext,
    ) -> PortFuture<'a, Option<Vec<String>>>;
    fn filter_channel<'a>(
        &'a self,
        a: &'a State,
        h: &'a RequestContext,
        ps: Vec<Product>,
    ) -> PortFuture<'a, Vec<Product>>;
    fn share_document<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        channel: &'a str,
    ) -> PortFuture<'a, Option<Value>>;
    fn share_open<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        channel: &'a str,
    ) -> PortFuture<'a, Option<bool>>;
    fn product_selection<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        channel: &'a str,
    ) -> PortFuture<'a, Vec<String>>;
    fn condition_context<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        c: &'a StoredCart,
        q: &'a Value,
        definitions: &'a Value,
    ) -> PortFuture<'a, Value>;
    fn match_condition(&self, v: &Value, c: &StoredCart, q: &Value) -> Result<bool>;
    fn validate_condition(&self, v: &Value) -> Result<()>;
}
static POLICY: OnceLock<Box<dyn CheckoutPolicy>> = OnceLock::new();
pub fn install_policy(provider: Box<dyn CheckoutPolicy>) {
    let _ = POLICY.set(provider);
}
pub(crate) fn policy() -> Result<&'static dyn CheckoutPolicy> {
    POLICY
        .get()
        .map(Box::as_ref)
        .ok_or_else(|| conflict("Checkout policy is unavailable"))
}
/// The names and the tariffs of the offers in a cart, read only when it holds one.
pub(crate) async fn offer_terms(
    conn: &mut PgConnection,
    c: &StoredCart,
    main: &str,
) -> Result<OfferTerms> {
    if c.data.items.iter().all(|item| item.offer.is_none()) {
        return Ok(OfferTerms::default());
    }
    policy()?
        .offer_terms(conn, &c.tenant, &c.data.items, &c.data.locale, main)
        .await
}
pub(crate) fn validate_condition(v: &Value) -> Result<()> {
    policy()?.validate_condition(v)
}
#[cfg(test)]
mod tests {
    #[test]
    fn missing_provider_never_admits_a_channel_or_condition() {
        assert!(super::policy().is_err());
        assert!(super::validate_condition(&serde_json::Value::Null).is_err());
    }
}
