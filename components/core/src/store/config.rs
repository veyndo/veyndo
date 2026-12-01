//! Database deployment values read once per process; an invalid value stops the start.
use std::{env, sync::OnceLock};

pub struct Config {
    pub strict: bool,
    pub transaction_pooling: bool,
    pub listener_url: String,
    pub pool_max: u32,
    pub pool_min: u32,
    pub wait_ms: u32,
    pub connection_budget: u32,
    /// The optional read replica of explicitly marked reads.
    pub read: Option<ReadReplica>,
    /// Processes (HTTP replicas at their autoscaling maximum plus workers) sharing the budget.
    pub max_processes: u32,
    /// Connections kept free on the server for operators, migrations, setup and other services.
    pub connection_headroom: u32,
    /// Read-pool connections per process; 0 without a read pool.
    pub read_pool_max: u32,
    /// The read pool connects to the primary server and therefore counts against its budget.
    pub read_on_primary: bool,
    /// `strict` refuses to start when the fleet budget exceeds the server; `warn` only logs.
    pub server_check_strict: bool,
}

/// `DATABASE_READ_URL` and its bounds; absent when no replica is configured.
pub struct ReadReplica {
    pub url: String,
    pub pool_max: u32,
    pub max_lag_ms: u32,
}

impl Config {
    /// Connections one process reserves on the primary: its pool (tenant + system share),
    /// two LISTEN connections and a read pool that targets the primary.
    pub fn process_weight(&self) -> u32 {
        self.pool_max
            + 2
            + if self.read_on_primary {
                self.read_pool_max
            } else {
                0
            }
    }
    /// Connections the whole fleet may open on the primary at its maximum size.
    pub fn fleet_connections(&self) -> u32 {
        self.process_weight().saturating_mul(self.max_processes)
    }
}

/// The documented budget formula, checked against the server's real limits at startup:
/// `DB_MAX_PROCESSES × (DB_POOL_MAX + 2 [+ DB_READ_POOL_MAX on the primary]) ≤ DB_CLUSTER_CONNECTION_BUDGET
/// ≤ max_connections − superuser_reserved_connections − reserved_connections − DB_CONNECTION_HEADROOM`.
pub fn server_allowance(
    max_connections: u32,
    superuser_reserved: u32,
    reserved: u32,
    headroom: u32,
) -> u32 {
    max_connections
        .saturating_sub(superuser_reserved)
        .saturating_sub(reserved)
        .saturating_sub(headroom)
}

pub fn get() -> &'static Config {
    static CONFIG: OnceLock<Config> = OnceLock::new();
    CONFIG.get_or_init(|| {
        let pool_max = number("DB_POOL_MAX", 20, 1, 256);
        let pool_min = number("DB_POOL_MIN", 0, 0, pool_max);
        let connection_budget = number("DB_CLUSTER_CONNECTION_BUDGET", 80, 4, 100000);
        let processes = number("DB_MAX_PROCESSES", 1, 1, 1024);
        let read_pool_max = if env::var("DATABASE_READ_URL").is_ok_and(|s| !s.is_empty()) {
            number("DB_READ_POOL_MAX", 8, 1, 256)
        } else {
            0
        };
        // The read pool normally targets a replica server with its own budget
        // (DB_READ_CONNECTION_BUDGET); only an explicit primary-backed read pool counts here.
        let read_on_primary = read_pool_max > 0 && flag("DB_READ_ON_PRIMARY", false);
        let weight = pool_max + 2 + if read_on_primary { read_pool_max } else { 0 };
        assert!(
            weight.saturating_mul(processes) <= connection_budget,
            "Pool + listeners (+ read pool on the primary) × DB_MAX_PROCESSES exceeds DB_CLUSTER_CONNECTION_BUDGET"
        );
        let check = env::var("DB_CONNECTION_CHECK").unwrap_or("warn".into());
        assert!(
            ["warn", "strict"].contains(&check.as_str()),
            "Invalid DB_CONNECTION_CHECK"
        );
        let pooler_mode = env::var("DB_POOLER_MODE").unwrap_or("session".into());
        assert!(
            ["session", "transaction"].contains(&pooler_mode.as_str()),
            "Invalid DB_POOLER_MODE"
        );
        let transaction_pooling = pooler_mode == "transaction";
        let listener_url = if transaction_pooling {
            env::var("DATABASE_LISTENER_URL")
                .ok()
                .filter(|s| !s.is_empty())
                .expect(
                    "Transaction pooling requires a direct/session DATABASE_LISTENER_URL for LISTEN",
                )
        } else {
            env::var("DATABASE_LISTENER_URL")
                .ok()
                .filter(|s| !s.is_empty())
                .ok_or(env::VarError::NotPresent)
                .or_else(|_| env::var("DATABASE_RUNTIME_URL"))
                .or_else(|_| env::var("DATABASE_URL"))
                .unwrap_or_default()
        };
        let read = env::var("DATABASE_READ_URL")
            .ok()
            .filter(|s| !s.is_empty())
            .map(|url| {
                let pool_max = number("DB_READ_POOL_MAX", 8, 1, 256);
                let budget = number("DB_READ_CONNECTION_BUDGET", 40, 4, 100000);
                // The replica is its own server: its pools count against its own budget.
                assert!(
                    pool_max.saturating_mul(processes) <= budget,
                    "Read pool exceeds the replica connection budget"
                );
                ReadReplica {
                    url,
                    pool_max,
                    // Below the 60 s scope-key refresh, so a replica never lags a rotation by more.
                    max_lag_ms: number("DB_READ_MAX_LAG_MS", 5000, 100, 30000),
                }
            });
        Config {
            read,
            strict: flag("DB_RLS_REQUIRED", false),
            transaction_pooling,
            listener_url,
            pool_max,
            pool_min,
            wait_ms: number("DB_POOL_WAIT_MS", 5000, 100, 60000),
            connection_budget,
            max_processes: processes,
            connection_headroom: number("DB_CONNECTION_HEADROOM", 10, 0, 10000),
            read_pool_max,
            read_on_primary,
            server_check_strict: check == "strict",
        }
    })
}

pub fn number(key: &str, default: u32, min: u32, max: u32) -> u32 {
    let n = env::var(key)
        .map(|v| v.parse().unwrap_or_else(|_| panic!("Invalid {key}")))
        .unwrap_or(default);
    assert!(
        (min..=max).contains(&n),
        "Invalid {key}: expected {min}..{max}"
    );
    n
}

pub fn flag(key: &str, default: bool) -> bool {
    match env::var(key).as_deref() {
        Ok("true") => true,
        Ok("false") => false,
        Err(_) => default,
        _ => panic!("Invalid boolean {key}"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn server_allowance_subtracts_every_reservation() {
        assert_eq!(super::server_allowance(100, 3, 0, 10), 87);
        assert_eq!(super::server_allowance(25, 3, 2, 30), 0);
    }
}
