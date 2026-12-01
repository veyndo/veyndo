//! Page media routes: merchant upload and library, public image delivery by shop scope (a CDN redirect when object storage is configured).
use crate::http::ingestion;
use crate::service::media_objects;
use crate::service::page_media as service;
use crate::store::page_media;
use axum::Json;
use axum::extract::{Multipart, Path, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use serde_json::Value;
use veyndo_core::shop_scope::tenant;
use veyndo_core::{Error, RequestContext, Result, StatusCode};

pub async fn upload(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    multipart: Multipart,
) -> Result<Json<Value>> {
    let upload = ingestion::parse(multipart, false).await?;
    service::persist(&a, &h, upload).await.map(Json)
}
pub async fn list(State(a): State<veyndo_core::State>, h: RequestContext) -> Result<Json<Value>> {
    service::list(&a, &h).await.map(Json)
}
/// Public delivery: page images are part of published pages, so they load like any page asset.
pub async fn image(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Response> {
    let tenant = tenant(&h)?;
    if let Some(store) = media_objects::configured() {
        let image = page_media::delivered_object(&a, &tenant, &id)
            .await?
            .ok_or(Error(StatusCode::NOT_FOUND, "Image not found".into()))?;
        // Content-addressed: the redirect and the CDN copy stay valid as long as the image exists.
        if let Ok(url) = media_objects::page_image_url(&a, store, &tenant, &id, &image).await {
            return Ok(media_objects::redirect(&url, "public, max-age=3600"));
        }
    }
    let file = page_media::delivered(&a, &tenant, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Image not found".into()))?;
    Ok((
        [
            (header::CONTENT_TYPE, file.mime),
            (
                header::CACHE_CONTROL,
                "public, max-age=86400, immutable".into(),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
            (header::CONTENT_SECURITY_POLICY, "default-src 'none'".into()),
        ],
        file.content,
    )
        .into_response())
}
