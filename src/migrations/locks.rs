//! How the setup job takes its locks beside a release that is selling. A statement that needs a busy table stands in the
//! queue of that table, and every request that comes later stands behind it. So the job waits a moment, gives its place
//! up, lets the queue drain and tries the same migration, step, fence or grant again after a growing pause. Only a lock
//! timeout and a deadlock are tried again. When the time an operator grants ([`LIMIT`]) is used up, the job stops with
//! one message; what it finished before stays recorded and the next run goes on from there.
//! A second connection looks at the job while it waits: it names the table and the session in front, ends a wait that
//! adds up, and gives way at once when the job and a request wait for each other. It reads no query text.
use crate::store::migrations::{self as store, Holder, Obstacle};
use sqlx::postgres::{PgConnection, PgPool, PgPoolOptions};
use sqlx::{ConnectOptions, Connection};
use std::fmt::{self, Display};
use std::time::Duration;
use tokio::time::{Instant, MissedTickBehavior, interval_at, sleep, timeout};

/// Seconds a setup may lose to locks altogether: attempts that got none and the pauses between them.
const LIMIT: &str = "BOOTSTRAP_LOCK_SECONDS";
const LIMIT_DEFAULT: u64 = 900;
/// Longest wait for one lock while requests queue behind the job. PostgreSQL asks a routine vacuum to give way after
/// `deadlock_timeout` (1 s), so a shorter wait would never get past one.
const ONE_WAIT: Duration = Duration::from_millis(1500);
/// Longest time one transaction waits altogether, because the locks it already has keep others waiting as well. A
/// purchase gives up after three seconds in front of a lock, so the job is out of its way before.
const ALL_WAITS: Duration = Duration::from_secs(2);
/// Several times the wait before it: the requests of the queue wait for each other too and need a while to finish. A job
/// with no more time than this left stops.
const FIRST_PAUSE: Duration = Duration::from_secs(5);
const LONGEST_PAUSE: Duration = Duration::from_secs(30);
/// How often a wait that keeps nobody waiting is reported.
const REPORT: Duration = Duration::from_secs(30);

pub(crate) type Failure = Box<dyn std::error::Error>;

/// Why the setup ended, in one sentence for the operator.
#[derive(Debug)]
pub(crate) struct Stopped(String);

impl Stopped {
    pub(crate) fn new(reason: impl Into<String>) -> Self {
        Self(reason.into())
    }
    /// The step that failed and what the database said.
    pub(crate) fn at(what: &str, error: &dyn Display) -> Self {
        Self(format!("{what}: {error}"))
    }
}

impl Display for Stopped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Stopped {}

/// Who waits while the job waits.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Standing {
    /// Requests queue behind the job: short waits, then it gives its place up.
    InTheWay,
    /// Nobody does (an index built concurrently, the lock among setups): it may wait as long as the operator grants.
    Aside,
}

impl Standing {
    fn look(self) -> Duration {
        match self {
            Self::InTheWay => Duration::from_millis(100),
            Self::Aside => Duration::from_secs(1),
        }
    }
    /// The longest single wait and the longest sum of waits of one transaction. Never zero, which means no limit.
    fn limits(self, left: Duration) -> (Duration, Duration) {
        let left = left.max(Duration::from_millis(100));
        match self {
            Self::InTheWay => (ONE_WAIT.min(left), ALL_WAITS.min(left)),
            Self::Aside => (left, left),
        }
    }
}

/// The one connection that does the setup and keeps its lock, the connection that watches it, and the time it has left.
pub(crate) struct Job {
    pool: PgPool,
    session: i32,
    watcher: Option<PgConnection>,
    granted: Duration,
    left: Duration,
    given_up: u32,
}

impl Job {
    pub(crate) async fn open(database_url: &str) -> Result<Self, Stopped> {
        let granted = granted(std::env::var(LIMIT).ok().as_deref())?;
        // The connection carries the setup lock and the trusted context, so it is never recycled.
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .max_lifetime(None)
            .idle_timeout(None)
            .connect(database_url)
            .await
            .map_err(|e| Stopped::at("PostgreSQL setup connection", &e))?;
        // The session of a job that was killed ends soon instead of finishing its statement. A server that cannot check
        // its connections refuses the setting; then the next job waits for the statement.
        let _ = store::notice_a_lost_client(&pool).await;
        let session = store::limit_waits(&pool, ONE_WAIT)
            .await
            .map_err(|e| Stopped::at("PostgreSQL setup connection", &e))?;
        let mut job = Self {
            pool,
            session,
            watcher: None,
            granted,
            left: granted,
            given_up: 0,
        };
        job.keep_watch().await;
        if job.watcher.is_none() {
            println!("The setup has no second connection and cannot name the session it waits for");
        }
        Ok(job)
    }

    /// Opens the second connection, and opens it again when the database ended it.
    async fn keep_watch(&mut self) {
        if let Some(watcher) = &mut self.watcher
            && matches!(timeout(ONE_WAIT, watcher.ping()).await, Ok(Ok(())))
        {
            return;
        }
        self.watcher = timeout(ONE_WAIT, self.pool.connect_options().connect())
            .await
            .ok()
            .and_then(Result::ok);
    }

    pub(crate) fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Ends the watch and hands the connection over; it still holds the setup lock.
    pub(crate) async fn finish(self) -> PgPool {
        if let Some(watcher) = self.watcher {
            let _ = watcher.close().await;
        }
        if self.given_up > 0 {
            println!(
                "The setup gave way to the running release {} times and lost {} s to that",
                self.given_up,
                (self.granted - self.left).as_secs()
            );
        }
        self.pool
    }

    /// Does `work` as often as it takes to get its locks. It has to be one transaction, or safe to do again.
    pub(crate) async fn run<T>(
        &mut self,
        what: &str,
        standing: Standing,
        mut work: impl AsyncFnMut(&PgPool) -> Result<T, Failure>,
    ) -> Result<T, Stopped> {
        let mut tried = 0;
        loop {
            let (one, all) = standing.limits(self.left);
            let session = store::limit_waits(&self.pool, one)
                .await
                .map_err(|e| Stopped::at(what, &e))?;
            if session != self.session {
                return Err(Stopped(format!(
                    "{what}: the database ended the session that held the setup lock; start the setup again"
                )));
            }
            self.keep_watch().await;
            let mut watch = Watch::new(what, standing, all);
            let result = watch
                .over(&mut self.watcher, session, work(&self.pool))
                .await;
            let error = match result {
                Ok(done) => return Ok(done),
                Err(error) if watch.lost_a_lock(&error) => error,
                Err(error) => return Err(Stopped::at(what, &error)),
            };
            self.given_up += 1;
            // A step that commits in batches loses only its last one.
            if watch.progressed {
                tried = 0;
            }
            self.left = self.left.saturating_sub(watch.since.elapsed());
            let seen = watch
                .seen
                .map_or_else(|| format!("a lock ({error})"), |s| s.to_string());
            let Some(pause) = pause(tried, self.left) else {
                return Err(Stopped(format!(
                    "{what} got no lock within the {} s of {LIMIT}. It last waited for {seen}. \
                     Everything finished before it is recorded; the setup goes on from here when it is started again",
                    self.granted.as_secs()
                )));
            };
            println!(
                "{what} gave its place up while it waited for {seen}. Next attempt in {} s, {} s left",
                pause.as_secs(),
                (self.left - pause).as_secs()
            );
            sleep(pause).await;
            self.left -= pause;
            tried += 1;
        }
    }
}

/// The time an operator grants, from the variable.
fn granted(value: Option<&str>) -> Result<Duration, Stopped> {
    let seconds = match value.map(str::trim) {
        None | Some("") => LIMIT_DEFAULT,
        Some(text) => text
            .parse()
            .ok()
            .filter(|s| (1..=86_400).contains(s))
            .ok_or_else(|| Stopped(format!("{LIMIT} must be a number of seconds, 1 to 86400")))?,
    };
    Ok(Duration::from_secs(seconds))
}

/// The pause before the next attempt. The last one is shorter, so that the time an operator grants is used; `None` when
/// too little of it is left.
fn pause(tried: u32, left: Duration) -> Option<Duration> {
    let grown = FIRST_PAUSE
        .saturating_mul(1 << tried.min(10))
        .min(LONGEST_PAUSE);
    (left > FIRST_PAUSE).then(|| grown.min(left - ALL_WAITS))
}

/// What the job last waited for, and who was in front of it.
struct Seen {
    obstacle: Obstacle,
    holders: Vec<Holder>,
}

impl Display for Seen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Obstacle { kind, mode, table } = &self.obstacle;
        match (kind.as_str(), table) {
            ("relation", Some(table)) => write!(f, "table {table} ({mode})")?,
            ("advisory", _) => f.write_str("another setup to end")?,
            ("virtualxid", Some(table)) => {
                write!(f, "transactions older than its index on {table}")?;
            }
            ("virtualxid", None) => f.write_str("transactions older than its statement")?,
            ("transactionid" | "tuple", Some(table)) => write!(f, "a row of {table}")?,
            ("transactionid" | "tuple", None) => {
                f.write_str("a row another transaction is writing")?;
            }
            (kind, _) => write!(f, "a lock on {kind}")?,
        }
        for (place, holder) in self.holders.iter().take(3).enumerate() {
            f.write_str(if place == 0 { ", behind " } else { ", " })?;
            if holder.session == 0 {
                f.write_str("a prepared transaction")?;
                continue;
            }
            write!(f, "process {}", holder.session)?;
            match (&holder.state, holder.age) {
                (Some(state), Some(age)) => {
                    write!(f, " ({state}, transaction open for {age:.0} s)")?;
                }
                (Some(state), None) => write!(f, " ({state})")?,
                (None, _) => f.write_str(" (this login may not see its state)")?,
            }
            if holder.waits_for_us {
                f.write_str(", which waits for this setup in turn")?;
            }
        }
        match self.holders.len() {
            0..=3 => Ok(()),
            more => write!(f, " and {} more", more - 3),
        }
    }
}

/// One attempt as the second connection sees it.
struct Watch<'a> {
    what: &'a str,
    standing: Standing,
    /// Longest sum of waits of one transaction.
    all: Duration,
    /// Since when the current transaction of the attempt runs.
    since: Instant,
    transaction: Option<String>,
    progressed: bool,
    waited: Duration,
    looked: Instant,
    reported: Duration,
    stopped: bool,
    seen: Option<Seen>,
}

impl<'a> Watch<'a> {
    fn new(what: &'a str, standing: Standing, all: Duration) -> Self {
        let now = Instant::now();
        Self {
            what,
            standing,
            all,
            since: now,
            transaction: None,
            progressed: false,
            waited: Duration::ZERO,
            looked: now,
            reported: Duration::ZERO,
            stopped: false,
            seen: None,
        }
    }

    async fn over<T>(
        &mut self,
        watcher: &mut Option<PgConnection>,
        session: i32,
        work: impl Future<Output = Result<T, Failure>>,
    ) -> Result<T, Failure> {
        let mut work = std::pin::pin!(work);
        let every = self.standing.look();
        let mut looks = interval_at(self.since + every, every);
        looks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                result = &mut work => return result,
                _ = looks.tick(), if watcher.is_some() => {
                    // A look never outlasts the work it watches; a watcher that does not answer is given up.
                    if let Some(conn) = watcher
                        && !matches!(timeout(ONE_WAIT, self.look(conn, session)).await, Ok(Ok(())))
                    {
                        *watcher = None;
                    }
                }
            }
        }
    }

    async fn look(&mut self, conn: &mut PgConnection, session: i32) -> Result<(), sqlx::Error> {
        let now = Instant::now();
        let passed = now - std::mem::replace(&mut self.looked, now);
        let Some(moment) = store::moment(&mut *conn, session).await? else {
            return Ok(());
        };
        if moment.transaction != self.transaction {
            if self.transaction.is_some() && moment.transaction.is_some() {
                self.progressed = true;
                self.since = now;
                self.waited = Duration::ZERO;
            }
            self.transaction = moment.transaction;
        }
        if !moment.waits {
            return Ok(());
        }
        self.waited += passed;
        let Some(obstacle) = store::obstacle(&mut *conn, session).await? else {
            return Ok(());
        };
        let holders = store::holders(&mut *conn, session).await?;
        let circle = holders.iter().any(|h| h.waits_for_us);
        // The holder may have let go between the two questions; the one seen before says more than nobody.
        if self.seen.is_none() || !holders.is_empty() {
            self.seen = Some(Seen { obstacle, holders });
        }
        if circle || self.waited >= self.all {
            // The request that closed a circle would be the one PostgreSQL ends, so the job steps back first.
            self.stopped = true;
            store::stop_statement(&mut *conn, session).await?;
        } else if self.standing == Standing::Aside
            && self.waited
                >= self.reported
                    + if self.reported.is_zero() {
                        ONE_WAIT
                    } else {
                        REPORT
                    }
        {
            self.reported = self.waited;
            if let Some(seen) = &self.seen {
                println!("{} waits for {seen}", self.what);
            }
        }
        Ok(())
    }

    /// Whether an attempt failed only because it got no lock: a lock timeout, a deadlock, or this watch ended its wait.
    fn lost_a_lock(&self, error: &Failure) -> bool {
        let code = error
            .downcast_ref::<sqlx::Error>()
            .and_then(sqlx::Error::as_database_error)
            .and_then(|e| e.code().map(|c| c.into_owned()));
        match code.as_deref() {
            Some("55P03" | "40P01") => true,
            Some("57014") => self.stopped,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(kind: &str, table: Option<&str>, holders: Vec<Holder>) -> String {
        Seen {
            obstacle: Obstacle {
                kind: kind.into(),
                mode: "AccessExclusiveLock".into(),
                table: table.map(Into::into),
            },
            holders,
        }
        .to_string()
    }

    #[test]
    fn pauses_grow_to_half_a_minute() {
        let plenty = Duration::from_secs(900);
        let seconds: Vec<_> = (0..5)
            .map(|tried| pause(tried, plenty).unwrap().as_secs())
            .collect();
        assert_eq!(seconds, [5, 10, 20, 30, 30]);
        assert_eq!(pause(u32::MAX, plenty), Some(LONGEST_PAUSE));
    }

    #[test]
    fn the_last_pause_leaves_time_for_one_more_attempt() {
        assert_eq!(
            pause(3, Duration::from_secs(12)),
            Some(Duration::from_secs(10))
        );
        assert_eq!(pause(0, FIRST_PAUSE), None);
    }

    #[test]
    fn a_wait_is_never_unlimited() {
        for standing in [Standing::InTheWay, Standing::Aside] {
            let (one, all) = standing.limits(Duration::ZERO);
            assert!(!one.is_zero() && !all.is_zero());
        }
        assert_eq!(
            Standing::InTheWay.limits(Duration::from_secs(900)),
            (ONE_WAIT, ALL_WAITS)
        );
    }

    #[test]
    fn the_time_an_operator_grants_is_read_or_refused() {
        assert_eq!(granted(None).unwrap().as_secs(), LIMIT_DEFAULT);
        assert_eq!(granted(Some(" 20 ")).unwrap().as_secs(), 20);
        for wrong in ["0", "-1", "ten", "86401"] {
            assert!(granted(Some(wrong)).unwrap_err().0.contains(LIMIT));
        }
    }

    #[test]
    fn a_wait_names_the_table_and_the_sessions_in_front() {
        let idle = Holder {
            session: 71,
            state: Some("idle in transaction".into()),
            age: Some(41.6),
            waits_for_us: true,
        };
        let hidden = Holder {
            session: 72,
            state: None,
            age: None,
            waits_for_us: false,
        };
        assert_eq!(
            seen("relation", Some("orders"), vec![idle, hidden]),
            "table orders (AccessExclusiveLock), behind process 71 (idle in transaction, transaction open for 42 s), \
             which waits for this setup in turn, process 72 (this login may not see its state)"
        );
        assert_eq!(
            seen("virtualxid", Some("orders"), vec![]),
            "transactions older than its index on orders"
        );
    }
}
