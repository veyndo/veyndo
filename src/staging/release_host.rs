//! The server side of the release port: app installation and managed record saves with the bundled rules, flow checks, settings guards and the sandbox policy cache.
use crate::foundation::App;
use crate::modular_commerce::release_units;
use crate::ports::orders_kernel::capacity;
use crate::{apps, commerce, marketing};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use veyndo_app_model::Entity;
use veyndo_app_model::manifest::Manifest;
use veyndo_app_platform::domain::package_contract::Contract;
use veyndo_app_platform::service::released_build;
use veyndo_app_platform::store::activation;
use veyndo_app_platform::store::package_contracts::Wiring;
use veyndo_apps::sandbox::Sandbox;
use veyndo_core::PortFuture;
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::request_context::RequestContext;
use veyndo_studio::ports::{ReleaseHost, ReleasePath, Sale, SoldBefore};
use veyndo_studio::service::staging::{ORIGIN, origin_units};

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
        shops: ReleasePath<'a>,
        keys: &'a [String],
        current: &'a Value,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            release_units::publish(&mut *conn, (shops.live, shops.stage()), keys, current).await?;
            #[cfg(feature = "b2b")]
            if self.module_installed(shops.live, "b2b") {
                return veyndo_b2b::store::staging::publish_configuration(
                    conn, shops.live, keys, current,
                )
                .await;
            }
            if keys.iter().any(|key| key.starts_with("b2b-")) {
                return Err(bad("Company purchasing is unavailable"));
            }
            Ok(())
        })
    }
    fn admit_configuration<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        h: &'a RequestContext,
        tenant: &'a str,
        keys: &'a [String],
        current: &'a Value,
        before: SoldBefore<'a>,
    ) -> PortFuture<'a, ()> {
        Box::pin(release_units::admit(
            conn,
            h,
            tenant,
            keys,
            current,
            (before.units, before.running),
        ))
    }
    fn running_models<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        h: &'a RequestContext,
        tenant: &'a str,
        units: &'a Value,
    ) -> PortFuture<'a, BTreeSet<String>> {
        Box::pin(release_units::running(conn, h, tenant, units))
    }
    fn consequences<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        changed: &'a [String],
        current: &'a Value,
        actual: &'a Value,
    ) -> PortFuture<'a, BTreeMap<String, Value>> {
        Box::pin(async move {
            let mut found: BTreeMap<String, Value> =
                release_units::consequences(conn, tenant, changed, (current, actual))
                    .await?
                    .into_iter()
                    .map(|(key, found)| (key, json!(found)))
                    .collect();
            // Where a business came from is true of the live shop only together with what came.
            for key in changed.iter().filter(|key| key.starts_with(ORIGIN)) {
                let units = current.get(key).map(origin_units).unwrap_or_default();
                let needs: Vec<_> = units
                    .into_iter()
                    .map(|unit| unit.key)
                    .filter(|unit| changed.contains(unit))
                    .collect();
                found.insert(key.clone(), json!({"agreements": [], "needs": needs}));
            }
            Ok(found)
        })
    }
    fn requirements<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        units: &'a Value,
    ) -> PortFuture<'a, Value> {
        Box::pin(release_units::requirements(conn, tenant, units))
    }
    fn canonical(&self, value: &Value) -> String {
        veyndo_host::plan::canonical(value)
    }
    fn software(&self) -> Value {
        json!({
            "version": env!("CARGO_PKG_VERSION"),
            "commit": crate::catalog_routes::build_commit(),
        })
    }
    fn snapshot_configuration<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        result: &'a mut serde_json::Map<String, Value>,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            #[cfg(feature = "b2b")]
            if self.module_installed(tenant, "b2b") {
                veyndo_b2b::store::staging::snapshot_configuration(&mut *conn, tenant, result)
                    .await?;
            }
            release_units::snapshot(conn, tenant, result).await
        })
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
    fn record_rules(&self) -> &dyn veyndo_app_platform::ports::RecordRules {
        &apps::data::BUNDLED
    }
    fn next_offer(&self, offer: &Value, live: &Value) -> Result<Value> {
        release_units::next_offer(offer, live)
    }
    fn sold_again(
        &self,
        history: (&Value, &Value),
        own: &Value,
        after: &Value,
    ) -> Result<Vec<(String, String)>> {
        release_units::sold_again(history, own, after)
    }
    fn sales(&self, own: &Value, after: &Value) -> Result<Vec<Sale>> {
        release_units::sales(own, after)
    }
    fn sold_with<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        units: &'a Value,
    ) -> PortFuture<'a, Vec<(String, BTreeSet<String>)>> {
        Box::pin(async move {
            let (sold, _) = release_units::sold(conn, tenant, units).await?;
            Ok(sold
                .into_iter()
                .map(|model| (format!("{}@{}", model.id, model.version), model.needs))
                .collect())
        })
    }
    fn booked<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        pools: &'a [String],
    ) -> PortFuture<'a, Vec<(String, i64)>> {
        Box::pin(capacity::busiest(conn, tenant, pools))
    }
    fn restore_app<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        manifest: Manifest,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            let platform = apps::service_limits::platform(self.0);
            released_build::restore(&platform, tx, t, manifest, Wiring::Together).await
        })
    }
    fn install_app<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        manifest: Manifest,
        contract: Option<Contract>,
    ) -> PortFuture<'a, Value> {
        Box::pin(apps::install_released_tx(tx, t, manifest, contract))
    }
    fn admit_app<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        h: &'a RequestContext,
        app: &'a str,
        active: bool,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            let platform = apps::service_limits::platform(self.0);
            let host = activation::Host {
                tenant: t,
                app,
                actor: h,
                commerce: platform.commerce,
            };
            activation::admit_switched(tx, &host, active).await
        })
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
