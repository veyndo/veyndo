//! Media delivery from S3-compatible object storage behind `MEDIA_STORAGE=object`: public page images get stable CDN URLs, checked files get short-lived signed URLs.
//!
//! PostgreSQL keeps the bytes as the authoritative copy; an object is a content-addressed copy that
//! is written on upload and, for older files, on first delivery. Every access check runs in Core
//! before the redirect; when the object store fails, Core streams the bytes as before.
use crate::domain::object_signature::{
    Credentials, encode, payload_hash, presign_get, sign_delete, sign_put,
};
use crate::store::{assets, page_media};
use crate::types::asset::FileObject;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use veyndo_core::{Result, State};

/// The object storage deployment, read once per process.
pub struct ObjectStore {
    scheme: String,
    host: String,
    bucket: String,
    region: String,
    access_key: String,
    secret: String,
    public_base: String,
    signed_seconds: u64,
    http: reqwest::Client,
}

fn required(key: &str) -> String {
    std::env::var(key)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| panic!("MEDIA_STORAGE=object requires {key}"))
}

/// The configured object store, or `None` when media stay in the database (the default).
/// Invalid configuration stops the process at startup (see [`validate`]).
pub fn configured() -> Option<&'static ObjectStore> {
    static STORE: OnceLock<Option<ObjectStore>> = OnceLock::new();
    STORE
        .get_or_init(|| {
            match std::env::var("MEDIA_STORAGE").as_deref() {
                Err(_) | Ok("database") => return None,
                Ok("object") => {}
                Ok(_) => panic!("Invalid MEDIA_STORAGE: expected database or object"),
            }
            let endpoint = required("MEDIA_OBJECT_ENDPOINT");
            let (scheme, host) = endpoint
                .trim_end_matches('/')
                .split_once("://")
                .filter(|(s, h)| {
                    matches!(*s, "http" | "https") && !h.is_empty() && !h.contains('/')
                })
                .expect("MEDIA_OBJECT_ENDPOINT must be http(s)://host[:port]");
            let signed_seconds = std::env::var("MEDIA_SIGNED_URL_SECONDS")
                .map(|v| v.parse().expect("Invalid MEDIA_SIGNED_URL_SECONDS"))
                .unwrap_or(300);
            assert!(
                (30..=3600).contains(&signed_seconds),
                "Invalid MEDIA_SIGNED_URL_SECONDS: expected 30..3600"
            );
            Some(ObjectStore {
                scheme: scheme.into(),
                host: host.into(),
                bucket: required("MEDIA_OBJECT_BUCKET"),
                region: std::env::var("MEDIA_OBJECT_REGION").unwrap_or("us-east-1".into()),
                access_key: required("MEDIA_OBJECT_ACCESS_KEY_ID"),
                secret: required("MEDIA_OBJECT_SECRET_ACCESS_KEY"),
                public_base: required("MEDIA_PUBLIC_BASE_URL")
                    .trim_end_matches('/')
                    .into(),
                signed_seconds,
                http: reqwest::Client::builder()
                    .timeout(Duration::from_secs(20))
                    .redirect(reqwest::redirect::Policy::none())
                    .build()
                    .expect("object storage client"),
            })
        })
        .as_ref()
}

/// Reads the configuration at startup so a wrong value never surfaces in a request.
pub fn validate() {
    let _ = configured();
}

/// The content-addressed key of a public page image.
pub fn public_key(tenant: &str, digest: &str) -> String {
    format!("public/{tenant}/site-media/{digest}")
}

/// The content-addressed key of a checked product file.
pub fn private_key(tenant: &str, digest: &str) -> String {
    format!("private/{tenant}/assets/{digest}")
}

/// Where every object of a shop lies.
fn shop_prefixes(tenant: &str) -> [String; 2] {
    [format!("public/{tenant}/"), format!("private/{tenant}/")]
}

/// The keys in an answer of `ListObjectsV2`. The keys of a shop hold its id and digests, so none carries an escape.
fn listed(answer: &str) -> Option<Vec<String>> {
    answer.contains("<ListBucketResult").then_some(())?;
    answer
        .split("<Key>")
        .skip(1)
        .map(|rest| Some(rest.split_once("</Key>")?.0.to_owned()))
        .collect()
}

fn amz_date(epoch: u64) -> String {
    chrono::DateTime::from_timestamp(epoch as i64, 0)
        .expect("valid time")
        .format("%Y%m%dT%H%M%SZ")
        .to_string()
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl ObjectStore {
    fn credentials(&self) -> Credentials<'_> {
        Credentials {
            access_key: &self.access_key,
            secret: &self.secret,
            region: &self.region,
        }
    }

    fn path(&self, key: &str) -> String {
        format!("/{}/{key}", self.bucket)
    }

    /// Writes one object; the key is content-addressed, so a repeated write is harmless.
    pub async fn put(&self, key: &str, mime: &str, bytes: &[u8]) -> Result<()> {
        let path = self.path(key);
        let hash = payload_hash(bytes);
        let headers = sign_put(
            &self.credentials(),
            &self.host,
            &path,
            &amz_date(now()),
            &hash,
            mime,
        );
        let mut request = self
            .http
            .put(format!(
                "{}://{}{}",
                self.scheme,
                self.host,
                encode(&path, true)
            ))
            .body(bytes.to_vec());
        for (name, value) in headers {
            request = request.header(name, value);
        }
        let response = request.send().await.map_err(|_| unavailable())?;
        if !response.status().is_success() {
            return Err(unavailable());
        }
        Ok(())
    }

    /// Removes one object; an object that is not there is removed already.
    async fn remove(&self, key: &str) -> Result<()> {
        let path = self.path(key);
        let mut request = self.http.delete(format!(
            "{}://{}{}",
            self.scheme,
            self.host,
            encode(&path, true)
        ));
        for (name, value) in sign_delete(&self.credentials(), &self.host, &path, &amz_date(now())) {
            request = request.header(name, value);
        }
        let status = request.send().await.map_err(|_| unavailable())?.status();
        if status.is_success() || status == reqwest::StatusCode::NOT_FOUND {
            return Ok(());
        }
        Err(unavailable())
    }

    /// The first keys below `prefix`, at most as many as the storage names in one answer.
    async fn keys(&self, prefix: &str) -> Result<Vec<String>> {
        let path = format!("/{}", self.bucket);
        let query = presign_get(
            &self.credentials(),
            &self.host,
            &path,
            &amz_date(now()),
            60,
            &[("list-type", "2"), ("prefix", prefix)],
        );
        let answer = self
            .http
            .get(format!(
                "{}://{}{}?{query}",
                self.scheme,
                self.host,
                encode(&path, true)
            ))
            .send()
            .await
            .map_err(|_| unavailable())?;
        if !answer.status().is_success() {
            return Err(unavailable());
        }
        let text = answer.text().await.map_err(|_| unavailable())?;
        listed(&text).ok_or_else(unavailable)
    }

    /// The CDN URL of a public object.
    pub fn public_url(&self, key: &str) -> String {
        format!("{}/{}", self.public_base, encode(key, true))
    }

    /// A signed download URL valid for at least the configured seconds. The signing time is
    /// rounded down to the window, so repeated requests share one cacheable URL per window.
    pub fn signed_url(&self, key: &str, mime: &str, disposition: &str) -> String {
        self.signed_url_at(key, mime, disposition, now())
    }

    fn signed_url_at(&self, key: &str, mime: &str, disposition: &str, at: u64) -> String {
        let window = self.signed_seconds;
        let start = at - at % window;
        let path = self.path(key);
        let query = presign_get(
            &self.credentials(),
            &self.host,
            &path,
            &amz_date(start),
            2 * window,
            &[
                ("response-cache-control", "private, max-age=300"),
                ("response-content-disposition", disposition),
                ("response-content-type", mime),
            ],
        );
        format!(
            "{}://{}{}?{query}",
            self.scheme,
            self.host,
            encode(&path, true)
        )
    }
}

/// A signed URL of a checked product file (attachment, model preview, paid download), after the
/// caller has run every access check. Copies the bytes on first use.
pub async fn private_url(
    a: &State,
    store: &ObjectStore,
    tenant: &str,
    id: &str,
    file: &FileObject,
) -> Result<String> {
    let key = private_key(tenant, &file.digest);
    if file.object_key.as_deref() != Some(key.as_str()) {
        let bytes = assets::content(a, tenant, id, &file.digest)
            .await?
            .ok_or_else(unavailable)?;
        store.put(&key, &file.mime, &bytes).await?;
        assets::set_object_key(a, tenant, id, &file.digest, &key).await?;
    }
    let disposition = format!("attachment; filename=\"{}\"", file.filename);
    Ok(store.signed_url(&key, &file.mime, &disposition))
}

/// The CDN URL of a public page image; copies the bytes on first use.
pub async fn page_image_url(
    a: &State,
    store: &ObjectStore,
    tenant: &str,
    id: &str,
    image: &page_media::DeliveredObject,
) -> Result<String> {
    let key = public_key(tenant, &image.digest);
    if image.object_key.as_deref() != Some(key.as_str()) {
        let bytes = page_media::delivered(a, tenant, id)
            .await?
            .ok_or_else(unavailable)?;
        store.put(&key, &image.mime, &bytes.content).await?;
        page_media::set_object_key(a, tenant, id, &image.digest, &key).await?;
    }
    Ok(store.public_url(&key))
}

/// Removes every object of a shop that leaves, also one no row names any more; returns how many there were.
/// The bucket itself is asked, so the answer holds for what is stored and not for what is noted here.
pub async fn forget_shop(tenant: &str) -> Result<usize> {
    let Some(store) = configured() else {
        return Ok(0);
    };
    let mut removed = 0;
    for prefix in shop_prefixes(tenant) {
        let mut last = Vec::new();
        loop {
            let keys = store.keys(&prefix).await?;
            if keys.is_empty() {
                break;
            }
            if keys == last {
                // The bucket takes the request and keeps the objects.
                return Err(unavailable());
            }
            for key in &keys {
                store.remove(key).await?;
            }
            removed += keys.len();
            last = keys;
        }
    }
    Ok(removed)
}

/// Copies a newly stored file; a failure is retried on its first delivery.
pub async fn copy_new(a: &State, tenant: &str, id: &str, mime: &str, bytes: &[u8], digest: &str) {
    let Some(store) = configured() else {
        return;
    };
    let key = private_key(tenant, digest);
    if store.put(&key, mime, bytes).await.is_ok() {
        let _ = assets::set_object_key(a, tenant, id, digest, &key).await;
    }
}

/// A redirect to an object; `cache` governs only the redirect, never the object.
pub fn redirect(url: &str, cache: &'static str) -> Response {
    match HeaderValue::from_str(url) {
        Ok(location) => (
            StatusCode::FOUND,
            [
                (header::LOCATION, location),
                (header::CACHE_CONTROL, HeaderValue::from_static(cache)),
            ],
        )
            .into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn unavailable() -> veyndo_core::Error {
    veyndo_core::Error(
        veyndo_core::StatusCode::SERVICE_UNAVAILABLE,
        "Object storage unavailable".into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> ObjectStore {
        ObjectStore {
            scheme: "http".into(),
            host: "127.0.0.1:9000".into(),
            bucket: "media".into(),
            region: "us-east-1".into(),
            access_key: "key".into(),
            secret: "secret".into(),
            public_base: "https://cdn.example".into(),
            signed_seconds: 300,
            http: reqwest::Client::new(),
        }
    }

    #[test]
    fn signed_urls_are_stable_within_a_window_and_change_after_it() {
        let s = store();
        let a = s.signed_url_at("private/t/assets/d", "image/png", "inline", 1_000_000_200);
        let b = s.signed_url_at("private/t/assets/d", "image/png", "inline", 1_000_000_499);
        let c = s.signed_url_at("private/t/assets/d", "image/png", "inline", 1_000_000_500);
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!(a.starts_with("http://127.0.0.1:9000/media/private/t/assets/d?"));
        assert!(a.contains("X-Amz-Expires=600"));
    }

    #[test]
    fn a_listing_names_its_keys_and_any_other_answer_is_no_empty_one() {
        let two = "<?xml version=\"1.0\"?><ListBucketResult><Prefix>public/a/</Prefix><Contents><Key>public/a/site-media/1</Key></Contents><Contents><Key>public/a/site-media/2</Key></Contents></ListBucketResult>";
        assert_eq!(
            listed(two).unwrap(),
            ["public/a/site-media/1", "public/a/site-media/2"]
        );
        assert_eq!(listed("<ListBucketResult/>").unwrap(), [""; 0]);
        assert!(listed("<html>Sign in</html>").is_none());
        for key in [public_key("a", "1"), private_key("a", "1")] {
            assert!(shop_prefixes("a").iter().any(|p| key.starts_with(p)));
            assert!(!shop_prefixes("ab").iter().any(|p| key.starts_with(p)));
        }
    }

    #[test]
    fn keys_separate_public_and_private_objects_per_shop() {
        assert_eq!(public_key("shop", "ab"), "public/shop/site-media/ab");
        assert_eq!(private_key("shop", "ab"), "private/shop/assets/ab");
        assert_eq!(
            store().public_url("public/shop/site-media/ab"),
            "https://cdn.example/public/shop/site-media/ab"
        );
    }
}
