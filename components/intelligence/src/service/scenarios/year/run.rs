//! A simulated year from its first day to its report: every day the shop first does what its time has made due, then the people of that day act. The run works in slices, gives way to other work in between and goes on after a break where it stopped.
use super::super::super::agent_runs::{CURRENT, Run};
use super::super::super::run_journal as checkpoint;
use super::super::admit;
use super::super::checkout::Purchase;
use super::super::desk::{Desk, Shop};
use super::hands::{Hands, Work};
use super::plan::Plan;
use crate::domain::actors::roles::Role;
use crate::domain::year::evidence::{Booking, Outcome, Step};
use crate::domain::year::figures::{Figure, by_part, figures};
use crate::domain::year::plan::DAY;
use crate::ports::AgentHost;
use crate::store::agent_runs::{Lease, complete_scenario};
use crate::store::simulated_year as store;
use chrono::DateTime;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use veyndo_core::document::merge;
use veyndo_core::{RequestContext, Result, State, bad, conflict, economic_time, uid};
use veyndo_identity::service::simulated_members as members;

/// The checkpoint of a year. The run projection shows its progress.
pub const STATE: &str = "scenario-year";
/// Who acts: customers, somebody at the counter and somebody who records payments.
pub const ROLES: [Role; 3] = [Role::Customer, Role::Employee, Role::Accounting];
/// How long the run works before it gives the worker back.
const SLICE: Duration = Duration::from_secs(20);
/// The most time a year works altogether.
const MOST_MS: u64 = 6 * 3_600 * 1_000;
/// How long the credentials of a slice last: the slice, and the step under way at its end.
const CREDENTIAL_SECONDS: i64 = 600;
/// How many seconds a request waits for a shop that is busy with its visitors.
const PATIENCE: usize = 120;

/// How far the year is, as the run shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    /// The day under way, in seconds since 1970.
    at: i64,
    /// How many days are over.
    days: i64,
    /// How many customers came.
    arrivals: i64,
    /// How many of them ordered.
    ordered: i64,
    /// How many were refused.
    refused: i64,
}

/// The durable state of a year beside its bookings.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Year {
    /// The day under way, counted from the first one.
    day: i64,
    /// Whether the shop did on this day what its time had made due. It does that once, at the start of the day: later on
    /// the day the same work would find other things late.
    opened: bool,
    /// The digest of the variant the year began with.
    variant: String,
    purchase: Purchase,
    password: String,
    /// The time spent so far.
    spent_ms: u64,
    /// The requests sent so far.
    requests: u64,
    /// The steps the shop did because their time had come.
    steps: u64,
    progress: Progress,
}

/// One booking with what the run needs to go on with it.
struct Entry {
    booking: Booking,
    work: Work,
}

/// Works on a year for one slice. The report completes the run; before that the run queues itself again.
pub async fn execute<H: AgentHost>(
    host: &H,
    t: &str,
    id: &str,
    h: &RequestContext,
    request: &Value,
) -> Result<Value> {
    let a = host.models().core;
    admit(a, h).await?;
    let plan = Plan::saved(request)?;
    let run = CURRENT
        .try_with(Clone::clone)
        .map_err(|_| bad("A simulation requires worker admission"))?;
    let mut year = match checkpoint::load(host, STATE).await? {
        Some(saved) => {
            serde_json::from_value(saved).map_err(|_| bad("Invalid simulation journal"))?
        }
        None => begin(host, t, &plan).await?,
    };
    // Two years are compared by their variants, so a variant cannot change while its year runs.
    if host.variant_digest(t).await? != year.variant {
        return Err(conflict(
            "The sandbox was changed while its year ran; start the year again",
        ));
    }
    let shop = Shop {
        tenant: t.into(),
        channel: plan.channel.clone(),
        locale: plan.locale.clone(),
        currency: plan.currency.clone(),
        scale: plan.scale,
    };
    let mut entries = entries(a, t, id, &plan).await?;
    let desk = Desk::open(host, h, &shop, id, &ROLES, CREDENTIAL_SECONDS).await?;
    let mut desk = desk.patient(PATIENCE);
    let worked = work(host, &run, &plan, &mut year, &mut entries, &mut desk).await;
    desk.close(a).await;
    let over = worked?;
    checkpoint::save(host, STATE, &json!(year)).await?;
    let lease = lease(&run);
    if !over {
        if !store::give_way(a, lease).await? {
            return Err(conflict("The simulation lost its lease"));
        }
        return Ok(Value::Null);
    }
    let bookings: Vec<Booking> = entries.into_iter().map(|entry| entry.booking).collect();
    let report = report(host, &plan, &year, &bookings)?;
    if !complete_scenario(a, lease, &report).await? {
        return Err(conflict("The simulation lost its lease"));
    }
    store::forget_work(&a.db, t, id).await?;
    Ok(report)
}

fn lease(run: &Run) -> Lease<'_> {
    Lease {
        tenant: &run.tenant,
        id: &run.id,
        lease: &run.lease,
    }
}

/// The first state of a year.
async fn begin<H: AgentHost>(host: &H, t: &str, plan: &Plan) -> Result<Year> {
    let a = host.models().core;
    let year = Year {
        day: 0,
        opened: false,
        variant: host.variant_digest(t).await?,
        purchase: Purchase::first(a, t, &plan.channel).await?,
        password: format!("Sim-{}", uid()),
        spent_ms: 0,
        requests: 0,
        steps: 0,
        progress: Progress {
            at: plan.calendar.start,
            ..Progress::default()
        },
    };
    checkpoint::save(host, STATE, &json!(year)).await?;
    Ok(year)
}

/// Everybody of the year: what is recorded about those who came, and the wishes of the others.
async fn entries(a: &State, t: &str, id: &str, plan: &Plan) -> Result<Vec<Entry>> {
    let mut recorded = BTreeMap::new();
    for row in store::bookings(&a.db, t, id).await? {
        let booking: Booking =
            serde_json::from_value(row.record).map_err(|_| bad("Invalid simulation journal"))?;
        let work: Work = row
            .work
            .map(serde_json::from_value)
            .transpose()
            .map_err(|_| bad("Invalid simulation journal"))?
            .unwrap_or_default();
        recorded.insert(booking.arrival.number, Entry { booking, work });
    }
    Ok(plan
        .arrivals()
        .into_iter()
        .map(|arrival| {
            recorded.remove(&arrival.number).unwrap_or_else(|| Entry {
                booking: Booking::of(arrival),
                work: Work::default(),
            })
        })
        .collect())
}

/// Lets days pass until the slice is over. True when nothing is left to happen.
async fn work<H: AgentHost>(
    host: &H,
    run: &Run,
    plan: &Plan,
    year: &mut Year,
    entries: &mut [Entry],
    desk: &mut Desk<'_>,
) -> Result<bool> {
    let clock = Instant::now();
    let before = year.spent_ms;
    let (purchase, password) = (year.purchase.clone(), year.password.clone());
    let prefix = members::record_prefix(&run.id);
    let mut sessions = entries
        .iter()
        .filter_map(|entry| Some((entry.booking.arrival.customer, entry.work.session.clone()?)))
        .collect();
    let mut hands = Hands {
        host,
        desk,
        plan,
        purchase: &purchase,
        password: &password,
        prefix: &prefix,
        lease: lease(run),
        sessions: &mut sessions,
    };
    loop {
        year.spent_ms = before + clock.elapsed().as_millis() as u64;
        year.requests += hands.desk.take_calls().len() as u64;
        if year.spent_ms > MOST_MS {
            return Err(conflict("The year took longer than a run may work"));
        }
        let today = plan.calendar.start + year.day * DAY;
        let next = entries
            .iter()
            .enumerate()
            .filter_map(|(place, entry)| {
                let metered = plan.offer.usage(&entry.booking.arrival.taken).is_some();
                Some((entry.booking.next(metered)?, place))
            })
            .min();
        if next.is_none() && today >= plan.calendar.end() {
            return Ok(true);
        }
        if clock.elapsed() >= SLICE {
            return Ok(false);
        }
        if !year.opened {
            set_clock(host, &run.tenant, today).await?;
            year.steps += host.catch_up(&run.tenant).await? as u64;
            year.opened = true;
            year.progress = progress(today, year.day, entries);
            checkpoint::save(host, STATE, &json!(year)).await?;
            continue;
        }
        match next {
            Some(((at, step), place)) if at < today + DAY => {
                set_clock(host, &run.tenant, at).await?;
                let missing = step == Step::HandOver && is_missing(plan, entries, place, at);
                let entry = &mut entries[place];
                entry.booking.missing |= missing;
                take(&mut hands, entry, at, step).await?;
                hands.keep(&entry.booking, &entry.work).await?;
            }
            _ => {
                year.day += 1;
                year.opened = false;
                checkpoint::save(host, STATE, &json!(year)).await?;
            }
        }
    }
}

/// Whether every thing of the pool a booking lends from is still out at a moment.
fn is_missing(plan: &Plan, entries: &[Entry], place: usize, at: i64) -> bool {
    let loan = |entry: &Entry| {
        let loan = plan.offer.loan(&entry.booking.arrival.taken);
        loan.map(|loan| (loan.resource.clone(), loan.capacity))
    };
    let Some((pool, capacity)) = loan(&entries[place]) else {
        return false;
    };
    let same = |entry: &&Entry| loan(entry).is_some_and(|(resource, _)| resource == pool);
    let out = (entries.iter().filter(|entry| entry.booking.is_out(at))).filter(same);
    i64::try_from(out.count()).unwrap_or(i64::MAX) >= capacity
}

/// Does one step of a booking and notes when it happened.
async fn take<H: AgentHost>(
    hands: &mut Hands<'_, '_, H>,
    entry: &mut Entry,
    at: i64,
    step: Step,
) -> Result<()> {
    let Entry { booking, work } = entry;
    match step {
        Step::Arrive => {
            hands.arrive(booking, work).await?;
            if booking.outcome == Some(Outcome::Ordered) {
                hands.provide(booking, at).await?;
            }
            Ok(())
        }
        Step::Read => hands.read(booking).await,
        Step::Pay => {
            hands.pay(booking).await?;
            hands.provide(booking, at).await?;
            booking.paid_at = Some(at);
            Ok(())
        }
        Step::HandOver => {
            hands.provide(booking, at).await?;
            hands.hand_over(booking).await?;
            booking.handed_over_at = Some(at);
            hands.provide(booking, at).await
        }
        Step::Return => {
            hands.take_back(booking).await?;
            booking.returned_at = Some(at);
            hands.provide(booking, at).await
        }
        Step::Settle => {
            hands.settle(booking).await?;
            booking.settled_at = Some(at);
            hands.provide(booking, at).await
        }
        Step::Finish => {
            hands.finish(booking, at).await?;
            booking.finished_at = Some(at);
            Ok(())
        }
    }
}

/// Sets the clock of the sandbox. After a break it can show a later moment of the same day already.
async fn set_clock<H: AgentHost>(host: &H, t: &str, at: i64) -> Result<()> {
    let a = host.models().core;
    let at = DateTime::from_timestamp(at, 0).ok_or(bad("Invalid simulation time"))?;
    if economic_time::clock(&a.db, t)
        .await?
        .is_some_and(|now| now >= at)
    {
        return Ok(());
    }
    let mut tx = a.db.begin().await?;
    economic_time::set(&mut tx, t, at).await?;
    tx.commit().await?;
    Ok(())
}

fn progress(at: i64, days: i64, entries: &[Entry]) -> Progress {
    let count = |holds: &dyn Fn(Option<Outcome>) -> bool| {
        let found = entries.iter().filter(|entry| holds(entry.booking.outcome));
        i64::try_from(found.count()).unwrap_or(i64::MAX)
    };
    Progress {
        at,
        days,
        arrivals: count(&|outcome| outcome.is_some()),
        ordered: count(&|outcome| outcome == Some(Outcome::Ordered)),
        refused: count(&|outcome| outcome == Some(Outcome::Refused)),
    }
}

/// The digest of everything that happened in a year, without the IDs the shop made up. Two sandboxes in which the same
/// happened have the same one.
fn result_digest<H: AgentHost>(host: &H, plan: &Plan, bookings: &[Booking]) -> String {
    let happened: Vec<Value> = bookings.iter().map(Booking::comparable).collect();
    let shares = plan.shares.values();
    host.digest(&json!(Happened {
        year: json!({"calendar":plan.calendar,"seed":plan.seed,"assumptions":plan.assumptions.values(),"bookings":happened}),
        shares: &shares,
    }))
}

/// A year with the shares of the choices, where the offer leaves any.
#[derive(Serialize)]
struct Happened<'a> {
    #[serde(flatten)]
    year: Value,
    #[serde(skip_serializing_if = "<[(&str, i64)]>::is_empty")]
    shares: &'a [(&'a str, i64)],
}

fn answered(figures: Vec<Figure>) -> Vec<Value> {
    figures
        .into_iter()
        .map(|figure| json!({"name":figure.name,"value":figure.value,"unit":figure.unit,"at":figure.at,"bookings":figure.bookings.len()}))
        .collect()
}

/// The calculated figures of a year as an answer shows them, with the number of bookings behind each.
pub fn shown(plan: &Plan, bookings: &[Booking]) -> Vec<Value> {
    answered(figures(plan.calendar, plan.offer.capacity(), bookings))
}

/// The same for every part a buyer chooses and every part that comes later.
pub fn shown_by_part(plan: &Plan, bookings: &[Booking]) -> Vec<Value> {
    by_part(&plan.offer, plan.calendar, bookings)
        .into_iter()
        .map(|one| json!({"part":one.part,"way":one.way,"figures":answered(one.figures)}))
        .collect()
}

fn report<H: AgentHost>(host: &H, plan: &Plan, year: &Year, bookings: &[Booking]) -> Result<Value> {
    let mut scenario = json!(plan);
    let result = json!({"variantDigest":year.variant,"resultDigest":result_digest(host, plan, bookings),"figures":shown(plan, bookings),"parts":shown_by_part(plan, bookings),
        "endedAt":year.progress.at,"requests":year.requests,"dueSteps":year.steps,"elapsedSeconds":year.spent_ms.div_ceil(1000),
        "synthetic":true,"execution":"shop-interfaces"});
    merge(&mut scenario, result)?;
    Ok(json!({ "scenario": scenario }))
}
