//! Resolve installed profiles, discovery and channel-specific task plans.
use super::{
    App, BTreeSet, BusinessModelProfile, Deserialize, Json, ModelLock, Path, Query, RequestContext,
    Result, Router, SecureRoutes, State, SurfaceChannel, Value, bad, conflict, get, json, lenient,
    live_surface, merchant, post, quote_store, task_dispatch, tenant,
};

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct DiscoverQuery {
    #[serde(deserialize_with = "lenient")]
    q: Option<String>,
    profile_id: Option<String>,
    channel: Option<SurfaceChannel>,
    task_id: Option<String>,
    state: Option<String>,
    include_schema: bool,
}

pub(super) async fn exec_discover_tools(
    a: &App,
    h: &RequestContext,
    q: DiscoverQuery,
) -> Result<Value> {
    let kw = q.q.unwrap_or_default().trim().to_lowercase();
    let mut candidates = Vec::new();
    if let Some(id) = q.profile_id {
        crate::auth::permit(h, "settings.read")?;
        let profile = resolve_profile_for_tenant(&a.core.db, &tenant(h)?, &id).await?;
        let plan = live_surface(a, h, &profile, q.channel.unwrap_or(SurfaceChannel::Agent))?;
        for task in plan.tasks {
            if q.task_id.as_ref().is_some_and(|id| id != &task.id) {
                continue;
            }
            let state = q.state.as_ref().unwrap_or(&task.initial_state);
            for action in task
                .actions
                .into_iter()
                .filter(|act| act.from_states.contains(state))
            {
                let mut summary = json!({"name":action.operation,"taskId":task.id,"actionId":action.id,
                    "description":task.locales.get("en").and_then(|labels|labels.get(&action.label_key)),"state":state});
                if q.include_schema
                    && let Some(object) = summary.as_object_mut()
                {
                    object.insert("contract".into(), json!(action.contract));
                }
                candidates.push(summary);
            }
        }
    } else {
        if q.task_id.is_some() || q.state.is_some() || q.channel.is_some() {
            return Err(bad("Task filters require a profileId"));
        }
        for op in crate::capabilities::OPERATIONS
            .iter()
            .filter(|op| op.admitted(a, h))
        {
            let mut summary = op.description();
            if q.include_schema
                && kw == op.name
                && let Some(object) = summary.as_object_mut()
            {
                object.insert("contract".into(), json!(op.task_contract()));
            }
            candidates.push(summary);
        }
    }
    let mut ranked = candidates
        .into_iter()
        .filter_map(|tool| {
            let name = tool.get("name")?.as_str()?;
            let desc = tool.get("description")?.as_str()?.to_lowercase();
            let score = if kw == name {
                100
            } else if name.starts_with(&kw) {
                50
            } else {
                kw.split_whitespace()
                    .take(8)
                    .map(|token| {
                        if name.contains(token) {
                            4
                        } else if desc.contains(token) {
                            1
                        } else {
                            0
                        }
                    })
                    .sum::<usize>()
            };
            (score > 0).then_some((score, tool))
        })
        .collect::<Vec<_>>();
    ranked.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let tools = ranked
        .into_iter()
        .take(12)
        .map(|(_, tool)| tool)
        .collect::<Vec<_>>();
    Ok(json!({"query":kw,"tools":tools}))
}

async fn plan_tasks_http(
    State(a): State<App>,
    h: RequestContext,
    Path((profile_id, channel)): Path<(String, String)>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let profile = resolve_profile_for_tenant(&a.core.db, &t, &profile_id).await?;
    let ch = parse_channel(&channel)?;
    let plan = live_surface(&a, &h, &profile, ch)?;
    Ok(Json(
        serde_json::to_value(plan).map_err(|e| bad(e.to_string()))?,
    ))
}

#[derive(Deserialize)]
pub(super) struct PublicSurfaceQuery {
    channel: Option<SurfaceChannel>,
}

async fn storefront_tasks_http(
    State(a): State<App>,
    h: RequestContext,
    Path(profile_id): Path<String>,
    Query(query): Query<PublicSurfaceQuery>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let profile = resolve_profile_for_tenant(&a.core.db, &t, &profile_id).await?;
    let channel = query.channel.unwrap_or(SurfaceChannel::Storefront);
    if !matches!(channel, SurfaceChannel::Storefront | SurfaceChannel::Embed) {
        return Err(bad("Public channel required"));
    }
    let plan = live_surface(&a, &h, &profile, channel)?;
    let mut bundle = veyndo_host::surface_channels::storefront_bundle(plan).map_err(bad)?;
    bundle.bind_tenant(&t);
    Ok(Json(
        serde_json::to_value(bundle).map_err(|e| bad(e.to_string()))?,
    ))
}

async fn storefront_models_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let mut tx = a.core.db.begin().await?;
    let stored = quote_store::current_models(&mut tx, &t, None).await?;
    tx.commit().await?;
    let mut list = Vec::new();
    let mut seen = BTreeSet::new();
    for m in stored {
        if seen.insert(m.model_id.clone()) {
            list.push(json!({
                "id": m.model_id,
                "title": m.model_id,
                "version": m.version,
                "source": "custom",
                "digest": m.compiled_digest,
            }));
        }
    }
    for (id, p) in BusinessModelProfile::library().map_err(bad)? {
        if seen.insert(id.to_string()) && profile_installed(p, &h) {
            list.push(json!({
                "id": p.id,
                "title": p.title,
                "version": p.version,
                "source": "builtin",
            }));
        }
    }
    Ok(Json(json!({ "models": list })))
}

async fn discover_tools_http(
    State(a): State<App>,
    h: RequestContext,
    Query(q): Query<DiscoverQuery>,
) -> Result<Json<Value>> {
    let _t = merchant(&a, &h)?;
    Ok(Json(exec_discover_tools(&a, &h, q).await?))
}

pub(super) async fn resolve_profile_for_tenant(
    db: &veyndo_runtime::scoped_pool::ScopedPool,
    tenant_id: &str,
    id: &str,
) -> Result<BusinessModelProfile> {
    let mut tx = db.begin().await?;
    let stored = quote_store::model(&mut tx, tenant_id, id, None).await?;
    tx.commit().await?;

    if let Some(row) = stored {
        let lock: ModelLock =
            serde_json::from_value(row.model_lock.clone()).map_err(|e| bad(e.to_string()))?;
        let compiled = lock.graph;
        if compiled.digest != row.compiled_digest {
            return Err(conflict("Model lock mismatch"));
        }
        let mut cap_reqs: std::collections::BTreeMap<String, String> =
            std::collections::BTreeMap::new();
        for entry in compiled.entries.values() {
            cap_reqs
                .entry(entry.capability.clone())
                .or_insert_with(|| entry.version.clone());
        }
        let capabilities = cap_reqs
            .into_iter()
            .map(|(cap_id, version)| veyndo_host::plan::Requirement {
                id: cap_id,
                version,
                provider: None,
                instance: None,
            })
            .collect();
        let parameters = std::collections::BTreeMap::from([
            ("modelLock".into(), row.model_lock),
            (
                "compiledDigest".into(),
                Value::String(compiled.digest.clone()),
            ),
            (
                "bindings".into(),
                serde_json::to_value(&compiled.parameter_bindings).unwrap_or(Value::Null),
            ),
        ]);
        let custom = BusinessModelProfile {
            id: compiled.root_id,
            version: compiled.root_version,
            title: id.into(),
            capabilities,
            parameters,
        };
        custom.validate().map_err(bad)?;
        return Ok(custom);
    }

    load_builtin_profile(id)
}

pub(super) fn profile_installed(profile: &BusinessModelProfile, h: &RequestContext) -> bool {
    let catalog = crate::project::host_catalog();
    profile
        .freeze(catalog)
        .and_then(|f| veyndo_host::plan::verified(catalog, f))
        .is_ok_and(|lock| {
            lock.selected
                .modules
                .iter()
                .all(|name| crate::project::module_available(h, name))
        })
}

pub(super) fn load_builtin_profile(id: &str) -> Result<BusinessModelProfile> {
    BusinessModelProfile::library()
        .map_err(bad)?
        .get(id)
        .cloned()
        .ok_or_else(|| bad(format!("Unknown business-model profile {id}")))
}

pub(super) fn parse_channel(ch: &str) -> Result<SurfaceChannel> {
    match ch {
        "agent" => Ok(SurfaceChannel::Agent),
        "storefront" => Ok(SurfaceChannel::Storefront),
        "admin" => Ok(SurfaceChannel::Admin),
        "embed" => Ok(SurfaceChannel::Embed),
        _ => Err(bad("Unknown surface channel")),
    }
}

pub(super) fn routes() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/tasks/invoke",
            &[("POST", "settings.read")],
            post(task_dispatch::invoke_merchant),
        )
        .route(
            "/store-api/commerce/tasks/invoke",
            post(task_dispatch::invoke_public),
        )
        .secure_route(
            "/api/merchant/commerce/tasks/{profile}/{channel}",
            &[("GET", "settings.read")],
            get(plan_tasks_http),
        )
        .route(
            "/store-api/commerce/tasks/{profile}",
            get(storefront_tasks_http),
        )
        .route("/store-api/commerce/models", get(storefront_models_http))
        .secure_route(
            "/api/merchant/commerce/tools/discover",
            &[("GET", "apps.read")],
            get(discover_tools_http),
        )
}
