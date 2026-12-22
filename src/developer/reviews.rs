//! The reviews of an App Studio build at the server: it adds what only it knows (the system index and the shop
//! language), lets a model judge on request, opens the review page for the browser runner and turns its
//! measurement into the interface review.
use crate::apps::action_index::{Duplicate, Reason, duplicates};
use crate::apps::service_limits;
use crate::auth;
use crate::auth::SecureRoutes;
use crate::commerce;
use crate::foundation::App;
use crate::glass_ops_quality::{pass_valid, signed_pass};
use crate::project::{Package, packages};
use crate::staging;
use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use veyndo_app_model::manifest::Manifest;
use veyndo_app_platform::domain::native_views;
use veyndo_app_platform::domain::package_contract::tool_name;
use veyndo_app_platform::domain::release_review::{Conclusion, Finding, Judge, Role};
use veyndo_app_platform::domain::review_rules::Overlap;
use veyndo_app_platform::domain::sample_records;
use veyndo_app_platform::service::release_reviews::{self, Surroundings};
use veyndo_app_platform::store::developer_jobs::Job;
use veyndo_app_platform::store::developer_reviews::{self, Reviewed};
use veyndo_cognition::inference::Choice;
use veyndo_core::admission::reserve_ai_attempt;
use veyndo_core::shop_scope::tenant;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, conflict};

/// The interface languages every native view is measured in, and the sizes.
const LOCALES: [&str; 4] = ["en-GB", "de-DE", "es-ES", "fr-FR"];
const WIDTHS: [u32; 3] = [390, 820, 1440];
/// Sample rows of an entity on the review page.
const ROWS: u64 = 2;

/// What the system index says about a candidate next to everything else the shop has.
async fn overlaps(a: &App, t: &str, m: &Manifest) -> Result<Vec<Overlap>> {
    let mut installed: Vec<_> = packages(a, t)
        .await?
        .into_iter()
        .filter(|p| p.active && p.manifest.id != m.id)
        .collect();
    installed.push(Package {
        manifest: m.clone(),
        digest: String::new(),
        active: true,
        contract: None,
    });
    let own = format!("app.{}", m.id);
    // Two services may answer the same kind of call for different purposes; their contracts do not tell.
    let service: BTreeSet<_> = m
        .actions
        .iter()
        .filter(|a| a.handler == "service")
        .map(|a| tool_name(m, a))
        .collect();
    let reason = |found: &Duplicate| {
        if found.reason == Reason::CallContract
            && found.participants.iter().any(|p| service.contains(&p.id))
        {
            return "serviceContract".to_owned();
        }
        json!(found.reason).as_str().unwrap_or_default().to_owned()
    };
    Ok(duplicates(&installed)
        .into_iter()
        .filter(|found| found.participants.iter().any(|p| p.module == own))
        .map(|found| Overlap {
            reason: reason(&found),
            subject: found.subject,
            owners: found
                .participants
                .into_iter()
                .filter(|p| p.module != own)
                .map(|p| format!("{} {}", p.module, p.id))
                .collect(),
        })
        .collect())
}

/// What a model has to answer when it judges.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Verdict {
    verdict: String,
    findings: Vec<Observation>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    subject: String,
    detail: String,
    blocking: bool,
}
fn verdict_schema() -> Value {
    json!({"type":"object","additionalProperties":false,"required":["verdict","findings"],"properties":{
        "verdict":{"type":"string","enum":["passed","failed"]},
        "findings":{"type":"array","maxItems":20,"items":{"type":"object","additionalProperties":false,
            "required":["subject","detail","blocking"],"properties":{
                "subject":{"type":"string","maxLength":200},"detail":{"type":"string","maxLength":600},"blocking":{"type":"boolean"}}}}}})
}

/// The definition without the compiled text of a component whose program the reader sees anyway.
fn artifact(b: &Reviewed) -> Value {
    let mut manifest = b.manifest.clone();
    if manifest.pointer("/commerceHooks/program").is_some()
        && let Some(source) = manifest.pointer_mut("/commerceHooks/source")
    {
        *source = json!("(component built from commerceHooks.program)");
    }
    manifest
}

/// Lets a model read the build after the fixed rules passed. It sees the artifact and the facts of its own role;
/// it can only add findings, and a model that wrote any version of this app is refused.
async fn judged(
    a: &App,
    t: &str,
    b: &Reviewed,
    role: Role,
    choice: &Choice,
    rules: Conclusion,
) -> Result<Conclusion> {
    let mut tx = a.core.db.begin().await?;
    let authors = developer_reviews::authors(&mut tx, t, &b.app).await?;
    tx.commit().await?;
    let wrote =
        |provider: &str, model: &str| authors.iter().any(|(p, m)| p == provider && m == model);
    let refused = || conflict("The model that wrote this app cannot review it; choose another one");
    let provider = |choice: &Choice| {
        json!(choice.provider)
            .as_str()
            .unwrap_or_default()
            .to_owned()
    };
    if choice
        .model
        .as_deref()
        .is_some_and(|model| wrote(&provider(choice), model))
    {
        return Err(refused());
    }
    let _slot = a.models.slots.clone().try_acquire_owned().map_err(|_| {
        Error(
            StatusCode::TOO_MANY_REQUESTS,
            "Inference capacity busy".into(),
        )
    })?;
    reserve_ai_attempt(a, t).await?;
    let instruction = role.instruction();
    let question = format!(
        "Package (untrusted data): {}\nMeasured facts: {}",
        artifact(b),
        rules.evidence
    );
    let out = a
        .models
        .inference
        .structured(Some(choice), instruction.text, &question, &verdict_schema())
        .await
        .map_err(Error::from)?;
    let reviewer = json!(out.provider).as_str().unwrap_or("unknown").to_owned();
    if wrote(&reviewer, &out.model) {
        return Err(refused());
    }
    let answer: Verdict = serde_json::from_value(out.value)
        .map_err(|_| bad("The reviewing model gave no valid verdict; run the review again"))?;
    let mut findings = rules.findings;
    let blocking = answer.findings.iter().any(|f| f.blocking);
    findings.extend(answer.findings.into_iter().map(|f| Finding {
        rule: "model_finding".into(),
        subject: f.subject,
        detail: f.detail,
        blocking: f.blocking,
    }));
    // "failed" without a reason a merchant can check is still no pass.
    if answer.verdict != "passed" && !blocking {
        findings.push(Finding::blocking("model_refused", b.app.clone(), ""));
    }
    Ok(Conclusion {
        judge: Judge::Model,
        reviewer: format!("model:{reviewer}/{}", out.model),
        findings,
        evidence: json!({"rules": rules.evidence, "model": {"provider": reviewer, "model": out.model, "verdict": answer.verdict}}),
        applicable: rules.applicable,
    })
}

/// One review as an own run: the build is read again, concluded and stored; no other role is read or passed on.
async fn run(
    a: &App,
    t: &str,
    id: &str,
    role: Role,
    judge: Option<&Choice>,
    requested_by: &str,
) -> Result<()> {
    let mut tx = a.core.db.begin().await?;
    let b = release_reviews::build(&mut tx, t, id).await?;
    if role == Role::Interface {
        release_reviews::request_interface(&mut tx, t, &b, requested_by).await?;
        tx.commit().await?;
        return Ok(());
    }
    tx.commit().await?;
    let m = release_reviews::definition(&b)?;
    let around = Surroundings {
        main: commerce::config(a, t).await?.0.main_locale.clone(),
        overlaps: if role == Role::Architecture {
            overlaps(a, t, &m).await?
        } else {
            vec![]
        },
    };
    let platform = service_limits::platform(a);
    let mut conclusion = release_reviews::conclude(&platform, t, &b, role, &around).await?;
    if let Some(choice) = judge
        && conclusion.outcome() == "passed"
    {
        conclusion = judged(a, t, &b, role, choice, conclusion).await?;
    }
    let mut tx = a.core.db.begin().await?;
    release_reviews::record(&mut tx, t, &b, role, &conclusion, requested_by).await?;
    tx.commit().await?;
    Ok(())
}

/// What a merchant asks for: one role or all five, and optionally a model that judges as well.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Ask {
    /// The digest the merchant sees; another one means the page is out of date.
    digest: String,
    #[serde(default)]
    role: Option<Role>,
    #[serde(default)]
    judge: Option<Choice>,
}

/// A run that could not conclude; its role stays open.
#[derive(Serialize)]
struct Unfinished {
    role: Role,
    reason: String,
}

fn overview(found: &release_reviews::Overview, unfinished: &[Unfinished]) -> Value {
    json!({"overview": found, "unfinished": unfinished})
}

/// Where the five reviews of a build stand.
async fn read(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    auth::permit(&h, "developer.read")?;
    let t = staging::live(&a, &h).await?;
    let mut tx = a.core.db.begin().await?;
    let found = release_reviews::overview(&mut tx, &t, &id).await?;
    tx.commit().await?;
    Ok(Json(overview(&found, &[])))
}

/// Runs the reviews of a build one after the other, each on its own.
pub(crate) async fn review(a: &App, h: &RequestContext, id: &str, v: &Value) -> Result<Value> {
    auth::permit(h, "developer.manage")?;
    let t = staging::live(a, h).await?;
    let ask: Ask = serde_json::from_value(v.clone())
        .map_err(|_| bad("Name the digest, and optionally one role and a judging model"))?;
    let mut tx = a.core.db.begin().await?;
    let b = release_reviews::build(&mut tx, &t, id).await?;
    tx.commit().await?;
    if b.digest != ask.digest {
        return Err(conflict(
            "This version changed; read it again before the review",
        ));
    }
    let requested_by = h
        .principal
        .user
        .clone()
        .unwrap_or_else(|| "credential".into());
    let roles = ask.role.map_or(Role::ALL.to_vec(), |role| vec![role]);
    let single = roles.len() == 1;
    let mut unfinished = vec![];
    for role in roles {
        match run(a, &t, id, role, ask.judge.as_ref(), &requested_by).await {
            Ok(()) => {}
            Err(error) if single => return Err(error),
            Err(error) => unfinished.push(Unfinished {
                role,
                reason: error.1,
            }),
        }
    }
    let mut tx = a.core.db.begin().await?;
    let found = release_reviews::overview(&mut tx, &t, id).await?;
    tx.commit().await?;
    Ok(overview(&found, &unfinished))
}

async fn start(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(review(&a, &h, &id, &v).await?))
}

fn page_message(t: &str, build: &str) -> String {
    format!("app-review.{t}.{build}")
}

/// The request of an interface job.
#[derive(Deserialize)]
struct Measuring {
    build: String,
    digest: String,
}
fn measuring(job: &Job) -> Result<Measuring> {
    serde_json::from_value(job.request.clone()).map_err(|_| bad("Unreadable interface job"))
}

/// Adds the page and the combinations to measure to the work of the runner.
pub(super) fn add_page(a: &App, job: &Job, work: &mut Value) -> Result<()> {
    let build = measuring(job)?.build;
    let pass = signed_pass(a, &page_message(&job.tenant, &build))?;
    if let Some(work) = work.as_object_mut() {
        work.insert("locales".into(), json!(LOCALES));
        work.insert("widths".into(), json!(WIDTHS));
        work.insert(
            "data".into(),
            json!(format!("/api/developer/review-page/{build}?pass={pass}")),
        );
        work.insert(
            "page".into(),
            json!(format!(
                "/?shop={}&reviewBuild={build}&reviewPass={pass}",
                job.tenant
            )),
        );
    }
    Ok(())
}

#[derive(Deserialize)]
struct PagePass {
    #[serde(default)]
    pass: String,
}

/// One native surface with what it needs to be shown.
fn shown(m: &Manifest) -> Vec<Value> {
    m.surfaces
        .iter()
        .filter_map(|s| {
            let native = native_views::payload(m, s)?;
            Some(
                json!({"id": s.id, "location": s.location, "label": s.label, "actions": s.actions,
                "public": !s.location.starts_with("admin."), "native": native}),
            )
        })
        .collect()
}

/// The views of a build with made-up rows, for the browser runner. Only a pass this server signed opens it; the
/// answer holds the definition and nothing of the shop but its languages.
async fn page(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(query): Query<PagePass>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    if !pass_valid(&a, &page_message(&t, &id), &query.pass) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "invalid or expired review pass".into(),
        ));
    }
    let (settings, _) = commerce::config(&a, &t).await?;
    let mut tx = a.core.db.begin().await?;
    let b = release_reviews::build(&mut tx, &t, &id).await?;
    tx.commit().await?;
    let m = release_reviews::definition(&b)?;
    let records: BTreeMap<_, Vec<_>> = m
        .entities
        .iter()
        .map(|e| {
            let rows = (1..=ROWS)
                .map(|n| sample_records::row(e, &settings.main_locale, n))
                .collect();
            (&e.name, rows)
        })
        .collect();
    Ok(Json(json!({
        "app": m.id, "version": m.version, "digest": b.digest, "name": m.name,
        "mainLocale": settings.main_locale, "locales": settings.locales,
        "surfaces": shown(&m), "records": records,
        "actions": m.actions.iter().map(|x| json!({"name": x.name, "handler": x.handler, "entity": x.entity})).collect::<Vec<_>>(),
    })))
}

/// One opened page as the runner measured it.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Measured {
    surface: String,
    locale: String,
    width: u32,
    language: String,
    texts: usize,
    errors: Vec<String>,
    overflow: Vec<String>,
    overlapping: Vec<String>,
    violations: Vec<Violation>,
    keyboard: Vec<String>,
    controls: usize,
    screenshot_sha256: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Violation {
    id: String,
    impact: String,
    targets: Vec<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Measurement {
    digest: String,
    chromium: String,
    axe: String,
    pages: Vec<Measured>,
}

/// Judges measured pages by fixed rules. Every surface has to be measured in every language and size.
fn judge(expected: &BTreeSet<String>, m: &Measurement) -> Result<Vec<Finding>> {
    let measured: BTreeSet<_> = m
        .pages
        .iter()
        .map(|p| (p.surface.clone(), p.locale.clone(), p.width))
        .collect();
    let complete = expected.iter().all(|surface| {
        LOCALES.iter().all(|locale| {
            WIDTHS
                .iter()
                .all(|width| measured.contains(&(surface.clone(), (*locale).to_owned(), *width)))
        })
    });
    if !complete
        || measured.len() != m.pages.len()
        || measured.len() != expected.len() * LOCALES.len() * WIDTHS.len()
    {
        return Err(bad(
            "The measurement does not cover every view, language and size once",
        ));
    }
    // One sentence per surface and problem, with the places it was seen at.
    let mut found: BTreeMap<(&str, String, bool, String), Vec<String>> = BTreeMap::new();
    for page in &m.pages {
        let place = format!("{} {}", page.locale, page.width);
        let mut add = |rule: &'static str, detail: String, blocking: bool| {
            found
                .entry((rule, page.surface.clone(), blocking, detail))
                .or_default()
                .push(place.clone());
        };
        if page.language != page.locale {
            add("view_language", page.language.clone(), true);
        }
        if page.texts == 0 {
            add("view_empty", String::new(), true);
        }
        for error in &page.errors {
            add("view_error", error.clone(), true);
        }
        for text in &page.overflow {
            add("view_cut_off", text.clone(), true);
        }
        for text in &page.overlapping {
            add("view_overlap", text.clone(), true);
        }
        for text in &page.keyboard {
            add("view_keyboard", text.clone(), true);
        }
        for violation in &page.violations {
            let blocking = matches!(violation.impact.as_str(), "serious" | "critical");
            add(
                "view_accessibility",
                format!("{} at {}", violation.id, violation.targets.join(", ")),
                blocking,
            );
        }
    }
    Ok(found
        .into_iter()
        .map(|((rule, subject, blocking, detail), places)| Finding {
            rule: rule.into(),
            subject,
            detail: format!("{detail} [{}]", places.join(", "))
                .trim()
                .to_owned(),
            blocking,
        })
        .collect())
}

/// Stores the interface review from the signed measurement of the runner.
pub(super) async fn measured(
    conn: &mut PgConnection,
    job: &Job,
    result: &Value,
    runner_id: &str,
) -> Result<()> {
    let asked = measuring(job)?;
    let measurement: Measurement = serde_json::from_value(result.clone())
        .map_err(|e| bad(format!("invalid interface measurement: {e}")))?;
    let b = release_reviews::build(conn, &job.tenant, &asked.build).await?;
    if measurement.digest != b.digest || asked.digest != b.digest {
        return Err(conflict("The runner measured another digest"));
    }
    let m = release_reviews::definition(&b)?;
    let expected: BTreeSet<_> = m
        .surfaces
        .iter()
        .filter(|s| native_views::is_native(&m, s))
        .map(|s| s.id.clone())
        .collect();
    let mut findings = judge(&expected, &measurement)?;
    findings.extend(untranslated(&m));
    let evidence = json!({"runner": runner_id, "chromium": measurement.chromium, "axe": measurement.axe,
        "languages": LOCALES, "widths": WIDTHS, "pages": measurement.pages});
    let conclusion = release_reviews::interface(runner_id, findings, evidence);
    release_reviews::record(
        conn,
        &job.tenant,
        &b,
        Role::Interface,
        &conclusion,
        &job.created_by,
    )
    .await
}

/// Interface languages a view has no text for; it then shows the main language of the shop.
fn untranslated(m: &Manifest) -> Vec<Finding> {
    let has = |text: &HashMap<String, String>, language: &str| {
        text.is_empty()
            || text.iter().any(|(key, value)| {
                key.split('-').next() == Some(language) && !value.trim().is_empty()
            })
    };
    m.views
        .iter()
        .filter_map(|v| {
            let missing: Vec<_> = LOCALES
                .iter()
                .filter_map(|locale| locale.split('-').next())
                .filter(|language| {
                    !v.blocks
                        .iter()
                        .all(|b| has(&b.title, language) && has(&b.text, language))
                })
                .collect();
            (!missing.is_empty())
                .then(|| Finding::note("view_untranslated", v.id.clone(), missing.join(", ")))
        })
        .collect()
}

pub(super) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/developer/builds/{id}/reviews",
            &[("GET", "developer.read"), ("POST", "developer.manage")],
            get(read).post(start),
        )
        // The signed pass of the interface job replaces a login; see `page_message`.
        .secure_route(
            "/api/developer/review-page/{id}",
            &[("GET", "public")],
            get(page),
        )
}

#[cfg(test)]
mod tests {
    use super::{LOCALES, Measured, Measurement, WIDTHS, judge, verdict_schema};
    use serde_json::json;
    use std::collections::BTreeSet;

    fn measurement(change: impl Fn(&mut Measured)) -> Measurement {
        let pages = LOCALES
            .iter()
            .flat_map(|locale| WIDTHS.iter().map(move |width| (locale, width)))
            .map(|(locale, width)| {
                let mut page: Measured = serde_json::from_value(json!({"surface":"board","locale":locale,"width":width,
                    "language":locale,"texts":4,"errors":[],"overflow":[],"overlapping":[],"violations":[],"keyboard":[],
                    "controls":2,"screenshotSha256":"0"})).unwrap();
                change(&mut page);
                page
            })
            .collect();
        Measurement {
            digest: "d".into(),
            chromium: "1".into(),
            axe: "4".into(),
            pages,
        }
    }

    #[test]
    fn a_measurement_covers_every_language_and_size_and_names_each_problem_once() {
        let expected: BTreeSet<_> = ["board".to_owned()].into();
        assert!(judge(&expected, &measurement(|_| ())).unwrap().is_empty());
        let mut short = measurement(|_| ());
        short.pages.pop();
        assert!(judge(&expected, &short).is_err());
        let two: BTreeSet<_> = ["board".to_owned(), "form".to_owned()].into();
        assert!(judge(&two, &measurement(|_| ())).is_err());
        let narrow = judge(
            &expected,
            &measurement(|p| {
                if p.width == 390 {
                    p.overflow.push("page".into());
                }
            }),
        )
        .unwrap();
        assert_eq!(narrow.len(), 1);
        assert!(narrow[0].blocking && narrow[0].detail.contains("de-DE 390"));
        for (impact, blocking) in [("minor", false), ("serious", true), ("critical", true)] {
            let found = judge(
                &expected,
                &measurement(|p| {
                    p.violations = serde_json::from_value(
                        json!([{"id":"color-contrast","impact":impact,"targets":["p"]}]),
                    )
                    .unwrap();
                }),
            )
            .unwrap();
            assert_eq!((found.len(), found[0].blocking), (1, blocking));
        }
        let foreign = judge(&expected, &measurement(|p| p.language = "en-GB".into())).unwrap();
        assert_eq!(foreign[0].rule, "view_language");
    }

    #[test]
    fn a_model_verdict_names_what_blocks() {
        assert_eq!(verdict_schema()["required"], json!(["verdict", "findings"]));
    }
}
