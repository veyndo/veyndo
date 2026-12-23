//! Cart creation, loading and input validation.
use crate::cart_mutation::{known_lines, set_cart};
use crate::cart_price::cart_json;
use crate::foundation::App;
use crate::pos;
use serde_json::Value;
use veyndo_core::Result;
use veyndo_core::request_context::RequestContext;
use veyndo_shop::types::cart::Item;
use veyndo_shop::types::cart::StoredCart;

pub(crate) async fn load_cart(a: &App, h: &RequestContext) -> Result<StoredCart> {
    veyndo_checkout::store::cart_load::load(a, h).await
}

/// The server side of the cart port components use.
pub(crate) struct Carts<'s>(pub(crate) &'s App);
impl veyndo_shop::ports::Carts for Carts<'_> {
    fn load<'a>(&'a self, h: &'a RequestContext) -> veyndo_core::PortFuture<'a, StoredCart> {
        Box::pin(load_cart(self.0, h))
    }
    fn view<'a>(&'a self, cart: &'a StoredCart) -> veyndo_core::PortFuture<'a, Value> {
        Box::pin(cart_json(self.0, cart))
    }
    fn admit<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        h: &'a RequestContext,
        cart: &'a StoredCart,
    ) -> veyndo_core::PortFuture<'a, ()> {
        Box::pin(async move {
            pos::guard_cart(h, cart)?;
            veyndo_checkout::ports::guard_company_cart(conn, h, cart).await?;
            Ok(())
        })
    }
    fn replace<'a>(
        &'a self,
        h: &'a RequestContext,
        items: Vec<Item>,
        expected: Option<i64>,
    ) -> veyndo_core::PortFuture<'a, StoredCart> {
        Box::pin(async move {
            let cart = load_cart(self.0, h).await?;
            let items = known_lines(self.0, &cart, items).await?;
            set_cart(self.0, h, items, expected, None).await
        })
    }
}
