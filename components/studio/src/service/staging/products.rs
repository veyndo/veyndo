//! Selected products publish before their image assets and in native parent-before-variant order, without copying stock.
use super::release::product_number;
use super::snapshot::{Tx, product_content};
use crate::store::staging_assets::validate_product_media;
use crate::store::staging_snapshot::{free_numbers, product_exists};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_catalog::store::categories::exists as category_exists;
use veyndo_core::document::{lenient, view};
use veyndo_core::document_release::child;
use veyndo_core::{Error, Result, bad, conflict};
/// What a product refers to in its shop.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Parented {
    #[serde(deserialize_with = "lenient")]
    parent_id: Option<String>,
    #[serde(rename = "categoryIds")]
    category_ids: Vec<String>,
}
/// Names the product a refusal is about.
fn named(id: &str) -> impl FnOnce(Error) -> Error {
    move |refusal| refusal.or_at(|| child("/release/unit", &format!("product:{id}")))
}
/// A variant without the product it belongs to.
fn orphaned() -> Error {
    conflict("Publish the variant's parent product in the same release first")
}
/// Asks for what can refuse products the shop already has, without writing one: their parents, categories and pictures.
/// Writing a product takes many statements, and a review of a large release would hold up every order for that long.
pub async fn admit(tx: &mut Tx<'_>, live: &str, current: &Value, keys: &[String]) -> Result<()> {
    let (mut parents, mut categories) = (BTreeMap::new(), BTreeMap::new());
    for (id, key) in keys
        .iter()
        .filter_map(|key| Some((key.strip_prefix("product:")?, key)))
    {
        let product: Parented = view(&current[key]);
        for category in product.category_ids {
            categories.entry(category).or_insert(id);
        }
        if let Some(parent) = product.parent_id {
            parents.entry(parent).or_insert(id);
        }
    }
    for (parent, id) in parents {
        if !product_exists(tx, live, &parent).await? {
            return Err(named(id)(orphaned()));
        }
    }
    for (category, id) in categories {
        if !category_exists(tx, live, &category).await? {
            return Err(named(id)(bad("Category unavailable in this shop")));
        }
    }
    validate_product_media(tx, live, current, keys).await
}
/// Publishes the selected products parents first.
pub async fn publish(tx: &mut Tx<'_>, live: &str, current: &Value, keys: &[String]) -> Result<()> {
    let mut waiting: BTreeSet<&str> = keys
        .iter()
        .filter_map(|key| key.strip_prefix("product:"))
        .collect();
    // Two products of one release may swap their numbers, so a number another one takes is free before either is written.
    let ids: Vec<String> = waiting.iter().map(|id| (*id).to_owned()).collect();
    let number = |id: &String| product_number(&current[format!("product:{id}")]);
    let numbered: Vec<(String, String)> = ids
        .iter()
        .filter_map(|id| Some((id.clone(), number(id)?.to_owned())))
        .collect();
    free_numbers(tx, live, &ids, &numbered).await?;
    while !waiting.is_empty() {
        let mut later = BTreeSet::new();
        for id in &waiting {
            let value = &current[format!("product:{id}")];
            if let Some(parent) = view::<Parented>(value).parent_id.as_deref() {
                if waiting.contains(parent) {
                    later.insert(*id);
                    continue;
                }
                let exists = product_exists(tx, live, parent).await?;
                if !exists {
                    return Err(named(id)(orphaned()));
                }
            }
            product_content(tx, live, value).await.map_err(named(id))?;
        }
        if later.len() == waiting.len() {
            return Err(conflict("Selected product parents form a cycle"));
        }
        waiting = later;
    }
    Ok(())
}
