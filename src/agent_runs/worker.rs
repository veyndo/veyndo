//! The run worker executes claimed runs over the server's tools; claims, recovery and failure records live in the intelligence component.
use super::{CURRENT, Run, authority, scenarios, work_plan};
use crate::foundation::App;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::Value;
use sqlx::Row;
use tracing::Instrument;
use veyndo_core::Error;
use veyndo_core::Result;
use veyndo_core::document::{lenient, view};
use veyndo_core::uid;
use veyndo_intelligence::store::agent_runs as store;
/// The stored run request fields the worker dispatches on.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RunRequest {
    workspace_context: Value,
    scenario: Value,
    execution: Value,
    #[serde(deserialize_with = "lenient")]
    instruction: Option<String>,
    #[serde(deserialize_with = "lenient")]
    history: Option<String>,
    #[serde(deserialize_with = "lenient")]
    locale: Option<String>,
}

/// A stored request may resume only the exact reviewed steps. A malformed
/// execution must never be treated as a fresh model instruction.
fn verify_dispatch(fields: &RunRequest, evidence: &Value) -> Result<()> {
    if fields.execution.is_null() && (fields.scenario.is_object() || fields.scenario.is_null()) {
        return Ok(());
    }
    if fields.scenario.is_null()
        && fields
            .execution
            .as_array()
            .is_some_and(|steps| !steps.is_empty() && steps.len() <= 12)
        && evidence.pointer("/proposal/operations") == Some(&fields.execution)
    {
        return Ok(());
    }
    Err(veyndo_core::conflict(
        "Saved run and reviewed operations disagree",
    ))
}

pub(crate) async fn once(a: &App) -> Result<bool> {
    // A dead worker can be resumed safely between calls; an in-flight provider result is ambiguous.
    store::recover(a).await?;
    let lease = uid();
    let Some(row) = store::claim(a, &lease).await? else {
        return Ok(false);
    };
    let t: String = row.get("tenant");
    let id: String = row.get("id");
    let request: Value = row.get("run_request");
    let fields: RunRequest = view(&request);
    let trace: String = row.get("run_trace");
    let result = veyndo::trace::scoped(
        trace.clone(),
        async {
            let mut h = authority::headers(a, &row).await?;
            verify_dispatch(&fields, &row.get::<Value, _>("proposal"))?;
            let model_authority = super::controls::model_authority(&h);
            let scope = if h.principal.personal_session {
                veyndo::tenant_scope::Scope::Personal {
                    tenant: t.clone(),
                    actor: row.get("run_actor"),
                }
            } else {
                veyndo::tenant_scope::Scope::Actor {
                    tenant: t.clone(),
                    actor: row.get("run_actor"),
                }
            };
            let run = Run {
                tenant: t.clone(),
                id: id.clone(),
                lease: lease.clone(),
                workspace: fields.workspace_context.clone(),
                conversation: row.get::<Option<String>, _>("conversation_id").is_some(),
            };
            veyndo::tenant_scope::scoped(
                scope,
                veyndo::inference::budget::scoped(
                    model_authority,
                    CURRENT.scope(run, async {
                        // An agent may resume on a stage with a narrower live parent.
                        // Resolve its current installation from the shop, never run input.
                        let snapshot = crate::performance::access_snapshot::load(
                            a,
                            None,
                            &t,
                            crate::marketing::channel_id(&h),
                        )
                        .await?;
                        if !snapshot.exists || snapshot.status.as_deref() != Some("active") {
                            return Err(veyndo_core::conflict("Saved shop is unavailable"));
                        }
                        h.access = Some(snapshot);
                        let project = crate::project::active_project(&h)?;
                        let modules = &project.selected.modules;
                        let managed = fields.execution.as_array().is_some_and(|steps| {
                            steps
                                .iter()
                                .any(|step| step.get("binding").is_some_and(|v| !v.is_null()))
                        });
                        if !modules.contains("intelligence")
                            || (fields.execution.is_array() && !modules.contains("studio"))
                            || (managed && !modules.contains("apps"))
                        {
                            return Err(veyndo_core::conflict("Agent work is no longer installed"));
                        }
                        if fields.scenario.is_object() {
                            return Box::pin(scenarios::execute(a, &t, &id, &h, &request)).await;
                        }
                        if fields.execution.is_array() {
                            return Box::pin(work_plan::execute(a, &t, &id, &h, &request)).await;
                        }
                        let choice = veyndo_intelligence::service::models::choice(&request)?;
                        let turn = veyndo_intelligence::service::planner::Turn {
                            instruction: fields.instruction.as_deref().unwrap_or(""),
                            choice: choice.as_ref(),
                            history: fields.history.as_deref().unwrap_or(""),
                            locale: fields.locale.as_deref().unwrap_or("en-GB"),
                        };
                        tokio::time::timeout(
                            std::time::Duration::from_secs(190),
                            Box::pin(veyndo_intelligence::service::planner::plan_with(
                                &crate::agent_host::Host(a),
                                &t,
                                turn,
                                &h,
                            )),
                        )
                        .await
                        .unwrap_or_else(|_| {
                            Err(Error(
                                StatusCode::GATEWAY_TIMEOUT,
                                "Model turn timed out".into(),
                            ))
                        })
                    }),
                ),
            )
            .await
        }
        .instrument(tracing::info_span!("agent_run",trace_id=%trace,task_id=%id)),
    )
    .await;
    if let Err(error) = result {
        let run = store::Lease {
            tenant: &t,
            id: &id,
            lease: &lease,
        };
        store::fail(a, run, &error).await?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::{RunRequest, verify_dispatch};
    use serde_json::json;
    #[test]
    fn only_the_reviewed_steps_can_resume() {
        let mut fields = RunRequest {
            execution: json!([{"name":"first"}]),
            ..Default::default()
        };
        let evidence = json!({"proposal":{"operations":fields.execution}});
        assert!(verify_dispatch(&fields, &evidence).is_ok());
        fields.execution = json!([{"name":"other"}]);
        assert!(verify_dispatch(&fields, &evidence).is_err());
        fields.execution = json!("malformed");
        assert!(verify_dispatch(&fields, &evidence).is_err());
    }
}
