//! App Studio for agent runs: one build from an approved brief, the build an interrupted attempt already saved, and
//! taking a released build back. Every generation that ends without a build is recorded here with its cost, whether a
//! run or the visual editor asked for it.
use super::generation;
use crate::apps::{need_index, service_limits::platform};
use crate::commerce;
use crate::foundation::App;
use serde::Deserialize;
use serde_json::{Value, json};
use std::future::Future;
use std::time::Duration;
use veyndo::tenant_scope::{Scope, scoped};
use veyndo_app_platform::domain::design_context::reopened;
use veyndo_app_platform::service::released_build;
use veyndo_app_platform::store::developer_builds::written_since;
use veyndo_cognition::inference::Choice;
use veyndo_cognition::inference::meter::metered;
use veyndo_core::document::{lenient, view};
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Error, Result, StatusCode, conflict};
use veyndo_intelligence::domain::development::{Outcome, REVERTED, Work};
use veyndo_intelligence::ports::TakenBack;
use veyndo_intelligence::store::agent_runs::{self, Resting};
use veyndo_intelligence::store::failed_builds;

/// The longest one build may take; its model calls have limits of their own.
const LIMIT: Duration = Duration::from_secs(600);

/// Runs one generation. When it ends without a build after a model answered, the attempt is kept with its cost.
pub(super) async fn recorded(
    a: &App,
    live: &str,
    run: Option<&str>,
    (app, brief): (Option<&str>, &str),
    work: impl Future<Output = Result<Value>>,
) -> Result<Value> {
    let (result, cost) = metered(tokio::time::timeout(LIMIT, work)).await;
    let result = result.unwrap_or_else(|_| {
        Err(Error(
            StatusCode::GATEWAY_TIMEOUT,
            "The build took too long".into(),
        ))
    });
    if let Err(error) = &result
        && cost.model_calls > 0
    {
        let attempt = failed_builds::Attempt {
            run,
            app,
            brief,
            error,
            cost: &cost,
        };
        // The caller needs the reason of the failed build, not that of a failed note about it.
        if let Err(note) = failed_builds::record(a, live, &attempt).await {
            tracing::warn!(status = note.0.as_u16(), "failed build not recorded");
        }
    }
    result
}

/// The saved build as generation returns it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Saved {
    #[serde(deserialize_with = "lenient")]
    id: String,
    #[serde(deserialize_with = "lenient")]
    app: String,
    #[serde(deserialize_with = "lenient")]
    version: String,
    #[serde(deserialize_with = "lenient")]
    digest: String,
}
/// Starts one build from a brief over today's generation: a new, empty extension that the guided brief compiler
/// fills. It answers with a build or with the entry that already exists; a build that is not possible is an error of
/// the generation until App Studio states it as an outcome of its own.
async fn start(
    a: &App,
    h: &RequestContext,
    run: &str,
    work: &Work,
    choice: Option<&Choice>,
) -> Result<Outcome> {
    // Between the plan and its approval somebody may have installed or switched on exactly this app.
    let taken = format!("app.{}", work.app);
    for shop in [&work.live, &work.environment] {
        let index = need_index::for_verdict(a, shop, h).await?;
        if !index.readable {
            return Err(conflict(
                "The system index cannot be read, so nobody can say whether this already exists",
            ));
        }
        let withheld = index.withheld.iter().any(|names| names.contains(&work.app));
        if withheld || index.entries.iter().any(|e| e.id == taken) {
            return Ok(Outcome::Exists { entry: taken });
        }
    }
    let (settings, _) = commerce::config(a, &work.live).await?;
    let request = json!({
        "environment": work.environment,
        "prompt": work.brief,
        "mode": "compose",
        "inference": choice.map_or_else(|| json!({"provider":"platform","model":null}), |c| json!(c)),
        "manifest": {"id":work.app,"version":"0.1.0","coreApi":"1","runtime":"declarative",
            "name":{settings.main_locale.as_str():work.app},
            "permissions":["data.read","data.write","admin.slot"],
            "entities":[],"views":[],"surfaces":[],"actions":[],"slots":[],"settings":[]},
    });
    let saved: Saved = view(
        &recorded(
            a,
            &work.live,
            Some(run),
            (Some(&work.app), &work.brief),
            generation::generate(a, &work.live, h, &request),
        )
        .await?,
    );
    if saved.app != work.app {
        return Err(conflict("The build belongs to another extension"));
    }
    Ok(Outcome::Build {
        build_id: saved.id,
        digest: saved.digest,
        app: saved.app,
        version: saved.version,
    })
}
/// One build for a run. Builds belong to the live shop, so they are written as its trusted owner writes them.
pub(crate) async fn develop(
    a: &App,
    h: &RequestContext,
    run: &str,
    work: &Work,
    choice: Option<&Choice>,
) -> Result<Outcome> {
    scoped(Scope::System, start(a, h, run, work, choice)).await
}
/// The build this work already has: written by a model for this workspace from this brief since the approval.
pub(crate) async fn developed(a: &App, work: &Work) -> Result<Option<Outcome>> {
    let written = written_since(
        a,
        &work.live,
        &work.app,
        &work.environment,
        &work.approved_at,
    );
    let builds = scoped(Scope::System, written).await?;
    Ok(builds
        .into_iter()
        .find(|b| reopened(&b.prompt).0 == work.brief)
        .map(|b| Outcome::Build {
            build_id: b.id,
            digest: b.digest,
            app: b.app,
            version: b.version,
        }))
}
/// Takes a released build out of the live shop again and notes it with the run that built it, or does neither.
pub(crate) async fn take_back(
    a: &App,
    h: &RequestContext,
    live: &str,
    build: &str,
    run: Resting<'_>,
) -> Result<TakenBack> {
    let host = platform(a);
    let taken = async {
        let mut tx = a.db.begin_privileged().await?;
        let taken = released_build::take_back_tx(&host, &mut tx, h, live, build).await?;
        let taken = match taken {
            released_build::TakenBack::Deactivated { app } => TakenBack::Deactivated { app },
            released_build::TakenBack::Restored { app, version } => {
                TakenBack::Restored { app, version }
            }
            released_build::TakenBack::Kept { app, reason } => {
                return Ok(TakenBack::Kept { app, reason });
            }
        };
        let at = agent_runs::now(&mut *tx).await?;
        agent_runs::annotate(&mut tx, run, REVERTED, &json!(at)).await?;
        tx.commit().await?;
        Ok(taken)
    };
    scoped(Scope::System, taken).await
}
