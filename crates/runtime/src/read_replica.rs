//! Optional read replica for explicitly marked reads: bounded lag, automatic primary fallback, the same signed scope, process metrics.
//!
//! Only call sites that ask for [`crate::scoped_pool::ScopedPool::replica_reads`] or
//! `begin_replica_read` reach this pool. Every other transaction, and therefore every write and
//! every read that must observe the caller's own write, stays on the primary.
use crate::tenant_scope::Scope;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How often the monitor compares the primary's WAL position with the replica's replay position.
pub const SAMPLE_INTERVAL: Duration = Duration::from_millis(500);
/// A lag measurement older than this no longer admits replica reads.
const MEASUREMENT_TTL: Duration = Duration::from_secs(3);
/// Primary positions kept while the replica has not replayed them (one minute at 500 ms).
const SAMPLE_CAP: usize = 120;
const UNKNOWN: u64 = u64::MAX;

/// Why a marked read went to the primary instead of the replica.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fallback {
    /// The measured lag is above the configured bound.
    Lag,
    /// No fresh lag measurement: the replica or the primary probe is unreachable.
    Unmeasured,
    /// The scope is not a tenant scope (system or denied work always stays on the primary).
    Scope,
    /// Opening the replica transaction failed or its signed scope was not accepted.
    Error,
    /// The replica login is not the tenant login; the replica stays disabled for this process.
    Disabled,
}
impl Fallback {
    const ALL: [Fallback; 5] = [
        Fallback::Lag,
        Fallback::Unmeasured,
        Fallback::Scope,
        Fallback::Error,
        Fallback::Disabled,
    ];
    fn index(self) -> usize {
        self as usize
    }
    pub fn label(self) -> &'static str {
        match self {
            Fallback::Lag => "lag",
            Fallback::Unmeasured => "unmeasured",
            Fallback::Scope => "scope",
            Fallback::Error => "error",
            Fallback::Disabled => "disabled",
        }
    }
}

/// The replica pool with its lag state and routing counters.
#[derive(Debug)]
pub struct Replica {
    pub(crate) pool: sqlx::PgPool,
    max_lag: Duration,
    max_connections: u32,
    lag_ms: AtomicU64,
    measured_at_ms: AtomicU64,
    in_recovery: AtomicBool,
    disabled: AtomicBool,
    replica_reads: AtomicU64,
    fallbacks: [AtomicU64; 5],
    monitor_errors: AtomicU64,
}

/// A point-in-time view of the replica for the operator metrics endpoint.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub configured: bool,
    pub admitting: bool,
    pub disabled: bool,
    pub in_recovery: bool,
    /// Age of the oldest primary WAL position the replica has not replayed; null when unmeasured.
    pub lag_ms: Option<u64>,
    pub max_lag_ms: u64,
    /// Milliseconds since the last successful lag measurement; null before the first one.
    pub measurement_age_ms: Option<u64>,
    pub replica_reads: u64,
    pub fallbacks: std::collections::BTreeMap<&'static str, u64>,
    pub monitor_errors: u64,
    pub pool: PoolUsage,
}

/// Connections of one pool in this process.
#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct PoolUsage {
    pub size: u32,
    pub idle: usize,
    pub max: u32,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// `X/Y` hexadecimal PostgreSQL WAL position as one comparable number.
pub fn parse_lsn(text: &str) -> Option<u64> {
    let (high, low) = text.split_once('/')?;
    Some((u64::from_str_radix(high, 16).ok()? << 32) | u64::from_str_radix(low, 16).ok()?)
}

/// Lag from the primary positions sampled so far: the age of the oldest one the replica has not
/// replayed yet, or zero when it has replayed all of them. Replayed samples are dropped.
pub fn lag_from(samples: &mut VecDeque<(u64, Instant)>, replayed: u64, now: Instant) -> Duration {
    while samples.front().is_some_and(|(lsn, _)| *lsn <= replayed) {
        samples.pop_front();
    }
    samples
        .front()
        .map_or(Duration::ZERO, |(_, at)| now.saturating_duration_since(*at))
}

impl Replica {
    pub fn new(pool: sqlx::PgPool, max_lag: Duration, max_connections: u32) -> Self {
        Self {
            pool,
            max_lag,
            max_connections,
            lag_ms: AtomicU64::new(UNKNOWN),
            measured_at_ms: AtomicU64::new(0),
            in_recovery: AtomicBool::new(false),
            disabled: AtomicBool::new(false),
            replica_reads: AtomicU64::new(0),
            fallbacks: Default::default(),
            monitor_errors: AtomicU64::new(0),
        }
    }

    /// Whether a marked read in `scope` may use the replica right now.
    pub fn admit(&self, scope: &Scope) -> Result<(), Fallback> {
        if self.disabled.load(Ordering::Relaxed) {
            return Err(Fallback::Disabled);
        }
        if !matches!(
            scope,
            Scope::Tenant(_) | Scope::Personal { .. } | Scope::Actor { .. }
        ) {
            return Err(Fallback::Scope);
        }
        let measured = self.measured_at_ms.load(Ordering::Acquire);
        let lag = self.lag_ms.load(Ordering::Acquire);
        if measured == 0
            || lag == UNKNOWN
            || now_ms().saturating_sub(measured) > MEASUREMENT_TTL.as_millis() as u64
        {
            return Err(Fallback::Unmeasured);
        }
        if lag > self.max_lag.as_millis() as u64 {
            return Err(Fallback::Lag);
        }
        Ok(())
    }

    pub fn routed(&self) {
        self.replica_reads.fetch_add(1, Ordering::Relaxed);
    }

    pub fn fell_back(&self, reason: Fallback) {
        self.fallbacks[reason.index()].fetch_add(1, Ordering::Relaxed);
    }

    /// Stops routing to a replica whose login cannot carry the tenant's signed scope.
    pub fn disable(&self) {
        self.disabled.store(true, Ordering::Relaxed);
    }

    fn record(&self, lag: Duration, in_recovery: bool) {
        self.lag_ms.store(lag.as_millis() as u64, Ordering::Release);
        self.in_recovery.store(in_recovery, Ordering::Relaxed);
        self.measured_at_ms.store(now_ms(), Ordering::Release);
    }

    fn unmeasured(&self) {
        self.monitor_errors.fetch_add(1, Ordering::Relaxed);
        self.lag_ms.store(UNKNOWN, Ordering::Release);
    }

    pub fn snapshot(&self) -> Snapshot {
        let lag = self.lag_ms.load(Ordering::Acquire);
        let measured = self.measured_at_ms.load(Ordering::Acquire);
        Snapshot {
            configured: true,
            admitting: self.admit(&Scope::Tenant("probe".into())).is_ok(),
            disabled: self.disabled.load(Ordering::Relaxed),
            in_recovery: self.in_recovery.load(Ordering::Relaxed),
            lag_ms: (lag != UNKNOWN).then_some(lag),
            max_lag_ms: self.max_lag.as_millis() as u64,
            measurement_age_ms: (measured != 0).then(|| now_ms().saturating_sub(measured)),
            replica_reads: self.replica_reads.load(Ordering::Relaxed),
            fallbacks: Fallback::ALL
                .iter()
                .map(|f| (f.label(), self.fallbacks[f.index()].load(Ordering::Relaxed)))
                .collect(),
            monitor_errors: self.monitor_errors.load(Ordering::Relaxed),
            pool: PoolUsage {
                size: self.pool.size(),
                idle: self.pool.num_idle(),
                max: self.max_connections,
            },
        }
    }

    /// Samples the primary WAL position and the replica replay position until the process ends.
    /// `tenant_login` is the expected replica login; a different login disables the replica.
    pub fn monitor(self: &Arc<Self>, primary: sqlx::PgPool, tenant_login: Option<String>) {
        let replica = self.clone();
        tokio::spawn(async move {
            let mut samples = VecDeque::with_capacity(SAMPLE_CAP);
            let mut verified = tenant_login.is_none();
            let mut timer = tokio::time::interval(SAMPLE_INTERVAL);
            timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                timer.tick().await;
                if !verified {
                    match crate::store::session_login(&replica.pool).await {
                        Ok(login) if Some(&login) == tenant_login.as_ref() => verified = true,
                        Ok(_) => {
                            eprintln!(
                                "Read replica login is not the tenant login; marked reads stay on the primary"
                            );
                            replica.disable();
                            return;
                        }
                        Err(_) => {
                            replica.unmeasured();
                            continue;
                        }
                    }
                }
                match replica.sample(&primary, &mut samples).await {
                    Ok(()) => {}
                    Err(_) => replica.unmeasured(),
                }
            }
        });
    }

    async fn sample(
        &self,
        primary: &sqlx::PgPool,
        samples: &mut VecDeque<(u64, Instant)>,
    ) -> Result<(), sqlx::Error> {
        let written = crate::store::wal_position(primary).await?;
        let written = parse_lsn(&written).ok_or(sqlx::Error::Protocol("WAL position".into()))?;
        if samples.back().is_none_or(|(lsn, _)| *lsn < written) {
            if samples.len() == SAMPLE_CAP {
                samples.pop_front();
            }
            samples.push_back((written, Instant::now()));
        }
        let (in_recovery, replayed) = crate::store::replay_position(&self.pool).await?;
        // A replica URL that points at a primary (no recovery) has no replay lag.
        let replayed = if in_recovery {
            replayed
                .as_deref()
                .and_then(parse_lsn)
                .ok_or(sqlx::Error::Protocol("Replay position".into()))?
        } else {
            u64::MAX
        };
        let lag = lag_from(samples, replayed, Instant::now());
        self.record(lag, in_recovery);
        Ok(())
    }
}

/// The process's replica and primary pools, for the operator metrics endpoint.
#[derive(Debug)]
pub struct Registry {
    pub replica: Option<Arc<Replica>>,
    pub primary: crate::scoped_pool::ScopedPool,
    pub primary_max: u32,
}
static REGISTRY: OnceLock<Registry> = OnceLock::new();

/// Registers the serving pools once per process; later calls are ignored.
pub fn register(primary: crate::scoped_pool::ScopedPool, primary_max: u32) {
    let replica = primary.replica().cloned();
    let _ = REGISTRY.set(Registry {
        replica,
        primary,
        primary_max,
    });
}

/// Database pool and replica metrics of this process.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseMetrics {
    pub primary: PoolUsage,
    pub replica: Option<Snapshot>,
}

pub fn metrics() -> Option<DatabaseMetrics> {
    let registry = REGISTRY.get()?;
    Some(DatabaseMetrics {
        primary: PoolUsage {
            size: registry.primary.size(),
            idle: registry.primary.num_idle(),
            max: registry.primary_max,
        },
        replica: registry.replica.as_ref().map(|r| r.snapshot()),
    })
}

/// Prometheus text for [`metrics`]; empty before registration.
pub fn prometheus() -> String {
    let Some(m) = metrics() else {
        return String::new();
    };
    let mut text = format!(
        "# HELP veyndo_db_pool_connections Open connections per pool in this process.\n# TYPE veyndo_db_pool_connections gauge\nveyndo_db_pool_connections{{pool=\"primary\",state=\"open\"}} {}\nveyndo_db_pool_connections{{pool=\"primary\",state=\"idle\"}} {}\nveyndo_db_pool_connections{{pool=\"primary\",state=\"max\"}} {}\n",
        m.primary.size, m.primary.idle, m.primary.max
    );
    if let Some(r) = m.replica {
        text.push_str(&format!(
            "veyndo_db_pool_connections{{pool=\"replica\",state=\"open\"}} {}\nveyndo_db_pool_connections{{pool=\"replica\",state=\"idle\"}} {}\nveyndo_db_pool_connections{{pool=\"replica\",state=\"max\"}} {}\n",
            r.pool.size, r.pool.idle, r.pool.max
        ));
        text.push_str("# HELP veyndo_db_replica_lag_milliseconds Age of the oldest primary WAL position the replica has not replayed (-1 unmeasured).\n# TYPE veyndo_db_replica_lag_milliseconds gauge\n");
        text.push_str(&format!(
            "veyndo_db_replica_lag_milliseconds {}\n",
            r.lag_ms.map_or(-1, |v| v as i64)
        ));
        text.push_str(&format!("# HELP veyndo_db_replica_admitting Whether marked reads currently use the replica.\n# TYPE veyndo_db_replica_admitting gauge\nveyndo_db_replica_admitting {}\n", u8::from(r.admitting)));
        text.push_str("# HELP veyndo_db_marked_reads_total Marked read transactions by the pool that served them.\n# TYPE veyndo_db_marked_reads_total counter\n");
        text.push_str(&format!(
            "veyndo_db_marked_reads_total{{pool=\"replica\",reason=\"\"}} {}\n",
            r.replica_reads
        ));
        for (reason, count) in &r.fallbacks {
            text.push_str(&format!(
                "veyndo_db_marked_reads_total{{pool=\"primary\",reason=\"{reason}\"}} {count}\n"
            ));
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wal_positions_compare_numerically() {
        assert_eq!(parse_lsn("0/16B3748"), Some(0x16B3748));
        assert!(parse_lsn("1/0").unwrap() > parse_lsn("0/FFFFFFFF").unwrap());
        assert_eq!(parse_lsn("garbage"), None);
    }

    #[test]
    fn lag_is_the_age_of_the_oldest_unreplayed_position() {
        let start = Instant::now();
        let mut samples = VecDeque::from([
            (10, start),
            (20, start + Duration::from_millis(500)),
            (30, start + Duration::from_millis(1000)),
        ]);
        let now = start + Duration::from_millis(1600);
        assert_eq!(lag_from(&mut samples, 15, now), Duration::from_millis(1100));
        assert_eq!(samples.len(), 2);
        assert_eq!(lag_from(&mut samples, 30, now), Duration::ZERO);
        assert!(samples.is_empty());
    }

    #[tokio::test]
    async fn admission_needs_a_fresh_measurement_below_the_bound_and_a_tenant_scope() {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://replica.invalid/db")
            .unwrap();
        let r = Replica::new(pool, Duration::from_millis(1000), 4);
        let tenant = Scope::Tenant("shop".into());
        assert_eq!(r.admit(&tenant), Err(Fallback::Unmeasured));
        r.record(Duration::from_millis(200), true);
        assert_eq!(r.admit(&tenant), Ok(()));
        assert_eq!(r.admit(&Scope::System), Err(Fallback::Scope));
        assert_eq!(r.admit(&Scope::Denied), Err(Fallback::Scope));
        r.record(Duration::from_millis(1500), true);
        assert_eq!(r.admit(&tenant), Err(Fallback::Lag));
        r.record(Duration::ZERO, true);
        r.unmeasured();
        assert_eq!(r.admit(&tenant), Err(Fallback::Unmeasured));
        r.record(Duration::ZERO, true);
        r.disable();
        assert_eq!(r.admit(&tenant), Err(Fallback::Disabled));
        r.fell_back(Fallback::Lag);
        assert_eq!(r.snapshot().fallbacks["lag"], 1);
    }
}
