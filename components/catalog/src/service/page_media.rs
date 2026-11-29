//! Page media uploads: images only (PNG, JPEG, WebP, sniffed), at most 8 MiB each and 500 per shop; immutable once stored.
use crate::domain::asset_file::validate_bytes;
use crate::store::page_media;
use crate::types::asset::Upload;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use veyndo_core::{RequestContext, Result, State, bad, uid};
use veyndo_identity::{merchant, permit};

/// At most this many images per shop.
pub const LIMIT: i64 = 500;
const TYPES: [&str; 3] = ["image/png", "image/jpeg", "image/webp"];

/// The address a page stores for an image; the renderer adds the shop it is shown in, so a
/// released page keeps the same address in the sandbox and in the live shop.
pub fn url(id: &str) -> String {
    format!("/store-api/site-media/{id}")
}
/// Stores one uploaded image of the shop.
pub async fn persist(a: &State, h: &RequestContext, upload: Upload) -> Result<Value> {
    let tenant = merchant(h)?;
    permit(h, "channels.manage")?;
    if !TYPES.contains(&upload.mime.as_str()) {
        return Err(bad("Upload a PNG, JPEG or WebP image"));
    }
    validate_bytes(&upload.mime, &upload.bytes)?;
    let filename = upload
        .filename
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '"' | '\\' | '/'))
        .take(120)
        .collect::<String>();
    let id = uid();
    let digest = format!("{:x}", Sha256::digest(&upload.bytes));
    let mut tx = a.db.begin().await?;
    page_media::lock(&mut tx, &tenant).await?;
    if page_media::count(&mut tx, &tenant).await? >= LIMIT {
        return Err(bad("This shop already holds 500 page images"));
    }
    page_media::insert(
        &mut tx,
        &tenant,
        &id,
        (&filename, &upload.mime, &upload.bytes),
        &digest,
        h.principal.user.as_deref(),
    )
    .await?;
    tx.commit().await?;
    Ok(
        json!({"id":id,"url":url(&id),"filename":filename,"mime":upload.mime,"digest":digest,"bytes":upload.bytes.len()}),
    )
}
/// The shop's newest images for the designer's library.
pub async fn list(a: &State, h: &RequestContext) -> Result<Value> {
    let tenant = merchant(h)?;
    permit(h, "channels.read")?;
    let rows = page_media::list(a, &tenant, 200).await?;
    Ok(
        json!({"elements":rows.iter().map(|r| json!({"id":r.id,"url":url(&r.id),"filename":r.filename,"mime":r.mime,"digest":r.digest,"bytes":r.bytes})).collect::<Vec<_>>()}),
    )
}
