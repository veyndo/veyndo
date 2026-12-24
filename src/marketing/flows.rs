//! Durable order-event flows: conditions, shop notes and AI proposals; no unapproved model mutations.
use super::execute_app_flow;
use crate::commerce;
use crate::foundation::App;
use crate::planner::plan_with;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::Value;
use serde_json::json;
use veyndo_core::Error;
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::document::view;
pub(crate) use veyndo_marketing::store::flow_projection::project as project_flows;
pub(crate) use veyndo_marketing::types::flow::{AppFlowAction, Flow};
use veyndo_orders::store::order_reads;
/// The saved flow job: its flow, the event it answers and the order it names, each as stored.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct JobDefinition {
    flow: Value,
    event: Value,
    order_id: Value,
}

/// The execution state of a delayed pipeline job.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Execution {
    finish_after_delay: Value,
}

pub(crate) async fn flow_once(a: &App) -> Result<bool> {
    let Some(job) = super::flow_jobs::claim(a).await? else {
        return Ok(false);
    };
    let (id, t, definition) = (job.id.as_str(), job.tenant.as_str(), &job.definition);
    let job_definition: JobDefinition = view(definition);
    let f: Flow = serde_json::from_value(job_definition.flow).map_err(|_| bad("Invalid flow"))?;
    let (settings, _) = commerce::config(a, t).await?;
    let instruction =
        super::flow_text::effective(&json!(f.instruction), &f.locale, &settings.main_locale)
            .to_string();
    let authorized = super::flow_access::headers(a, t, f.actor.as_deref())
        .await
        .is_ok();
    let result: Result<Value> = if !authorized {
        Err(Error(
            StatusCode::FORBIDDEN,
            "Flow owner lost access".into(),
        ))
    } else if f.action == "pipeline" {
        if view::<Execution>(&job.execution).finish_after_delay == true {
            Ok(json!({"completed":true}))
        } else {
            match super::pipeline_runtime::run(a, &job, &f).await {
                Ok(super::pipeline_runtime::Outcome::Finished(value)) => Ok(value),
                Ok(super::pipeline_runtime::Outcome::Deferred) => return Ok(true),
                Err(error) => Err(error),
            }
        }
    } else if f.action == "work_proposal" {
        match f.work_template.as_ref() {
            Some(template) => {
                veyndo_studio::service::flow_templates::prepare(
                    &crate::agent_host::Host(a),
                    (t, id),
                    &f,
                    template,
                    definition,
                )
                .await
            }
            None => Err(bad("Work template required")),
        }
    } else if f.action == "app_action" {
        execute_app_flow(a, t, &f, id, &instruction, definition).await
    } else if f.action == "note" {
        Ok(json!({"note":instruction,"orderId":job_definition.order_id,"locale":f.locale}))
    } else if f.action == "ai_proposal" {
        let context = format!(
            "Flow event {}. {}. Create a reviewable proposal only.",
            job_definition.event, instruction
        );
        match super::flow_access::proposal_headers(a, t, f.actor.as_deref(), id).await {
            Ok(h) => match crate::performance::reserve_ai_attempt(a, t).await {
                Ok(()) => plan_with(a, t, &context, f.inference.as_ref(), "", &f.locale, &h).await,
                Err(e) => Err(e),
            },
            Err(e) => Err(e),
        }
    } else {
        Err(bad("Unsupported stored Flow action"))
    };
    let (state, value, error) = match result {
        Ok(v) => ("completed", Some(v), None),
        Err(e) => ("failed", None, Some(e.1)),
    };
    let noted = job_definition
        .order_id
        .as_str()
        .filter(|order| !order.is_empty() && state == "completed" && f.action == "note");
    let mut tx = a.db.begin().await?;
    // The order comes before its flows, as in the erasure of its guest.
    if let Some(order) = noted {
        order_reads::hold(&mut tx, t, order).await?;
    }
    if job.finish(&mut tx, state, &value, error).await?
        && let Some(order) = noted
    {
        order_reads::flow_note(
            &mut tx,
            t,
            (order, f.actor.as_deref().unwrap_or("flow")),
            &json!({"text":instruction,"flowJob":id,"event":job_definition.event,"locale":f.locale}),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(true)
}
