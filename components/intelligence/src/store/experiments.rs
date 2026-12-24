//! Controlled experiments in storage: preregistration, transitions, assignment, the readout from the payment ledger, what happened to an experiment beside it, and the work the worker finds. Columns checked at compile time.
use crate::domain::experiment_model::{Design, interval};
use crate::domain::experiment_outcome::Course;
use crate::domain::goal::Measure;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgExecutor, Postgres, Transaction};
use veyndo_core::{Result, bad, conflict, hash};

/// A shop keeps at most this many experiments.
const KEPT: i64 = 100;

/// An experiment as stored.
pub struct ExperimentRow {
    pub id: String,
    pub data: Value,
    pub revision: i64,
    /// `draft`, `running`, `stopped` or `completed`.
    pub state: String,
    pub withdrawn: i32,
    pub final_report: Option<Value>,
    pub goal_id: Option<String>,
    pub course: Value,
    pub started_at: Option<String>,
    pub ends_at: Option<String>,
    /// The end of the settlement period.
    pub settles_at: Option<String>,
    pub settled: bool,
    /// Whether the fixed end has passed.
    pub over: bool,
    /// Whether the watch of its published layout has ended.
    pub watch_over: bool,
}

impl ExperimentRow {
    /// The preregistered design.
    pub fn design(&self) -> Result<Design> {
        serde_json::from_value(self.data.clone()).map_err(|_| bad("Invalid stored experiment"))
    }

    /// What happened beside the readout.
    pub fn course(&self) -> Result<Course> {
        course(&self.course)
    }
}

/// A course that cannot be read is an error: a missing stop would hand out the tested layout again.
fn course(stored: &Value) -> Result<Course> {
    serde_json::from_value(stored.clone()).map_err(|_| bad("Invalid stored experiment course"))
}

/// The registered experiments of a shop, newest first.
pub async fn list(e: impl PgExecutor<'_>, t: &str) -> Result<Vec<ExperimentRow>> {
    Ok(sqlx::query_as!(
        ExperimentRow,
        r#"SELECT id,data,revision,state,withdrawn,final_report,goal_id,course,started_at::text,ends_at::text,
            (ends_at+((data->>'settlementDays')::integer*interval '1 day'))::text AS settles_at,
            coalesce(now()>=ends_at+((data->>'settlementDays')::integer*interval '1 day'),false) AS "settled!",coalesce(ends_at<=now(),false) AS "over!",coalesce(watch_until<=now(),false) AS "watch_over!"
           FROM intelligence_experiments WHERE tenant=$1 ORDER BY created_at DESC,id LIMIT 100"#,
        t
    )
    .fetch_all(e)
    .await?)
}

/// One experiment, locked until the transaction ends.
pub async fn locked(tx: &mut PgConnection, t: &str, id: &str) -> Result<ExperimentRow> {
    sqlx::query_as!(
        ExperimentRow,
        r#"SELECT id,data,revision,state,withdrawn,final_report,goal_id,course,started_at::text,ends_at::text,
            (ends_at+((data->>'settlementDays')::integer*interval '1 day'))::text AS settles_at,
            coalesce(now()>=ends_at+((data->>'settlementDays')::integer*interval '1 day'),false) AS "settled!",coalesce(ends_at<=now(),false) AS "over!",coalesce(watch_until<=now(),false) AS "watch_over!"
           FROM intelligence_experiments WHERE tenant=$1 AND id=$2 FOR UPDATE"#,
        t,
        id
    )
    .fetch_optional(tx)
    .await?
    .ok_or(bad("Experiment not found"))
}

/// One change of an experiment at a time per shop.
pub async fn lock_shop(tx: &mut PgConnection, t: &str) -> Result<()> {
    sqlx::query!("SELECT pg_advisory_xact_lock(hashtextextended($1,24))", t)
        .execute(tx)
        .await?;
    Ok(())
}

/// Registers an immutable design, for a goal or without one, and returns its id.
pub async fn register(
    tx: &mut PgConnection,
    t: &str,
    design: &Design,
    goal: Option<&str>,
    actor: &str,
) -> Result<String> {
    let count = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM intelligence_experiments WHERE tenant=$1"#,
        t
    )
    .fetch_one(&mut *tx)
    .await?;
    if count >= KEPT {
        return Err(bad("Experiment history limit reached"));
    }
    let exists =
        veyndo_marketing::store::behavior_channels::channel_exists(&mut *tx, t, &design.channel)
            .await?;
    if !exists {
        return Err(bad("Channel does not belong to shop"));
    }
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query!(
        "INSERT INTO intelligence_experiments(tenant,id,channel,data,state,actor,goal_id) VALUES($1,$2,$3,$4,'draft',$5,$6)",
        t,
        id,
        design.channel,
        json!(design),
        actor,
        goal
    )
    .execute(&mut *tx)
    .await?;
    Ok(id)
}

/// Whether an experiment runs in the channel.
pub async fn running(e: impl PgExecutor<'_>, t: &str, channel: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM intelligence_experiments WHERE tenant=$1 AND channel=$2 AND state='running') AS "running!""#,
        t,
        channel
    )
    .fetch_one(e)
    .await?)
}

/// Starts a registered experiment and remembers the shop's layout setting at that moment.
pub async fn start(
    tx: &mut PgConnection,
    t: &str,
    id: &str,
    design: &Design,
    layout: &str,
) -> Result<()> {
    if running(&mut *tx, t, &design.channel).await? {
        return Err(conflict("A channel experiment is already running"));
    }
    let course = Course {
        layout: Some(layout.to_owned()),
        ..Course::default()
    };
    sqlx::query!(
        "UPDATE intelligence_experiments SET state='running',started_at=now(),ends_at=now()+($3*interval '1 hour'),course=$4,revision=revision+1 WHERE tenant=$1 AND id=$2",
        t,
        id,
        design.duration_hours as f64,
        json!(course)
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Ends the assignment of a running experiment: `completed` at its fixed end, `stopped` before it.
pub async fn end(tx: &mut PgConnection, t: &str, id: &str, state: &str) -> Result<()> {
    sqlx::query!(
        "UPDATE intelligence_experiments SET state=$3,revision=revision+1 WHERE tenant=$1 AND id=$2",
        t,
        id,
        state
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Saves what happened beside the readout; `watch` opens or closes the watch of a published layout.
pub async fn save_course(
    tx: &mut PgConnection,
    t: &str,
    id: &str,
    course: &Course,
    watch: Option<&str>,
) -> Result<()> {
    sqlx::query!(
        "UPDATE intelligence_experiments SET course=$3,watch_until=$4::text::timestamptz,revision=revision+1 WHERE tenant=$1 AND id=$2",
        t,
        id,
        json!(course),
        watch
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// The running experiments of a goal.
pub async fn running_of(e: impl PgExecutor<'_>, t: &str, goal: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM intelligence_experiments WHERE tenant=$1 AND goal_id=$2 AND state='running' ORDER BY id",
        t,
        goal
    )
    .fetch_all(e)
    .await?)
}

/// The cart an assignment is made for, and the shop's current layout setting.
pub struct Subject<'a> {
    pub tenant: &'a str,
    pub cart: &'a str,
    pub channel: &'a str,
    pub open: bool,
    pub currency: &'a str,
    pub layout: &'a str,
}

/// Called only inside the native consent-locked experience transaction. Never overrides non-consenting layouts.
///
/// After a limit stopped a run, every cart of the channel gets the control arm until the run's planned end. A later
/// change of the layout setting by a person ends that.
pub async fn assign(
    tx: &mut Transaction<'_, Postgres>,
    secret: &str,
    s: Subject<'_>,
) -> Result<Option<Value>> {
    let r = sqlx::query!(
        "SELECT id,data,state,course FROM intelligence_experiments WHERE tenant=$1 AND channel=$2 AND ends_at>now() AND (state='running' OR (state='stopped' AND course ? 'stopped')) ORDER BY state='running' DESC,started_at DESC LIMIT 1 FOR UPDATE",
        s.tenant,
        s.channel
    )
    .fetch_optional(&mut **tx)
    .await?;
    let Some(r) = r else { return Ok(None) };
    let id = r.id;
    let d: Design = serde_json::from_value(r.data).map_err(|_| bad("Invalid stored experiment"))?;
    // Page arms tell the storefront which page the assigned page stands in for.
    let pages = d
        .pages()
        .map(|(control, treatment)| json!({"control":control,"treatment":treatment}));
    if r.state == "stopped" {
        let held = course(&r.course)?
            .stopped
            .is_some_and(|stop| stop.layout == s.layout);
        return Ok(held.then(|| {
            json!({"variant":d.control,"pages":pages,"propensity":1.0,"experimentId":id,"arm":0,"adaptation":{"localBehavior":false,"policy":"control arm for everyone after a broken limit"}})
        }));
    }
    if !s.open || s.currency != d.currency {
        return Ok(None);
    };
    let total = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM intelligence_assignments WHERE tenant=$1 AND experiment_id=$2"#,
        s.tenant,
        id
    )
    .fetch_one(&mut **tx)
    .await?;
    let saved=sqlx::query_scalar!("SELECT arm FROM intelligence_assignments WHERE tenant=$1 AND experiment_id=$2 AND cart_id=$3",
        s.tenant, id, s.cart).fetch_optional(&mut **tx).await?;
    let arm = if let Some(arm) = saved {
        arm
    } else {
        if total >= 10000 {
            return Ok(None);
        };
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret.as_bytes());
        let arm = i32::from(
            ring::hmac::sign(&key, format!("{}:{}:{}", s.tenant, id, s.cart).as_bytes()).as_ref()
                [0]
                % 2,
        );
        let baseline=sqlx::query_scalar!(r#"SELECT coalesce(sum(views),0)::bigint AS "views!" FROM session_signals WHERE tenant=$1 AND session=$2"#,
            s.tenant, hash(s.cart)).fetch_one(&mut **tx).await?;
        sqlx::query!("INSERT INTO intelligence_assignments(tenant,experiment_id,cart_id,arm,baseline) VALUES($1,$2,$3,$4,$5)",
            s.tenant, id, s.cart, arm, baseline.clamp(0,1000) as f64/1000.0).execute(&mut **tx).await?;
        arm
    };
    let variant = if arm == 0 { &d.control } else { &d.treatment };
    Ok(Some(
        json!({"variant":variant,"pages":pages,"propensity":0.5,"experimentId":id,"arm":arm,"adaptation":{"localBehavior":true,"policy":"randomized fixed-horizon experiment; no adaptive reward"}}),
    ))
}

/// The outcome of every assigned cart as an interval, with what the payments add to it.
pub struct Readout {
    /// Units, difference and interval.
    pub result: Value,
    /// Whether a cart was paid in another currency.
    pub mixed_currency: bool,
    /// Net payments of all carts.
    pub net_minor: i128,
}

/// Reads the outcome of every assigned cart. Only a `mature` readout may carry an interval.
pub async fn readout(
    tx: &mut PgConnection,
    t: &str,
    row: &ExperimentRow,
    design: &Design,
    (measure, simulated): (Measure, bool),
) -> Result<Readout> {
    let rows = sqlx::query_file!(
        "src/store/experiments_report.sql",
        t,
        row.id,
        design.currency,
        simulated
    )
    .fetch_all(tx)
    .await?;
    let mixed_currency = rows.iter().any(|r| r.invalid_currency);
    let outcome = |net: i64| match measure {
        Measure::NetRevenue => {
            net.clamp(0, design.outcome_cap_minor) as f64 / design.outcome_cap_minor as f64
        }
        Measure::PaidOrders => f64::from(u8::from(net > 0)),
    };
    let values = rows
        .iter()
        .map(|r| {
            (
                r.arm as usize,
                outcome(r.net_minor) - design.cuped_theta * r.baseline,
            )
        })
        .collect::<Vec<_>>();
    let mature = row.settled
        && !["draft", "stopped"].contains(&row.state.as_str())
        && row.withdrawn == 0
        && !mixed_currency;
    Ok(Readout {
        result: interval(&values, mature, design.minimum_per_arm, design.cuped_theta),
        mixed_currency,
        net_minor: rows.iter().map(|r| i128::from(r.net_minor)).sum(),
    })
}

/// Keeps the final readout; it is computed once.
pub async fn save_final(tx: &mut PgConnection, t: &str, id: &str, result: &Value) -> Result<()> {
    sqlx::query!(
        "UPDATE intelligence_experiments SET final_report=$3 WHERE tenant=$1 AND id=$2",
        t,
        id,
        result
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Notes what was decided on a final readout: the layout was published, kept, or its publication refused.
pub async fn decide(tx: &mut PgConnection, t: &str, id: &str, decision: &Value) -> Result<()> {
    sqlx::query!(
        "UPDATE intelligence_experiments SET final_report=final_report||$3 WHERE tenant=$1 AND id=$2 AND final_report IS NOT NULL",
        t,
        id,
        decision
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Writes the result of an experiment to the shop's memory, or brings it up to date.
pub async fn remember(
    tx: &mut PgConnection,
    t: &str,
    id: &str,
    channel: &str,
    result: &Value,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO knowledge_relations(tenant,kind,source_kind,source_id,target_kind,target_id,state,confidence,data,actor) VALUES($1,'EXPERIMENT_RESULT','experiment',$2,'channel',$3,'evidenced',1,$4,'native-payment-readout') ON CONFLICT(tenant,kind,source_id,target_id) DO UPDATE SET data=excluded.data",
        t,
        id,
        channel,
        result
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// The remembered results of a channel, newest first.
pub async fn remembered(e: impl PgExecutor<'_>, t: &str, channel: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar!(
        "SELECT data FROM knowledge_relations WHERE tenant=$1 AND kind='EXPERIMENT_RESULT' AND target_id=$2 AND state='evidenced' ORDER BY recorded_from DESC,source_id LIMIT 100",
        t,
        channel
    )
    .fetch_all(e)
    .await?)
}

/// What the live payments of the last 30 days say about the size of an order.
pub struct PaymentSize {
    pub payments: i64,
    pub p95: i64,
}

/// The number of live payments of the last 30 days and the amount 95 % of them stay under.
pub async fn payment_size(e: impl PgExecutor<'_>, t: &str, currency: &str) -> Result<PaymentSize> {
    Ok(sqlx::query_as!(
        PaymentSize,
        r#"SELECT count(*) AS "payments!",coalesce(percentile_cont(0.95) WITHIN GROUP (ORDER BY p.amount_minor),0)::bigint AS "p95!" FROM payment_attempts p WHERE p.tenant=$1 AND p.currency=$2 AND p.environment='live' AND p.state IN ('captured','captured_late','partially_refunded') AND p.capture_confirmed_at>now()-interval '30 days'"#,
        t,
        currency
    )
    .fetch_one(e)
    .await?)
}

/// An experiment of a shop the worker has something to do for.
#[derive(Default)]
pub struct Due {
    pub tenant: String,
    pub id: String,
}

/// What the worker does for an experiment.
#[derive(Clone, Copy, Debug)]
pub enum Work {
    /// Judges the limits of a goal while the readout is open. A run somebody reads out by hand is judged when it is read.
    Limits,
    /// Decides an automated experiment whose settlement period is over.
    Decision,
    /// Checks the limits of a published layout.
    Watch,
}

/// The number of experiments [`due`] returns at once.
pub const PAGE: usize = 200;

/// Completes every automated experiment whose fixed end has passed.
pub async fn complete_due(e: impl PgExecutor<'_>) -> Result<Vec<Due>> {
    Ok(sqlx::query_as!(
        Due,
        "UPDATE intelligence_experiments SET state='completed',revision=revision+1 WHERE state='running' AND ends_at<=now() AND public.veyndo_shop_open(tenant) AND coalesce((data->'automation'->>'finish')::boolean,false) RETURNING tenant,id"
    )
    .fetch_all(e)
    .await?)
}

/// The next page of experiments with that work after `after`, ordered by shop and id.
pub async fn due(e: impl PgExecutor<'_>, work: Work, after: &Due) -> Result<Vec<Due>> {
    let (t, id, page) = (after.tenant.as_str(), after.id.as_str(), PAGE as i64);
    Ok(match work {
        Work::Limits => {
            sqlx::query_as!(
                Due,
                "SELECT tenant,id FROM intelligence_experiments WHERE public.veyndo_shop_open(tenant) AND goal_id IS NOT NULL AND state IN ('running','completed') AND final_report IS NULL AND NOT course ? 'stopped' AND (coalesce((data->'automation'->>'finish')::boolean,false) OR now()<ends_at+((data->>'settlementDays')::integer*interval '1 day')) AND (tenant,id)>($1,$2) ORDER BY tenant,id LIMIT $3",
                t,
                id,
                page
            )
            .fetch_all(e)
            .await?
        }
        Work::Decision => {
            sqlx::query_as!(
                Due,
                "SELECT tenant,id FROM intelligence_experiments WHERE public.veyndo_shop_open(tenant) AND state='completed' AND NOT course ? 'stopped' AND coalesce((data->'automation'->>'finish')::boolean,false) AND (final_report IS NULL OR NOT final_report ? 'decision') AND now()>=ends_at+((data->>'settlementDays')::integer*interval '1 day') AND (tenant,id)>($1,$2) ORDER BY tenant,id LIMIT $3",
                t,
                id,
                page
            )
            .fetch_all(e)
            .await?
        }
        Work::Watch => {
            sqlx::query_as!(
                Due,
                "SELECT tenant,id FROM intelligence_experiments WHERE public.veyndo_shop_open(tenant) AND watch_until IS NOT NULL AND (tenant,id)>($1,$2) ORDER BY tenant,id LIMIT $3",
                t,
                id,
                page
            )
            .fetch_all(e)
            .await?
        }
    })
}
