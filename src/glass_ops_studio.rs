//! Live HTTP routes for Glass Studio custom frontend compilation (UI4), locked-region targeted edits (UI5), and hash-bound visual QA verification (UI6).
use crate::foundation::{App, merchant};
use crate::glass_ops::glass_signing_secret;
use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::post;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_core::{Error, RequestContext, Result, bad};
use veyndo_host::glass::GeneratedExperienceBundle;
use veyndo_host::glass_studio::{
    CreativeBrief, GenerativeFrontendRequest, StudioEditCommand, VisualQaPipelineResult,
    apply_studio_edit, compile_custom_frontend, verify_and_attach_visual_qa,
};
use veyndo_host::ui_generator::GeneratedAppSpec;
use veyndo_identity::route_policy::SecureRoutes;
use veyndo_studio::store::glass::{
    GlassArtifactRow, NewArtifact, NewBuildRun, complete_build_run, get_artifact, insert_build_run,
    update_artifact_audit, upsert_artifact,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CustomFrontendReq {
    model_lock_id: String,
    #[serde(default = "default_direction")]
    direction_id: String,
    app_spec: GeneratedAppSpec,
    brief: CreativeBrief,
    custom_files: BTreeMap<String, String>,
}

fn default_direction() -> String {
    "editorial".into()
}

fn bundle_from_row(row: &GlassArtifactRow) -> Result<GeneratedExperienceBundle> {
    Ok(GeneratedExperienceBundle {
        digest: row.digest.clone(),
        project_lock_digest: row.project_lock_digest.clone(),
        model_lock_digest: row.model_lock_digest.clone(),
        contract_digest: row.contract_digest.clone(),
        sdk_version: row.sdk_version.clone(),
        surface: row.surface.clone(),
        direction_id: row.direction_id.clone(),
        source_files: serde_json::from_value(row.source_files.clone())
            .map_err(|e| bad(e.to_string()))?,
        locked_regions: serde_json::from_value(row.locked_regions.clone())
            .map_err(|e| bad(e.to_string()))?,
        sbom: serde_json::from_value(row.sbom.clone()).map_err(|e| bad(e.to_string()))?,
        audit_report: serde_json::from_value(row.audit_report.clone())
            .map_err(|e| bad(e.to_string()))?,
        signature: row.signature.clone(),
    })
}

async fn glass_custom_frontend_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<CustomFrontendReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let secret = glass_signing_secret(&a)?;
    let store = crate::modular_commerce::kernel_store_for_app(&a);
    let registry = crate::modular_commerce::host_kernel_registry();
    let project_lock = crate::modular_commerce::host_project_lock(registry);
    let model_lock = store
        .get_model_lock(&t, &req.model_lock_id)
        .await
        .map_err(crate::modular_commerce::map_kernel_err)?;
    let bundle = compile_custom_frontend(&GenerativeFrontendRequest {
        tenant: t.clone(),
        model_lock_id: model_lock.id.clone(),
        model_lock_digest: model_lock.digest.clone(),
        project_lock_digest: project_lock.lock_digest.clone(),
        direction_id: req.direction_id.clone(),
        app_spec: req.app_spec,
        brief: req.brief,
        custom_files: req.custom_files,
        signing_secret: secret,
    })
    .map_err(bad)?;
    let run_id = format!("grun-{}", uuid::Uuid::new_v4().simple());
    let locked_json =
        serde_json::to_value(&bundle.locked_regions).map_err(|e| bad(e.to_string()))?;
    let files_json = serde_json::to_value(&bundle.source_files).map_err(|e| bad(e.to_string()))?;
    let sbom_json = serde_json::to_value(&bundle.sbom).map_err(|e| bad(e.to_string()))?;
    let audit_json = serde_json::to_value(&bundle.audit_report).map_err(|e| bad(e.to_string()))?;
    let mut tx = a.core.db.begin().await?;
    let _run = insert_build_run(
        &mut tx,
        NewBuildRun {
            tenant: &t,
            id: &run_id,
            role: "builder",
            step_cursor: "custom_compiled",
            lease_owner: "studio-api",
            lease_ttl_secs: 60,
            model_lock_id: &model_lock.id,
            model_lock_digest: &model_lock.digest,
            project_lock_digest: &project_lock.lock_digest,
            contract_digest: &bundle.contract_digest,
            direction_id: &bundle.direction_id,
            surface: &bundle.surface,
            sandbox_driver: "local-isolated",
            checks: &json!({ "customFrontend": true }),
        },
    )
    .await?;
    let artifact = upsert_artifact(
        &mut tx,
        NewArtifact {
            tenant: &t,
            digest: &bundle.digest,
            build_run_id: &run_id,
            project_lock_digest: &bundle.project_lock_digest,
            model_lock_digest: &bundle.model_lock_digest,
            contract_digest: &bundle.contract_digest,
            sdk_version: &bundle.sdk_version,
            surface: &bundle.surface,
            direction_id: &bundle.direction_id,
            locked_regions: &locked_json,
            source_files: &files_json,
            sbom: &sbom_json,
            audit_report: &audit_json,
            signature: &bundle.signature,
        },
    )
    .await?;
    let checks = json!({
        "auditStatus": bundle.audit_report.status,
        "auditPassed": bundle.audit_report.passed,
        "axeViolations": bundle.audit_report.axe_violations,
    });
    let updated_run = complete_build_run(
        &mut tx,
        &t,
        &run_id,
        "verified_signed_artifact",
        &checks,
        &artifact.digest,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "run": updated_run, "artifact": artifact })))
}

async fn glass_studio_edit_http(
    State(a): State<App>,
    h: RequestContext,
    Path(digest): Path<String>,
    Json(cmd): Json<StudioEditCommand>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let secret = glass_signing_secret(&a)?;
    let mut tx = a.core.db.begin().await?;
    let row = get_artifact(&mut tx, &t, &digest)
        .await?
        .ok_or_else(|| Error(StatusCode::NOT_FOUND, "glass artifact not found".into()))?;
    let current = bundle_from_row(&row)?;
    let edited = apply_studio_edit(&current, &cmd, &secret).map_err(bad)?;
    let locked_json =
        serde_json::to_value(&edited.bundle.locked_regions).map_err(|e| bad(e.to_string()))?;
    let files_json =
        serde_json::to_value(&edited.bundle.source_files).map_err(|e| bad(e.to_string()))?;
    let sbom_json = serde_json::to_value(&edited.bundle.sbom).map_err(|e| bad(e.to_string()))?;
    let audit_json =
        serde_json::to_value(&edited.bundle.audit_report).map_err(|e| bad(e.to_string()))?;
    let saved = upsert_artifact(
        &mut tx,
        NewArtifact {
            tenant: &t,
            digest: &edited.bundle.digest,
            build_run_id: &row.build_run_id,
            project_lock_digest: &edited.bundle.project_lock_digest,
            model_lock_digest: &edited.bundle.model_lock_digest,
            contract_digest: &edited.bundle.contract_digest,
            sdk_version: &edited.bundle.sdk_version,
            surface: &edited.bundle.surface,
            direction_id: &edited.bundle.direction_id,
            locked_regions: &locked_json,
            source_files: &files_json,
            sbom: &sbom_json,
            audit_report: &audit_json,
            signature: &edited.bundle.signature,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({
        "artifact": saved,
        "preservedLockedRegions": edited.preserved_locked_regions,
        "auditInvalidated": edited.audit_invalidated,
    })))
}

async fn glass_attach_audit_http(
    State(a): State<App>,
    h: RequestContext,
    Path(digest): Path<String>,
    Json(qa): Json<VisualQaPipelineResult>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let row = get_artifact(&mut tx, &t, &digest)
        .await?
        .ok_or_else(|| Error(StatusCode::NOT_FOUND, "glass artifact not found".into()))?;
    let mut bundle = bundle_from_row(&row)?;
    let outcome = verify_and_attach_visual_qa(&mut bundle, &qa);
    let audit_json = serde_json::to_value(&bundle.audit_report).map_err(|e| bad(e.to_string()))?;
    let updated = update_artifact_audit(&mut tx, &t, &digest, &audit_json)
        .await?
        .ok_or_else(|| Error(StatusCode::NOT_FOUND, "glass artifact not found".into()))?;
    tx.commit().await?;
    if let Err(reason) = outcome {
        return Err(Error(StatusCode::UNPROCESSABLE_ENTITY, reason));
    }
    Ok(Json(json!({ "artifact": updated })))
}

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/glass/custom",
            &[("POST", "channels.manage")],
            post(glass_custom_frontend_http)
                .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024)),
        )
        .secure_route(
            "/api/merchant/commerce/glass/artifacts/{digest}/studio-edit",
            &[("POST", "channels.manage")],
            post(glass_studio_edit_http)
                .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024)),
        )
        .secure_route(
            "/api/merchant/commerce/glass/artifacts/{digest}/audit",
            &[("POST", "channels.manage")],
            post(glass_attach_audit_http)
                .layer(axum::extract::DefaultBodyLimit::max(4 * 1024 * 1024)),
        )
}
