//! Durable agent runs in storage: the caller projection, the conversation turn fence, publication under the run lease and the checkpoint journal.
use crate::domain::development;
use crate::domain::run_result::shown;
use crate::types::events::RunChanged;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::postgres::PgRow;
use sqlx::{PgConnection, PgExecutor, Postgres, Row, Transaction};
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::{Error, Result, State, StatusCode, conflict};
use veyndo_identity::store::agent_authority::SAVED;

/// The lease a worker holds on one running task.
#[derive(Clone, Copy)]
pub struct Lease<'a> {
    pub tenant: &'a str,
    pub id: &'a str,
    pub lease: &'a str,
}

/// Share one conversation turn fence between explicit continuation and approved work.
pub async fn claim_conversation(
    tx: &mut Transaction<'_, Postgres>,
    t: &str,
    conversation: &str,
    task: &str,
) -> Result<()> {
    let row = sqlx::query!(
        r#"SELECT turn_owner,(turn_until IS NULL OR turn_until<now()) AS "available!" FROM conversations WHERE tenant=$1 AND id=$2 FOR UPDATE"#,
        t,
        conversation
    )
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(conflict("Conversation unavailable"))?;
    let busy = sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM tasks WHERE tenant=$1 AND conversation_id=$2 AND id<>$3 AND run_state IN ('queued','running','paused','uncertain')) AS "busy!""#,
        t,
        conversation,
        task
    )
    .fetch_one(&mut **tx)
    .await?;
    if busy || (row.turn_owner.as_deref() != Some(task) && !row.available) {
        return Err(conflict("A newer conversation turn is active"));
    }
    take_turn(&mut **tx, t, conversation, task).await
}

/// Gives the conversation turn to the task until it is released.
pub async fn take_turn(
    e: impl PgExecutor<'_>,
    t: &str,
    conversation: &str,
    task: &str,
) -> Result<()> {
    sqlx::query!(
        "UPDATE conversations SET turn_owner=$3,turn_until='infinity' WHERE tenant=$1 AND id=$2",
        t,
        conversation,
        task
    )
    .execute(e)
    .await?;
    Ok(())
}

/// Releases the conversation turn if the task still holds it.
pub async fn release_turn(
    e: impl PgExecutor<'_>,
    t: &str,
    conversation: Option<&str>,
    task: &str,
) -> Result<()> {
    sqlx::query!(
        "UPDATE conversations SET turn_owner=NULL,turn_until=NULL WHERE tenant=$1 AND id=$2 AND turn_owner=$3",
        t,
        conversation,
        task
    )
    .execute(e)
    .await?;
    Ok(())
}

/// Appends a message to a conversation.
pub async fn message(
    e: impl PgExecutor<'_>,
    t: &str,
    conversation: &str,
    role: &str,
    content: &str,
    data: &Value,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO chat_messages(tenant,conversation_id,role,content,data) VALUES($1,$2,$3,$4,$5)",
        t,
        conversation,
        role,
        content,
        data
    )
    .execute(e)
    .await?;
    Ok(())
}

/// A saved run as its owner and the caller projection read it.
pub struct TaskRun {
    pub id: String,
    pub proposal: Value,
    pub applied: bool,
    pub run_state: String,
    pub run_request: Value,
    pub run_actor: String,
    pub run_fingerprint: Option<String>,
    pub run_scopes: Value,
    pub run_personal: bool,
    pub run_checkpoint: Value,
    pub run_revision: i64,
    /// A pause was asked for and the worker has not reached its next checkpoint yet.
    pub run_pause: bool,
    pub run_error: Option<Value>,
    pub conversation_id: Option<String>,
    pub updated_text: String,
}

/// Serializes run admission and continuation within a shop.
pub async fn lock_shop(e: impl PgExecutor<'_>, t: &str) -> Result<()> {
    sqlx::query!("SELECT pg_advisory_xact_lock(hashtextextended($1,2))", t)
        .execute(e)
        .await?;
    Ok(())
}

/// The run an actor already started with this request ID under this agent identity.
pub async fn replay(
    e: impl PgExecutor<'_>,
    t: &str,
    actor: &str,
    key: &str,
    agent: Option<&str>,
) -> Result<Option<TaskRun>> {
    Ok(sqlx::query_as!(
        TaskRun,
        r#"SELECT id,proposal,applied,run_state AS "run_state!",run_request AS "run_request!",run_actor AS "run_actor!",run_fingerprint,run_scopes AS "run_scopes!",run_personal,run_checkpoint,run_revision,run_pause,run_error,conversation_id,run_updated::text AS "updated_text!" FROM tasks WHERE tenant=$1 AND run_actor=$2 AND run_key=$3 AND (run_request->>'agentId') IS NOT DISTINCT FROM $4"#,
        t,
        actor,
        key,
        agent
    )
    .fetch_optional(e)
    .await?)
}

/// A saved run without locking it (status and explain reads).
pub async fn get(e: impl PgExecutor<'_>, t: &str, id: &str) -> Result<Option<TaskRun>> {
    Ok(sqlx::query_as!(
        TaskRun,
        r#"SELECT id,proposal,applied,run_state AS "run_state!",run_request AS "run_request!",run_actor AS "run_actor!",run_fingerprint,run_scopes AS "run_scopes!",run_personal,run_checkpoint,run_revision,run_pause,run_error,conversation_id,run_updated::text AS "updated_text!" FROM tasks WHERE tenant=$1 AND id=$2 AND run_state IS NOT NULL"#,
        t,
        id
    )
    .fetch_optional(e)
    .await?)
}

/// A saved run, row-locked for a state change.
pub async fn locked(e: impl PgExecutor<'_>, t: &str, id: &str) -> Result<Option<TaskRun>> {
    Ok(sqlx::query_as!(
        TaskRun,
        r#"SELECT id,proposal,applied,run_state AS "run_state!",run_request AS "run_request!",run_actor AS "run_actor!",run_fingerprint,run_scopes AS "run_scopes!",run_personal,run_checkpoint,run_revision,run_pause,run_error,conversation_id,run_updated::text AS "updated_text!" FROM tasks WHERE tenant=$1 AND id=$2 AND run_state IS NOT NULL FOR UPDATE"#,
        t,
        id
    )
    .fetch_optional(e)
    .await?)
}

/// Runs of the shop that still occupy the backlog.
pub async fn backlog(e: impl PgExecutor<'_>, t: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM tasks WHERE tenant=$1 AND run_state IN ('queued','running','paused','uncertain')"#,
        t
    )
    .fetch_one(e)
    .await?)
}

/// Starts a conversation.
pub async fn create_conversation(
    e: impl PgExecutor<'_>,
    t: &str,
    id: &str,
    title: &str,
    owner: Option<&str>,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO conversations(tenant,id,title,owner_id) VALUES($1,$2,$3,$4)",
        t,
        id,
        title,
        owner
    )
    .execute(e)
    .await?;
    Ok(())
}

/// Whether the conversation has no active turn and no active run, row-locked.
pub async fn conversation_free(
    e: impl PgExecutor<'_>,
    t: &str,
    conversation: &str,
) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM conversations WHERE tenant=$1 AND id=$2 AND (turn_until IS NULL OR turn_until<now()) AND NOT EXISTS(SELECT 1 FROM tasks WHERE tenant=$1 AND conversation_id=$2 AND run_state IN ('queued','running','paused','uncertain'))) AS "free!" FOR UPDATE"#,
        t,
        conversation
    )
    .fetch_one(e)
    .await?)
}

/// A run as admission stores it.
pub struct NewRun<'a> {
    pub id: &'a str,
    pub request: &'a Value,
    pub actor: &'a str,
    pub scopes: &'a Value,
    pub credential: Option<&'a str>,
    pub personal: bool,
    pub conversation: Option<&'a str>,
    pub key: Option<&'a str>,
    pub fingerprint: &'a str,
}

/// Queues a new run.
pub async fn insert(e: impl PgExecutor<'_>, t: &str, run: NewRun<'_>) -> Result<()> {
    sqlx::query!(
        "INSERT INTO tasks(tenant,id,proposal,run_state,run_request,run_actor,run_scopes,run_credential,run_personal,conversation_id,run_key,run_fingerprint) VALUES($1,$2,'{}','queued',$3,$4,$5,$6,$7,$8,$9,$10)",
        t,
        run.id,
        run.request,
        run.actor,
        run.scopes,
        run.credential,
        run.personal,
        run.conversation,
        run.key,
        run.fingerprint
    )
    .execute(e)
    .await?;
    Ok(())
}

/// Wakes the workers.
pub async fn notify_ready(e: impl PgExecutor<'_>) -> Result<()> {
    sqlx::query!("SELECT pg_notify('veyndo_work_ready','')")
        .execute(e)
        .await?;
    Ok(())
}

/// Moves a run to `state` (queued or cancelled) under the current credential, due now, together with its translation jobs.
pub async fn transition(
    tx: &mut PgConnection,
    t: &str,
    id: &str,
    state: &str,
    credential: Option<&str>,
    personal: bool,
) -> Result<()> {
    sqlx::query!(
        "UPDATE tasks SET run_state=$3,run_error=NULL,run_pending=NULL,run_lease=NULL,run_until=NULL,run_credential=$4,run_personal=$5,run_revision=run_revision+1,run_updated=now() WHERE tenant=$1 AND id=$2",
        t,
        id,
        state,
        credential,
        personal
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE tasks SET run_after=CASE WHEN run_request ? 'development' THEN 'infinity'::timestamptz ELSE now() END WHERE tenant=$1 AND id=$2",
        t,
        id
    )
    .execute(&mut *tx)
    .await?;
    veyndo_catalog::store::translation_runs::requeue_task_jobs(
        &mut *tx,
        t,
        id,
        if state == "cancelled" {
            "cancelled"
        } else {
            "queued"
        },
    )
    .await?;
    Ok(())
}

/// Asks a queued or running run to pause: a queued run stops at once, a running one at its next
/// checkpoint. Returns the state after the request, or `None` when the run is already stopped.
pub async fn request_pause(tx: &mut PgConnection, t: &str, id: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        r#"UPDATE tasks SET run_state=CASE run_state WHEN 'queued' THEN 'paused' ELSE run_state END,run_pause=(run_state='running'),run_revision=run_revision+1,run_updated=now() WHERE tenant=$1 AND id=$2 AND run_state IN ('queued','running') RETURNING run_state AS "state!""#,
        t,
        id
    )
    .fetch_optional(&mut *tx)
    .await?)
}

/// Parks a running task whose pause was requested. A step whose outcome is still pending keeps the
/// task running until its result is saved, so nothing already paid for is lost or repeated.
pub async fn pause(a: &State, r: Lease<'_>) -> Result<bool> {
    Ok(sqlx::query!(
        "UPDATE tasks SET run_state='paused',run_pause=false,run_lease=NULL,run_until=NULL,run_revision=run_revision+1,run_updated=now() WHERE tenant=$1 AND id=$2 AND run_lease=$3 AND run_state='running' AND run_until>now() AND run_pause AND run_pending IS NULL",
        r.tenant,
        r.id,
        r.lease
    )
    .execute(&a.db)
    .await?
    .rows_affected()
        == 1)
}

/// The caller's latest run in a conversation; personal sessions see runs of every agent identity.
pub async fn latest_in_conversation(
    e: impl PgExecutor<'_>,
    t: &str,
    conversation: &str,
    actor: Option<&str>,
    personal: bool,
    agent: Option<&str>,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM tasks WHERE tenant=$1 AND conversation_id=$2 AND run_actor=$3 AND ($4::boolean OR (run_request->>'agentId') IS NOT DISTINCT FROM $5) ORDER BY created_at DESC LIMIT 1",
        t,
        conversation,
        actor,
        personal,
        agent
    )
    .fetch_optional(e)
    .await?)
}
/// The fields of a run request the caller projection shows.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ProjectedRequest {
    #[serde(deserialize_with = "lenient")]
    execution: Option<Vec<Value>>,
    channel: Value,
    agent_id: Value,
}

/// The name and label of one planned operation.
#[derive(Deserialize, Default)]
#[serde(default)]
struct PlanStep {
    name: Value,
    label: Value,
}

/// The scenario progress saved in a run checkpoint.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ScenarioCheckpoint {
    #[serde(rename = "scenario-state", deserialize_with = "lenient")]
    scenario_state: ScenarioSteps,
    #[serde(rename = "scenario-year", deserialize_with = "lenient")]
    scenario_year: ScenarioYear,
}

/// How far a simulated year is.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ScenarioYear {
    progress: Value,
}

/// The steps of a scenario run.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ScenarioSteps {
    steps: Value,
    /// The step under way; a simulated business saves it before the step begins.
    active: Value,
}

impl ScenarioSteps {
    /// The steps to show. The shop may have carried out a step that was under way when the run ended or
    /// broke off, so it is part of the record.
    fn shown(self, over: bool) -> Value {
        match (self.steps, self.active) {
            (Value::Array(mut steps), active @ Value::Object(_)) if over => {
                steps.push(active);
                Value::Array(steps)
            }
            (steps, _) => steps,
        }
    }
}

/// What a caller may see of a run; checkpoints and credentials stay inside.
pub fn project(row: &TaskRun) -> Value {
    let state = &row.run_state;
    let cp = &row.run_checkpoint;
    let request = &row.run_request;
    let asked = view::<ProjectedRequest>(request);
    let execution=asked.execution.as_ref().map(|plan|json!({"total":plan.len(),"completed":cp.as_object().map_or(0,|o|o.keys().filter(|k|k.starts_with("operation-")).count()),"steps":plan.iter().enumerate().map(|(n,s)|{let s=view::<PlanStep>(s);json!({"name":s.name,"label":s.label,"completed":cp.get(format!("operation-{n}")).is_some(),"translationJobId":cp.get(format!("translation-{n}"))})}).collect::<Vec<_>>()}));
    let steps = cp
        .as_object()
        .map_or(0, |o| o.keys().filter(|k| k.starts_with("model-")).count());
    // A scenario request is an object; any other shape has no place for the steps and is not shown.
    let scenario = request.get("scenario").and_then(|s| {
        let mut result = s.clone();
        let saved = view::<ScenarioCheckpoint>(cp);
        let over = !["queued", "running"].contains(&state.as_str());
        merge(
            &mut result,
            json!({ "steps": saved.scenario_state.shown(over), "progress": saved.scenario_year.progress }),
        )
        .ok()?;
        Some(result)
    });
    json!({"taskId":row.id,"agentId":asked.agent_id,"channel":asked.channel,"state":state,"pauseRequested":state=="running"&&row.run_pause,"revision":row.run_revision,"completedModelSteps":steps,"scenario":scenario,"execution":execution,"error":row.run_error,"conversationId":row.conversation_id,"approvalRequired":!row.applied,"preview":if state=="ready" {shown(&row.proposal)}else{Value::Null},"development":development::progress(request,cp),"cost":development::spent(&row.proposal,cp),"updatedAt":row.updated_text})
}

/// The published evidence of an agent run.
#[derive(Deserialize, Default)]
#[serde(default)]
struct RunEvidence {
    #[serde(deserialize_with = "lenient")]
    proposal: ProposalSummary,
}

/// The summary of a proposal.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ProposalSummary {
    #[serde(deserialize_with = "lenient")]
    summary: Option<String>,
}

/// Publishes the finished proposal while the lease is still held, and releases the conversation turn.
pub async fn publish(a: &State, t: &str, id: &str, evidence: &Value, lease: &str) -> Result<()> {
    let mut tx = a.db.begin().await?;
    let row = sqlx::query!(
        "UPDATE tasks SET proposal=$1,run_state='ready',run_pending=NULL,run_lease=NULL,run_until=NULL,run_revision=run_revision+1,run_updated=now() WHERE tenant=$2 AND id=$3 AND run_state='running' AND run_lease=$4 AND run_until>now() RETURNING conversation_id",
        evidence,
        t,
        id,
        lease
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(conflict("Agent run cancelled or lease lost"))?;
    if let Some(c) = row.conversation_id {
        release_turn(&mut *tx, t, Some(&c), id).await?;
        let data = json!({"taskId":id,"preview":shown(evidence),"approvalRequired":true});
        let summary = view::<RunEvidence>(evidence).proposal.summary;
        message(
            &mut *tx,
            t,
            &c,
            "assistant",
            summary.as_deref().unwrap_or(""),
            &data,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// One saved checkpoint of a running task.
pub async fn load(a: &State, r: Lease<'_>, key: &str) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar!(
        "SELECT run_checkpoint->$4 FROM tasks WHERE tenant=$1 AND id=$2 AND run_lease=$3 AND run_state='running' AND run_until>now()",
        r.tenant,
        r.id,
        r.lease,
        key
    )
    .fetch_optional(&a.db)
    .await?
    .flatten())
}

/// Saves a checkpoint and extends the lease; a lost lease is a conflict.
pub async fn save(a: &State, r: Lease<'_>, key: &str, value: &Value) -> Result<()> {
    let changed = sqlx::query!(
        "UPDATE tasks SET run_checkpoint=jsonb_set(run_checkpoint,ARRAY[$4],$5,true),run_pending=NULL,run_revision=run_revision+1,run_updated=now(),run_until=now()+interval '240 seconds' WHERE tenant=$1 AND id=$2 AND run_lease=$3 AND run_state='running' AND run_until>now()",
        r.tenant,
        r.id,
        r.lease,
        key,
        value
    )
    .execute(&a.db)
    .await?
    .rows_affected();
    if changed != 1 {
        return Err(conflict("Agent run cancelled or lease lost"));
    }
    Ok(())
}

/// Notes a checkpoint of the running task beside its pending call, whose outcome stays as open as it is.
pub async fn note(a: &State, r: Lease<'_>, key: &str, value: &Value) -> Result<()> {
    sqlx::query!(
        "UPDATE tasks SET run_checkpoint=jsonb_set(run_checkpoint,ARRAY[$4],$5,true) WHERE tenant=$1 AND id=$2 AND run_lease=$3 AND run_state='running'",
        r.tenant,
        r.id,
        r.lease,
        key,
        value
    )
    .execute(&a.db)
    .await?;
    Ok(())
}

/// Marks an inference call as pending before the provider is called, so an ambiguous outcome stays visible.
pub async fn pending(a: &State, r: Lease<'_>, key: &str) -> Result<()> {
    let changed = sqlx::query!(
        "UPDATE tasks SET run_pending=$4,run_updated=now(),run_until=now()+interval '240 seconds' WHERE tenant=$1 AND id=$2 AND run_lease=$3 AND run_state='running' AND run_until>now()",
        r.tenant,
        r.id,
        r.lease,
        key
    )
    .execute(&a.db)
    .await?
    .rows_affected();
    if changed != 1 {
        return Err(conflict("Agent lease lost before inference"));
    }
    Ok(())
}

/// Requeues expired runs, or parks them when a pause was requested; a run with a pending provider call becomes uncertain instead, since its outcome is unknown.
pub async fn recover(a: &State) -> Result<()> {
    sqlx::query!("UPDATE tasks SET run_state=CASE WHEN run_pending IS NOT NULL THEN 'uncertain' WHEN run_pause THEN 'paused' ELSE 'queued' END,run_pause=false,run_error=CASE WHEN run_pending IS NULL THEN NULL ELSE jsonb_build_object('code',CASE WHEN run_request ? 'execution' THEN 'agent_work_interrupted' WHEN run_request ? 'development' THEN 'agent_development_interrupted' ELSE 'agent_model_interrupted' END,'retryable',false) END,run_lease=NULL,run_until=NULL,run_revision=run_revision+1,run_updated=now() WHERE (tenant,id) IN (SELECT tenant,id FROM tasks WHERE run_state='running' AND run_until<now() AND public.veyndo_shop_open(tenant) ORDER BY run_updated LIMIT 20 FOR UPDATE SKIP LOCKED)").execute(&a.db).await?;
    Ok(())
}
/// Claims the next queued run under a new lease: one ordinary run or two scenario runs per shop at a time, and one
/// simulated year in the whole installation, so that together they never ask for more than one connection.
/// A queued development run is due at once, although its `run_after` never comes: a worker of the previous
/// release goes by that column alone and would plan the need again instead of building.
pub async fn claim(a: &State, lease: &str) -> Result<Option<PgRow>> {
    let mut tx = a.db.begin().await?;
    // dynamic SQL: agent_authority::headers reads the row and names the columns it needs.
    let row=sqlx::query(sqlx::AssertSqlSafe(format!("SELECT {SAVED},id,run_trace,conversation_id FROM tasks r WHERE run_state='queued' AND (run_after<=now() OR run_request ? 'development') AND NOT EXISTS(SELECT 1 FROM tasks active WHERE active.tenant=r.tenant AND active.run_state='running' AND active.run_until>now() AND NOT(active.run_request ? 'scenario')) AND (SELECT count(*) FROM tasks active WHERE active.tenant=r.tenant AND active.run_state='running' AND active.run_until>now()) < CASE WHEN r.run_request ? 'scenario' THEN 2 ELSE 1 END AND NOT(coalesce(r.run_request->'scenario'->>'kind','')='year' AND EXISTS(SELECT 1 FROM tasks active WHERE active.run_state='running' AND active.run_until>now() AND active.run_request->'scenario'->>'kind'='year')) AND public.veyndo_shop_open(r.tenant) ORDER BY run_updated,tenant,id FOR UPDATE SKIP LOCKED LIMIT 1"))).fetch_optional(&mut *tx).await?;
    let Some(row) = row else { return Ok(None) };
    let t: String = row.get("tenant");
    let id: String = row.get("id");
    // Serialize tenant admission across replicas, then recheck the running count.
    let admitted = sqlx::query_scalar!(
        r#"SELECT pg_try_advisory_xact_lock(hashtextextended($1,2)) AS "admitted!""#,
        t
    )
    .fetch_one(&mut *tx)
    .await?;
    if !admitted {
        return Ok(None);
    };
    let kind = view::<RunKind>(&row.get::<Value, _>("run_request"));
    let is_scenario = kind.scenario.is_object();
    let is_year = view::<ScenarioKind>(&kind.scenario).kind.as_deref() == Some("year");
    if is_year && super::simulated_year::another_works(&mut tx).await? {
        return Ok(None);
    }
    let busy = sqlx::query_scalar!(
        r#"SELECT count(*) >= $2 OR coalesce(bool_or(NOT(run_request ? 'scenario')),false) AS "busy!" FROM tasks WHERE tenant=$1 AND run_state='running' AND run_until>now()"#,
        t,
        if is_scenario { 2_i64 } else { 1_i64 }
    )
    .fetch_one(&mut *tx)
    .await?;
    if busy {
        return Ok(None);
    };
    sqlx::query!("UPDATE tasks SET run_state='running',run_pause=false,run_checkpoint=run_checkpoint-'app-views',run_lease=$3,run_until=now()+interval '240 seconds',run_revision=run_revision+1,run_updated=now() WHERE tenant=$1 AND id=$2",
        t, id, lease).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Some(row))
}
/// Whether a run request is a scenario run.
#[derive(Deserialize, Default)]
#[serde(default)]
struct RunKind {
    scenario: Value,
}
/// What a scenario plays; a group of customers names nothing.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ScenarioKind {
    #[serde(deserialize_with = "lenient")]
    kind: Option<String>,
}

/// The problem code a failed run records.
fn problem_code(error: &Error) -> &'static str {
    match error.0 {
        StatusCode::FORBIDDEN => "agent_authority_changed",
        StatusCode::TOO_MANY_REQUESTS => "agent_capacity_busy",
        _ => "agent_step_failed",
    }
}

/// The actor-private problem a failed run records; outbox projections carry IDs and states only.
pub fn problem(error: &Error) -> Value {
    let code = problem_code(error);
    json!({"code":code,"status":error.0.as_u16(),"detail":error.1.chars().take(500).collect::<String>()})
}
/// Stops a failed run under its lease, tells its conversation and releases a finished turn.
pub async fn fail(a: &State, r: Lease<'_>, error: &Error) -> Result<()> {
    let problem = problem(error);
    let mut tx = a.db.begin().await?;
    let stopped = sqlx::query!(
        r#"UPDATE tasks SET run_state=CASE WHEN run_pending IS NOT NULL THEN 'uncertain' ELSE 'failed' END,run_error=$4,run_lease=NULL,run_until=NULL,run_revision=run_revision+1,run_updated=now() WHERE tenant=$1 AND id=$2 AND run_lease=$3 AND run_state='running' AND run_until>now() RETURNING conversation_id,run_state AS "run_state!""#,
        r.tenant,
        r.id,
        r.lease,
        &problem
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(stopped) = stopped
        && let Some(c) = stopped.conversation_id
    {
        let state = stopped.run_state;
        let data = json!({"error":true,"runId":r.id,"runState":state,"code":problem_code(error),"providerUnavailable":error.0==StatusCode::BAD_GATEWAY});
        let detail = error.1.chars().take(500).collect::<String>();
        message(&mut *tx, r.tenant, &c, "assistant", &detail, &data).await?;
        if state == "failed" {
            release_turn(&mut *tx, r.tenant, Some(&c), r.id).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// The running task under this lease, row-locked inside a commerce transaction; the lease must hold at statement time.
pub async fn running_locked(tx: &mut PgConnection, r: Lease<'_>) -> Result<Option<PgRow>> {
    // dynamic SQL: agent_authority::headers_on reads the row and names the columns it needs.
    Ok(sqlx::query(sqlx::AssertSqlSafe(format!("SELECT {SAVED} FROM tasks WHERE tenant=$1 AND id=$2 AND run_state='running' AND run_lease=$3 AND run_until>statement_timestamp() FOR UPDATE")))
        .bind(r.tenant).bind(r.id).bind(r.lease).fetch_optional(tx).await?)
}

/// The running task under this lease.
pub async fn running(a: &State, r: Lease<'_>) -> Result<Option<PgRow>> {
    // dynamic SQL: agent_authority::headers reads the row and names the columns it needs.
    Ok(sqlx::query(sqlx::AssertSqlSafe(format!("SELECT {SAVED},run_pause,run_checkpoint FROM tasks WHERE tenant=$1 AND id=$2 AND run_state='running' AND run_lease=$3 AND run_until>now()")))
        .bind(r.tenant).bind(r.id).bind(r.lease).fetch_optional(&a.db).await?)
}

/// The transaction's `rac.system` setting.
pub async fn system_setting(tx: &mut PgConnection) -> Result<String> {
    Ok(
        sqlx::query_scalar!(r#"SELECT current_setting('rac.system',true) AS "setting!""#)
            .fetch_one(tx)
            .await?,
    )
}

/// Sets the transaction's `rac.system` setting.
pub async fn set_system_setting(tx: &mut PgConnection, value: &str) -> Result<()> {
    sqlx::query_scalar!("SELECT set_config('rac.system',$1,true)", value)
        .fetch_one(tx)
        .await?;
    Ok(())
}

/// Whether the task's lease still holds at statement time.
pub async fn lease_current(tx: &mut PgConnection, t: &str, id: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT run_until>statement_timestamp() AS "current!" FROM tasks WHERE tenant=$1 AND id=$2"#,
        t,
        id
    )
    .fetch_one(tx)
    .await?)
}

/// Marks a scenario step as pending under the run lease; false when the lease is lost.
pub async fn step_pending(a: &State, r: Lease<'_>, step: &str) -> Result<bool> {
    Ok(sqlx::query!("UPDATE tasks SET run_pending=$4 WHERE tenant=$1 AND id=$2 AND run_state='running' AND run_lease=$3 AND run_until>now()",
        r.tenant, r.id, r.lease, step).execute(&a.db).await?.rows_affected() == 1)
}

/// Completes a scenario run with its report as applied evidence under the lease; false when the lease is lost.
pub async fn complete_scenario(a: &State, r: Lease<'_>, report: &Value) -> Result<bool> {
    Ok(sqlx::query!("UPDATE tasks SET proposal=$4,applied=true,run_state='ready',run_pending=NULL,run_lease=NULL,run_until=NULL,run_revision=run_revision+1,run_updated=now() WHERE tenant=$1 AND id=$2 AND run_state='running' AND run_lease=$3 AND run_until>now()",
        r.tenant, r.id, r.lease, report).execute(&a.db).await?.rows_affected() == 1)
}

/// The database time, as approvals and saved builds are compared by it.
pub async fn now(e: impl PgExecutor<'_>) -> Result<String> {
    Ok(sqlx::query_scalar!(r#"SELECT now()::text AS "now!""#)
        .fetch_one(e)
        .await?)
}

/// Keeps the lease of a running task while one long call works; false when it was cancelled, stopped or lost.
pub async fn extend(a: &State, r: Lease<'_>) -> Result<bool> {
    Ok(sqlx::query!("UPDATE tasks SET run_until=now()+interval '240 seconds' WHERE tenant=$1 AND id=$2 AND run_state='running' AND run_lease=$3 AND run_until>now()",
        r.tenant, r.id, r.lease).execute(&a.db).await?.rows_affected() == 1)
}

/// Completes a development run under its lease and releases its conversation turn. Only a build counts as applied work.
pub async fn complete_development(a: &State, r: Lease<'_>, built: bool) -> Result<()> {
    let mut tx = a.db.begin().await?;
    let conversation = sqlx::query_scalar!("UPDATE tasks SET applied=$4,run_state='ready',run_pending=NULL,run_lease=NULL,run_until=NULL,run_revision=run_revision+1,run_updated=now() WHERE tenant=$1 AND id=$2 AND run_state='running' AND run_lease=$3 AND run_until>now() RETURNING conversation_id",
        r.tenant, r.id, r.lease, built)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(conflict("Agent run cancelled or lease lost"))?;
    release_turn(&mut *tx, r.tenant, conversation.as_deref(), r.id).await?;
    tx.commit().await?;
    Ok(())
}

/// A run that no worker holds, in the state its reader saw.
#[derive(Clone, Copy)]
pub struct Resting<'a> {
    pub tenant: &'a str,
    pub id: &'a str,
    pub state: &'a str,
}
/// Adds a note to a run that rests in this state and asks for its experience once more: the change of state announced
/// itself before the note was known. A run that moved on meanwhile keeps its own record.
pub async fn annotate(
    tx: &mut PgConnection,
    Resting {
        tenant: t,
        id,
        state,
    }: Resting<'_>,
    key: &str,
    value: &Value,
) -> Result<()> {
    let revision = sqlx::query_scalar!(
        "UPDATE tasks SET run_checkpoint=jsonb_set(run_checkpoint,ARRAY[$4],$5,true) WHERE tenant=$1 AND id=$2 AND run_state=$3 AND run_lease IS NULL RETURNING run_revision",
        t,
        id,
        state,
        key,
        value
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(revision) = revision {
        let changed = RunChanged {
            task_id: id,
            state,
            revision,
        };
        veyndo_core::events::emit(&mut *tx, t, &changed).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_that_ended_shows_the_step_that_was_under_way() {
        let run = |state: &str, active: Value| TaskRun {
            id: "r".into(),
            proposal: Value::Null,
            applied: false,
            run_state: state.into(),
            run_request: json!({"scenario":{"kind":"business"}}),
            run_actor: "a".into(),
            run_fingerprint: None,
            run_scopes: Value::Null,
            run_personal: true,
            run_checkpoint: json!({"scenario-state":{"steps":[{"index":0}],"active":active}}),
            run_revision: 1,
            run_pause: false,
            run_error: None,
            conversation_id: None,
            updated_text: String::new(),
        };
        let shown = |state, active| project(&run(state, active))["scenario"]["steps"].clone();
        let under_way = json!({"index":1,"result":"unknown"});
        for over in ["cancelled", "failed", "uncertain"] {
            assert_eq!(
                shown(over, under_way.clone()),
                json!([{"index":0}, under_way])
            );
        }
        assert_eq!(shown("running", under_way), json!([{"index":0}]));
        assert_eq!(shown("cancelled", Value::Null), json!([{"index":0}]));
    }
}
