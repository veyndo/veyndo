//! Once a minute: expired sign-in buckets, behaviour evidence and delivered outbox payloads are retired.
use crate::foundation::App;
use sqlx::PgConnection;
use veyndo_core::store::outbox::retention::{
    RetentionGuard, guest_pattern, person_pattern, retire_mentions,
};
use veyndo_core::{PortFuture, Result};

struct AppsRetention;
impl RetentionGuard for AppsRetention {
    fn unsettled_payloads<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        candidates: &'a [i64],
    ) -> PortFuture<'a, Vec<i64>> {
        Box::pin(veyndo_app_platform::store::outbox_retention::unsettled_payloads(conn, candidates))
    }

    fn referenced_metadata<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        candidates: &'a [i64],
    ) -> PortFuture<'a, Vec<i64>> {
        Box::pin(
            veyndo_app_platform::store::outbox_retention::referenced_metadata(conn, candidates),
        )
    }
}

struct MarketingRetention;
impl RetentionGuard for MarketingRetention {
    fn unsettled_payloads<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        candidates: &'a [i64],
    ) -> PortFuture<'a, Vec<i64>> {
        Box::pin(veyndo_marketing::store::outbox_retention::unsettled_payloads(conn, candidates))
    }

    fn referenced_metadata<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        candidates: &'a [i64],
    ) -> PortFuture<'a, Vec<i64>> {
        Box::pin(veyndo_marketing::store::outbox_retention::referenced_metadata(conn, candidates))
    }
}

struct IntelligenceRetention;
impl RetentionGuard for IntelligenceRetention {
    fn unsettled_payloads<'a>(
        &'a self,
        _conn: &'a mut PgConnection,
        _candidates: &'a [i64],
    ) -> PortFuture<'a, Vec<i64>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn referenced_metadata<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        candidates: &'a [i64],
    ) -> PortFuture<'a, Vec<i64>> {
        Box::pin(
            veyndo_intelligence::store::outbox_retention::referenced_metadata(conn, candidates),
        )
    }
}

/// Every component that may still need an event's payload, among those this process runs.
fn guards() -> Vec<&'static dyn RetentionGuard> {
    let mut guards: Vec<&dyn RetentionGuard> = Vec::new();
    if crate::project::process_includes("apps") {
        guards.push(&AppsRetention);
    }
    if crate::project::process_includes("marketing") {
        guards.push(&MarketingRetention);
    }
    if crate::project::process_includes("intelligence") {
        guards.push(&IntelligenceRetention);
    }
    guards
}

/// Drops what flow jobs and delivered events of a shop hold about a person: by account and address when they are
/// erased, and by account alone for what started from events that were still on their way then.
pub(crate) async fn forget(
    conn: &mut PgConnection,
    tenant: &str,
    account: &str,
    email: Option<&str>,
) -> Result<()> {
    drop_mentions(conn, tenant, &person_pattern(account, email)).await
}

/// The same for a guest, who is known by their orders and address.
pub(crate) async fn forget_guest(
    conn: &mut PgConnection,
    tenant: &str,
    orders: &[String],
    email: Option<&str>,
) -> Result<()> {
    drop_mentions(conn, tenant, &guest_pattern(orders, email)).await
}

async fn drop_mentions(conn: &mut PgConnection, tenant: &str, person: &str) -> Result<()> {
    // The flows come first: a job that waited for its next step would otherwise keep the payload of its event.
    veyndo_marketing::store::outbox_retention::forget(&mut *conn, tenant, person).await?;
    retire_mentions(conn, tenant, person, &guards()).await
}

pub(super) async fn once(a: &App) -> Result<()> {
    if !veyndo_core::store::outbox::retention::due() {
        return Ok(());
    }
    if crate::project::process_includes("identity") {
        veyndo_identity::store::attempts::retire(&a.core).await?;
    }
    if crate::project::process_includes("intelligence") {
        crate::cognition::behavior::retire(a).await?;
    }
    let config = crate::runtime_config::get();
    veyndo_core::store::outbox::retention::retire(
        a,
        config.outbox_retention_days as i32,
        config.outbox_metadata_days as i32,
        &guards(),
    )
    .await
}
