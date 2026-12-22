//! The HTTP operations: one request per endpoint against the existing Store/Admin APIs, timed and validated.
use crate::config::{Dataset, Endpoint, Mode, Scenario};
use crate::schedule::Rng;
use reqwest::{Method, RequestBuilder, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Error class of a request the server's token buckets refused (`429` with its `RateLimit-Policy`).
pub const RATE_LIMITED: &str = "rate-limited";
/// Error class of a request the server's concurrency admission refused (`429` without a policy).
pub const OVERLOADED: &str = "overloaded";

/// The limit a response names in `RateLimit-Policy`, for example `80;w=4;name="client-store"`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Policy {
    /// `client-…` counts one buyer, key or app; `shop-…` counts the whole shop.
    pub name: String,
    pub limit: u64,
    pub window_seconds: u64,
}

impl Policy {
    pub fn parse(header: &str) -> Option<Self> {
        let mut parts = header.split(';').map(str::trim);
        let limit = parts.next()?.parse().ok()?;
        let (mut name, mut window_seconds) = (None, None);
        for part in parts {
            match part.split_once('=')? {
                ("w", value) => window_seconds = value.parse().ok(),
                ("name", value) => name = Some(value.trim_matches('"').to_owned()),
                _ => {}
            }
        }
        Some(Policy {
            name: name?,
            limit,
            window_seconds: window_seconds?,
        })
    }

    pub fn per_client(&self) -> bool {
        self.name.starts_with("client-")
    }
}

/// Latencies (µs) and outcomes of one endpoint.
#[derive(Default, Debug)]
pub struct Samples {
    /// Requests the server worked on, successful or not.
    pub latencies_us: Vec<u32>,
    /// Requests a token bucket refused before any work: fast answers that say nothing about capacity.
    pub limited_us: Vec<u32>,
    pub ok: u64,
    pub errors: BTreeMap<String, u64>,
}

/// Everything measured during a run; one lock, held only to push a sample.
#[derive(Default, Debug)]
pub struct Recorder {
    pub endpoints: BTreeMap<Endpoint, Samples>,
    /// (endpoint label, order id) for every order the server confirmed.
    pub orders: Vec<(Endpoint, String)>,
    /// Refusals per rate-limit policy name.
    pub limited: BTreeMap<String, u64>,
    /// The per-client limit the server announced to this client.
    pub client_policy: Option<Policy>,
    /// What the server said the first time, per endpoint and error class: `http-400` explains nothing.
    pub reasons: BTreeMap<String, String>,
}

/// The target shop and the shared HTTP client.
pub struct Ctx {
    pub client: reqwest::Client,
    pub base: String,
    pub dataset: Dataset,
    pub merchant_token: Option<String>,
    pub imports: Vec<Value>,
    pub import_next: AtomicUsize,
    pub recorder: Mutex<Recorder>,
}

/// One buyer's session state across the steps of a journey.
pub struct Journey {
    pub rng: Rng,
    pub cart_token: Option<String>,
    pub revision: Option<i64>,
    pub product: Option<String>,
}

impl Journey {
    pub fn new(seed: u64) -> Self {
        Journey {
            rng: Rng::new(seed),
            cart_token: None,
            revision: None,
            product: None,
        }
    }
}

/// Error class of a non-2xx status: grouped so results stay comparable across runs.
pub fn status_class(status: StatusCode) -> String {
    match status.as_u16() {
        429 => OVERLOADED.into(),
        408 | 504 => "gateway-timeout".into(),
        code => format!("http-{code}"),
    }
}

/// The detail of the problem body, or the start of whatever came instead.
pub fn reason(body: &[u8]) -> String {
    let detail = serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|value| Some(value.pointer("/errors/0/detail")?.as_str()?.to_owned()));
    let text = detail.unwrap_or_else(|| String::from_utf8_lossy(body).into_owned());
    text.chars().take(200).collect()
}

impl Ctx {
    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        let mut request = self
            .client
            .request(method, format!("{}{path}", self.base))
            .header("x-tenant", &self.dataset.tenant)
            .header("x-commerce-locale", &self.dataset.locale);
        if let Some(channel) = &self.dataset.channel {
            request = request.header("sw-sales-channel-id", channel);
        }
        request
    }

    fn merchant(&self, method: Method, path: &str) -> RequestBuilder {
        let request = self.request(method, path);
        match &self.merchant_token {
            Some(token) => request.bearer_auth(token),
            None => request,
        }
    }

    fn record(
        &self,
        endpoint: Endpoint,
        elapsed: Duration,
        outcome: Result<(), String>,
        policy: Option<Policy>,
    ) {
        let elapsed_us = elapsed.as_micros().min(u32::MAX as u128) as u32;
        let mut recorder = self.recorder.lock().unwrap_or_else(|e| e.into_inner());
        let limited = outcome.as_ref().is_err_and(|class| class == RATE_LIMITED);
        if let Some(policy) = policy {
            if limited {
                *recorder.limited.entry(policy.name.clone()).or_default() += 1;
            }
            if policy.per_client() {
                recorder.client_policy = Some(policy);
            }
        }
        let samples = recorder.endpoints.entry(endpoint).or_default();
        if limited {
            samples.limited_us.push(elapsed_us);
        } else {
            samples.latencies_us.push(elapsed_us);
        }
        match outcome {
            Ok(()) => samples.ok += 1,
            Err(class) => *samples.errors.entry(class).or_default() += 1,
        }
    }

    fn explain(&self, endpoint: Endpoint, class: &str, body: &[u8]) {
        let mut recorder = self.recorder.lock().unwrap_or_else(|e| e.into_inner());
        recorder
            .reasons
            .entry(format!("{} {class}", endpoint.label()))
            .or_insert_with(|| reason(body));
    }

    /// Sends, reads the whole body, validates it and records one latency sample.
    async fn send(
        &self,
        endpoint: Endpoint,
        request: RequestBuilder,
        valid: impl Fn(&Value) -> bool,
    ) -> Option<Value> {
        let started = Instant::now();
        let mut policy = None;
        let outcome = match request.send().await {
            Err(e) => Err(transport_class(&e)),
            Ok(response) => {
                let status = response.status();
                policy = response
                    .headers()
                    .get("ratelimit-policy")
                    .and_then(|value| value.to_str().ok())
                    .and_then(Policy::parse);
                match response.bytes().await {
                    Err(e) => Err(transport_class(&e)),
                    Ok(_) if status == StatusCode::TOO_MANY_REQUESTS && policy.is_some() => {
                        Err(RATE_LIMITED.to_owned())
                    }
                    Ok(body) if !status.is_success() => {
                        let class = status_class(status);
                        self.explain(endpoint, &class, &body);
                        Err(class)
                    }
                    Ok(body) => match serde_json::from_slice::<Value>(&body) {
                        Ok(value) if valid(&value) => Ok(value),
                        _ => Err("invalid-response".to_owned()),
                    },
                }
            }
        };
        let elapsed = started.elapsed();
        match outcome {
            Ok(value) => {
                self.record(endpoint, elapsed, Ok(()), policy);
                Some(value)
            }
            Err(class) => {
                self.record(endpoint, elapsed, Err(class), policy);
                None
            }
        }
    }

    pub fn product(&self, rng: &mut Rng) -> String {
        let products = &self.dataset.products;
        let pattern_count = products.pattern.as_ref().map_or(0, |p| p.count);
        let pick = rng.below(pattern_count + products.sample.len() as u64);
        match &products.pattern {
            Some(p) if pick < p.count => {
                format!("{}{:0width$}", p.prefix, p.start + pick, width = p.width)
            }
            _ => products.sample[(pick - pattern_count) as usize].clone(),
        }
    }

    fn pick<'a>(&self, values: &'a [String], rng: &mut Rng) -> &'a str {
        &values[rng.below(values.len() as u64) as usize]
    }

    /// Reads the storefront stock of one product (hot SKU correctness).
    pub async fn stock(&self, id: &str) -> Result<i64, String> {
        let response = self
            .request(Method::GET, &format!("/store-api/product/{id}"))
            .send()
            .await
            .map_err(|e| format!("stock read: {e}"))?;
        let status = response.status();
        let body: Value = response
            .json()
            .await
            .map_err(|e| format!("stock read: {e}"))?;
        body.pointer("/product/stock")
            .and_then(Value::as_i64)
            .ok_or(format!("stock read: HTTP {status} without product.stock"))
    }

    /// Sets the hot SKU to its dataset stock through the merchant editor (aggregate revision CAS).
    pub async fn reset_stock(&self, id: &str, stock: i64) -> Result<(), String> {
        let path = format!("/api/merchant/products/{id}");
        let response = self
            .merchant(Method::GET, &path)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !response.status().is_success() {
            return Err(format!("product editor read: HTTP {}", response.status()));
        }
        let mut editor: Value = response.json().await.map_err(|e| e.to_string())?;
        let slot = editor
            .pointer_mut("/commerce/stock")
            .ok_or("product editor without commerce.stock")?;
        *slot = json!(stock);
        let response = self
            .merchant(Method::PUT, &path)
            .json(&editor)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !response.status().is_success() {
            return Err(format!("stock reset: HTTP {}", response.status()));
        }
        Ok(())
    }

    /// Runs one arrival of a scenario: a weighted single step or the whole journey.
    pub async fn arrival(&self, scenario: &Scenario, seed: u64) -> bool {
        let mut journey = Journey::new(seed);
        match scenario.mode {
            Mode::Pick => {
                let total: u64 = scenario.steps.iter().map(|s| u64::from(s.weight)).sum();
                let mut pick = journey.rng.below(total);
                for step in &scenario.steps {
                    if pick < u64::from(step.weight) {
                        return self.step(step.endpoint, &mut journey).await;
                    }
                    pick -= u64::from(step.weight);
                }
                false
            }
            Mode::Journey => {
                for step in &scenario.steps {
                    if !self.step(step.endpoint, &mut journey).await {
                        return false;
                    }
                }
                true
            }
        }
    }

    async fn step(&self, endpoint: Endpoint, j: &mut Journey) -> bool {
        match endpoint {
            Endpoint::ProductList
            | Endpoint::CategoryPage
            | Endpoint::ProductDetail
            | Endpoint::Search
            | Endpoint::SearchFacets
            | Endpoint::CategoryFacets
            | Endpoint::Navigation
            | Endpoint::NavigationRoot => self.read(endpoint, j).await,
            Endpoint::CartCreate
            | Endpoint::CartAdd
            | Endpoint::CartChange
            | Endpoint::HotSkuAdd => self.cart(endpoint, j).await,
            Endpoint::OrderPlace | Endpoint::HotSkuOrder => self.order(endpoint, j).await,
            Endpoint::MerchantProducts
            | Endpoint::MerchantOrders
            | Endpoint::MerchantOverview
            | Endpoint::ImportBatch => self.admin(endpoint).await,
        }
    }

    async fn read(&self, endpoint: Endpoint, j: &mut Journey) -> bool {
        let page = |v: &Value| v.get("elements").is_some_and(Value::is_array);
        let request = match endpoint {
            Endpoint::ProductList => self
                .request(Method::POST, "/store-api/product")
                .json(&json!({"limit": 50})),
            Endpoint::CategoryPage => {
                let category = self.pick(&self.dataset.categories, &mut j.rng);
                self.request(Method::POST, "/store-api/product")
                    .json(&json!({"categoryId": category, "limit": 24}))
            }
            Endpoint::Search => {
                let term = self.pick(&self.dataset.search_terms, &mut j.rng).to_owned();
                // Half of the searches narrow by category: the closest existing facet filter.
                let mut body = json!({"search": term, "limit": 50});
                if !self.dataset.categories.is_empty() && j.rng.below(2) == 0 {
                    let category = self.pick(&self.dataset.categories, &mut j.rng);
                    if let Some(map) = body.as_object_mut() {
                        map.insert("categoryId".into(), json!(category));
                    }
                }
                self.request(Method::POST, "/store-api/product").json(&body)
            }
            Endpoint::SearchFacets => {
                let term = self.pick(&self.dataset.search_terms, &mut j.rng).to_owned();
                return self
                    .send(
                        endpoint,
                        self.request(Method::POST, "/store-api/product")
                            .json(&json!({"search": term, "limit": 24, "facets": true})),
                        |v| page(v) && v.get("facets").is_some_and(Value::is_object),
                    )
                    .await
                    .is_some();
            }
            Endpoint::CategoryFacets => {
                let category = self.pick(&self.dataset.categories, &mut j.rng);
                return self
                    .send(
                        endpoint,
                        self.request(Method::POST, "/store-api/product").json(
                            &json!({"categoryId": category, "limit": 24, "facets": true, "sort": "price-asc"}),
                        ),
                        |v| page(v) && v.get("facets").is_some_and(Value::is_object),
                    )
                    .await
                    .is_some();
            }
            Endpoint::Navigation if !self.dataset.categories.is_empty() => {
                let parent = self.pick(&self.dataset.categories, &mut j.rng);
                self.request(Method::GET, "/store-api/navigation")
                    .query(&[("parentId", parent)])
            }
            Endpoint::Navigation | Endpoint::NavigationRoot => {
                self.request(Method::GET, "/store-api/navigation")
            }
            _ => {
                let id = self.product(&mut j.rng);
                let request = self.request(Method::GET, &format!("/store-api/product/{id}"));
                let found = self
                    .send(endpoint, request, |v| {
                        v.pointer("/product/id").and_then(Value::as_str) == Some(id.as_str())
                    })
                    .await;
                return found.is_some();
            }
        };
        self.send(endpoint, request, page).await.is_some()
    }

    async fn cart(&self, endpoint: Endpoint, j: &mut Journey) -> bool {
        let cart = |v: &Value| v.get("token").is_some_and(Value::is_string);
        let request = match (endpoint, &j.cart_token) {
            (Endpoint::CartCreate, _) => self
                .request(Method::POST, "/store-api/checkout/cart")
                .json(&json!({"session": uuid::Uuid::new_v4().simple().to_string()})),
            (_, None) => return false,
            (Endpoint::CartChange, Some(token)) => {
                let id = j
                    .product
                    .clone()
                    .unwrap_or_else(|| self.product(&mut j.rng));
                self.request(Method::PUT, "/store-api/checkout/cart")
                    .header("sw-context-token", token)
                    .json(&json!({"revision": j.revision, "items": [{"id": id, "quantity": 2}]}))
            }
            (_, Some(token)) => {
                let id = match (endpoint, &self.dataset.hot_sku) {
                    (Endpoint::HotSkuAdd, Some(hot)) => hot.id.clone(),
                    _ => self.product(&mut j.rng),
                };
                j.product = Some(id.clone());
                self.request(Method::POST, "/store-api/checkout/cart/line-item")
                    .header("sw-context-token", token)
                    .json(&json!({"items": [{"referencedId": id, "quantity": 1}]}))
            }
        };
        let Some(value) = self.send(endpoint, request, cart).await else {
            return false;
        };
        j.cart_token = value
            .get("token")
            .and_then(Value::as_str)
            .map(str::to_owned);
        j.revision = value.get("revision").and_then(Value::as_i64);
        true
    }

    async fn order(&self, endpoint: Endpoint, j: &mut Journey) -> bool {
        let Some(token) = &j.cart_token else {
            return false;
        };
        let request = self
            .request(Method::POST, "/store-api/checkout/order")
            .header("sw-context-token", token)
            .header(
                "Idempotency-Key",
                format!("load-{}", uuid::Uuid::new_v4().simple()),
            )
            .json(&json!({}));
        let placed = |v: &Value| v.get("id").is_some_and(Value::is_string);
        let Some(order) = self.send(endpoint, request, placed).await else {
            return false;
        };
        let id = order
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let mut recorder = self.recorder.lock().unwrap_or_else(|e| e.into_inner());
        recorder.orders.push((endpoint, id));
        true
    }

    /// Sends one prepared purchase confirmation and returns the status and body unjudged.
    pub async fn confirm(&self, cart_token: &str, key: &str) -> Result<(u16, Value), String> {
        let response = self
            .request(Method::POST, "/store-api/checkout/order")
            .header("sw-context-token", cart_token)
            .header("Idempotency-Key", key)
            .json(&json!({}))
            .send()
            .await
            .map_err(|e| format!("order: {e}"))?;
        let status = response.status().as_u16();
        let body = response.json().await.unwrap_or(Value::Null);
        Ok((status, body))
    }

    async fn admin(&self, endpoint: Endpoint) -> bool {
        let object = |v: &Value| v.is_object();
        let request = match endpoint {
            Endpoint::MerchantProducts => {
                self.merchant(Method::GET, "/api/merchant/products?limit=50")
            }
            Endpoint::MerchantOrders => self.merchant(Method::GET, "/api/merchant/orders?limit=50"),
            Endpoint::MerchantOverview => self.merchant(Method::GET, "/api/merchant/overview"),
            _ => {
                if self.imports.is_empty() {
                    return false;
                }
                let next = self.import_next.fetch_add(1, Ordering::Relaxed) % self.imports.len();
                self.merchant(Method::POST, "/api/merchant/imports")
                    .json(&self.imports[next])
            }
        };
        self.send(endpoint, request, object).await.is_some()
    }
}

fn transport_class(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        "timeout".into()
    } else if e.is_connect() {
        "connect".into()
    } else {
        "transport".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_classes_group_refusals() {
        assert_eq!(status_class(StatusCode::TOO_MANY_REQUESTS), OVERLOADED);
        assert_eq!(status_class(StatusCode::CONFLICT), "http-409");
        let problem = br#"{"errors":[{"status":409,"detail":"Insufficient stock"}]}"#;
        assert_eq!(reason(problem), "Insufficient stock");
        assert_eq!(reason(b"<html>bad gateway"), "<html>bad gateway");
        assert_eq!(status_class(StatusCode::GATEWAY_TIMEOUT), "gateway-timeout");
    }

    #[test]
    fn a_rate_limit_policy_names_its_bucket() {
        let policy = Policy::parse("80;w=4;name=\"client-store\"").unwrap();
        assert_eq!((policy.limit, policy.window_seconds), (80, 4));
        assert!(policy.per_client());
        assert!(
            !Policy::parse("400;w=2;name=\"shop-store\"")
                .unwrap()
                .per_client()
        );
        for broken in [
            "",
            "80",
            "80;w=4",
            "x;w=4;name=\"client-store\"",
            "80;w;name=\"a\"",
        ] {
            assert_eq!(Policy::parse(broken), None, "{broken}");
        }
    }
}
