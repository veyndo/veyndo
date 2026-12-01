//! Web Bot Auth key directories: the server fetches a covered `Signature-Agent` JWK Set through its pinned public egress (HTTPS, public addresses, no redirects) with a size limit, a short timeout and a bounded cache; a failed fetch never evicts a cached key set.
use super::metrics::{Event, record};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use veyndo_core::PortFuture;
use veyndo_identity::ports::KeyDirectories;

/// The media type the draft registers for a key directory.
pub(crate) const MEDIA_TYPE: &str = "application/http-message-signatures-directory+json";
/// The largest directory body read.
const MAX_BYTES: usize = 64 * 1024;
/// The most keys considered in one directory.
const MAX_KEYS: usize = 32;
/// Cached directories, and how long a failure is remembered.
const MAX_ENTRIES: usize = 256;
const NEGATIVE: Duration = Duration::from_secs(300);
const DEFAULT_TTL: Duration = Duration::from_secs(3600);

type Cache = Mutex<HashMap<String, (Instant, Option<Value>)>>;

fn cache() -> &'static Cache {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// How long a fetched directory stays fresh: its `max-age`, bounded to one minute..one day.
fn ttl(cache_control: Option<&str>) -> Duration {
    cache_control
        .and_then(|v| {
            v.split(',')
                .find_map(|d| d.trim().strip_prefix("max-age=")?.parse::<u64>().ok())
        })
        .map(|s| Duration::from_secs(s.clamp(60, 86_400)))
        .unwrap_or(DEFAULT_TTL)
}

/// A JWK Set with at most `MAX_KEYS` keys, or nothing.
fn key_set(body: &[u8]) -> Option<Value> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let keys = v.get("keys")?.as_array()?;
    (!keys.is_empty() && keys.len() <= MAX_KEYS).then_some(v)
}

/// Fetches one directory; `None` with no cache change on any failure.
async fn fetch(url: &str) -> Option<(Duration, Value)> {
    let parsed = reqwest::Url::parse(url).ok()?;
    let client = crate::apps::egress::public_client(&parsed).await.ok()?;
    let response = client
        .get(parsed)
        .header("accept", MEDIA_TYPE)
        .timeout(Duration::from_secs(3))
        .send()
        .await
        .ok()?;
    if response.status() != reqwest::StatusCode::OK
        || response
            .content_length()
            .is_some_and(|l| l as usize > MAX_BYTES)
    {
        return None;
    }
    let fresh = ttl(response
        .headers()
        .get("cache-control")
        .and_then(|v| v.to_str().ok()));
    let body = response.bytes().await.ok()?;
    if body.len() > MAX_BYTES {
        return None;
    }
    Some((fresh, key_set(&body)?))
}

/// Operator switch `WEB_BOT_AUTH_DIRECTORIES`: `on` (default) fetches covered key directories, `off` verifies only shop-registered and operator keys. Anything else stops the process at startup.
pub(crate) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(
        || match std::env::var("WEB_BOT_AUTH_DIRECTORIES").as_deref() {
            Err(_) | Ok("on") => true,
            Ok("off") => false,
            Ok(other) => panic!("Invalid WEB_BOT_AUTH_DIRECTORIES {other}: use on or off"),
        },
    )
}

/// The server's key directories: cached JWK Sets, fetched on a miss.
pub(crate) struct Directories;

impl KeyDirectories for Directories {
    fn keys<'a>(&'a self, url: &'a str) -> PortFuture<'a, Option<Value>> {
        Box::pin(async move {
            if !enabled() {
                record(Event::DirectoryDisabled);
                return Ok(None);
            }
            if let Ok(entries) = cache().lock()
                && let Some((until, keys)) = entries.get(url)
                && *until > Instant::now()
            {
                record(Event::DirectoryCached);
                return Ok(keys.clone());
            }
            let fetched = fetch(url).await;
            match &fetched {
                Some(_) => record(Event::DirectoryFetched),
                None => {
                    record(Event::DirectoryFailed);
                    tracing::info!(event = "agent_key_directory_failed", host = %reqwest::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_default(), "Web Bot Auth key directory unavailable");
                }
            }
            if let Ok(mut entries) = cache().lock() {
                entries.retain(|_, (until, _)| *until > Instant::now());
                if entries.len() >= MAX_ENTRIES
                    && let Some(key) = entries.keys().next().cloned()
                {
                    entries.remove(&key);
                }
                match &fetched {
                    Some((fresh, keys)) => {
                        entries.insert(
                            url.to_string(),
                            (Instant::now() + *fresh, Some(keys.clone())),
                        );
                    }
                    // A failure is remembered briefly, but never replaces a key set still cached.
                    None if !entries.get(url).is_some_and(|(_, k)| k.is_some()) => {
                        entries.insert(url.to_string(), (Instant::now() + NEGATIVE, None));
                    }
                    None => {}
                }
            }
            Ok(fetched.map(|(_, keys)| keys))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn freshness_and_key_sets_are_bounded() {
        assert_eq!(
            ttl(Some("public, max-age=86400")),
            Duration::from_secs(86_400)
        );
        assert_eq!(ttl(Some("max-age=5")), Duration::from_secs(60));
        assert_eq!(ttl(Some("max-age=999999")), Duration::from_secs(86_400));
        assert_eq!(ttl(None), DEFAULT_TTL);
        assert!(key_set(br#"{"keys":[{"kty":"OKP"}]}"#).is_some());
        assert!(key_set(br#"{"keys":[]}"#).is_none());
        assert!(key_set(b"not json").is_none());
        // A directory response in the draft's format: a JWK Set whose keys carry their thumbprint as kid and extra members.
        let directory = br#"{"keys":[{"kty":"OKP","crv":"Ed25519","kid":"poqkLGiymh_W0uP6PZFw-dvez3QJT5SolqXBCW38r0U","x":"JrQLj5P_89iXES9-vFgrIy29clF9CC_oPPsw3c5D0bs","nbf":1735689600,"use":"sig"}]}"#;
        assert_eq!(key_set(directory).unwrap()["keys"][0]["crv"], "Ed25519");
        let many = format!(r#"{{"keys":[{}]}}"#, vec![r#"{"kty":"OKP"}"#; 33].join(","));
        assert!(key_set(many.as_bytes()).is_none());
    }
}
