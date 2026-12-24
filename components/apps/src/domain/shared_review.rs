//! The five reviews of a flow or a business model before a shop offers it to others: fixed rules per area over the
//! stored definition. The reviews of an app are those of its build. A business model is compiled by the host, which
//! hands its facts in.
use crate::domain::release_review::{Conclusion, Finding, Instruction, Judge, Role};
use crate::domain::review_rules::texts;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::document::view;
use veyndo_core::operation_facts::Reversibility;
use veyndo_core::value_traces;
use veyndo_marketing::domain::flow_actions::{self, ActionConfig};
use veyndo_marketing::domain::pipeline::{Node, Pipeline};
use veyndo_marketing::domain::rules::Condition;
use veyndo_marketing::types::flow::Flow;

/// Languages Studio shows a text in.
const LANGUAGES: [&str; 4] = ["en", "de", "es", "fr"];
/// Paths of one flow that are followed and kept as evidence.
const PATHS: usize = 200;
/// Rights that reach people, orders or payments.
const SENSITIVE: [&str; 4] = [
    "customers.pii",
    "payments.",
    "orders.write",
    "customers.write",
];

/// The text all five areas work by.
pub const INSTRUCTION: Instruction = Instruction {
    id: "shared-review@1",
    text: include_str!("shared-review.v1.txt"),
};

fn conclusion(role: Role, findings: Vec<Finding>, evidence: Value) -> Conclusion {
    Conclusion {
        judge: Judge::Rules,
        reviewer: format!("rules:{}:{}", INSTRUCTION.id, role.name()),
        findings,
        evidence,
        applicable: true,
    }
}

/// One way through a flow.
#[derive(Default, Clone)]
struct Route {
    conditions: usize,
    actions: Vec<String>,
}

fn guarded(condition: &Condition) -> bool {
    json!(condition).get("type").and_then(Value::as_str) != Some("alwaysValid")
}

/// Every way through the steps with both answers of each condition. The graph has no cycle.
fn routes(pipeline: &Pipeline, start: Route) -> Vec<Route> {
    let nodes: BTreeMap<_, _> = pipeline
        .nodes
        .iter()
        .map(|node| (node.id(), node))
        .collect();
    let mut open = vec![(Some(pipeline.entry.as_str()), start)];
    let mut done = vec![];
    while let Some((at, mut route)) = open.pop() {
        let Some(node) = at.and_then(|id| nodes.get(id)) else {
            done.push(route);
            if done.len() == PATHS {
                break;
            }
            continue;
        };
        match node {
            Node::Condition {
                condition,
                on_true,
                on_false,
                ..
            } => {
                let mut passed = route.clone();
                passed.conditions += usize::from(guarded(condition));
                open.push((on_true.as_deref(), passed));
                open.push((on_false.as_deref(), route));
            }
            Node::Action { action, next, .. } => {
                route.actions.push(action.clone());
                open.push((next.as_deref(), route));
            }
            Node::Delay { next, .. } => open.push((next.as_deref(), route)),
            Node::Stop { .. } => done.push(route),
        }
    }
    done
}

/// Actions that only end the flow.
fn does_nothing(action: &str) -> bool {
    action == "action.stop.flow"
}

/// The app actions of a flow, as `app.action`.
fn apps(document: &Value) -> BTreeSet<String> {
    let steps = document
        .pointer("/pipeline/nodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|node| node.get("action").and_then(Value::as_str) == Some("app_action"))
        .filter_map(|node| node.get("config"));
    steps
        .chain(document.get("appAction"))
        .map(view::<ActionConfig>)
        .filter_map(|called| {
            let (app, action) = (called.app.as_str()?, called.action.as_str()?);
            Some(format!("{app}.{action}"))
        })
        .collect()
}

fn secrets(document: &Value) -> (Vec<Finding>, usize) {
    let mut all = vec![];
    texts(document, "", &mut all);
    let findings = all
        .iter()
        .flat_map(|(pointer, text)| {
            value_traces::secrets(text)
                .map(|kind| Finding::blocking("secret_in_package", pointer.clone(), kind))
        })
        .collect();
    (findings, all.len())
}

fn sensitive<'a>(rights: impl Iterator<Item = &'a str>) -> impl Iterator<Item = Finding> {
    rights
        .filter(|right| SENSITIVE.iter().any(|scope| right.starts_with(scope)))
        .map(|right| Finding::note("sensitive_scope", right, ""))
}

/// Interface languages the texts of a flow do not have.
fn untranslated(flow: &Flow) -> Vec<&'static str> {
    LANGUAGES
        .into_iter()
        .filter(|language| {
            !flow.name.keys().any(|locale| {
                locale.split('-').next() == Some(language) && !flow.name[locale].trim().is_empty()
            })
        })
        .collect()
}

/// Reviews a stored flow. An unreadable or invalid one fails every area that needs to read it.
pub fn flow(id: &str, document: &Value) -> Vec<(Role, Conclusion)> {
    let read = serde_json::from_value::<Flow>(document.clone())
        .map_err(|error| error.to_string())
        .and_then(|flow| flow.validate().map(|()| flow).map_err(|error| error.1));
    let flow = match read {
        Ok(flow) => flow,
        Err(reason) => {
            return Role::ALL
                .into_iter()
                .map(|role| {
                    let finding = Finding::blocking("contract_invalid", id, reason.clone());
                    (role, conclusion(role, vec![finding], json!({})))
                })
                .collect();
        }
    };
    let start = Route {
        conditions: usize::from(guarded(&flow.condition)),
        actions: vec![],
    };
    let routes = match &flow.pipeline {
        Some(pipeline) if flow.action == "pipeline" => routes(pipeline, start),
        _ => vec![Route {
            actions: vec![flow.action.clone()],
            ..start
        }],
    };
    let actions: BTreeSet<&str> = routes
        .iter()
        .flat_map(|route| route.actions.iter().map(String::as_str))
        .collect();
    let rights: BTreeSet<&str> = actions
        .iter()
        .flat_map(|action| flow_actions::permissions(action).iter().copied())
        .collect();
    let apps = apps(document);
    let architecture = conclusion(
        Role::Architecture,
        apps.iter()
            .map(|app| Finding::note("app_needed", app.clone(), ""))
            .collect(),
        json!({"event": flow.event, "actions": actions, "permissions": rights, "apps": apps}),
    );
    let (mut security, searched) = secrets(document);
    security.extend(sensitive(rights.iter().copied()));
    let lasting: Vec<_> = actions
        .iter()
        .filter(|action| {
            flow_actions::facts(action)
                .is_some_and(|facts| facts.reversibility == Reversibility::Irreversible)
        })
        .copied()
        .collect();
    security.extend(
        lasting
            .iter()
            .map(|action| Finding::note("step_irreversible", *action, "")),
    );
    let security = conclusion(
        Role::Security,
        security,
        json!({"textsSearched": searched, "credentialPatterns": value_traces::secret_shapes(), "irreversible": lasting}),
    );
    let effective = |route: &Route| route.actions.iter().any(|action| !does_nothing(action));
    let mut behaviour = vec![];
    if !routes.iter().any(effective) {
        behaviour.push(Finding::blocking("flow_without_effect", id, ""));
    }
    let behaviour = conclusion(
        Role::Behaviour,
        behaviour,
        json!({"paths": routes.iter().map(|route| json!({"conditions": route.conditions, "actions": route.actions})).collect::<Vec<_>>()}),
    );
    let mut money = vec![];
    let mut unguarded = BTreeSet::new();
    for route in &routes {
        for action in &route.actions {
            let Some(facts) = flow_actions::facts(action).filter(|facts| facts.data.money) else {
                continue;
            };
            money.push(action.as_str());
            // Without a condition every single event would change orders, stock and payments.
            if facts.data.stock && route.conditions == 0 {
                unguarded.insert(action);
            }
        }
    }
    money.sort_unstable();
    money.dedup();
    let economics = Conclusion {
        applicable: !money.is_empty(),
        ..conclusion(
            Role::Economics,
            unguarded
                .iter()
                .map(|action| Finding::blocking("money_unconditional", (*action).clone(), ""))
                .collect(),
            json!({"moneyActions": money}),
        )
    };
    vec![
        (Role::Architecture, architecture),
        (Role::Security, security),
        (Role::Behaviour, behaviour),
        (Role::Interface, interface(id, &untranslated(&flow))),
        (Role::Economics, economics),
    ]
}

/// Neither a flow nor a model brings a screen; what is measured are the languages of its texts.
fn interface(id: &str, missing: &[&str]) -> Conclusion {
    let findings = (!missing.is_empty())
        .then(|| Finding::note("view_untranslated", id, missing.join(", ")))
        .into_iter()
        .collect();
    Conclusion {
        applicable: false,
        ..conclusion(
            Role::Interface,
            findings,
            json!({"lookedFor": {"nativeViews": 0, "missingLanguages": missing}}),
        )
    }
}

/// What the host found when it compiled a business model.
#[derive(Default)]
pub struct Compiled {
    /// Why it does not compile or resolve in this shop.
    pub refused: Option<String>,
    /// Why one of its prices cannot be agreed on.
    pub price: Option<String>,
    /// The promises one agreement makes.
    pub obligations: Vec<String>,
    pub capabilities: Vec<String>,
    pub apps: Vec<String>,
    /// Tasks of its surfaces without an operation.
    pub unbound: Vec<String>,
    /// Whether any part of it states a price.
    pub priced: bool,
}

/// Reviews a published business model from the facts of its compilation.
pub fn model(id: &str, document: &Value, found: &Compiled) -> Vec<(Role, Conclusion)> {
    let mut architecture: Vec<_> = found
        .refused
        .iter()
        .map(|reason| Finding::blocking("contract_invalid", id, reason.clone()))
        .collect();
    architecture.extend(
        found
            .apps
            .iter()
            .map(|app| Finding::note("app_needed", app.clone(), "")),
    );
    let (security, searched) = secrets(document);
    let mut behaviour = vec![];
    if found.obligations.is_empty() {
        behaviour.push(Finding::blocking("model_without_promise", id, ""));
    }
    behaviour.extend(
        found
            .unbound
            .iter()
            .map(|task| Finding::note("task_unbound", task.clone(), "")),
    );
    let price = found
        .price
        .iter()
        .map(|reason| Finding::blocking("price_unpublishable", id, reason.clone()))
        .collect();
    vec![
        (
            Role::Architecture,
            conclusion(
                Role::Architecture,
                architecture,
                json!({"capabilities": found.capabilities, "apps": found.apps}),
            ),
        ),
        (
            Role::Security,
            conclusion(
                Role::Security,
                security,
                json!({"textsSearched": searched, "credentialPatterns": value_traces::secret_shapes()}),
            ),
        ),
        (
            Role::Behaviour,
            conclusion(
                Role::Behaviour,
                behaviour,
                json!({"obligations": found.obligations, "unboundTasks": found.unbound}),
            ),
        ),
        (Role::Interface, interface(id, &[])),
        (
            Role::Economics,
            Conclusion {
                applicable: found.priced || found.price.is_some(),
                ..conclusion(
                    Role::Economics,
                    price,
                    json!({"statesPrices": found.priced}),
                )
            },
        ),
    ]
}

#[cfg(test)]
mod tests {
    //! What each area finds in a flow and in the facts of a model.
    use super::{Compiled, flow, model};
    use crate::domain::release_review::Role;
    use serde_json::{Value, json};

    fn outcome(reviews: &[(Role, super::Conclusion)], role: Role) -> (&'static str, Vec<&str>) {
        let (_, found) = reviews.iter().find(|(r, _)| *r == role).unwrap();
        let rules = found.findings.iter().map(|f| f.rule.as_str()).collect();
        (found.outcome(), rules)
    }
    fn document(condition: Value, nodes: Value) -> Value {
        json!({"name":{"en":"Thanks","de":"Danke"},"active":true,"event":"order.placed","condition":condition,"action":"pipeline",
            "instruction":{},"locale":"de-DE","pipeline":{"entry":"first","nodes":nodes}})
    }
    fn step(action: &str, config: Value) -> Value {
        json!({"kind":"action","id":"first","action":action,"config":config,"next":null})
    }

    #[test]
    fn a_flow_is_followed_on_every_path_and_its_rights_are_named() {
        let tagged = document(
            json!({"type":"alwaysValid"}),
            json!([
                {"kind":"condition","id":"first","condition":{"type":"cartLineItemCount","operator":">=","count":3},"on_true":"tag","on_false":null},
                {"kind":"action","id":"tag","action":"action.add.order.tag","config":{"tags":["large"]},"next":null}]),
        );
        let reviews = flow("thanks", &tagged);
        assert_eq!(reviews.len(), 5);
        assert_eq!(outcome(&reviews, Role::Architecture), ("passed", vec![]));
        assert_eq!(
            outcome(&reviews, Role::Security),
            ("passed", vec!["sensitive_scope"])
        );
        assert_eq!(outcome(&reviews, Role::Behaviour), ("passed", vec![]));
        assert_eq!(reviews[2].1.evidence["paths"].as_array().unwrap().len(), 2);
        assert_eq!(
            outcome(&reviews, Role::Interface),
            ("not_applicable", vec!["view_untranslated"])
        );
        assert_eq!(
            outcome(&reviews, Role::Economics),
            ("not_applicable", vec![])
        );
    }

    #[test]
    fn a_credential_a_flow_that_does_nothing_and_an_unconditional_payment_step_stop_it() {
        let always = || json!({"type":"alwaysValid"});
        let secret = step(
            "note",
            json!({"instruction":{"de":"ghp_0123456789abcdefghij0123"}}),
        );
        let reviews = flow("a", &document(always(), json!([secret])));
        assert_eq!(outcome(&reviews, Role::Security).0, "failed");
        let nothing = step("action.stop.flow", json!({}));
        let reviews = flow("a", &document(always(), json!([nothing])));
        assert_eq!(
            outcome(&reviews, Role::Behaviour),
            ("failed", vec!["flow_without_effect"])
        );
        let state = || {
            step(
                "action.set.order.state",
                json!({"kind":"payment","state":"paid"}),
            )
        };
        let reviews = flow("a", &document(always(), json!([state()])));
        assert_eq!(
            outcome(&reviews, Role::Economics),
            ("failed", vec!["money_unconditional"])
        );
        let guard = json!({"type":"cartLineItemCount","operator":">=","count":3});
        let reviews = flow("a", &document(guard, json!([state()])));
        assert_eq!(outcome(&reviews, Role::Economics), ("passed", vec![]));
        let reviews = flow("a", &json!({"name":{}}));
        assert!(reviews.iter().all(|(_, found)| found.outcome() == "failed"));
    }

    #[test]
    fn a_model_needs_a_plan_a_promise_and_prices_that_can_be_agreed_on() {
        let good = Compiled {
            obligations: vec!["usage".into()],
            priced: true,
            ..Compiled::default()
        };
        let reviews = model("heat", &json!({}), &good);
        for role in [Role::Architecture, Role::Behaviour, Role::Economics] {
            assert_eq!(outcome(&reviews, role), ("passed", vec![]));
        }
        let bad = Compiled {
            refused: Some("no plan".into()),
            price: Some("no currency".into()),
            ..Compiled::default()
        };
        let reviews = model("heat", &json!({}), &bad);
        for (role, rule) in [
            (Role::Architecture, "contract_invalid"),
            (Role::Behaviour, "model_without_promise"),
            (Role::Economics, "price_unpublishable"),
        ] {
            assert_eq!(outcome(&reviews, role), ("failed", vec![rule]));
        }
    }
}
