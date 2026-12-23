//! Bind payment admission to the checkout transaction. No provider request runs under these locks.
use crate::agent_gateway;
use crate::checkout::purchase::Server;
use crate::{commerce, payments};
use serde_json::Value;
use sqlx::{PgConnection, Postgres, Transaction};
use veyndo_checkout::ports::PurchasePayments;
use veyndo_core::{PortFuture, RequestContext, Result, bad};
use veyndo_customers::domain::agent_links::Asked;
use veyndo_customers::service::agent_links;
use veyndo_payments::service::{agent_payments, funding, risk, sessions};
use veyndo_shop::types::cart::StoredCart;

impl veyndo_payments::ports::Buyers for Server<'_> {
    fn session_customer<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        digest: &'a str,
    ) -> PortFuture<'a, Option<String>> {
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
        Box::pin(async move {
            agent_payments::admit(&mut *conn, h, cart, order, total, categories).await?;
            let Some(link) = h.agent_purchase.as_ref().and_then(|p| p.link.as_ref()) else {
                return Ok(());
            };
            let placed = agent_gateway::order_id(order).ok_or(bad("Order without an ID"))?;
            let asked = Asked {
                cart: (&cart.id, cart.revision),
                amount_minor: total.0,
                currency: total.1,
                summary: &agent_gateway::summary(order),
            };
            agent_links::count(conn, &cart.tenant, &link.link_id, &placed, asked).await
        })
    }
}
