//! Operator quality view: the deployed commit, the nightly verification, the production smoke runs and the latest releases with their smoke result, read from the repository's GitHub Actions runs (configured repository, five-minute process cache); without configuration the view says so.
use super::auth;
use crate::foundation::App;
use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use veyndo_core::Result;
use veyndo_core::request_context::RequestContext;

const FRESH: Duration = Duration::from_secs(300);
static CACHE: Mutex<Option<(Instant, Value)>> = Mutex::new(None);

/// The repository and workflows the view reads.
struct Source {
    repo: String,
    token: Option<String>,
    nightly: String,
    smoke: String,
    journeys: Option<String>,
}

impl Source {
    fn from_env(var: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let repo = var("QUALITY_GITHUB_REPO").map(|r| r.trim().to_owned())?;
        let safe = |s: &str| {
            !s.is_empty()
                && s.len() <= 100
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b))
                && !s.contains("..")
        };
        let mut parts = repo.split('/');
        let valid = matches!((parts.next(), parts.next(), parts.next()), (Some(o), Some(n), None) if safe(o) && safe(n));
        let workflow = |key: &str, default: Option<&str>| {
            var(key)
                .map(|w| w.trim().to_owned())
                .or(default.map(str::to_owned))
                .filter(|w| safe(w) && w.ends_with(".yml"))
        };
        valid.then(|| Self {
            token: var("QUALITY_GITHUB_TOKEN").filter(|t| !t.trim().is_empty()),
            nightly: workflow("QUALITY_NIGHTLY_WORKFLOW", Some("verify.yml"))
                .unwrap_or("verify.yml".into()),
            smoke: workflow("QUALITY_SMOKE_WORKFLOW", Some("production-smoke.yml"))
                .unwrap_or("production-smoke.yml".into()),
            journeys: workflow("QUALITY_JOURNEY_WORKFLOW", None),
            repo,
        })
    }
}

/// One workflow run as GitHub returns it; only the fields the view shows.
#[derive(Deserialize, Default)]
#[serde(default)]
struct GithubRun {
    id: i64,
    event: Option<String>,
    status: Option<String>,
    conclusion: Option<String>,
    head_sha: Option<String>,
    head_branch: Option<String>,
    display_title: Option<String>,
    run_started_at: Option<String>,
    updated_at: Option<String>,
    html_url: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct GithubRuns {
    workflow_runs: Vec<GithubRun>,
}

/// One workflow run, reduced to what the operator reads.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Run {
    id: i64,
    event: Option<String>,
    status: Option<String>,
    conclusion: Option<String>,
    commit: Option<String>,
    branch: Option<String>,
    title: Option<String>,
    started_at: Option<String>,
    updated_at: Option<String>,
    url: Option<String>,
}

fn run(r: GithubRun) -> Run {
    Run {
        id: r.id,
        event: r.event,
        status: r.status,
        conclusion: r.conclusion,
        commit: r.head_sha.map(|s| s.chars().take(12).collect()),
        branch: r.head_branch,
        title: r.display_title,
        started_at: r.run_started_at,
        updated_at: r.updated_at,
        url: r.html_url,
    }
}

async fn runs(
    a: &App,
    s: &Source,
    workflow: &str,
    query: &str,
) -> std::result::Result<Vec<Run>, String> {
    let url = format!(
        "https://api.github.com/repos/{}/actions/workflows/{workflow}/runs?per_page=20{query}",
        s.repo
    );
    let mut request = a
        .http
        .get(url)
        .header("accept", "application/vnd.github+json")
        .header("user-agent", "veyndo-operator-console")
        .timeout(Duration::from_secs(5));
    if let Some(token) = &s.token {
        request = request.bearer_auth(token);
    }
    let response = request.send().await.map_err(|_| "unreachable".to_owned())?;
    if !response.status().is_success() {
        return Err(format!("http {}", response.status().as_u16()));
    }
    let body: GithubRuns = response.json().await.map_err(|_| "unreadable".to_owned())?;
    Ok(body.workflow_runs.into_iter().map(run).collect())
}

/// The newest releases (pushes to main) with the smoke run of their commit.
fn releases(smoke: &[Run]) -> Vec<Value> {
    smoke
        .iter()
        .filter(|r| r.event.as_deref() == Some("push"))
        .take(10)
        .map(|r| json!({"commit": r.commit, "title": r.title, "at": r.started_at, "smoke": r.conclusion, "status": r.status, "url": r.url}))
        .collect()
}

/// The cached view with this process's build commit.
fn with_commit(mut value: Value, deployed: &Value) -> Value {
    if let Some(fields) = value.as_object_mut() {
        fields.insert("deployedCommit".into(), deployed.clone());
    }
    value
}

pub(super) async fn snapshot(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    auth::actor(&h)?;
    let deployed = crate::catalog_routes::build_commit();
    let Some(source) = Source::from_env(|k| std::env::var(k).ok()) else {
        return Ok(Json(json!({
            "configured": false,
            "deployedCommit": deployed,
            "note": "set QUALITY_GITHUB_REPO (owner/name) and, for a private repository, QUALITY_GITHUB_TOKEN with actions:read",
        })));
    };
    if let Some((at, value)) = CACHE.lock().ok().and_then(|c| c.clone())
        && at.elapsed() < FRESH
    {
        return Ok(Json(with_commit(value, &json!(deployed))));
    }
    let (nightly, smoke, journeys) = tokio::join!(
        runs(&a, &source, &source.nightly, "&event=schedule"),
        runs(&a, &source, &source.smoke, ""),
        async {
            match &source.journeys {
                Some(w) => Some(runs(&a, &source, w, "").await),
                None => None,
            }
        }
    );
    let part = |r: std::result::Result<Vec<Run>, String>| match r {
        Ok(runs) => json!({"available": true, "runs": runs}),
        Err(e) => json!({"available": false, "error": e, "runs": []}),
    };
    let releases = smoke.as_ref().map(|s| releases(s)).unwrap_or_default();
    let value = json!({
        "configured": true,
        "repository": source.repo,
        "generatedAt": chrono::Utc::now().to_rfc3339(),
        "nightly": {"workflow": source.nightly, "runs": part(nightly)},
        "smoke": {"workflow": source.smoke, "runs": part(smoke)},
        "journeys": match journeys {
            Some(r) => json!({"workflow": source.journeys, "runs": part(r)}),
            None => json!({"workflow": null, "note": "no workflow runs the browser journeys against production; deployed journeys run manually (docs/testing.md)"}),
        },
        "releases": releases,
        "scope": "GitHub Actions runs of the configured repository, cached for five minutes per process; the deployed commit is this process's build",
    });
    if let Ok(mut c) = CACHE.lock() {
        *c = Some((Instant::now(), value.clone()));
    }
    Ok(Json(with_commit(value, &json!(deployed))))
}

#[cfg(test)]
mod tests {
    use super::{GithubRun, Source, releases, run};

    #[test]
    fn only_a_plain_owner_and_name_and_yml_workflows_are_read() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| v.to_string())
            }
        };
        assert!(Source::from_env(env(&[])).is_none());
        for bad in ["veyndo", "a/b/c", "../x/y", "a b/c", "a/"] {
            let pairs: &'static [(&str, &str)] =
                Box::leak(Box::new([("QUALITY_GITHUB_REPO", bad)]));
            assert!(Source::from_env(env(pairs)).is_none(), "{bad}");
        }
        let s = Source::from_env(env(&[
            ("QUALITY_GITHUB_REPO", "veyndo/veyndo"),
            ("QUALITY_SMOKE_WORKFLOW", "../secrets"),
            ("QUALITY_JOURNEY_WORKFLOW", "journeys.yml"),
        ]))
        .unwrap();
        assert_eq!(
            (s.nightly.as_str(), s.smoke.as_str()),
            ("verify.yml", "production-smoke.yml")
        );
        assert_eq!(s.journeys.as_deref(), Some("journeys.yml"));
        assert!(s.token.is_none());
    }

    #[test]
    fn releases_are_push_runs_with_their_smoke_conclusion() {
        let runs: Vec<_> = [
            r#"{"id":3,"event":"schedule","conclusion":"success","head_sha":"aaaaaaaaaaaaaaaa"}"#,
            r#"{"id":2,"event":"push","conclusion":"failure","head_sha":"bbbbbbbbbbbbbbbb","display_title":"Merge"}"#,
        ]
        .iter()
        .map(|text| run(serde_json::from_str::<GithubRun>(text).unwrap()))
        .collect();
        let r = releases(&runs);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0]["smoke"], "failure");
        assert_eq!(r[0]["commit"], "bbbbbbbbbbbb");
    }
}
