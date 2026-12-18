//! Versioned commercial models and agreement administration.
use super::{
    App, Deserialize, Error, Json, ModelDefinition, ModelLock, ModelRegistry, Path, RequestContext,
    Result, Router, SecureRoutes, State, StatusCode, Value, bad, compile_model, conflict, get,
    json, merchant, order_store, post, quote_store, uid,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CompileModelReq {
    pub(super) root_id: String,
    #[serde(default = "star")]
    pub(super) version_req: String,
    pub(super) definitions: Vec<ModelDefinition>,
}
fn star() -> String {
    "*".into()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct BindAgreementReq {
    agreement_id: Option<String>,
    model_id: String,
    model_version: String,
    compiled_digest: String,
    #[serde(default)]
    providers: Value,
    #[serde(default)]
    obligations: Value,
    open_obligations: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SettleAgreementReq {
    agreement_id: String,
    revision: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RetireCheckReq {
    provider: String,
    version: String,
}

pub(super) async fn publish_models(
    tx: &mut sqlx::PgConnection,
    t: &str,
    h: &RequestContext,
    req: CompileModelReq,
) -> Result<ModelLock> {
    let project = crate::project::active_project(h)?;
    let mut reg = ModelRegistry::default();
    for def in &req.definitions {
        reg.register(def.clone()).map_err(bad)?;
    }
    let root = compile_model(
        reg.compile(&req.root_id, &req.version_req).map_err(bad)?,
        project,
    )
    .map_err(bad)?;
    let mut definitions = req.definitions;
    definitions.sort_by(|x, y| (&x.id, &x.version).cmp(&(&y.id, &y.version)));
    for def in &definitions {
        let lock = compile_model(
            reg.compile(&def.id, &format!("={}", def.version))
                .map_err(bad)?,
            project,
        )
        .map_err(bad)?;
        order_store::save_model_definition(
            tx,
            t,
            &def.id,
            &def.version,
            &lock.graph.digest,
            &json!(def),
            &json!(lock),
        )
        .await?;
    }
    Ok(root)
}

pub(super) async fn exec_compile_models(
    a: &App,
    t: &str,
    h: &RequestContext,
    req: CompileModelReq,
) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let lock = publish_models(&mut tx, t, h, req).await?;
    tx.commit().await?;
    Ok(json!(lock))
}

pub(super) async fn checked_lock(
    tx: &mut sqlx::PgConnection,
    t: &str,
    id: &str,
    version: &str,
    compiled_digest: &str,
) -> Result<ModelLock> {
    let stored = quote_store::model(tx, t, id, Some(version))
        .await?
        .ok_or_else(|| conflict("No published model lock for this version"))?;
    let lock: ModelLock =
        serde_json::from_value(stored.model_lock).map_err(|e| bad(e.to_string()))?;
    if stored.compiled_digest != compiled_digest
        || lock.graph.digest != compiled_digest
        || lock.graph.root_id != id
        || lock.graph.root_version != version
    {
        return Err(conflict("Model binding mismatch"));
    }
    for (name, spec) in &lock.graph.parameter_specs {
        if spec.required
            && !name.contains("::")
            && !lock
                .graph
                .parameter_bindings
                .get("")
                .is_some_and(|b| b.contains_key(name))
        {
            return Err(conflict("Unbound template cannot be accepted"));
        }
    }
    Ok(lock)
}

async fn compile_models(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<CompileModelReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_compile_models(&a, &t, &h, req).await?))
}

pub(super) async fn exec_bind_agreement(
    a: &App,
    t: &str,
    h: &RequestContext,
    req: BindAgreementReq,
) -> Result<Value> {
    let id = req.agreement_id.unwrap_or_else(uid);
    let mut tx = a.core.db.begin().await?;
    let lock = checked_lock(
        &mut tx,
        t,
        &req.model_id,
        &req.model_version,
        &req.compiled_digest,
    )
    .await?;
    lock.verify(crate::project::active_project(h)?)
        .map_err(|e| conflict(&e))?;
    if (!req.providers.is_null() && req.providers != json!(lock.providers()))
        || req.open_obligations < 0
        || req.obligations.as_array().map(Vec::len) != Some(req.open_obligations as usize)
    {
        return Err(conflict(
            "Manual agreement providers or obligation count disagree",
        ));
    }
    let stored = order_store::bind_agreement(
        &mut tx,
        t,
        &id,
        &req.model_id,
        &req.model_version,
        &req.compiled_digest,
        &json!(lock.providers()),
        &req.obligations,
        req.open_obligations,
    )
    .await?;
    tx.commit().await?;
    serde_json::to_value(stored).map_err(|e| bad(e.to_string()))
}

async fn bind_agreement(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<BindAgreementReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_bind_agreement(&a, &t, &h, req).await?))
}

pub(super) async fn exec_settle_agreement(
    a: &App,
    t: &str,
    req: SettleAgreementReq,
) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let stored =
        order_store::settle_agreement_obligation(&mut tx, t, &req.agreement_id, req.revision)
            .await?;
    tx.commit().await?;
    serde_json::to_value(stored).map_err(|e| bad(e.to_string()))
}

async fn settle_agreement(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<SettleAgreementReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    Ok(Json(exec_settle_agreement(&a, &t, req).await?))
}

async fn get_agreement(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let agreement = order_store::get_agreement(&mut tx, &t, &id)
        .await?
        .ok_or_else(|| {
            veyndo_core::Error(
                veyndo_core::StatusCode::NOT_FOUND,
                "Agreement not found".into(),
            )
        })?;
    let receipt = quote_store::acceptance(&mut tx, &t, &id).await?;
    tx.commit().await?;
    let mut value = json!(agreement);
    veyndo_core::document::merge(
        &mut value,
        json!({"origin":if receipt.is_some(){"quote"}else{"legacyOrManual"},"acceptance":receipt}),
    )?;
    Ok(Json(value))
}

async fn retire_check(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<RetireCheckReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let blocking =
        order_store::open_agreements_for_provider(&mut tx, &t, &req.provider, &req.version).await?;
    tx.commit().await?;
    if !blocking.is_empty() {
        return Err(Error(
            StatusCode::CONFLICT,
            format!(
                "Cannot retire {}@{}: pinned by open agreements {}",
                req.provider,
                req.version,
                blocking.join(", ")
            ),
        ));
    }
    Ok(Json(
        json!({"retirable": true, "provider": req.provider, "version": req.version}),
    ))
}

pub(super) fn routes() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/models/compile",
            &[("POST", "settings.write")],
            post(compile_models),
        )
        .secure_route(
            "/api/merchant/commerce/agreements",
            &[("POST", "orders.write")],
            post(bind_agreement),
        )
        .secure_route(
            "/api/merchant/commerce/agreements/{id}",
            &[("GET", "orders.read")],
            get(get_agreement),
        )
        .secure_route(
            "/api/merchant/commerce/agreements/settle",
            &[("POST", "orders.write")],
            post(settle_agreement),
        )
        .secure_route(
            "/api/merchant/commerce/agreements/retire-check",
            &[("POST", "settings.read")],
            post(retire_check),
        )
}
