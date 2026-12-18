//! The server side of the purchase transaction: app sandboxes and hooks, the cashier, the built-in payment provider and the agent run fence.
use crate::foundation::App;
use crate::{agent_runs, apps, commerce, pos, sandbox_cache};
use serde_json::Value;
use std::{collections::HashMap, sync::Arc};
use veyndo_apps::sandbox::Sandbox;
use veyndo_checkout::ports::{LockedQuote, Purchase};
use veyndo_core::PortFuture;
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::conflict;
use veyndo_core::request_context::RequestContext;
use veyndo_shop::types::cart::StoredCart;

/// The modules a purchase prepared before its locks.
pub(crate) struct Modules {
    configurations: HashMap<String, Arc<Sandbox>>,
    hooks: Option<apps::PreparedCheckoutHooks>,
    policy: Option<Arc<Sandbox>>,
}

/// The server's half of one purchase.
pub(crate) struct Server<'a>(pub(super) &'a App);

type Tx<'c> = sqlx::Transaction<'c, sqlx::Postgres>;

impl Purchase for Server<'_> {
    type Prepared = Modules;
    fn prepare<'a>(&'a self, cart: &'a StoredCart, business: bool) -> PortFuture<'a, Modules> {
        Box::pin(async move {
            if !crate::project::module_for_shop(&cart.tenant, "apps") {
                if business || !cart.data.app_configurations.is_empty() {
                    return Err(conflict(
                        "Purchase requires its business policy or configuration app",
                    ));
                }
                return Ok(Modules {
                    configurations: HashMap::new(),
                    hooks: None,
                    policy: None,
                });
            }
            let configurations = apps::prepare_configurations(self.0, cart).await?;
            let hooks = apps::prepare_hooks(self.0, &cart.tenant).await?;
            let policy = if business {
                Some(sandbox_cache::prepare(self.0, &cart.tenant).await?)
            } else {
                None
            };
            Ok(Modules {
                configurations,
                hooks: Some(hooks),
                policy,
            })
        })
    }
    fn register_locked<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut Tx<'c>,
        h: &'a RequestContext,
        cart: &'a StoredCart,
    ) -> PortFuture<'a, ()> {
        Box::pin(pos::check_locked(tx, h, cart))
    }
    fn configurations_locked<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut Tx<'c>,
        cart: &'a StoredCart,
        prepared: &'a Modules,
    ) -> PortFuture<'a, ()> {
        if prepared.hooks.is_none() {
            return Box::pin(async move {
                if cart.data.app_configurations.is_empty() {
                    Ok(())
                } else {
                    Err(conflict("Saved configuration requires its app"))
                }
            });
        }
        Box::pin(apps::validate_configurations(
            tx,
            cart,
            &prepared.configurations,
        ))
    }
    fn adjust_locked<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut Tx<'c>,
        locked: LockedQuote<'a>,
        quote: Value,
        prepared: &'a Modules,
    ) -> PortFuture<'a, Value> {
        Box::pin(async move {
            let q = if let Some(hooks) = &prepared.hooks {
                apps::apply_hooks(
                    tx,
                    locked.cart,
                    locked.products,
                    quote,
                    locked.settings,
                    locked.revision,
                    hooks,
                )
                .await?
            } else {
                quote
            };
            pos::adjust_quote(
                locked.cart,
                q,
                locked.products,
                locked.settings,
                locked.revision,
            )
        })
    }
    fn approve(&self, prepared: &Modules, digest: &str, minor: i64) -> Result<()> {
        let sandbox = prepared
            .policy
            .as_ref()
            .filter(|s| s.digest() == digest)
            .ok_or(conflict(
                "Business policy changed during checkout; retry your reviewed purchase",
            ))?;
        if !sandbox.approve(minor, 100_000).map_err(bad)? {
            return Err(conflict("Company purchase rejected by tenant extension"));
        }
        Ok(())
    }
    fn settlement(
        &self,
        h: &RequestContext,
        cart: &StoredCart,
        quote: &Value,
        settings: &commerce::Settings,
        minor: i64,
    ) -> Result<()> {
        pos::validate_settlement(h, cart, quote, settings, minor)
    }
    fn bind_order<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut Tx<'c>,
        tenant: &'a str,
        order: &'a mut Value,
    ) -> PortFuture<'a, ()> {
        if !crate::project::module_for_shop(tenant, "apps") {
            return Box::pin(async { Ok(()) });
        }
        Box::pin(apps::native_lifecycle::bind_order(tx, tenant, order))
    }
    fn settle<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut Tx<'c>,
        h: &'a RequestContext,
        cart: &'a StoredCart,
        order: &'a mut Value,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            pos::settle(tx, h, cart, order).await?;
            crate::modular_commerce::bind_checkout_obligations(tx, cart, h, order).await
        })
    }
    fn fence<'a, 'c: 'a>(&'a self, tx: &'a mut Tx<'c>) -> PortFuture<'a, ()> {
        Box::pin(agent_runs::checkpoint::fence_commit(self.0, tx))
    }
}
