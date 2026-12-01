//! Fleet capacity facts of one process: the server connection check, pool occupancy sampling and the live HTTP replica count that divides fleet-wide rate limits.
use super::config;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;
use veyndo_runtime::scoped_pool::ScopedPool;
use veyndo_runtime::tenant_scope::{Scope, scoped};

/// The system share of a split pool; the tenant pool receives the rest of `DB_POOL_MAX`.
pub fn system_share(pool_max: u32) -> u32 {
    (pool_max / 3).clamp(2, 4)
}

/// Server limits read once at startup, for the check and the infrastructure snapshot.
#[derive(Clone, Copy, Debug, Default)]
pub struct ServerLimits {
    pub max_connections: u32,
    pub superuser_reserved: u32,
    pub reserved: u32,
}

static SERVER: std::sync::OnceLock<ServerLimits> = std::sync::OnceLock::new();

/// Compares the configured fleet budget with the server's real connection limit.
/// `DB_CONNECTION_CHECK=strict` refuses to start; the default `warn` logs the shortfall.
pub async fn check_server(db: &ScopedPool) {
    let row = scoped(
        Scope::System,
        sqlx::query!(
            r#"SELECT current_setting('max_connections')::int AS "max!", current_setting('superuser_reserved_connections')::int AS "superuser!", coalesce(nullif(current_setting('reserved_connections', true), ''), '0')::int AS "reserved!""#
        )
        .fetch_one(db),
    )
    .await;
    let Ok(row) = row else {
        eprintln!(
            "Database connection limits unavailable; connection budget not checked against the server"
        );
        return;
    };
    let limits = ServerLimits {
        max_connections: row.max.max(0) as u32,
        superuser_reserved: row.superuser.max(0) as u32,
        reserved: row.reserved.max(0) as u32,
    };
    let _ = SERVER.set(limits);
    let c = config::get();
    let allowance = config::server_allowance(
        limits.max_connections,
        limits.superuser_reserved,
        limits.reserved,
        c.connection_headroom,
    );
    if c.connection_budget > allowance {
        let message = format!(
            "DB_CLUSTER_CONNECTION_BUDGET {} exceeds the server allowance {allowance} (max_connections {} - superuser_reserved {} - reserved {} - DB_CONNECTION_HEADROOM {})",
            c.connection_budget,
            limits.max_connections,
            limits.superuser_reserved,
            limits.reserved,
            c.connection_headroom
        );
        assert!(!c.server_check_strict, "{message}");
        eprintln!("connection_budget_warning {message}");
    }
}

/// The budget numbers of this process for the operator infrastructure view.
pub fn budget_snapshot() -> serde_json::Value {
    let c = config::get();
    let server = SERVER.get().copied();
    serde_json::json!({
        "formula": "DB_MAX_PROCESSES × (DB_POOL_MAX + 2 [+ DB_READ_POOL_MAX on the primary]) ≤ DB_CLUSTER_CONNECTION_BUDGET ≤ max_connections − superuser_reserved − reserved − DB_CONNECTION_HEADROOM",
        "processWeight": c.process_weight(),
        "maxProcesses": c.max_processes,
        "fleetConnections": c.fleet_connections(),
        "clusterBudget": c.connection_budget,
        "headroom": c.connection_headroom,
        "readPoolMax": c.read_pool_max,
        "readOnPrimary": c.read_on_primary,
        "serverCheck": if c.server_check_strict { "strict" } else { "warn" },
        "server": server.map(|s| serde_json::json!({
            "maxConnections": s.max_connections,
            "superuserReserved": s.superuser_reserved,
            "reserved": s.reserved,
            "allowance": config::server_allowance(s.max_connections, s.superuser_reserved, s.reserved, c.connection_headroom),
        })),
    })
}

/// Samples pool occupancy every 250 ms for the saturation metrics.
pub fn start_sampler(db: ScopedPool) {
    let c = config::get();
    let (primary, system) = if db.has_separate_authority() {
        let system = system_share(c.pool_max);
        (c.pool_max - system, system)
    } else {
        (c.pool_max, 0)
    };
    tokio::spawn(async move {
        let mut timer = tokio::time::interval(Duration::from_millis(250));
        loop {
            timer.tick().await;
            db.sample_occupancy(primary, system);
        }
    });
}

static HTTP_REPLICAS: AtomicU32 = AtomicU32::new(1);

/// Live HTTP replicas sharing fleet-wide rate limits; at least one.
pub fn http_replicas() -> u32 {
    HTTP_REPLICAS.load(Ordering::Relaxed).max(1)
}

/// Updates the replica count; tests and the registry heartbeat call it.
pub fn set_http_replicas(count: u32) {
    HTTP_REPLICAS.store(count.max(1), Ordering::Relaxed);
}

/// Counts the live HTTP replica leases; a crashed replica counts until its lease expires.
pub async fn count_http_replicas(db: &ScopedPool) -> Result<u32, sqlx::Error> {
    let count = scoped(
        Scope::System,
        sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM resource_leases WHERE tenant='__runtime' AND class='http-replicas' AND expires_at>now()"#
        )
        .fetch_one(db),
    )
    .await?;
    Ok(count.clamp(1, i64::from(u32::MAX)) as u32)
}

static DRAINING: AtomicBool = AtomicBool::new(false);

/// Marks this process as leaving: readiness answers 503 so the load balancer stops routing
/// new requests here while in-flight requests finish.
pub fn start_draining() {
    DRAINING.store(true, Ordering::SeqCst);
}

/// Whether this process has started its graceful shutdown.
pub fn draining() -> bool {
    DRAINING.load(Ordering::SeqCst)
}

/// Shutdown timing from the environment: the delay that keeps serving after readiness turns
/// 503 (load balancer deregistration) and the bound on waiting for in-flight requests.
pub fn shutdown_timing() -> (Duration, Duration) {
    let delay = config::number("SHUTDOWN_DRAIN_DELAY_MS", 5000, 0, 120_000);
    let timeout = config::number("SHUTDOWN_TIMEOUT_SECS", 25, 1, 3600);
    (
        Duration::from_millis(delay.into()),
        Duration::from_secs(timeout.into()),
    )
}
