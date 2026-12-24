//! How a stored proposal meets the shop as it is now. Every document it saves carries the version it started from;
//! what a person changed since is merged, and a place both sides changed waits for that person before anything runs.
use super::proposal_apply::admit_actor;
use crate::domain::proposal::{Proposal, Step};
use crate::domain::views::Evidence;
use crate::ports::WorkHost;
use crate::store::{history, tasks};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{merge as assign, view};
use veyndo_core::document_merge::{Decisions, Met};
use veyndo_core::{Error, Failure, RequestContext, Result, State, StatusCode, bad};
use veyndo_identity::permit;
use veyndo_marketing::domain::configuration_kinds::{configuration_right, document};
use veyndo_marketing::service::configuration_merge::{self, Proposed};

/// The key of the one app save a proposal may carry; a work step is named by its position.
pub const APP: &str = "app";
/// The native operation that saves a rule, flow, promotion or channel.
pub const DEFINITION: &str = "automation.save";

/// The arguments of a definition save as its schema requires them.
#[derive(Deserialize)]
struct Definition {
    kind: String,
    id: String,
    revision: i64,
    data: Value,
}
fn definition(step: &Step) -> Result<Option<(Definition, Value)>> {
    if step.name != DEFINITION {
        return Ok(None);
    }
    let args: Value = serde_json::from_str(&step.arguments_json)
        .map_err(|_| bad("Work arguments must be JSON"))?;
    let parts = serde_json::from_value(args.clone())
        .map_err(|_| bad("A definition save names its kind, ID, revision and data"))?;
    Ok(Some((parts, args)))
}

/// Recorded versions a proposal may have started from.
const RECENT: i32 = 31;

/// Keeps the version a definition step started from. A definition that changed while the proposal was written is
/// taken from its recorded history; without that version the step is refused instead of replacing newer work.
pub async fn start(a: &State, t: &str, step: &mut Step) -> Result<()> {
    step.base = None;
    let Some((parts, _)) = definition(step)? else {
        return Ok(());
    };
    let (revision, now) = configuration_merge::current(a, t, &parts.kind, &parts.id).await?;
    if parts.revision == revision {
        step.base = (revision > 0).then_some(now);
        return Ok(());
    }
    if parts.revision > revision || parts.revision == 0 {
        return Err(bad(format!(
            "The {} definition {} is at revision {revision}; read it before proposing a change",
            parts.kind, parts.id
        )));
    }
    let entity = document(&parts.kind)?.name();
    step.base = history::definition(a, t, entity, &parts.id, parts.revision, RECENT).await?;
    if step.base.is_none() {
        return Err(Failure::revision(
            revision,
            "Configuration changed while the proposal was prepared; ask again",
        ));
    }
    Ok(())
}

/// Merges every step of reviewed work into the current version of what it saves. Returns the steps to run, bound to
/// the versions they were merged into, and each document that changed since the review.
pub async fn settle<H: WorkHost>(
    host: &H,
    t: &str,
    h: &RequestContext,
    steps: &[Step],
    decisions: &Decisions,
) -> Result<(Vec<Step>, Vec<Met>)> {
    let a = host.models().core;
    let (mut settled, mut changed) = (Vec::with_capacity(steps.len()), vec![]);
    for (index, step) in steps.iter().enumerate() {
        let key = index.to_string();
        let decided = decisions.get(&key);
        let mut step = step.clone();
        let met = if let Some(change) = &step.binding {
            let (change, met) = host.review_change(t, change, h, decided).await?;
            step.arguments_json.clone_from(&change.arguments_json);
            step.binding = Some(change);
            Some(Met { key, ..met })
        } else if let Some((parts, mut args)) = definition(&step)? {
            permit(h, configuration_right(&parts.kind, false)?)?;
            let proposed = Proposed {
                kind: &parts.kind,
                id: &parts.id,
                revision: parts.revision,
                data: &parts.data,
                base: step.base.as_ref(),
            };
            let (met, now) = configuration_merge::merge(a, t, &key, &proposed, decided).await?;
            if met.revision != met.started {
                assign(
                    &mut args,
                    json!({"revision": met.revision, "data": met.document}),
                )?;
                step.arguments_json = args.to_string();
                step.base = Some(now);
            }
            Some(met)
        } else {
            None
        };
        changed.extend(met.filter(|met| met.revision != met.started));
        settled.push(step);
    }
    Ok((settled, changed))
}

/// Refuses work while a place both sides changed has no decision, naming every such document at once.
pub fn decided(changed: &[Met]) -> Result<()> {
    let open: Vec<Met> = changed.iter().filter(|met| met.open).cloned().collect();
    if open.is_empty() {
        Ok(())
    } else {
        Err(Error::merge(open))
    }
}

/// What a finished approval tells about documents a person had changed since the proposal.
pub fn merged(changed: Vec<Met>) -> Vec<Met> {
    changed
        .into_iter()
        .map(|met| Met {
            document: Value::Null,
            ..met
        })
        .collect()
}

/// The merge a person reviews before approving: every document of an open proposal that changed since, with the
/// merged result, the places both sides changed and the protected parts that stay. Nothing is written.
pub async fn review<H: WorkHost>(
    host: &H,
    t: &str,
    id: &str,
    h: &RequestContext,
    decisions: &Decisions,
) -> Result<Value> {
    let a = host.models().core;
    let mut tx = a.db.begin().await?;
    let task = tasks::lock(&mut tx, t, id).await?;
    tx.rollback().await?;
    let task = task.ok_or(Error(StatusCode::NOT_FOUND, "Task not found".into()))?;
    admit_actor(h, &task, &task.proposal, false)?;
    let saved: Evidence = view(&task.proposal);
    let proposal: Proposal =
        serde_json::from_value(saved.proposal).map_err(|_| bad("Invalid saved proposal"))?;
    let mut documents = vec![];
    if !task.applied {
        if let Some(change) = &proposal.app_action {
            let (_, met) = host.review_change(t, change, h, decisions.get(APP)).await?;
            documents.push(Met {
                key: APP.into(),
                ..met
            });
        }
        documents.extend(settle(host, t, h, &proposal.operations, decisions).await?.1);
    }
    Ok(json!({"taskId":id,"applied":task.applied,"documents":documents}))
}
