//! The purchase records of components that build on checkout: the business policy digest (apps) and the funding buyer of a payment (customers for payments), on the purchase connection.
use crate::checkout::purchase::Server;
use veyndo_checkout::ports::PurchaseRecords;
use veyndo_core::PortFuture;

impl PurchaseRecords for Server<'_> {
    fn policy_digest<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
    ) -> PortFuture<'a, String> {
        Box::pin(veyndo_app_platform::store::policy_lock::locked_digest(
            conn, tenant,
        ))
    }
}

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

pub(super) struct Sessions;
impl veyndo_checkout::ports::BuyerSessions for Sessions {
    fn session_customer<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        digest: &'a str,
    ) -> PortFuture<'a, Option<String>> {
        Box::pin(
            veyndo_customers::store::procurement_accounts::session_customer(conn, tenant, digest),
        )
    }
}
