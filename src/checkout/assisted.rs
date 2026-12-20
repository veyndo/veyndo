//! One checkout adapter for merchant drafts and cashier sales. Each caller retains its own admission checks.
use crate::foundation::App;
use axum::extract::{Json, State};
use serde_json::Value;
use veyndo_core::{PortFuture, RequestContext};

pub(crate) struct Assisted<'s> {
    pub(crate) app: &'s App,
    carts: crate::cart_storage::Carts<'s>,
    quotes: crate::cart_price::Quotes<'s>,
    #[cfg(feature = "pos")]
    pub(crate) payments: crate::payments::host::Gateway<'s>,
}
impl<'s> Assisted<'s> {
    pub(crate) fn new(app: &'s App) -> Self {
        Self {
            app,
            carts: crate::cart_storage::Carts(app),
            quotes: crate::cart_price::Quotes(app),
            #[cfg(feature = "pos")]
            payments: crate::payments::host::Gateway(app),
        }
    }
}
impl veyndo_checkout::ports::AssistedCheckout for Assisted<'_> {
    fn carts(&self) -> &dyn veyndo_shop::ports::Carts {
        &self.carts
    }
    fn quotes(&self) -> &dyn veyndo_checkout::ports::Quotes {
        &self.quotes
    }
    fn currency<'a>(
        &'a self,
        h: &'a RequestContext,
        name: &'a str,
        v: &'a Value,
    ) -> PortFuture<'a, Value> {
        Box::pin(crate::currencies::invoke(self.app, h, name, v))
    }
    fn select<'a>(&'a self, h: &'a RequestContext, v: Value) -> PortFuture<'a, Value> {
        Box::pin(async move {
            Ok(
                crate::commerce::select_checkout(State(self.app.clone()), h.clone(), Json(v))
                    .await?
                    .0,
            )
        })
    }
    fn checkout<'a>(&'a self, h: &'a RequestContext, key: &'a str) -> PortFuture<'a, Value> {
        Box::pin(crate::order_checkout::checkout(self.app, h, key))
    }
}
