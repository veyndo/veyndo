//! Process-global SQL pool wait and saturation counters: acquire waits, timeouts, waiters and sampled occupancy per named pool; never SQL, tenants or parameters.
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

/// Upper bounds of the acquire-wait buckets in milliseconds; one extra bucket counts everything slower.
pub const WAIT_BUCKETS_MS: [u64; 10] = [1, 2, 5, 10, 25, 50, 100, 250, 1_000, 5_000];
/// The pools one process can own. `read` is reserved for a read-replica pool.
pub const POOLS: [&str; 3] = ["primary", "system", "read"];

/// Lock-free counters of one pool.
#[derive(Default)]
pub struct PoolCounter {
    acquired: AtomicU64,
    timeouts: AtomicU64,
    failures: AtomicU64,
    waiting: AtomicU64,
    max_waiting: AtomicU64,
    buckets: [AtomicU64; WAIT_BUCKETS_MS.len() + 1],
    wait_sum_us: AtomicU64,
    wait_max_us: AtomicU64,
    samples: AtomicU64,
    saturated_samples: AtomicU64,
    in_use: AtomicU64,
    max_in_use: AtomicU64,
    size: AtomicU64,
    max_size: AtomicU64,
}

static COUNTERS: [PoolCounter; POOLS.len()] = [const { PoolCounter::new() }; POOLS.len()];

impl PoolCounter {
    const fn new() -> Self {
        Self {
            acquired: AtomicU64::new(0),
            timeouts: AtomicU64::new(0),
            failures: AtomicU64::new(0),
            waiting: AtomicU64::new(0),
            max_waiting: AtomicU64::new(0),
            buckets: [const { AtomicU64::new(0) }; WAIT_BUCKETS_MS.len() + 1],
            wait_sum_us: AtomicU64::new(0),
            wait_max_us: AtomicU64::new(0),
            samples: AtomicU64::new(0),
            saturated_samples: AtomicU64::new(0),
            in_use: AtomicU64::new(0),
            max_in_use: AtomicU64::new(0),
            size: AtomicU64::new(0),
            max_size: AtomicU64::new(0),
        }
    }
}

fn counter(pool: &str) -> &'static PoolCounter {
    let index = POOLS.iter().position(|p| *p == pool).unwrap_or(0);
    &COUNTERS[index]
}

/// Marks one caller waiting for a connection of `pool`; dropping it records the outcome.
pub struct Wait {
    pool: &'static PoolCounter,
    start: std::time::Instant,
    done: bool,
}

/// Starts timing one acquisition. The time includes the BEGIN round trip of a scoped transaction.
pub fn wait(pool: &str) -> Wait {
    let pool = counter(pool);
    let waiting = pool.waiting.fetch_add(1, Relaxed) + 1;
    pool.max_waiting.fetch_max(waiting, Relaxed);
    Wait {
        pool,
        start: std::time::Instant::now(),
        done: false,
    }
}

impl Wait {
    /// Records the acquisition; a pool timeout is counted separately from other failures.
    pub fn finish<T>(mut self, result: &Result<T, sqlx::Error>) {
        self.done = true;
        let pool = self.pool;
        pool.waiting.fetch_sub(1, Relaxed);
        match result {
            Ok(_) => {
                record_wait(pool, self.start.elapsed());
                pool.acquired.fetch_add(1, Relaxed);
            }
            Err(sqlx::Error::PoolTimedOut) => {
                pool.timeouts.fetch_add(1, Relaxed);
            }
            Err(_) => {
                pool.failures.fetch_add(1, Relaxed);
            }
        }
    }
}

impl Drop for Wait {
    fn drop(&mut self) {
        // A cancelled request stops waiting without an outcome.
        if !self.done {
            self.pool.waiting.fetch_sub(1, Relaxed);
        }
    }
}

fn record_wait(pool: &PoolCounter, elapsed: Duration) {
    let us = u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX);
    let bucket = WAIT_BUCKETS_MS
        .iter()
        .position(|bound| us <= bound * 1000)
        .unwrap_or(WAIT_BUCKETS_MS.len());
    pool.buckets[bucket].fetch_add(1, Relaxed);
    pool.wait_sum_us.fetch_add(us, Relaxed);
    pool.wait_max_us.fetch_max(us, Relaxed);
}

/// Records one occupancy sample: open connections, idle connections and the configured maximum.
pub fn sample(pool: &str, size: u32, idle: usize, max: u32) {
    let pool = counter(pool);
    let in_use = u64::from(size).saturating_sub(idle as u64);
    pool.samples.fetch_add(1, Relaxed);
    if max > 0 && in_use >= u64::from(max) {
        pool.saturated_samples.fetch_add(1, Relaxed);
    }
    pool.in_use.store(in_use, Relaxed);
    pool.max_in_use.fetch_max(in_use, Relaxed);
    pool.size.store(u64::from(size), Relaxed);
    pool.max_size.store(u64::from(max), Relaxed);
}

/// One pool's counters since process start.
#[derive(Clone, Debug, PartialEq)]
pub struct PoolSnapshot {
    pub pool: &'static str,
    pub max_connections: u64,
    pub open: u64,
    pub in_use: u64,
    pub max_in_use: u64,
    pub waiting: u64,
    pub max_waiting: u64,
    pub acquired: u64,
    pub timeouts: u64,
    pub failures: u64,
    pub wait_sum_us: u64,
    pub wait_max_us: u64,
    pub wait_buckets: Vec<u64>,
    pub samples: u64,
    pub saturated_samples: u64,
}

/// Pools that were sampled or used; an unused read pool is omitted.
pub fn snapshot() -> Vec<PoolSnapshot> {
    POOLS
        .iter()
        .zip(COUNTERS.iter())
        .filter(|(_, c)| c.samples.load(Relaxed) > 0 || c.acquired.load(Relaxed) > 0)
        .map(|(name, c)| PoolSnapshot {
            pool: name,
            max_connections: c.max_size.load(Relaxed),
            open: c.size.load(Relaxed),
            in_use: c.in_use.load(Relaxed),
            max_in_use: c.max_in_use.load(Relaxed),
            waiting: c.waiting.load(Relaxed),
            max_waiting: c.max_waiting.load(Relaxed),
            acquired: c.acquired.load(Relaxed),
            timeouts: c.timeouts.load(Relaxed),
            failures: c.failures.load(Relaxed),
            wait_sum_us: c.wait_sum_us.load(Relaxed),
            wait_max_us: c.wait_max_us.load(Relaxed),
            wait_buckets: c.buckets.iter().map(|b| b.load(Relaxed)).collect(),
            samples: c.samples.load(Relaxed),
            saturated_samples: c.saturated_samples.load(Relaxed),
        })
        .collect()
}

impl PoolSnapshot {
    /// The camelCase JSON document of the operator metrics endpoint.
    pub fn json(&self) -> Value {
        json!({"pool":self.pool,"maxConnections":self.max_connections,"open":self.open,
            "inUse":self.in_use,"maxInUse":self.max_in_use,"waiting":self.waiting,
            "maxWaiting":self.max_waiting,"acquired":self.acquired,"timeouts":self.timeouts,
            "failures":self.failures,"waitSumUs":self.wait_sum_us,"waitMaxUs":self.wait_max_us,
            "waitBuckets":self.wait_buckets,"waitBucketUpperMs":WAIT_BUCKETS_MS,
            "samples":self.samples,"saturatedSamples":self.saturated_samples})
    }
}

/// Prometheus text exposition of the pool counters.
pub fn prometheus(pools: &[PoolSnapshot]) -> String {
    let mut out = String::new();
    let gauge = |out: &mut String,
                 name: &str,
                 help: &str,
                 kind: &str,
                 read: &dyn Fn(&PoolSnapshot) -> u64| {
        let _ = writeln!(out, "# HELP {name} {help}\n# TYPE {name} {kind}");
        for p in pools {
            let _ = writeln!(out, "{name}{{pool=\"{}\"}} {}", p.pool, read(p));
        }
    };
    gauge(
        &mut out,
        "veyndo_db_pool_max_connections",
        "Configured maximum connections of the pool.",
        "gauge",
        &|p| p.max_connections,
    );
    gauge(
        &mut out,
        "veyndo_db_pool_in_use",
        "Connections in use at the last sample.",
        "gauge",
        &|p| p.in_use,
    );
    gauge(
        &mut out,
        "veyndo_db_pool_waiting",
        "Callers currently waiting for a connection.",
        "gauge",
        &|p| p.waiting,
    );
    gauge(
        &mut out,
        "veyndo_db_pool_timeouts_total",
        "Acquisitions that exceeded DB_POOL_WAIT_MS.",
        "counter",
        &|p| p.timeouts,
    );
    gauge(
        &mut out,
        "veyndo_db_pool_saturated_samples_total",
        "Occupancy samples with every connection in use.",
        "counter",
        &|p| p.saturated_samples,
    );
    gauge(
        &mut out,
        "veyndo_db_pool_samples_total",
        "Occupancy samples taken.",
        "counter",
        &|p| p.samples,
    );
    let name = "veyndo_db_pool_acquire_seconds";
    let _ = writeln!(
        out,
        "# HELP {name} Time to acquire a connection and begin a scoped transaction.\n# TYPE {name} histogram"
    );
    for p in pools {
        let mut cumulative = 0;
        for (index, count) in p.wait_buckets.iter().enumerate() {
            cumulative += count;
            let le = WAIT_BUCKETS_MS
                .get(index)
                .map(|ms| format!("{}", *ms as f64 / 1000.0))
                .unwrap_or_else(|| "+Inf".into());
            let _ = writeln!(
                out,
                "{name}_bucket{{pool=\"{}\",le=\"{le}\"}} {cumulative}",
                p.pool
            );
        }
        let _ = writeln!(
            out,
            "{name}_sum{{pool=\"{}\"}} {}",
            p.pool,
            p.wait_sum_us as f64 / 1e6
        );
        let _ = writeln!(out, "{name}_count{{pool=\"{}\"}} {}", p.pool, p.acquired);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn waits_timeouts_and_saturation_are_counted_per_pool() {
        let before = counter("read").timeouts.load(Relaxed);
        let w = wait("read");
        assert!(counter("read").waiting.load(Relaxed) >= 1);
        w.finish::<()>(&Err(sqlx::Error::PoolTimedOut));
        assert_eq!(counter("read").timeouts.load(Relaxed), before + 1);
        let ok = wait("read");
        ok.finish(&Ok(()));
        drop(wait("read"));
        sample("read", 4, 0, 4);
        sample("read", 4, 2, 4);
        let snap = snapshot().into_iter().find(|p| p.pool == "read").unwrap();
        assert!(snap.saturated_samples >= 1 && snap.samples >= 2);
        assert_eq!(snap.in_use, 2);
        assert!(snap.max_in_use >= 4);
        let text = prometheus(&[snap]);
        assert!(text.contains("veyndo_db_pool_acquire_seconds_bucket{pool=\"read\",le=\"+Inf\"}"));
        assert!(text.contains("veyndo_db_pool_timeouts_total{pool=\"read\"}"));
    }
}
