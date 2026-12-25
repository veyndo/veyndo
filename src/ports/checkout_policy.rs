//! Resolve checkout decisions through the installed sales channel and condition services.
use crate::modular_commerce::{offer_texts, sale};
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::bad;
use veyndo_core::{PortFuture, RequestContext, Result, State};
use veyndo_marketing::{
    service::{channels, conditions},
    store::channel_admission,
};
use veyndo_orders::domain::sold_parts::OfferTerms;
use veyndo_pricing::catalog::Product;
use veyndo_pricing::offer::OfferLineRef;
use veyndo_shop::types::cart::{Item, StoredCart};
pub(super) struct Policy;
impl veyndo_orders::ports::SoldOffers for Policy {
    fn usage<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        sold: &'a [OfferLineRef],
    ) -> PortFuture<'a, OfferTerms> {
        Box::pin(async move {
            let lines = sold.iter().collect();
            let mut terms = offer_texts::of_lines(conn, tenant, lines, "", "").await?;
            // An order keeps the name its offer was sold under.
            terms.names.clear();
            Ok(terms)
        })
    }
}
impl veyndo_checkout::ports::CheckoutPolicy for Policy {
    fn channel<'a>(
        &'a self,
        a: &'a State,
        h: &'a RequestContext,
        id: &'a str,
        locale: &'a str,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move { channels::channel(a, h, id, locale).await.map(|_| ()) })
    }
    fn admit_product<'a>(
        &'a self,
        a: &'a State,
        h: &'a RequestContext,
        id: &'a str,
    ) -> PortFuture<'a, ()> {
        Box::pin(channels::admit_product(a, h, id))
    }
    fn admit_lines<'a>(
        &'a self,
        a: &'a State,
        tenant: &'a str,
        stored: &'a [Item],
        items: &'a [Item],
    ) -> PortFuture<'a, ()> {
        Box::pin(sale::check(a, tenant, stored, items))
    }
    fn offer_terms<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        items: &'a [Item],
        locale: &'a str,
        main: &'a str,
    ) -> PortFuture<'a, OfferTerms> {
        let sold = items
            .iter()
            .filter_map(|item| item.offer.as_ref())
            .collect();
        Box::pin(offer_texts::of_lines(conn, tenant, sold, locale, main))
    }
    fn catalog_scope<'a>(
        &'a self,
        a: &'a State,
        h: &'a RequestContext,
    ) -> PortFuture<'a, Option<Vec<String>>> {
        Box::pin(channels::catalog_scope(a, h))
    }
    fn filter_channel<'a>(
        &'a self,
        a: &'a State,
        h: &'a RequestContext,
        ps: Vec<Product>,
    ) -> PortFuture<'a, Vec<Product>> {
        Box::pin(channels::filter_channel(a, h, ps))
    }
    fn share_document<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        channel: &'a str,
    ) -> PortFuture<'a, Option<Value>> {
        Box::pin(channel_admission::share_document(conn, tenant, channel))
    }
    fn share_open<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        channel: &'a str,
    ) -> PortFuture<'a, Option<bool>> {
        Box::pin(channel_admission::share_open(conn, tenant, channel))
    }
    fn product_selection<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        channel: &'a str,
    ) -> PortFuture<'a, Vec<String>> {
        Box::pin(async move {
            serde_json::from_value(
                channel_admission::product_selection(conn, tenant, channel).await?,
            )
            .map_err(|_| bad("Invalid channel catalog selection"))
        })
    }
    fn condition_context<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        c: &'a StoredCart,
        q: &'a Value,
        definitions: &'a Value,
    ) -> PortFuture<'a, Value> {
        Box::pin(conditions::condition_context(conn, c, q, definitions))
    }
    fn match_condition(&self, v: &Value, c: &StoredCart, q: &Value) -> Result<bool> {
        conditions::match_condition(v, c, q)
    }
    fn validate_condition(&self, v: &Value) -> Result<()> {
        conditions::validate_condition(v)
    }
}
