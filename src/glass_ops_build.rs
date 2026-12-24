//! The one way to build a Glass experience: runs, resumed runs, SDK upgrades, custom frontends, studio edits and
//! imports all derive mandatory operations, language and protected regions here and queue the result for measurement.
use crate::foundation::{App, merchant};
use crate::glass_ops::glass_signing_secret;
use crate::glass_ops_checks::{
    AuditRecord, AuditedBuild, QueuedRun, RegionOverride, RunChecks, Step, UpgradeNote, Verdict,
};
use crate::glass_ops_quality::{refusal, within_reach};
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use std::collections::BTreeMap;
use veyndo_core::{Error, RequestContext, Result, bad, conflict};
use veyndo_host::glass::{
    ExperienceGenerationInput, GeneratedExperienceBundle, GlassExecutionRole, HEADLESS_SDK_VERSION,
    LockedRegionEntry, contract_digest, custom_files_of, page_of, protected_region_names,
    synthesize_experience_bundle,
};
use veyndo_host::glass_operations::required_operations;
use veyndo_host::glass_regions::{
    RegionKind, carried_regions, locked_entries, lost_locks, region_id,
};
use veyndo_host::profile::owning_capability;
use veyndo_identity::permit;
use veyndo_identity::route_policy::SecureRoutes;
use veyndo_kernel::binding::ModelLock;
use veyndo_kernel::eis::build_action_space_report;
use veyndo_kernel::traits::RequestScope;
use veyndo_studio::store::glass::{
    GlassArtifactRow, GlassBuildRun, NewArtifact, NewBuildRun, acquire_resume_lease,
    complete_build_run, fail_build_run, get_active_deployment, get_artifact, get_build_run,
    insert_build_run, queue_build_run, upsert_artifact,
};
use veyndo_studio::store::glass_quality::{latest_audit, promotion_of};

const DEFAULT_BRAND: &str = "Veyndo Merchant";
/// Generated sources and custom files stay below this size.
pub(crate) const SOURCES_LIMIT: usize = 8 * 1024 * 1024;

/// What a request says about protected regions.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RegionWishes {
    /// Contents to lock, by region name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    locked_overrides: BTreeMap<String, String>,
    /// Regions the build may generate again.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    release_regions: Vec<String>,
    allow_locked_override: bool,
}

impl RegionWishes {
    /// What a page that brings protected regions of its own asks of the one that is live: what it locks stands in the regions
    /// of the same name, what a person only edited takes their place without a lock, and with `replace` every other region of
    /// the live page gives way as well.
    pub(crate) async fn bringing(
        conn: &mut PgConnection,
        (tenant, surface): (&str, &str),
        regions: &BTreeMap<String, LockedRegionEntry>,
        replace: bool,
    ) -> Result<Self> {
        let (locked, edited): (Vec<_>, Vec<_>) = regions
            .iter()
            .partition(|(_, region)| region.kind == RegionKind::Locked);
        let contents = locked.into_iter();
        let contents = contents.map(|(place, region)| (place.clone(), region.content.clone()));
        let live = match replace {
            true => live_regions(conn, tenant, surface).await?,
            false => BTreeMap::new(),
        };
        let edited = edited.into_iter().map(|(place, _)| place.clone());
        Ok(Self {
            locked_overrides: contents.collect(),
            release_regions: live.into_keys().chain(edited).collect(),
            allow_locked_override: replace,
        })
    }
}

/// What a person asked for. Stored with the run, so a resumed run builds the same thing.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RunRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    brand_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    locale: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    agreement_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    principal_id: Option<String>,
    #[serde(flatten)]
    regions: RegionWishes,
    #[serde(skip_serializing_if = "Option::is_none")]
    custom_files: Option<BTreeMap<String, String>>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CreateGlassRunReq {
    role: Option<String>,
    model_lock_id: String,
    direction_id: Option<String>,
    surface: Option<String>,
    sdk_version: Option<String>,
    lease_ttl_secs: Option<i64>,
    #[serde(flatten)]
    request: RunRequest,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ResumeGlassRunReq {
    lease_owner: Option<String>,
    #[serde(flatten)]
    request: RunRequest,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct UpgradeSdkReq {
    new_sdk_version: String,
    new_base_sources: Option<BTreeMap<String, String>>,
}

/// Facts about a build that come from the server alone.
pub(crate) struct BuildContext {
    pub model_lock: ModelLock,
    pub project_lock_digest: String,
    pub actions: Vec<Value>,
    pub required: Vec<String>,
    /// Main language of the shop, used when nobody names one.
    main_locale: Option<String>,
}

/// Who asks, for which model and surface.
pub(crate) struct BuildScope<'a> {
    pub tenant: &'a str,
    pub model_lock_id: &'a str,
    pub surface: &'a str,
    pub principal: Option<&'a str>,
    pub agreement: Option<&'a str>,
}

pub(crate) fn actor(h: &RequestContext, otherwise: &str) -> String {
    h.principal
        .user
        .clone()
        .unwrap_or_else(|| otherwise.to_string())
}

/// The kernel role a surface acts in: a shopper's surface offers what a buyer can execute, priced as the storefront prices it.
fn action_role(surface: &str) -> &'static str {
    if surface == "admin" {
        "merchant"
    } else {
        veyndo_kernel::eis::buyer::BUYER
    }
}

pub(crate) async fn build_context(
    a: &App,
    h: &RequestContext,
    scope: BuildScope<'_>,
) -> Result<BuildContext> {
    within_reach(h, scope.surface)?;
    let store = crate::modular_commerce::kernel_store_for_app(a);
    let registry = crate::modular_commerce::host_kernel_registry();
    let project_lock = crate::modular_commerce::host_project_lock(registry);
    let model_lock = store
        .get_model_lock(scope.tenant, scope.model_lock_id)
        .await
        .map_err(crate::modular_commerce::map_kernel_err)?;
    if scope.principal.is_some() || scope.agreement.is_some() {
        crate::auth::permit(h, "orders.read")?;
    }
    let action_scope = RequestScope {
        tenant: scope.tenant.to_string(),
        principal_id: scope
            .principal
            .map_or_else(|| actor(h, "merchant"), str::to_string),
        role: action_role(scope.surface).into(),
        agreement: None,
    };
    let space = build_action_space_report(
        &store,
        registry,
        &project_lock,
        &action_scope,
        scope.agreement,
    )
    .await
    .map_err(crate::modular_commerce::map_kernel_err)?;
    let actions = space
        .actions
        .iter()
        .map(|action| serde_json::to_value(action).map_err(|e| bad(e.to_string())))
        .collect::<Result<Vec<_>>>()?;
    let definition = &model_lock.definition;
    let required = required_operations(
        scope.surface,
        definition
            .required_capabilities
            .iter()
            .filter_map(|id| crate::project::agreement_verb(owning_capability(id))),
        !definition.obligations.is_empty(),
    );
    let mut tx = a.core.db.begin().await?;
    let main_locale = veyndo_shop::store::app_languages::main_locale(&mut tx, scope.tenant).await?;
    tx.commit().await?;
    Ok(BuildContext {
        project_lock_digest: project_lock.lock_digest,
        model_lock,
        actions,
        required,
        main_locale,
    })
}

impl BuildContext {
    pub(crate) fn input(
        &self,
        tenant: &str,
        surface: &str,
        direction_id: &str,
        brand_name: Option<String>,
        locale: Option<String>,
    ) -> ExperienceGenerationInput {
        ExperienceGenerationInput {
            tenant: tenant.into(),
            model_lock_id: self.model_lock.id.clone(),
            model_lock_digest: self.model_lock.digest.clone(),
            project_lock_digest: self.project_lock_digest.clone(),
            brand_name: brand_name.unwrap_or_else(|| DEFAULT_BRAND.into()),
            direction_id: direction_id.into(),
            surface: surface.into(),
            locale: locale
                .filter(|l| !l.trim().is_empty())
                .or_else(|| self.main_locale.clone())
                .unwrap_or_else(|| "en".into()),
            required_operations: self.required.clone(),
            action_descriptors: self.actions.clone(),
            regions: BTreeMap::new(),
            custom_files: None,
        }
    }

    /// The input that builds an existing experience again: its own brand, language, files and regions, today's model facts.
    pub(crate) fn input_like(
        &self,
        tenant: &str,
        current: &GeneratedExperienceBundle,
        brand: Option<String>,
    ) -> ExperienceGenerationInput {
        let page = page_of(&current.source_files);
        let mut input = self.input(
            tenant,
            &current.surface,
            &current.direction_id,
            page.as_ref().map(|p| p.brand_name.clone()).or(brand),
            page.map(|p| p.locale),
        );
        input.regions = carried_regions(&current.locked_regions);
        input.custom_files = custom_files_of(&current.source_files);
        input
    }
}

pub(crate) fn bundle_from_row(row: &GlassArtifactRow) -> Result<GeneratedExperienceBundle> {
    fn read<T: serde::de::DeserializeOwned>(value: &Value) -> Result<T> {
        serde_json::from_value(value.clone()).map_err(|e| bad(e.to_string()))
    }
    Ok(GeneratedExperienceBundle {
        digest: row.digest.clone(),
        project_lock_digest: row.project_lock_digest.clone(),
        model_lock_digest: row.model_lock_digest.clone(),
        contract_digest: row.contract_digest.clone(),
        sdk_version: row.sdk_version.clone(),
        surface: row.surface.clone(),
        direction_id: row.direction_id.clone(),
        source_files: read(&row.source_files)?,
        locked_regions: read(&row.locked_regions)?,
        sbom: read(&row.sbom)?,
        audit_report: read(&row.audit_report)?,
        signature: row.signature.clone(),
    })
}

/// Stores a sealed bundle under its digest. An existing artifact of the same digest stays as it is.
pub(crate) async fn save_bundle(
    conn: &mut PgConnection,
    tenant: &str,
    run_id: &str,
    bundle: &GeneratedExperienceBundle,
) -> Result<GlassArtifactRow> {
    fn json<T: Serialize>(value: &T) -> Result<Value> {
        serde_json::to_value(value).map_err(|e| bad(e.to_string()))
    }
    upsert_artifact(
        conn,
        NewArtifact {
            tenant,
            digest: &bundle.digest,
            build_run_id: run_id,
            project_lock_digest: &bundle.project_lock_digest,
            model_lock_digest: &bundle.model_lock_digest,
            contract_digest: &bundle.contract_digest,
            sdk_version: &bundle.sdk_version,
            surface: &bundle.surface,
            direction_id: &bundle.direction_id,
            locked_regions: &json(&bundle.locked_regions)?,
            source_files: &json(&bundle.source_files)?,
            sbom: &json(&bundle.sbom)?,
            audit_report: &json(&bundle.audit_report)?,
            signature: &bundle.signature,
        },
    )
    .await
}

/// What is known about a run. Nothing counts as passed before somebody measured it.
fn unmeasured_checks(mut checks: RunChecks, input: &ExperienceGenerationInput) -> RunChecks {
    checks.source_guard = Some(Verdict::Passed);
    checks
        .mandatory_operations
        .clone_from(&input.required_operations);
    checks.reopen();
    checks
}

/// Stores the sources of a run and hands them to the quality runner. A digest that already passed needs no second look.
pub(crate) async fn store_and_queue(
    conn: &mut PgConnection,
    tenant: &str,
    run_id: &str,
    bundle: &GeneratedExperienceBundle,
    mut checks: RunChecks,
) -> Result<QueuedRun> {
    checks.protected_regions = protected_region_names(bundle);
    let artifact = save_bundle(conn, tenant, run_id, bundle).await?;
    let latest = latest_audit(conn, tenant, &artifact.digest).await?;
    let promotion = promotion_of(&artifact, latest.as_ref().map(|audit| audit.passed));
    let run = if let Some(audit) = latest.filter(|_| promotion.allowed) {
        let audited: AuditedBuild =
            serde_json::from_value(audit.report).map_err(|e| bad(e.to_string()))?;
        checks.build = audited.build;
        checks.browser_audit = Step::Measured(AuditRecord {
            id: audit.id,
            passed: true,
            reused: true,
        });
        complete_build_run(
            conn,
            tenant,
            run_id,
            "browser_verified",
            &checks.json()?,
            &artifact.digest,
        )
        .await?
    } else {
        queue_build_run(conn, tenant, run_id, &checks.json()?, &artifact.digest).await?
    };
    Ok(QueuedRun::new(run, Some(artifact), Some(promotion)))
}

/// Opens a run for a request that still has to produce its sources.
pub(crate) struct NewRun<'a> {
    pub tenant: &'a str,
    pub context: &'a BuildContext,
    pub direction_id: &'a str,
    pub surface: &'a str,
    pub checks: &'a RunChecks,
    pub lease_ttl_secs: i64,
}

pub(crate) async fn open_run(conn: &mut PgConnection, new: NewRun<'_>) -> Result<GlassBuildRun> {
    let context = new.context;
    let contract = contract_digest(
        &context.project_lock_digest,
        &context.model_lock.digest,
        &context.actions,
    )
    .map_err(bad)?;
    let id = uuid::Uuid::new_v4().simple().to_string();
    insert_build_run(
        conn,
        NewBuildRun {
            tenant: new.tenant,
            id: &format!("grun-{id}"),
            role: GlassExecutionRole::Builder.as_str(),
            step_cursor: "sources_requested",
            lease_owner: &format!("request-{}", &id[..8]),
            lease_ttl_secs: new.lease_ttl_secs,
            model_lock_id: &context.model_lock.id,
            model_lock_digest: &context.model_lock.digest,
            project_lock_digest: &context.project_lock_digest,
            contract_digest: &contract,
            direction_id: new.direction_id,
            surface: new.surface,
            sandbox_driver: "none",
            checks: &new.checks.json()?,
        },
    )
    .await
}

/// Ends a run whose sources were refused and answers the request with the reason.
async fn refuse_sources(
    a: &App,
    tenant: &str,
    run_id: &str,
    mut checks: RunChecks,
    reason: String,
) -> Error {
    checks.source_guard = Some(Verdict::Refused);
    checks.reason = Some(reason.clone());
    let recorded = async {
        let checks = checks.json()?;
        let mut tx = a.core.db.begin().await?;
        fail_build_run(&mut tx, tenant, run_id, "sources_refused", &checks, &reason).await?;
        tx.commit().await?;
        Ok::<_, Error>(())
    };
    match recorded.await {
        Ok(()) => bad(reason),
        Err(e) => e,
    }
}

/// The right somebody needs to change or release what a merchant locked.
pub(crate) const LOCK_RIGHT: &str = "settings.write";

/// The protected regions a stored page holds.
fn regions_of_page(page: &GlassArtifactRow) -> Result<BTreeMap<String, LockedRegionEntry>> {
    let regions = BTreeMap::deserialize(&page.locked_regions).map_err(|e| bad(e.to_string()))?;
    Ok(carried_regions(&regions))
}

/// The protected regions of the page that is live on a surface.
async fn live_regions(
    conn: &mut PgConnection,
    tenant: &str,
    surface: &str,
) -> Result<BTreeMap<String, LockedRegionEntry>> {
    match get_active_deployment(conn, tenant, surface).await? {
        Some((_, page)) => regions_of_page(&page),
        None => Ok(BTreeMap::new()),
    }
}

/// Whether these locked regions of the live page may give way: only when the request says so and comes with the right.
fn given_up(
    h: &RequestContext,
    regions: Vec<String>,
    allowed: bool,
) -> Result<Option<RegionOverride>> {
    if regions.is_empty() {
        return Ok(None);
    }
    let names = regions.join(", ");
    if !allowed {
        let detail = format!(
            "'{names}' is protected by @veyndo:locked in the live experience; set allowLockedOverride to change or remove it"
        );
        return Err(Error::conflict_at(&refusal("locked", &names), detail));
    }
    permit(h, LOCK_RIGHT).map_err(|mut refused| {
        refused.1 = format!(
            "'{names}' is protected by @veyndo:locked in the live experience; changing or removing it needs {LOCK_RIGHT}"
        );
        refused.at(&refusal("lockRight", &names))
    })?;
    Ok(Some(RegionOverride {
        by: actor(h, "operator"),
        regions,
    }))
}

/// Whether the live page may give way to `next`, by the rule every build follows. A page can be older than a lock, so
/// what its own build decided says nothing about the page that is live now.
pub(crate) fn gives_way(
    h: &RequestContext,
    live: &GlassArtifactRow,
    next: &GlassArtifactRow,
    allowed: bool,
) -> Result<Option<RegionOverride>> {
    let lost = lost_locks(&regions_of_page(live)?, &regions_of_page(next)?);
    given_up(h, lost, allowed)
}

/// Regions the new build has to keep: those of the live experience, changed only as the request and its rights allow.
pub(crate) async fn kept_regions(
    conn: &mut PgConnection,
    h: &RequestContext,
    tenant: &str,
    surface: &str,
    request: &RegionWishes,
) -> Result<(BTreeMap<String, LockedRegionEntry>, Option<RegionOverride>)> {
    let live = live_regions(conn, tenant, surface).await?;
    let wanted = locked_entries(&request.locked_overrides);
    let mut kept = live.clone();
    for key in request.release_regions.iter().chain(wanted.keys()) {
        kept.retain(|old, _| region_id(old) != region_id(key));
    }
    kept.extend(wanted);
    let note = given_up(h, lost_locks(&live, &kept), request.allow_locked_override)?;
    Ok((kept, note))
}

/// Builds the sources of an open run from the stored request.
async fn build_run(
    a: &App,
    h: &RequestContext,
    run: &GlassBuildRun,
    context: &BuildContext,
    request: RunRequest,
) -> Result<QueuedRun> {
    let secret = glass_signing_secret(a)?;
    let mut tx = a.core.db.begin().await?;
    let (regions, region_override) =
        kept_regions(&mut tx, h, &run.tenant, &run.surface, &request.regions).await?;
    let mut input = context.input(
        &run.tenant,
        &run.surface,
        &run.direction_id,
        request.brand_name.clone(),
        request.locale.clone(),
    );
    input.regions = regions;
    input.custom_files.clone_from(&request.custom_files);
    // The files are in the artifact from here on.
    let remembered = RunRequest {
        custom_files: None,
        ..request
    };
    let checks = RunChecks {
        request: Some(remembered),
        region_override,
        ..RunChecks::default()
    };
    let bundle = match synthesize_experience_bundle(&input, &secret) {
        Ok(bundle) => bundle,
        Err(reason) => {
            drop(tx);
            return Err(refuse_sources(a, &run.tenant, &run.id, checks, reason).await);
        }
    };
    let checks = unmeasured_checks(checks, &input);
    let out = store_and_queue(&mut tx, &run.tenant, &run.id, &bundle, checks).await?;
    tx.commit().await?;
    Ok(out)
}

pub(crate) fn check_surface(surface: &str) -> Result<()> {
    if matches!(surface, "storefront" | "admin" | "embed") {
        Ok(())
    } else {
        Err(bad("surface must be storefront, admin, or embed"))
    }
}

/// A release compiles exactly one SDK version into its experiences.
fn check_sdk_version(version: Option<&str>) -> Result<()> {
    match version.map(str::trim) {
        None | Some("" | HEADLESS_SDK_VERSION) => Ok(()),
        Some(other) => Err(bad(format!(
            "this release builds experiences with @veyndo/headless {HEADLESS_SDK_VERSION}; version {other} is not part of it"
        ))),
    }
}

async fn glass_create_run_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<CreateGlassRunReq>,
) -> Result<Json<QueuedRun>> {
    let t = merchant(&a, &h)?;
    let role =
        GlassExecutionRole::from_label(req.role.as_deref().unwrap_or("builder")).map_err(bad)?;
    if role == GlassExecutionRole::Operator {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "operator role cannot run untrusted builder codegen; builder role required".into(),
        ));
    }
    check_sdk_version(req.sdk_version.as_deref())?;
    let surface = req.surface.as_deref().unwrap_or("storefront");
    check_surface(surface)?;
    let context = build_context(
        &a,
        &h,
        BuildScope {
            tenant: &t,
            model_lock_id: &req.model_lock_id,
            surface,
            principal: req.request.principal_id.as_deref(),
            agreement: req.request.agreement_id.as_deref(),
        },
    )
    .await?;
    let mut tx = a.core.db.begin().await?;
    // Decide about locked regions before a run exists, so a refusal leaves none behind.
    kept_regions(&mut tx, &h, &t, surface, &req.request.regions).await?;
    let run = open_run(
        &mut tx,
        NewRun {
            tenant: &t,
            context: &context,
            direction_id: req.direction_id.as_deref().unwrap_or("editorial"),
            surface,
            checks: &RunChecks {
                request: Some(req.request.clone()),
                ..RunChecks::default()
            },
            lease_ttl_secs: req.lease_ttl_secs.unwrap_or(120).clamp(1, 300),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(build_run(&a, &h, &run, &context, req.request).await?))
}

/// Returns a run that needs nothing more from this route, or queues a failed measurement again.
async fn settled_or_requeued(
    conn: &mut PgConnection,
    run: GlassBuildRun,
) -> Result<std::result::Result<QueuedRun, GlassBuildRun>> {
    let Some(digest) = run.candidate_digest.clone() else {
        return Ok(Err(run));
    };
    let resumed = run.state == "failed";
    let run = if resumed {
        let mut checks = RunChecks::of(&run)?;
        checks.reopen();
        queue_build_run(conn, &run.tenant, &run.id, &checks.json()?, &digest).await?
    } else {
        run
    };
    let artifact = get_artifact(conn, &run.tenant, &digest).await?;
    let mut out = QueuedRun::new(run, artifact, None);
    out.resumed = Some(resumed);
    Ok(Ok(out))
}

async fn glass_resume_run_http(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(req): Json<ResumeGlassRunReq>,
) -> Result<Json<QueuedRun>> {
    let t = merchant(&a, &h)?;
    within_reach(&h, "")?;
    let owner = req
        .lease_owner
        .unwrap_or_else(|| format!("resumed-{}", uuid::Uuid::new_v4().simple()));
    let mut tx = a.core.db.begin().await?;
    let existing = get_build_run(&mut tx, &t, &id)
        .await?
        .ok_or_else(|| Error(StatusCode::NOT_FOUND, "glass build run not found".into()))?;
    let existing = match settled_or_requeued(&mut tx, existing).await? {
        Ok(answer) => {
            tx.commit().await?;
            return Ok(Json(answer));
        }
        Err(run) => run,
    };
    // What the request names wins over what the interrupted request had asked for.
    let mut request = RunChecks::of(&existing)?.request.unwrap_or_default();
    let now = req.request;
    request.brand_name = now.brand_name.or(request.brand_name);
    request.locale = now.locale.or(request.locale);
    request.custom_files = now.custom_files.or(request.custom_files);
    let (wishes, more) = (&mut request.regions, now.regions);
    wishes.locked_overrides.extend(more.locked_overrides);
    wishes.release_regions.extend(more.release_regions);
    wishes.allow_locked_override |= more.allow_locked_override;
    kept_regions(&mut tx, &h, &t, &existing.surface, &request.regions).await?;
    let claimed = acquire_resume_lease(&mut tx, &t, &id, &owner)
        .await?
        .ok_or_else(|| conflict("build run could not acquire resume lease"))?;
    tx.commit().await?;
    let context = build_context(
        &a,
        &h,
        BuildScope {
            tenant: &t,
            model_lock_id: &claimed.model_lock_id,
            surface: &claimed.surface,
            principal: request.principal_id.as_deref(),
            agreement: request.agreement_id.as_deref(),
        },
    )
    .await?;
    let mut out = build_run(&a, &h, &claimed, &context, request).await?;
    out.resumed = Some(true);
    Ok(Json(out))
}

/// A stored artifact with everything needed to build it again.
pub(crate) async fn rebuild_input(
    a: &App,
    h: &RequestContext,
    tenant: &str,
    digest: &str,
) -> Result<(
    GeneratedExperienceBundle,
    BuildContext,
    ExperienceGenerationInput,
)> {
    within_reach(h, "")?;
    let mut tx = a.core.db.begin().await?;
    let row = get_artifact(&mut tx, tenant, digest)
        .await?
        .ok_or_else(|| Error(StatusCode::NOT_FOUND, "glass artifact not found".into()))?;
    let run = get_build_run(&mut tx, tenant, &row.build_run_id)
        .await?
        .ok_or_else(|| conflict("the build run of this artifact is missing"))?;
    tx.commit().await?;
    let current = bundle_from_row(&row)?;
    let context = build_context(
        a,
        h,
        BuildScope {
            tenant,
            model_lock_id: &run.model_lock_id,
            surface: &current.surface,
            principal: None,
            agreement: None,
        },
    )
    .await?;
    // Earlier releases kept the brand only in the checks of the run.
    let brand = RunChecks::of(&run)?.brand_name;
    let input = context.input_like(tenant, &current, brand);
    Ok((current, context, input))
}

/// Stores a bundle somebody derived from an existing one as a run of its own and queues it.
pub(crate) async fn queue_derived(
    a: &App,
    tenant: &str,
    context: &BuildContext,
    input: &ExperienceGenerationInput,
    bundle: &GeneratedExperienceBundle,
    checks: RunChecks,
) -> Result<QueuedRun> {
    let checks = unmeasured_checks(checks, input);
    let mut tx = a.core.db.begin().await?;
    let run = open_run(
        &mut tx,
        NewRun {
            tenant,
            context,
            direction_id: &bundle.direction_id,
            surface: &bundle.surface,
            checks: &checks,
            lease_ttl_secs: 60,
        },
    )
    .await?;
    let out = store_and_queue(&mut tx, tenant, &run.id, bundle, checks).await?;
    tx.commit().await?;
    Ok(out)
}

async fn glass_upgrade_sdk_http(
    State(a): State<App>,
    h: RequestContext,
    Path(digest): Path<String>,
    Json(req): Json<UpgradeSdkReq>,
) -> Result<Json<QueuedRun>> {
    let t = merchant(&a, &h)?;
    if req.new_sdk_version.trim().is_empty() {
        return Err(bad("newSdkVersion required"));
    }
    check_sdk_version(Some(&req.new_sdk_version))?;
    let (current, context, mut input) = rebuild_input(&a, &h, &t, &digest).await?;
    input.custom_files = req.new_base_sources.or(input.custom_files);
    let bundle = synthesize_experience_bundle(&input, &glass_signing_secret(&a)?).map_err(bad)?;
    let checks = RunChecks {
        upgraded_from: Some(UpgradeNote {
            digest: current.digest.clone(),
            sdk_version: current.sdk_version,
        }),
        ..RunChecks::default()
    };
    let mut out = queue_derived(&a, &t, &context, &input, &bundle, checks).await?;
    out.previous_digest = Some(current.digest);
    Ok(Json(out))
}

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/glass/runs",
            &[("POST", "channels.manage")],
            post(glass_create_run_http).layer(DefaultBodyLimit::max(SOURCES_LIMIT)),
        )
        .secure_route(
            "/api/merchant/commerce/glass/runs/{id}/resume",
            &[("POST", "channels.manage")],
            post(glass_resume_run_http).layer(DefaultBodyLimit::max(SOURCES_LIMIT)),
        )
        .secure_route(
            "/api/merchant/commerce/glass/artifacts/{digest}/upgrade-sdk",
            &[("POST", "channels.manage")],
            post(glass_upgrade_sdk_http).layer(DefaultBodyLimit::max(SOURCES_LIMIT)),
        )
}
