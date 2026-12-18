//! The server's implementation of the catalog registries port (languages from the shop store, sales
//! channels from the marketing store), of the listing settings port (language chains and currencies)
//! and of the feed ports (surface apps through the app gateway, the shop's model for enrichment).
use crate::foundation::App;
use serde_json::Value;
use sqlx::PgConnection;
use std::sync::Arc;
use veyndo_catalog::ports::{
    FeedModel, FeedPorts, FeedSurfaces, ListingChain, ListingConfig, ListingSettings, ModelAnswer,
    ProductSales, Registries,
};
use veyndo_core::{PortFuture, Result};

struct Server(veyndo_core::State);

impl Registries for Server {
    fn language_id<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        locale: &'a str,
    ) -> PortFuture<'a, Option<String>> {
        Box::pin(veyndo_shop::store::languages::id_of(conn, locale))
    }
    fn lock_channels<'a>(
        &'a self,
        tx: &'a mut PgConnection,
        tenant: &'a str,
    ) -> PortFuture<'a, Vec<String>> {
        Box::pin(veyndo_marketing::store::channel_ids::lock_ids(tx, tenant))
    }
    fn channels<'a>(&'a self, tenant: &'a str, limit: i64) -> PortFuture<'a, Vec<(String, Value)>> {
        Box::pin(veyndo_marketing::store::channel_ids::first(
            &self.0, tenant, limit,
        ))
    }
}

/// The language chains of the shop's main and content languages (as a storefront request in each
/// of them resolves them) and the currencies of its default sales channel.
struct Listing(App);

impl ListingSettings for Listing {
    fn claim_sales<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        limit: i64,
    ) -> PortFuture<'a, Vec<ProductSales>> {
        Box::pin(async move {
            if !crate::project::process_includes("orders") {
                return Ok(Vec::new());
            }
            let rows = veyndo_orders::store::product_demand::claim_sales(conn, limit).await?;
            Ok(rows
                .into_iter()
                .map(|r| ProductSales {
                    tenant: r.tenant,
                    product_id: r.product_id,
                    units: r.units,
                })
                .collect())
        })
    }
    fn listing<'a>(&'a self, tenant: &'a str) -> PortFuture<'a, ListingConfig> {
        Box::pin(listing_config(&self.0, tenant))
    }
}

async fn listing_config(a: &App, tenant: &str) -> Result<ListingConfig> {
    let (settings, _) = crate::commerce::scoped_config(a, tenant, "default").await?;
    let rows = veyndo_shop::service::read_cache::languages(&a.core).await?;
    let mut chains: Vec<ListingChain> = vec![];
    for locale in std::iter::once(&settings.main_locale).chain(settings.locales.iter()) {
        let Ok((_, ids)) = veyndo_shop::domain::language_selection::select(
            &rows,
            &settings.main_locale,
            Some(locale),
            None,
        ) else {
            continue;
        };
        let key = ids.join(",");
        if chains.iter().any(|c| c.key == key) {
            continue;
        }
        let locales = ids
            .iter()
            .filter_map(|id| rows.iter().find(|r| &r.id == id).map(|r| r.locale.clone()))
            .collect();
        chains.push(ListingChain { key, ids, locales });
    }
    let keys = chains.iter().map(|c| c.key.clone()).collect::<Vec<_>>();
    let currencies = settings.currencies.clone();
    let digest = veyndo_catalog::domain::listing::digest(&keys, &serde_json::json!(currencies));
    Ok(ListingConfig {
        chains,
        currencies,
        digest,
    })
}

/// Surface apps are reached only through the operator-configured, digest-approved app service
/// gateway; the connector service holds the provider credentials.
struct Surfaces(App);

impl FeedSurfaces for Surfaces {
    fn call<'a>(
        &'a self,
        tenant: &'a str,
        app: &'a str,
        action: &'a str,
        input: Value,
    ) -> PortFuture<'a, Value> {
        Box::pin(async move {
            veyndo_app_platform::service::service_call::service_call(
                &crate::apps::service_limits::platform(&self.0),
                tenant,
                app,
                &format!("actions/{action}"),
                &input,
            )
            .await
        })
    }
}

/// Enrichment uses the shop's central model routing and budget, as extraction does.
struct Model(App);

impl FeedModel for Model {
    fn propose<'a>(
        &'a self,
        _tenant: &'a str,
        choice: Value,
        system: &'a str,
        user: String,
        schema: Value,
    ) -> PortFuture<'a, ModelAnswer> {
        Box::pin(async move {
            let choice: Option<veyndo_cognition::inference::Choice> = if choice.is_null() {
                None
            } else {
                Some(
                    serde_json::from_value(choice)
                        .map_err(|_| veyndo_core::bad("Invalid model choice"))?,
                )
            };
            if let Some(choice) = &choice {
                veyndo_studio::service::work_execution::admit_provider(
                    &self.0.models.inference,
                    choice,
                )
                .await?;
            }
            let output = self
                .0
                .models
                .inference
                .structured_for("extraction", choice.as_ref(), system, &user, &schema)
                .await
                .map_err(veyndo_core::Error::from)?;
            Ok(ModelAnswer {
                value: output.value,
                model: output.model,
            })
        })
    }
}

/// Registers the registries, listing settings and feed ports with the process state.
pub(super) fn register(a: &App) {
    veyndo_catalog::ports::register_registries(Arc::new(Server(a.core.clone())));
    veyndo_catalog::ports::register_listing(Arc::new(Listing(a.clone())));
    veyndo_catalog::ports::register_feeds(FeedPorts {
        surfaces: Arc::new(Surfaces(a.clone())),
        model: Arc::new(Model(a.clone())),
    });
}
