//! The specification behind a business goal: who acts, which data and capabilities it needs and which acceptance tests decide it, checked for completeness and pinned by a digest.
use crate::Check;
use crate::plan;
use serde::{Deserialize, Serialize};

/// One required capability derived from a free-form business goal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequiredCapabilityIntent {
    pub name: String,
    pub intent: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub stateful: bool,
    #[serde(default)]
    pub requires_platform_change: bool,
}

/// One executable acceptance test attached to an `ExecutableSpec`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AcceptanceTestSpec {
    pub id: String,
    pub given: String,
    pub when: String,
    pub then: String,
    pub invariant: String,
}

/// Structured, verifiable specification compiled from a natural-language business request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutableSpec {
    pub spec_id: String,
    pub goal_summary: String,
    pub actors: Vec<String>,
    pub data_entities: Vec<String>,
    pub decisions: Vec<String>,
    pub required_capabilities: Vec<RequiredCapabilityIntent>,
    pub success_metrics: Vec<String>,
    pub approval_gates: Vec<String>,
    pub acceptance_tests: Vec<AcceptanceTestSpec>,
    #[serde(default)]
    pub digest: String,
}

/// Validate completeness of a goal-derived specification and pin its deterministic SHA-256 digest.
pub fn compile_goal_spec(mut spec: ExecutableSpec) -> Check<ExecutableSpec> {
    if spec.spec_id.trim().is_empty() || spec.goal_summary.trim().is_empty() {
        return Err("executable spec requires specId and goalSummary".into());
    }
    if spec.actors.is_empty()
        || spec.data_entities.is_empty()
        || spec.required_capabilities.is_empty()
    {
        return Err(
            "executable spec requires actors, dataEntities and requiredCapabilities".into(),
        );
    }
    if spec.success_metrics.is_empty() || spec.acceptance_tests.is_empty() {
        return Err("executable spec requires successMetrics and acceptanceTests".into());
    }
    for test in &spec.acceptance_tests {
        if test.id.trim().is_empty()
            || test.given.trim().is_empty()
            || test.when.trim().is_empty()
            || test.then.trim().is_empty()
            || test.invariant.trim().is_empty()
        {
            return Err(format!("acceptance test '{}' is incomplete", test.id));
        }
    }
    spec.digest = String::new();
    spec.digest = plan::digest(&spec);
    Ok(spec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn spec() -> serde_json::Value {
        json!({
            "specId": "trade-in",
            "goalSummary": "Take used machines in payment",
            "actors": ["customer", "appraiser"],
            "dataEntities": ["machine"],
            "decisions": ["appraised value"],
            "requiredCapabilities": [{"name": "appraise", "intent": "Value a used machine"}],
            "successMetrics": ["appraisals per week"],
            "approvalGates": ["value above 10000"],
            "acceptanceTests": [{
                "id": "credit", "given": "an appraised machine", "when": "a new one is bought",
                "then": "its value reduces the price", "invariant": "the books balance"
            }]
        })
    }

    #[test]
    fn a_goal_is_pinned_only_with_actors_data_capabilities_metrics_and_whole_tests() {
        let compiled = |value| compile_goal_spec(serde_json::from_value(value).unwrap());
        let first = compiled(spec()).unwrap();
        assert_eq!(first.digest.len(), 64);
        let mut stated = spec();
        stated["digest"] = json!("claimed");
        assert_eq!(compiled(stated).unwrap().digest, first.digest);
        let mut other = spec();
        other["decisions"] = json!(["fixed value"]);
        assert_ne!(compiled(other).unwrap().digest, first.digest);
        for part in [
            "actors",
            "dataEntities",
            "requiredCapabilities",
            "successMetrics",
            "acceptanceTests",
        ] {
            let mut open = spec();
            open[part] = json!([]);
            assert!(compiled(open).unwrap_err().contains(part), "{part}");
        }
        for part in ["id", "given", "when", "then", "invariant"] {
            let mut open = spec();
            open["acceptanceTests"][0][part] = json!(" ");
            assert!(compiled(open).unwrap_err().contains("incomplete"), "{part}");
        }
    }
}
