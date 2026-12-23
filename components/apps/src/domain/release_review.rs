//! The five separate reviews an App Studio build needs before it goes live: who reviews what by which instruction,
//! what a review may conclude, and when the reviews of a digest release it.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::{Error, Result, hash};

/// What a review is responsible for. Each role is a run of its own with its own instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Contracts, permissions and duplicates against the system index.
    Architecture,
    /// Egress, scopes, secrets and shop boundaries.
    Security,
    /// Examples and contract tests observed on the build.
    Behaviour,
    /// Native views rendered in Chromium.
    Interface,
    /// Money, tax, currency and limits.
    Economics,
}

/// The versioned text a role works by. A model that judges reads exactly this text.
pub struct Instruction {
    pub id: &'static str,
    pub text: &'static str,
}
impl Instruction {
    pub fn sha256(&self) -> String {
        hash(self.text)
    }
}

impl Role {
    pub const ALL: [Role; 5] = [
        Role::Architecture,
        Role::Security,
        Role::Behaviour,
        Role::Interface,
        Role::Economics,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Role::Architecture => "architecture",
            Role::Security => "security",
            Role::Behaviour => "behaviour",
            Role::Interface => "interface",
            Role::Economics => "economics",
        }
    }
    pub fn instruction(self) -> Instruction {
        macro_rules! instruction {
            ($name:literal) => {
                Instruction {
                    id: concat!("app-review-", $name, "@1"),
                    text: include_str!(concat!(
                        "../../../../crates/cognition/prompts/app-review-",
                        $name,
                        ".v1.txt"
                    )),
                }
            };
        }
        match self {
            Role::Architecture => instruction!("architecture"),
            Role::Security => instruction!("security"),
            Role::Behaviour => instruction!("behaviour"),
            Role::Interface => instruction!("interface"),
            Role::Economics => instruction!("economics"),
        }
    }
}

/// Every rule a finding may name. The interface has a sentence for each of them.
pub const RULES: [&str; 45] = [
    "contract_invalid",
    "permission_unused",
    "duplicate_capability",
    "shared_place",
    "secret_in_package",
    "shop_in_package",
    "foreign_address",
    "service_unapproved",
    "component_reach",
    "public_write",
    "personal_field_public",
    "sensitive_scope",
    "hook_without_example",
    "configuration_without_example",
    "examples_changed",
    "installation_refused",
    "record_not_sampled",
    "record_lost",
    "record_refused",
    "example_failed",
    "examples_unrunnable",
    "component_unproven",
    "component_without_program",
    "service_not_observed",
    "decision_missing",
    "decision_refused",
    "payment_through_ledger",
    "interface_of_service",
    "view_language",
    "view_empty",
    "view_error",
    "view_cut_off",
    "view_overlap",
    "view_keyboard",
    "view_accessibility",
    "view_untranslated",
    "model_finding",
    "model_refused",
    "app_needed",
    "step_irreversible",
    "flow_without_effect",
    "money_unconditional",
    "model_without_promise",
    "task_unbound",
    "price_unpublishable",
];

/// One thing a reviewer found. `rule` names a sentence of the interface vocabulary, `detail` is measured text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub rule: String,
    /// What it is about: an action, a permission, an example or a place in the definition.
    pub subject: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    /// The build may not go live with it.
    pub blocking: bool,
}
impl Finding {
    pub fn blocking(rule: &str, subject: impl Into<String>, detail: impl Into<String>) -> Self {
        debug_assert!(RULES.contains(&rule), "no sentence for the rule {rule}");
        Finding {
            rule: rule.into(),
            subject: subject.into(),
            detail: detail.into(),
            blocking: true,
        }
    }
    pub fn note(rule: &str, subject: impl Into<String>, detail: impl Into<String>) -> Self {
        Finding {
            blocking: false,
            ..Finding::blocking(rule, subject, detail)
        }
    }
}

/// Who or what decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Judge {
    /// Fixed rules of this release over the definition and over measured facts.
    Rules,
    /// A measurement in Chromium, evaluated by fixed rules.
    Browser,
    /// The fixed rules passed and a model read the artifact as well.
    Model,
}
impl Judge {
    pub fn name(self) -> &'static str {
        match self {
            Judge::Rules => "rules",
            Judge::Browser => "browser",
            Judge::Model => "model",
        }
    }
}

/// The conclusion of one run. It knows nothing about the other reviews.
#[derive(Clone, Debug)]
pub struct Conclusion {
    pub judge: Judge,
    pub reviewer: String,
    pub findings: Vec<Finding>,
    pub evidence: Value,
    /// The build has nothing this role is responsible for; `evidence` says what was looked for.
    pub applicable: bool,
}
impl Conclusion {
    pub fn rules(role: Role, findings: Vec<Finding>, evidence: Value) -> Self {
        Conclusion {
            judge: Judge::Rules,
            reviewer: format!("rules:{}", role.instruction().id),
            findings,
            evidence,
            applicable: true,
        }
    }
    pub fn not_applicable(role: Role, evidence: Value) -> Self {
        Conclusion {
            applicable: false,
            ..Conclusion::rules(role, vec![], evidence)
        }
    }
    pub fn outcome(&self) -> &'static str {
        if self.findings.iter().any(|f| f.blocking) {
            "failed"
        } else if self.applicable {
            "passed"
        } else {
            "not_applicable"
        }
    }
}

/// How the author of a build is named next to its reviewers.
pub fn author(origin: Option<&str>, provider: &str, model: Option<&str>) -> String {
    match (origin, model) {
        (Some(who @ ("person" | "shared")), _) => who.into(),
        (_, Some(model)) => format!("model:{provider}/{model}"),
        _ => format!("agent:{provider}"),
    }
}

/// Where one role of a digest stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Passed,
    NotApplicable,
    Failed,
    /// The runner still measures.
    Running,
    /// Nobody reviewed this digest, or by an earlier instruction.
    Missing,
}
impl State {
    pub fn releases(self) -> bool {
        matches!(self, State::Passed | State::NotApplicable)
    }
}

/// The state a stored review gives its role; another instruction than today's proves nothing.
pub fn state(role: Role, stored: Option<(&str, &str)>, running: bool) -> State {
    standing(&role.instruction(), stored, running)
}

/// The state of a review by the instruction it had to follow.
pub fn standing(current: &Instruction, stored: Option<(&str, &str)>, running: bool) -> State {
    match stored {
        _ if running => State::Running,
        Some((outcome, instruction)) if instruction == current.sha256() => match outcome {
            "passed" => State::Passed,
            "not_applicable" => State::NotApplicable,
            _ => State::Failed,
        },
        _ => State::Missing,
    }
}

/// Refuses a release while a role is missing or failed, and names all of them.
pub fn release(states: &[(Role, State)]) -> Result<()> {
    let open: Vec<_> = Role::ALL
        .into_iter()
        .filter_map(|role| {
            let state = states
                .iter()
                .find(|(known, _)| *known == role)
                .map_or(State::Missing, |(_, state)| *state);
            (!state.releases()).then(|| {
                format!(
                    "{} ({})",
                    role.name(),
                    json!(state).as_str().unwrap_or("missing")
                )
            })
        })
        .collect();
    if open.is_empty() {
        return Ok(());
    }
    Err(Error::conflict_at(
        "/reviews",
        format!(
            "This app version needs five passed reviews before it goes live; open: {}",
            open.join(", ")
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::{Conclusion, Finding, Role, State, author, release, state};
    use serde_json::json;

    #[test]
    fn only_five_current_reviews_release_a_digest() {
        let all = |change: Option<(Role, State)>| -> Vec<(Role, State)> {
            Role::ALL
                .into_iter()
                .map(|role| match change {
                    Some((other, state)) if other == role => (role, state),
                    _ if role == Role::Interface => (role, State::NotApplicable),
                    _ => (role, State::Passed),
                })
                .collect()
        };
        assert!(release(&all(None)).is_ok());
        for role in Role::ALL {
            for open in [State::Failed, State::Missing, State::Running] {
                let refused = release(&all(Some((role, open)))).unwrap_err();
                assert_eq!(refused.0.as_u16(), 409);
                let problem = refused.problem();
                assert_eq!(
                    (&problem["kind"], &problem["pointer"]),
                    (&json!("conflict"), &json!("/reviews"))
                );
                assert!(refused.1.contains(role.name()), "{}", refused.1);
            }
            let without: Vec<_> = all(None).into_iter().filter(|(r, _)| *r != role).collect();
            assert!(release(&without).is_err());
        }
    }

    #[test]
    fn a_review_by_an_earlier_instruction_counts_as_missing() {
        let current = Role::Security.instruction().sha256();
        assert_eq!(
            state(Role::Security, Some(("passed", &current)), false),
            State::Passed
        );
        assert_eq!(
            state(Role::Security, Some(("failed", &current)), false),
            State::Failed
        );
        assert_eq!(
            state(Role::Security, Some(("passed", "old")), false),
            State::Missing
        );
        assert_eq!(
            state(Role::Economics, Some(("passed", &current)), false),
            State::Missing
        );
        assert_eq!(
            state(Role::Security, Some(("passed", &current)), true),
            State::Running
        );
        assert_eq!(state(Role::Security, None, false), State::Missing);
    }

    #[test]
    fn a_blocking_finding_fails_and_a_note_does_not() {
        let conclude = |findings| Conclusion::rules(Role::Security, findings, json!({})).outcome();
        assert_eq!(conclude(vec![]), "passed");
        assert_eq!(
            conclude(vec![Finding::note("sensitive_scope", "customers.pii", "")]),
            "passed"
        );
        assert_eq!(
            conclude(vec![Finding::blocking("secret_in_package", "/name", "")]),
            "failed"
        );
        assert_eq!(
            Conclusion::not_applicable(Role::Economics, json!({})).outcome(),
            "not_applicable"
        );
    }

    #[test]
    fn authors_are_named_by_what_wrote_the_build() {
        assert_eq!(author(Some("person"), "external-agent", None), "person");
        assert_eq!(author(Some("model"), "ollama", Some("a")), "model:ollama/a");
        assert_eq!(
            author(Some("agent"), "external-agent", None),
            "agent:external-agent"
        );
        assert_eq!(author(None, "external-agent", None), "agent:external-agent");
    }
}
