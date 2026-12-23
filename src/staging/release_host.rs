//! The server side of the release port: app installation and managed record saves with the bundled rules, flow checks, settings guards and the sandbox policy cache.
use crate::foundation::App;
use crate::{apps, commerce, marketing};
use serde_json::Value;
use std::sync::Arc;
use veyndo_app_model::Entity;
use veyndo_app_model::manifest::Manifest;
use veyndo_apps::sandbox::Sandbox;
use veyndo_core::PortFuture;
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::request_context::RequestContext;
use veyndo_studio::ports::ReleaseHost;

/// The server lends release work its app and flow owners.
pub(crate) struct Releases<'a>(pub(crate) &'a App);
impl ReleaseHost for Releases<'_> {
    fn clone_configuration<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        stage: &'a str,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            crate::modular_commerce::copy_published_models(conn, tenant, stage).await?;
            #[cfg(feature = "b2b")]
            if self.module_installed(tenant, "b2b") {
                veyndo_b2b::store::staging::clone_configuration(conn, tenant, stage).await?;
            }
            Ok(())
        })
    }
    fn publish_configuration<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        keys: &'a [String],
        current: &'a Value,
    ) -> PortFuture<'a, ()> {
        #[cfg(feature = "b2b")]
        if self.module_installed(tenant, "b2b") {
            return Box::pin(veyndo_b2b::store::staging::publish_configuration(
                conn, tenant, keys, current,
            ));
        }
        let _ = (conn, tenant, keys, current);
        Box::pin(async {
            if keys.iter().any(|key| key.starts_with("b2b-")) {
                return Err(bad("Company purchasing is unavailable"));
            }
            Ok(())
        })
    }
    fn snapshot_configuration<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        result: &'a mut serde_json::Map<String, Value>,
    ) -> PortFuture<'a, ()> {
        #[cfg(feature = "b2b")]
        if self.module_installed(tenant, "b2b") {
            return Box::pin(veyndo_b2b::store::staging::snapshot_configuration(
                conn, tenant, result,
            ));
        }
        let _ = (conn, tenant, result);
        Box::pin(async { Ok(()) })
    }
    fn channel_host(&self) -> impl veyndo_marketing::ports::ConfigurationHost + '_ {
        marketing::Configuration(self.0)
    }
    fn module_installed(&self, tenant: &str, module: &str) -> bool {
        crate::project::module_for_shop(tenant, module)
    }
    fn core(&self) -> &veyndo_core::State {
        &self.0.core
    }
    fn settings_guards(&self) -> &dyn veyndo_shop::ports::SettingsGuards {
        &commerce::Guards
    }
    fn install_app<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        manifest: Manifest,
    ) -> PortFuture<'a, Value> {
        Box::pin(apps::install_tx(tx, t, manifest))
    }
    fn settle_app<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        app: &'a str,
    ) -> PortFuture<'a, ()> {
        Box::pin(apps::price_rules::settle(tx, t, app))
    }
    fn save_record<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        manifest: &'a Manifest,
        entity: &'a Entity,
        value: &'a Value,
    ) -> PortFuture<'a, Value> {
        Box::pin(apps::data::save_tx(tx, t, manifest, entity, value))
    }
    fn validate_flow<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        h: &'a RequestContext,
        value: &'a Value,
    ) -> PortFuture<'a, ()> {
        Box::pin(marketing::validate_flow_config(self.0, tx, t, h, value))
    }
    fn authorize_flow(&self, h: &RequestContext, flow: &Value) -> Result<()> {
        let flow: marketing::Flow =
            serde_json::from_value(flow.clone()).map_err(|_| bad("Invalid flow"))?;
        marketing::authorize_flow(h, &flow)
    }
    fn register_sandbox(&self, id: &str, wat: &str) -> Result<()> {
        self.0
            .apps
            .sandboxes
            .insert(id.into(), Arc::new(Sandbox::new(wat).map_err(bad)?));
        Ok(())
    }
}
