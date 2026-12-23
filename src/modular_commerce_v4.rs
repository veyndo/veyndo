//! HTTP endpoints for checking capability contracts, scheduling the eight lifecycle relations, summarizing the combination matrix and compiling a project specification.
use crate::foundation::{App, merchant};
use crate::modular_commerce::{ProfileReference, judged_parts, relations};
use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::routing::{get, post};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::OnceLock;
use veyndo_core::{RequestContext, Result, bad};
use veyndo_host::capability_contract::CapabilityContract;
use veyndo_host::goal_spec::{ExecutableSpec, compile_goal_spec};
use veyndo_host::model_relations::{BASE_PROFILE_JSONS, RelationGraph, evaluate_subset_matrix};
use veyndo_host::profile::BusinessModelProfile;
use veyndo_identity::route_policy::SecureRoutes;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ValidateRelationsReq {
    graph: RelationGraph,
    #[serde(default)]
    active_conditions: BTreeSet<String>,
    /// The instance a customer cancels or returns; the answer then lists what happens to every other one.
    cancelled: Option<String>,
    /// The parts as a composition would take them, with their products and resources. Without them a name stands for the
    /// model the shop sells under it.
    #[serde(default)]
    compose_profiles: Vec<ProfileReference>,
}

fn cached_matrix_summary() -> &'static Value {
    static SUMMARY: OnceLock<Value> = OnceLock::new();
    SUMMARY.get_or_init(|| {
        let profiles: Vec<BusinessModelProfile> = BASE_PROFILE_JSONS
            .iter()
            .filter_map(|raw| serde_json::from_str(raw).ok())
            .collect();
        let report = evaluate_subset_matrix(&profiles);
        json!({
            "profileCount": report.profile_count,
            "totalSubsets": report.total_subsets,
            "compiled": report.compiled_ok,
            "distinctDigests": report.distinct_digests,
            "subsetsWithBindings": report.subsets_with_bindings,
            "conflicts": report.rejected_with_conflict,
        })
    })
}

async fn matrix_summary_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let _t = merchant(&a, &h)?;
    Ok(Json(cached_matrix_summary().clone()))
}

async fn validate_relations_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<ValidateRelationsReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let judged = judged_parts(&a, &t, &req.compose_profiles, &req.graph).await?;
    if !judged.fits {
        judged.admit()?;
    }
    let mut graph = req.graph;
    graph
        .instances
        .extend(req.compose_profiles.into_iter().map(|part| part.id));
    let schedule = graph.schedule(&req.active_conditions).map_err(bad)?;
    let reversal = req
        .cancelled
        .as_deref()
        .map(|instance| graph.reversal_plan(instance))
        .transpose()
        .map_err(bad)?;
    // Valid says that the relations fit together; whether this server carries them out is a statement of its own.
    Ok(Json(json!({
        "valid": true,
        "publishable": judged.publishable,
        "relations": judged.relations,
        "reasons": judged.refusals,
        "implied": judged.implied,
        "choices": judged.choices,
        "later": judged.later,
        "kinds": relations::kinds(),
        "schedule": schedule,
        "reversal": reversal,
    })))
}

async fn validate_capability_http(
    State(a): State<App>,
    h: RequestContext,
    Json(contract): Json<CapabilityContract>,
) -> Result<Json<Value>> {
    let _t = merchant(&a, &h)?;
    contract.validate().map_err(bad)?;
    Ok(Json(json!({
        "valid": true,
        "id": contract.id,
        "version": contract.version,
        "digest": contract.digest(),
    })))
}

async fn compile_spec_http(
    State(a): State<App>,
    h: RequestContext,
    Json(spec): Json<ExecutableSpec>,
) -> Result<Json<Value>> {
    let _t = merchant(&a, &h)?;
    let compiled = compile_goal_spec(spec).map_err(bad)?;
    Ok(Json(json!({ "spec": compiled })))
}

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/models/matrix-summary",
            &[("GET", "orders.read")],
            get(matrix_summary_http),
        )
        .secure_route(
            "/api/merchant/commerce/models/relations/validate",
            &[("POST", "orders.write")],
            post(validate_relations_http),
        )
        .secure_route(
            "/api/merchant/commerce/capabilities/validate",
            &[("POST", "settings.read")],
            post(validate_capability_http),
        )
        .secure_route(
            "/api/merchant/commerce/specs/compile",
            &[("POST", "settings.read")],
            post(compile_spec_http),
        )
}
