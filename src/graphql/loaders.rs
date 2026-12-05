//! Per-request batch loaders: every relation a list can select is read with one owner call per batch, never per row.
use super::Call;
use super::merchant::{MerchantCategory, category};
use super::storefront::{Product, product};
use async_graphql::dataloader::{DataLoader, Loader};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use veyndo_catalog::types::catalog_page::CatalogCriteria;
use veyndo_core::document::{lenient_list, view};

/// The most products one catalogue read returns (`CatalogCriteria::page_size`).
const PRODUCT_BATCH: usize = 100;
/// Category IDs per `merchant.categories` read.
const CATEGORY_BATCH: usize = 200;

/// The `elements` of a catalogue or category page.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Elements {
    #[serde(deserialize_with = "lenient_list")]
    elements: Vec<Value>,
}

/// Storefront products by ID through the same priced catalogue read as `POST /store-api/product` with `ids`.
pub(crate) struct StorefrontProducts(Arc<Call>);
pub(crate) fn storefront_products(call: &Arc<Call>) -> DataLoader<StorefrontProducts> {
    DataLoader::new(
        StorefrontProducts(call.clone()),
        veyndo::tenant_scope::spawn,
    )
    .max_batch_size(PRODUCT_BATCH)
}
impl Loader<String> for StorefrontProducts {
    type Value = Product;
    type Error = async_graphql::Error;
    async fn load(&self, keys: &[String]) -> Result<HashMap<String, Product>, Self::Error> {
        let c = &self.0;
        c.admit()?;
        let criteria: CatalogCriteria =
            serde_json::from_value(json!({"ids":keys,"limit":keys.len()}))
                .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let page = Box::pin(crate::catalog_routes::catalog_view(
            c.app.clone(),
            c.h.clone(),
            criteria,
        ))
        .await
        .map_err(super::problem)?;
        Ok(view::<Elements>(&json!(page))
            .elements
            .into_iter()
            .map(product)
            .filter_map(|p| Some((p.key()?.to_owned(), p)))
            .collect())
    }
}

/// Merchant categories by ID through one `merchant.categories` operation with comma-separated `ids`.
pub(crate) struct MerchantCategories(Arc<Call>);
pub(crate) fn merchant_categories(call: &Arc<Call>) -> DataLoader<MerchantCategories> {
    DataLoader::new(
        MerchantCategories(call.clone()),
        veyndo::tenant_scope::spawn,
    )
    .max_batch_size(CATEGORY_BATCH)
}
impl Loader<String> for MerchantCategories {
    type Value = MerchantCategory;
    type Error = async_graphql::Error;
    async fn load(
        &self,
        keys: &[String],
    ) -> Result<HashMap<String, MerchantCategory>, Self::Error> {
        let page = self
            .0
            .operation("merchant.categories", json!({"ids":keys.join(",")}))
            .await?;
        Ok(view::<Elements>(&page)
            .elements
            .into_iter()
            .map(category)
            .filter_map(|c| Some((c.key()?.to_owned(), c)))
            .collect())
    }
}
