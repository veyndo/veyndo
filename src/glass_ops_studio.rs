//! HTTP routes for Glass Studio: custom frontends (UI4) and targeted edits of single regions (UI5).
use crate::foundation::{App, merchant};
use crate::glass_ops::glass_signing_secret;
use crate::glass_ops_build::{
    BuildScope, LOCK_RIGHT, RegionWishes, SOURCES_LIMIT, actor, build_context, kept_regions,
    queue_derived, rebuild_input,
};
use crate::glass_ops_checks::{QueuedRun, RegionOverride, RunChecks, StudioEditNote};
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use std::collections::BTreeMap;
use veyndo_core::{RequestContext, Result, bad};
use veyndo_host::glass_studio::{
    CreativeBrief, StudioEditCommand, apply_studio_edit, compile_custom_frontend,
};
use veyndo_host::ui_generator::GeneratedAppSpec;
use veyndo_identity::permit;
use veyndo_identity::route_policy::SecureRoutes;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CustomFrontendReq {
    model_lock_id: String,
    #[serde(default = "default_direction")]
    direction_id: String,
    #[serde(default)]
    locale: Option<String>,
    app_spec: GeneratedAppSpec,
    brief: CreativeBrief,
    custom_files: BTreeMap<String, String>,
    #[serde(flatten)]
    regions: RegionWishes,
}

fn default_direction() -> String {
    "editorial".into()
}

/// The page itself comes from the isolated build; until then the artifact holds only its sources.
async fn glass_custom_frontend_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<CustomFrontendReq>,
) -> Result<Json<QueuedRun>> {
    let t = merchant(&a, &h)?;
    let surface = "storefront";
    let context = build_context(
        &a,
        &h,
        BuildScope {
            tenant: &t,
            model_lock_id: &req.model_lock_id,
            surface,
            principal: None,
            agreement: None,
        },
    )
    .await?;
    let mut input = context.input(&t, surface, &req.direction_id, None, req.locale);
    input.custom_files = Some(req.custom_files);
    let mut tx = a.core.db.begin().await?;
    let (regions, region_override) = kept_regions(&mut tx, &h, &t, surface, &req.regions).await?;
    tx.commit().await?;
    input.regions = regions;
    let secret = glass_signing_secret(&a)?;
    let bundle =
        compile_custom_frontend(input.clone(), &req.app_spec, &req.brief, &secret).map_err(bad)?;
    let checks = RunChecks {
        custom_frontend: true,
        region_override,
        ..RunChecks::default()
    };
    Ok(Json(
        queue_derived(&a, &t, &context, &input, &bundle, checks).await?,
    ))
}

async fn glass_studio_edit_http(
    State(a): State<App>,
    h: RequestContext,
    Path(digest): Path<String>,
    Json(cmd): Json<StudioEditCommand>,
) -> Result<Json<QueuedRun>> {
    let t = merchant(&a, &h)?;
    let (current, context, input) = rebuild_input(&a, &h, &t, &digest).await?;
    let secret = glass_signing_secret(&a)?;
    let edited = apply_studio_edit(&current, &cmd, input.clone(), &secret).map_err(bad)?;
    let mut checks = RunChecks {
        studio_edit: Some(StudioEditNote {
            from: digest,
            region: cmd.selected_region,
            instruction: cmd.instruction,
        }),
        ..RunChecks::default()
    };
    if let Some(region) = &edited.overridden_region {
        permit(&h, LOCK_RIGHT)?;
        checks.region_override = Some(RegionOverride {
            by: actor(&h, "operator"),
            regions: vec![region.clone()],
        });
    }
    let mut out = queue_derived(&a, &t, &context, &input, &edited.bundle, checks).await?;
    out.preserved_locked_regions = Some(edited.preserved_locked_regions);
    out.audit_invalidated = Some(edited.audit_invalidated);
    Ok(Json(out))
}

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/glass/custom",
            &[("POST", "channels.manage")],
            post(glass_custom_frontend_http).layer(DefaultBodyLimit::max(SOURCES_LIMIT)),
        )
        .secure_route(
            "/api/merchant/commerce/glass/artifacts/{digest}/studio-edit",
            &[("POST", "channels.manage")],
            post(glass_studio_edit_http).layer(DefaultBodyLimit::max(SOURCES_LIMIT)),
        )
}
