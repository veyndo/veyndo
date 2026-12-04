//! App event delivery lives in the apps component; this module supplies its state to the worker and the outbox.
use super::service_limits;
use crate::foundation::App;
use veyndo_core::Result;
pub(crate) async fn deliver_once(a: &App) -> Result<bool> {
    let platform = service_limits::platform(a);
    let apps = veyndo_app_platform::service::event_delivery::deliver_once(&platform).await?;
    // Merchant webhooks hand off to the connector on the same delivery workers.
    let webhooks = veyndo_app_platform::service::webhook_dispatch::once(&platform).await?;
    Ok(apps || webhooks)
}
pub(crate) use veyndo_app_platform::store::event_deliveries::project_events;
