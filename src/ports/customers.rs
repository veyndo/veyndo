//! The server's implementation of the customers purchases port: buyer carts in the checkout store, buyer orders in the orders store and what each owner keeps about an erased person.
use super::orders_kernel::capacity::release_carts;
use crate::foundation::App;
use serde_json::Value;
use sqlx::PgConnection;
use std::sync::Arc;
use veyndo_core::PortFuture;
use veyndo_customers::ports::{Erased, Forgotten, Purchases};
use veyndo_customers::store::customers::OrderTotals;
use veyndo_orders::store::customer_orders;
use veyndo_shop::types::cart::StoredCart;
use veyndo_studio::store::history;

struct Server(veyndo_core::State);

impl Purchases for Server {
    fn lock_cart<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        t: &'a str,
        token: &'a str,
    ) -> PortFuture<'a, StoredCart> {
        Box::pin(veyndo_checkout::store::customer_carts::lock_by_token(
            conn, t, token,
        ))
    }
    fn bind_cart<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        id: &'a str,
        data: &'a Value,
        token: &'a str,
    ) -> PortFuture<'a, ()> {
        Box::pin(veyndo_checkout::store::customer_carts::bind(
            conn, id, data, token,
        ))
    }
    fn detach_carts<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        t: &'a str,
        email: &'a str,
        salt: &'a str,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            let carts =
                veyndo_checkout::store::customer_carts::detach(&mut *conn, t, email, salt).await?;
            // Nobody reaches these carts any more, so what they hold is free again.
            release_carts(conn, t, &carts).await.map(drop)
        })
    }
    fn hold_carts<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        t: &'a str,
        person: Erased<'a>,
    ) -> PortFuture<'a, ()> {
        Box::pin(veyndo_checkout::store::customer_carts::hold(
            conn,
            t,
            Some(person.id),
            person.email,
        ))
    }
    fn forget<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        t: &'a str,
        person: Erased<'a>,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            veyndo_payments::store::saved_instruments::revoke_all(&mut *conn, t, person.id).await?;
            let orders = customer_orders::forget_answers(&mut *conn, t, person.id).await?;
            veyndo_payments::store::jobs::forget_payer(&mut *conn, t, &orders).await?;
            #[cfg(feature = "b2b")]
            if !crate::migrations::procurement_absent(&mut *conn).await? {
                use veyndo_b2b::store::{approvals, organization, quotes};
                organization::leave(&mut *conn, t, person.id).await?;
                let quotes = quotes::forget_buyer(&mut *conn, t, person.id).await?;
                history::forget_records(&mut *conn, t, "b2bQuote", &quotes).await?;
                let approvals = approvals::forget_buyer(&mut *conn, t, person.id).await?;
                history::forget_records(&mut *conn, t, "b2bApproval", &approvals).await?;
            }
            let carts = veyndo_checkout::store::customer_carts::forget(
                &mut *conn,
                t,
                (Some(person.id), person.email),
                &[],
                &veyndo_core::uid(),
            )
            .await?;
            release_carts(&mut *conn, t, &carts).await?;
            veyndo_catalog::store::reviews::forget_reviewer(&mut *conn, t, Some(person.id), &carts)
                .await?;
            veyndo_intelligence::store::preferences::forget_many(&mut *conn, t, &carts).await?;
            veyndo_intelligence::store::behavior::forget_customer(&mut *conn, t, person.id).await?;
            let inputs =
                veyndo_marketing::store::inputs::forget(&mut *conn, t, person.email).await?;
            history::forget_records(&mut *conn, t, "input", &inputs).await?;
            crate::outbox::retention::forget(&mut *conn, t, person.id, Some(person.email)).await?;
            // Last: every change above, and the account's own, has just written another version of the person.
            history::forget_customer(conn, t, person.id, person.email).await
        })
    }
    fn forget_guest<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        t: &'a str,
        email: &'a str,
    ) -> PortFuture<'a, Forgotten> {
        use veyndo_checkout::store::customer_carts;
        use veyndo_intelligence::store::{consent, preferences};
        Box::pin(async move {
            customer_carts::hold(&mut *conn, t, None, email).await?;
            let placed = customer_orders::forget_guest(&mut *conn, t, email).await?;
            let (orders, ordered): (Vec<_>, Vec<_>) = placed
                .into_iter()
                .map(|order| (order.id, order.cart))
                .unzip();
            veyndo_payments::store::jobs::forget_payer(&mut *conn, t, &orders).await?;
            let carts =
                customer_carts::forget(&mut *conn, t, (None, email), &ordered, &veyndo_core::uid())
                    .await?;
            release_carts(&mut *conn, t, &carts).await?;
            veyndo_catalog::store::reviews::forget_reviewer(&mut *conn, t, None, &carts).await?;
            preferences::forget_many(&mut *conn, t, &carts).await?;
            let sessions: Vec<String> = carts.iter().map(|cart| veyndo_core::hash(cart)).collect();
            consent::forget_personalization(&mut *conn, t, &sessions).await?;
            consent::forget_analytics(&mut *conn, t, &sessions).await?;
            let inputs = veyndo_marketing::store::inputs::forget(&mut *conn, t, email).await?;
            history::forget_records(&mut *conn, t, "input", &inputs).await?;
            crate::outbox::retention::forget_guest(conn, t, &orders, Some(email)).await?;
            Ok(Forgotten {
                orders,
                carts: carts.len(),
            })
        })
    }
    fn order_totals<'a>(
        &'a self,
        t: &'a str,
        customer: Option<&'a str>,
    ) -> PortFuture<'a, OrderTotals> {
        Box::pin(async move {
            let totals = customer_orders::account_totals(&self.0, t, customer).await?;
            Ok(OrderTotals {
                count: totals.count,
                amount: totals.amount,
                last_order: totals.last_order,
            })
        })
    }
    fn latest_guest_order<'a>(
        &'a self,
        t: &'a str,
        email: &'a str,
    ) -> PortFuture<'a, Option<(Value, String)>> {
        Box::pin(customer_orders::latest_guest(&self.0, t, email))
    }
}

/// Registers the purchases port with the process state.
pub(super) fn register(a: &App) {
    veyndo_customers::ports::register_purchases(Arc::new(Server(a.core.clone())));
}
