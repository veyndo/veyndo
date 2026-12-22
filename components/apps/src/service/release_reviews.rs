//! The five separate reviews of an App Studio build. Every role is a run of its own over the stored build: it gets
//! the artifact and the facts it measures itself, never the result of another role. What a run concludes is stored
//! with its reviewer, its instruction, its evidence and the exact digest it saw; a release asks for all five.
use crate::domain::native_views::is_native;
use crate::domain::release_review::{self, Conclusion, Finding, Role, State as Standing};
use crate::domain::review_rules::{self, Boundaries, Overlap};
use crate::domain::service_endpoint;
use crate::domain::{approval, build_admission};
use crate::ports::Platform;
use crate::service::configuration_runtime::prepare_source;
use crate::service::{review_behaviour, review_economics};
use crate::store::developer_jobs::{self, Kind};
use crate::store::developer_reviews::{self, Review, Reviewed};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_app_model::manifest::Manifest;
use veyndo_app_storage::build_versions::digest;
use veyndo_core::{Error, Result, StatusCode, bad, conflict, hash, process_config, uid};

/// One role of a build as Studio shows it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Standpoint {
    pub role: Role,
    pub state: Standing,
    pub instruction: &'static str,
    /// The latest run for this digest, whatever instruction it followed.
    pub review: Option<Review>,
    /// Why the runner gave up, when it did.
    pub error: Option<String>,
}

/// All five roles of one digest.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub build: String,
    pub app: String,
    pub version: String,
    pub digest: String,
    pub author: String,
    /// Whether a release would be let through now.
    pub releasable: bool,
    pub reviews: Vec<Standpoint>,
}

pub fn author(b: &Reviewed) -> String {
    release_review::author(b.origin.as_deref(), &b.provider, b.model.as_deref())
}

/// What an interface run is asked about: the digest and how often it was measured before, so that a new request
/// measures again instead of repeating the last answer.
fn interface_subject(digest: &str, finished: i64) -> String {
    hash(&format!("interface:{digest}:{finished}"))
}

/// The stored build, by its id in this shop.
pub async fn build(conn: &mut PgConnection, t: &str, id: &str) -> Result<Reviewed> {
    developer_reviews::build(conn, t, id)
        .await?
        .ok_or_else(|| Error(StatusCode::NOT_FOUND, "Build unavailable".into()))
}

async fn standpoints(conn: &mut PgConnection, t: &str, digest: &str) -> Result<Vec<Standpoint>> {
    let mut stored = developer_reviews::latest(conn, t, digest).await?;
    let finished = developer_reviews::finished(conn, t, digest, Role::Interface.name()).await?;
    let subject = interface_subject(digest, finished);
    let job = developer_jobs::of_subject(conn, t, Kind::InterfaceReview, &subject).await?;
    Ok(Role::ALL
        .into_iter()
        .map(|role| {
            let review = stored
                .iter()
                .position(|r| r.role == role.name())
                .map(|at| stored.swap_remove(at));
            let job = job.as_ref().filter(|_| role == Role::Interface);
            Standpoint {
                role,
                state: release_review::state(
                    role,
                    review
                        .as_ref()
                        .map(|r| (r.outcome.as_str(), r.instruction_sha256.as_str())),
                    job.is_some_and(developer_jobs::Job::open),
                ),
                instruction: role.instruction().id,
                review,
                error: job.and_then(|job| job.error.clone()),
            }
        })
        .collect())
}

/// Where the five roles of a build stand.
pub async fn overview(conn: &mut PgConnection, t: &str, id: &str) -> Result<Overview> {
    let b = build(conn, t, id).await?;
    let reviews = standpoints(conn, t, &b.digest).await?;
    let states: Vec<_> = reviews.iter().map(|r| (r.role, r.state)).collect();
    Ok(Overview {
        author: author(&b),
        releasable: release_review::release(&states).is_ok(),
        build: b.id,
        app: b.app,
        version: b.version,
        digest: b.digest,
        reviews,
    })
}

/// Stores what one run concluded. The reviewer is never the author; the database refuses it as well.
pub async fn record(
    conn: &mut PgConnection,
    t: &str,
    b: &Reviewed,
    role: Role,
    conclusion: &Conclusion,
    requested_by: &str,
) -> Result<()> {
    let author = author(b);
    if conclusion.reviewer == author {
        return Err(conflict("The author of a build cannot review it"));
    }
    let instruction = role.instruction();
    developer_reviews::insert(
        conn,
        t,
        b,
        &Review {
            id: uid(),
            build_digest: b.digest.clone(),
            role: role.name().into(),
            outcome: conclusion.outcome().into(),
            judged_by: conclusion.judge.name().into(),
            reviewer: conclusion.reviewer.clone(),
            author,
            instruction: instruction.id.into(),
            instruction_sha256: instruction.sha256(),
            findings: json!(conclusion.findings),
            evidence: conclusion.evidence.clone(),
            requested_by: requested_by.into(),
            created_at: String::new(),
        },
    )
    .await
}

/// The definition of a stored build.
pub fn definition(b: &Reviewed) -> Result<Manifest> {
    serde_json::from_value(b.manifest.clone()).map_err(|_| bad("The stored build is unreadable"))
}

/// Why the compiled component of a build reaches further than the commerce context, if it does.
async fn component_reach(m: &Manifest) -> Option<String> {
    let source = m.commerce_hooks.as_ref()?.source.clone();
    let guest = match prepare_source(source).await {
        Ok(guest) => guest,
        Err(refused) => return Some(refused.1),
    };
    tokio::task::spawn_blocking(move || guest.validate_component_abi())
        .await
        .map_err(|_| "Component verification worker failed".to_owned())
        .and_then(|checked| checked)
        .err()
}

/// What the host adds to a run that the platform component cannot know.
pub struct Surroundings {
    /// The main language of the shop.
    pub main: String,
    /// What the system index says about this build next to the rest of the shop.
    pub overlaps: Vec<Overlap>,
}

/// Runs the fixed rules of one role over a build. The interface role is measured by the runner instead.
pub async fn conclude(
    a: &Platform,
    t: &str,
    b: &Reviewed,
    role: Role,
    around: &Surroundings,
) -> Result<Conclusion> {
    let m = definition(b)?;
    let settings = process_config::get();
    Ok(match role {
        Role::Architecture => {
            let admission = build_admission::validate(&m, &settings.publishers).err();
            let (findings, evidence) =
                review_rules::architecture(&m, admission.map(|e| e.1).as_deref(), &around.overlaps);
            Conclusion::rules(role, findings, evidence)
        }
        Role::Security => {
            let known = Boundaries {
                shop: t,
                service_approved: service_endpoint::report(&m, &settings.services)
                    .map(|report| report.live.approved),
                component: component_reach(&m).await,
            };
            let (findings, evidence) = review_rules::security(&m, &known);
            Conclusion::rules(role, findings, evidence)
        }
        Role::Behaviour => review_behaviour::run(a, t, b, &m, &around.main).await?,
        Role::Economics => review_economics::run(&m).await?,
        Role::Interface => return Err(bad("The interface is measured by the browser runner")),
    })
}

/// Asks for the interface measurement of a build. A build without native views has nothing to measure and is
/// concluded at once; `true` means that the runner has to work.
pub async fn request_interface(
    conn: &mut PgConnection,
    t: &str,
    b: &Reviewed,
    requested_by: &str,
) -> Result<bool> {
    let m = definition(b)?;
    let shown = m.surfaces.iter().filter(|s| is_native(&m, s)).count();
    if shown == 0 {
        let mut findings = vec![];
        if !m.surfaces.is_empty() {
            findings.push(Finding::note("interface_of_service", m.id.clone(), ""));
        }
        let conclusion = Conclusion {
            findings,
            ..Conclusion::not_applicable(
                Role::Interface,
                json!({"lookedFor": {"nativeViews": 0, "surfaces": m.surfaces.len()}}),
            )
        };
        record(conn, t, b, Role::Interface, &conclusion, requested_by).await?;
        return Ok(false);
    }
    let finished = developer_reviews::finished(conn, t, &b.digest, Role::Interface.name()).await?;
    developer_jobs::request(
        conn,
        t,
        Kind::InterfaceReview,
        &interface_subject(&b.digest, finished),
        &json!({"build": b.id, "digest": b.digest}),
        requested_by,
    )
    .await?;
    Ok(true)
}

/// Lets a definition into the live shop: unchanged ones stay, App Studio versions need their five reviews for
/// exactly this digest, and everything else is the owner's own decision about a foreign package.
pub async fn admit(conn: &mut PgConnection, t: &str, m: &Manifest) -> Result<()> {
    let digest = digest(&json!(m));
    let installed = developer_reviews::installed(conn, t, &m.id).await?;
    if installed.is_some_and(|manifest| self::digest(&manifest) == digest) {
        return Ok(());
    }
    if developer_reviews::build_with_digest(conn, t, &digest)
        .await?
        .is_some()
    {
        let states: Vec<_> = standpoints(conn, t, &digest)
            .await?
            .iter()
            .map(|r| (r.role, r.state))
            .collect();
        return release_review::release(&states);
    }
    if developer_reviews::has_builds(conn, t, &m.id).await? && !published(m) {
        return Err(conflict(
            "This app is developed in App Studio; save the changed definition as a version and have it reviewed",
        ));
    }
    Ok(())
}

/// Whether a package carries the signature of its publisher or is exactly a bundled app.
fn published(m: &Manifest) -> bool {
    m.distribution.is_some()
        || approval::built_in(&m.id)
            .and_then(|source| serde_json::from_str::<Manifest>(source).ok())
            .is_some_and(|bundled| {
                approval::canonical_digest(&bundled) == approval::canonical_digest(m)
            })
}

/// The measured pages of an interface run, as the evidence keeps them.
pub fn interface(runner_id: &str, findings: Vec<Finding>, evidence: Value) -> Conclusion {
    Conclusion {
        judge: release_review::Judge::Browser,
        reviewer: format!("browser:{runner_id}"),
        ..Conclusion::rules(Role::Interface, findings, evidence)
    }
}
