//! Supply checkout and order account lookups from the same customer directory, preserving transaction locks.
use sqlx::PgConnection;
use veyndo_checkout::ports::{BuyerAccounts, BuyerSnapshot, CartDefaults, SelectedBuyer};
use veyndo_core::{PortFuture, State};
use veyndo_customers::{
    service::{address_book, sessions},
    store::purchase_customers as directory,
};
use veyndo_orders::ports::{OrderAccounts, RedactedBuyer};
use veyndo_pricing::customer::Address;
pub(super) struct Accounts;
impl BuyerAccounts for Accounts {
    fn live_buyer<'a>(
        &'a self,
        a: &'a State,
        tenant: &'a str,
        digest: &'a str,
    ) -> PortFuture<'a, Option<String>> {
        Box::pin(veyndo_customers::store::buyer_sessions::live_buyer(
            &a.db, tenant, digest,
        ))
    }
    fn identify<'a>(
        &'a self,
        a: &'a State,
        tenant: &'a str,
        digest: &'a str,
    ) -> PortFuture<'a, String> {
        Box::pin(sessions::identify(a, tenant, digest))
    }
    fn address<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        email: &'a str,
        id: &'a str,
    ) -> PortFuture<'a, Address> {
        Box::pin(address_book::get(conn, tenant, email, id))
    }
    fn lock_id<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        id: &'a str,
    ) -> PortFuture<'a, Option<String>> {
        Box::pin(directory::lock_id(conn, tenant, id))
    }
    fn share_selected<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        id: &'a str,
    ) -> PortFuture<'a, Option<SelectedBuyer>> {
        Box::pin(async move {
            Ok(directory::share_selected(conn, tenant, id)
                .await?
                .map(|r| SelectedBuyer {
                    email: r.email,
                    group_name: r.group_name,
                    company: r.company,
                }))
        })
    }
    fn share_snapshot<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        id: &'a str,
    ) -> PortFuture<'a, Option<BuyerSnapshot>> {
        Box::pin(async move {
            Ok(directory::share_snapshot(conn, tenant, id)
                .await?
                .map(|r| BuyerSnapshot {
                    customer_number: r.customer_number,
                    email: r.email,
                    profile: r.profile,
                    company: r.company,
                }))
        })
    }
    fn cart_defaults<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        email: &'a str,
    ) -> PortFuture<'a, Option<CartDefaults>> {
        Box::pin(async move {
            Ok(directory::cart_defaults(conn, tenant, email)
                .await?
                .map(|r| CartDefaults {
                    id: r.id,
                    group_name: r.group_name,
                    company: r.company,
                    default_billing_address_id: r.default_billing_address_id,
                    default_shipping_address_id: r.default_shipping_address_id,
                    profile: r.profile,
                }))
        })
    }
}
impl OrderAccounts for Accounts {
    fn identify<'a>(
        &'a self,
        a: &'a State,
        tenant: &'a str,
        digest: &'a str,
    ) -> PortFuture<'a, String> {
        Box::pin(sessions::identify(a, tenant, digest))
    }
    fn id_by_email<'a>(
        &'a self,
        a: &'a State,
        tenant: &'a str,
        email: &'a str,
    ) -> PortFuture<'a, Option<String>> {
        Box::pin(directory::id_by_email(&a.db, tenant, email))
    }
    fn redacted<'a>(
        &'a self,
        a: &'a State,
        tenant: &'a str,
        email: &'a str,
    ) -> PortFuture<'a, Option<RedactedBuyer>> {
        Box::pin(async move {
            Ok(directory::redacted(&a.db, tenant, email)
                .await?
                .map(|r| RedactedBuyer {
                    id: r.id,
                    active: r.active,
                    group_name: r.group_name,
                    created: r.created,
                }))
        })
    }
}
