//! The server's implementation of the catalog registries port (languages from the shop store, sales
//! channels from the marketing store) and of the listing settings port (language chains and currencies).
use crate::foundation::App;
use serde_json::Value;
use sqlx::PgConnection;
use std::sync::Arc;
use veyndo_catalog::ports::{ListingChain, ListingConfig, ListingSettings, Registries};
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

/// Registers the registries and listing settings ports with the process state.
pub(super) fn register(a: &App) {
    veyndo_catalog::ports::register_registries(Arc::new(Server(a.core.clone())));
    veyndo_catalog::ports::register_listing(Arc::new(Listing(a.clone())));
}
