//! Compile tenant-scoped task bindings and execute only a server-resolved action under current rights.
use super::{
    App, BusinessModelProfile, RequestContext, SurfaceChannel, merchant, resolve_profile_for_tenant,
};
use axum::{Json, extract::State};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use veyndo_core::{Error, Result, StatusCode, bad, shop_scope::tenant};
use veyndo_host::agent_surface::OperationResult;
use veyndo_host::tasks::{OperationContract, SurfacePlan, compile_locked_surface};

fn public(channel: SurfaceChannel) -> bool {
    matches!(channel, SurfaceChannel::Storefront | SurfaceChannel::Embed)
}

pub(crate) fn live_surface(
    a: &App,
    h: &RequestContext,
    profile: &BusinessModelProfile,
    channel: SurfaceChannel,
) -> Result<SurfacePlan> {
    let project = crate::project::active_project(h)?;
    let mut roles = BTreeSet::new();
    if public(channel) {
        roles.insert("customer".to_owned());
    } else {
        merchant(a, h)?;
        roles.insert("operator".to_owned());
        if let Some(role) = &h.principal.role {
            roles.insert(role.clone());
        }
        if channel == SurfaceChannel::Agent {
            roles.insert("agent".to_owned());
        }
        for (permission, role) in [
            ("payments.manage", "finance_operator"),
            ("orders.write", "warehouse_operator"),
        ] {
            if crate::auth::allowed(h, permission) {
                roles.insert(role.to_owned());
            }
        }
    }
    compile_locked_surface(project, profile, channel, &roles, |name| {
        if let Some(op) = crate::capabilities::OPERATIONS.iter().find(|op| op.name == name) {
            return Some((op.task_contract()?, op.admitted(a, h)));
        }
        let (key, provider) = project.providers.iter().find(|(_, p)| {
            veyndo_host::plan::operation(&p.capability, p.instance.as_ref()) == name
        })?;
        let module = crate::project::host_catalog().get(provider.provider_name(key))?;
        let capability = &module.release.as_ref()?.capability;
        let contract = OperationContract {
            name: name.into(),
            input_schema: capability.input_schema.clone(),
            output_schema: capability.output_schema.clone(),
            facts: json!({"audience":"shopper","permissions":[],"risk":"low","effects":[],"writes":false}),
            preconditions: json!({"expectedRevision":false,"idempotencyKey":false,"explicitApproval":false}),
            requires_approval: false,
        };
        Some((contract, true))
    })
    .map_err(bad)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct TaskCall {
    profile_id: String,
    channel: SurfaceChannel,
    task_id: String,
    state: String,
    action_id: String,
    arguments: Value,
    #[serde(default)]
    confirm: bool,
}

pub(super) async fn invoke_public(
    State(a): State<App>,
    h: RequestContext,
    Json(call): Json<TaskCall>,
) -> Result<Json<OperationResult>> {
    if !public(call.channel) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Public channel required".into(),
        ));
    }
    invoke(&a, &h, call).await
}

pub(super) async fn invoke_merchant(
    State(a): State<App>,
    h: RequestContext,
    Json(call): Json<TaskCall>,
) -> Result<Json<OperationResult>> {
    merchant(&a, &h)?;
    invoke(&a, &h, call).await
}

async fn invoke(a: &App, h: &RequestContext, call: TaskCall) -> Result<Json<OperationResult>> {
    let shop = tenant(h)?;
    let profile = resolve_profile_for_tenant(&a.core.db, &shop, &call.profile_id).await?;
    let plan = live_surface(a, h, &profile, call.channel)?;
    if call.channel == SurfaceChannel::Storefront && crate::project::module_available(h, "studio") {
        super::experiences::ensure_current(a, &shop, &profile, &plan).await?;
    }
    // The supplied state narrows presentation only. The owner checks revision, object state,
    // tenant and permissions again. No caller-supplied schema, receipt or operation is accepted.
    let action = plan
        .tasks
        .iter()
        .find(|t| t.id == call.task_id)
        .and_then(|task| {
            task.actions
                .iter()
                .find(|a| a.id == call.action_id && a.from_states.contains(&call.state))
        })
        .ok_or_else(|| Error(StatusCode::FORBIDDEN, "Task action unavailable".into()))?;
    let contract = action
        .contract
        .as_ref()
        .ok_or_else(|| bad("Unbound action"))?;
    if action.requires_approval && !call.confirm {
        return Ok(Json(OperationResult::RequiresApproval {
            code: "confirmation_required".into(),
        }));
    }
    let result = if crate::capabilities::OPERATIONS
        .iter()
        .any(|op| op.name == action.operation)
    {
        let scope =
            super::offers::check_task_scope(a, h, &profile, &action.operation, &call.arguments)
                .await;
        match scope.and_then(|()| {
            crate::agent_gateway::cart_argument(h, &action.operation, &call.arguments)
        }) {
            Ok(Some((context, args))) => {
                crate::capabilities::invoke(a, &context, &action.operation, &args).await
            }
            Ok(None) => crate::capabilities::invoke(a, h, &action.operation, &call.arguments).await,
            Err(error) => Err(error),
        }
    } else {
        crate::apps::validate_native_input(&contract.input_schema, &call.arguments)
            .and_then(|()| crate::project::invoke_local(h, &action.operation, &call.arguments))
            .and_then(|data| {
                crate::apps::validate_native_input(&contract.output_schema, &data)
                    .map(|()| data)
                    .map_err(|_| Error::output_contract())
            })
    };
    Ok(Json(match result {
        Ok(mut data) => {
            crate::agent_gateway::redact(h, &mut data);
            OperationResult::success(action, data)
        }
        Err(error) => {
            let code = error
                .problem()
                .get("kind")
                .unwrap_or(&Value::Null)
                .as_str()
                .unwrap_or("internal_error")
                .to_owned();
            match code.as_str() {
                "validation_error" => OperationResult::NeedsInput { code },
                "conflict" | "revision_conflict" => OperationResult::Conflict { code },
                "provider_unavailable"
                | "output_contract_error"
                | "internal_error"
                | "temporarily_unavailable"
                    if contract.facts.get("writes").and_then(Value::as_bool) == Some(true) =>
                {
                    OperationResult::AwaitingExternal { code }
                }
                _ => OperationResult::Rejected { code },
            }
        }
    }))
}
