//! Bounded per-process route metrics: method × route template counts, status classes, latency histogram, bytes and DB transactions; never tenants, IDs or customers.
use axum::body::{Body, Bytes, HttpBody};
use axum::http::{Method, StatusCode};
use axum::response::Response;
use http_body::{Frame, SizeHint};
use serde::Serialize;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, LazyLock, RwLock};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

/// Upper bounds of the latency buckets in milliseconds; one extra bucket counts everything slower.
pub const BUCKETS_MS: [u64; 14] = [
    1, 2, 5, 10, 25, 50, 100, 250, 500, 1_000, 2_500, 5_000, 10_000, 30_000,
];
/// Route templates are finite, but a cap keeps memory bounded if a router ever grows unbounded templates.
const MAX_ROUTES: usize = 2048;
/// Requests whose template would exceed the cap are counted under this key instead of being dropped.
pub const OVERFLOW: &str = "<overflow>";
/// Requests no router template matched (fallback assets, hosted frontends, unknown paths).
pub const UNMATCHED: &str = "<unmatched>";
const METHODS: [&str; 8] = [
    "GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "OTHER",
];

fn method_index(method: &Method) -> usize {
    METHODS
        .iter()
        .position(|m| *m == method.as_str())
        .unwrap_or(METHODS.len() - 1)
}

/// Lock-free counters of one method and route template.
#[derive(Default)]
pub struct RouteCounter {
    count: AtomicU64,
    classes: [AtomicU64; 5],
    buckets: [AtomicU64; BUCKETS_MS.len() + 1],
    sum_us: AtomicU64,
    max_us: AtomicU64,
    bytes: AtomicU64,
    db_transactions: AtomicU64,
}

impl RouteCounter {
    pub fn record(&self, status: StatusCode, elapsed: Duration, db_transactions: u32) {
        self.count.fetch_add(1, Relaxed);
        let class = usize::from(status.as_u16() / 100).clamp(1, 5) - 1;
        self.classes[class].fetch_add(1, Relaxed);
        let us = u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX);
        let bucket = BUCKETS_MS
            .iter()
            .position(|bound| us <= bound * 1000)
            .unwrap_or(BUCKETS_MS.len());
        self.buckets[bucket].fetch_add(1, Relaxed);
        self.sum_us.fetch_add(us, Relaxed);
        self.max_us.fetch_max(us, Relaxed);
        self.db_transactions
            .fetch_add(u64::from(db_transactions), Relaxed);
    }
    fn add_bytes(&self, bytes: usize) {
        self.bytes
            .fetch_add(u64::try_from(bytes).unwrap_or(u64::MAX), Relaxed);
    }
}

/// All route counters of this process since it started.
pub struct RouteMetrics {
    started: Instant,
    routes: RwLock<HashMap<String, [Option<Arc<RouteCounter>>; METHODS.len()]>>,
}

static GLOBAL: LazyLock<RouteMetrics> = LazyLock::new(RouteMetrics::default);

/// The process-wide registry the HTTP middleware records into.
pub fn global() -> &'static RouteMetrics {
    &GLOBAL
}

impl Default for RouteMetrics {
    fn default() -> Self {
        Self {
            started: Instant::now(),
            routes: RwLock::default(),
        }
    }
}

impl RouteMetrics {
    /// The counter for a method and router template (never a raw path); the read lock is the hot path.
    pub fn counter(&self, method: &Method, route: &str) -> Arc<RouteCounter> {
        let index = method_index(method);
        if let Some(counter) = self
            .routes
            .read()
            .ok()
            .and_then(|routes| routes.get(route).and_then(|slots| slots[index].clone()))
        {
            return counter;
        }
        let mut routes = self
            .routes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let key = if routes.len() >= MAX_ROUTES && !routes.contains_key(route) {
            OVERFLOW
        } else {
            route
        };
        routes.entry(key.to_owned()).or_default()[index]
            .get_or_insert_with(Arc::default)
            .clone()
    }

    pub fn snapshot(&self) -> Snapshot {
        let routes = self
            .routes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut out = Vec::new();
        for (route, slots) in routes.iter() {
            for (index, counter) in slots.iter().enumerate() {
                if let Some(counter) = counter {
                    out.push(RouteSnapshot::read(METHODS[index], route, counter));
                }
            }
        }
        out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.route.cmp(&b.route)));
        Snapshot {
            uptime_seconds: self.started.elapsed().as_secs(),
            buckets_ms: BUCKETS_MS.to_vec(),
            routes: out,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub uptime_seconds: u64,
    pub buckets_ms: Vec<u64>,
    pub routes: Vec<RouteSnapshot>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Latency {
    pub mean_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteSnapshot {
    pub method: &'static str,
    pub route: String,
    pub count: u64,
    /// Responses per status class `1xx`..`5xx`.
    pub status: HashMap<&'static str, u64>,
    pub latency: Latency,
    /// Per-bucket (not cumulative) counts; the last entry counts responses slower than the last bound.
    pub buckets: Vec<u64>,
    sum_us: u64,
    /// Bytes of response bodies written so far, after compression.
    pub response_bytes: u64,
    /// Scoped database transactions begun inside the request task (a lower bound of SQL work).
    pub db_transactions: u64,
}

const CLASSES: [&str; 5] = ["1xx", "2xx", "3xx", "4xx", "5xx"];

impl RouteSnapshot {
    fn read(method: &'static str, route: &str, c: &RouteCounter) -> Self {
        let buckets: Vec<u64> = c.buckets.iter().map(|b| b.load(Relaxed)).collect();
        let count: u64 = buckets.iter().sum();
        let sum_us = c.sum_us.load(Relaxed);
        let max_ms = c.max_us.load(Relaxed) as f64 / 1000.0;
        let mean_ms = if count == 0 {
            0.0
        } else {
            sum_us as f64 / count as f64 / 1000.0
        };
        Self {
            method,
            route: route.to_owned(),
            count,
            status: CLASSES
                .iter()
                .zip(&c.classes)
                .map(|(name, n)| (*name, n.load(Relaxed)))
                .collect(),
            latency: Latency {
                mean_ms: round(mean_ms),
                p50_ms: round(quantile(&buckets, 0.50, max_ms)),
                p95_ms: round(quantile(&buckets, 0.95, max_ms)),
                p99_ms: round(quantile(&buckets, 0.99, max_ms)),
                max_ms: round(max_ms),
            },
            buckets,
            sum_us,
            response_bytes: c.bytes.load(Relaxed),
            db_transactions: c.db_transactions.load(Relaxed),
        }
    }
}

fn round(ms: f64) -> f64 {
    (ms * 100.0).round() / 100.0
}

/// Estimates a quantile by linear interpolation inside the histogram bucket that contains it.
/// The slowest bucket is bounded by the observed maximum, so an estimate never exceeds reality.
pub fn quantile(buckets: &[u64], q: f64, max_ms: f64) -> f64 {
    let total: u64 = buckets.iter().sum();
    if total == 0 {
        return 0.0;
    }
    let rank = (q * total as f64).ceil().max(1.0);
    let mut seen = 0u64;
    for (index, n) in buckets.iter().enumerate() {
        if *n == 0 {
            continue;
        }
        if (seen + n) as f64 >= rank {
            let lower = if index == 0 {
                0.0
            } else {
                BUCKETS_MS[index - 1] as f64
            };
            let upper = BUCKETS_MS
                .get(index)
                .map_or(max_ms, |b| *b as f64)
                .min(max_ms.max(lower));
            let within = (rank - seen as f64) / *n as f64;
            return lower + (upper - lower) * within;
        }
        seen += n;
    }
    max_ms
}

fn label(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

/// Prometheus text exposition (format 0.0.4) of a snapshot.
pub fn prometheus(snapshot: &Snapshot) -> String {
    let mut out = String::new();
    out.push_str("# HELP veyndo_http_requests_total HTTP responses by method, route template and status class since process start.\n# TYPE veyndo_http_requests_total counter\n");
    for r in &snapshot.routes {
        let (m, route) = (r.method, label(&r.route));
        for class in CLASSES {
            let n = r.status.get(class).copied().unwrap_or(0);
            if n > 0 {
                let _ = writeln!(
                    out,
                    "veyndo_http_requests_total{{method=\"{m}\",route=\"{route}\",class=\"{class}\"}} {n}"
                );
            }
        }
    }
    out.push_str("# HELP veyndo_http_request_duration_seconds Time until response headers, by method and route template.\n# TYPE veyndo_http_request_duration_seconds histogram\n");
    for r in &snapshot.routes {
        let (m, route) = (r.method, label(&r.route));
        let mut cumulative = 0;
        for (index, n) in r.buckets.iter().enumerate() {
            cumulative += n;
            let le = BUCKETS_MS
                .get(index)
                .map_or("+Inf".to_owned(), |b| format!("{}", *b as f64 / 1000.0));
            let _ = writeln!(
                out,
                "veyndo_http_request_duration_seconds_bucket{{method=\"{m}\",route=\"{route}\",le=\"{le}\"}} {cumulative}"
            );
        }
        let _ = writeln!(
            out,
            "veyndo_http_request_duration_seconds_sum{{method=\"{m}\",route=\"{route}\"}} {}\nveyndo_http_request_duration_seconds_count{{method=\"{m}\",route=\"{route}\"}} {}",
            r.sum_us as f64 / 1_000_000.0,
            r.count
        );
    }
    for (name, help, value) in [
        (
            "veyndo_http_response_bytes_total",
            "Response body bytes written after compression.",
            (|r: &RouteSnapshot| r.response_bytes) as fn(&RouteSnapshot) -> u64,
        ),
        (
            "veyndo_http_db_transactions_total",
            "Scoped database transactions begun inside the request task.",
            |r: &RouteSnapshot| r.db_transactions,
        ),
    ] {
        let _ = writeln!(out, "# HELP {name} {help}\n# TYPE {name} counter");
        for r in &snapshot.routes {
            let _ = writeln!(
                out,
                "{name}{{method=\"{}\",route=\"{}\"}} {}",
                r.method,
                label(&r.route),
                value(r)
            );
        }
    }
    out
}

/// Wraps a response body so the bytes actually written are added to the route counter.
/// Size hints are forwarded unchanged, so Content-Length and chunking behave as before.
pub fn count_body(response: Response, counter: Arc<RouteCounter>) -> Response {
    response.map(|inner| Body::new(Counted { inner, counter }))
}

struct Counted {
    inner: Body,
    counter: Arc<RouteCounter>,
}

impl HttpBody for Counted {
    type Data = Bytes;
    type Error = axum::Error;
    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        let polled = Pin::new(&mut self.inner).poll_frame(cx);
        if let Poll::Ready(Some(Ok(frame))) = &polled
            && let Some(data) = frame.data_ref()
        {
            self.counter.add_bytes(data.len());
        }
        polled
    }
    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }
    fn size_hint(&self) -> SizeHint {
        self.inner.size_hint()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn records_classes_buckets_and_transactions_per_method_and_template() {
        let metrics = RouteMetrics::default();
        let get = metrics.counter(&Method::GET, "/api/products/{id}");
        for (status, elapsed) in [(200, 3), (200, 40), (404, 1), (422, 7), (503, 2_000)] {
            get.record(StatusCode::from_u16(status).unwrap(), ms(elapsed), 2);
        }
        metrics
            .counter(&Method::POST, "/api/products/{id}")
            .record(StatusCode::CREATED, ms(5), 4);
        metrics
            .counter(
                &Method::from_bytes(b"PROPFIND").unwrap(),
                "/api/products/{id}",
            )
            .record(StatusCode::METHOD_NOT_ALLOWED, ms(1), 0);
        let snapshot = metrics.snapshot();
        assert_eq!(snapshot.routes.len(), 3);
        let first = &snapshot.routes[0];
        assert_eq!(
            (first.method, first.route.as_str(), first.count),
            ("GET", "/api/products/{id}", 5)
        );
        assert_eq!(
            (
                first.status["2xx"],
                first.status["4xx"],
                first.status["5xx"]
            ),
            (2, 2, 1)
        );
        assert_eq!(first.db_transactions, 10);
        assert_eq!(first.buckets.iter().sum::<u64>(), 5);
        assert_eq!(first.latency.max_ms, 2000.0);
        assert!(snapshot.routes.iter().any(|r| r.method == "OTHER"));
        // The same template and method reuse one counter.
        assert!(Arc::ptr_eq(
            &metrics.counter(&Method::GET, "/api/products/{id}"),
            &get
        ));
    }

    #[test]
    fn quantiles_interpolate_inside_buckets_and_never_exceed_the_maximum() {
        let mut buckets = vec![0; BUCKETS_MS.len() + 1];
        // 90 responses in (5,10] ms, 10 in (100,250] ms.
        buckets[3] = 90;
        buckets[7] = 10;
        let p50 = quantile(&buckets, 0.5, 180.0);
        assert!(p50 > 5.0 && p50 <= 10.0, "{p50}");
        let p95 = quantile(&buckets, 0.95, 180.0);
        assert!(p95 > 100.0 && p95 <= 180.0, "{p95}");
        assert!(quantile(&buckets, 0.99, 180.0) <= 180.0);
        assert_eq!(quantile(&[0; 15], 0.5, 0.0), 0.0);
        // Slower than every bound: bounded by the observed maximum.
        let mut slow = vec![0; BUCKETS_MS.len() + 1];
        slow[BUCKETS_MS.len()] = 3;
        assert_eq!(quantile(&slow, 0.99, 45_000.0), 45_000.0);
    }

    #[test]
    fn template_count_is_capped_without_dropping_requests() {
        let metrics = RouteMetrics::default();
        for i in 0..(MAX_ROUTES + 10) {
            metrics
                .counter(&Method::GET, &format!("/r/{i}"))
                .record(StatusCode::OK, ms(1), 0);
        }
        let snapshot = metrics.snapshot();
        assert_eq!(snapshot.routes.len(), MAX_ROUTES + 1);
        let overflow = snapshot
            .routes
            .iter()
            .find(|r| r.route == OVERFLOW)
            .unwrap();
        assert_eq!(overflow.count, 10);
        assert_eq!(
            snapshot.routes.iter().map(|r| r.count).sum::<u64>(),
            (MAX_ROUTES + 10) as u64
        );
    }

    #[test]
    fn prometheus_text_has_cumulative_buckets_and_escaped_labels() {
        let metrics = RouteMetrics::default();
        let c = metrics.counter(&Method::GET, "/a\"b");
        c.record(StatusCode::OK, ms(3), 1);
        c.record(StatusCode::OK, ms(700), 1);
        let text = prometheus(&metrics.snapshot());
        assert!(
            text.contains(
                r#"veyndo_http_requests_total{method="GET",route="/a\"b",class="2xx"} 2"#
            )
        );
        assert!(text.contains(r#"le="0.005"} 1"#));
        assert!(text.contains(r#"le="1"} 2"#));
        assert!(text.contains(r#"le="+Inf"} 2"#));
        assert!(text.contains(
            r#"veyndo_http_request_duration_seconds_count{method="GET",route="/a\"b"} 2"#
        ));
        assert!(
            text.contains(r#"veyndo_http_db_transactions_total{method="GET",route="/a\"b"} 2"#)
        );
        assert!(
            text.lines()
                .all(|l| l.starts_with('#') || l.starts_with("veyndo_http_"))
        );
    }

    #[tokio::test]
    async fn counted_body_adds_written_bytes_and_keeps_the_size_hint() {
        let metrics = RouteMetrics::default();
        let counter = metrics.counter(&Method::GET, "/x");
        let response = count_body(Response::new(Body::from("hello world")), counter.clone());
        assert_eq!(response.body().size_hint().exact(), Some(11));
        let bytes = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        assert_eq!(&bytes[..], b"hello world");
        assert_eq!(metrics.snapshot().routes[0].response_bytes, 11);
    }
}
