//! Selected products publish before their image assets and in native parent-before-variant order, without copying stock.
use super::release::product_number;
use super::snapshot::{Tx, product_content};
use crate::store::staging_snapshot::{free_numbers, product_exists};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;
use veyndo_core::document::{lenient, view};
use veyndo_core::{Result, conflict};
/// A product's parent.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Parented {
    #[serde(deserialize_with = "lenient")]
    parent_id: Option<String>,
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
                    return Err(conflict(
                        "Publish the variant's parent product in the same release first",
                    ));
                }
            }
            product_content(tx, live, value).await?;
        }
        if later.len() == waiting.len() {
            return Err(conflict("Selected product parents form a cycle"));
        }
        waiting = later;
    }
    Ok(())
}
