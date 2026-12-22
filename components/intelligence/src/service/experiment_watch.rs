//! The worker of experiments: it ends runs at their fixed end, stops a run whose limit broke, decides settled readouts and watches published layouts. Every step repeats the state check in its own transaction, so a restart or a second worker changes nothing.
use crate::domain::experiment_outcome::{Verdict, Watched};
use crate::domain::goal::checks;
use crate::service::autonomy_revert::restore_layout;
use crate::service::experiment_publication::{Published, Publisher, decided, publish};
use crate::service::experiment_report::{Place, broken, conclude, enforce, read, record};
use crate::store::experiment_figures::{Orders, figures};
use crate::store::experiments::{self as store, Due, Work};
use crate::store::personalization::layout;
use crate::types::events::ExperimentChanged;
use serde::Deserialize;
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use veyndo_core::document::view;
use veyndo_core::{Result, State};
use veyndo_runtime::tenant_scope::{Scope, scoped};

static LAST: AtomicU64 = AtomicU64::new(0);
const ACTOR: &str = "experiment-autopilot";

/// Worker lane step, at most every 30 seconds per process.
pub async fn once(a: &State) -> Result<bool> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let last = LAST.load(Ordering::Relaxed);
    if now < last + 30
        || LAST
            .compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed)
            .is_err()
    {
        return Ok(false);
    }
    // The limits are judged also in a round that could not end a run.
    let mut worked = match finish(a).await {
        Ok(finished) => finished,
        Err(e) => {
            tracing::warn!(status = e.0.as_u16(), "experiments not finished");
            false
        }
    };
    // A limit is judged before a readout is decided: a run that broke one is never published.
    for work in [Work::Limits, Work::Decision, Work::Watch] {
        // Every round reaches every experiment, page by page: none waits behind others that stay due.
        let mut after = Due::default();
        loop {
            let page = store::due(&a.db, work, &after).await?;
            for due in &page {
                worked |= in_shop(a, due, work).await;
            }
            match page.into_iter().nth(store::PAGE - 1) {
                Some(last) => after = last,
                None => break,
            }
        }
    }
    Ok(worked)
}

/// Ends every automated run whose time is over, in one transaction with the events that tell so.
async fn finish(a: &State) -> Result<bool> {
    let mut tx = a.db.begin().await?;
    let finished = store::complete_due(&mut *tx).await?;
    for due in &finished {
        let event = ExperimentChanged {
            id: &due.id,
            operation: "knowledge.experiment.finish",
            actor: ACTOR,
        };
        veyndo_core::events::emit(&mut *tx, &due.tenant, &event).await?;
    }
    tx.commit().await?;
    Ok(!finished.is_empty())
}

/// Runs one step in the scope of its shop; the failure of one experiment does not hold up the others.
async fn in_shop(a: &State, due: &Due, work: Work) -> bool {
    let step = async {
        match work {
            Work::Limits => guard(a, due).await,
            Work::Decision => decide(a, due).await,
            Work::Watch => watch(a, due).await,
        }
    };
    match scoped(Scope::Tenant(due.tenant.clone()), step).await {
        Ok(worked) => worked,
        Err(e) => {
            tracing::warn!(tenant = %due.tenant, experiment = %due.id, ?work, status = e.0.as_u16(), "experiment step failed");
            false
        }
    }
}

/// Stops an experiment whose tested layout broke a limit of its goal.
async fn guard(a: &State, due: &Due) -> Result<bool> {
    let t = due.tenant.as_str();
    let place = Place::of(a, t).await?;
    let mut tx = a.db.begin().await?;
    let row = store::locked(&mut tx, t, &due.id).await?;
    let reading = read(&mut tx, t, &row, &place).await?;
    let stopped = enforce(&mut tx, t, &row, &reading, (&place, ACTOR)).await?;
    tx.commit().await?;
    Ok(stopped.is_some())
}

/// Whether a final readout carries a decision.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Decision {
    decision: Value,
}

/// Decides a settled experiment once: a proved layout is published if the merchant approved that, everything else is kept.
async fn decide(a: &State, due: &Due) -> Result<bool> {
    let (t, id) = (due.tenant.as_str(), due.id.as_str());
    let place = Place::of(a, t).await?;
    let mut tx = a.db.begin().await?;
    let row = store::locked(&mut tx, t, id).await?;
    let kept = row.final_report.as_ref().map(view::<Decision>);
    if kept.is_some_and(|kept| !kept.decision.is_null()) {
        return Ok(false);
    }
    let reading = read(&mut tx, t, &row, &place).await?;
    if enforce(&mut tx, t, &row, &reading, (&place, ACTOR))
        .await?
        .is_some()
    {
        tx.commit().await?;
        return Ok(true);
    }
    let Ok(outcome) = reading.outcome else {
        return Ok(false);
    };
    if row.final_report.is_none() {
        record(&mut tx, t, &row, &reading).await?;
    }
    let apply = reading.design.automation.apply
        && reading.goal.is_some()
        && outcome.result == Verdict::Improved;
    if !apply {
        decided(&mut tx, t, id, "kept", ACTOR).await?;
    }
    tx.commit().await?;
    if apply {
        let by = Publisher {
            actor: ACTOR,
            approval: None,
        };
        if let Published::Refused(reason, _) = publish(a, t, id, &by).await? {
            tracing::info!(tenant = %t, experiment = %id, ?reason, "experiment publication refused");
        }
    }
    Ok(true)
}

/// Checks the limits of a published layout against every order of its channel since then.
///
/// A broken limit restores the setting before. A shop that carries another layout by now was changed by a person: that
/// ends the watch and stays as it is.
async fn watch(a: &State, due: &Due) -> Result<bool> {
    let (t, id) = (due.tenant.as_str(), due.id.as_str());
    let place = Place::of(a, t).await?;
    let mut tx = a.db.begin().await?;
    store::lock_shop(&mut tx, t).await?;
    let row = store::locked(&mut tx, t, id).await?;
    let mut course = row.course()?;
    let reading = read(&mut tx, t, &row, &place).await?;
    let (Some(goal), Some(published)) = (&reading.goal, course.published.clone()) else {
        return Ok(false);
    };
    if course.watched.is_some() {
        return Ok(false);
    }
    let currency = &goal.budget.currency;
    let costs = place.costs(currency);
    let orders = Orders::Channel {
        channel: &goal.channel,
        since: &published.at,
    };
    let [_, seen] = figures(&mut *tx, t, orders, &place.basis(currency, &costs)).await?;
    let check = broken(&checks(&goal.limits, goal.budget.step_minor, &seen, None));
    let changed_since = layout(&mut *tx, t).await? != published.after;
    if check.is_none() && !changed_since && !row.watch_over {
        return Ok(false);
    }
    let restored =
        check.is_some() && !changed_since && restore_layout(&mut tx, t, &published).await?;
    course.watched = Some(Watched {
        at: chrono::Utc::now().to_rfc3339(),
        check,
        restored,
        changed_since,
    });
    store::save_course(&mut tx, t, id, &course, None).await?;
    let decision = if restored { "restored" } else { "watched" };
    decided(&mut tx, t, id, decision, ACTOR).await?;
    conclude(&mut tx, t, id, &place).await?;
    tx.commit().await?;
    Ok(true)
}
