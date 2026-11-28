//! Image evidence uses owned product assets and page images, bundled demo fixtures or DNS-pinned public HTTPS; decoded thumbnails strip metadata before inference.
use crate::ports::PublicEgress;
use crate::store::product_reads::owned_image;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::Value;
use veyndo_core::document::{lenient, view};
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad};
use veyndo_identity::{merchant, permit};
/// The bounded PNG thumbnail of the image at `url`, or none when the URL is no pixel evidence.
pub async fn read(
    egress: &dyn PublicEgress,
    a: &State,
    h: &RequestContext,
    url: &str,
) -> Result<Option<String>> {
    if url.is_empty() {
        return Ok(None);
    }
    let bytes = if let Some(path) = url.strip_prefix("/store-api/assets/") {
        permit(h, "catalog.read")?;
        let id = path.split('?').next().unwrap_or("");
        let bytes = owned_image(&a.db, &merchant(h)?, id).await?;
        bytes.ok_or(Error(
            StatusCode::NOT_FOUND,
            "Owned image unavailable".into(),
        ))?
    } else if let Some(path) = url.strip_prefix("/store-api/site-media/") {
        // The shop's own page images: read from the catalog's page media, never fetched over HTTP.
        permit(h, "channels.read")?;
        let id = path.split(['?', '#']).next().unwrap_or("");
        veyndo_catalog::store::page_media::delivered(a, &merchant(h)?, id)
            .await?
            .map(|f| f.content)
            .ok_or(Error(
                StatusCode::NOT_FOUND,
                "Page image unavailable".into(),
            ))?
    } else if bundled_demo(url) {
        let path = format!("frontend/dist{url}");
        if tokio::fs::metadata(&path)
            .await
            .map_or(true, |m| m.len() > 8 * 1024 * 1024)
        {
            return Ok(None);
        }
        tokio::fs::read(path)
            .await
            .map_err(|_| bad("Bundled caption image unavailable"))?
    } else if url.starts_with('/') && !url.starts_with("//") {
        // Generated SVG/static previews are not pixel evidence. No internal URL is requested.
        return Ok(None);
    } else {
        let parsed = reqwest::Url::parse(url).map_err(|_| bad("Invalid caption image URL"))?;
        if !parsed.username().is_empty() || parsed.password().is_some() {
            return Err(bad("Caption image credentials are forbidden"));
        }
        let client = egress.client(&parsed).await?;
        let response = client
            .get(parsed)
            .timeout(std::time::Duration::from_secs(8))
            .send()
            .await;
        let Ok(mut response) = response else {
            return Ok(None);
        };
        if !response.status().is_success() {
            return Ok(None);
        }
        let mut bytes = vec![];
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| bad("Caption image interrupted"))?
        {
            if bytes.len() + chunk.len() > 8 * 1024 * 1024 {
                return Err(bad("Caption image exceeds 8 MiB"));
            }
            bytes.extend(chunk);
        }
        bytes
    };
    tokio::task::spawn_blocking(move || thumbnail(&bytes))
        .await
        .map_err(|_| bad("Caption image worker failed"))?
}
fn bundled_demo(url: &str) -> bool {
    let template: serde_json::Value =
        serde_json::from_str(include_str!("../../../../fixtures/fashion-catalog.json"))
            .unwrap_or_default();
    view::<Template>(&template).products.is_some_and(|ps| {
        ps.iter().any(|p| {
            view::<TemplateProduct>(p).media.is_some_and(|ms| {
                ms.iter()
                    .any(|m| view::<Media>(m).url.as_deref() == Some(url))
            })
        })
    })
}
fn thumbnail(bytes: &[u8]) -> Result<Option<String>> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| bad("Caption image format unavailable"))?;
    if !matches!(
        reader.format(),
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP)
    ) {
        return Ok(None);
    }
    let mut reader = reader;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let image = reader
        .decode()
        .map_err(|_| bad("Invalid or oversized caption image"))?
        .thumbnail(768, 768);
    let mut png = std::io::Cursor::new(vec![]);
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|_| bad("Caption image encoding failed"))?;
    if png.get_ref().len() > 1024 * 1024 {
        return Err(bad("Caption thumbnail exceeds 1 MiB"));
    }
    Ok(Some(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(png.into_inner())
    )))
}
/// The bundled demo catalogue's products.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Template {
    #[serde(deserialize_with = "lenient")]
    products: Option<Vec<Value>>,
}

/// A demo product's media.
#[derive(Deserialize, Default)]
#[serde(default)]
struct TemplateProduct {
    #[serde(deserialize_with = "lenient")]
    media: Option<Vec<Value>>,
}

/// One demo media file.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Media {
    #[serde(deserialize_with = "lenient")]
    url: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::{bundled_demo, thumbnail};
    #[test]
    fn bundled_images_require_exact_public_fixture_paths() {
        assert!(bundled_demo("/media/demo/fashion/coat.webp"));
        for url in [
            "/media/demo/fashion/../secrets.webp",
            "/media/demo/fashion/coat.webp?secret=true",
            "/assets/private.png",
        ] {
            assert!(!bundled_demo(url));
        }
    }
    #[test]
    fn evidence_is_a_decoded_bounded_thumbnail() {
        assert!(thumbnail(b"<svg onload=alert(1)>").unwrap().is_none());
        assert!(thumbnail(b"\x89PNG\r\n\x1a\ninvalid").is_err());
        let mut png = std::io::Cursor::new(vec![]);
        image::DynamicImage::new_rgb8(900, 100)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        assert!(
            thumbnail(png.get_ref())
                .unwrap()
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
    }
}
