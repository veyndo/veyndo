//! Authoritative quantity pricing and localized checkout quote assembly.
use crate::foundation::App;
use crate::{apps, commerce, payments, pos};
use serde_json::Value;
use veyndo_core::Result;
use veyndo_pricing::catalog::Product;
use veyndo_shop::types::cart::Item;
use veyndo_shop::types::cart::StoredCart;

pub(crate) async fn cart_json(a: &App, c: &StoredCart) -> Result<Value> {
    project_cart(a, c, false).await
}

pub(crate) async fn project_cart(
    a: &App,
    c: &StoredCart,
    include_policy_version: bool,
) -> Result<Value> {
    veyndo_checkout::service::cart_projection::project(
        &a.core,
        &Quotes(a),
        c,
        include_policy_version,
    )
    .await
}

/// The server side of the checkout quote: catalog reads, provider payment methods, app hooks and the cashier discount.
pub(crate) struct Quotes<'a>(pub(crate) &'a App);
impl veyndo_checkout::ports::Quotes for Quotes<'_> {
    fn promotions(&self, tenant: &str) -> Option<&dyn veyndo_checkout::ports::Promotions> {
        crate::ports::checkout::offers(tenant)
    }
    fn products<'a>(
        &'a self,
        tenant: &'a str,
        chain: &'a [String],
        items: &'a [Item],
    ) -> veyndo_core::PortFuture<'a, Vec<Product>> {
        if items.is_empty() {
            return Box::pin(async { Ok(Vec::new()) });
        }
        if !crate::project::module_for_shop(tenant, "catalog") {
            return Box::pin(async {
                Err(veyndo_core::conflict("Product lines require a catalog"))
            });
        }
        Box::pin(commerce::cart_products(self.0, tenant, chain, items))
    }
    fn methods<'a>(
        &'a self,
        tenant: &'a str,
        channel: &'a str,
        currency: &'a str,
        settings: commerce::Settings,
    ) -> veyndo_core::PortFuture<'a, (commerce::Settings, Option<String>)> {
        if !crate::project::module_for_shop(tenant, "payments")
            || !crate::project::module_for_shop(tenant, "apps")
        {
            let mut local = settings;
            veyndo_checkout::ports::without_provider(&mut local.payments);
            return Box::pin(async move { Ok((local, None)) });
        }
        Box::pin(payments::currency_methods(
            self.0, tenant, channel, currency, settings,
        ))
    }
    fn available<'a>(
        &'a self,
        tenant: &'a str,
        channel: &'a str,
        currency: &'a str,
    ) -> veyndo_core::PortFuture<'a, std::collections::HashSet<(String, String)>> {
        if !crate::project::module_for_shop(tenant, "payments")
            || !crate::project::module_for_shop(tenant, "apps")
        {
            return Box::pin(async { Ok(Default::default()) });
        }
        Box::pin(payments::registry::available(
            self.0, tenant, channel, currency,
        ))
    }
    fn adjust<'a>(
        &'a self,
        cart: &'a StoredCart,
        preview: &'a StoredCart,
        products: &'a [Product],
        quote: Value,
        settings: &'a commerce::Settings,
        revision: i64,
    ) -> veyndo_core::PortFuture<'a, Value> {
        Box::pin(async move {
            if !crate::project::module_for_shop(&cart.tenant, "apps") {
                if !cart.data.app_configurations.is_empty() {
                    return Err(veyndo_core::conflict(
                        "Saved configuration requires its app",
                    ));
                }
                return pos::adjust_quote(cart, quote, products, settings, revision);
            }
            let hooks = apps::prepare_hooks(self.0, &cart.tenant).await?;
            let result = apps::apply_hooks(
                &mut *self.0.db.begin().await?,
                preview,
                products,
                quote,
                settings,
                revision,
                &hooks,
            )
            .await?;
            pos::adjust_quote(cart, result, products, settings, revision)
        })
    }
}
