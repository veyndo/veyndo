//! The readout of an experiment with its one outcome: what the payments show, which limits hold, what happened beside it and under which conditions it was measured. The first final readout is kept and written to the shop's memory.
use crate::domain::experiment_model::Design;
use crate::domain::experiment_outcome::{
    Course, Facts, Outcome, Phase, Stop, assumptions, outcome,
};
use crate::domain::goal::{Check, Figures, Goal, Measure, checks};
use crate::store::experiment_figures::{Basis, Orders, figures};
use crate::store::experiments::{self as store, ExperimentRow};
use crate::store::goals;
use crate::store::personalization::layout;
use crate::types::events::{ExperimentChanged, ExperimentResult};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::sync::Arc;
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::{Result, State, bad};
use veyndo_pricing::types::currency::scale;
use veyndo_shop::Settings;
use veyndo_shop::service::read_cache::config;

/// The shop an experiment is measured in.
pub struct Place {
    settings: Arc<Settings>,
    /// Whether it is a private sandbox: its payments move no money, so nothing it shows is a result.
    pub simulated: bool,
}

/// The unit costs of a currency, as two lists of the same order.
pub struct Costs {
    products: Vec<String>,
    minor: Vec<i64>,
}

impl Place {
    /// The shop `t`.
    pub async fn of(a: &State, t: &str) -> Result<Self> {
        Ok(Self {
            settings: config(a, t).await?.0,
            simulated: veyndo_core::store::environments::parent(a, t)
                .await?
                .is_some(),
        })
    }

    /// The unit costs the merchant stated in the price guardrails.
    pub fn costs(&self, currency: &str) -> Costs {
        let (products, minor) = self
            .settings
            .ai_policy
            .corridors
            .iter()
            .filter(|c| c.currency == currency)
            .filter_map(|c| {
                let cost = i64::try_from(c.unit_cost_net_minor?).ok()?;
                Some((c.product_id.clone(), cost))
            })
            .unzip();
        Costs { products, minor }
    }

    /// How orders are read here.
    pub fn basis<'a>(&'a self, currency: &'a str, costs: &'a Costs) -> Basis<'a> {
        Basis {
            currency,
            simulated: self.simulated,
            products: &costs.products,
            costs: &costs.minor,
        }
    }
}

/// A readout with what it rests on.
pub struct Reading {
    /// The experiment's design.
    pub design: Design,
    /// The goal it belongs to.
    pub goal: Option<Goal>,
    /// What happened beside the readout.
    pub course: Course,
    /// Every limit of the goal against the tested group.
    pub checks: Vec<Check>,
    /// The one outcome, or the phase the experiment is still in.
    pub outcome: std::result::Result<Outcome, Phase>,
    /// The report as merchants, agents and the shop's memory read it.
    pub value: Value,
    /// The part of the report that no longer changes once it is final.
    fixed: Value,
}

/// The figures a final readout keeps.
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Fixed {
    invalid_currency: bool,
    net_collected_minor: String,
    as_of: String,
    /// The control group and the tested group.
    #[serde(deserialize_with = "lenient")]
    groups: Option<[Figures; 2]>,
}

/// The flags of the interval.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Interval {
    #[serde(deserialize_with = "lenient")]
    minimum_met: bool,
    #[serde(deserialize_with = "lenient")]
    causal_uplift_proven: bool,
}

/// Under which conditions a result held.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Conditions<'a> {
    channel: &'a str,
    locale: &'a str,
    currency: &'a str,
    control: &'a str,
    treatment: &'a str,
    measure: Measure,
    from: Option<&'a str>,
    until: Option<&'a str>,
    duration_hours: i64,
    settlement_days: i64,
    minimum_per_arm: usize,
    /// The amount one visitor counts at most; the interval is a share of it.
    outcome_cap_minor: i64,
}

/// What a report says beside the interval and the kept figures.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Judged<'a> {
    id: &'a str,
    goal_id: Option<&'a str>,
    currency: &'a str,
    currency_scale: Option<u8>,
    measure: Measure,
    withdrawals: i32,
    settled: bool,
    stopped_early: bool,
    simulated: bool,
    outcome: Option<Outcome>,
    phase: Option<Phase>,
    checks: &'a [Check],
    course: &'a Course,
    conditions: Conditions<'a>,
    assumptions: Vec<&'static str>,
}

/// Reads an experiment out. Nothing is written.
pub async fn read(
    tx: &mut PgConnection,
    t: &str,
    row: &ExperimentRow,
    place: &Place,
) -> Result<Reading> {
    let (design, course) = (row.design()?, row.course()?);
    let goal = match &row.goal_id {
        Some(id) => Some(
            goals::one(&mut *tx, t, id)
                .await?
                .ok_or(bad("Goal not found"))?
                .goal()?,
        ),
        None => None,
    };
    let measure = goal.as_ref().map_or_else(Measure::default, |g| g.measure);
    let mut fixed = match &row.final_report {
        Some(kept) => kept.clone(),
        None => fresh(tx, t, row, &design, measure, place).await?,
    };
    let (interval, facts) = (view::<Interval>(&fixed), view::<Fixed>(&fixed));
    let stopped_early = row.state == "stopped";
    let valid = row.withdrawn == 0 && !stopped_early && !place.simulated;
    if !valid {
        // Whatever invalidates a readout later also takes its interval away.
        merge(
            &mut fixed,
            json!({"causalUpliftProven":false,"finalLook":false,"interval95":null}),
        )?;
    }
    let ended = outcome(&Facts {
        state: &row.state,
        settled: row.settled,
        proved: valid && interval.causal_uplift_proven,
        minimum_met: interval.minimum_met,
        withdrawn: row.withdrawn > 0,
        mixed_currency: facts.invalid_currency,
        simulated: place.simulated,
        course: &course,
    });
    let checks =
        goal.as_ref()
            .zip(facts.groups)
            .map_or_else(Vec::new, |(goal, [control, tested])| {
                let step = goal.budget.step_minor;
                checks(&goal.limits, step, &tested, Some(&control))
            });
    let mut value = fixed.clone();
    merge(
        &mut value,
        Judged {
            id: &row.id,
            goal_id: row.goal_id.as_deref(),
            currency: &design.currency,
            currency_scale: scale(&design.currency),
            measure,
            withdrawals: row.withdrawn,
            settled: row.settled,
            stopped_early,
            simulated: place.simulated,
            outcome: ended.ok(),
            phase: ended.err(),
            checks: &checks,
            course: &course,
            conditions: Conditions {
                channel: &design.channel,
                locale: &design.locale,
                currency: &design.currency,
                control: &design.control,
                treatment: &design.treatment,
                measure,
                from: row.started_at.as_deref(),
                until: row.ends_at.as_deref(),
                duration_hours: design.duration_hours,
                settlement_days: design.settlement_days,
                minimum_per_arm: design.minimum_per_arm,
                outcome_cap_minor: design.outcome_cap_minor,
            },
            assumptions: assumptions(measure),
        },
    )?;
    Ok(Reading {
        design,
        goal,
        course,
        checks,
        outcome: ended,
        value,
        fixed,
    })
}

/// The interval and the figures as the payments show them now.
async fn fresh(
    tx: &mut PgConnection,
    t: &str,
    row: &ExperimentRow,
    design: &Design,
    measure: Measure,
    place: &Place,
) -> Result<Value> {
    let kind = (measure, place.simulated);
    let readout = store::readout(tx, t, row, design, kind).await?;
    let costs = place.costs(&design.currency);
    let basis = place.basis(&design.currency, &costs);
    let groups = figures(&mut *tx, t, Orders::Experiment(&row.id), &basis).await?;
    let mut out = readout.result;
    if measure == Measure::PaidOrders {
        merge(
            &mut out,
            json!({"scope":"Share of consenting visitors whose cart ended in a paid order that was not fully refunded. Not revenue; buyer interference and unrecorded returns remain assumptions."}),
        )?;
    }
    merge(
        &mut out,
        Fixed {
            invalid_currency: readout.mixed_currency,
            net_collected_minor: readout.net_minor.to_string(),
            as_of: chrono::Utc::now().to_rfc3339(),
            groups: Some(groups),
        },
    )?;
    Ok(out)
}

/// Keeps the first final readout and writes the current result to the shop's memory.
pub async fn record(
    tx: &mut PgConnection,
    t: &str,
    row: &ExperimentRow,
    reading: &Reading,
) -> Result<()> {
    if row.final_report.is_none() {
        store::save_final(tx, t, &row.id, &reading.fixed).await?;
    }
    store::remember(tx, t, &row.id, &reading.design.channel, &reading.value).await?;
    let as_of = view::<Fixed>(&reading.value).as_of;
    let result = ExperimentResult {
        id: &row.id,
        channel_id: &reading.design.channel,
        causal_uplift_proven: Some(view::<Interval>(&reading.value).causal_uplift_proven),
        as_of: &as_of,
    };
    veyndo_core::events::emit(&mut *tx, t, &result).await
}

/// Reads an experiment again after something happened to it and records its result once it has one.
pub async fn conclude(tx: &mut PgConnection, t: &str, id: &str, place: &Place) -> Result<Reading> {
    let row = store::locked(tx, t, id).await?;
    let reading = read(tx, t, &row, place).await?;
    // A watched publication has a final readout but no outcome yet.
    if reading.outcome.is_ok() || row.final_report.is_some() {
        record(tx, t, &row, &reading).await?;
    }
    Ok(reading)
}

/// Stops a running experiment before its fixed end; what it shows is not a proof.
pub async fn stop(
    tx: &mut PgConnection,
    t: &str,
    id: &str,
    place: &Place,
    actor: &str,
) -> Result<Reading> {
    store::end(tx, t, id, "stopped").await?;
    let stopped = ExperimentChanged {
        id,
        operation: "knowledge.experiment.stop",
        actor,
    };
    veyndo_core::events::emit(&mut *tx, t, &stopped).await?;
    conclude(tx, t, id, place).await
}

/// The first broken limit.
pub fn broken(checks: &[Check]) -> Option<Check> {
    checks.iter().find(|check| check.broken).copied()
}

/// Stops an experiment whose tested layout broke a limit of its goal: from then on everyone gets the control arm.
///
/// Every readout passes here before it becomes final, so a run that broke a limit is never proved or published.
pub async fn enforce(
    tx: &mut PgConnection,
    t: &str,
    row: &ExperimentRow,
    reading: &Reading,
    (place, actor): (&Place, &str),
) -> Result<Option<Reading>> {
    let open = ["running", "completed"].contains(&row.state.as_str()) && row.final_report.is_none();
    let Some(check) = broken(&reading.checks).filter(|_| open && reading.course.stopped.is_none())
    else {
        return Ok(None);
    };
    let course = Course {
        stopped: Some(Stop {
            check,
            at: chrono::Utc::now().to_rfc3339(),
            layout: layout(&mut *tx, t).await?,
        }),
        ..reading.course.clone()
    };
    store::save_course(tx, t, &row.id, &course, None).await?;
    let stopped = if row.state == "running" {
        stop(tx, t, &row.id, place, actor).await?
    } else {
        conclude(tx, t, &row.id, place).await?
    };
    Ok(Some(stopped))
}

/// The report of one experiment; its first final readout is kept.
pub async fn report(a: &State, t: &str, id: &str, actor: &str) -> Result<Value> {
    let place = Place::of(a, t).await?;
    let mut tx = a.db.begin().await?;
    let row = store::locked(&mut tx, t, id).await?;
    let reading = read(&mut tx, t, &row, &place).await?;
    if let Some(stopped) = enforce(&mut tx, t, &row, &reading, (&place, actor)).await? {
        tx.commit().await?;
        return Ok(stopped.value);
    }
    if reading.outcome.is_ok() && row.final_report.is_none() {
        record(&mut tx, t, &row, &reading).await?;
    }
    tx.commit().await?;
    Ok(reading.value)
}
