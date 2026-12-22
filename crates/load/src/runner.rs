//! Drives a profile: one scheduler per stream issues arrivals on time and never waits for responses.
use crate::config::{Check, Dataset, Need, Profile, Scenario, Share};
use crate::ops::{Ctx, Recorder};
use crate::safety::Environment;
use crate::schedule::{Plan, Rng};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct Options {
    pub base_url: String,
    pub environment: Environment,
    pub profile: Profile,
    pub scenarios: BTreeMap<String, Scenario>,
    pub dataset: Dataset,
    pub imports: Vec<Value>,
    pub scale: f64,
    pub duration: u64,
    pub seed: u64,
    pub timeout: Duration,
    pub max_in_flight: usize,
    pub drain: Duration,
    /// One of several clients of a common run: they start together and share one hot-SKU stock.
    pub client: Option<Share>,
}

/// Counters of one stream, shared with the tasks it spawned.
#[derive(Default)]
pub struct StreamCounters {
    pub succeeded: AtomicU64,
    pub failed: AtomicU64,
}

pub struct StreamResult {
    pub scenario: String,
    pub description: String,
    pub planned: f64,
    pub issued: u64,
    pub dropped: u64,
    pub lags_us: Vec<u32>,
    pub counters: Arc<StreamCounters>,
}

/// What `run` hands to the report.
pub struct Outcome {
    pub server: Value,
    pub elapsed: f64,
    pub streams: Vec<StreamResult>,
    pub skipped: Vec<crate::report::Skipped>,
    pub hooks: Vec<Value>,
    pub hot_sku: Option<crate::report::HotSku>,
    /// This client's address on the way to the server.
    pub address: String,
    pub recorder: Recorder,
    pub unfinished: usize,
}

/// Why a scenario cannot run against this dataset, if it cannot.
pub fn missing(scenario: &Scenario, ctx: &Ctx) -> Option<String> {
    let d = &ctx.dataset;
    scenario.needs().into_iter().find_map(|need| {
        let absent = match need {
            Need::Categories => d.categories.is_empty(),
            Need::SearchTerms => d.search_terms.is_empty(),
            Need::MerchantToken => ctx.merchant_token.is_none(),
            Need::HotSku => d.hot_sku.is_none(),
            Need::ImportRequests => ctx.imports.is_empty(),
        };
        absent.then(|| format!("dataset {} lacks {need:?}", d.id))
    })
}

pub async fn health(client: &reqwest::Client, base: &str) -> Result<Value, String> {
    let response = client
        .get(format!("{base}/health"))
        .send()
        .await
        .map_err(|e| format!("/health unreachable: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("/health answered HTTP {}", response.status()));
    }
    response.json().await.map_err(|e| format!("/health: {e}"))
}

async fn drive(
    ctx: Arc<Ctx>,
    scenario: Arc<Scenario>,
    plan: Plan,
    seed: u64,
    t0: Instant,
    in_flight: Arc<AtomicUsize>,
    max_in_flight: usize,
) -> StreamResult {
    let mut rng = Rng::new(seed);
    let counters = Arc::new(StreamCounters::default());
    let (mut position, mut issued, mut dropped, mut lags_us) = (0.0, 0u64, 0u64, Vec::new());
    while let Some((at, next)) = plan.next(position, issued + dropped, &mut rng) {
        position = next;
        let due = t0 + Duration::from_secs_f64(at);
        tokio::time::sleep_until(due.into()).await;
        let lag = Instant::now().saturating_duration_since(due);
        lags_us.push(lag.as_micros().min(u32::MAX as u128) as u32);
        // The generator never queues: an arrival beyond the in-flight cap is dropped and reported.
        if in_flight.load(Ordering::Relaxed) >= max_in_flight {
            dropped += 1;
            continue;
        }
        issued += 1;
        in_flight.fetch_add(1, Ordering::Relaxed);
        let (ctx, scenario, counters, in_flight) = (
            ctx.clone(),
            scenario.clone(),
            counters.clone(),
            in_flight.clone(),
        );
        let arrival_seed = rng.next_u64();
        tokio::spawn(async move {
            let counter = if ctx.arrival(&scenario, arrival_seed).await {
                &counters.succeeded
            } else {
                &counters.failed
            };
            counter.fetch_add(1, Ordering::Relaxed);
            in_flight.fetch_sub(1, Ordering::Relaxed);
        });
    }
    StreamResult {
        scenario: scenario.name.clone(),
        description: scenario.description.clone(),
        planned: plan.expected(),
        issued,
        dropped,
        lags_us,
        counters,
    }
}

/// Runs the named external command at its offset; the command comes from the environment.
async fn hook(name: String, var: String, at: u64, t0: Instant) -> Value {
    tokio::time::sleep_until((t0 + Duration::from_secs(at)).into()).await;
    let Ok(command) = std::env::var(&var) else {
        return json!({"name": name, "atSeconds": at, "skipped": format!("{var} not set")});
    };
    let started = Instant::now();
    let status = tokio::process::Command::new("sh")
        .arg("-c")
        .arg(&command)
        .status()
        .await;
    json!({
        "name": name, "atSeconds": at,
        "startedAtSeconds": round(started.duration_since(t0).as_secs_f64()),
        "durationMs": round(started.elapsed().as_secs_f64() * 1000.0),
        "exitCode": status.as_ref().ok().and_then(|s| s.code()),
        "error": status.err().map(|e| e.to_string()),
    })
}

pub fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

async fn hot_sku_before(
    ctx: &Ctx,
    profile: &Profile,
    shared: bool,
) -> Result<Option<(String, i64, i64, bool)>, String> {
    if !profile.correctness.contains(&Check::HotSku) {
        return Ok(None);
    }
    let hot = ctx
        .dataset
        .hot_sku
        .clone()
        .ok_or("hot SKU check needs dataset.hotSku")?;
    // In a common run the stock is prepared once, before the clients start.
    let reset = ctx.merchant_token.is_some() && !shared;
    if reset {
        ctx.reset_stock(&hot.id, hot.stock).await?;
    }
    let before = ctx.stock(&hot.id).await?;
    Ok(Some((hot.id, hot.stock, before, reset)))
}

/// The local address the system uses towards `base_url`; a connected UDP socket sends nothing.
async fn own_address(base_url: &str) -> Result<String, String> {
    let host = crate::safety::host(base_url)?;
    let socket = tokio::net::UdpSocket::bind("0.0.0.0:0")
        .await
        .map_err(|e| e.to_string())?;
    socket
        .connect((host.as_str(), 9))
        .await
        .map_err(|e| format!("no route to {host}: {e}"))?;
    let address = socket.local_addr().map_err(|e| e.to_string())?;
    Ok(address.ip().to_string())
}

/// The instant of a common start given as Unix seconds.
fn common_start(start_at: f64) -> Result<Instant, String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs_f64();
    if start_at <= now {
        return Err(format!(
            "the common start passed {:.1} s ago: prepare the clients earlier",
            now - start_at
        ));
    }
    Ok(Instant::now() + Duration::from_secs_f64(start_at - now))
}

fn context(base_url: &str, dataset: Dataset, timeout: Duration) -> Result<Ctx, String> {
    let client = reqwest::Client::builder()
        .timeout(timeout)
        .pool_max_idle_per_host(4096)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;
    let merchant_token = dataset
        .merchant
        .as_ref()
        .and_then(|m| std::env::var(&m.token_env).ok())
        .filter(|t| !t.is_empty());
    Ok(Ctx {
        client,
        base: base_url.to_owned(),
        dataset,
        merchant_token,
        imports: Vec::new(),
        import_next: AtomicUsize::new(0),
        recorder: Mutex::new(Recorder::default()),
    })
}

/// Confirms one prepared cart at the common start. A purchase that several addresses confirm at the
/// same instant must stay one order; the caller compares the answers of all clients.
pub async fn confirm(
    base_url: &str,
    dataset: Dataset,
    timeout: Duration,
    cart_token: &str,
    key: &str,
    start_at: Option<f64>,
) -> Result<Value, String> {
    let ctx = context(base_url, dataset, timeout)?;
    let address = own_address(base_url).await?;
    // Opens the connection, so that the confirmations and not the handshakes meet at the server.
    health(&ctx.client, base_url).await?;
    if let Some(start_at) = start_at {
        tokio::time::sleep_until(common_start(start_at)?.into()).await;
    }
    let (status, body) = ctx.confirm(cart_token, key).await?;
    Ok(json!({
        "address": address, "status": status, "orderId": body.get("id"),
        "error": body.pointer("/errors/0/detail"),
    }))
}

/// Starts schedulers and hooks, waits for the end plus the drain window, and collects everything.
pub async fn run(options: Options) -> Result<Outcome, String> {
    let mut ctx = context(&options.base_url, options.dataset.clone(), options.timeout)?;
    ctx.imports = options.imports.clone();
    let ctx = Arc::new(ctx);
    let address = own_address(&options.base_url).await?;
    let server = health(&ctx.client, &options.base_url).await?;
    let hot = hot_sku_before(&ctx, &options.profile, options.client.is_some()).await?;
    let duration = options.duration as f64;
    let in_flight = Arc::new(AtomicUsize::new(0));
    let t0 = match options.client {
        Some(share) => common_start(share.start_at)?,
        None => Instant::now() + Duration::from_millis(200),
    };
    let (mut tasks, mut skipped) = (Vec::new(), Vec::new());
    for (index, stream) in options.profile.streams.iter().enumerate() {
        let scenario = Arc::new(options.scenarios[&stream.scenario].clone());
        if let Some(reason) = missing(&scenario, &ctx) {
            skipped.push(crate::report::Skipped {
                scenario: scenario.name.clone(),
                reason,
            });
            continue;
        }
        let plan = Plan::new(stream, options.scale, duration);
        let seed = options.seed ^ (index as u64 + 1).wrapping_mul(0x9E37_79B9);
        tasks.push(tokio::spawn(drive(
            ctx.clone(),
            scenario,
            plan,
            seed,
            t0,
            in_flight.clone(),
            options.max_in_flight,
        )));
    }
    let hooks: Vec<_> = options
        .profile
        .hooks
        .iter()
        .map(|h| tokio::spawn(hook(h.name.clone(), h.env_var(), h.at_seconds, t0)))
        .collect();
    let mut streams = Vec::new();
    for task in tasks {
        streams.push(task.await.map_err(|e| e.to_string())?);
    }
    let deadline = Instant::now() + options.drain;
    while in_flight.load(Ordering::Relaxed) > 0 && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let elapsed = Instant::now().saturating_duration_since(t0).as_secs_f64();
    let unfinished = in_flight.load(Ordering::Relaxed);
    let mut hook_results = Vec::new();
    for task in hooks {
        hook_results.push(task.await.map_err(|e| e.to_string())?);
    }
    let recorder = std::mem::take(&mut *ctx.recorder.lock().unwrap_or_else(|e| e.into_inner()));
    let hot_sku = match hot {
        None => None,
        Some((id, stock, before, reset)) => {
            let after = ctx.stock(&id).await?;
            Some(crate::report::HotSku::observe(
                &recorder, &id, stock, before, after, reset,
            ))
        }
    };
    Ok(Outcome {
        server,
        elapsed,
        streams,
        skipped,
        hooks: hook_results,
        hot_sku,
        address,
        recorder,
        unfinished,
    })
}
