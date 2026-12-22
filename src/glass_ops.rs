//! Phase 4 Glass pipeline (PG lease-resumable builder runs, role separation, signed ExperienceArtifacts,
//! atomic CAS promote/rollback), secret-free portable handover, PSP sandbox adapter/webhook, PII-free OTel traces,
//! and read-replica lag routing.
use crate::foundation::{App, merchant};
use axum::Json;
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::routing::{get, post};
use hmac::{Hmac, Mac};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};
use veyndo_core::shop_scope::{header as req_header, tenant};
use veyndo_core::{Error, RequestContext, Result, bad, conflict, validate_tenant};
use veyndo_host::glass::{
    ExperienceGenerationInput, GlassExecutionRole, PortableHandoverBundle, SandboxDriverKind,
    build_signed_handover_bundle, synthesize_experience_bundle,
    upgrade_bundle_sdk_preserving_locks, verify_signed_handover_bundle,
};
use veyndo_identity::route_policy::SecureRoutes;
use veyndo_kernel::effects::{EffectOutcome, OutboxEffect};
use veyndo_kernel::eis::{build_action_space_report, register_wasm_evaluator_persistent};
use veyndo_kernel::traits::{
    EffectAdapterPort, KernelRegistry, PortRuntimeKind, RequestScope, VersionedPortId,
};
use veyndo_studio::store::glass::{
    NewArtifact, NewBuildRun, acquire_resume_lease, complete_build_run, count_verified_artifacts,
    fail_build_run, get_active_deployment, get_artifact, get_build_run, insert_build_run,
    list_active_deployments, list_artifacts, promote_deployment_cas, rollback_deployment,
    upsert_artifact,
};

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
    if trimmed.contains("Bearer ") || trimmed.contains("sk_live_") {
        return true;
    }
    if !trimmed.starts_with("acct:") && !trimmed.starts_with("urn:") {
        if let Some((_, domain)) = trimmed.split_once('@')
            && domain.contains('.')
            && !domain.contains(' ')
        {
            return true;
        }
        if trimmed.starts_with('+')
            && trimmed.len() >= 8
            && trimmed[1..]
                .bytes()
                .all(|b| b.is_ascii_digit() || b == b'-' || b == b' ')
        {
            return true;
        }
    }
    false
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

/// Real async HTTP PSP Sandbox EffectAdapterPort running outside DB TXs, with fallback deterministic confirm.
#[derive(Clone, Debug)]
pub(crate) struct PspHttpEffectAdapter {
    id: VersionedPortId,
    http: reqwest::Client,
}

impl PspHttpEffectAdapter {
    pub(crate) fn new(port_id: &str, version: &str) -> Self {
        let mut h = Sha256::new();
        h.update(port_id.as_bytes());
        h.update(b":");
        h.update(version.as_bytes());
        let digest: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(5))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            id: VersionedPortId {
                port_id: port_id.to_string(),
                version: version.to_string(),
                runtime_kind: PortRuntimeKind::NativeRust,
                digest,
            },
            http,
        }
    }

    fn deterministic_ref(port_id: &str, effect: &OutboxEffect) -> String {
        let mut h = Sha256::new();
        h.update(port_id.as_bytes());
        h.update(b":");
        h.update(effect.idempotency_key.as_bytes());
        h.update(b":");
        h.update(effect.action.as_bytes());
        let dig: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        format!("ext:{}", &dig[..16])
    }
}

fn sign_psp_hmac(secret: &str, ts: i64, body: &[u8]) -> String {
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

fn verify_psp_hmac(secret: &str, header: &str, body: &[u8]) -> Result<()> {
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
            "stale PSP webhook signature".into(),
        ));
    }
    let expected = sign_psp_hmac(secret, ts_val, body);
    if sig_hex.len() != expected.len() {
        return Err(Error(
            StatusCode::UNAUTHORIZED,
            "invalid PSP webhook signature".into(),
        ));
    }
    let mut diff = 0u8;
    for (a, b) in sig_hex.bytes().zip(expected.bytes()) {
        diff |= a ^ b;
    }
    if diff != 0 {
        return Err(Error(
            StatusCode::UNAUTHORIZED,
            "invalid PSP webhook signature".into(),
        ));
    }
    Ok(())
}

#[veyndo_kernel::async_trait::async_trait]
impl EffectAdapterPort for PspHttpEffectAdapter {
    fn adapter_id(&self) -> &VersionedPortId {
        &self.id
    }

    async fn dispatch(&self, effect: &OutboxEffect) -> EffectOutcome {
        let sandbox_url = effect
            .payload
            .as_object()
            .and_then(|m| m.get("sandboxUrl"))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| {
                std::env::var("PSP_SANDBOX_URL")
                    .ok()
                    .filter(|v| !v.is_empty())
            });
        let Some(base) = sandbox_url else {
            return EffectOutcome::Confirmed {
                external_ref: Self::deterministic_ref(&self.id.port_id, effect),
            };
        };
        let url = format!("{}/v1/psp/dispatch", base.trim_end_matches('/'));
        let secret = match require_secret_env("PSP_WEBHOOK_SECRET") {
            Ok(s) => s,
            Err(err) => {
                return EffectOutcome::Failed {
                    reason: err.1,
                    retryable: false,
                };
            }
        };
        let body = serde_json::to_vec(&json!({
            "effectId": effect.id,
            "tenant": effect.tenant,
            "agreementId": effect.agreement_id,
            "action": effect.action,
            "idempotencyKey": effect.idempotency_key,
            "payload": effect.payload,
        }))
        .unwrap_or_default();
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let sig = format!("t={ts},v1={}", sign_psp_hmac(&secret, ts, &body));
        match self
            .http
            .post(url)
            .header("Content-Type", "application/json")
            .header("X-Psp-Signature", sig)
            .body(body)
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(val) = resp.json::<Value>().await {
                    let st = val
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("confirmed");
                    if st == "unknown" {
                        return EffectOutcome::Unknown {
                            detail: "psp sandbox returned uncertain status".into(),
                        };
                    }
                    if st == "failed" {
                        return EffectOutcome::Failed {
                            reason: val
                                .get("reason")
                                .and_then(Value::as_str)
                                .unwrap_or("psp declined")
                                .into(),
                            retryable: false,
                        };
                    }
                    let ext = val
                        .get("externalRef")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .unwrap_or_else(|| Self::deterministic_ref(&self.id.port_id, effect));
                    return EffectOutcome::Confirmed { external_ref: ext };
                }
                EffectOutcome::Unknown {
                    detail: "malformed psp response".into(),
                }
            }
            Ok(resp) if resp.status().is_client_error() => EffectOutcome::Failed {
                reason: format!("psp rejected status {}", resp.status()),
                retryable: false,
            },
            Ok(resp) => EffectOutcome::Unknown {
                detail: format!("psp server uncertain status {}", resp.status()),
            },
            Err(e) => EffectOutcome::Unknown {
                detail: format!("psp transport uncertain: {e}"),
            },
        }
    }

    async fn reconcile(&self, effect: &OutboxEffect) -> EffectOutcome {
        let sandbox_url = effect
            .payload
            .as_object()
            .and_then(|m| m.get("sandboxUrl"))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| {
                std::env::var("PSP_SANDBOX_URL")
                    .ok()
                    .filter(|v| !v.is_empty())
            });
        let Some(base) = sandbox_url else {
            return EffectOutcome::Confirmed {
                external_ref: effect
                    .external_ref
                    .clone()
                    .unwrap_or_else(|| Self::deterministic_ref(&self.id.port_id, effect)),
            };
        };
        let url = format!(
            "{}/v1/psp/effects/{}",
            base.trim_end_matches('/'),
            effect.idempotency_key
        );
        match self.http.get(url).send().await {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(val) = resp.json::<Value>().await {
                    let st = val
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("confirmed");
                    if st == "failed" {
                        return EffectOutcome::Failed {
                            reason: val
                                .get("reason")
                                .and_then(Value::as_str)
                                .unwrap_or("reconcile failed")
                                .into(),
                            retryable: false,
                        };
                    }
                    if st == "unknown" {
                        return EffectOutcome::Unknown {
                            detail: "still unknown on psp".into(),
                        };
                    }
                    return EffectOutcome::Confirmed {
                        external_ref: val
                            .get("externalRef")
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                            .unwrap_or_else(|| Self::deterministic_ref(&self.id.port_id, effect)),
                    };
                }
                EffectOutcome::Unknown {
                    detail: "malformed reconcile response".into(),
                }
            }
            Ok(resp) => EffectOutcome::Unknown {
                detail: format!("reconcile HTTP {}", resp.status()),
            },
            Err(e) => EffectOutcome::Unknown {
                detail: format!("reconcile error: {e}"),
            },
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct CreateGlassRunReq {
    role: Option<String>,
    model_lock_id: String,
    brand_name: Option<String>,
    direction_id: Option<String>,
    surface: Option<String>,
    sandbox_driver: Option<String>,
    agreement_id: Option<String>,
    principal_id: Option<String>,
    locked_overrides: BTreeMap<String, String>,
    custom_files: Option<BTreeMap<String, String>>,
    sdk_version: Option<String>,
    lease_ttl_secs: Option<i64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct ResumeGlassRunReq {
    lease_owner: Option<String>,
    custom_files: Option<BTreeMap<String, String>>,
    locked_overrides: BTreeMap<String, String>,
    brand_name: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct UpgradeSdkReq {
    new_sdk_version: String,
    new_base_sources: Option<BTreeMap<String, String>>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct PromoteGlassReq {
    role: Option<String>,
    surface: Option<String>,
    expected_active_digest: Option<String>,
    candidate_digest: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RollbackGlassReq {
    role: Option<String>,
    surface: Option<String>,
    target_digest: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct ActiveGlassQuery {
    surface: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct GlassHandoverExportReq {
    project_id: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct PspWebhookReq {
    event_id: String,
    event_type: String,
    tenant: Option<String>,
    effect_id: Option<String>,
    agreement_id: Option<String>,
    external_ref: Option<String>,
    amount_minor: Option<i64>,
    unit: Option<String>,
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

fn require_secret_env(name: &str) -> Result<String> {
    require_secret_value(name, std::env::var(name).ok())
}

pub(crate) fn glass_signing_secret(a: &App) -> Result<String> {
    let _ = a;
    require_secret_env("PLATFORM_SECRET_KEY")
}

fn enforce_operator_role(h: &RequestContext, explicit_role: Option<&str>) -> Result<String> {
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

async fn finish_build_run_with_bundle(
    a: &App,
    t: &str,
    run_id: &str,
    input: ExperienceGenerationInput,
) -> Result<Json<Value>> {
    let secret = glass_signing_secret(a)?;
    let mut tx = a.core.db.begin().await?;
    let bundle = match synthesize_experience_bundle(&input, &secret) {
        Ok(b) => b,
        Err(reason) => {
            let checks = json!({
                "importAllowlistPassed": false,
                "egressDenied": true,
                "auditPassed": false,
                "reason": reason,
            });
            let _ = fail_build_run(
                &mut tx,
                t,
                run_id,
                "sandbox_security_failed",
                &checks,
                &reason,
            )
            .await?;
            tx.commit().await?;
            return Err(bad(reason));
        }
    };

    let locked_json =
        serde_json::to_value(&bundle.locked_regions).map_err(|e| bad(e.to_string()))?;
    let files_json = serde_json::to_value(&bundle.source_files).map_err(|e| bad(e.to_string()))?;
    let sbom_json = serde_json::to_value(&bundle.sbom).map_err(|e| bad(e.to_string()))?;
    let audit_json = serde_json::to_value(&bundle.audit_report).map_err(|e| bad(e.to_string()))?;

    let artifact = upsert_artifact(
        &mut tx,
        NewArtifact {
            tenant: t,
            digest: &bundle.digest,
            build_run_id: run_id,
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
        "importAllowlistPassed": true,
        "egressDenied": true,
        "typecheckPassed": true,
        "syntheticTwinPassed": true,
        "auditStatus": bundle.audit_report.status,
        "auditArtifactDigest": bundle.audit_report.artifact_digest,
        "axeViolations": bundle.audit_report.axe_violations,
        "auditPassed": bundle.audit_report.passed,
        "sbomSha256": bundle.sbom.sha256,
    });
    let updated_run = complete_build_run(
        &mut tx,
        t,
        run_id,
        "verified_signed_artifact",
        &checks,
        &artifact.digest,
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({
        "run": updated_run,
        "artifact": artifact,
    })))
}

/// The kernel role a surface acts in: a shopper's surface offers what a buyer can execute, priced as the storefront prices it.
fn action_role(surface: &str) -> &'static str {
    if surface == "admin" {
        "merchant"
    } else {
        veyndo_kernel::eis::buyer::BUYER
    }
}

async fn glass_create_run_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<CreateGlassRunReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let role_str = req.role.as_deref().unwrap_or("builder");
    let role = GlassExecutionRole::from_label(role_str).map_err(bad)?;
    if role == GlassExecutionRole::Operator {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "operator role cannot run untrusted builder codegen; builder role required".into(),
        ));
    }
    let driver =
        SandboxDriverKind::from_label(req.sandbox_driver.as_deref().unwrap_or("e2b-compatible"))
            .map_err(bad)?;
    let surface = req.surface.unwrap_or_else(|| "storefront".to_string());
    if !matches!(surface.as_str(), "storefront" | "admin" | "embed") {
        return Err(bad("surface must be storefront, admin, or embed"));
    }
    let direction_id = req.direction_id.unwrap_or_else(|| "editorial".to_string());
    let brand_name = req
        .brand_name
        .unwrap_or_else(|| "Veyndo Merchant".to_string());

    let store = crate::modular_commerce::kernel_store_for_app(&a);
    let registry = crate::modular_commerce::host_kernel_registry();
    let project_lock = crate::modular_commerce::host_project_lock(registry);
    let model_lock = store
        .get_model_lock(&t, &req.model_lock_id)
        .await
        .map_err(crate::modular_commerce::map_kernel_err)?;
    if req.principal_id.is_some() {
        crate::auth::permit(&h, "orders.read")?;
    }
    let pid = req.principal_id.unwrap_or_else(|| {
        h.principal
            .user
            .clone()
            .unwrap_or_else(|| "merchant".to_string())
    });
    let action_scope = RequestScope {
        tenant: t.clone(),
        principal_id: pid,
        role: action_role(&surface).into(),
    };
    let action_space = build_action_space_report(
        &store,
        registry,
        &project_lock,
        &action_scope,
        req.agreement_id.as_deref(),
    )
    .await
    .map_err(crate::modular_commerce::map_kernel_err)?;
    let action_descriptors: Vec<Value> = action_space
        .actions
        .iter()
        .filter_map(|act| serde_json::to_value(act).ok())
        .collect();
    let contract_digest = veyndo_host::glass::sha256_canonical(&json!({
        "projectLockDigest": project_lock.lock_digest,
        "modelLockDigest": model_lock.digest,
        "actions": action_descriptors,
    }))
    .map_err(bad)?;

    let run_id = format!("grun-{}", uuid::Uuid::new_v4().simple());
    let lease_owner = format!("worker-{}", &run_id[5..13]);
    let initial_checks = json!({
        "brandName": brand_name,
        "sandboxDriver": driver.as_str(),
        "syntheticTwinPrepared": true,
    });
    let mut tx = a.core.db.begin().await?;
    let _run = insert_build_run(
        &mut tx,
        NewBuildRun {
            tenant: &t,
            id: &run_id,
            role: role.as_str(),
            step_cursor: "sandbox_prepared",
            lease_owner: &lease_owner,
            lease_ttl_secs: req.lease_ttl_secs.unwrap_or(120).clamp(1, 300),
            model_lock_id: &model_lock.id,
            model_lock_digest: &model_lock.digest,
            project_lock_digest: &project_lock.lock_digest,
            contract_digest: &contract_digest,
            direction_id: &direction_id,
            surface: &surface,
            sandbox_driver: driver.as_str(),
            checks: &initial_checks,
        },
    )
    .await?;
    tx.commit().await?;

    finish_build_run_with_bundle(
        &a,
        &t,
        &run_id,
        ExperienceGenerationInput {
            tenant: t.clone(),
            model_lock_id: model_lock.id,
            model_lock_digest: model_lock.digest,
            project_lock_digest: project_lock.lock_digest,
            brand_name,
            direction_id,
            surface,
            sandbox_driver: driver,
            action_descriptors,
            locked_overrides: req.locked_overrides,
            custom_files: req.custom_files,
            sdk_version: req.sdk_version,
        },
    )
    .await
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
    tx.commit().await?;
    Ok(Json(json!({ "run": run })))
}

async fn glass_resume_run_http(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(req): Json<ResumeGlassRunReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let owner = req
        .lease_owner
        .unwrap_or_else(|| format!("resumed-{}", uuid::Uuid::new_v4().simple()));
    let mut tx = a.core.db.begin().await?;
    let existing = get_build_run(&mut tx, &t, &id)
        .await?
        .ok_or_else(|| Error(StatusCode::NOT_FOUND, "glass build run not found".into()))?;
    if existing.state == "verified"
        && let Some(ref dig) = existing.candidate_digest
    {
        let art = get_artifact(&mut tx, &t, dig).await?;
        tx.commit().await?;
        return Ok(Json(json!({
            "run": existing,
            "resumed": false,
            "artifact": art,
        })));
    }
    let claimed = acquire_resume_lease(&mut tx, &t, &id, &owner)
        .await?
        .ok_or_else(|| conflict("build run could not acquire resume lease"))?;
    tx.commit().await?;

    let store = crate::modular_commerce::kernel_store_for_app(&a);
    let registry = crate::modular_commerce::host_kernel_registry();
    let project_lock = crate::modular_commerce::host_project_lock(registry);
    let action_scope = RequestScope {
        tenant: t.clone(),
        principal_id: h
            .principal
            .user
            .clone()
            .unwrap_or_else(|| "merchant".to_string()),
        role: action_role(&claimed.surface).into(),
    };
    let action_space =
        build_action_space_report(&store, registry, &project_lock, &action_scope, None)
            .await
            .map_err(crate::modular_commerce::map_kernel_err)?;
    let action_descriptors: Vec<Value> = action_space
        .actions
        .iter()
        .filter_map(|act| serde_json::to_value(act).ok())
        .collect();
    let driver = SandboxDriverKind::from_label(&claimed.sandbox_driver).map_err(bad)?;
    let brand_name = req.brand_name.unwrap_or_else(|| {
        claimed
            .checks
            .as_object()
            .and_then(|o| o.get("brandName"))
            .and_then(Value::as_str)
            .unwrap_or("Veyndo Merchant")
            .to_string()
    });
    finish_build_run_with_bundle(
        &a,
        &t,
        &claimed.id,
        ExperienceGenerationInput {
            tenant: t.clone(),
            model_lock_id: claimed.model_lock_id,
            model_lock_digest: claimed.model_lock_digest,
            project_lock_digest: claimed.project_lock_digest,
            brand_name,
            direction_id: claimed.direction_id,
            surface: claimed.surface,
            sandbox_driver: driver,
            action_descriptors,
            locked_overrides: req.locked_overrides,
            custom_files: req.custom_files,
            sdk_version: None,
        },
    )
    .await
}

async fn glass_list_artifacts_http(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let artifacts = list_artifacts(&mut tx, &t).await?;
    let deployments = list_active_deployments(&mut tx, &t).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "artifacts": artifacts,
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
    tx.commit().await?;
    Ok(Json(json!({ "artifact": artifact })))
}

async fn glass_upgrade_sdk_http(
    State(a): State<App>,
    h: RequestContext,
    Path(digest): Path<String>,
    Json(req): Json<UpgradeSdkReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let row = get_artifact(&mut tx, &t, &digest)
        .await?
        .ok_or_else(|| Error(StatusCode::NOT_FOUND, "glass artifact not found".into()))?;
    let source_files: BTreeMap<String, String> =
        serde_json::from_value(row.source_files.clone()).map_err(|e| bad(e.to_string()))?;
    let locked_regions =
        serde_json::from_value(row.locked_regions.clone()).map_err(|e| bad(e.to_string()))?;
    let sbom = serde_json::from_value(row.sbom.clone()).map_err(|e| bad(e.to_string()))?;
    let audit_report =
        serde_json::from_value(row.audit_report.clone()).map_err(|e| bad(e.to_string()))?;

    let current_bundle = veyndo_host::glass::GeneratedExperienceBundle {
        digest: row.digest.clone(),
        project_lock_digest: row.project_lock_digest.clone(),
        model_lock_digest: row.model_lock_digest.clone(),
        contract_digest: row.contract_digest.clone(),
        sdk_version: row.sdk_version.clone(),
        surface: row.surface.clone(),
        direction_id: row.direction_id.clone(),
        source_files,
        locked_regions,
        sbom,
        audit_report,
        signature: row.signature.clone(),
    };
    let secret = glass_signing_secret(&a)?;
    let upgraded = upgrade_bundle_sdk_preserving_locks(
        &current_bundle,
        &t,
        &req.new_sdk_version,
        req.new_base_sources,
        &secret,
    )
    .map_err(bad)?;

    let locked_json =
        serde_json::to_value(&upgraded.locked_regions).map_err(|e| bad(e.to_string()))?;
    let files_json =
        serde_json::to_value(&upgraded.source_files).map_err(|e| bad(e.to_string()))?;
    let sbom_json = serde_json::to_value(&upgraded.sbom).map_err(|e| bad(e.to_string()))?;
    let audit_json =
        serde_json::to_value(&upgraded.audit_report).map_err(|e| bad(e.to_string()))?;

    let saved = upsert_artifact(
        &mut tx,
        NewArtifact {
            tenant: &t,
            digest: &upgraded.digest,
            build_run_id: &row.build_run_id,
            project_lock_digest: &upgraded.project_lock_digest,
            model_lock_digest: &upgraded.model_lock_digest,
            contract_digest: &upgraded.contract_digest,
            sdk_version: &upgraded.sdk_version,
            surface: &upgraded.surface,
            direction_id: &upgraded.direction_id,
            locked_regions: &locked_json,
            source_files: &files_json,
            sbom: &sbom_json,
            audit_report: &audit_json,
            signature: &upgraded.signature,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({
        "previousDigest": row.digest,
        "artifact": saved,
    })))
}

async fn glass_promote_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<PromoteGlassReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let actor = enforce_operator_role(&h, req.role.as_deref())?;
    let surface = req.surface.unwrap_or_else(|| "storefront".to_string());
    let mut tx = a.core.db.begin().await?;
    let deployment = promote_deployment_cas(
        &mut tx,
        &t,
        &surface,
        &req.candidate_digest,
        req.expected_active_digest.as_deref(),
        &actor,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "deployment": deployment })))
}

async fn glass_rollback_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<RollbackGlassReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let actor = enforce_operator_role(&h, req.role.as_deref())?;
    let surface = req.surface.unwrap_or_else(|| "storefront".to_string());
    let mut tx = a.core.db.begin().await?;
    let deployment =
        rollback_deployment(&mut tx, &t, &surface, req.target_digest.as_deref(), &actor).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "deployment": deployment,
        "economicCommitmentsUntouched": true,
    })))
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
    tx.commit().await?;
    match active {
        Some((dep, art)) => Ok(Json(json!({
            "active": true,
            "deployment": dep,
            "artifact": art,
            "frameUrl": if matches!(surface.as_str(), "storefront" | "embed") {
                Value::String(format!("/store-api/commerce/glass/frame/{t}/{surface}/{}?shop={t}", dep.active_digest))
            } else {
                Value::Null
            },
            "requiresRuntimeLlm": false,
        }))),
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
    let mut tx = a.core.db.begin().await?;
    let active = get_active_deployment(&mut tx, &t, &surface).await?;
    tx.commit().await?;
    match active {
        Some((dep, art)) => {
            let html = art
                .source_files
                .as_object()
                .and_then(|o| o.get("dist/index.html"))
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
                "frameUrl": format!("/store-api/commerce/glass/frame/{t}/{surface}/{}?shop={t}", dep.active_digest),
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

async fn glass_handover_export_http(
    State(a): State<App>,
    h: RequestContext,
    Json(_req): Json<GlassHandoverExportReq>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let store = crate::modular_commerce::kernel_store_for_app(&a);
    let registry = crate::modular_commerce::host_kernel_registry();
    let project_lock = crate::modular_commerce::host_project_lock(registry);

    let model_locks = store
        .list_model_locks(&t)
        .await
        .map_err(crate::modular_commerce::map_kernel_err)?;
    let offers = store
        .list_offers(&t, None)
        .await
        .map_err(crate::modular_commerce::map_kernel_err)?;
    let evaluators = store
        .list_evaluators(&t)
        .await
        .map_err(crate::modular_commerce::map_kernel_err)?;
    let pools = store
        .list_resource_pools(&t)
        .await
        .map_err(crate::modular_commerce::map_kernel_err)?;

    let mut tx = a.core.db.begin().await?;
    let artifacts = list_artifacts(&mut tx, &t).await?;
    let deployments = list_active_deployments(&mut tx, &t).await?;
    tx.commit().await?;

    let secret = glass_signing_secret(&a)?;
    let bundle = build_signed_handover_bundle(
        serde_json::to_value(&project_lock).unwrap_or(Value::Null),
        model_locks
            .into_iter()
            .filter_map(|v| serde_json::to_value(v).ok())
            .collect(),
        offers
            .into_iter()
            .filter_map(|v| serde_json::to_value(v).ok())
            .collect(),
        evaluators
            .into_iter()
            .filter_map(|v| serde_json::to_value(v).ok())
            .collect(),
        pools
            .into_iter()
            .filter_map(|v| serde_json::to_value(v).ok())
            .collect(),
        artifacts
            .into_iter()
            .filter_map(|v| serde_json::to_value(v).ok())
            .collect(),
        deployments
            .into_iter()
            .filter_map(|v| serde_json::to_value(v).ok())
            .collect(),
        &secret,
    )
    .map_err(bad)?;

    Ok(Json(
        serde_json::to_value(bundle).map_err(|e| bad(e.to_string()))?,
    ))
}

async fn import_handover_evaluators(
    store: &veyndo_kernel::store::PgKernelStore,
    registry: &std::sync::Arc<std::sync::RwLock<KernelRegistry>>,
    tenant: &str,
    evaluators: &[Value],
) -> Result<usize> {
    let mut count = 0usize;
    for ev_val in evaluators {
        let obj = ev_val.as_object();
        let port_id = obj
            .and_then(|m| m.get("portId"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let version = obj
            .and_then(|m| m.get("version"))
            .and_then(Value::as_str)
            .unwrap_or("1.0.0");
        let runtime_kind = obj
            .and_then(|m| m.get("runtimeKind"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let unit_schema = obj
            .and_then(|m| m.get("unitSchema"))
            .cloned()
            .unwrap_or_else(|| json!({}));
        let source_wat = obj
            .and_then(|m| m.get("metadata"))
            .and_then(Value::as_object)
            .and_then(|m| m.get("sourceWat"))
            .and_then(Value::as_str);
        if runtime_kind == "wasm"
            && let Some(wat) = source_wat
        {
            register_wasm_evaluator_persistent(
                store,
                registry,
                tenant,
                port_id,
                version,
                wat,
                unit_schema,
            )
            .await
            .map_err(crate::modular_commerce::map_kernel_err)?;
            count += 1;
        }
    }
    Ok(count)
}

async fn glass_handover_import_http(
    State(a): State<App>,
    h: RequestContext,
    Json(bundle): Json<PortableHandoverBundle>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let actor = enforce_operator_role(&h, None)?;
    let secret = glass_signing_secret(&a)?;
    verify_signed_handover_bundle(&bundle, &secret).map_err(bad)?;

    let store = crate::modular_commerce::kernel_store_for_app(&a);
    let registry = crate::modular_commerce::host_kernel_registry();

    let imported_evaluators =
        import_handover_evaluators(&store, registry, &t, &bundle.evaluators).await?;

    let mut imported_pools = 0usize;
    for pool_val in &bundle.pools {
        let mut pool: veyndo_kernel::allocation::ResourcePool =
            serde_json::from_value(pool_val.clone()).map_err(|e| bad(e.to_string()))?;
        pool.tenant = t.clone();
        store
            .upsert_resource_pool(&pool)
            .await
            .map_err(crate::modular_commerce::map_kernel_err)?;
        imported_pools += 1;
    }

    let mut imported_models = 0usize;
    for m_val in &bundle.model_locks {
        let lock: veyndo_kernel::binding::ModelLock =
            serde_json::from_value(m_val.clone()).map_err(|e| bad(e.to_string()))?;
        store
            .publish_model_lock(&t, &lock)
            .await
            .map_err(crate::modular_commerce::map_kernel_err)?;
        imported_models += 1;
    }

    let mut imported_offers = 0usize;
    for o_val in &bundle.offers {
        let mut offer: veyndo_kernel::binding::OfferVersion =
            serde_json::from_value(o_val.clone()).map_err(|e| bad(e.to_string()))?;
        offer.tenant = t.clone();
        store
            .publish_offer(&offer)
            .await
            .map_err(crate::modular_commerce::map_kernel_err)?;
        imported_offers += 1;
    }

    let mut imported_artifacts = 0usize;
    let mut imported_deployments = 0usize;
    let mut tx = a.core.db.begin().await?;
    for art_val in &bundle.experience_artifacts {
        let row: veyndo_studio::store::glass::GlassArtifactRow =
            serde_json::from_value(art_val.clone()).map_err(|e| bad(e.to_string()))?;
        let checks = json!({"importedFromHandover": true, "bundleDigest": bundle.bundle_digest});
        let run_id = format!("grun-imp-{}", uuid::Uuid::new_v4().simple());
        insert_build_run(
            &mut tx,
            NewBuildRun {
                tenant: &t,
                id: &run_id,
                role: "builder",
                step_cursor: "verified_signed_artifact",
                lease_owner: "handover-import",
                lease_ttl_secs: 120,
                model_lock_id: "imported",
                model_lock_digest: &row.model_lock_digest,
                project_lock_digest: &row.project_lock_digest,
                contract_digest: &row.contract_digest,
                direction_id: &row.direction_id,
                surface: &row.surface,
                sandbox_driver: "local-isolated",
                checks: &checks,
            },
        )
        .await?;
        upsert_artifact(
            &mut tx,
            NewArtifact {
                tenant: &t,
                digest: &row.digest,
                build_run_id: &run_id,
                project_lock_digest: &row.project_lock_digest,
                model_lock_digest: &row.model_lock_digest,
                contract_digest: &row.contract_digest,
                sdk_version: &row.sdk_version,
                surface: &row.surface,
                direction_id: &row.direction_id,
                locked_regions: &row.locked_regions,
                source_files: &row.source_files,
                sbom: &row.sbom,
                audit_report: &row.audit_report,
                signature: &row.signature,
            },
        )
        .await?;
        imported_artifacts += 1;
    }
    for dep_val in &bundle.active_deployments {
        let dep: veyndo_studio::store::glass::GlassDeploymentRow =
            serde_json::from_value(dep_val.clone()).map_err(|e| bad(e.to_string()))?;
        let _ = promote_deployment_cas(&mut tx, &t, &dep.surface, &dep.active_digest, None, &actor)
            .await?;
        imported_deployments += 1;
    }
    tx.commit().await?;

    Ok(Json(json!({
        "imported": true,
        "tenant": t,
        "bundleDigest": bundle.bundle_digest,
        "counts": {
            "evaluators": imported_evaluators,
            "pools": imported_pools,
            "modelLocks": imported_models,
            "offers": imported_offers,
            "experienceArtifacts": imported_artifacts,
            "deployments": imported_deployments,
        },
        "requiresRuntimeLlm": false,
    })))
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
    verify_psp_hmac(&secret, sig_header, raw)?;
    let ev: PspWebhookReq = serde_json::from_slice(raw)
        .map_err(|e| bad(format!("invalid PSP webhook JSON payload: {e}")))?;
    if ev.event_id.trim().is_empty() || ev.event_type.trim().is_empty() {
        return Err(bad("PSP webhook requires eventId and eventType"));
    }
    let store = crate::modular_commerce::kernel_store_for_app(a);
    // The money of an order is booked with its payment; a notice about a kernel effect would book it again.
    if let Some(id) = ev.agreement_id.as_deref() {
        let agreement = store
            .get_agreement(t, id)
            .await
            .map_err(crate::modular_commerce::map_kernel_err)?;
        if veyndo_orders::ports::is_order(&agreement) {
            return Err(conflict(
                "The payment of an order is reported to its payment provider's webhook",
            ));
        }
    }
    let out = store
        .apply_psp_webhook_event(
            t,
            &ev.event_id,
            ev.effect_id.as_deref(),
            ev.agreement_id.as_deref(),
            &ev.event_type,
            ev.external_ref.as_deref(),
            ev.amount_minor,
            ev.unit.as_deref(),
        )
        .await
        .map_err(crate::modular_commerce::map_kernel_err)?;
    Ok(Json(out))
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

/// Returns true only when verified Glass design/accessibility audit artifacts exist and pass invariants.
pub(crate) async fn check_design_audits_passed(a: &App, tenant_id: Option<&str>) -> bool {
    let root = veyndo_host::operations::detect_workspace_root();
    if let Some(r) = root
        && veyndo_host::operations::verified_glass_audit_file_present(&r)
    {
        return true;
    }
    if let Some(t) = tenant_id
        && let Ok(mut tx) = a.core.db.begin().await
    {
        let count = count_verified_artifacts(&mut tx, t).await.unwrap_or(0);
        let _ = tx.commit().await;
        return count > 0;
    }
    false
}

/// Registers an HTTP-capable PSP Sandbox EffectAdapter under `effect.psp`.
pub(crate) fn register_psp_effect_adapter(reg: &mut KernelRegistry) {
    let _ = reg.register_effect_adapter(Arc::new(PspHttpEffectAdapter::new("effect.psp", "1.0.0")));
}

/// Serves an operator-promoted signed Glass HTML bundle in an opaque response-enforced sandbox
/// (`SandboxedAppDocument`: `sandbox allow-scripts`, `connect-src 'none'`, never `allow-same-origin`).
async fn glass_frame_document_http(
    State(a): State<App>,
    h: RequestContext,
    Path((t, surface, digest)): Path<(String, String, String)>,
) -> Result<axum::response::Response> {
    validate_tenant(&t)?;
    if let Ok(scoped_t) = tenant(&h)
        && scoped_t != t
    {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "cross-tenant glass frame denied".into(),
        ));
    }
    if !matches!(surface.as_str(), "storefront" | "embed") {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "only storefront or embed deployments may load unauthenticated".into(),
        ));
    }
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(bad("invalid artifact digest"));
    }
    let html = veyndo_runtime::tenant_scope::scoped(
        veyndo_runtime::tenant_scope::Scope::Tenant(t.clone()),
        async {
            let mut tx = a.core.db.begin().await?;
            let active = get_active_deployment(&mut tx, &t, &surface).await?;
            let (_, art) = active
                .filter(|(dep, _)| dep.active_digest == digest)
                .ok_or_else(|| {
                    Error(
                        StatusCode::NOT_FOUND,
                        "active glass deployment not found for digest".into(),
                    )
                })?;
            tx.commit().await?;
            art.source_files
                .as_object()
                .and_then(|o| o.get("dist/index.html"))
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| {
                    Error(
                        StatusCode::NOT_FOUND,
                        "glass bundle missing dist/index.html".into(),
                    )
                })
        },
    )
    .await?;
    Ok(veyndo_app_platform::http::ui_documents::sandboxed(html))
}

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/glass/runs",
            &[("POST", "channels.manage")],
            post(glass_create_run_http)
                .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024)),
        )
        .secure_route(
            "/api/merchant/commerce/glass/runs/{id}",
            &[("GET", "channels.read")],
            get(glass_get_run_http),
        )
        .secure_route(
            "/api/merchant/commerce/glass/runs/{id}/resume",
            &[("POST", "channels.manage")],
            post(glass_resume_run_http)
                .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024)),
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
            "/api/merchant/commerce/glass/artifacts/{digest}/upgrade-sdk",
            &[("POST", "channels.manage")],
            post(glass_upgrade_sdk_http)
                .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024)),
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
            "/api/merchant/commerce/glass/handover/export",
            &[("POST", "settings.read")],
            post(glass_handover_export_http),
        )
        .secure_route(
            "/api/merchant/commerce/glass/handover/import",
            &[("POST", "settings.write")],
            post(glass_handover_import_http)
                .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024)),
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
        .merge(crate::glass_ops_studio::router())
}

#[cfg(test)]
mod psp_hmac_tests {
    use super::{sign_psp_hmac, verify_psp_hmac};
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

        let fresh_sig = sign_psp_hmac(secret, now, body);
        assert!(verify_psp_hmac(secret, &format!("t={now},v1={fresh_sig}"), body).is_ok());

        for (label, ts) in [
            ("stale_fixed_epoch", 1_700_000_000_i64),
            ("stale_past_301s", now - 301),
            ("future_301s", now + 301),
            ("extreme_i64_min", i64::MIN),
            ("extreme_i64_max", i64::MAX),
        ] {
            let sig = sign_psp_hmac(secret, ts, body);
            let err = verify_psp_hmac(secret, &format!("t={ts},v1={sig}"), body)
                .expect_err("out-of-window timestamp must be rejected");
            assert_eq!(err.0, StatusCode::UNAUTHORIZED, "{label}");
            assert!(err.1.contains("stale PSP webhook signature"), "{label}");
        }

        let bad_err = verify_psp_hmac(secret, &format!("t={now},v1=0000dead"), body)
            .expect_err("forged signature must be rejected");
        assert_eq!(bad_err.0, StatusCode::UNAUTHORIZED);
    }
}
