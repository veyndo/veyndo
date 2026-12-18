//! The server side of identity's external admission scope (active app packages and sales channels).
use sqlx::PgConnection;
use veyndo_core::PortFuture;
use veyndo_core::access::ChannelSnapshot;
use veyndo_identity::ports::IdentityScope;

pub(crate) struct Scope;

impl IdentityScope for Scope {
    fn package_matches_digest<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        app: &'a str,
        digest: &'a str,
    ) -> PortFuture<'a, bool> {
        Box::pin(veyndo_app_platform::store::active_packages::matches_digest(
            conn, tenant, app, digest,
        ))
    }
    fn sales_channel<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        channel: &'a str,
    ) -> PortFuture<'a, Option<ChannelSnapshot>> {
        Box::pin(veyndo_marketing::store::channels::snapshot_on(
            conn, tenant, channel,
        ))
    }
}
