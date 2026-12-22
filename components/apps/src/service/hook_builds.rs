//! Builds of hook programs: the server only queues them, the signed runner compiles them in the locked container.
//! A stored package may name a program only when its component is the measured result of exactly that program.
use crate::domain::hook_program::{self, Problem};
use crate::store::developer_jobs::{self, Job, Kind};
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use std::time::Duration;
use tokio::time::{Instant, sleep};
use veyndo_app_model::commerce_hooks::{Contract, Program};
use veyndo_core::{Error, Result, State, StatusCode, bad};

/// How long a caller waits for the container.
const DEADLINE: Duration = Duration::from_secs(120);
/// After this time without any runner the caller is told that none is working.
const UNCLAIMED: Duration = Duration::from_secs(30);
const PAUSE: Duration = Duration::from_millis(400);

/// A build as its author sees it.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HookBuild {
    pub id: String,
    pub state: String,
    pub subject: String,
    pub component: Option<String>,
    pub problem: Option<Problem>,
}
impl HookBuild {
    fn of(job: &Job) -> Self {
        let measured = job.result.as_ref().and_then(hook_program::measured);
        let (component, problem) = match measured.as_ref().map(|m| m.component()) {
            Some(Ok(component)) => (Some(component.to_owned()), None),
            Some(Err(problem)) => (None, Some(problem)),
            None => (
                None,
                job.error.as_ref().map(|error| Problem {
                    author: false,
                    detail: error.clone(),
                }),
            ),
        };
        HookBuild {
            id: job.id.clone(),
            state: job.state.clone(),
            subject: job.subject.clone(),
            component,
            problem,
        }
    }
}

/// Queues the build of a program, or returns the finished one of the same program and toolchain.
pub async fn request(a: &State, t: &str, program: &Program, actor: &str) -> Result<HookBuild> {
    if !program.bounded() {
        return Err(Error::validation(
            "/commerceHooks/program",
            "A hook program is TypeScript text of at most 12 KiB".into(),
        ));
    }
    let mut tx = a.db.begin().await?;
    let job = developer_jobs::request(
        &mut tx,
        t,
        Kind::HookBuild,
        &hook_program::subject(program),
        &json!({"source": program.source, "language": program.language}),
        actor,
    )
    .await?;
    tx.commit().await?;
    Ok(HookBuild::of(&job))
}

/// Builds a program and waits for the measured result.
pub async fn build(a: &State, t: &str, program: &Program, actor: &str) -> Result<HookBuild> {
    let mut current = request(a, t, program, actor).await?;
    let started = Instant::now();
    while matches!(current.state.as_str(), "queued" | "running") {
        let waited = started.elapsed();
        if waited > DEADLINE || (current.state == "queued" && waited > UNCLAIMED) {
            return Err(Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "No page verifier took the hook program; start the page verifier of this installation, or scripts/glass_qa_runner.py when it runs from source, and build again".into(),
            ));
        }
        sleep(PAUSE).await;
        let mut tx = a.db.begin().await?;
        let job = developer_jobs::of_subject(&mut tx, t, Kind::HookBuild, &current.subject).await?;
        tx.commit().await?;
        current = HookBuild::of(&job.ok_or_else(|| bad("The hook build disappeared"))?);
    }
    Ok(current)
}

/// Refuses a package whose component was not compiled from the program it shows.
pub async fn admit(conn: &mut PgConnection, t: &str, hooks: Option<&Contract>) -> Result<()> {
    let Some((hooks, program)) = hooks.and_then(|h| Some((h, h.program.as_ref()?))) else {
        return Ok(());
    };
    let job = developer_jobs::of_subject(conn, t, Kind::HookBuild, &hook_program::subject(program))
        .await?;
    let compiled = job
        .as_ref()
        .and_then(|job| job.result.as_ref())
        .and_then(hook_program::measured)
        .is_some_and(|m| m.component() == Ok(hooks.source.as_str()));
    if compiled {
        Ok(())
    } else {
        Err(Error::validation(
            "/commerceHooks/program",
            "The component is not the build of this program; build the program again".into(),
        ))
    }
}
