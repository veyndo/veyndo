//! Development work a run carries out: the brief a merchant approved, how a build from it can end, and what the run
//! shows of both. Building and reviewing belong to App Studio; this module only knows the outcome.
use super::verdict::{Stated, VerdictKind};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use veyndo_cognition::inference::meter::Cost;
use veyndo_core::document::{lenient, view};
use veyndo_core::{Result, conflict};

/// The checkpoint that holds the outcome of a finished build.
pub const RESULT: &str = "development";
/// The checkpoint that holds the attempts which ended without one.
pub const ATTEMPTS: &str = "development-attempts";
/// The checkpoint that says the released result was taken back.
pub const REVERTED: &str = "development-reverted";
/// The checkpoints of model calls whose answer could not be used start with this; each holds what they cost.
pub const UNUSABLE: &str = "unusable-";

/// Approved development work, stored with the request of its run.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Work {
    /// The identifier of the new extension.
    #[serde(deserialize_with = "lenient")]
    pub app: String,
    /// What it must do.
    #[serde(deserialize_with = "lenient")]
    pub brief: String,
    /// The private workspace it is built for.
    #[serde(deserialize_with = "lenient")]
    pub environment: String,
    /// The shop that owns the workspace and the builds.
    #[serde(deserialize_with = "lenient")]
    pub live: String,
    /// When it was approved, in database time: a build saved since then belongs to this work.
    #[serde(deserialize_with = "lenient")]
    pub approved_at: String,
}
/// How a build from a brief ends. An error is none of these: the attempt failed and may be repeated.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Outcome {
    /// A reviewable version was saved; it is neither staged nor released.
    Build {
        build_id: String,
        digest: String,
        app: String,
        version: String,
    },
    /// The index entry that already does this.
    Exists { entry: String },
    /// The platform cannot do it, for this reason.
    NotPossible { reason: String },
}
/// A finished build with what it cost.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Finished {
    #[serde(flatten)]
    pub outcome: Outcome,
    #[serde(default)]
    pub cost: Cost,
}
/// An attempt that ended without a build.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Attempt {
    pub status: u16,
    pub cost: Cost,
}
/// The development part of a run request.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Request {
    #[serde(deserialize_with = "lenient")]
    development: Option<Work>,
}
/// The approved development work of a run, if it is a development run.
pub fn work(request: &Value) -> Option<Work> {
    view::<Request>(request).development
}
/// The verdict inside saved run evidence.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Evidence {
    #[serde(deserialize_with = "lenient")]
    verdict: Stated,
}
/// The work a saved verdict proposes; only a build proposes any.
pub fn proposed(evidence: &Value) -> Result<(String, String)> {
    let verdict = view::<Evidence>(evidence).verdict;
    let work = verdict
        .work()
        .filter(|_| verdict.kind() == Some(VerdictKind::Build))
        .ok_or(conflict("This run proposes no development work"))?;
    Ok((work.app.clone(), work.brief.clone()))
}

/// The development checkpoints of a run.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Checkpoints {
    development: Value,
    #[serde(rename = "development-attempts", deserialize_with = "lenient")]
    attempts: Vec<Attempt>,
    #[serde(rename = "development-reverted")]
    reverted: Value,
}
/// The outcome a run saved, once its build ended in one.
pub fn finished(checkpoint: &Value) -> Option<Finished> {
    let saved = view::<Checkpoints>(checkpoint).development;
    serde_json::from_value(saved).ok()
}
/// The attempts of a run that ended without a build.
pub fn attempts(checkpoint: &Value) -> Vec<Attempt> {
    view::<Checkpoints>(checkpoint).attempts
}
/// What a caller sees of a development run.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub app: String,
    pub environment: String,
    /// How it ended; absent while it has not.
    #[serde(flatten)]
    pub result: Option<Outcome>,
    pub failed_attempts: usize,
    /// When the released result was taken back.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub reverted_at: Value,
}
/// The progress of a development run; nothing for any other run.
pub fn progress(request: &Value, checkpoint: &Value) -> Option<Progress> {
    let work = work(request)?;
    let saved: Checkpoints = view(checkpoint);
    Some(Progress {
        app: work.app,
        environment: work.environment,
        result: finished(checkpoint).map(|f| f.outcome),
        failed_attempts: saved.attempts.len(),
        reverted_at: saved.reverted,
    })
}

/// The cost a planning turn published with its evidence.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Published {
    #[serde(deserialize_with = "lenient")]
    cost: Option<Cost>,
}
/// One saved model answer.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Answered {
    #[serde(deserialize_with = "lenient")]
    model: String,
    usage: Value,
}
/// What a run spent on models: its planning turn, as published or as far as it was journaled before the run stopped,
/// and every development attempt.
pub fn spent(evidence: &Value, checkpoint: &Value) -> Cost {
    let mut cost = view::<Published>(evidence).cost.unwrap_or_else(|| {
        let mut planned = Cost::default();
        for (_, answer) in checkpoint
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(key, _)| key.starts_with("model-"))
        {
            let answer: Answered = view(answer);
            planned.add(&answer.model, &answer.usage);
        }
        for (key, cost) in checkpoint.as_object().into_iter().flatten() {
            if key.starts_with(UNUSABLE) {
                planned.join(&view(cost));
            }
        }
        planned
    });
    for attempt in attempts(checkpoint) {
        cost.join(&attempt.cost);
    }
    if let Some(finished) = finished(checkpoint) {
        cost.join(&finished.cost);
    }
    cost
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_run_shows_its_development_without_the_brief() {
        let request = json!({"development":{"app":"gift_wrap","brief":"Wrap gifts","environment":"stage","live":"shop","approvedAt":"2027-01-01"}});
        assert!(progress(&json!({"execution":[]}), &json!({})).is_none());
        let waiting = json!(progress(&request, &json!({})));
        assert_eq!(
            waiting,
            json!({"app":"gift_wrap","environment":"stage","failedAttempts":0})
        );
        let checkpoint = json!({
            "development":{"outcome":"build","buildId":"b","digest":"d","app":"gift_wrap","version":"0.1.1","cost":{"modelCalls":2,"inputTokens":20,"outputTokens":7,"models":["m"]}},
            "development-attempts":[{"status":400,"cost":{"modelCalls":2,"inputTokens":9,"outputTokens":1,"models":["m"]}}]
        });
        let done = json!(progress(&request, &checkpoint));
        assert_eq!(
            done,
            json!({"app":"gift_wrap","environment":"stage","failedAttempts":1,"outcome":"build","buildId":"b","digest":"d","version":"0.1.1"})
        );
        assert!(!done.to_string().contains("Wrap"));
    }

    #[test]
    fn a_run_adds_up_planning_failed_attempts_and_the_build() {
        let call = json!({"model":"m","usage":{"input_tokens":5,"output_tokens":2}});
        // Before a turn is published its journaled answers count; afterwards the published cost does.
        let journal = json!({"model-1":call,"model-2":call,"context":{"model":"x"}});
        assert_eq!(spent(&json!({}), &journal).model_calls, 2);
        // A call whose answer could not be used was paid for as well.
        let stopped = json!({"model-1":call,"unusable-model-2":{"modelCalls":2,"inputTokens":40,"outputTokens":9,"models":["m"]}});
        let paid = spent(&json!({}), &stopped);
        assert_eq!((paid.model_calls, paid.input_tokens), (3, 45));
        let published =
            json!({"cost":{"modelCalls":3,"inputTokens":30,"outputTokens":6,"models":["m"]}});
        assert_eq!(spent(&published, &journal).model_calls, 3);
        let built = json!({
            "development":{"outcome":"exists","entry":"app.email","cost":{"modelCalls":1}},
            "development-attempts":[{"status":502,"cost":{"modelCalls":1,"outputTokens":4}}]
        });
        let all = spent(&published, &built);
        assert_eq!((all.model_calls, all.output_tokens), (5, 10));
    }

    #[test]
    fn only_a_build_verdict_proposes_work() {
        let work = json!({"app":"gift_wrap","brief":"Wrap gifts"});
        let evidence = |kind: &str| json!({"verdict":{"kind":kind,"reason":"r","work":work}});
        assert_eq!(
            proposed(&evidence("build")).unwrap(),
            ("gift_wrap".into(), "Wrap gifts".into())
        );
        for other in [evidence("use"), json!({}), json!({"verdict":null})] {
            assert!(proposed(&other).is_err());
        }
    }
}
