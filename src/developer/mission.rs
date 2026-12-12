//! Compile proposed team structures against a merchant's immutable action menu.
//! The planner sees labels and costs. It cannot supply any executable arguments.
use super::business::{list, object, text};
use crate::{
    agent_runs::commerce::mission::{Action, Alternative, Mission},
    capabilities::runner,
    foundation::App,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_cognition::inference::Choice;
use veyndo_core::{Error, Result, bad};

const SYSTEM: &str = include_str!("../../crates/cognition/prompts/mission-plan.v1.txt");

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Mandate {
    #[serde(default)]
    try_remaining: bool,
    max_calls: u64,
    max_decisions: u64,
    expires_at: i64,
    options: Vec<Alternative>,
    outcomes: Vec<Vec<String>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    tasks: Vec<Step>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    id: String,
    instruction: String,
    options: Vec<String>,
    when: Vec<Signal>,
    decide: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Signal {
    task: String,
    passed: bool,
}

fn schema() -> Value {
    let signal = object(json!({"task":text(48),"passed":{"type":"boolean"}}));
    let task = object(
        json!({"id":text(48),"instruction":text(800),"when":list(signal,0,20),
        "options":list(text(48),1,8),"decide":{"type":"boolean"}}),
    );
    object(json!({"tasks":list(task,1,20)}))
}
#[derive(Default)]
struct Grant {
    operations: BTreeSet<String>,
    resources: BTreeSet<String>,
}
impl Grant {
    fn include(&mut self, option: &Alternative) -> u64 {
        match &option.action {
            Action::Basket { items, .. } => {
                self.resources
                    .extend(items.iter().map(|line| line.id.clone()));
                self.operations
                    .extend(["cart.create", "cart.replace", "cart.quote"].map(String::from));
                3
            }
            Action::Probe { name, resource, .. } => {
                self.operations.insert(name.clone());
                self.resources.extend(resource.iter().cloned());
                1
            }
        }
    }
}

impl Mandate {
    fn parse(value: &Value) -> Result<Self> {
        if value.to_string().len() > 24000 {
            return Err(bad("Mandate is too large"));
        }
        let m: Self =
            serde_json::from_value(value.clone()).map_err(|_| bad("Invalid action menu"))?;
        let ids = m
            .options
            .iter()
            .map(|o| o.id.as_str())
            .collect::<BTreeSet<_>>();
        let names = m
            .outcomes
            .iter()
            .flatten()
            .map(String::as_str)
            .collect::<Vec<_>>();
        if !(1..=20).contains(&m.options.len())
            || !(1..=60).contains(&m.max_calls)
            || m.max_decisions > 8
            || m.outcomes.iter().any(Vec::is_empty)
            || names.len() != m.options.len()
            || ids.len() != names.len()
            || ids != names.into_iter().collect()
        {
            return Err(bad(
                "Partition the signed-off options into nonempty independent outcomes",
            ));
        }
        Ok(m)
    }
    fn brief(&self, prompt: &str) -> Value {
        let labels = self
            .options
            .iter()
            .map(|o| {
                let cost = Grant::default().include(o);
                json!({"id":o.id,"label":o.label,"calls":cost})
            })
            .collect::<Vec<_>>();
        json!({"objective":prompt,"outcomes":self.outcomes,"options":labels,"maxCalls":self.max_calls,"maxDecisions":self.max_decisions,"tryRemaining":self.try_remaining})
    }
    fn assemble(
        &self,
        stage: &str,
        prompt: &str,
        choice: &Choice,
        proposal: Value,
    ) -> Result<Value> {
        veyndo_core::model_contract::validate_native(&schema(), &proposal)?;
        let proposal: Proposal =
            serde_json::from_value(proposal).map_err(|_| bad("Invalid team proposal"))?;
        let mut menu = self
            .options
            .iter()
            .map(|o| (&o.id, o))
            .collect::<BTreeMap<_, _>>();
        let mut root = Grant::default();
        let mut success = vec![Vec::<String>::new(); self.outcomes.len()];
        let mut agents = vec![];
        let mut tasks = vec![];
        for step in proposal.tasks {
            let mut selected = vec![];
            let mut scope = Grant::default();
            let mut group = None;
            let mut calls = 0;
            for id in &step.options {
                let option = menu
                    .remove(id)
                    .ok_or(bad("Option repeated or unavailable"))?;
                let index = self
                    .outcomes
                    .iter()
                    .position(|g| g.contains(id))
                    .ok_or(bad("No outcome"))?;
                if group.replace(index).is_some_and(|prior| prior != index) {
                    return Err(bad("Cannot merge different merchant outcomes"));
                }
                root.include(option);
                let cost = scope.include(option);
                calls = if step.decide && !self.try_remaining {
                    cost.max(calls)
                } else {
                    calls + cost
                };
                selected.push(option);
            }
            if step.decide && selected.len() < 2 {
                return Err(bad("A decision needs alternatives"));
            }
            let conditions = step
                .when
                .iter()
                .map(|w| (&w.task, w.passed))
                .collect::<BTreeMap<_, _>>();
            if conditions.len() != step.when.len() {
                return Err(bad("Duplicate predecessor"));
            }
            success[group.ok_or(bad("Empty task"))?].push(step.id.clone());
            agents.push(json!({"id":step.id,"parent":"owner","operations":scope.operations,"resources":scope.resources,
                "maxCalls":calls,"maxDecisions":u64::from(step.decide),"inference":step.decide.then_some(choice)}));
            tasks.push(json!({"id":step.id,"agent":step.id,"instruction":step.instruction,"when":conditions,"options":selected,"tryRemaining":self.try_remaining && step.decide}));
        }
        if !menu.is_empty() {
            return Err(bad("The generated team omitted a merchant option"));
        }
        agents.insert(
            0,
            json!({"id":"owner","operations":root.operations,"resources":root.resources,
            "maxCalls":self.max_calls,"maxDecisions":self.max_decisions}),
        );
        let source = json!({"format":5,"scope":stage,"objective":prompt,"expiresAt":self.expires_at,
            "agents":agents,"tasks":tasks,"success":success});
        let mission: Mission =
            serde_json::from_value(source.clone()).map_err(|_| bad("Invalid generated mission"))?;
        mission.deadline(chrono::Utc::now().timestamp())?;
        let plans = runner::check_mission(&mission, stage)?;
        Ok(
            json!({"missionSource":source,"environment":stage,"proposedPlans":plans,
            "queued":false,"admissionChecked":false,"promptEvidence":veyndo_cognition::prompts::evidence(SYSTEM)}),
        )
    }
}

pub(super) async fn draft(
    a: &App,
    t: &str,
    stage: &str,
    prompt: &str,
    choice: &Choice,
    menu: &Value,
) -> Result<Value> {
    let mandate = Mandate::parse(menu)?;
    let now = chrono::Utc::now().timestamp();
    if !(1..=604800).contains(&mandate.expires_at.saturating_sub(now))
        || prompt.len() > 1200
        || choice
            .model
            .as_ref()
            .is_none_or(|m| m.trim().is_empty() || m.len() > 128)
        || matches!(
            choice.provider,
            veyndo_cognition::inference::Provider::Platform
        )
    {
        return Err(bad(
            "Choose an explicit model and a deadline within seven days",
        ));
    }
    let _cluster = crate::performance::cluster_lease::Lease::acquire(a, t, "model", 2).await?;
    let out = a
        .models
        .inference
        .structured_with_images(
            Some(choice),
            SYSTEM,
            &mandate.brief(prompt).to_string(),
            &schema(),
            &[],
        )
        .await
        .map_err(Error::from)?;
    if json!(out.provider) != json!(choice.provider) || choice.model.as_ref() != Some(&out.model) {
        return Err(bad("Unexpected planner identity"));
    }
    let mut result = mandate.assemble(stage, prompt, choice, out.value)?;
    veyndo_core::document::merge(
        &mut result,
        json!({"planner":choice,"mandateDigest":veyndo_commerce_ir::digest(menu)}),
    )?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn planner_can_split_an_outcome_but_cannot_replace_the_merchants_tests() {
        let doc: Value = serde_json::from_str(
            &std::fs::read_to_string("sdks/cli/examples/missions/sourcing.json").unwrap(),
        )
        .unwrap();
        let mut menu = json!({"expiresAt":chrono::Utc::now().timestamp()+3600,"maxCalls":9,"maxDecisions":1,
            "options":[doc["tasks"][0]["options"][0],doc["tasks"][0]["options"][1],doc["tasks"][2]["options"][0]],
            "outcomes":[["mix","espresso"],["regular"]]});
        let mut proposal = json!({"tasks":[
            {"id":"opening","instruction":"Select an opening order","options":["mix","espresso"],"when":[],"decide":true},
            {"id":"replenish","instruction":"Check recurring cost","options":["regular"],"when":[],"decide":false}]});
        let model: Choice =
            serde_json::from_value(json!({"provider":"ollama","model":"test"})).unwrap();
        let submit = |m: &Value, p: &Value| {
            Mandate::parse(m)?.assemble("stage", "Deliver both", &model, p.clone())
        };
        let source = submit(&menu, &proposal).unwrap();
        assert_eq!(
            source["missionSource"]["success"],
            json!([["opening"], ["replenish"]])
        );
        assert_eq!(
            source["missionSource"]["tasks"][0]["options"][0],
            menu["options"][0]
        );
        assert_eq!(source["missionSource"]["agents"][1]["maxCalls"], 3);
        assert!(source["promptEvidence"]["registered"] == true);
        assert!(
            !Mandate::parse(&menu)
                .unwrap()
                .brief("test")
                .to_string()
                .contains("limitMinor")
        );
        for options in [
            json!(["mix", "regular"]),
            json!(["mix"]),
            json!(["mix", "other"]),
            json!(["espresso", "espresso"]),
        ] {
            let mut changed = proposal.clone();
            changed["tasks"][0]["options"] = options;
            assert!(submit(&menu, &changed).is_err());
        }
        menu["tryRemaining"] = json!(true);
        let ranked = submit(&menu, &proposal).unwrap();
        assert_eq!(ranked["missionSource"]["tasks"][0]["tryRemaining"], true);
        assert_eq!(ranked["missionSource"]["agents"][1]["maxCalls"], 6);
        menu["maxCalls"] = json!(8);
        assert!(submit(&menu, &proposal).is_err());
        menu["maxCalls"] = json!(9);
        proposal["tasks"][0]["decide"] = json!(false);
        assert!(submit(&menu, &proposal).is_ok());
        menu["maxCalls"] = json!(8);
        assert!(submit(&menu, &proposal).is_err());
        proposal["tasks"][0]["limitMinor"] = json!(10_000_000);
        menu["maxCalls"] = json!(9);
        assert!(submit(&menu, &proposal).is_err());
    }
}
