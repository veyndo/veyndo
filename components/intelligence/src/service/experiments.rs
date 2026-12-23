//! Goal and experiment operations for HTTP and MCP: reading needs the knowledge right, changes need settings rights and explicit approval, and a step of a goal needs its budget in the kernel.
use crate::domain::experiment_model::Design;
use crate::ports::{Admission, PUBLISH_EXPERIMENT, START_EXPERIMENT, StepTerms, budgets};
use crate::service::experiment_publication::{Published, Publisher, publish};
use crate::service::experiment_report::{Place, report, stop};
use crate::service::experiment_suggestion::suggest;
use crate::service::goals;
use crate::store::experiments as store;
use crate::store::goals::{GoalRow, one as goal};
use crate::store::personalization::layout;
use crate::types::events::ExperimentChanged;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::document::{lenient, view};
use veyndo_core::{RequestContext, Result, State, bad, conflict};
use veyndo_identity::{merchant, permit};
use veyndo_shop::service::read_cache::config;

/// The operations that change nothing a person decides; a report may keep its own final readout.
const READS: [&str; 4] = [
    "knowledge.goals",
    "knowledge.experiments",
    "knowledge.experiment.suggest",
    "knowledge.experiment.report",
];

/// Whether an operation changes state on a person's word.
pub fn changes(name: &str) -> bool {
    !READS.contains(&name)
}

/// The JSON fields `invoke` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct InvokeInput {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    goal_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    approval_digest: Option<String>,
    #[serde(deserialize_with = "lenient")]
    approve: Option<bool>,
    design: Value,
}

/// Who changes which experiment, at which revision.
struct Change<'a> {
    id: &'a str,
    revision: Option<i64>,
    actor: &'a str,
    approval: Option<&'a str>,
}

/// Runs one goal or experiment operation.
pub async fn invoke(a: &State, h: &RequestContext, name: &str, v: &Value) -> Result<Value> {
    let input: InvokeInput = view(v);
    let t = merchant(h)?;
    permit(h, "knowledge.read")?;
    let actor = budgets()?.holder(h);
    let id = || input.id.as_deref().ok_or(bad("Experiment required"));
    match name {
        "knowledge.goals" => return goals::list(a, &t).await,
        "knowledge.experiments" => return list(a, &t).await,
        "knowledge.experiment.suggest" => return suggest(a, &t, h, v).await,
        "knowledge.experiment.report" => return report(a, &t, id()?, actor).await,
        _ => {}
    }
    permit(h, "settings.write")?;
    if input.approve != Some(true) {
        return Err(bad("Explicit approve=true required"));
    }
    match name {
        "knowledge.goal.create" => return goals::create(a, &t, h, v).await,
        "knowledge.goal.close" => return goals::close(a, &t, h, v).await,
        "knowledge.experiment.create" => {
            return create(a, &t, actor, &input.design, input.goal_id.as_deref()).await;
        }
        _ => {}
    }
    let change = Change {
        id: id()?,
        revision: input.revision,
        actor,
        approval: input.approval_digest.as_deref(),
    };
    match name {
        "knowledge.experiment.start" => start(a, &t, &change).await?,
        "knowledge.experiment.finish" => finish(a, &t, &change).await?,
        "knowledge.experiment.stop" => halt(a, &t, &change).await?,
        "knowledge.experiment.publish" => release(a, &t, &change).await?,
        _ => return Err(bad("Unknown experiment operation")),
    }
    Ok(json!({"id":change.id,"saved":true}))
}

/// The registered experiments of the shop, newest first.
async fn list(a: &State, t: &str) -> Result<Value> {
    let rows = store::list(&a.db, t).await?;
    let experiments = rows
        .iter()
        .map(|r| json!({"id":r.id,"design":r.data,"revision":r.revision,"state":r.state,"startedAt":r.started_at,
            "endsAt":r.ends_at,"settlesAt":r.settles_at,"goalId":r.goal_id,"course":r.course}))
        .collect::<Vec<_>>();
    Ok(json!({ "experiments": experiments }))
}

/// Registers a preregistered design, for a goal or as a measurement without one.
async fn create(
    a: &State,
    t: &str,
    actor: &str,
    design: &Value,
    goal_id: Option<&str>,
) -> Result<Value> {
    let design: Design =
        serde_json::from_value(design.clone()).map_err(|_| bad("Invalid experiment design"))?;
    design.validate()?;
    if !config(a, t)
        .await?
        .0
        .currencies
        .enabled
        .contains(&design.currency)
    {
        return Err(bad("Experiment currency is not enabled"));
    }
    if design.automation.apply && goal_id.is_none() {
        return Err(bad(
            "Applying a result needs a goal: it sets the limits, the budget and the watch",
        ));
    }
    let mut tx = a.db.begin().await?;
    store::lock_shop(&mut tx, t).await?;
    if let Some(id) = goal_id {
        fits(&usable(&mut tx, t, id).await?, &design)?;
        tests_another(&design, &layout(&mut *tx, t).await?)?;
    }
    let id = store::register(&mut tx, t, &design, goal_id, actor).await?;
    changed(&mut tx, t, &id, "knowledge.experiment.create", actor).await?;
    tx.commit().await?;
    Ok(json!({"id":id,"saved":true}))
}

/// An open goal.
async fn usable(tx: &mut PgConnection, t: &str, id: &str) -> Result<GoalRow> {
    goal(tx, t, id)
        .await?
        .ok_or(bad("Goal not found"))
        .and_then(|row| {
            row.open()
                .then_some(row)
                .ok_or(conflict("The goal is closed or its deadline has passed"))
        })
}

/// Refuses a design that measures something else than its goal or cannot be read out before the goal ends.
fn fits(row: &GoalRow, design: &Design) -> Result<()> {
    let goal = row.goal()?;
    if design.channel != goal.channel || design.currency != goal.budget.currency {
        return Err(bad(
            "An experiment of a goal runs in the goal's channel and currency",
        ));
    }
    let needed = chrono::Duration::hours(design.duration_hours)
        + chrono::Duration::days(design.settlement_days);
    if chrono::Utc::now() + needed > goal.ends_at() {
        return Err(conflict(
            "The run and its settlement period would end after the goal's deadline",
        ));
    }
    Ok(())
}

/// Refuses to test the layout the shop shows already: there would be nothing to publish, and a broken limit would have no
/// layout before to come back to.
fn tests_another(design: &Design, current: &str) -> Result<()> {
    if design.treatment == current {
        return Err(conflict(
            "The shop shows the tested layout already; test the other layout against it",
        ));
    }
    Ok(())
}

/// The experiment of a change at the expected revision and state.
async fn expected(
    tx: &mut PgConnection,
    t: &str,
    c: &Change<'_>,
    state: &str,
) -> Result<store::ExperimentRow> {
    let row = store::locked(tx, t, c.id).await?;
    if c.revision != Some(row.revision) {
        return Err(conflict("Experiment revision changed"));
    }
    if row.state != state {
        return Err(bad(
            "Invalid experiment transition; design is immutable after registration",
        ));
    }
    Ok(row)
}

async fn changed(
    tx: &mut PgConnection,
    t: &str,
    id: &str,
    operation: &str,
    actor: &str,
) -> Result<()> {
    let event = ExperimentChanged {
        id,
        operation,
        actor,
    };
    veyndo_core::events::emit(&mut *tx, t, &event).await
}

/// Starts a registered experiment. Whoever starts one needs a mandate for it, with a goal or without; a person who holds
/// none acts on the shop's permission. A step of a goal starts only when the goal's mandate covers it, in one
/// transaction with its reservation.
async fn start(a: &State, t: &str, c: &Change<'_>) -> Result<()> {
    let budgets = budgets()?;
    budgets.admit(a, t, c.actor, START_EXPERIMENT).await?;
    let mut tx = a.db.begin().await?;
    store::lock_shop(&mut tx, t).await?;
    let row = expected(&mut tx, t, c, "draft").await?;
    let design = row.design()?;
    let Some(goal_id) = row.goal_id else {
        begin(&mut tx, t, c).await?;
        tx.commit().await?;
        return Ok(());
    };
    let goal = usable(&mut tx, t, &goal_id).await?.goal()?;
    tx.commit().await?;
    let terms = StepTerms {
        goal: &goal_id,
        experiment: c.id,
        verb: START_EXPERIMENT,
        amount_minor: goal.budget.step_minor,
        currency: &goal.budget.currency,
        approval_digest: c.approval,
    };
    let mut step = match budgets.step(a, t, terms).await? {
        Admission::Open(step) => step,
        Admission::Refused(_, error) => return Err(error),
    };
    store::lock_shop(step.conn(), t).await?;
    fits(&usable(step.conn(), t, &goal_id).await?, &design)?;
    begin(step.conn(), t, c).await?;
    step.commit().await
}

/// Starts the draft in the transaction of its caller.
async fn begin(tx: &mut PgConnection, t: &str, c: &Change<'_>) -> Result<()> {
    let row = expected(tx, t, c, "draft").await?;
    let design = row.design()?;
    design.validate()?;
    let current = layout(&mut *tx, t).await?;
    if row.goal_id.is_some() {
        tests_another(&design, &current)?;
    }
    store::start(tx, t, c.id, &design, &current).await?;
    changed(tx, t, c.id, "knowledge.experiment.start", c.actor).await
}

/// Ends the assignment at the preregistered end.
async fn finish(a: &State, t: &str, c: &Change<'_>) -> Result<()> {
    let mut tx = a.db.begin().await?;
    if !expected(&mut tx, t, c, "running").await?.over {
        return Err(conflict("Preregistered horizon has not elapsed"));
    }
    store::end(&mut tx, t, c.id, "completed").await?;
    changed(&mut tx, t, c.id, "knowledge.experiment.finish", c.actor).await?;
    Ok(tx.commit().await?)
}

/// Stops a running experiment before its end; it proves nothing.
async fn halt(a: &State, t: &str, c: &Change<'_>) -> Result<()> {
    let place = Place::of(a, t).await?;
    let mut tx = a.db.begin().await?;
    expected(&mut tx, t, c, "running").await?;
    stop(&mut tx, t, c.id, &place, c.actor).await?;
    Ok(tx.commit().await?)
}

/// Publishes a proved layout on a person's word.
async fn release(a: &State, t: &str, c: &Change<'_>) -> Result<()> {
    let mut tx = a.db.begin().await?;
    expected(&mut tx, t, c, "completed").await?;
    tx.commit().await?;
    budgets()?.admit(a, t, c.actor, PUBLISH_EXPERIMENT).await?;
    let by = Publisher {
        actor: c.actor,
        approval: c.approval,
    };
    match publish(a, t, c.id, &by).await? {
        Published::Yes => Ok(()),
        Published::Refused(_, error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::{Design, changes, tests_another};

    #[test]
    fn a_goal_tests_another_layout_than_the_shop_shows() {
        let design: Design = serde_json::from_value(serde_json::json!({"title":"t","locale":"en-GB","channel":"default",
            "control":"discovery","treatment":"comparison","currency":"EUR","durationHours":24,"settlementDays":14,
            "minimumPerArm":100,"outcomeCapMinor":2000,"cupedTheta":0}))
        .unwrap();
        assert!(tests_another(&design, "comparison").is_err());
        assert!(tests_another(&design, "discovery").is_ok());
        assert!(tests_another(&design, "balanced").is_ok());
    }

    #[test]
    fn reads_are_told_apart_from_changes() {
        for name in [
            "knowledge.goals",
            "knowledge.experiments",
            "knowledge.experiment.suggest",
            "knowledge.experiment.report",
        ] {
            assert!(!changes(name), "{name}");
        }
        for name in [
            "knowledge.goal.create",
            "knowledge.goal.close",
            "knowledge.experiment.create",
            "knowledge.experiment.stop",
            "knowledge.experiment.publish",
        ] {
            assert!(changes(name), "{name}");
        }
    }
}
