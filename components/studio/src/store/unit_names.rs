//! What the shop calls products, categories, rules, flows, promotions and sales channels today, by the key of their release unit. A unit the shop no longer has is left out.
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use veyndo_core::document::view;
use veyndo_core::localized::{Text, pick};
use veyndo_core::{RequestContext, Result, State};
use veyndo_shop::service::{language::language_context, read_cache};

/// What a category is called in each language.
#[derive(Default, Deserialize)]
struct Translated {
    #[serde(default)]
    translations: HashMap<String, Named>,
}
#[derive(Default, Deserialize)]
struct Named {
    name: Option<String>,
}
/// The one of these texts per language that is shown.
fn shown(names: HashMap<String, Option<String>>, locale: &str, main: &str) -> Option<String> {
    let texts = names
        .into_iter()
        .map(|(language, name)| {
            let description = None;
            (language, Text { name, description })
        })
        .collect();
    pick(&texts, locale, main, false).map(str::to_owned)
}

/// The names of these units in the language of the reader, else in the main language of the shop.
pub async fn read(
    a: &State,
    h: &RequestContext,
    t: &str,
    keys: &[&str],
) -> Result<BTreeMap<String, String>> {
    let ids = |kinds: &[&str]| -> Vec<String> {
        let mut ids: Vec<String> = keys
            .iter()
            .filter_map(|key| key.split_once(':'))
            .filter(|(kind, _)| kinds.contains(kind))
            .map(|(_, id)| id.to_owned())
            .collect();
        ids.sort();
        ids.dedup();
        ids
    };
    let (locale, chain) = language_context(a, h).await?;
    let (settings, _) = read_cache::config(a, t).await?;
    let main = &settings.main_locale;
    let mut names = BTreeMap::new();
    let products = ids(&["product"]);
    if !products.is_empty() {
        let known = veyndo_catalog::store::references::names(&a.db, t, &chain, &products).await?;
        names.extend(
            known
                .into_iter()
                .map(|(id, name)| (format!("product:{id}"), name)),
        );
    }
    let categories = ids(&["category"]);
    if !categories.is_empty() {
        for node in veyndo_catalog::store::categories::by_ids(a, t, &categories).await? {
            let texts = view::<Translated>(&node.data).translations.into_iter();
            let texts = texts.map(|(language, text)| (language, text.name));
            if let Some(name) = shown(texts.collect(), &locale, main) {
                names.insert(format!("category:{}", node.id), name);
            }
        }
    }
    let definitions = ids(&["rule", "flow", "promotion", "channel"]);
    if !definitions.is_empty() {
        let known = veyndo_marketing::store::references::names(&a.db, t, &definitions).await?;
        for (key, name) in known {
            let name = match name {
                Value::String(name) => Some(name),
                texts => shown(view(&texts), &locale, main),
            };
            if let Some(name) = name.filter(|_| keys.contains(&key.as_str())) {
                names.insert(key, name);
            }
        }
    }
    Ok(names)
}
