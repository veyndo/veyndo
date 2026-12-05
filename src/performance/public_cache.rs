//! Public storefront response cache: anonymous catalogue, detail, navigation and page reads keyed by shop, host,
//! channel, language, currency and configuration version, kept fresh by committed notices and a 5-second bound,
//! with HTTP validators and surrogate keys for an edge cache. Private requests and any cache failure use the origin.
use crate::foundation::App;
use axum::body::{Body, Bytes, HttpBody, to_bytes};
use axum::extract::{MatchedPath, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::watch;
use veyndo_core::cache::Cache;
use veyndo_core::public_reads::{Change, MERCHANT_WRITE, Notice};
use veyndo_core::request_context::{HostShop, RequestContext};
use veyndo_core::shop_scope::header;

/// Largest response body kept; larger answers pass through uncached.
const MAX_BODY: usize = 1024 * 1024;
/// The request body limit every Store API read already has (`DefaultBodyLimit`).
const MAX_REQUEST: usize = 64 * 1024;
/// How long concurrent misses of one key wait for the first renderer before rendering themselves.
const FLIGHT_WAIT: Duration = Duration::from_secs(2);
const BUCKETS: usize = 1 << 14;
/// The longest freshness bound the in-process cache accepts: a price change is visible within it.
pub(crate) const MAX_FRESH_MS: u64 = 5_000;
/// Request headers whose presence makes a read personal: never served from or stored in a shared cache.
const PRIVATE_HEADERS: [&str; 6] = [
    "authorization",
    "sw-context-token",
    "x-customer-token",
    "x-veyndo-customer-session",
    "x-channel-preview",
    "x-veyndo-geo-token",
];
/// Request headers that select a public representation; each is part of the key and of `Vary`.
const KEY_HEADERS: [&str; 6] = [
    "host",
    "x-tenant",
    "sw-sales-channel-id",
    "x-commerce-locale",
    "sw-language-id",
    "x-commerce-currency",
];
/// The `Vary` list an edge cache needs: the key headers plus the credentials that force a private read.
pub(crate) const VARY: &str = "x-tenant, sw-sales-channel-id, x-commerce-locale, sw-language-id, x-commerce-currency, sw-context-token, x-customer-token, authorization, accept-encoding";
/// Edge policy for answers with prices or stock: at most 5 seconds old at the edge including revalidation.
pub(crate) const PRICED: &str = "public, max-age=0, s-maxage=2, stale-while-revalidate=3";
/// Edge policy for content without prices (navigation, apps, shop facts), bounded at one minute.
pub(crate) const CONTENT: &str = "public, max-age=0, s-maxage=30, stale-while-revalidate=30";
/// POST routes under `/api/` and `/mcp` that only read and therefore never invalidate public reads.
const READ_POSTS: [&str; 10] = [
    "/api/search/product",
    // Its write operations notify through `merchant_wrote`; its reads must not drop the shop's entries.
    crate::graphql::MERCHANT_PATH,
    "/api/search/order",
    "/api/merchant/quote",
    "/api/knowledge/search",
    "/api/experience",
    "/api/concierge",
    "/api/agent/chat",
    "/api/agent/plan",
    "/api/auth/login",
];

/// The cacheable public reads and the part of a shop each depends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Read {
    List,
    Detail,
    Navigation,
    Page,
    Apps,
    Shop,
    /// A storefront GraphQL read of only public root fields (`graphql::public`); other requests bypass.
    Graph,
}
impl Read {
    /// The registered route template and method of a cacheable read.
    pub(crate) fn of(method: &Method, matched: &str) -> Option<Self> {
        match (method.as_str(), matched) {
            ("POST", "/store-api/product") => Some(Self::List),
            ("GET" | "POST", "/store-api/product/{id}") => Some(Self::Detail),
            ("GET" | "POST", "/store-api/navigation") => Some(Self::Navigation),
            ("GET", "/products/{id}" | "/products/{id}/{slug}") => Some(Self::Page),
            ("GET", "/store-api/apps/slots") => Some(Self::Apps),
            ("GET", "/store-api/company" | "/store-api/countries") => Some(Self::Shop),
            ("GET" | "POST", crate::graphql::STOREFRONT_PATH) => Some(Self::Graph),
            _ => None,
        }
    }
    fn priced(self) -> bool {
        matches!(self, Self::List | Self::Detail | Self::Page | Self::Graph)
    }
    /// The invalidation tags of this read besides the whole shop; a product read also names its product.
    fn tags(self, product: Option<&str>, channel: &str) -> Vec<String> {
        let mut tags = vec!["all".to_owned()];
        if tag_safe(channel) {
            tags.push(format!("channel:{channel}"));
        }
        match self {
            Self::List => tags.push("lists".into()),
            Self::Detail | Self::Page => {
                tags.push("details".into());
                if let Some(id) = product {
                    tags.push(format!("product:{id}"));
                }
            }
            Self::Navigation => tags.push("navigation".into()),
            Self::Apps => tags.push("apps".into()),
            Self::Shop => {}
            // A query may combine listings, details and navigation; any of their changes renews it.
            Self::Graph => tags.extend(["lists".into(), "details".into(), "navigation".into()]),
        }
        tags
    }
}

/// The tags a committed change bumps. Product content invalidates every listing and every detail page
/// (a variant edit changes its parent's page); navigation, apps and shop facts stay cached.
pub(crate) fn bumped(change: Change, product: Option<&str>) -> Vec<String> {
    match change {
        Change::Product => {
            let mut tags = vec!["lists".into(), "details".into()];
            if let Some(id) = product.filter(|id| tag_safe(id)) {
                tags.push(format!("product:{id}"));
            }
            tags
        }
        Change::Catalog => vec!["lists".into(), "details".into(), "navigation".into()],
        Change::Apps => vec!["apps".into()],
        Change::Shop => vec!["all".into()],
    }
}
use veyndo_core::public_reads::tag_safe;

/// One cached representation with the generations it was rendered under.
struct Entry {
    tenant: String,
    created: Instant,
    epoch: u64,
    marks: Vec<(usize, u64)>,
    headers: HeaderMap,
    body: Bytes,
    etag: HeaderValue,
}

/// The response cache of this process and its counters.
pub(crate) struct PublicCache {
    enabled: bool,
    fresh: Duration,
    entries: Mutex<Cache<[u8; 32], Entry>>,
    generations: Box<[AtomicU64]>,
    epoch: AtomicU64,
    listening: AtomicBool,
    flights: Mutex<HashMap<[u8; 32], watch::Receiver<()>>>,
    max_entries: usize,
    budget: usize,
    hits: AtomicU64,
    misses: AtomicU64,
    stores: AtomicU64,
    not_modified: AtomicU64,
    bypasses: AtomicU64,
    unavailable: AtomicU64,
    notices: AtomicU64,
    merchant_writes: AtomicU64,
    failures: AtomicU64,
    coalesced: AtomicU64,
    purges: AtomicU64,
}

/// Validated settings: `PUBLIC_RESPONSE_CACHE`, `PUBLIC_CACHE_FRESH_MS`, `PUBLIC_CACHE_ENTRIES`, `PUBLIC_CACHE_BYTES`.
pub(crate) struct Settings {
    pub(crate) enabled: bool,
    pub(crate) fresh_ms: u64,
    pub(crate) entries: usize,
    pub(crate) bytes: usize,
}
impl Settings {
    pub(crate) fn parse(var: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let number = |key: &str, default: u64, min: u64, max: u64| -> Result<u64, String> {
            match var(key) {
                None => Ok(default),
                Some(text) => text
                    .trim()
                    .parse::<u64>()
                    .ok()
                    .filter(|n| (min..=max).contains(n))
                    .ok_or(format!("{key} must be an integer between {min} and {max}")),
            }
        };
        let enabled = match var("PUBLIC_RESPONSE_CACHE").as_deref().map(str::trim) {
            None | Some("true") => true,
            Some("false") => false,
            Some(_) => return Err("PUBLIC_RESPONSE_CACHE must be true or false".into()),
        };
        Ok(Self {
            enabled,
            fresh_ms: number("PUBLIC_CACHE_FRESH_MS", MAX_FRESH_MS, 100, MAX_FRESH_MS)?,
            entries: number("PUBLIC_CACHE_ENTRIES", 20_000, 1, 1_000_000)? as usize,
            bytes: number(
                "PUBLIC_CACHE_BYTES",
                64 * 1024 * 1024,
                1024 * 1024,
                4 * 1024 * 1024 * 1024,
            )? as usize,
        })
    }
}

static CACHE: OnceLock<PublicCache> = OnceLock::new();

/// The process cache; startup validates its settings before the first request.
pub(crate) fn cache() -> &'static PublicCache {
    CACHE.get_or_init(|| {
        let settings = Settings::parse(|k| std::env::var(k).ok())
            .unwrap_or_else(|e| panic!("Public response cache: {e}"));
        PublicCache::new(&settings)
    })
}

impl PublicCache {
    pub(crate) fn new(s: &Settings) -> Self {
        Self {
            enabled: s.enabled,
            fresh: Duration::from_millis(s.fresh_ms),
            entries: Mutex::new(Cache::new(s.entries, s.bytes)),
            generations: (0..BUCKETS).map(|_| AtomicU64::new(0)).collect(),
            epoch: AtomicU64::new(0),
            listening: AtomicBool::new(false),
            flights: Mutex::new(HashMap::new()),
            max_entries: s.entries,
            budget: s.bytes,
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
            stores: AtomicU64::new(0),
            not_modified: AtomicU64::new(0),
            bypasses: AtomicU64::new(0),
            unavailable: AtomicU64::new(0),
            notices: AtomicU64::new(0),
            merchant_writes: AtomicU64::new(0),
            failures: AtomicU64::new(0),
            coalesced: AtomicU64::new(0),
            purges: AtomicU64::new(0),
        }
    }
    fn bucket(tenant: &str, tag: &str) -> usize {
        let digest = Sha256::new()
            .chain_update(tenant.as_bytes())
            .chain_update([0])
            .chain_update(tag.as_bytes())
            .finalize();
        (u64::from_le_bytes(digest[..8].try_into().unwrap()) as usize) % BUCKETS
    }
    fn marks(&self, tenant: &str, tags: &[String]) -> Vec<(usize, u64)> {
        tags.iter()
            .map(|tag| {
                let b = Self::bucket(tenant, tag);
                (b, self.generations[b].load(Relaxed))
            })
            .collect()
    }
    /// Applies a committed change of one shop: entries rendered before it become stale on every replica.
    pub(crate) fn apply(&self, tenant: &str, change: Change, product: Option<&str>) {
        for tag in bumped(change, product) {
            self.generations[Self::bucket(tenant, &tag)].fetch_add(1, Relaxed);
        }
    }
    /// Applies one notice from the listener; private kinds change nothing, an unreadable notice drops everything.
    pub(crate) fn notice(&self, payload: &str) {
        self.notices.fetch_add(1, Relaxed);
        match serde_json::from_str::<Notice>(payload) {
            Ok(n) if !n.tenant.is_empty() => {
                if n.kind.is_empty() {
                    // A notice without a kind cannot be classified: drop the whole shop.
                    self.apply(&n.tenant, Change::Shop, None);
                } else if n.kind == veyndo_core::public_reads::PURGE {
                    self.purge(&n.tenant, &n.tags);
                } else if let Some(change) = veyndo_core::public_reads::change(&n.kind) {
                    self.apply(&n.tenant, change, n.product_id.as_deref());
                }
            }
            _ => self.clear(),
        }
    }
    /// Renews the named tags of one shop (an operator purge); an unsafe tag renews the whole shop.
    pub(crate) fn purge(&self, tenant: &str, tags: &[String]) {
        self.purges.fetch_add(1, Relaxed);
        let safe = !tags.is_empty()
            && tags.iter().all(|t| {
                t == "all"
                    || ["lists", "details", "navigation", "apps"].contains(&t.as_str())
                    || t.strip_prefix("product:")
                        .or_else(|| t.strip_prefix("channel:"))
                        .is_some_and(tag_safe)
            });
        if !safe {
            self.apply(tenant, Change::Shop, None);
            return;
        }
        for tag in tags {
            self.generations[Self::bucket(tenant, tag)].fetch_add(1, Relaxed);
        }
    }
    /// Invalidates every entry, for example when the listener reconnects after notices may have been lost.
    pub(crate) fn clear(&self) {
        self.epoch.fetch_add(1, Relaxed);
    }
    /// Whether committed notices currently reach this process; without them the cache steps aside.
    pub(crate) fn set_listening(&self, listening: bool) {
        if listening {
            self.clear();
        }
        self.listening.store(listening, Relaxed);
    }
    fn usable(&self) -> bool {
        self.enabled && self.listening.load(Relaxed)
    }
    fn lookup(&self, key: &[u8; 32], tenant: &str, now: Instant) -> Option<Arc<Entry>> {
        let Ok(mut entries) = self.entries.lock() else {
            self.failures.fetch_add(1, Relaxed);
            return None;
        };
        let entry = entries.get(key)?;
        let current = entry.tenant == tenant
            && now.duration_since(entry.created) < self.fresh
            && entry.epoch == self.epoch.load(Relaxed)
            && entry
                .marks
                .iter()
                .all(|(b, g)| self.generations[*b].load(Relaxed) == *g);
        if current {
            Some(entry)
        } else {
            entries.remove(key);
            None
        }
    }
    fn store(&self, key: [u8; 32], entry: Entry) -> Arc<Entry> {
        let weight = entry.body.len() + entry.tenant.len() + 512;
        let entry = Arc::new(entry);
        if !self.usable() {
            return entry;
        }
        match self.entries.lock() {
            Ok(mut entries) => {
                entries.insert(key, entry.clone(), weight);
                self.stores.fetch_add(1, Relaxed);
            }
            Err(_) => {
                self.failures.fetch_add(1, Relaxed);
            }
        }
        entry
    }
    /// The first miss of a key renders; later concurrent misses wait for it (bounded) instead of the database.
    fn join(&self, key: [u8; 32]) -> Flight<'_> {
        let Ok(mut flights) = self.flights.lock() else {
            return Flight::Alone;
        };
        if let Some(rx) = flights.get(&key) {
            return Flight::Follow(rx.clone());
        }
        let (tx, rx) = watch::channel(());
        flights.insert(key, rx);
        Flight::Lead(Leader {
            cache: self,
            key,
            _done: tx,
        })
    }
    /// Counters and budget for operators; no shop names or keys.
    pub(crate) fn snapshot(&self) -> Value {
        let (entries, bytes) = self.entries.lock().map(|e| e.usage()).unwrap_or_default();
        json!({"enabled":self.enabled,"listening":self.listening.load(Relaxed),"freshMs":self.fresh.as_millis() as u64,
            "entries":entries,"estimatedBytes":bytes,"maxEntries":self.max_entries,"budgetBytes":self.budget,
            "hits":self.hits.load(Relaxed),"misses":self.misses.load(Relaxed),"stores":self.stores.load(Relaxed),
            "coalesced":self.coalesced.load(Relaxed),"notModified":self.not_modified.load(Relaxed),
            "bypasses":self.bypasses.load(Relaxed),"unavailable":self.unavailable.load(Relaxed),
            "notices":self.notices.load(Relaxed),"merchantWrites":self.merchant_writes.load(Relaxed),
            "purges":self.purges.load(Relaxed),"failures":self.failures.load(Relaxed)})
    }
}

/// Logs the counters every `PUBLIC_CACHE_REPORT_SECONDS` (off by default), for load runs without an operator session.
pub(crate) fn report() {
    let Some(seconds) = std::env::var("PUBLIC_CACHE_REPORT_SECONDS")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|s| (1..=3600).contains(s))
    else {
        return;
    };
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(seconds)).await;
            println!("public_cache {}", cache().snapshot());
        }
    });
}

enum Flight<'a> {
    Lead(Leader<'a>),
    Follow(watch::Receiver<()>),
    Alone,
}
/// Removes its flight when the first renderer finishes, fails or is cancelled; dropping the sender wakes followers.
struct Leader<'a> {
    cache: &'a PublicCache,
    key: [u8; 32],
    _done: watch::Sender<()>,
}
impl Drop for Leader<'_> {
    fn drop(&mut self) {
        if let Ok(mut flights) = self.cache.flights.lock() {
            flights.remove(&self.key);
        }
    }
}

/// Whether a request carries a credential, preview or personal context; such reads are never shared.
fn private(headers: &HeaderMap, h: &RequestContext) -> bool {
    PRIVATE_HEADERS.iter().any(|k| headers.contains_key(*k))
        || headers
            .get_all("cookie")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(';'))
            .any(|c| {
                let name = c
                    .trim()
                    .split('=')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let name = name
                    .strip_prefix("__host-")
                    .or_else(|| name.strip_prefix("__secure-"))
                    .unwrap_or(&name);
                name.starts_with("veyndo")
            })
        || h.principal.user.is_some()
        || h.principal.role.is_some()
        || h.principal.app.is_some()
        || h.principal.platform_user.is_some()
        || h.principal.agent_key.is_some()
        || header(h, "x-rac-channel-preview").is_some()
        || h.checkout_buyer.is_some()
        || h.pos.is_some()
        || h.admin_order.is_some()
        || h.agent_purchase.is_some()
}

/// The product a detail read or page names, from its path.
fn product(read: Read, path: &str) -> Option<&str> {
    let rest = match read {
        Read::Detail => path.strip_prefix("/store-api/product/"),
        Read::Page => path.strip_prefix("/products/"),
        _ => None,
    }?;
    Some(rest.split('/').next().unwrap_or(rest)).filter(|id| tag_safe(id))
}

/// The shop context of a key: shop, hosted-domain alias, channel and configuration version.
pub(crate) struct Scope<'a> {
    pub(crate) tenant: &'a str,
    pub(crate) host: &'a str,
    pub(crate) channel: &'a str,
    pub(crate) version: &'a str,
}

/// The cache key: every input that selects a public representation, length-prefixed and hashed.
pub(crate) fn key(
    scope: &Scope,
    method: &str,
    target: &str,
    headers: &HeaderMap,
    body: &[u8],
) -> [u8; 32] {
    let mut digest = Sha256::new();
    let mut part = |bytes: &[u8]| {
        digest.update((bytes.len() as u64).to_le_bytes());
        digest.update(bytes);
    };
    for value in [
        "public-cache:v1",
        scope.tenant,
        scope.host,
        scope.channel,
        scope.version,
        method,
        target,
    ] {
        part(value.as_bytes());
    }
    for name in KEY_HEADERS {
        let values = headers.get_all(name).iter().collect::<Vec<_>>();
        part(&(values.len() as u64).to_le_bytes());
        for value in values {
            part(value.as_bytes());
        }
    }
    part(body);
    digest.finalize().into()
}

/// Weak validator comparison of `If-None-Match` against an entity tag.
pub(crate) fn matches(if_none_match: Option<&HeaderValue>, etag: &HeaderValue) -> bool {
    let (Some(list), Ok(etag)) = (if_none_match.and_then(|v| v.to_str().ok()), etag.to_str())
    else {
        return false;
    };
    let opaque = |t: &str| t.trim().trim_start_matches("W/").to_owned();
    let wanted = opaque(etag);
    list.split(',')
        .any(|t| t.trim() == "*" || opaque(t) == wanted)
}

fn mark(mut response: Response, state: &'static str) -> Response {
    response
        .headers_mut()
        .insert("x-veyndo-cache", HeaderValue::from_static(state));
    response
}

/// The response of a cached or freshly stored entry, or `304 Not Modified` when the client holds it.
fn answer(
    cache: &PublicCache,
    entry: &Entry,
    read: Read,
    tags: &[String],
    if_none_match: Option<&HeaderValue>,
    state: &'static str,
) -> Response {
    let mut headers = entry.headers.clone();
    headers.insert("etag", entry.etag.clone());
    headers.insert(
        "cache-control",
        HeaderValue::from_static(if read.priced() { PRICED } else { CONTENT }),
    );
    headers.insert("vary", HeaderValue::from_static(VARY));
    let keys = tags
        .iter()
        .map(|t| format!("t:{}:{t}", entry.tenant))
        .collect::<Vec<_>>();
    if let Ok(v) = HeaderValue::from_str(&keys.join(" ")) {
        headers.insert("surrogate-key", v);
    }
    if let Ok(v) = HeaderValue::from_str(&keys.join(",")) {
        headers.insert("cache-tag", v);
    }
    headers.insert("x-veyndo-cache", HeaderValue::from_static(state));
    headers.remove("content-length");
    if matches(if_none_match, &entry.etag) {
        cache.not_modified.fetch_add(1, Relaxed);
        headers.remove("content-type");
        let mut response = StatusCode::NOT_MODIFIED.into_response();
        *response.headers_mut() = headers;
        return response;
    }
    let mut response = Response::new(Body::from(entry.body.clone()));
    *response.headers_mut() = headers;
    response
}

/// Whether the request forbids an unvalidated stored answer (`Cache-Control: no-cache` or `Pragma: no-cache`).
pub(crate) fn no_cache(headers: &HeaderMap) -> bool {
    ["cache-control", "pragma"].iter().any(|name| {
        headers
            .get_all(*name)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(','))
            .any(|d| d.trim().eq_ignore_ascii_case("no-cache"))
    })
}

/// Merchant routes that publish their own typed `product.*` event; a second, shop-wide notice would
/// needlessly drop navigation, apps and shop facts on every product save.
const EVENTED: [&str; 2] = ["/api/merchant/products", "/api/merchant/products/{id}"];

/// Merchant mutations that might not publish an event still invalidate the shop's public reads everywhere.
fn merchant_mutation(request: &Request) -> bool {
    let path = request.uri().path();
    if request
        .extensions()
        .get::<MatchedPath>()
        .is_some_and(|m| EVENTED.contains(&m.as_str()))
    {
        return false;
    }
    !matches!(
        *request.method(),
        Method::GET | Method::HEAD | Method::OPTIONS
    ) && (path.starts_with("/api/") || path == "/mcp" || path == "/onx/mcp")
        && !READ_POSTS.contains(&path)
        && !path.starts_with("/api/auth/")
        && !path.starts_with("/api/identity/")
}

/// The response cache layer, inside authentication and admission: every hit is admitted like an origin read.
pub(crate) async fn serve(State(a): State<App>, request: Request, next: Next) -> Response {
    let Some(read) = request
        .extensions()
        .get::<MatchedPath>()
        .and_then(|p| Read::of(request.method(), p.as_str()))
    else {
        if merchant_mutation(&request) {
            return after_merchant_write(&a, request, next).await;
        }
        return next.run(request).await;
    };
    let cache = cache();
    let h = RequestContext::from_request(&request);
    if !cache.enabled || private(request.headers(), &h) {
        cache.bypasses.fetch_add(1, Relaxed);
        return mark(next.run(request).await, "bypass");
    }
    if !cache.usable() {
        cache.unavailable.fetch_add(1, Relaxed);
        return mark(next.run(request).await, "bypass");
    }
    let Ok(tenant) = veyndo_core::shop_scope::tenant(&h) else {
        cache.bypasses.fetch_add(1, Relaxed);
        return mark(next.run(request).await, "bypass");
    };
    let channel = veyndo_core::shop_scope::channel(&h).to_owned();
    let (parts, body) = request.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_REQUEST).await else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };
    // A GraphQL request is shared only when every root field is a public read.
    if read == Read::Graph && !crate::graphql::public(&parts.method, &parts.uri, &bytes) {
        cache.bypasses.fetch_add(1, Relaxed);
        return mark(
            next.run(Request::from_parts(parts, Body::from(bytes)))
                .await,
            "bypass",
        );
    }
    // One authoritative probe: a settings, override, channel or language change is a new key at once.
    let version = match crate::performance::public_version(&a, &tenant, &channel).await {
        Ok(Some(version)) => version,
        _ => {
            cache.bypasses.fetch_add(1, Relaxed);
            return mark(
                next.run(Request::from_parts(parts, Body::from(bytes)))
                    .await,
                "bypass",
            );
        }
    };
    let path = parts.uri.path();
    let product = product(read, path).map(str::to_owned);
    let tags = read.tags(product.as_deref(), &channel);
    let host = parts
        .extensions
        .get::<HostShop>()
        .map(|s| s.alias.as_str())
        .unwrap_or("");
    let target = parts
        .uri
        .path_and_query()
        .map(|p| p.as_str())
        .unwrap_or(path);
    let key = key(
        &Scope {
            tenant: &tenant,
            host,
            channel: &channel,
            version: &version,
        },
        parts.method.as_str(),
        target,
        &parts.headers,
        &bytes,
    );
    let if_none_match = parts.headers.get("if-none-match").cloned();
    // `Cache-Control: no-cache` (a hard reload, or a check of the source stock) renders and refreshes the entry.
    let refresh = no_cache(&parts.headers);
    if !refresh && let Some(entry) = cache.lookup(&key, &tenant, Instant::now()) {
        cache.hits.fetch_add(1, Relaxed);
        return answer(cache, &entry, read, &tags, if_none_match.as_ref(), "hit");
    }
    let leader = match if refresh {
        Flight::Alone
    } else {
        cache.join(key)
    } {
        Flight::Follow(mut rx) => {
            let _ = tokio::time::timeout(FLIGHT_WAIT, rx.changed()).await;
            if let Some(entry) = cache.lookup(&key, &tenant, Instant::now()) {
                cache.coalesced.fetch_add(1, Relaxed);
                return answer(cache, &entry, read, &tags, if_none_match.as_ref(), "hit");
            }
            None
        }
        Flight::Lead(leader) => Some(leader),
        Flight::Alone => None,
    };
    cache.misses.fetch_add(1, Relaxed);
    // Generations before rendering: a change committed while this renders makes the stored entry stale.
    let epoch = cache.epoch.load(Relaxed);
    let marks = cache.marks(&tenant, &tags);
    let response = next
        .run(Request::from_parts(parts, Body::from(bytes)))
        .await;
    let response = render(
        cache,
        key,
        Rendered {
            tenant,
            epoch,
            marks,
        },
        response,
        read,
        &tags,
        if_none_match.as_ref(),
    )
    .await;
    drop(leader);
    response
}

struct Rendered {
    tenant: String,
    epoch: u64,
    marks: Vec<(usize, u64)>,
}

/// Stores a successful public answer; anything personal, failed, streamed or oversized passes through as rendered.
async fn render(
    cache: &PublicCache,
    key: [u8; 32],
    rendered: Rendered,
    response: Response,
    read: Read,
    tags: &[String],
    if_none_match: Option<&HeaderValue>,
) -> Response {
    let size = response.body().size_hint().exact();
    if response.status() != StatusCode::OK
        || response.headers().contains_key("set-cookie")
        || response.headers().contains_key("cache-control")
        || response.headers().contains_key("content-encoding")
        || !size.is_some_and(|n| n as usize <= MAX_BODY)
    {
        return mark(response, "miss");
    }
    let (parts, body): (axum::http::response::Parts, Body) = response.into_parts();
    let Ok(body) = to_bytes(body, MAX_BODY).await else {
        cache.failures.fetch_add(1, Relaxed);
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Response could not be read",
        )
            .into_response();
    };
    let digest = Sha256::digest(&body);
    let etag = HeaderValue::from_str(&format!(
        "W/\"{}\"",
        digest[..16]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    ))
    .unwrap();
    let entry = cache.store(
        key,
        Entry {
            tenant: rendered.tenant,
            created: Instant::now(),
            epoch: rendered.epoch,
            marks: rendered.marks,
            headers: parts.headers,
            body,
            etag,
        },
    );
    answer(cache, &entry, read, tags, if_none_match, "miss")
}

async fn after_merchant_write(a: &App, request: Request, next: Next) -> Response {
    let h = RequestContext::from_request(&request);
    let merchant = h.principal.user.is_some() || h.principal.role.is_some();
    let tenant = veyndo_core::shop_scope::tenant(&h).ok();
    let response = next.run(request).await;
    if let (true, Some(tenant)) = (merchant && response.status().is_success(), tenant) {
        merchant_wrote(a, &tenant).await;
    }
    response
}

/// A successful merchant write renews the shop's public reads here and, through a notice, on every replica.
/// `/api/graphql` calls it itself after a write operation, since its reads arrive as POST too.
pub(crate) async fn merchant_wrote(a: &App, tenant: &str) {
    let cache = cache();
    cache.merchant_writes.fetch_add(1, Relaxed);
    cache.apply(tenant, Change::Shop, None);
    if let Err(e) = crate::performance::notice_public(a, tenant, MERCHANT_WRITE).await {
        // Other replicas still observe the change within the freshness bound.
        cache.failures.fetch_add(1, Relaxed);
        eprintln!("public_cache_notice_failed status={}", e.0.as_u16());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::request::Parts;

    /// The request parts a test builds; kept beside the layer so key tests use the production inputs.
    fn parts(method: &str, uri: &str, headers: &[(&'static str, &str)]) -> Parts {
        let mut builder = axum::http::Request::builder().method(method).uri(uri);
        for (k, v) in headers {
            builder = builder.header(*k, *v);
        }
        builder.body(()).unwrap().into_parts().0
    }

    fn settings() -> Settings {
        Settings::parse(|_| None).unwrap()
    }
    fn key_of(p: &Parts, tenant: &str, version: &str, body: &[u8]) -> [u8; 32] {
        let scope = Scope {
            tenant,
            host: "",
            channel: "default",
            version,
        };
        key(
            &scope,
            p.method.as_str(),
            p.uri.path_and_query().unwrap().as_str(),
            &p.headers,
            body,
        )
    }
    fn entry(cache: &PublicCache, tenant: &str, tags: &[String]) -> Entry {
        Entry {
            tenant: tenant.into(),
            created: Instant::now(),
            epoch: cache.epoch.load(Relaxed),
            marks: cache.marks(tenant, tags),
            headers: HeaderMap::new(),
            body: Bytes::from_static(b"{}"),
            etag: HeaderValue::from_static("W/\"a\""),
        }
    }

    #[test]
    fn settings_default_to_a_five_second_bound_and_reject_longer_ones() {
        let s = settings();
        assert!(s.enabled);
        assert_eq!(s.fresh_ms, 5_000);
        let longer = Settings::parse(|k| (k == "PUBLIC_CACHE_FRESH_MS").then(|| "60000".into()));
        assert!(longer.is_err());
        let off = Settings::parse(|k| (k == "PUBLIC_RESPONSE_CACHE").then(|| "false".into()));
        assert!(!off.unwrap().enabled);
        assert!(Settings::parse(|k| (k == "PUBLIC_RESPONSE_CACHE").then(|| "yes".into())).is_err());
    }

    #[test]
    fn keys_separate_shops_channels_languages_currencies_versions_hosts_and_bodies() {
        let base = parts(
            "POST",
            "/store-api/product",
            &[("x-tenant", "a"), ("x-commerce-locale", "de-DE")],
        );
        let k = key_of(&base, "a", "v1", b"{}");
        assert_eq!(k, key_of(&base, "a", "v1", b"{}"));
        assert_ne!(k, key_of(&base, "b", "v1", b"{}"));
        assert_ne!(k, key_of(&base, "a", "v2", b"{}"));
        assert_ne!(k, key_of(&base, "a", "v1", b"{\"limit\":2}"));
        for headers in [
            [("x-tenant", "a"), ("x-commerce-locale", "en-GB")],
            [("x-tenant", "a"), ("x-commerce-currency", "CHF")],
            [("x-tenant", "a"), ("sw-sales-channel-id", "second")],
            [("x-tenant", "a"), ("sw-language-id", "abc")],
            [("x-tenant", "a"), ("host", "other.example")],
        ] {
            let other = parts("POST", "/store-api/product", &headers);
            assert_ne!(k, key_of(&other, "a", "v1", b"{}"), "{headers:?}");
        }
        // Length prefixes keep shifted boundaries apart.
        let scope = |tenant, channel| Scope {
            tenant,
            host: "",
            channel,
            version: "v1",
        };
        let shifted = key(&scope("ab", "c"), "GET", "/x", &HeaderMap::new(), b"");
        assert_ne!(
            shifted,
            key(&scope("a", "bc"), "GET", "/x", &HeaderMap::new(), b"")
        );
        // A tracing header does not fragment the cache.
        let traced = parts(
            "POST",
            "/store-api/product",
            &[
                ("x-tenant", "a"),
                ("x-commerce-locale", "de-DE"),
                ("traceparent", "00-1-2-01"),
            ],
        );
        assert_eq!(k, key_of(&traced, "a", "v1", b"{}"));
    }

    #[test]
    fn credentials_previews_and_shop_cookies_are_private() {
        let anonymous = RequestContext::new();
        for (name, value) in [
            ("authorization", "Bearer x"),
            ("sw-context-token", "t"),
            ("x-customer-token", "c"),
            ("x-veyndo-customer-session", "1"),
            ("x-channel-preview", "p"),
            ("cookie", "a=1; __Host-veyndo-session=abc"),
            ("cookie", "veyndo_preview=abc"),
            ("cookie", "__Host-veyndo-customer-shop=abc"),
        ] {
            let p = parts("GET", "/store-api/product/a", &[(name, value)]);
            assert!(private(&p.headers, &anonymous), "{name}");
        }
        let p = parts(
            "GET",
            "/store-api/product/a",
            &[("cookie", "_ga=1; theme=dark")],
        );
        assert!(!private(&p.headers, &anonymous));
        let mut merchant = RequestContext::new();
        merchant.insert("x-rac-user", "u".parse().unwrap());
        assert!(private(&HeaderMap::new(), &merchant));
        let mut preview = RequestContext::new();
        preview.insert("x-rac-channel-preview", "c".parse().unwrap());
        assert!(private(&HeaderMap::new(), &preview));
    }

    #[test]
    fn only_registered_public_reads_are_cacheable() {
        assert_eq!(
            Read::of(&Method::POST, "/store-api/product"),
            Some(Read::List)
        );
        assert_eq!(
            Read::of(&Method::GET, "/store-api/product/{id}"),
            Some(Read::Detail)
        );
        for (method, path) in [
            (Method::GET, "/store-api/product"),
            (Method::DELETE, "/store-api/product/{id}"),
            (Method::GET, "/store-api/checkout/cart"),
            (Method::GET, "/store-api/account/orders"),
            (Method::POST, "/store-api/checkout/order"),
            (Method::GET, "/store-api/product/{id}/facts"),
            (Method::GET, "/api/merchant/products/{id}"),
            (Method::POST, "/mcp"),
        ] {
            assert_eq!(Read::of(&method, path), None, "{method} {path}");
        }
        assert_eq!(product(Read::Detail, "/store-api/product/mug"), Some("mug"));
        assert_eq!(product(Read::Page, "/products/mug/blue-mug"), Some("mug"));
        assert_eq!(product(Read::List, "/store-api/product"), None);
    }

    #[test]
    fn product_changes_spare_navigation_and_sales_change_nothing() {
        let cache = PublicCache::new(&settings());
        cache.set_listening(true);
        let detail = Read::Detail.tags(Some("mug"), "default");
        let nav = Read::Navigation.tags(None, "default");
        let list = Read::List.tags(None, "default");
        let (d, n, l) = (
            entry(&cache, "a", &detail),
            entry(&cache, "a", &nav),
            entry(&cache, "a", &list),
        );
        let foreign = entry(&cache, "b", &list);
        let now = Instant::now();
        for (i, e) in [d, n, l, foreign].into_iter().enumerate() {
            cache.store([i as u8; 32], e);
        }
        cache.notice(r#"{"tenant":"a","kind":"order.placed"}"#);
        // An order is not a public-read change: nothing is invalidated by a sale.
        assert!(cache.lookup(&[0; 32], "a", now).is_some());
        assert!(cache.lookup(&[2; 32], "a", now).is_some());
        cache.notice(r#"{"tenant":"a","kind":"product.updated","productId":"mug"}"#);
        assert!(cache.lookup(&[0; 32], "a", now).is_none());
        assert!(cache.lookup(&[1; 32], "a", now).is_some());
        assert!(cache.lookup(&[2; 32], "a", now).is_none());
        assert!(cache.lookup(&[3; 32], "b", now).is_some());
        // A shop-wide change drops the rest of that shop only.
        cache.notice(r#"{"tenant":"a","kind":"commerce.configured"}"#);
        assert!(cache.lookup(&[1; 32], "a", now).is_none());
        assert!(cache.lookup(&[3; 32], "b", now).is_some());
        // An unreadable notice drops everything.
        cache.notice("not json");
        assert!(cache.lookup(&[3; 32], "b", now).is_none());
    }

    #[test]
    fn operator_purges_renew_only_the_named_channel_resource_or_product() {
        let cache = PublicCache::new(&settings());
        cache.set_listening(true);
        let now = Instant::now();
        let b2b = Read::List.tags(None, "b2b");
        let shop = Read::List.tags(None, "default");
        let mug = Read::Detail.tags(Some("mug"), "default");
        let nav = Read::Navigation.tags(None, "default");
        let store = |cache: &PublicCache| {
            for (i, (tenant, tags)) in [
                ("a", &b2b),
                ("a", &shop),
                ("a", &mug),
                ("a", &nav),
                ("b", &b2b),
            ]
            .into_iter()
            .enumerate()
            {
                cache.store([i as u8; 32], entry(cache, tenant, tags));
            }
        };
        store(&cache);
        cache.notice(r#"{"tenant":"a","kind":"cache.purge","tags":["channel:b2b"]}"#);
        assert!(cache.lookup(&[0; 32], "a", now).is_none());
        assert!(cache.lookup(&[1; 32], "a", now).is_some());
        assert!(
            cache.lookup(&[4; 32], "b", now).is_some(),
            "other shops keep their channel"
        );
        cache.notice(r#"{"tenant":"a","kind":"cache.purge","tags":["product:mug"]}"#);
        assert!(cache.lookup(&[2; 32], "a", now).is_none());
        assert!(cache.lookup(&[3; 32], "a", now).is_some());
        cache.notice(r#"{"tenant":"a","kind":"cache.purge","tags":["navigation"]}"#);
        assert!(cache.lookup(&[3; 32], "a", now).is_none());
        assert!(cache.lookup(&[1; 32], "a", now).is_some());
        // An unknown tag cannot hide behind a typo: the whole shop is renewed.
        store(&cache);
        cache.notice(r#"{"tenant":"a","kind":"cache.purge","tags":["every thing"]}"#);
        assert!(cache.lookup(&[1; 32], "a", now).is_none());
        assert!(cache.lookup(&[4; 32], "b", now).is_some());
        assert_eq!(cache.snapshot()["purges"], 4);
    }

    #[test]
    fn entries_expire_after_the_freshness_bound_and_never_cross_shops() {
        let s = Settings::parse(|k| (k == "PUBLIC_CACHE_FRESH_MS").then(|| "100".into())).unwrap();
        let cache = PublicCache::new(&s);
        cache.set_listening(true);
        let tags = Read::List.tags(None, "default");
        cache.store([7; 32], entry(&cache, "a", &tags));
        let now = Instant::now();
        assert!(cache.lookup(&[7; 32], "b", now).is_none());
        cache.store([7; 32], entry(&cache, "a", &tags));
        assert!(cache.lookup(&[7; 32], "a", now).is_some());
        assert!(
            cache
                .lookup(&[7; 32], "a", now + Duration::from_millis(150))
                .is_none()
        );
    }

    #[test]
    fn without_a_listener_nothing_is_stored_and_reconnects_drop_old_entries() {
        let cache = PublicCache::new(&settings());
        let tags = Read::List.tags(None, "default");
        cache.store([1; 32], entry(&cache, "a", &tags));
        assert!(cache.lookup(&[1; 32], "a", Instant::now()).is_none());
        cache.set_listening(true);
        cache.store([1; 32], entry(&cache, "a", &tags));
        assert!(cache.lookup(&[1; 32], "a", Instant::now()).is_some());
        cache.set_listening(false);
        assert!(!cache.usable());
        cache.set_listening(true);
        assert!(cache.lookup(&[1; 32], "a", Instant::now()).is_none());
    }

    #[test]
    fn a_poisoned_cache_falls_back_to_the_origin() {
        let cache = PublicCache::new(&settings());
        cache.set_listening(true);
        let tags = Read::List.tags(None, "default");
        let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = cache.entries.lock().unwrap();
            panic!("poison");
        }));
        assert!(poisoned.is_err());
        cache.store([1; 32], entry(&cache, "a", &tags));
        assert!(cache.lookup(&[1; 32], "a", Instant::now()).is_none());
        assert!(cache.failures.load(Relaxed) >= 2);
        assert_eq!(cache.snapshot()["entries"], 0);
    }

    #[test]
    fn no_cache_requests_skip_stored_answers() {
        for (name, value) in [
            ("cache-control", "no-cache"),
            ("cache-control", "max-age=0, No-Cache"),
            ("pragma", "no-cache"),
        ] {
            assert!(no_cache(&parts("GET", "/", &[(name, value)]).headers));
        }
        assert!(!no_cache(
            &parts("GET", "/", &[("cache-control", "max-age=0")]).headers
        ));
    }

    #[test]
    fn weak_validators_match_lists_and_wildcards() {
        let etag = HeaderValue::from_static("W/\"abc\"");
        for header in ["W/\"abc\"", "\"abc\"", "\"x\", W/\"abc\"", "*"] {
            assert!(matches(Some(&HeaderValue::from_static(header)), &etag));
        }
        assert!(!matches(Some(&HeaderValue::from_static("\"abd\"")), &etag));
        assert!(!matches(None, &etag));
    }

    #[test]
    fn concurrent_misses_follow_the_first_renderer() {
        let cache = PublicCache::new(&settings());
        let Flight::Lead(leader) = cache.join([9; 32]) else {
            panic!("first miss leads");
        };
        let Flight::Follow(rx) = cache.join([9; 32]) else {
            panic!("second miss follows");
        };
        drop(leader);
        assert!(rx.has_changed().is_err());
        assert!(matches!(cache.join([9; 32]), Flight::Lead(_)));
    }

    #[test]
    fn merchant_mutations_exclude_reads_and_buyers() {
        let request = |method: &str, path: &str| {
            axum::http::Request::builder()
                .method(method)
                .uri(path)
                .body(Body::empty())
                .unwrap()
        };
        assert!(merchant_mutation(&request(
            "PUT",
            "/api/merchant/categories/a"
        )));
        assert!(merchant_mutation(&request("POST", "/mcp")));
        assert!(merchant_mutation(&request("POST", "/onx/mcp")));
        assert!(!merchant_mutation(&request(
            "GET",
            "/api/merchant/products"
        )));
        assert!(!merchant_mutation(&request("POST", "/api/search/product")));
        assert!(!merchant_mutation(&request(
            "POST",
            "/store-api/checkout/order"
        )));
        assert!(!merchant_mutation(&request("POST", "/api/auth/login")));
    }
}
