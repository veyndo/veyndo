//! Per-shop and per-client token buckets for the Store API, Admin API and MCP: plan defaults, operator overrides, the replica share of fleet-wide limits and the RateLimit/Retry-After response headers.
use crate::document::{lenient, view};
use axum::http::{HeaderMap, HeaderValue};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::net::IpAddr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// The API surface a request is counted against.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surface {
    Store,
    Admin,
    Mcp,
}

impl Surface {
    pub const ALL: [Surface; 3] = [Surface::Store, Surface::Admin, Surface::Mcp];
    pub fn name(self) -> &'static str {
        match self {
            Surface::Store => "store",
            Surface::Admin => "admin",
            Surface::Mcp => "mcp",
        }
    }
    fn index(self) -> usize {
        self as usize
    }
    /// The surface of a request path; `None` for paths outside rate limiting (health, assets,
    /// sign-in with its own persistent throttles, and the operator control plane).
    pub fn of(path: &str) -> Option<Surface> {
        if path == "/mcp" || path == "/onx/mcp" {
            Some(Surface::Mcp)
        } else if path.starts_with("/store-api/")
            || path.starts_with("/ucp/")
            || path.starts_with("/oauth/agent/")
        {
            Some(Surface::Store)
        } else if path.starts_with("/api/")
            && !path.starts_with("/api/platform/")
            && !path.starts_with("/api/auth/")
        {
            Some(Surface::Admin)
        } else {
            None
        }
    }
}

/// One surface's fleet-wide limits: requests per second and burst for the shop as a whole
/// and for one client (API key, app, signed-in user or buyer address) of that shop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    pub rate: f64,
    pub burst: f64,
    pub client_rate: f64,
    pub client_burst: f64,
}

impl Rule {
    const fn new(rate: f64, burst: f64, client_rate: f64, client_burst: f64) -> Self {
        Self {
            rate,
            burst,
            client_rate,
            client_burst,
        }
    }
    fn json(&self) -> Value {
        json!({"rate":self.rate,"burst":self.burst,"clientRate":self.client_rate,"clientBurst":self.client_burst})
    }
}

/// Plan names in ascending size; the stored plan must be one of them.
pub const PLANS: [&str; 4] = ["starter", "standard", "growth", "enterprise"];

/// Fleet-wide defaults per plan: Store API, Admin API, MCP (requests per second / burst).
pub fn plan(name: &str) -> Option<[Rule; 3]> {
    Some(match name {
        "starter" => [
            Rule::new(50.0, 100.0, 10.0, 40.0),
            Rule::new(10.0, 30.0, 5.0, 15.0),
            Rule::new(5.0, 15.0, 3.0, 10.0),
        ],
        "standard" => [
            Rule::new(200.0, 400.0, 20.0, 80.0),
            Rule::new(40.0, 120.0, 20.0, 60.0),
            Rule::new(20.0, 60.0, 10.0, 30.0),
        ],
        "growth" => [
            Rule::new(1000.0, 2000.0, 30.0, 120.0),
            Rule::new(100.0, 300.0, 40.0, 120.0),
            Rule::new(50.0, 150.0, 20.0, 60.0),
        ],
        "enterprise" => [
            Rule::new(4000.0, 8000.0, 50.0, 200.0),
            Rule::new(300.0, 900.0, 100.0, 300.0),
            Rule::new(150.0, 450.0, 50.0, 150.0),
        ],
        _ => return None,
    })
}

/// One surface's override as the operator API and the stored document carry it.
#[derive(Deserialize, Default, Clone, Copy)]
#[serde(default, rename_all = "camelCase")]
struct OverrideInput {
    #[serde(deserialize_with = "lenient")]
    rate: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    burst: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    client_rate: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    client_burst: Option<f64>,
}

const MAX_RATE: f64 = 100_000.0;

fn admissible(value: f64) -> bool {
    value.is_finite() && (0.1..=MAX_RATE).contains(&value)
}

/// Validates an override document: only the three surfaces, only the four numeric fields,
/// each 0.1..100000, burst at least the rate. Returns the normalized document.
pub fn validate_overrides(overrides: &Value) -> Result<Value, String> {
    let Some(map) = overrides.as_object() else {
        return Err("overrides must be an object".into());
    };
    let mut out = serde_json::Map::new();
    for (surface, value) in map {
        if !["store", "admin", "mcp"].contains(&surface.as_str()) {
            return Err(format!("Unknown rate limit surface {surface}"));
        }
        let Some(fields) = value.as_object() else {
            return Err(format!("overrides.{surface} must be an object"));
        };
        let mut rule = serde_json::Map::new();
        for (field, number) in fields {
            if !["rate", "burst", "clientRate", "clientBurst"].contains(&field.as_str()) {
                return Err(format!("Unknown rate limit field {surface}.{field}"));
            }
            let Some(n) = number.as_f64().filter(|n| admissible(*n)) else {
                return Err(format!("{surface}.{field} must be 0.1..100000"));
            };
            rule.insert(field.clone(), json!(n));
        }
        if !rule.is_empty() {
            out.insert(surface.clone(), Value::Object(rule));
        }
    }
    let normalized = Value::Object(out);
    for surface in Surface::ALL {
        let r = apply("standard", &normalized)[surface.index()];
        if r.burst < r.rate || r.client_burst < r.client_rate {
            return Err(format!(
                "{}: burst must be at least the rate",
                surface.name()
            ));
        }
    }
    Ok(normalized)
}

/// The effective rules of a plan with overrides; an unreadable stored value keeps the plan
/// default and a burst below its rate is raised to the rate.
pub fn resolve(plan_name: &str, overrides: &Value) -> [Rule; 3] {
    let mut rules = apply(plan_name, overrides);
    for r in &mut rules {
        r.burst = r.burst.max(r.rate);
        r.client_burst = r.client_burst.max(r.client_rate);
    }
    rules
}

/// The plan with each readable override value applied as stored.
fn apply(plan_name: &str, overrides: &Value) -> [Rule; 3] {
    let mut rules = plan(plan_name).unwrap_or_else(|| plan("standard").expect("standard plan"));
    for surface in Surface::ALL {
        let Some(value) = overrides.get(surface.name()) else {
            continue;
        };
        let o: OverrideInput = view(value);
        let r = &mut rules[surface.index()];
        let pick = |current: &mut f64, value: Option<f64>| {
            if let Some(v) = value.filter(|v| admissible(*v)) {
                *current = v;
            }
        };
        pick(&mut r.rate, o.rate);
        pick(&mut r.burst, o.burst);
        pick(&mut r.client_rate, o.client_rate);
        pick(&mut r.client_burst, o.client_burst);
    }
    rules
}

/// The rules document of the operator API.
pub fn rules_json(rules: &[Rule; 3]) -> Value {
    json!({"store":rules[0].json(),"admin":rules[1].json(),"mcp":rules[2].json()})
}

/// What enforcement does: refuse (`enforce`), only send headers (`observe`) or nothing (`off`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Enforce,
    Observe,
    Off,
}

impl Mode {
    fn from_env() -> Self {
        match std::env::var("RATE_LIMITS").as_deref() {
            Err(_) | Ok("enforce") => Mode::Enforce,
            Ok("observe") => Mode::Observe,
            Ok("off") => Mode::Off,
            Ok(_) => panic!("Invalid RATE_LIMITS: expected enforce, observe or off"),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Mode::Enforce => "enforce",
            Mode::Observe => "observe",
            Mode::Off => "off",
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Bucket {
    tokens: f64,
    updated: Instant,
}

impl Bucket {
    /// Refills at `rate`, caps at `capacity`, takes one token when available; returns the
    /// tokens left after the take (negative when refused) and the bucket's capacity.
    fn take(&mut self, now: Instant, rate: f64, capacity: f64) -> f64 {
        let elapsed = now.saturating_duration_since(self.updated).as_secs_f64();
        self.tokens = (self.tokens + elapsed * rate).min(capacity);
        self.updated = now;
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            self.tokens
        } else {
            self.tokens - 1.0
        }
    }
}

const SHARDS: usize = 16;
/// Client buckets kept per process; beyond it, idle full buckets are pruned, then new clients
/// are counted only against their shop.
const MAX_CLIENTS: usize = 65_536;
const LIMITS_TTL: Duration = Duration::from_secs(30);

type Key = (String, Surface, Option<String>);

/// The outcome of one check, for the response headers.
#[derive(Clone, Debug, PartialEq)]
pub struct Decision {
    pub allowed: bool,
    /// The bucket that decided: `shop` or `client`.
    pub scope: &'static str,
    pub surface: Surface,
    /// Fleet-wide burst of the deciding bucket.
    pub limit: u32,
    /// Estimated fleet-wide remaining requests (this replica's tokens × replicas).
    pub remaining: u32,
    /// Seconds until the deciding bucket is full again.
    pub reset: u32,
    /// Seconds until the next request can pass; 0 when allowed.
    pub retry_after: u32,
    pub rate: f64,
}

impl Decision {
    /// `RateLimit-*` headers (draft-ietf-httpapi-ratelimit-headers) and `Retry-After` on refusal.
    pub fn apply(&self, headers: &mut HeaderMap) {
        let window = (f64::from(self.limit) / self.rate).ceil().max(1.0) as u32;
        let set = |headers: &mut HeaderMap, name: &'static str, value: String| {
            if let Ok(v) = HeaderValue::from_str(&value) {
                headers.insert(name, v);
            }
        };
        set(headers, "ratelimit-limit", self.limit.to_string());
        set(headers, "ratelimit-remaining", self.remaining.to_string());
        set(headers, "ratelimit-reset", self.reset.to_string());
        set(
            headers,
            "ratelimit-policy",
            format!(
                "{};w={window};name=\"{}-{}\"",
                self.limit,
                self.scope,
                self.surface.name()
            ),
        );
        if !self.allowed {
            set(headers, "retry-after", self.retry_after.max(1).to_string());
        }
    }
}

#[derive(Default)]
struct Counters {
    allowed: [AtomicU64; 3],
    shop_limited: [AtomicU64; 3],
    client_limited: [AtomicU64; 3],
}

/// Process-local buckets; each process enforces its share (1 / live HTTP replicas) of the
/// fleet-wide limits, so the fleet total matches the plan while traffic is spread evenly.
pub struct RateLimiter {
    mode: Mode,
    default_plan: String,
    shards: [Mutex<HashMap<Key, Bucket>>; SHARDS],
    limits: Mutex<HashMap<String, ([Rule; 3], Instant)>>,
    counters: Counters,
}

impl Default for RateLimiter {
    fn default() -> Self {
        let default_plan = std::env::var("RATE_LIMIT_DEFAULT_PLAN").unwrap_or("standard".into());
        assert!(
            plan(&default_plan).is_some(),
            "Invalid RATE_LIMIT_DEFAULT_PLAN"
        );
        Self {
            mode: Mode::from_env(),
            default_plan,
            shards: std::array::from_fn(|_| Mutex::new(HashMap::new())),
            limits: Mutex::new(HashMap::new()),
            counters: Counters::default(),
        }
    }
}

impl RateLimiter {
    pub fn with_mode(mode: Mode) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn default_plan(&self) -> &str {
        &self.default_plan
    }
    /// Cached rules of a shop younger than the refresh interval.
    pub fn cached(&self, tenant: &str) -> Option<[Rule; 3]> {
        let limits = self.limits.lock().unwrap();
        limits
            .get(tenant)
            .filter(|(_, at)| at.elapsed() < LIMITS_TTL)
            .map(|(rules, _)| *rules)
    }
    /// Stores freshly read rules; an operator change on this replica applies at once,
    /// other replicas pick it up within the refresh interval.
    pub fn remember(&self, tenant: &str, rules: [Rule; 3]) {
        let mut limits = self.limits.lock().unwrap();
        if limits.len() >= 8192 {
            limits.retain(|_, (_, at)| at.elapsed() < LIMITS_TTL);
        }
        if limits.len() < 8192 {
            limits.insert(tenant.into(), (rules, Instant::now()));
        }
    }
    pub fn default_rules(&self) -> [Rule; 3] {
        plan(&self.default_plan).expect("validated default plan")
    }

    /// Takes one token from the shop bucket and, when the client is known, from the client
    /// bucket. A refused request takes no shop token, so a throttled client cannot spend the
    /// shop's budget. `replicas` divides the fleet-wide rates and bursts.
    pub fn check(
        &self,
        tenant: &str,
        surface: Surface,
        client: Option<&str>,
        rules: &[Rule; 3],
        replicas: u32,
        now: Instant,
    ) -> Option<Decision> {
        if self.mode == Mode::Off {
            return None;
        }
        let rule = rules[surface.index()];
        let share = f64::from(replicas.max(1));
        let client_decision = client.and_then(|client| {
            self.take(
                (tenant.into(), surface, Some(client.into())),
                rule.client_rate,
                rule.client_burst,
                share,
                now,
                "client",
                surface,
            )
        });
        if let Some(d) = &client_decision
            && !d.allowed
        {
            self.counters.client_limited[surface.index()].fetch_add(1, Relaxed);
            return Some(self.enforced(d.clone()));
        }
        let shop = self
            .take(
                (tenant.into(), surface, None),
                rule.rate,
                rule.burst,
                share,
                now,
                "shop",
                surface,
            )
            .expect("shop bucket");
        if !shop.allowed {
            self.counters.shop_limited[surface.index()].fetch_add(1, Relaxed);
            return Some(self.enforced(shop));
        }
        self.counters.allowed[surface.index()].fetch_add(1, Relaxed);
        // Headers describe the tighter of the two buckets.
        Some(match client_decision {
            Some(c)
                if f64::from(c.remaining) / f64::from(c.limit.max(1))
                    < f64::from(shop.remaining) / f64::from(shop.limit.max(1)) =>
            {
                c
            }
            _ => shop,
        })
    }

    fn enforced(&self, mut decision: Decision) -> Decision {
        if self.mode == Mode::Observe {
            decision.allowed = true;
            decision.retry_after = 0;
        }
        decision
    }

    #[allow(clippy::too_many_arguments)]
    fn take(
        &self,
        key: Key,
        rate: f64,
        burst: f64,
        share: f64,
        now: Instant,
        scope: &'static str,
        surface: Surface,
    ) -> Option<Decision> {
        let local_rate = rate / share;
        // A replica keeps at least one request of burst, so a small limit never refuses everything.
        let capacity = (burst / share).max(1.0);
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        let shard = &self.shards[(hasher.finish() as usize) % SHARDS];
        let mut buckets = shard.lock().unwrap();
        if key.2.is_some() && !buckets.contains_key(&key) && buckets.len() >= MAX_CLIENTS / SHARDS {
            buckets.retain(|k, b| {
                k.2.is_none() || now.saturating_duration_since(b.updated) < Duration::from_secs(60)
            });
            if buckets.len() >= MAX_CLIENTS / SHARDS {
                return None;
            }
        }
        let bucket = buckets.entry(key).or_insert(Bucket {
            tokens: capacity,
            updated: now,
        });
        let left = bucket.take(now, local_rate, capacity);
        let allowed = left >= 0.0;
        let tokens = left.max(0.0);
        let reset = ((capacity - tokens) / local_rate).ceil().max(0.0) as u32;
        let retry_after = if allowed {
            0
        } else {
            ((-left) / local_rate).ceil().max(1.0) as u32
        };
        Some(Decision {
            allowed,
            scope,
            surface,
            limit: burst.round() as u32,
            remaining: ((tokens * share).floor() as u32).min(burst.round() as u32),
            reset,
            retry_after,
            rate,
        })
    }

    /// Process counters and configuration for the operator metrics.
    pub fn snapshot(&self) -> Value {
        let per = |c: &[AtomicU64; 3]| json!({"store":c[0].load(Relaxed),"admin":c[1].load(Relaxed),"mcp":c[2].load(Relaxed)});
        json!({"mode":self.mode.name(),"defaultPlan":self.default_plan,
            "scope":"process share of fleet-wide limits (limit / live HTTP replicas)",
            "allowed":per(&self.counters.allowed),
            "shopLimited":per(&self.counters.shop_limited),
            "clientLimited":per(&self.counters.client_limited)})
    }

    /// Prometheus counters of allowed and refused requests by surface and bucket.
    pub fn prometheus(&self) -> String {
        let mut out = String::from(
            "# HELP veyndo_rate_limit_requests_total Requests checked by the per-shop/per-client rate limiter.\n# TYPE veyndo_rate_limit_requests_total counter\n",
        );
        for surface in Surface::ALL {
            let i = surface.index();
            for (outcome, value) in [
                ("allowed", &self.counters.allowed[i]),
                ("shop_limited", &self.counters.shop_limited[i]),
                ("client_limited", &self.counters.client_limited[i]),
            ] {
                out.push_str(&format!(
                    "veyndo_rate_limit_requests_total{{surface=\"{}\",outcome=\"{outcome}\"}} {}\n",
                    surface.name(),
                    value.load(Relaxed)
                ));
            }
        }
        out
    }
}

/// The client a request is counted as: an agent key, an app, the presented bearer credential
/// (integration key or session; only a hash, in memory), a signed-in user or operator, else a
/// public buyer address. A private peer address (an untrusted proxy or load balancer) is no
/// client identity, so buyers behind it are counted only against the shop.
pub fn client_key(
    principal: &crate::request_context::Principal,
    authorization: Option<&str>,
    peer: Option<IpAddr>,
) -> Option<String> {
    if let Some(key) = &principal.agent_key {
        return Some(format!("key:{key}"));
    }
    if let Some(app) = &principal.app {
        return Some(format!("app:{app}"));
    }
    if let Some(token) = authorization
        .and_then(|a| a.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|t| !t.is_empty())
    {
        let mut hasher = DefaultHasher::new();
        token.hash(&mut hasher);
        return Some(format!("credential:{:016x}", hasher.finish()));
    }
    if let Some(user) = &principal.user {
        return Some(format!("user:{user}"));
    }
    if let Some(operator) = &principal.platform_user {
        return Some(format!("operator:{operator}"));
    }
    peer.filter(public).map(|ip| format!("ip:{ip}"))
}

fn public(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            !(v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.octets()[0] == 100 && (64..128).contains(&v4.octets()[1]))
        }
        IpAddr::V6(v6) => {
            !(v6.is_loopback()
                || v6.is_unspecified()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80)
        }
    }
}

/// What stands for a visitor without an account: a public IPv4 address, or the network of a public IPv6 address, which
/// one household or device changes freely inside. None when the address says nothing about the visitor.
pub fn visitor(peer: Option<IpAddr>) -> Option<String> {
    Some(match peer.filter(public)? {
        IpAddr::V4(ip) => ip.to_string(),
        IpAddr::V6(ip) => ip.octets()[..7]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
    })
}

/// The peer address; a forwarded address counts only behind a trusted proxy (last hop).
pub fn peer(
    connected: Option<IpAddr>,
    forwarded_for: Option<&str>,
    trusted: &[IpAddr],
) -> Option<IpAddr> {
    let forwarded = connected
        .filter(|ip| trusted.contains(ip))
        .and(forwarded_for)
        .and_then(|s| s.rsplit(',').next())
        .and_then(|s| s.trim().parse().ok());
    forwarded.or(connected)
}

#[cfg(test)]
mod tests;
