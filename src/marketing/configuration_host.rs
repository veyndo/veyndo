//! The server side of saving marketing configuration: actor-private work templates, installed app actions and POS channel setup.
use super::Flow;
use crate::foundation::App;
use serde_json::Value;
use veyndo_core::request_context::RequestContext;
use veyndo_marketing::ports::ConfigurationHost;

/// Lends the marketing configuration service the server's owners of templates, apps and POS channels.
pub(crate) struct Configuration<'a>(pub(crate) &'a App);
impl ConfigurationHost for Configuration<'_> {
    fn core(&self) -> &veyndo_core::State {
        &self.0.core
    }
    fn validate_template<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        tenant: &'a str,
        actor: &'a RequestContext,
        flow: &'a Flow,
    ) -> veyndo_core::PortFuture<'a, ()> {
        Box::pin(async move {
            // Validate draft, direct save and staged publication against the same project.
            // A disabled old definition may still be retired without reactivating its owner.
            if flow.active && !crate::project::event_available(actor, &flow.event) {
                return Err(veyndo_core::bad(
                    "Flow trigger is unavailable in this project",
                ));
            }
            if let Some(template) = &flow.work_template {
                veyndo_studio::service::flow_templates::load(tx, tenant, actor, template).await?;
            }
            Ok(())
        })
    }
    fn validate_apps<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        tenant: &'a str,
        actor: &'a RequestContext,
        flow: &'a Flow,
        lock: bool,
    ) -> veyndo_core::PortFuture<'a, ()> {
        Box::pin(veyndo_app_platform::service::flow_apps::validate_installed(
            tx, tenant, actor, flow, lock,
        ))
    }
    fn configure_channel<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        tenant: &'a str,
        actor: &'a veyndo_core::RequestContext,
        id: &'a str,
        data: &'a Value,
        created: bool,
    ) -> veyndo_core::PortFuture<'a, ()> {
        Box::pin(async move {
            if data.get("kind").and_then(Value::as_str) == Some("pos") {
                crate::project::require(actor, "pos")?;
                crate::pos::configure(tx, tenant, id, data, created).await?;
            }
            Ok(())
        })
    }
}
