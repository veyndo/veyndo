//! Read deployment evidence and the installed modules’ commercial records.
use super::{
    App, BTreeSet, BusinessModelProfile, Json, RequestContext, Result, Router, SecureRoutes, State,
    SurfaceChannel, TemplateCatalog, Value, bad, cap_store, get, json, live_surface, merchant,
    meter_store, order_store, profile_installed, split_store,
};

async fn release_status_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let templates = TemplateCatalog::load_embedded().map_err(bad)?;
    let project = crate::project::active_project(&h)?;
    let database_checked = crate::project::module_available(&h, "orders");
    let (models, outstanding) = if database_checked {
        let mut tx = a.core.db.begin().await?;
        let totals = order_store::release_totals(&mut tx, &t).await?;
        tx.commit().await?;
        totals
    } else {
        (0, 0)
    };
    let mut unmapped = BTreeSet::new();
    let mut checked = 0;
    for (id, profile) in BusinessModelProfile::library().map_err(bad)? {
        if !profile_installed(profile, &h) {
            continue;
        }
        checked += 1;
        for channel in [
            SurfaceChannel::Agent,
            SurfaceChannel::Storefront,
            SurfaceChannel::Admin,
            SurfaceChannel::Embed,
        ] {
            match live_surface(&a, &h, profile, channel) {
                Ok(plan) if !plan.tasks.is_empty() => {
                    for action in plan.tasks.iter().flat_map(|task| &task.actions) {
                        if action.contract.is_none()
                            || !project.selected.operations.contains(&action.operation)
                        {
                            unmapped.insert(action.operation.clone());
                        }
                    }
                }
                _ => {
                    unmapped.insert(format!("{id}/{channel:?}"));
                }
            }
        }
    }
    let parsed =
        veyndo_host::operations::evaluate_release_status(veyndo_host::operations::ReleaseInputs {
            project_digest: veyndo_host::plan::digest(project),
            registered_operations: project.selected.operations.len(),
            checked_profiles: checked,
            unmapped_task_actions: unmapped.into_iter().collect(),
            custom_models_stored: usize::try_from(models)
                .map_err(|_| bad("Invalid model count"))?,
            open_obligations: u64::try_from(outstanding)
                .map_err(|_| bad("Invalid obligation count"))?,
            database_checked,
        })
        .map_err(bad)?;
    Ok(Json(json!({
        "templatesCount":templates.templates.len(),
        "operationsCount":project.selected.operations.len(),
        "modulesCount":project.selected.modules.len(),
        "release":parsed,
    })))
}

async fn commerce_overview_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let models = if crate::project::module_available(&h, "orders") {
        order_store::list_model_definitions(&mut tx, &t).await?
    } else {
        Vec::new()
    };
    let agreements = if crate::project::module_available(&h, "orders") {
        order_store::list_agreements(&mut tx, &t).await?
    } else {
        Vec::new()
    };
    let pools = if crate::project::module_available(&h, "inventory") {
        cap_store::list_pools(&mut tx, &t).await?
    } else {
        Vec::new()
    };
    let entitlements = if crate::project::module_available(&h, "orders") {
        order_store::list_recent_entitlements(&mut tx, &t).await?
    } else {
        Vec::new()
    };
    let rentals = if crate::project::module_available(&h, "orders") {
        order_store::list_recent_rentals(&mut tx, &t).await?
    } else {
        Vec::new()
    };
    let splits = if crate::project::module_available(&h, "payments") {
        split_store::list_splits(&mut tx, &t).await?
    } else {
        Vec::new()
    };
    let period_ratings = if crate::project::module_available(&h, "pricing") {
        meter_store::list_period_ratings(&mut tx, &t).await?
    } else {
        Vec::new()
    };
    tx.commit().await?;
    Ok(Json(json!({
        "models": models,
        "agreements": agreements,
        "pools": pools,
        "entitlements": entitlements,
        "rentals": rentals,
        "splits": splits,
        "periodRatings": period_ratings,
    })))
}

pub(super) fn routes() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/release/status",
            &[("GET", "settings.read")],
            get(release_status_http),
        )
        .secure_route(
            "/api/merchant/commerce/overview",
            &[("GET", "orders.read")],
            get(commerce_overview_http),
        )
}
