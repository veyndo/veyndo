//! Bind payment admission to the checkout transaction. No provider request runs under these locks.
use crate::checkout::purchase::Server;
use crate::{commerce, payments};
use serde_json::Value;
use sqlx::{PgConnection, Postgres, Transaction};
use veyndo_checkout::ports::PurchasePayments;
use veyndo_core::{PortFuture, RequestContext, Result, bad};
use veyndo_payments::service::{agent_payments, funding, risk, sessions};
use veyndo_shop::types::cart::StoredCart;

impl veyndo_payments::ports::Buyers for Server<'_> {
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
            veyndo_customers::store::purchase_customers::session_customer(conn, tenant, digest),
        )
    }
}

impl PurchasePayments for Server<'_> {
    fn methods_locked<'a>(
        &'a self,
        tx: &'a mut PgConnection,
        cart: &'a StoredCart,
        currency: &'a str,
        settings: commerce::Settings,
    ) -> PortFuture<'a, commerce::Settings> {
        if !crate::project::module_for_shop(&cart.tenant, "apps") {
            let mut local = settings;
            veyndo_checkout::ports::without_provider(&mut local.payments);
            return Box::pin(async move { Ok(local) });
        }
        Box::pin(payments::currency_methods_conn(
            tx,
            &cart.tenant,
            &cart.data.sales_channel,
            currency,
            settings,
        ))
    }
    fn provider_ready(&self, tenant: &str, payment_method: &str) -> Result<()> {
        payments::account(tenant)?;
        payments::base()?;
        if (payment_method == "paypal-live") != (payments::environment() == "live") {
            return Err(bad("Payment method environment mismatch"));
        }
        Ok(())
    }

    fn prepare_payment<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut Transaction<'c, Postgres>,
        cart: &'a StoredCart,
        order: &'a mut Value,
        minor: i64,
        requested_origin: Option<&'a str>,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            let origin = match requested_origin {
                Some(origin) => Some(
                    sessions::origin_conn(tx, &cart.tenant, &cart.data.sales_channel, Some(origin))
                        .await?,
                ),
                None => None,
            };
            payments::prepare(tx, cart, order, minor, origin.as_deref()).await
        })
    }

    fn funding_and_risk<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut Transaction<'c, Postgres>,
        h: &'a RequestContext,
        cart: &'a StoredCart,
        order: &'a mut Value,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            funding::prepare(self, tx, h, cart, order).await?;
            risk::open(tx, h, cart, order).await
        })
    }

    fn admit_agent<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        h: &'a RequestContext,
        cart: &'a StoredCart,
        order: &'a Value,
        total: (i64, &'a str),
        categories: &'a [String],
    ) -> PortFuture<'a, ()> {
        Box::pin(agent_payments::admit(
            conn, h, cart, order, total, categories,
        ))
    }
}
