//! The app platform's directory: customer existence (customers) and personal preview expiry (studio), owners the app crate may not depend on.
use sqlx::PgConnection;
use veyndo_core::PortFuture;

/// Customer and preview-registry access for the app platform.
pub(crate) struct Directory;

impl veyndo_app_platform::ports::Directory for Directory {
    fn purchasing_exists<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        t: &'a str,
        kind: &'a str,
        id: &'a str,
    ) -> veyndo_core::PortFuture<'a, bool> {
        Box::pin(async move {
            #[cfg(feature = "b2b")]
            if crate::project::module_for_shop(t, "b2b") {
                use veyndo_b2b::store::app_references as refs;
                return match kind {
                    "b2bCompany" => refs::company_exists(conn, t, id).await,
                    "b2bUnit" => refs::unit_exists(conn, t, id).await,
                    _ => Err(veyndo_core::bad("Unknown purchasing reference")),
                };
            }
            let _ = (conn, t, kind, id);
            Err(veyndo_core::bad("Company purchasing is unavailable"))
        })
    }
    fn customer_exists<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        t: &'a str,
        id: &'a str,
    ) -> PortFuture<'a, bool> {
        Box::pin(veyndo_customers::store::app_references::exists(conn, t, id))
    }

    fn extend_preview<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        environment: &'a str,
    ) -> PortFuture<'a, ()> {
        Box::pin(veyndo_studio::store::app_previews::extend(
            conn,
            environment,
        ))
    }

    fn page_check_in_hand<'a>(&'a self, conn: &'a mut PgConnection) -> PortFuture<'a, bool> {
        Box::pin(veyndo_studio::store::glass_quality::page_check_in_hand(
            conn,
        ))
    }
}
