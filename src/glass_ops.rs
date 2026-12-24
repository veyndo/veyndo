//! Live side of Glass experiences (artifacts, atomic CAS promote and rollback, the served frame), the signed PSP
//! webhook, traces of kernel calls kept in memory without personal data, and read-replica lag routing. Builds are in `glass_ops_build`.
use crate::foundation::{App, merchant};
use crate::glass_ops_build::gives_way;
use crate::glass_ops_checks::RegionOverride;
use crate::glass_ops_quality as quality;
use axum::Json;
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::routing::{get, post};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::Sha256;
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use veyndo_core::shop_scope::{header as req_header, tenant};
use veyndo_core::{Error, RequestContext, Result, bad, validate_tenant};
use veyndo_host::glass::GlassExecutionRole;
use veyndo_host::glass_regions::DOCUMENT;
use veyndo_identity::route_policy::SecureRoutes;
use veyndo_studio::store::glass::{
    GlassDeploymentRow, get_active_deployment, get_artifact, get_build_run,
    list_active_deployments, list_artifacts, note_on_run, promote_deployment_cas,
    rollback_deployment,
};
use veyndo_studio::store::glass_quality::{Promotion, latest_audit, latest_outcomes, promotion_of};

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OtelSpanEntry {
    pub trace_id: String,
    pub span_name: String,
    pub tenant: String,
    pub operation: String,
    pub status: String,
    pub pii_redacted: bool,
    pub attributes: Value,
    pub started_at_epoch_ms: u128,
    pub duration_us: u64,
    pub recorded_at_epoch_ms: u128,
}

fn trace_buffer() -> &'static Mutex<VecDeque<OtelSpanEntry>> {
    static BUF: OnceLock<Mutex<VecDeque<OtelSpanEntry>>> = OnceLock::new();
    BUF.get_or_init(|| Mutex::new(VecDeque::with_capacity(512)))
}

fn looks_like_pii_scalar(s: &str) -> bool {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed == "[REDACTED]" {
        return false;
    }
    trimmed.contains("Bearer ")
        || trimmed.contains("sk_live_")
        || veyndo_kernel::references::is_contact_data(trimmed)
}

pub(crate) fn scrub_pii_value(v: Value) -> Value {
    const REDACT_KEYS: &[&str] = &[
        "email",
        "phone",
        "name",
        "address",
        "street",
        "postalcode",
        "secret",
        "secrets",
        "password",
        "token",
        "apikey",
        "webhooksecret",
        "bearer",
    ];
    match v {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, val) in map {
                let low = k.to_ascii_lowercase();
                if REDACT_KEYS.iter().any(|r| low == *r || low.ends_with(r)) {
                    out.insert(k, Value::String("[REDACTED]".into()));
                } else {
                    out.insert(k, scrub_pii_value(val));
                }
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.into_iter().map(scrub_pii_value).collect()),
        Value::String(ref s) if looks_like_pii_scalar(s) => Value::String("[REDACTED]".into()),
        other => other,
    }
}

fn contains_unscrubbed_pii(v: &Value) -> bool {
    match v {
        Value::Object(map) => map.values().any(contains_unscrubbed_pii),
        Value::Array(arr) => arr.iter().any(contains_unscrubbed_pii),
        Value::String(s) => looks_like_pii_scalar(s),
        _ => false,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn record_eis_trace(
    trace_id: &str,
    tenant_id: &str,
    verb: &str,
    scrubbed_request_args: &Value,
    receipt: &veyndo_kernel::traits::OperationReceipt,
    exec_trace: &veyndo_kernel::eis::EisExecutionTrace,
    api_started_epoch_ms: u128,
    pre_exec_us: u64,
    receipt_encode_us: u64,
) {
    if trace_id.trim().is_empty() {
        return;
    }
    let outbox_status = if exec_trace.outbox_recorded {
        "ok"
    } else {
        "skipped"
    };
    let adapter_status = if let Some(ext) = receipt.external_status.as_deref() {
        ext.to_string()
    } else if exec_trace.effect_adapter_invoked {
        "ok".to_string()
    } else {
        "skipped".to_string()
    };

    let t_api = api_started_epoch_ms;
    let t_tx = t_api.saturating_add(u128::from(pre_exec_us / 1000));
    let t_outbox = t_tx.saturating_add(u128::from(exec_trace.acid_tx_duration_us / 1000));
    let t_adapter = t_outbox.saturating_add(u128::from(exec_trace.outbox_duration_us / 1000));
    let t_receipt =
        t_adapter.saturating_add(u128::from(exec_trace.effect_adapter_duration_us / 1000));
    let t_done = t_receipt.saturating_add(u128::from(receipt_encode_us / 1000));

    let stages: [(&str, &str, u128, u64, u128, Value); 5] = [
        (
            "api.request",
            "ok",
            t_api,
            pre_exec_us,
            t_tx,
            scrub_pii_value(json!({
                "verb": verb,
                "inputArgs": scrubbed_request_args,
            })),
        ),
        (
            "kernel.acid_tx",
            "ok",
            t_tx,
            exec_trace.acid_tx_duration_us,
            t_outbox,
            scrub_pii_value(json!({
                "revision": receipt.revision,
                "affectedIds": receipt.affected_ids,
                "events": receipt.events,
            })),
        ),
        (
            "kernel.outbox",
            outbox_status,
            t_outbox,
            exec_trace.outbox_duration_us,
            t_adapter,
            scrub_pii_value(json!({
                "outboxRecorded": exec_trace.outbox_recorded,
                "outboxEffectId": exec_trace.outbox_effect_id,
            })),
        ),
        (
            "effect.adapter",
            adapter_status.as_str(),
            t_adapter,
            exec_trace.effect_adapter_duration_us,
            t_receipt,
            scrub_pii_value(json!({
                "adapterInvoked": exec_trace.effect_adapter_invoked,
                "adapterId": exec_trace.effect_adapter_id,
                "externalStatus": receipt.external_status,
            })),
        ),
        (
            "operation.receipt",
            "ok",
            t_receipt,
            receipt_encode_us,
            t_done,
            scrub_pii_value(json!({
                "operation": receipt.operation,
                "nextActionsCount": receipt.next_actions.len(),
                "externalStatus": receipt.external_status,
            })),
        ),
    ];

    if let Ok(mut buf) = trace_buffer().lock() {
        for (sname, status, started_ms, dur_us, ended_ms, attrs) in stages {
            if buf.len() >= 512 {
                buf.pop_front();
            }
            let pii_clean = !contains_unscrubbed_pii(&attrs);
            buf.push_back(OtelSpanEntry {
                trace_id: trace_id.to_string(),
                span_name: sname.to_string(),
                tenant: tenant_id.to_string(),
                operation: verb.to_string(),
                status: status.to_string(),
                pii_redacted: pii_clean,
                attributes: attrs,
                started_at_epoch_ms: started_ms,
                duration_us: dur_us,
                recorded_at_epoch_ms: ended_ms,
            });
        }
    }
}

/// HMAC over a time and a message, as hexadecimal text.
pub(crate) fn sign_timed(secret: &str, ts: i64, body: &[u8]) -> String {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key length");
    mac.update(ts.to_string().as_bytes());
    mac.update(b".");
    mac.update(body);
    mac.finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Checks a `t=<seconds>,v1=<hex>` signature that is at most five minutes old. `sender` names the party in the refusal.
pub(crate) fn verify_timed(secret: &str, header: &str, body: &[u8], sender: &str) -> Result<()> {
    let mut ts: Option<i64> = None;
    let mut v1: Option<&str> = None;
    for part in header.split(',') {
        if let Some((k, v)) = part.trim().split_once('=') {
            if k == "t" {
                ts = v.parse::<i64>().ok();
            } else if k == "v1" {
                v1 = Some(v);
            }
        }
    }
    let ts_val = ts.ok_or_else(|| {
        Error(
            StatusCode::UNAUTHORIZED,
            "missing signature timestamp".into(),
        )
    })?;
    let sig_hex =
        v1.ok_or_else(|| Error(StatusCode::UNAUTHORIZED, "missing v1 signature".into()))?;
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    if now_secs.abs_diff(ts_val) > 300 {
        return Err(Error(
            StatusCode::UNAUTHORIZED,
            format!("stale {sender} signature"),
        ));
    }
    let expected = sign_timed(secret, ts_val, body);
    if sig_hex.len() != expected.len() {
        return Err(Error(
            StatusCode::UNAUTHORIZED,
            format!("invalid {sender} signature"),
        ));
    }
    let mut diff = 0u8;
    for (a, b) in sig_hex.bytes().zip(expected.bytes()) {
        diff |= a ^ b;
    }
    if diff != 0 {
        return Err(Error(
            StatusCode::UNAUTHORIZED,
            format!("invalid {sender} signature"),
        ));
    }
    Ok(())
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct PromoteGlassReq {
    role: Option<String>,
    surface: Option<String>,
    expected_active_digest: Option<String>,
    candidate_digest: String,
    /// The locked regions of the live page the candidate lacks may give way; needs the right a build needs for it.
    allow_locked_override: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RollbackGlassReq {
    role: Option<String>,
    surface: Option<String>,
    target_digest: Option<String>,
    /// The same word as for a promotion.
    allow_locked_override: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct ActiveGlassQuery {
    surface: Option<String>,
}

fn require_secret_value(name: &str, value: Option<String>) -> Result<String> {
    match value {
        Some(v) if !v.trim().is_empty() => Ok(v),
        _ => Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            format!("{name} is not configured"),
        )),
    }
}

pub(crate) fn require_secret_env(name: &str) -> Result<String> {
    require_secret_value(name, std::env::var(name).ok())
}

pub(crate) fn glass_signing_secret(a: &App) -> Result<String> {
    let _ = a;
    require_secret_env("PLATFORM_SECRET_KEY")
}

pub(crate) fn enforce_operator_role(
    h: &RequestContext,
    explicit_role: Option<&str>,
) -> Result<String> {
    let role_str = explicit_role
        .or_else(|| req_header(h, "x-glass-role"))
        .unwrap_or("operator");
    let role = GlassExecutionRole::from_label(role_str).map_err(bad)?;
    if role == GlassExecutionRole::Builder {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "builder role cannot promote or roll back deployments; operator role required".into(),
        ));
    }
    Ok(h.principal
        .user
        .clone()
        .unwrap_or_else(|| "operator".to_string()))
}

/// Whether a stored artifact may go live; `None` when it does not exist.
pub(crate) async fn promotion_state(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    digest: &str,
) -> Result<Option<Promotion>> {
    let Some(artifact) = get_artifact(conn, tenant, digest).await? else {
        return Ok(None);
    };
    let latest = latest_audit(conn, tenant, digest).await?;
    Ok(Some(promotion_of(
        &artifact,
        latest.map(|audit| audit.passed),
    )))
}

async fn glass_get_run_http(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let run = get_build_run(&mut tx, &t, &id)
        .await?
        .ok_or_else(|| Error(StatusCode::NOT_FOUND, "glass build run not found".into()))?;
    let promotion = match &run.candidate_digest {
        Some(digest) => promotion_state(&mut tx, &t, digest).await?,
        None => None,
    };
    tx.commit().await?;
    let verifier = quality::Verifier::state(&a).await?;
    Ok(Json(
        json!({ "run": run, "promotion": promotion, "verifier": verifier }),
    ))
}

async fn glass_list_artifacts_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let artifacts = list_artifacts(&mut tx, &t).await?;
    let outcomes = latest_outcomes(&mut tx, &t).await?;
    let deployments = list_active_deployments(&mut tx, &t).await?;
    tx.commit().await?;
    let promotions: serde_json::Map<String, Value> = artifacts
        .iter()
        .map(|artifact| {
            let promotion = promotion_of(artifact, outcomes.get(&artifact.digest).copied());
            (artifact.digest.clone(), json!(promotion))
        })
        .collect();
    Ok(Json(json!({
        "artifacts": artifacts,
        "promotions": promotions,
        "deployments": deployments,
    })))
}

async fn glass_get_artifact_http(
    State(a): State<App>,
    h: RequestContext,
    Path(digest): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let artifact = get_artifact(&mut tx, &t, &digest)
        .await?
        .ok_or_else(|| Error(StatusCode::NOT_FOUND, "glass artifact not found".into()))?;
    let latest = latest_audit(&mut tx, &t, &digest).await?;
    tx.commit().await?;
    let promotion = promotion_of(&artifact, latest.map(|audit| audit.passed));
    Ok(Json(
        json!({ "artifact": artifact, "promotion": promotion }),
    ))
}

/// The page that is live on a surface after a promotion or a rollback.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Turned {
    deployment: GlassDeploymentRow,
    /// Who let locked regions of the page before give way.
    #[serde(skip_serializing_if = "Option::is_none")]
    region_override: Option<RegionOverride>,
    /// Said after a rollback: agreements and payments stay as they are.
    #[serde(skip_serializing_if = "Option::is_none")]
    economic_commitments_untouched: Option<bool>,
}

/// Notes with the run of the new page, too, who let locked regions of the page before give way.
async fn turned(
    conn: &mut sqlx::PgConnection,
    (deployment, region_override): (GlassDeploymentRow, Option<RegionOverride>),
) -> Result<Turned> {
    if let Some(given) = &region_override {
        let (shop, digest) = (&deployment.tenant, &deployment.active_digest);
        if let Some(page) = get_artifact(&mut *conn, shop, digest).await? {
            let note = json!({ "onlineOverride": given });
            note_on_run(conn, shop, &page.build_run_id, &note).await?;
        }
    }
    Ok(Turned {
        deployment,
        region_override,
        economic_commitments_untouched: None,
    })
}

async fn glass_promote_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<PromoteGlassReq>,
) -> Result<Json<Turned>> {
    let t = merchant(&a, &h)?;
    let actor = enforce_operator_role(&h, req.role.as_deref())?;
    let surface = req.surface.unwrap_or_else(|| "storefront".to_string());
    let mut tx = a.core.db.begin().await?;
    let promotion = promotion_state(&mut tx, &t, &req.candidate_digest).await?;
    tx.commit().await?;
    // The state of the verifier is read over a connection of its own; nobody may wait for a second one while holding a first.
    quality::refuse_unmeasured(&a, promotion.as_ref()).await?;
    let mut tx = a.core.db.begin().await?;
    let turn = promote_deployment_cas(
        &mut tx,
        &t,
        &surface,
        &req.candidate_digest,
        req.expected_active_digest.as_deref(),
        &actor,
        |live, next| gives_way(&h, live, next, req.allow_locked_override),
    )
    .await?;
    let answer = turned(&mut tx, turn).await?;
    tx.commit().await?;
    Ok(Json(answer))
}

async fn glass_rollback_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<RollbackGlassReq>,
) -> Result<Json<Turned>> {
    let t = merchant(&a, &h)?;
    let actor = enforce_operator_role(&h, req.role.as_deref())?;
    let surface = req.surface.unwrap_or_else(|| "storefront".to_string());
    let mut tx = a.core.db.begin().await?;
    let turn = rollback_deployment(
        &mut tx,
        &t,
        &surface,
        req.target_digest.as_deref(),
        &actor,
        |live, next| gives_way(&h, live, next, req.allow_locked_override),
    )
    .await?;
    let answer = turned(&mut tx, turn).await?;
    tx.commit().await?;
    Ok(Json(Turned {
        economic_commitments_untouched: Some(true),
        ..answer
    }))
}

/// Surfaces a visitor may load without a login.
const PUBLIC_SURFACES: [&str; 2] = ["storefront", "embed"];

fn public_frame_url(tenant: &str, surface: &str, digest: &str) -> String {
    format!("/store-api/commerce/glass/frame/{tenant}/{surface}/{digest}?shop={tenant}")
}

fn check_public_surface(surface: &str) -> Result<()> {
    if PUBLIC_SURFACES.contains(&surface) {
        return Ok(());
    }
    Err(Error(
        StatusCode::FORBIDDEN,
        "only storefront or embed deployments may load unauthenticated".into(),
    ))
}

async fn glass_merchant_active_http(
    State(a): State<App>,
    h: RequestContext,
    Query(q): Query<ActiveGlassQuery>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let surface = q.surface.unwrap_or_else(|| "storefront".to_string());
    let mut tx = a.core.db.begin().await?;
    let active = get_active_deployment(&mut tx, &t, &surface).await?;
    let previous = active
        .as_ref()
        .and_then(|(dep, _)| dep.previous_digest.clone());
    let rollback = match previous {
        Some(digest) => promotion_state(&mut tx, &t, &digest).await?,
        None => None,
    };
    tx.commit().await?;
    match active {
        Some((dep, art)) => {
            // The page policy of the Studio blocks inline scripts, so the preview always loads the sandboxed frame.
            let frame_url = if PUBLIC_SURFACES.contains(&surface.as_str()) {
                public_frame_url(&t, &surface, &dep.active_digest)
            } else {
                quality::frame_url(&a, &t, &surface, &dep.active_digest)?
            };
            Ok(Json(json!({
                "active": true,
                "deployment": dep,
                "rollback": rollback,
                "artifact": art,
                "frameUrl": frame_url,
                "requiresRuntimeLlm": false,
            })))
        }
        None => Ok(Json(json!({
            "active": false,
            "deployment": Value::Null,
            "artifact": Value::Null,
            "requiresRuntimeLlm": false,
        }))),
    }
}

async fn glass_storefront_active_http(
    State(a): State<App>,
    h: RequestContext,
    Query(q): Query<ActiveGlassQuery>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let surface = q.surface.unwrap_or_else(|| "storefront".to_string());
    check_public_surface(&surface)?;
    let mut tx = a.core.db.begin().await?;
    let active = get_active_deployment(&mut tx, &t, &surface).await?;
    tx.commit().await?;
    match active {
        Some((dep, art)) => {
            let html = art
                .source_files
                .as_object()
                .and_then(|o| o.get(DOCUMENT))
                .and_then(Value::as_str)
                .map(str::to_owned);
            Ok(Json(json!({
                "active": true,
                "surface": surface,
                "activeDigest": dep.active_digest,
                "sdkVersion": art.sdk_version,
                "directionId": art.direction_id,
                "projectLockDigest": art.project_lock_digest,
                "modelLockDigest": art.model_lock_digest,
                "contractDigest": art.contract_digest,
                "signature": art.signature,
                "frameUrl": public_frame_url(&t, &surface, &dep.active_digest),
                "html": html,
                "requiresRuntimeLlm": false,
            })))
        }
        None => Ok(Json(json!({
            "active": false,
            "surface": surface,
            "requiresRuntimeLlm": false,
        }))),
    }
}

async fn ops_get_trace_http(
    State(a): State<App>,
    h: RequestContext,
    Path(trace_id): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let spans: Vec<OtelSpanEntry> = trace_buffer()
        .lock()
        .map_err(|_| bad("trace buffer poisoned"))?
        .iter()
        .filter(|s| s.trace_id == trace_id && s.tenant == t)
        .cloned()
        .collect();
    let all_redacted = !spans.is_empty() && spans.iter().all(|s| s.pii_redacted);
    Ok(Json(json!({
        "traceId": trace_id,
        "tenant": t,
        "piiRedacted": all_redacted,
        "spanCount": spans.len(),
        "spans": spans,
    })))
}

async fn ops_psp_webhook_core(
    a: &App,
    t: &str,
    h: &RequestContext,
    raw: &[u8],
) -> Result<Json<Value>> {
    let sig_header = req_header(h, "x-psp-signature").unwrap_or("");
    let secret = require_secret_env("PSP_WEBHOOK_SECRET")?;
    verify_timed(&secret, sig_header, raw, "PSP webhook")?;
    let notice = serde_json::from_slice(raw)
        .map_err(|e| bad(format!("invalid PSP webhook JSON payload: {e}")))?;
    Ok(Json(crate::glass_ops_psp::heard(a, t, &notice).await?))
}

async fn store_psp_webhook_http(
    State(a): State<App>,
    h: RequestContext,
    raw: Bytes,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    ops_psp_webhook_core(&a, &t, &h, &raw).await
}

async fn merchant_psp_webhook_http(
    State(a): State<App>,
    h: RequestContext,
    raw: Bytes,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    ops_psp_webhook_core(&a, &t, &h, &raw).await
}

async fn ops_replica_read_http(
    State(a): State<App>,
    h: RequestContext,
) -> Result<(HeaderMap, Json<Value>)> {
    let t = merchant(&a, &h)?;
    let before = veyndo_runtime::read_replica::metrics().and_then(|m| m.replica);
    let store = crate::modular_commerce::kernel_store_for_app(&a);
    let agreements = store
        .list_agreements_replica_read(&t)
        .await
        .map_err(crate::modular_commerce::map_kernel_err)?;
    let after = veyndo_runtime::read_replica::metrics().and_then(|m| m.replica);

    let (
        routed,
        fallback_reason,
        replica_configured,
        in_recovery,
        admitting,
        replica_lag_ms,
        max_safe_lag_ms,
        replica_reads,
        fallbacks_json,
    ) = match after {
        Some(snap) => {
            let prev_reads = before.as_ref().map_or(0, |b| b.replica_reads);
            if snap.replica_reads > prev_reads {
                (
                    "replica",
                    None,
                    snap.configured,
                    snap.in_recovery,
                    snap.admitting,
                    snap.lag_ms,
                    Some(snap.max_lag_ms),
                    snap.replica_reads,
                    serde_json::to_value(&snap.fallbacks).unwrap_or_else(|_| json!({})),
                )
            } else {
                let prev_fb = before.as_ref().map(|b| &b.fallbacks);
                let inc_reason = snap
                    .fallbacks
                    .iter()
                    .find(|(k, v)| prev_fb.and_then(|m| m.get(*k)).copied().unwrap_or(0) < **v)
                    .map(|(k, _)| (*k).to_string())
                    .or_else(|| Some("primary_fallback".into()));
                (
                    "primary",
                    inc_reason,
                    snap.configured,
                    snap.in_recovery,
                    snap.admitting,
                    snap.lag_ms,
                    Some(snap.max_lag_ms),
                    snap.replica_reads,
                    serde_json::to_value(&snap.fallbacks).unwrap_or_else(|_| json!({})),
                )
            }
        }
        None => (
            "primary",
            Some("unconfigured".into()),
            false,
            false,
            false,
            None,
            None,
            0,
            json!({}),
        ),
    };

    let mut headers = HeaderMap::new();
    headers.insert(
        "x-veyndo-routed",
        HeaderValue::from_str(routed).unwrap_or_else(|_| HeaderValue::from_static("primary")),
    );
    Ok((
        headers,
        Json(json!({
            "routedTarget": routed,
            "fallbackReason": fallback_reason,
            "replicaConfigured": replica_configured,
            "inRecovery": in_recovery,
            "admitting": admitting,
            "replicaLagMs": replica_lag_ms,
            "maxSafeLagMs": max_safe_lag_ms,
            "replicaReads": replica_reads,
            "fallbacks": fallbacks_json,
            "linearizable": routed == "primary",
            "agreementsCount": agreements.len(),
        })),
    ))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct FrameQuery {
    /// Pass for one artifact that is not public; see `glass_ops_quality::frame_url`.
    pass: Option<String>,
}

/// Serves an operator-promoted signed Glass HTML bundle in an opaque response-enforced sandbox
/// (`SandboxedAppDocument`: `sandbox allow-scripts`, `connect-src 'none'`, never `allow-same-origin`).
async fn glass_frame_document_http(
    State(a): State<App>,
    h: RequestContext,
    Path((t, surface, digest)): Path<(String, String, String)>,
    Query(query): Query<FrameQuery>,
) -> Result<axum::response::Response> {
    use veyndo_app_platform::http::ui_documents::sandboxed;
    use veyndo_runtime::tenant_scope::{Scope, scoped};
    validate_tenant(&t)?;
    if let Ok(scoped_t) = tenant(&h)
        && scoped_t != t
    {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "cross-tenant glass frame denied".into(),
        ));
    }
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(bad("invalid artifact digest"));
    }
    let scope = Scope::Tenant(t.clone());
    if let Some(pass) = &query.pass {
        if !quality::frame_pass_valid(&a, &t, &digest, pass) {
            return Err(Error(
                StatusCode::FORBIDDEN,
                "invalid or expired frame pass".into(),
            ));
        }
        let html = scoped(scope, quality::candidate_document(&a, &t, &digest)).await?;
        return Ok(sandboxed(html));
    }
    check_public_surface(&surface)?;
    let html = scoped(scope, async {
        let mut tx = a.core.db.begin().await?;
        let active = get_active_deployment(&mut tx, &t, &surface).await?;
        tx.commit().await?;
        let missing = |what: &str| Error(StatusCode::NOT_FOUND, what.into());
        let (_, art) = active
            .filter(|(dep, _)| dep.active_digest == digest)
            .ok_or_else(|| missing("active glass deployment not found for digest"))?;
        art.source_files[DOCUMENT]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| missing("glass bundle missing its document"))
    })
    .await?;
    Ok(sandboxed(html))
}

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/glass/runs/{id}",
            &[("GET", "channels.read")],
            get(glass_get_run_http),
        )
        .secure_route(
            "/api/merchant/commerce/glass/artifacts",
            &[("GET", "channels.read")],
            get(glass_list_artifacts_http),
        )
        .secure_route(
            "/api/merchant/commerce/glass/artifacts/{digest}",
            &[("GET", "channels.read")],
            get(glass_get_artifact_http),
        )
        .secure_route(
            "/api/merchant/commerce/glass/promote",
            &[("POST", "channels.manage")],
            post(glass_promote_http),
        )
        .secure_route(
            "/api/merchant/commerce/glass/rollback",
            &[("POST", "channels.manage")],
            post(glass_rollback_http),
        )
        .secure_route(
            "/api/merchant/commerce/glass/active",
            &[("GET", "orders.read")],
            get(glass_merchant_active_http),
        )
        .secure_route(
            "/api/merchant/commerce/ops/traces/{traceId}",
            &[("GET", "settings.read")],
            get(ops_get_trace_http),
        )
        .secure_route(
            "/api/merchant/commerce/ops/psp/webhook",
            &[("POST", "payments.manage")],
            post(merchant_psp_webhook_http),
        )
        .secure_route(
            "/api/merchant/commerce/ops/replica-read",
            &[("GET", "orders.read")],
            get(ops_replica_read_http),
        )
        .route(
            "/store-api/commerce/glass/active",
            get(glass_storefront_active_http),
        )
        .route(
            "/store-api/commerce/glass/frame/{tenant}/{surface}/{digest}",
            get(glass_frame_document_http),
        )
        .route(
            "/store-api/commerce/ops/psp/webhook",
            post(store_psp_webhook_http),
        )
        .merge(crate::glass_ops_build::router())
        .merge(crate::glass_ops_studio::router())
        .merge(crate::glass_ops_handover::router())
        .merge(quality::router())
}

#[cfg(test)]
mod timed_signature_tests {
    use super::{sign_timed, verify_timed};
    use axum::http::StatusCode;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn now_epoch() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64
    }

    #[test]
    fn accepts_fresh_signature_and_rejects_stale_future_extreme_or_forged() {
        let secret = "test-webhook-secret-xyz";
        let body = br#"{"eventId":"evt-1","eventType":"payment.refunded"}"#;
        let now = now_epoch();

        let fresh_sig = sign_timed(secret, now, body);
        assert!(
            verify_timed(
                secret,
                &format!("t={now},v1={fresh_sig}"),
                body,
                "PSP webhook"
            )
            .is_ok()
        );

        for (label, ts) in [
            ("stale_fixed_epoch", 1_700_000_000_i64),
            ("stale_past_301s", now - 301),
            ("future_301s", now + 301),
            ("extreme_i64_min", i64::MIN),
            ("extreme_i64_max", i64::MAX),
        ] {
            let sig = sign_timed(secret, ts, body);
            let err = verify_timed(secret, &format!("t={ts},v1={sig}"), body, "PSP webhook")
                .expect_err("out-of-window timestamp must be rejected");
            assert_eq!(err.0, StatusCode::UNAUTHORIZED, "{label}");
            assert!(err.1.contains("stale PSP webhook signature"), "{label}");
        }

        let bad_err = verify_timed(secret, &format!("t={now},v1=0000dead"), body, "PSP webhook")
            .expect_err("forged signature must be rejected");
        assert_eq!(bad_err.0, StatusCode::UNAUTHORIZED);
    }
}
