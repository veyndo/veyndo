//! Binary assets are immutable, staged independently through metadata/digest units; paid entitlements never clone.
use super::staging_documents::Tx;
use crate::domain::views::Identified;
use crate::domain::views::MediaUrl;
use crate::ports::ReleasePath;
use serde::Deserialize;
use serde_json::{Map, Value};
use veyndo_catalog::store::{page_media, staging as catalog};
use veyndo_core::document::{lenient, view};
use veyndo_core::document_release::child;
use veyndo_core::{Error, Result, bad, conflict};

/// Adds every asset as a release unit by metadata and digest, never by content.
pub async fn snapshot_assets(
    tx: &mut Tx<'_>,
    t: &str,
    result: &mut Map<String, Value>,
) -> Result<()> {
    let rows = catalog::assets(tx, t).await?;
    for v in rows {
        result.insert(format!("asset:{}", view::<Identified>(&v).id.unwrap()), v);
    }
    // Page images are their own release units: identity and digest, never the bytes.
    for v in page_media::snapshot(tx, t).await? {
        result.insert(
            format!("sitemedia:{}", view::<Identified>(&v).id.unwrap()),
            v,
        );
    }
    Ok(())
}
/// The bytes of a file live only in the shop that has it, so a deleted one cannot come back from the history.
fn deleted(kind: &str, id: &str) -> Error {
    let key = format!("{kind}:{id}");
    Error::conflict_at(
        &child("/release/file", &key),
        format!("The file of {key} was deleted; a release keeps only its name and digest"),
    )
}
/// Publishes one page image into the live shop.
pub async fn publish_page_media(tx: &mut Tx<'_>, shops: ReleasePath<'_>, id: &str) -> Result<()> {
    if let Some(stage) = shops.stage() {
        return page_media::publish(tx, shops.live, stage, id).await;
    }
    if page_media::exists(tx, shops.live, id).await? {
        Ok(())
    } else {
        Err(deleted("sitemedia", id))
    }
}
/// A published page must not show an image whose bytes stayed in the sandbox.
pub async fn validate_page_media(tx: &mut Tx<'_>, live: &str, fields: &Value) -> Result<()> {
    let mut ids = vec![];
    collect_page_media(fields, &mut ids);
    for id in ids {
        if !page_media::exists(tx, live, &id).await? {
            return Err(conflict("Publish the page's images together with the page"));
        }
    }
    Ok(())
}
fn collect_page_media(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(s) => {
            if let Some(rest) = s.strip_prefix("/store-api/site-media/") {
                let id = rest.split(['?', '#']).next().unwrap_or_default();
                if !id.is_empty() && id.len() <= 100 && !out.iter().any(|x| x == id) {
                    out.push(id.to_string());
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|v| collect_page_media(v, out)),
        Value::Object(fields) => fields.values().for_each(|v| collect_page_media(v, out)),
        _ => {}
    }
}
/// What of an asset can change; the bytes of an id never do.
#[derive(Deserialize, Default)]
#[serde(default)]
struct AssetUnit {
    title: Value,
    #[serde(deserialize_with = "lenient")]
    public: Option<bool>,
}
/// Publishes one asset; its product must already exist in the live shop.
pub async fn publish_asset(
    tx: &mut Tx<'_>,
    shops: ReleasePath<'_>,
    id: &str,
    value: &Value,
) -> Result<()> {
    if let Some(stage) = shops.stage() {
        let product = catalog::asset_product(tx, shops.live, stage, id).await?;
        if product.is_none() {
            return Err(conflict("Publish this asset together with its product"));
        }
        catalog::copy_asset(tx, shops.live, stage, id).await?;
    }
    let unit: AssetUnit = view(value);
    let public = unit.public.unwrap_or(false);
    if catalog::describe_asset(tx, shops.live, id, &unit.title, public).await? {
        Ok(())
    } else {
        Err(deleted("asset", id))
    }
}

/// The asset of this shop a picture of a product shows, if it is one.
fn own_asset(item: &Value) -> Result<Option<String>> {
    let url = view::<MediaUrl>(item).url;
    let Some(url) = url.filter(|url| url.starts_with("/store-api/assets/")) else {
        return Ok(None);
    };
    let url = reqwest::Url::parse(&format!("https://local{url}"))
        .map_err(|_| bad("Invalid local asset URL"))?;
    let asset = url
        .path()
        .strip_prefix("/store-api/assets/")
        .filter(|asset| !asset.is_empty() && asset.len() <= 100)
        .ok_or(bad("Invalid local asset identity"))?;
    Ok(Some(asset.to_owned()))
}

/// A selected product must not publish an image URL whose private bytes were omitted from the same release.
pub async fn validate_product_media(
    tx: &mut Tx<'_>,
    live: &str,
    current: &Value,
    keys: &[String],
) -> Result<()> {
    let mut shown = Vec::new();
    for key in keys.iter().filter(|key| key.starts_with("product:")) {
        let media = current.get(key).and_then(|product| product.get("media"));
        let media = media
            .and_then(Value::as_array)
            .ok_or(bad("Product media must be an array"))?;
        for item in media {
            shown.extend(own_asset(item)?.map(|asset| (key, asset)));
        }
    }
    if shown.is_empty() {
        return Ok(());
    }
    let assets: Vec<String> = shown.iter().map(|(_, asset)| asset.clone()).collect();
    let public = catalog::public_attachments(tx, live, &assets).await?;
    match shown.iter().find(|(_, asset)| !public.contains(asset)) {
        Some((key, asset)) => Err(Error::conflict_at(
            &child("/release/unit", key),
            format!(
                "Product {} needs its image asset {asset}; include that asset in this release",
                key.trim_start_matches("product:")
            ),
        )),
        None => Ok(()),
    }
}
