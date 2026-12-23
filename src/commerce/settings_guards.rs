//! The server side of the settings port: rule conditions, payment capture configuration, the marketing configuration lock, published business models and app lifecycle locales.
use super::Settings;
use crate::foundation::App;
use crate::{apps, marketing, payments};
use serde_json::Value;
use std::sync::Arc;
use veyndo_core::PortFuture;
use veyndo_core::Result;
use veyndo_shop::ports::{MethodArea, SettingsGuards, SettingsHost};

/// The server's checks for settings writes.
pub(crate) struct Guards;
impl SettingsGuards for Guards {
    fn can_remove_method<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        tenant: &'a str,
        area: MethodArea,
        id: &'a str,
        channel: Option<&'a str>,
    ) -> PortFuture<'a, bool> {
        use veyndo_shipping::store::method_usage::{Area, usage};
        Box::pin(async move {
            let area = match area {
                MethodArea::Payments => Area::Payments,
                MethodArea::Shipping => Area::Shipping,
            };
            Ok(usage(self, conn, tenant, area, id, channel)
                .await?
                .can_delete)
        })
    }

    fn condition(&self, v: &Value) -> Result<()> {
        marketing::validate_condition(v)
    }
    fn lock<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
    ) -> PortFuture<'a, ()> {
        Box::pin(marketing::lock_config(tx, t))
    }
    fn capture<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        settings: &'a Settings,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            marketing::answers_in_cart(tx, t, &serde_json::json!(settings)).await?;
            payments::capture_configuration::validate(tx, t, settings).await
        })
    }
    fn business_models<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        t: &'a str,
        models: &'a [veyndo_shop::types::settings::BusinessModelRef],
    ) -> PortFuture<'a, ()> {
        Box::pin(crate::modular_commerce::require_published_models(
            conn, t, models,
        ))
    }
    fn locale<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        locale: &'a str,
    ) -> PortFuture<'a, ()> {
        Box::pin(apps::native_lifecycle::validate_active_locale(
            tx, t, locale,
        ))
    }
}
impl axum::extract::FromRef<App> for SettingsHost {
    fn from_ref(app: &App) -> Self {
        SettingsHost {
            core: app.core.clone(),
            guards: Arc::new(Guards),
        }
    }
}
pub(crate) use veyndo_shop::service::settings_writes::{
    get_scope, merchant_config, save_config, save_scope,
};
