//! Durable outbox and audit projection worker.
use crate::foundation::App;
use crate::{apps, cognition, marketing};
use serde_json::Value;
use veyndo_core::Result;
pub(crate) mod retention;

pub(crate) use veyndo_core::store::outbox::SUBSCRIBERS;

/// The subscribers that live outside the core crate.
struct Components;
impl veyndo_core::store::outbox::Projector for Components {
    fn project<'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'static, sqlx::Postgres>,
        subscriber: &'a str,
        tenant: &'a str,
        event: i64,
        kind: &'a str,
        data: &'a Value,
    ) -> veyndo_core::store::outbox::Projection<'a> {
        Box::pin(async move {
            match subscriber {
                "cognition" => cognition::project(tx, tenant, event, kind, data).await,
                "apps" => {
                    apps::project_events(tx, tenant, event, kind).await?;
                    // Merchant webhook subscriptions queue their hand-offs in the same transaction.
                    veyndo_app_platform::store::webhook_subscriptions::project(
                        tx, tenant, event, kind,
                    )
                    .await?;
                    // onX partners subscribe to order events through the same lane and transaction.
                    veyndo_app_platform::service::onx_partners::project(
                        tx, tenant, event, kind, data,
                    )
                    .await
                }
                "flows" => marketing::project_flows(tx, tenant, event, kind, data).await,
                _ => unreachable!(),
            }
        })
    }
}

pub(crate) async fn consume_subscriber(a: &App, subscriber: &str) -> Result<bool> {
    let worked = veyndo_core::store::outbox::consume(a, subscriber, &Components).await?;
    retention::once(a).await?;
    Ok(worked)
}
