//! Render once, review a content-addressed diff, and deploy the exact bytes with a personal decision.
use super::{live_surface, resolve_profile_for_tenant};
use crate::foundation::{App, merchant};
use axum::{
    Json,
    extract::{Path, Query, State},
    response::Response,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_core::{
    Error, RequestContext, Result, StatusCode, bad, conflict, hash, shop_scope::tenant,
};
use veyndo_host::design_system::{
    apply_scoped_region_patch, audit_direction, plan_site_from_tasks, propose_three_directions,
    render_html,
};
use veyndo_host::plan::digest;
use veyndo_host::tasks::{SurfaceChannel, SurfacePlan};
use veyndo_studio::{
    store::experiences as store,
    types::experiences::{Artifact, Review},
};

pub(super) fn operator(h: &RequestContext) -> Result<&str> {
    h.principal
        .user
        .as_deref()
        .filter(|id| {
            *id != "bootstrap"
                && h.principal.personal_session
                && h.principal.app.is_none()
                && h.principal.agent_key.is_none()
        })
        .ok_or(Error(
            StatusCode::FORBIDDEN,
            "Personal operator session required".into(),
        ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct DesignRequest {
    profile_id: String,
    brand_name: String,
    direction_id: Option<String>,
    #[serde(default)]
    region_patches: BTreeMap<String, String>,
    html: Option<String>,
    source: Option<String>,
    manifest: Option<Value>,
}

pub(super) async fn plan(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<DesignRequest>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let profile = resolve_profile_for_tenant(&a.core.db, &t, &req.profile_id).await?;
    let surface = live_surface(&a, &h, &profile, SurfaceChannel::Storefront)?;
    let site_map = plan_site_from_tasks(&surface).map_err(bad)?;
    let directions = propose_three_directions(&req.brand_name).map_err(bad)?;
    let audits: Vec<_> = directions
        .iter()
        .map(|d| audit_direction(&site_map, d))
        .collect();
    Ok(Json(
        json!({"surface":surface,"siteMap":site_map,"directions":directions,"audits":audits}),
    ))
}

// Builder metadata cannot extend the operation set or choose arbitrary SDK dependencies.
fn validate_manifest(
    surface: &SurfacePlan,
    direction: &str,
    html: &str,
    source: &str,
    manifest: &Value,
) -> Result<()> {
    let bindings: Vec<_> = surface
        .tasks
        .iter()
        .flat_map(|t| {
            t.actions.iter().map(move |a|
        json!({"taskId":t.id,"instanceId":t.instance_id,"actionId":a.id,"operation":a.operation})
    )
        })
        .collect();
    let dependency_digest = manifest
        .get("dependencyDigest")
        .and_then(Value::as_str)
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or(bad("Missing dependency digest"))?;
    let expected = json!({"version":1,"profileId":surface.profile_id,"profileVersion":surface.profile_version,"directionId":direction,"channel":surface.channel,"bindings":bindings,
        "sourceDigest":hash(source),"artifactDigest":hash(html),"dependencyDigest":dependency_digest,
        "dependencies":{"react":"19.3.0","react-dom":"19.3.0","@veyndo/ui-headless":"1.0.0","@veyndo/ui-patterns":"1.0.0"}});
    if manifest != &expected || source.is_empty() || source.len() > 131072 {
        return Err(bad("Source, SDK, task bindings or artifact mismatch"));
    }
    Ok(())
}

pub(super) async fn preview(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<DesignRequest>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let author = h.principal.user.as_deref().ok_or(bad("Missing builder"))?;
    let profile = resolve_profile_for_tenant(&a.core.db, &t, &req.profile_id).await?;
    let surface = live_surface(&a, &h, &profile, SurfaceChannel::Storefront)?;
    let site_map = plan_site_from_tasks(&surface).map_err(bad)?;
    let mut selected = propose_three_directions(&req.brand_name)
        .map_err(bad)?
        .into_iter()
        .find(|d| Some(&d.id) == req.direction_id.as_ref())
        .ok_or(bad("Unknown design direction"))?;
    for (region, patch) in &req.region_patches {
        apply_scoped_region_patch(&mut selected, region, patch).map_err(bad)?;
    }
    let audit = audit_direction(&site_map, &selected);
    if !audit.passed || !surface.missing_bindings.is_empty() {
        return Err(bad("Experience failed design or operation checks"));
    }
    let html = match (req.html, &req.source, &req.manifest) {
        (None, None, None) => render_html(&surface, &selected).map_err(bad)?,
        (Some(html), Some(source), Some(manifest)) => {
            validate_manifest(&surface, &selected.id, &html, source, manifest)?;
            html
        }
        _ => return Err(bad("Bring HTML, source and manifest together")),
    };
    let art = Artifact {
        profile_id: req.profile_id,
        artifact_digest: hash(&html),
        model_digest: digest(&(&profile, &surface)),
        html,
        metadata: json!({"direction":selected,"source":req.source,"manifest":req.manifest}),
    };
    let mut tx = a.core.db.begin().await?;
    let id = store::preview(&mut tx, &t, author, &art).await?;
    let value = details(&mut tx, &t, &id, &art).await?;
    tx.commit().await?;
    Ok(Json(value))
}

pub(super) async fn details(
    tx: &mut sqlx::PgConnection,
    t: &str,
    id: &str,
    art: &Artifact,
) -> Result<Value> {
    let review = store::review(tx, t, id, art).await?;
    let mut value = serde_json::to_value(review).map_err(|_| bad("Invalid review"))?;
    let obj = value.as_object_mut().ok_or(bad("Invalid review"))?;
    obj.insert(
        "previewUrl".into(),
        json!(format!("/api/merchant/commerce/design/preview/{id}")),
    );
    obj.insert("modelDigest".into(), json!(art.model_digest));
    obj.insert("metadata".into(), art.metadata.clone());
    Ok(value)
}

pub(super) async fn review(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    operator(&h)?;
    let mut tx = a.core.db.begin().await?;
    let art = store::artifact(&mut tx, &t, &id).await?;
    let value = details(&mut tx, &t, &id, &art).await?;
    tx.commit().await?;
    Ok(Json(value))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Decision {
    #[serde(flatten)]
    review: Review,
    approval_id: Option<String>,
}

async fn decide(
    a: &App,
    h: &RequestContext,
    input: Decision,
    rollback: Option<bool>,
) -> Result<Json<Value>> {
    let t = merchant(a, h)?;
    let actor = operator(h)?;
    crate::auth::permit(h, "channels.manage")?;
    let r = input.review;
    let profile = resolve_profile_for_tenant(&a.core.db, &t, &r.profile_id).await?;
    let surface = live_surface(a, h, &profile, SurfaceChannel::Storefront)?;
    let mut tx = a.core.db.begin().await?;
    let art = store::artifact(&mut tx, &t, &r.revision).await?;
    if art.model_digest != digest(&(&profile, &surface))
        || !surface.missing_bindings.is_empty()
        || store::review(&mut tx, &t, &r.revision, &art).await? != r
        || rollback.is_some_and(|flag| flag != r.rollback)
    {
        return Err(conflict("Stale review, model, bindings or release action"));
    }
    let mut value = serde_json::to_value(&r).map_err(|_| bad("Invalid decision"))?;
    let obj = value.as_object_mut().ok_or(bad("Invalid decision"))?;
    if rollback.is_none() {
        let id = store::approve(&mut tx, &t, actor, &r).await?;
        obj.insert("approvalId".into(), json!(id));
    } else {
        let id = input.approval_id.ok_or(bad("Missing operator approval"))?;
        store::deploy(&mut tx, &t, actor, &r, &id).await?;
        obj.insert(
            "url".into(),
            json!(format!(
                "/store-api/commerce/experience/{}?shop={t}&digest={}",
                r.profile_id, r.artifact_digest
            )),
        );
    }
    tx.commit().await?;
    Ok(Json(value))
}

pub(super) async fn approve(
    State(a): State<App>,
    h: RequestContext,
    Json(d): Json<Decision>,
) -> Result<Json<Value>> {
    decide(&a, &h, d, None).await
}
pub(super) async fn publish(
    State(a): State<App>,
    h: RequestContext,
    Json(d): Json<Decision>,
) -> Result<Json<Value>> {
    decide(&a, &h, d, Some(false)).await
}
pub(super) async fn rollback(
    State(a): State<App>,
    h: RequestContext,
    Json(d): Json<Decision>,
) -> Result<Json<Value>> {
    decide(&a, &h, d, Some(true)).await
}

fn document(art: Artifact) -> Result<Response> {
    let mut response = veyndo_app_platform::http::ui_documents::sandboxed(art.html);
    response.headers_mut().insert(
        "x-artifact-digest",
        art.artifact_digest
            .parse()
            .map_err(|_| bad("Invalid digest"))?,
    );
    Ok(response)
}

pub(super) async fn private(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Response> {
    let t = merchant(&a, &h)?;
    operator(&h)?;
    let mut tx = a.core.db.begin().await?;
    let art = store::artifact(&mut tx, &t, &id).await?;
    tx.commit().await?;
    document(art)
}

#[derive(Deserialize)]
pub(super) struct Pin {
    digest: Option<String>,
    shop: Option<String>,
}

/// Keep the same guard at document delivery and native action dispatch. A
/// model update must never silently rebind an already approved experience.
fn check_surface(
    art: &Artifact,
    profile: &veyndo_host::profile::BusinessModelProfile,
    plan: &SurfacePlan,
) -> Result<()> {
    if art.model_digest != digest(&(profile, plan)) || !plan.missing_bindings.is_empty() {
        return Err(conflict(
            "Installed surface changed. Review a new experience.",
        ));
    }
    Ok(())
}

pub(super) async fn ensure_current(
    a: &App,
    shop: &str,
    profile: &veyndo_host::profile::BusinessModelProfile,
    plan: &SurfacePlan,
) -> Result<()> {
    let mut tx = a.core.db.begin().await?;
    let art = store::active(&mut tx, shop, &profile.id).await?;
    tx.commit().await?;
    if let Some(art) = art {
        check_surface(&art, profile, plan)?;
    }
    Ok(())
}

pub(super) async fn live(
    State(a): State<App>,
    h: RequestContext,
    Path(profile): Path<String>,
    Query(pin): Query<Pin>,
) -> Result<Response> {
    let t = tenant(&h)?;
    if pin.shop.is_some_and(|shop| shop != t) {
        return Err(bad("Inconsistent shop"));
    }
    let mut tx = a.core.db.begin().await?;
    let art = store::active(&mut tx, &t, &profile)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "No active experience".into()))?;
    tx.commit().await?;
    if pin.digest.is_some_and(|d| d != art.artifact_digest) {
        return Err(conflict("Experience changed"));
    }
    let model = resolve_profile_for_tenant(&a.core.db, &t, &profile).await?;
    let plan = live_surface(&a, &h, &model, SurfaceChannel::Storefront)?;
    check_surface(&art, &model, &plan)?;
    document(art)
}
