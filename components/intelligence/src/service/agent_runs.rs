//! Durable agent runs extend native tasks: admission with quota and replay detection, revision-bound status and explanation, pause, cancel and explicit resume. Leases fence checkpoints and publication, never approved writes.
use super::agent_controls::conversation_actor;
use super::development;
use super::models::choice;
use crate::domain::development::work;
use crate::domain::explanation::visible;
use crate::store::agent_runs::{self as store, NewRun, claim_conversation, project};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_cognition::inference::{InferenceError, budget};
use veyndo_core::admission::reserve_ai_attempt_tx;
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::model_contract::validate_native;
use veyndo_core::shop_scope::{channel as channel_id, header};
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict, hash, uid};
use veyndo_identity::{SCOPES, allowed, assistant_access, merchant};
use veyndo_shop::service::language::language_context;

/// The run a worker executes right now.
#[derive(Clone)]
pub struct Run {
    /// The run's shop.
    pub tenant: String,
    /// The task ID.
    pub id: String,
    /// The worker's lease on the task.
    pub lease: String,
    /// The saved presentation context.
    pub workspace: Value,
    /// Whether the run answers a conversation turn.
    pub conversation: bool,
}
tokio::task_local! {
    /// The run of the current worker task.
    pub static CURRENT: Run;
}
/// The ID of the run being executed, if any.
pub fn current_id() -> Option<String> {
    CURRENT.try_with(|r| r.id.clone()).ok()
}
/// The saved presentation context of the run being executed.
pub fn current_context() -> Value {
    CURRENT
        .try_with(|run| run.workspace.clone())
        .unwrap_or(Value::Null)
}

/// Checks a bounded presentation context; it never supplies identity, rights or trusted object facts.
pub fn normalize(value: &Value) -> Result<Value> {
    if value.is_null() {
        return Ok(Value::Null);
    }
    validate_native(&context_schema(), value)?;
    Ok(value.clone())
}
/// The Studio places a member can ask from; every route of the Studio registry is one of them.
const PLACES: &[&str] = &[
    "assistant",
    "workspace",
    "setup",
    "overview",
    "shopHealth",
    "knowledge",
    "agents",
    "commerce",
    "design",
    "productData",
    "products",
    "imports",
    "orders",
    "payments",
    "agentPayments",
    "modularCommerce",
    "savedViews",
    "customers",
    "personalAgents",
    "b2b",
    "b2bQuotes",
    "pos",
    "storyfronts",
    "channels",
    "automation",
    "apps",
    "developers",
    "environments",
    "users",
    "mandates",
];
/// The schema of the presentation context saved with a run.
pub fn context_schema() -> Value {
    json!({"type":"object","additionalProperties":false,"required":["view"],"properties":{
        "view":{"type":"string","enum":PLACES},
        "selected":{"type":"object","additionalProperties":false,"required":["kind","id"],"properties":{"kind":{"type":"string","enum":["product","order","customer","company","app","page","flow"]},"id":{"type":"string","minLength":1,"maxLength":160}}}
    }})
}
/// The run operations.
pub const CAPABILITIES: &[(&str, &str)] = &[
    (
        "merchant.run.create",
        "Queue a durable native planning task; no automatic business writes",
    ),
    (
        "merchant.run.status",
        "Read a saved run and completed proposal with current rights",
    ),
    (
        "merchant.run.explain",
        "Read why a saved run acted: rationale and source references of each tool call, proposal, twin simulation and applied change",
    ),
    (
        "merchant.run.pause",
        "Pause a saved run with its expected revision; a running step finishes and is saved first",
    ),
    (
        "merchant.run.cancel",
        "Cancel a saved run with its expected revision",
    ),
    (
        "merchant.run.resume",
        "Explicitly resume a paused, failed or ambiguous run from completed checkpoints",
    ),
    (
        development::DEVELOP,
        "Approve the development work a run's verdict proposed: the same run builds a reviewable version in a private workspace, without staging or release",
    ),
];
/// The input schema of a run operation.
pub fn schema(name: &str) -> Option<Value> {
    if name == development::DEVELOP {
        return Some(development::schema());
    }
    CAPABILITIES.iter().any(|(n,_)|*n==name).then(||json!({"type":"object","properties":{"requestId":{"type":"string","minLength":1,"maxLength":64},"id":{"type":"string","maxLength":64},"revision":{"type":"integer","minimum":1},"approve":{"type":"boolean"},"instruction":{"type":"string","minLength":1,"maxLength":4000},"inference":{"type":"object","properties":{"provider":{"type":"string","enum":["platform","ollama","openai","anthropic"]},"model":{"type":["string","null"],"maxLength":128}},"required":["provider"],"additionalProperties":false},"workspaceContext":context_schema()},"required":if name=="merchant.run.create" {vec!["instruction"]}else if ["merchant.run.status","merchant.run.explain"].contains(&name) {vec!["id"]}else{vec!["id","revision","approve"]},"additionalProperties":false}))
}
/// Queues a run after admission: shop agents live, request ID replay, backlog, conversation turn and the shared AI quota.
pub async fn enqueue(
    a: &State,
    h: &RequestContext,
    mut request: Value,
    conversation: Option<&str>,
) -> Result<Value> {
    assistant_access(h)?;
    let t = merchant(h)?;
    let mut admission = RunAdmission {
        workspace_context: normalize(request.get("workspaceContext").unwrap_or(&Value::Null))?,
        agent_id: h.principal.agent_key.clone(),
        inference: None,
    };
    let requested = choice(&request)?;
    if h.principal.agent_key.is_some() {
        admission.inference = Some(json!(
            budget::choice(Some(&a.db), requested.as_ref())
                .await
                .map_err(|e| Error::from(InferenceError::Admission(e)))?
        ));
    }
    merge(&mut request, admission)?;
    let input: RunRequest = view(&request);
    let instruction = input
        .instruction
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 4000)
        .ok_or(bad("Instruction must contain 1..4000 characters"))?;
    if request.to_string().len() > 32768 || h.principal.app.is_some() {
        return Err(bad("Invalid durable agent request"));
    }
    let actor = header(h, "x-rac-user").ok_or(bad("Agent actor required"))?;
    let credential = header(h, "authorization")
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(hash);
    if actor != "bootstrap" && credential.is_none() {
        return Err(bad("Current credential required"));
    }
    let id = uid();
    let scopes = SCOPES
        .iter()
        .filter(|s| allowed(h, s))
        .copied()
        .collect::<Vec<_>>();
    // Quota shares the live shop across sandboxes. One admitted native transaction
    // commits both quota and work without acquiring a second pooler backend.
    let mut tx = a.db.begin_privileged().await?;
    let stopped: bool = veyndo_core::store::tenants::agents_stopped_locked(&mut *tx, &t).await?;
    if stopped {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Shop agents are stopped by an administrator".into(),
        ));
    }
    if !h.principal.personal_session && actor != "bootstrap" && h.principal.agent_key.is_none() {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Use a dedicated agent key with explicit budgets".into(),
        ));
    }
    store::lock_shop(&mut *tx, &t).await?;
    let request_key = request_key(&request)?;
    let mut fingerprint_input = vec![
        input.instruction.clone(),
        input.inference,
        input.locale,
        input.channel,
        input.requested_conversation,
        input.workspace_context,
    ];
    if input.scenario.is_object() {
        fingerprint_input.push(input.scenario);
    }
    let fingerprint_input = json!(fingerprint_input);
    let fingerprint = hash(&fingerprint_input.to_string());
    if let Some(key) = request_key
        && let Some(existing) =
            store::replay(&mut *tx, &t, actor, key, h.principal.agent_key.as_deref()).await?
    {
        if existing.run_fingerprint.as_deref() != Some(&fingerprint) {
            return Err(conflict(
                "Agent request ID was already used with different input",
            ));
        }
        let admitted = &existing.run_scopes;
        if admitted
            .as_array()
            .is_none_or(|s| s.iter().any(|s| s.as_str().is_none_or(|s| !allowed(h, s))))
        {
            return Err(Error(
                StatusCode::FORBIDDEN,
                "Saved request evidence requires its original permissions".into(),
            ));
        }
        return Ok(project(&existing));
    }
    let count = store::backlog(&mut *tx, &t).await?;
    if count >= 20 {
        return Err(Error(
            StatusCode::TOO_MANY_REQUESTS,
            "Agent backlog limit reached; finish or cancel a saved run".into(),
        ));
    }
    if input.new_conversation == Some(true)
        && let Some(c) = conversation
    {
        let title = instruction.chars().take(70).collect::<String>();
        let owner = conversation_actor(h);
        store::create_conversation(&mut *tx, &t, c, &title, owner.as_deref()).await?;
    }
    if let Some(c) = conversation {
        let free = store::conversation_free(&mut *tx, &t, c).await?;
        if !free {
            return Err(conflict(
                "A saved turn is already active in this conversation",
            ));
        }
        store::message(&mut *tx, &t, c, "user", instruction, &json!({"runId":id})).await?;
    }
    // Only new work consumes the shared budget. Replays above remain recoverable at the daily limit.
    if !super::scenarios::pays_per_call(&request) {
        reserve_ai_attempt_tx(a, &t, &mut tx).await?;
    }
    store::insert(
        &mut *tx,
        &t,
        NewRun {
            id: &id,
            request: &request,
            actor,
            scopes: &json!(scopes),
            credential: credential.as_deref(),
            personal: h.principal.personal_session,
            conversation,
            key: request_key,
            fingerprint: &fingerprint,
        },
    )
    .await?;
    if let Some(c) = conversation {
        store::take_turn(&mut *tx, &t, c, &id).await?;
    }
    tx.commit().await?;
    store::notify_ready(&a.db).await?;
    Ok(
        json!({"taskId":id,"agentId":h.principal.agent_key,"state":"queued","revision":1,"approvalRequired":true,"conversationId":conversation}),
    )
}

/// The caller's replay key: absent, or 1..64 ASCII letters, digits, `-` or `_`.
fn request_key(request: &Value) -> Result<Option<&str>> {
    request
        .get("requestId")
        .filter(|v| !v.is_null())
        .map(|v| {
            v.as_str()
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= 64
                        && s.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                })
                .ok_or(bad("Invalid agent request ID"))
        })
        .transpose()
}

/// A durable run request as it is stored and fingerprinted.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RunRequest {
    instruction: Value,
    inference: Value,
    locale: Value,
    channel: Value,
    requested_conversation: Value,
    workspace_context: Value,
    scenario: Value,
    #[serde(deserialize_with = "lenient")]
    new_conversation: Option<bool>,
    #[serde(deserialize_with = "lenient")]
    agent_id: Option<String>,
}

/// What admission adds to a run request: its normalized context, the admitting agent and the budgeted model.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RunAdmission {
    workspace_context: Value,
    agent_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    inference: Option<Value>,
}

/// The input of a run operation: create, status, pause, cancel or resume.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RunOperation {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    approve: Option<bool>,
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
    instruction: Value,
    request_id: Value,
    workspace_context: Value,
}

/// Reads, pauses, cancels or explicitly resumes a saved run with current rights and revision.
pub async fn operate(a: &State, h: &RequestContext, name: &str, v: &Value) -> Result<Value> {
    if name == development::DEVELOP {
        return development::approve(a, h, v).await;
    }
    let schema = schema(name).ok_or(bad("Unknown agent run operation"))?;
    validate_native(&schema, v)?;
    assistant_access(h)?;
    let t = merchant(h)?;
    let input: RunOperation = view(v);
    if name == "merchant.run.create" {
        return enqueue(a,h,json!({"instruction":input.instruction,"inference":v.get("inference"),"locale":language_context(a,h).await?.0,"channel":channel_id(h),"requestId":input.request_id,"workspaceContext":input.workspace_context}),None).await;
    }
    let read_only = matches!(name, "merchant.run.status" | "merchant.run.explain");
    // Resume charges the shared live-shop budget in the same transaction.
    // Status/explain read without row locks so an active fenced commit cannot stall them.
    let mut tx = if name == "merchant.run.resume" {
        a.db.begin_privileged().await?
    } else {
        a.db.begin().await?
    };
    if !read_only {
        store::lock_shop(&mut *tx, &t).await?;
    }
    let run_id = input.id.as_deref().ok_or(bad("Agent run ID required"))?;
    let row = if read_only {
        store::get(&mut *tx, &t, run_id).await?
    } else {
        store::locked(&mut *tx, &t, run_id).await?
    }
    .ok_or(Error(StatusCode::NOT_FOUND, "Agent run not found".into()))?;
    let actor = row.run_actor.clone();
    let request: RunRequest = view(&row.run_request);
    if !h.principal.personal_session
        && actor != "bootstrap"
        && (h.principal.agent_key.is_none()
            || request.agent_id.as_deref() != h.principal.agent_key.as_deref())
    {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Run belongs to another agent identity".into(),
        ));
    }
    if header(h, "x-rac-user") != Some(actor.as_str())
        && !(name == "merchant.run.cancel"
            && h.principal.personal_session
            && header(h, "x-rac-role") == Some("owner"))
    {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Only the original run actor may access its continuation".into(),
        ));
    }
    let scopes = &row.run_scopes;
    if name != "merchant.run.cancel"
        && scopes
            .as_array()
            .is_none_or(|s| s.iter().any(|s| s.as_str().is_none_or(|s| !allowed(h, s))))
    {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Run evidence requires its original permissions".into(),
        ));
    }
    let state = row.run_state.clone();
    let revision = row.run_revision;
    if name == "merchant.run.status" {
        let mut value = project(&row);
        if state == "running"
            && row.conversation_id.is_some()
            && h.principal.agent_key.is_none()
            && let Some(views) = row.run_checkpoint.get("app-views")
        {
            merge(&mut value, json!({ "appViews": views.clone() }))?;
        }
        return Ok(value);
    }
    if name == "merchant.run.explain" {
        return Ok(explained(&row, |scope| allowed(h, scope)));
    }
    if input.approve != Some(true) || input.revision != Some(revision) {
        return Err(conflict(
            "Explicit approval and current run revision required",
        ));
    }
    if name == "merchant.run.pause" {
        let state = store::request_pause(&mut tx, &t, &row.id)
            .await?
            .ok_or(conflict("Only a queued or running run can be paused"))?;
        tx.commit().await?;
        return Ok(
            json!({"taskId":row.id,"state":state,"pauseRequested":state=="running","revision":revision+1,"approvalRequired":true}),
        );
    }
    let next = if name == "merchant.run.cancel" {
        if state == "ready" || state == "cancelled" {
            return Err(conflict(
                "Completed run cannot be cancelled; its proposal still needs approval",
            ));
        }
        "cancelled"
    } else {
        if !["paused", "failed", "uncertain"].contains(&state.as_str()) {
            return Err(conflict("Only a stopped run can be explicitly resumed"));
        }
        let stopped: bool = veyndo_core::store::tenants::agents_stopped(&mut *tx, &t).await?;
        if stopped {
            return Err(Error(
                StatusCode::FORBIDDEN,
                "Shop agents are stopped by an administrator".into(),
            ));
        }
        // A pause interrupted no call: the attempt it was admitted with is still running. A development run and a
        // simulated business reserve each of their model calls themselves.
        if state != "paused"
            && work(&row.run_request).is_none()
            && !super::scenarios::pays_per_call(&row.run_request)
        {
            reserve_ai_attempt_tx(a, &t, &mut tx).await?;
        }
        "queued"
    };
    if next == "queued"
        && let Some(c) = &row.conversation_id
    {
        claim_conversation(&mut tx, &t, c, &row.id).await?;
    }
    if next == "queued" && row.run_personal != h.principal.personal_session {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Use the original personal or integration credential kind to continue".into(),
        ));
    }
    let credential = header(h, "authorization")
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(hash);
    if actor != "bootstrap" && credential.is_none() {
        return Err(bad("Current run credential required"));
    }
    store::transition(
        &mut tx,
        &t,
        &row.id,
        next,
        credential.as_deref(),
        h.principal.personal_session,
    )
    .await?;
    if next == "cancelled" {
        store::release_turn(&mut *tx, &t, row.conversation_id.as_deref(), &row.id).await?;
    }
    tx.commit().await?;
    Ok(json!({"taskId":row.id,"state":next,"revision":revision+1,"approvalRequired":true}))
}
/// Stops an own run in whatever state it is and answers the state it ends in. A run saves its progress several
/// times a second, so stopping names no revision: it is wanted whatever the run did last.
pub async fn stop(a: &State, h: &RequestContext, id: &str) -> Result<String> {
    assistant_access(h)?;
    let t = merchant(h)?;
    let mut tx = a.db.begin().await?;
    store::lock_shop(&mut *tx, &t).await?;
    let row = store::locked(&mut *tx, &t, id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Agent run not found".into()))?;
    if header(h, "x-rac-user") != Some(row.run_actor.as_str()) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Only the original run actor may stop it".into(),
        ));
    }
    if ["ready", "cancelled"].contains(&row.run_state.as_str()) {
        return Ok(row.run_state);
    }
    let credential = header(h, "authorization")
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(hash);
    store::transition(
        &mut tx,
        &t,
        id,
        "cancelled",
        credential.as_deref(),
        h.principal.personal_session,
    )
    .await?;
    store::release_turn(&mut *tx, &t, row.conversation_id.as_deref(), id).await?;
    tx.commit().await?;
    Ok("cancelled".into())
}
/// The stored explanation and twin result of a run, with only the source references the reader's current rights cover.
fn explained(row: &store::TaskRun, allowed: impl Fn(&str) -> bool) -> Value {
    let evidence = view::<Explained>(&row.proposal);
    json!({
        "taskId": row.id,
        "state": row.run_state,
        "applied": row.applied,
        "explanation": if evidence.explanation.is_null() { Value::Null } else { visible(&evidence.explanation, allowed) },
        "simulation": evidence.simulation,
    })
}

/// The explanation parts of saved run evidence.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Explained {
    explanation: Value,
    simulation: Value,
}

/// Compatibility wait is only a transport: dropping it never deletes the persisted run.
pub async fn wait(a: &State, h: &RequestContext, id: &str) -> Result<Value> {
    let start = std::time::Instant::now();
    loop {
        let value = operate(a, h, "merchant.run.status", &json!({"id":id})).await?;
        if ![Some("queued"), Some("running")].contains(&view::<RunStatus>(&value).state.as_deref())
            || start.elapsed().as_secs() >= 185
        {
            return Ok(value);
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
}

/// The caller's latest run in a conversation.
pub async fn conversation_run(a: &State, h: &RequestContext, conversation: &str) -> Result<Value> {
    let t = merchant(h)?;
    let id = store::latest_in_conversation(
        &a.db,
        &t,
        conversation,
        header(h, "x-rac-user"),
        h.principal.personal_session,
        h.principal.agent_key.as_deref(),
    )
    .await?;
    match id {
        Some(id) => operate(a, h, "merchant.run.status", &json!({"id":id})).await,
        None => Ok(Value::Null),
    }
}

/// The state of a saved run.
#[derive(Deserialize, Default)]
#[serde(default)]
struct RunStatus {
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
}

#[cfg(test)]
mod tests {
    #[test]
    fn run_schema_keeps_workspace_context_among_its_properties() {
        for name in [
            "merchant.run.create",
            "merchant.run.status",
            "merchant.run.cancel",
        ] {
            let schema = super::schema(name).unwrap();
            let properties = schema["properties"].as_object().unwrap();
            let mut keys = properties.keys().map(String::as_str).collect::<Vec<_>>();
            keys.sort_unstable();
            assert_eq!(
                keys,
                [
                    "approve",
                    "id",
                    "inference",
                    "instruction",
                    "requestId",
                    "revision",
                    "workspaceContext"
                ]
            );
            assert_eq!(properties["workspaceContext"], super::context_schema());
        }
    }
    use super::*;
    #[test]
    fn run_operations_have_closed_schemas() {
        assert_eq!(
            schema("merchant.run.create").unwrap()["required"],
            json!(["instruction"])
        );
        assert_eq!(
            schema("merchant.run.cancel").unwrap()["required"],
            json!(["id", "revision", "approve"])
        );
        assert_eq!(
            schema("merchant.run.pause").unwrap()["required"],
            json!(["id", "revision", "approve"])
        );
        assert!(schema("merchant.run.other").is_none());
        assert!(current_id().is_none());
        assert!(current_context().is_null());
    }
    #[test]
    fn setup_is_bounded_presentation_context() {
        let setup = json!({"view":"setup"});
        assert_eq!(normalize(&setup).unwrap(), setup);
        assert!(normalize(&json!({"view":"setup","tenant":"another-shop"})).is_err());
        assert!(normalize(&json!({"view":"unknown"})).is_err());
    }
}
