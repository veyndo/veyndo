//! Builds of hook programs: the server only queues them, the signed runner compiles them in the locked container.
//! A stored package may name a program only when its component is the measured result of exactly that program.
use crate::domain::hook_program::{self, Problem};
use crate::ports;
use crate::store::developer_jobs::{self, Job, Kind};
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use std::time::Duration;
use tokio::time::{Instant, sleep};
use veyndo_app_model::commerce_hooks::{Contract, Program};
use veyndo_core::{Error, Result, State, bad};
use veyndo_runtime::tenant_scope::{Scope, scoped};

/// How long a caller waits for the container once the runner took the program.
const DEADLINE: Duration = Duration::from_secs(120);
/// A runner that is idle asks for work every few seconds. When none held any work for this long while the program
/// waited, none is working.
const UNCLAIMED: Duration = Duration::from_secs(30);
const PAUSE: Duration = Duration::from_millis(400);
/// How often a waiting caller looks whether the runner is busy with other work.
const LOOK: Duration = Duration::from_secs(3);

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

/// Whether a runner holds work of any shop right now. It does one piece at a time, so everything else waits for it.
async fn runner_at_work(a: &State) -> Result<bool> {
    scoped(Scope::System, async {
        let mut tx = a.db.begin().await?;
        let at_work = developer_jobs::in_hand(&mut tx).await?
            || ports::directory()?.page_check_in_hand(&mut tx).await?;
        tx.commit().await?;
        Ok(at_work)
    })
    .await
}

/// How long the caller of an unfinished build has waited for a runner to show up, and for the one that took it.
struct Patience {
    /// The last moment a runner was seen at work, or the start of the wait.
    seen: Instant,
    taken: Option<Instant>,
}

impl Patience {
    fn new(now: Instant) -> Self {
        Patience {
            seen: now,
            taken: None,
        }
    }

    /// A program the runner has taken is a runner at work.
    fn note(&mut self, now: Instant, state: &str, at_work: bool) {
        self.taken = (state == "running").then(|| self.taken.unwrap_or(now));
        if at_work || self.taken.is_some() {
            self.seen = now;
        }
    }

    fn ended(&self, now: Instant) -> Option<Error> {
        match self.taken {
            Some(taken) if now.duration_since(taken) > DEADLINE => Some(Error::unavailable_at(
                "/commerceHooks/program/build",
                "The page verifier has the hook program and has not finished it yet; build again in a moment to get its result".into(),
            )),
            None if now.duration_since(self.seen) > UNCLAIMED => Some(Error::unavailable_at(
                "/commerceHooks/program",
                "No page verifier took the hook program; start the page verifier of this installation, or scripts/glass_qa_runner.py when it runs from source, and build again".into(),
            )),
            _ => None,
        }
    }
}

/// Builds a program and waits for the measured result: in the queue as long as a runner is at work, and a limited time
/// once it took the program.
pub async fn build(a: &State, t: &str, program: &Program, actor: &str) -> Result<HookBuild> {
    let mut current = request(a, t, program, actor).await?;
    let mut patience = Patience::new(Instant::now());
    let mut looked = Instant::now();
    while matches!(current.state.as_str(), "queued" | "running") {
        let look = current.state == "queued" && looked.elapsed() > LOOK;
        let at_work = look && runner_at_work(a).await?;
        let now = Instant::now();
        if look {
            looked = now;
        }
        patience.note(now, &current.state, at_work);
        if let Some(reason) = patience.ended(now) {
            return Err(reason);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, seconds: u64) -> Instant {
        start + Duration::from_secs(seconds)
    }

    #[test]
    fn a_program_waits_as_long_as_a_runner_is_at_work() {
        let start = Instant::now();
        let mut patience = Patience::new(start);
        for second in (0..600).step_by(3) {
            patience.note(at(start, second), "queued", true);
            assert!(patience.ended(at(start, second)).is_none(), "{second}");
        }
        patience.note(at(start, 620), "queued", false);
        assert!(patience.ended(at(start, 620)).is_none());
        patience.note(at(start, 630), "queued", false);
        let none = patience.ended(at(start, 630)).unwrap();
        assert!(none.1.starts_with("No page verifier took"), "{}", none.1);
    }

    #[test]
    fn a_program_the_runner_took_has_its_own_time() {
        let start = Instant::now();
        let mut patience = Patience::new(start);
        patience.note(at(start, 25), "queued", false);
        patience.note(at(start, 200), "running", false);
        patience.note(at(start, 319), "running", false);
        assert!(patience.ended(at(start, 319)).is_none());
        let slow = patience.ended(at(start, 321)).unwrap();
        assert!(slow.1.starts_with("The page verifier has"), "{}", slow.1);
        // A lease that ran out puts the program back into the queue; the runner was there until now.
        patience.note(at(start, 322), "queued", false);
        assert!(patience.ended(at(start, 322)).is_none());
    }
}
