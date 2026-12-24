//! Prompt-generated declarative apps and native coding-agent handoff, never unsandboxed model code.
use crate::foundation::App;
use crate::{apps, auth};
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::Value;
use serde_json::json;
use veyndo_app_platform::domain::{
    app_generation, design_context, generation_brief, generation_edits,
};
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::document::{lenient, view};
use veyndo_core::request_context::RequestContext;
pub(crate) mod agent_connection;
pub(crate) mod brief;
mod builds;
mod generation;
mod hook_generation;
mod model_run;
mod modules;
mod reviews;
mod routes;
pub(crate) mod run_builds;
mod runner;
pub(crate) use routes::{payment_actions, router};

pub(crate) async fn invoke(a: &App, h: &RequestContext, name: &str, v: &Value) -> Result<Value> {
    auth::permit(
        h,
        if name == "developer.builds" {
            "developer.read"
        } else {
            "developer.manage"
        },
    )?;
    // Cross-environment package work uses the same trusted owner for HTTP and MCP.
    veyndo::tenant_scope::scoped(
        veyndo::tenant_scope::Scope::System,
        invoke_admitted(a, h, name, v),
    )
    .await
}
/// An App Studio build decision: the build, its digest and the approval.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct BuildDecision {
    approve: Value,
    digest: Value,
    contract_digest: Value,
    #[serde(deserialize_with = "lenient")]
    build_id: Option<String>,
}

async fn invoke_admitted(a: &App, h: &RequestContext, name: &str, v: &Value) -> Result<Value> {
    let input: BuildDecision = view(v);
    Ok(match name {
        "developer.archive" => {
            veyndo_app_platform::service::app_builds::archive(&a.core, h, v).await?
        }
        "developer.builds" => routes::list(State(a.clone()), h.clone()).await?.0,
        "developer.import" => routes::import_from_agent(a, h, v).await?,
        "developer.stage" => {
            let id = input.build_id.as_deref().ok_or(bad("Build ID required"))?;
            veyndo_app_platform::service::app_builds::stage(
                &apps::service_limits::platform(a),
                h,
                id,
                &json!({"approve":input.approve,"digest":input.digest,"contractDigest":input.contract_digest}),
            )
            .await?
        }
        "developer.task" => {
            routes::task(State(a.clone()), h.clone(), Json(v.clone()))
                .await?
                .0
        }
        _ => return Err(bad("Unknown developer tool")),
    })
}
