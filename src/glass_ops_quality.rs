//! Protocol of the Glass quality runner (`scripts/glass_qa_runner.py`): it leases queued runs, returns the isolated
//! build and the browser measurement of the exact digest, and only its signature is accepted. Merchants queue
//! measurements and read them here.
use crate::foundation::{App, merchant};
use crate::glass_ops::{glass_signing_secret, require_secret_env, sign_timed, verify_timed};
use crate::glass_ops_build::{bundle_from_row, save_bundle};
use crate::glass_ops_checks::{
    AuditRecord, BuildRecord, BuildTools, NetworkProbe, RunChecks, Step, Verdict,
};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::time::{SystemTime, UNIX_EPOCH};
use veyndo_core::shop_scope::{header as req_header, tenant};
use veyndo_core::{Error, RequestContext, Result, bad, conflict, validate_tenant};
use veyndo_host::glass::{
    GeneratedExperienceBundle, SbomComponent, check_seal, complete_custom_bundle, page_of,
    pinned_typescript, protected_region_names, sha256_bytes,
};
use veyndo_host::glass_operations::declared_operations;
use veyndo_host::glass_regions::DOCUMENT;
use veyndo_host::glass_studio::{
    REQUIRED_VIEWPORTS, VisualQaPipelineResult, verify_and_attach_visual_qa,
};
use veyndo_identity::route_policy::SecureRoutes;
use veyndo_runtime::tenant_scope::{Scope, scoped};
use veyndo_studio::store::glass::{
    GlassArtifactRow, GlassBuildRun, NewBuildRun, complete_build_run, fail_build_run, get_artifact,
    get_build_run, insert_build_run, queue_build_run, update_artifact_audit,
};
use veyndo_studio::store::glass_quality::{
    NewAudit, NewScreenshot, Promotion, PromotionBlock, active_audit_counts, claim_quality_run,
    held_quality_run, insert_audit, insert_screenshot, latest_audit, promotion_of, record_build,
    screenshot, unanswered_since,
};

/// Shared with the runner process and nobody else; no API user can sign a measurement.
const RUNNER_KEY: &str = "GLASS_QA_SIGNING_KEY";
const CLAIM: &str = "/api/glass/quality/claim";
/// Three full screenshots and the built page fit into this.
const MEASUREMENT_LIMIT: usize = 24 * 1024 * 1024;
/// How long a pass opens an artifact that is not public.
const FRAME_SECONDS: u64 = 900;

fn denied(code: StatusCode, message: &str) -> Error {
    Error(code, message.into())
}

fn not_found() -> Error {
    denied(StatusCode::NOT_FOUND, "glass artifact not found")
}

/// Where a refusal states its reason and what it concerns, so that Studio explains it in the language of the reader.
pub(crate) fn refusal(reason: &str, name: &str) -> String {
    let name = name.replace('~', "~0").replace('/', "~1");
    format!("/glass/{reason}/{name}")
}

/// Refuses a build or a measurement in a private sandbox. The page verifier has no session, and nobody without one gets
/// in there, so no result could ever come back. `surface` may stay empty when the request names none.
pub(crate) fn within_reach(h: &RequestContext, surface: &str) -> Result<()> {
    if h.access.as_ref().is_none_or(|shop| shop.parent.is_none()) {
        return Ok(());
    }
    Err(Error::conflict_at(
        &refusal("live", surface),
        "The page verifier measures pages of the live shop only; release the sandbox and build the page there".into(),
    ))
}

/// Checks the runner's signature over time, shop, path and body, and returns it for the record.
pub(crate) fn runner_signature(
    h: &RequestContext,
    shop: &str,
    path: &str,
    body: &[u8],
) -> Result<String> {
    let key = require_secret_env(RUNNER_KEY)?;
    let signature = req_header(h, "x-glass-runner-signature").unwrap_or("");
    let message = format!("{shop}.{path}.{}", sha256_bytes(body));
    verify_timed(&key, signature, message.as_bytes(), "Glass runner")?;
    Ok(signature.to_string())
}

fn frame_message(shop: &str, digest: &str) -> String {
    format!("frame.{shop}.{digest}")
}

/// Address of an artifact that is not public: a candidate for the runner, or a merchant's admin surface in the Studio.
/// The server signs and checks the pass itself, so nobody else can issue one.
pub(crate) fn frame_url(a: &App, shop: &str, surface: &str, digest: &str) -> Result<String> {
    let pass = signed_pass(a, &frame_message(shop, digest))?;
    Ok(format!(
        "/store-api/commerce/glass/frame/{shop}/{surface}/{digest}?shop={shop}&pass={pass}"
    ))
}

/// A pass the server gives for what `message` names; it runs out after a quarter of an hour.
pub(crate) fn signed_pass(a: &App, message: &str) -> Result<String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let until = i64::try_from(now + FRAME_SECONDS).map_err(|e| bad(e.to_string()))?;
    let mac = sign_timed(&glass_signing_secret(a)?, until, message.as_bytes());
    Ok(format!("{until}.{mac}"))
}

/// Whether a frame request carries a valid pass for exactly this artifact.
pub(crate) fn frame_pass_valid(a: &App, shop: &str, digest: &str, pass: &str) -> bool {
    pass_valid(a, &frame_message(shop, digest), pass)
}

/// Whether the server itself issued a pass for `message` and it still holds.
pub(crate) fn pass_valid(a: &App, message: &str, pass: &str) -> bool {
    let (Ok(secret), Some((until, mac))) = (glass_signing_secret(a), pass.split_once('.')) else {
        return false;
    };
    let (Ok(until), Ok(now)) = (
        until.parse::<i64>(),
        SystemTime::now().duration_since(UNIX_EPOCH),
    ) else {
        return false;
    };
    let expected = sign_timed(&secret, until, message.as_bytes());
    let same = expected.len() == mac.len()
        && expected
            .bytes()
            .zip(mac.bytes())
            .fold(0, |diff, (a, b)| diff | (a ^ b))
            == 0;
    same && u64::try_from(until).is_ok_and(|until| until >= now.as_secs())
}

/// Whether this installation can measure experiences at all.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Verifier {
    /// The server has the key it shares with the page verifier.
    configured: bool,
    /// Work has waited since then although no verifier took it.
    unanswered_since: Option<String>,
}

impl Verifier {
    /// Whether this installation shares a key with a page verifier, without which no page is built or measured.
    pub(crate) fn configured() -> bool {
        require_secret_env(RUNNER_KEY).is_ok()
    }

    pub(crate) async fn state(a: &App) -> Result<Self> {
        let unanswered_since = scoped(Scope::System, async {
            let mut tx = a.core.db.begin().await?;
            let since = unanswered_since(&mut tx).await?;
            tx.commit().await?;
            Ok::<_, Error>(since)
        })
        .await?;
        Ok(Self {
            configured: Self::configured(),
            unanswered_since,
        })
    }

    /// Why an unmeasured experience stays unmeasured, when the reason is the verifier.
    fn fault(&self) -> Option<String> {
        if !self.configured {
            return Some(format!(
                "{RUNNER_KEY} is not configured, so no page verifier can measure this experience and it cannot go live"
            ));
        }
        self.unanswered_since.as_ref().map(|since| {
            format!(
                "the page verifier has not taken any work since {since}, so this experience is not measured and cannot go live; start the page verifier and the waiting measurement runs"
            )
        })
    }
}

/// Refuses to publish an experience nobody measured, and names a missing or stopped verifier as the reason.
/// The store checks the audit itself again when it promotes.
pub(crate) async fn refuse_unmeasured(a: &App, promotion: Option<&Promotion>) -> Result<()> {
    if promotion.and_then(|p| p.reason) != Some(PromotionBlock::AuditMissing) {
        return Ok(());
    }
    match Verifier::state(a).await?.fault() {
        Some(reason) => Err(conflict(&reason)),
        None => Ok(()),
    }
}

/// One step of work for the runner.
fn work_item(a: &App, run: &GlassBuildRun, artifact: &GlassArtifactRow) -> Result<Value> {
    let frame = artifact.source_files[DOCUMENT]
        .is_string()
        .then(|| frame_url(a, &run.tenant, &artifact.surface, &artifact.digest))
        .transpose()?;
    Ok(json!({
        "tenant": run.tenant,
        "runId": run.id,
        "step": run.step_cursor,
        "lease": run.lease_owner,
        "artifact": {
            "digest": artifact.digest,
            "projectLockDigest": artifact.project_lock_digest,
            "modelLockDigest": artifact.model_lock_digest,
            "contractDigest": artifact.contract_digest,
            "sdkVersion": artifact.sdk_version,
            "surface": artifact.surface,
            "directionId": artifact.direction_id,
            "sourceFiles": artifact.source_files,
            "sbomSha256": bundle_from_row(artifact)?.sbom.sha256,
        },
        "frameUrl": frame,
        "viewports": REQUIRED_VIEWPORTS.map(|(name, width)| json!({ "name": name, "width": width })),
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ClaimReq {
    runner_id: String,
    /// Limits the runner to one shop.
    #[serde(default)]
    tenant: Option<String>,
}

pub(crate) fn parsed<T: serde::de::DeserializeOwned>(raw: &[u8]) -> Result<T> {
    serde_json::from_slice(raw).map_err(|e| bad(format!("invalid runner request: {e}")))
}

pub(crate) fn check_runner_id(id: &str) -> Result<()> {
    let sound = (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    if sound {
        Ok(())
    } else {
        Err(bad(
            "runnerId must be 1 to 64 letters, digits, '-', '_' or '.'",
        ))
    }
}

/// Leases the next queued run of any shop; the runner works for the whole installation.
async fn claim_http(State(a): State<App>, h: RequestContext, raw: Bytes) -> Result<Json<Value>> {
    runner_signature(&h, "", CLAIM, &raw)?;
    let req: ClaimReq = parsed(&raw)?;
    check_runner_id(&req.runner_id)?;
    let lease = format!("{}:{}", req.runner_id, uuid::Uuid::new_v4().simple());
    let work = scoped(Scope::System, async {
        let mut tx = a.core.db.begin().await?;
        let Some(run) = claim_quality_run(&mut tx, &lease, req.tenant.as_deref()).await? else {
            tx.commit().await?;
            return Ok::<_, Error>(Value::Null);
        };
        let artifact = candidate(&mut tx, &run).await?;
        let work = work_item(&a, &run, &artifact)?;
        tx.commit().await?;
        Ok(work)
    })
    .await?;
    Ok(Json(json!({ "work": work })))
}

async fn candidate(conn: &mut PgConnection, run: &GlassBuildRun) -> Result<GlassArtifactRow> {
    let digest = run.candidate_digest.as_deref().ok_or_else(not_found)?;
    get_artifact(conn, &run.tenant, digest)
        .await?
        .ok_or_else(not_found)
}

/// What the isolated build measured. The script text it also returns is not needed here.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MeasuredBuild {
    driver: String,
    image: String,
    image_id: String,
    container_exit_code: i32,
    duration_ms: u64,
    #[serde(default)]
    typecheck_exit_code: Option<i32>,
    #[serde(default)]
    linked: bool,
    #[serde(default)]
    link_error: Option<String>,
    #[serde(default)]
    log: String,
    #[serde(default)]
    log_sha256: Option<String>,
    #[serde(default)]
    network: NetworkProbe,
    #[serde(default)]
    tools: BuildTools,
    #[serde(default)]
    html: String,
    #[serde(default)]
    components: Vec<SbomComponent>,
}

impl MeasuredBuild {
    /// Why this build proves nothing, if it does not.
    fn failure(&self) -> Option<String> {
        let typescript = self.tools.typescript.as_deref().unwrap_or("");
        if self.container_exit_code != 0 {
            return Some(format!(
                "the build container ended with exit code {}",
                self.container_exit_code
            ));
        }
        if !self.network.denied {
            return Some("the build container could reach a network".into());
        }
        if typescript != pinned_typescript() {
            return Some(format!(
                "the build used TypeScript '{typescript}' instead of {}",
                pinned_typescript()
            ));
        }
        if self.typecheck_exit_code != Some(0) {
            let first = self.log.lines().next().unwrap_or("no output");
            return Some(format!("the type check failed: {first}"));
        }
        if !self.linked || self.html.is_empty() {
            let reason = self.link_error.as_deref().unwrap_or("no document");
            return Some(format!("the build produced no page: {reason}"));
        }
        None
    }

    fn record(&self, status: Verdict, reason: Option<String>) -> Step<BuildRecord> {
        Step::Measured(BuildRecord {
            status,
            reason,
            driver: self.driver.clone(),
            image: self.image.clone(),
            image_id: self.image_id.clone(),
            container_exit_code: self.container_exit_code,
            typecheck_exit_code: self.typecheck_exit_code,
            linked: self.linked,
            log_sha256: self.log_sha256.clone(),
            log: self.log.clone(),
            network: self.network.clone(),
            tools: self.tools.clone(),
            document_sha256: sha256_bytes(self.html.as_bytes()),
            duration_ms: self.duration_ms,
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BuildReq {
    lease: String,
    build: MeasuredBuild,
}

/// Compares a finished page with the build, or completes a custom frontend from it.
fn built_bundle(
    a: &App,
    shop: &str,
    sources: &GeneratedExperienceBundle,
    build: &MeasuredBuild,
) -> std::result::Result<Option<GeneratedExperienceBundle>, String> {
    if let Some(reason) = build.failure() {
        return Err(reason);
    }
    let secret = glass_signing_secret(a).map_err(|e| e.1)?;
    match sources.source_files.get(DOCUMENT) {
        Some(document) if *document == build.html => Ok(None),
        Some(_) => Err("the isolated build does not produce the page of this artifact".into()),
        None => complete_custom_bundle(
            sources,
            build.html.clone(),
            &build.components,
            shop,
            &secret,
        )
        .map(Some),
    }
}

async fn build_result_http(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    raw: Bytes,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    runner_signature(&h, &t, &format!("/api/glass/quality/runs/{id}/build"), &raw)?;
    let BuildReq { lease, build } = parsed(&raw)?;
    let mut tx = a.core.db.begin().await?;
    let run = held_quality_run(&mut tx, &t, &id, &lease, "awaiting_build").await?;
    let artifact = candidate(&mut tx, &run).await?;
    let sources = bundle_from_row(&artifact)?;
    let mut checks = RunChecks::of(&run)?;
    let built = match built_bundle(&a, &t, &sources, &build) {
        Ok(built) => built,
        Err(reason) => {
            checks.build = build.record(Verdict::Failed, Some(reason.clone()));
            let checks = checks.json()?;
            let run = fail_build_run(&mut tx, &t, &id, "build_failed", &checks, &reason).await?;
            tx.commit().await?;
            return Ok(Json(json!({ "work": null, "run": run, "reason": reason })));
        }
    };
    checks.build = build.record(Verdict::Passed, None);
    let artifact = match &built {
        Some(bundle) => {
            checks.sources_digest = Some(sources.digest);
            save_bundle(&mut tx, &t, &id, bundle).await?
        }
        None => artifact,
    };
    let checks = checks.json()?;
    let run = record_build(&mut tx, &run, &build.driver, &checks, &artifact.digest).await?;
    let work = work_item(&a, &run, &artifact)?;
    tx.commit().await?;
    Ok(Json(json!({ "work": work })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReachedOperation {
    operation: String,
    /// Found on the page, focused and run with the keyboard alone.
    by_keyboard: bool,
    /// The shop offered it at that moment; otherwise the page showed why it cannot run now.
    available: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Evidence {
    /// Hash of the document as the browser received it.
    served_sha256: String,
    operations: Vec<ReachedOperation>,
    /// Versions of browser, axe and runner, focus order and timings.
    details: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SuppliedScreenshot {
    viewport: String,
    png: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MeasurementReq {
    lease: String,
    runner_id: String,
    result: VisualQaPipelineResult,
    evidence: Evidence,
    screenshots: Vec<SuppliedScreenshot>,
}

/// Width and height from the header of a PNG file.
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let header = bytes.get(..24)?;
    if !header.starts_with(b"\x89PNG\r\n\x1a\n") || &header[12..16] != b"IHDR" {
        return None;
    }
    let number = |at: usize| Some(u32::from_be_bytes(header.get(at..at + 4)?.try_into().ok()?));
    Some((number(16)?, number(20)?))
}

struct CheckedScreenshot {
    viewport: String,
    sha256: String,
    width: i32,
    height: i32,
    image: Vec<u8>,
}

/// Every claimed screenshot hash has to belong to an image of that width that came along.
fn checked_screenshots(req: &MeasurementReq) -> Result<Vec<CheckedScreenshot>> {
    let refused = |viewport: &str| {
        denied(
            StatusCode::UNPROCESSABLE_ENTITY,
            &format!("the screenshot of '{viewport}' does not match its measurement"),
        )
    };
    let mut checked = Vec::new();
    for (viewport, width) in REQUIRED_VIEWPORTS {
        let supplied = req.screenshots.iter().find(|s| s.viewport == viewport);
        let measured = req.result.viewports.iter().find(|v| v.viewport == viewport);
        let (Some(supplied), Some(measured)) = (supplied, measured) else {
            return Err(refused(viewport));
        };
        let image = base64::engine::general_purpose::STANDARD
            .decode(&supplied.png)
            .map_err(|_| refused(viewport))?;
        let sha256 = sha256_bytes(&image);
        let size = png_size(&image).filter(|(w, _)| *w == u32::from(width));
        let (Some((w, height)), true) = (size, sha256 == measured.screenshot_sha256) else {
            return Err(refused(viewport));
        };
        checked.push(CheckedScreenshot {
            viewport: viewport.into(),
            sha256,
            width: i32::try_from(w).map_err(|_| refused(viewport))?,
            height: i32::try_from(height).map_err(|_| refused(viewport))?,
            image,
        });
    }
    Ok(checked)
}

/// Adds what the server knows itself to the findings of the runner.
fn server_findings(
    checks: &RunChecks,
    bundle: &GeneratedExperienceBundle,
    req: &mut MeasurementReq,
) -> Result<()> {
    let built = checks.build.measured();
    req.result.build_passed &= built.is_some_and(|b| b.status == Verdict::Passed);
    req.result.typescript_passed &=
        built.is_some_and(|b| b.status == Verdict::Passed && b.typecheck_exit_code == Some(0));
    let document = bundle.source_files.get(DOCUMENT).ok_or_else(not_found)?;
    if req.evidence.served_sha256 != sha256_bytes(document.as_bytes()) {
        req.result
            .findings
            .push("the measured page is not the page of this artifact".into());
    }
    for operation in declared_operations(&bundle.source_files).map_err(bad)? {
        let reached = req
            .evidence
            .operations
            .iter()
            .any(|o| o.operation == operation && o.by_keyboard);
        if !reached {
            req.result.findings.push(format!(
                "the operation '{operation}' cannot be reached with the keyboard"
            ));
        }
    }
    Ok(())
}

async fn measurement_http(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    raw: Bytes,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let path = format!("/api/glass/quality/runs/{id}/measurement");
    let signature = runner_signature(&h, &t, &path, &raw)?;
    let mut req: MeasurementReq = parsed(&raw)?;
    check_runner_id(&req.runner_id)?;
    let images = checked_screenshots(&req)?;
    let mut tx = a.core.db.begin().await?;
    let run = held_quality_run(&mut tx, &t, &id, &req.lease, "awaiting_browser_qa").await?;
    let artifact = candidate(&mut tx, &run).await?;
    let mut bundle = bundle_from_row(&artifact)?;
    check_seal(&bundle, &t, &glass_signing_secret(&a)?).map_err(|e| conflict(&e))?;
    if req.result.artifact_digest != bundle.digest {
        return Err(conflict("the measurement belongs to another artifact"));
    }
    let mut checks = RunChecks::of(&run)?;
    server_findings(&checks, &bundle, &mut req)?;
    let outcome = verify_and_attach_visual_qa(&mut bundle, &req.result);
    let passed = outcome.is_ok() && bundle.audit_report.passed;
    let report = json!({
        "result": req.result,
        "findings": bundle.audit_report.findings,
        "operations": req.evidence.operations.iter()
            .map(|o| json!({ "operation": o.operation, "byKeyboard": o.by_keyboard, "available": o.available }))
            .collect::<Vec<_>>(),
        "servedSha256": req.evidence.served_sha256,
        "details": req.evidence.details,
        "build": checks.build,
    });
    let audit_id = format!("gaud-{}", uuid::Uuid::new_v4().simple());
    insert_audit(
        &mut tx,
        NewAudit {
            tenant: &t,
            id: &audit_id,
            artifact_digest: &bundle.digest,
            build_run_id: &id,
            passed,
            report: &report,
            payload_sha256: &sha256_bytes(&raw),
            runner_signature: &signature,
            runner_id: &req.runner_id,
        },
    )
    .await?;
    for shot in &images {
        let shot = NewScreenshot {
            viewport: &shot.viewport,
            sha256: &shot.sha256,
            width_px: shot.width,
            height_px: shot.height,
            image: &shot.image,
        };
        insert_screenshot(&mut tx, &t, &audit_id, &shot).await?;
    }
    let audit_report =
        serde_json::to_value(&bundle.audit_report).map_err(|e| bad(e.to_string()))?;
    update_artifact_audit(&mut tx, &t, &bundle.digest, &audit_report).await?;
    checks.browser_audit = Step::Measured(AuditRecord {
        id: audit_id.clone(),
        passed,
        reused: false,
    });
    let checks = checks.json()?;
    if passed {
        complete_build_run(
            &mut tx,
            &t,
            &id,
            "browser_verified",
            &checks,
            &bundle.digest,
        )
        .await?;
    } else {
        let reason = outcome.err().unwrap_or_else(|| "visual QA failed".into());
        fail_build_run(&mut tx, &t, &id, "browser_audit_failed", &checks, &reason).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({
        "auditId": audit_id,
        "artifactDigest": bundle.digest,
        "passed": passed,
        "findings": bundle.audit_report.findings,
    })))
}

/// Queues a new measurement of a stored artifact. Results are never taken from here.
async fn request_audit_http(
    State(a): State<App>,
    h: RequestContext,
    Path(digest): Path<String>,
    raw: Bytes,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    if !matches!(raw.trim_ascii(), b"" | b"{}" | b"null") {
        return Err(denied(
            StatusCode::FORBIDDEN,
            "measurements are accepted only from the signed quality runner; send an empty body to queue one",
        ));
    }
    within_reach(&h, "")?;
    // Without the key nobody could ever take the queued work.
    require_secret_env(RUNNER_KEY)?;
    let mut tx = a.core.db.begin().await?;
    let artifact = get_artifact(&mut tx, &t, &digest)
        .await?
        .ok_or_else(not_found)?;
    let bundle = bundle_from_row(&artifact)?;
    if page_of(&bundle.source_files).is_none() {
        return Err(conflict(
            "this experience comes from an earlier release and cannot be built again; upgrade it first",
        ));
    }
    let origin = get_build_run(&mut tx, &t, &artifact.build_run_id)
        .await?
        .ok_or_else(not_found)?;
    let id = format!("grun-{}", uuid::Uuid::new_v4().simple());
    let checks = RunChecks {
        remeasured: Some(digest.clone()),
        mandatory_operations: declared_operations(&bundle.source_files).map_err(bad)?,
        protected_regions: protected_region_names(&bundle),
        ..RunChecks::default()
    }
    .json()?;
    insert_build_run(
        &mut tx,
        NewBuildRun {
            tenant: &t,
            id: &id,
            role: "builder",
            step_cursor: "sources_requested",
            lease_owner: "audit-request",
            lease_ttl_secs: 60,
            model_lock_id: &origin.model_lock_id,
            model_lock_digest: &artifact.model_lock_digest,
            project_lock_digest: &artifact.project_lock_digest,
            contract_digest: &artifact.contract_digest,
            direction_id: &artifact.direction_id,
            surface: &artifact.surface,
            sandbox_driver: "none",
            checks: &checks,
        },
    )
    .await?;
    let run = queue_build_run(&mut tx, &t, &id, &checks, &digest).await?;
    tx.commit().await?;
    Ok(Json(json!({ "run": run })))
}

async fn read_audit_http(
    State(a): State<App>,
    h: RequestContext,
    Path(digest): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let artifact = get_artifact(&mut tx, &t, &digest)
        .await?
        .ok_or_else(not_found)?;
    let audit = latest_audit(&mut tx, &t, &digest).await?;
    tx.commit().await?;
    let promotion = promotion_of(&artifact, audit.as_ref().map(|audit| audit.passed));
    let screenshots: Vec<Value> = audit
        .iter()
        .flat_map(|audit| {
            REQUIRED_VIEWPORTS.map(|(name, _)| {
                json!({
                    "viewport": name,
                    "url": format!("/api/merchant/commerce/glass/audits/{}/screenshots/{name}", audit.id),
                })
            })
        })
        .collect();
    Ok(Json(json!({
        "audit": audit,
        "promotion": promotion,
        "screenshots": screenshots,
        "verifier": Verifier::state(&a).await?,
    })))
}

async fn screenshot_http(
    State(a): State<App>,
    h: RequestContext,
    Path((audit_id, viewport)): Path<(String, String)>,
) -> Result<Response> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let image = screenshot(&mut tx, &t, &audit_id, &viewport)
        .await?
        .ok_or_else(|| denied(StatusCode::NOT_FOUND, "screenshot not found"))?;
    tx.commit().await?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (
                header::CACHE_CONTROL,
                "private, max-age=31536000, immutable",
            ),
        ],
        image,
    )
        .into_response())
}

/// Whether every live Glass experience has a passed audit of its digest. Without a live one nothing is proven.
pub(crate) async fn live_audits_passed(a: &App, tenant: Option<&str>) -> bool {
    let scope = tenant.map_or(Scope::System, |t| Scope::Tenant(t.into()));
    let counts = scoped(scope, async {
        let mut tx = a.core.db.begin().await?;
        let counts = active_audit_counts(&mut tx, tenant).await?;
        tx.commit().await?;
        Ok::<_, Error>(counts)
    })
    .await;
    matches!(counts, Ok((active, 0)) if active > 0)
}

/// The document of an artifact for a request with a pass: a candidate or an admin surface.
pub(crate) async fn candidate_document(a: &App, shop: &str, digest: &str) -> Result<String> {
    validate_tenant(shop)?;
    let mut tx = a.core.db.begin().await?;
    let artifact = get_artifact(&mut tx, shop, digest)
        .await?
        .ok_or_else(not_found)?;
    tx.commit().await?;
    artifact.source_files[DOCUMENT]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(not_found)
}

pub(crate) fn router() -> Router<App> {
    Router::new()
        // The signature of the runner replaces a login; see `runner_signature`.
        .secure_route(CLAIM, &[("POST", "public")], post(claim_http))
        .secure_route(
            "/api/glass/quality/runs/{id}/build",
            &[("POST", "public")],
            post(build_result_http).layer(DefaultBodyLimit::max(MEASUREMENT_LIMIT)),
        )
        .secure_route(
            "/api/glass/quality/runs/{id}/measurement",
            &[("POST", "public")],
            post(measurement_http).layer(DefaultBodyLimit::max(MEASUREMENT_LIMIT)),
        )
        .secure_route(
            "/api/merchant/commerce/glass/artifacts/{digest}/audit",
            &[("GET", "channels.read"), ("POST", "channels.manage")],
            get(read_audit_http).post(request_audit_http),
        )
        .secure_route(
            "/api/merchant/commerce/glass/audits/{id}/screenshots/{viewport}",
            &[("GET", "channels.read")],
            get(screenshot_http),
        )
}

#[cfg(test)]
mod tests {
    use super::{MeasuredBuild, png_size};
    use serde_json::json;
    use veyndo_host::glass::pinned_typescript;

    fn build(change: impl FnOnce(&mut serde_json::Value)) -> MeasuredBuild {
        let mut raw = json!({
            "driver": "local-docker", "image": "node", "imageId": "sha256:1",
            "containerExitCode": 0, "durationMs": 1, "typecheckExitCode": 0, "linked": true,
            "network": { "denied": true }, "tools": { "typescript": pinned_typescript() },
            "html": "<!doctype html>",
        });
        change(&mut raw);
        serde_json::from_value(raw).unwrap()
    }

    #[test]
    fn a_build_counts_only_when_everything_was_measured_and_passed() {
        assert_eq!(build(|_| ()).failure(), None);
        for (field, value, reason) in [
            ("typecheckExitCode", json!(2), "type check"),
            ("typecheckExitCode", json!(null), "type check"),
            ("network", json!({ "denied": false }), "network"),
            ("network", json!({}), "network"),
            ("tools", json!({ "typescript": "0.1" }), "TypeScript"),
            ("containerExitCode", json!(137), "137"),
            ("linked", json!(false), "no page"),
            ("html", json!(""), "no page"),
        ] {
            let failure = build(|raw| raw[field] = value).failure().unwrap();
            assert!(failure.contains(reason), "{field}: {failure}");
        }
    }

    #[test]
    fn the_size_of_a_screenshot_comes_from_the_image_itself() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend(1280_u32.to_be_bytes());
        png.extend(800_u32.to_be_bytes());
        assert_eq!(png_size(&png), Some((1280, 800)));
        assert_eq!(png_size(&png[..20]), None);
        assert_eq!(png_size(b"GIF89a and some more bytes to fill it"), None);
    }
}
