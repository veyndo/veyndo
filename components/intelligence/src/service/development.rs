//! Development work a verdict proposed, as part of the run that proposed it: a merchant approves it at the run's
//! revision, the run worker builds under the run's lease, and the outcome stays with the run. Shop stop, pause, cancel
//! and resume are those of every run; the daily AI limit is charged by the builder for each model call.
use super::agent_runs::{CURRENT, Run};
use super::run_journal::{authorize, load, save};
use crate::domain::development::{self, ATTEMPTS, Attempt, Finished, Outcome, RESULT, Work};
use crate::ports::DevelopmentHost;
use crate::store::{agent_runs as store, work_tasks as tasks};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;
use veyndo_cognition::inference::Choice;
use veyndo_cognition::inference::meter::metered;
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::model_contract::validate_native;
use veyndo_core::shop_scope::header;
use veyndo_core::store::environments::{live_parent, owned_stage};
use veyndo_core::store::tenants::agents_stopped_locked;
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict, hash};
use veyndo_identity::{allowed, assistant_access, merchant, permit};

/// Approves the development work of a run.
pub const DEVELOP: &str = "merchant.run.develop";
/// How often a building run renews its lease, and so the longest a cancelled run keeps building.
const BEAT: Duration = Duration::from_secs(5);

/// The input schema of the approval.
pub fn schema() -> Value {
    json!({"type":"object","properties":{
        "id":{"type":"string","minLength":1,"maxLength":64},
        "revision":{"type":"integer","minimum":1},
        "approve":{"type":"boolean","enum":[true]},
        "environment":{"type":["string","null"],"maxLength":64}
    },"required":["id","revision","approve"],"additionalProperties":false})
}
/// The approval of a run's development work.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Approval {
    #[serde(deserialize_with = "lenient")]
    id: String,
    #[serde(deserialize_with = "lenient")]
    revision: i64,
    #[serde(deserialize_with = "lenient")]
    environment: Option<String>,
}
fn forbidden(message: &str) -> Error {
    Error(StatusCode::FORBIDDEN, message.into())
}

/// Personal approval of exactly the work the saved verdict proposes; it queues the same run again.
pub async fn approve(a: &State, h: &RequestContext, v: &Value) -> Result<Value> {
    validate_native(&schema(), v)?;
    assistant_access(h)?;
    permit(h, "developer.manage")?;
    let actor = header(h, "x-rac-user").unwrap_or_default();
    if !h.principal.personal_session && actor != "bootstrap" {
        return Err(forbidden("Personal approval required for development work"));
    }
    let t = merchant(h)?;
    let input: Approval = view(v);
    let id = input.id.as_str();
    let mut tx = a.db.begin().await?;
    let row = store::get(&mut *tx, &t, id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Agent run not found".into()))?;
    tx.commit().await?;
    if row.run_actor != actor {
        return Err(forbidden("Only the original actor may approve this work"));
    }
    let covered = row.run_scopes.as_array().is_some_and(|scopes| {
        scopes
            .iter()
            .all(|scope| scope.as_str().is_some_and(|scope| allowed(h, scope)))
    });
    if !covered {
        return Err(forbidden(
            "Current permissions no longer cover the reviewed work",
        ));
    }
    if development::work(&row.run_request).is_some() {
        if !["queued", "running"].contains(&row.run_state.as_str()) {
            return Err(conflict(
                "Development of this run was already approved; continue or cancel the run",
            ));
        }
        return Ok(
            json!({"taskId":id,"state":row.run_state,"revision":row.run_revision,"replayed":true}),
        );
    }
    if row.run_state != "ready" || row.applied || input.revision != row.run_revision {
        return Err(conflict(
            "Explicit approval and current run revision required",
        ));
    }
    let (app, brief) = development::proposed(&row.proposal)?;
    // The stop switch and the workspace belong to the live shop, outside of a private workspace's own data.
    let mut tx = a.db.begin_privileged().await?;
    if agents_stopped_locked(&mut *tx, &t).await? {
        return Err(forbidden("Shop agents are stopped by an administrator"));
    }
    let own = live_parent(&mut tx, &t).await?;
    let environment = input
        .environment
        .or_else(|| own.is_some().then(|| t.clone()))
        .filter(|e| workspace_id(e))
        .ok_or(bad(
            "Choose the private workspace the extension is built in",
        ))?;
    let live = own.unwrap_or_else(|| t.clone());
    owned_stage(&mut *tx, &live, &environment).await?;
    if tasks::lock_revision(&mut tx, &t, id).await? != row.run_revision {
        return Err(conflict(
            "Work changed while checking approval; reload its current state",
        ));
    }
    if let Some(conversation) = &row.conversation_id {
        store::claim_conversation(&mut tx, &t, conversation, id).await?;
    }
    let work = Work {
        app,
        brief,
        environment,
        live,
        approved_at: store::now(&mut *tx).await?,
    };
    let mut request = row.run_request.clone();
    merge(
        &mut request,
        json!({"development": work, "history": Value::Null}),
    )?;
    let credential = header(h, "authorization")
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(hash);
    tasks::queue_execution(
        &mut tx,
        &t,
        id,
        &request,
        credential,
        h.principal.personal_session,
    )
    .await?;
    tx.commit().await?;
    store::notify_ready(&a.db).await?;
    Ok(json!({"taskId":id,"state":"queued","revision":row.run_revision+1,"replayed":false}))
}
/// Whether a value can be the ID of a workspace.
fn workspace_id(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn lease(run: &Run) -> store::Lease<'_> {
    store::Lease {
        tenant: &run.tenant,
        id: &run.id,
        lease: &run.lease,
    }
}
/// Ends when the run no longer holds its lease: it was cancelled, or the shop stopped its agents.
async fn lost(a: &State, run: &Run) -> Error {
    loop {
        tokio::time::sleep(BEAT).await;
        match store::extend(a, lease(run)).await {
            Ok(true) => {}
            Ok(false) => return conflict("Agent run cancelled or lease lost"),
            // A database that does not answer for a moment does not end paid work; the lease outlives it.
            Err(error) => tracing::warn!(status = error.0.as_u16(), "development lease renewal"),
        }
    }
}
/// Builds the approved work of the current run and keeps how it ended.
pub async fn execute<H: DevelopmentHost>(
    host: &H,
    t: &str,
    id: &str,
    h: &RequestContext,
    request: &Value,
) -> Result<Value> {
    let a = host.models().core;
    let work = development::work(request).ok_or(bad("Invalid approved development work"))?;
    let choice = super::models::choice(request)?;
    let run = CURRENT
        .try_with(Clone::clone)
        .map_err(|_| bad("Development requires its native worker"))?;
    authorize(host).await?;
    permit(h, "developer.manage")?;
    let outcome = match load(host, RESULT).await? {
        Some(saved) => {
            development::finished(&json!({ RESULT: saved }))
                .ok_or(conflict("Invalid saved development outcome"))?
                .outcome
        }
        None => {
            let finished = build(host, h, &run, &work, choice.as_ref()).await?;
            save(host, RESULT, &json!(finished)).await?;
            finished.outcome
        }
    };
    // A pause requested while the build ran takes effect here; the saved outcome is not built twice.
    authorize(host).await?;
    let built = matches!(outcome, Outcome::Build { .. });
    store::complete_development(a, lease(&run), built).await?;
    Ok(json!({"taskId":id,"tenant":t,"applied":built}))
}
/// One attempt. A build that an interrupted attempt saved is taken over instead of being paid for again.
async fn build<H: DevelopmentHost>(
    host: &H,
    h: &RequestContext,
    run: &Run,
    work: &Work,
    choice: Option<&Choice>,
) -> Result<Finished> {
    let a = host.models().core;
    if let Some(outcome) = host.developed(work).await? {
        return Ok(Finished {
            outcome,
            cost: Default::default(),
        });
    }
    let mut attempts = match load(host, ATTEMPTS).await? {
        Some(saved) => development::attempts(&json!({ ATTEMPTS: saved })),
        None => vec![],
    };
    store::pending(a, lease(run), RESULT).await?;
    let (ended, cost) = metered(async {
        tokio::select! {
            ended = host.develop(h, &run.id, work, choice) => Ok(ended),
            error = lost(a, run) => Err(error),
        }
    })
    .await;
    match ended {
        Ok(Ok(outcome)) => Ok(Finished { outcome, cost }),
        Ok(Err(error)) => {
            // The attempt ended for certain, so the run fails and does not stay uncertain.
            attempts.push(Attempt {
                status: error.0.as_u16(),
                cost,
            });
            save(host, ATTEMPTS, &json!(attempts)).await?;
            Err(error)
        }
        Err(stopped) => {
            attempts.push(Attempt {
                status: stopped.0.as_u16(),
                cost,
            });
            let resting = store::Resting {
                tenant: &run.tenant,
                id: &run.id,
                state: "cancelled",
            };
            let mut tx = a.db.begin().await?;
            store::annotate(&mut tx, resting, ATTEMPTS, &json!(attempts)).await?;
            tx.commit().await?;
            Err(stopped)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_approval_names_its_run_revision_and_consent() {
        let schema = schema();
        assert!(validate_native(&schema, &json!({"id":"r","revision":2,"approve":true})).is_ok());
        for refused in [
            json!({"id":"r","revision":2}),
            json!({"id":"r","revision":2,"approve":false}),
            json!({"id":"r","approve":true}),
            json!({"id":"r","revision":2,"approve":true,"brief":"something else"}),
        ] {
            assert!(validate_native(&schema, &refused).is_err(), "{refused}");
        }
        assert!(workspace_id("0b0f7c5e-3a51-4d0f-9f0a-0a4ac5d2a1b0"));
        assert!(!workspace_id("a stage"));
    }
}
