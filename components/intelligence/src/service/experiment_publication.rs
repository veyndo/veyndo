//! Publishing a proved layout: only a settled result of real payments, only as a step of its goal's budget, and only with the state it replaces kept.
use crate::domain::experiment_outcome::{
    Outcome, Publication, Reason, Refusal, RefusalReason, Verdict,
};
use crate::domain::goal::Goal;
use crate::ports::{Admission, PUBLISH_EXPERIMENT, StepTerms, budgets};
use crate::service::experiment_report::{Place, Reading, conclude, enforce, read, record};
use crate::store::personalization::{layout, replace_layout};
use crate::store::{experiments as store, goals};
use crate::types::events::ExperimentDecided;
use serde_json::json;
use sqlx::PgConnection;
use veyndo_core::{Error, Result, State, bad, conflict};

/// The event operation of a decision on a readout.
pub const DECIDE: &str = "knowledge.experiment.decide";

/// Who publishes, and the approval another person gave for it.
pub struct Publisher<'a> {
    /// A person, or the worker under the merchant's approved automation.
    pub actor: &'a str,
    /// The digest of the approved kernel action.
    pub approval: Option<&'a str>,
}

/// What became of a publication.
pub enum Published {
    /// The layout is the shop's fixed layout now and is watched.
    Yes,
    /// Nothing changed; the experiment keeps the reason.
    Refused(RefusalReason, Error),
}

/// Refuses whatever is not a proved, unpublished layout of a goal.
fn publishable(reading: &Reading) -> Result<&Goal> {
    let proved = Outcome {
        result: Verdict::Improved,
        reason: Reason::Proved,
    };
    let goal = reading.goal.as_ref().ok_or(bad(
        "Only an experiment of a goal can be published: the goal sets the limits, the budget and the watch",
    ))?;
    if reading.design.pages().is_some() {
        return Err(bad(
            "A page goes live through the reviewed release, not through an experiment",
        ));
    }
    if reading.course.published.is_some() {
        return Err(conflict("The layout of this experiment was published"));
    }
    if reading.outcome != Ok(proved) {
        return Err(conflict(
            "Only a proved improvement of real payments can be published; a simulated, stopped or undecided run is none",
        ));
    }
    Ok(goal)
}

/// Publishes the tested layout of a proved experiment.
///
/// The limits are judged once more and the readout is kept before anything else, because a person may publish before the
/// worker or anybody else has read the run out.
pub async fn publish(a: &State, t: &str, id: &str, by: &Publisher<'_>) -> Result<Published> {
    let place = Place::of(a, t).await?;
    let mut tx = a.db.begin().await?;
    let row = store::locked(&mut tx, t, id).await?;
    let reading = read(&mut tx, t, &row, &place).await?;
    if enforce(&mut tx, t, &row, &reading, (&place, by.actor))
        .await?
        .is_some()
    {
        tx.commit().await?;
        return Err(conflict(
            "A limit of the goal is broken; the result is taken back and nothing is published",
        ));
    }
    let goal = publishable(&reading)?.clone();
    if row.final_report.is_none() {
        record(&mut tx, t, &row, &reading).await?;
    }
    let goal_id = row.goal_id.clone().unwrap_or_default();
    let open = goals::one(&mut *tx, t, &goal_id)
        .await?
        .is_some_and(|g| g.open());
    tx.commit().await?;
    if !open {
        let error = conflict("The goal is closed or its deadline has passed");
        return refuse(a, t, id, by.actor, (RefusalReason::GoalClosed, error)).await;
    }
    let step = StepTerms {
        goal: &goal_id,
        experiment: id,
        verb: PUBLISH_EXPERIMENT,
        amount_minor: goal.budget.step_minor,
        currency: &goal.budget.currency,
        approval_digest: by.approval,
    };
    let mut step = match budgets()?.step(a, t, step).await? {
        Admission::Open(step) => step,
        Admission::Refused(reason, error) => {
            return refuse(a, t, id, by.actor, (reason, error)).await;
        }
    };
    if !write(step.conn(), t, id, &goal, (&place, by.actor)).await? {
        // Dropping the step takes its reservation back.
        drop(step);
        let error = conflict("The shop's layout was changed since the experiment started");
        return refuse(a, t, id, by.actor, (RefusalReason::LayoutChanged, error)).await;
    }
    step.commit().await?;
    Ok(Published::Yes)
}

/// Writes the publication in the transaction of its reservation; false when the shop's layout setting changed.
async fn write(
    tx: &mut PgConnection,
    t: &str,
    id: &str,
    goal: &Goal,
    (place, actor): (&Place, &str),
) -> Result<bool> {
    store::lock_shop(tx, t).await?;
    let row = store::locked(tx, t, id).await?;
    let reading = read(tx, t, &row, place).await?;
    publishable(&reading)?;
    let before = layout(&mut *tx, t).await?;
    let after = reading.design.treatment.clone();
    let mut course = reading.course;
    if course.layout.as_ref() != Some(&before) || !replace_layout(tx, t, &before, &after).await? {
        return Ok(false);
    }
    let now = chrono::Utc::now();
    let until = (now + chrono::Duration::days(goal.watch_days)).to_rfc3339();
    course.refused = None;
    course.published = Some(Publication {
        before,
        after,
        at: now.to_rfc3339(),
        until: until.clone(),
        actor: actor.to_owned(),
    });
    store::save_course(tx, t, id, &course, Some(&until)).await?;
    decided(tx, t, id, "published", actor).await?;
    conclude(tx, t, id, place).await?;
    Ok(true)
}

/// Notes a decision on a final readout and tells the shop's subscribers.
pub async fn decided(
    tx: &mut PgConnection,
    t: &str,
    id: &str,
    decision: &str,
    actor: &str,
) -> Result<()> {
    let at = chrono::Utc::now().to_rfc3339();
    let note = json!({"decision":decision,"decidedAt":at,"decidedBy":actor});
    store::decide(tx, t, id, &note).await?;
    let event = ExperimentDecided {
        id,
        operation: DECIDE,
        decision,
        actor,
    };
    veyndo_core::events::emit(&mut *tx, t, &event).await
}

/// Keeps why a publication did not start; the result of the experiment stays what it is.
async fn refuse(
    a: &State,
    t: &str,
    id: &str,
    actor: &str,
    (reason, error): (RefusalReason, Error),
) -> Result<Published> {
    let mut tx = a.db.begin().await?;
    let row = store::locked(&mut tx, t, id).await?;
    let mut course = row.course()?;
    if course.published.is_none() {
        course.refused = Some(Refusal {
            reason,
            at: chrono::Utc::now().to_rfc3339(),
        });
        store::save_course(&mut tx, t, id, &course, None).await?;
        decided(&mut tx, t, id, "refused", actor).await?;
    }
    tx.commit().await?;
    Ok(Published::Refused(reason, error))
}
