//! Compile delegated outcomes to the existing native programs. Authority is a
//! subset of the owner's scope. Reservations cover children and local work.
use super::{Plan, Result, Value, bad, json};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_kernel::verified_kernel;

pub(crate) const SYSTEM: &str =
    include_str!("../../../crates/cognition/prompts/mission-choice.v1.txt");

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Mission {
    format: u8,
    pub scope: String,
    pub objective: String,
    pub expires_at: i64,
    pub agents: Vec<Agent>,
    pub tasks: Vec<Task>,
    pub success: Vec<Vec<String>>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Agent {
    pub id: String,
    parent: Option<String>,
    operations: Vec<String>,
    resources: Vec<String>,
    pub max_calls: u64,
    pub max_decisions: u64,
    pub inference: Option<Model>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Model {
    pub provider: String,
    pub model: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Task {
    pub id: String,
    pub agent: String,
    pub instruction: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub try_remaining: bool,
    #[serde(default)]
    pub when: BTreeMap<String, bool>,
    pub options: Vec<Alternative>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Alternative {
    pub id: String,
    pub label: String,
    pub action: Action,
}
#[derive(Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum Action {
    Basket {
        items: Vec<Line>,
        currency: String,
        scale: u8,
        limit_minor: u64,
    },
    Probe {
        name: String,
        resource: Option<String>,
        field: String,
        equals: Value,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Line {
    pub id: String,
    pub quantity: u64,
}

fn name(s: &str) -> bool {
    (1..=48).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
fn text(s: &str, n: usize) -> bool {
    !s.trim().is_empty() && s.len() <= n
}
fn unique(items: &[String], limit: usize) -> bool {
    items.len() <= limit
        && items.iter().all(|v| text(v, 128))
        && items.iter().collect::<BTreeSet<_>>().len() == items.len()
}
#[derive(Default)]
struct Reserved {
    calls: u64,
    decisions: u64,
}
impl Reserved {
    fn take(&mut self, agent: &Agent, contained: bool, calls: u64, decisions: u64) -> Result<()> {
        if !verified_kernel::delegation_admissible(contained, agent.max_calls, self.calls, calls)
            || !verified_kernel::delegation_admissible(
                contained,
                agent.max_decisions,
                self.decisions,
                decisions,
            )
        {
            return Err(bad(
                "Delegation widens access or exceeds the parent's unreserved budget",
            ));
        }
        self.calls += calls;
        self.decisions += decisions;
        Ok(())
    }
}
impl Agent {
    fn valid(&self) -> bool {
        name(&self.id)
            && !self.operations.is_empty()
            && unique(&self.operations, 24)
            && unique(&self.resources, 80)
            && (1..=60).contains(&self.max_calls)
            && self.max_decisions <= 8
            && self.inference.as_ref().is_none_or(|m| {
                matches!(m.provider.as_str(), "openai" | "anthropic" | "ollama")
                    && text(&m.model, 128)
                    && m.model.trim() == m.model
            })
    }
    fn contains(&self, child: &Agent) -> bool {
        child
            .operations
            .iter()
            .all(|op| self.operations.contains(op))
            && child.resources.iter().all(|id| self.resources.contains(id))
    }
}
impl Task {
    pub fn decision(&self, agent: &Agent) -> bool {
        self.options.len() > 1 && agent.inference.is_some()
    }
    pub fn prompt(&self, mission: &Mission) -> Value {
        json!({"objective":mission.objective, "agent":self.agent,"task":self.id,"instruction":self.instruction,
            "signals":self.when,"options":self.options.iter().map(|o|json!({"id":o.id,"label":o.label})).collect::<Vec<_>>()})
    }
    pub fn schema(&self) -> Value {
        json!({"type":"object","properties":{"choice":{"type":"string","enum":self.options.iter().map(|o|&o.id).collect::<Vec<_>>()}},
            "required":["choice"],"additionalProperties":false})
    }
}

impl Mission {
    pub fn deadline(&self, now: i64) -> Result<()> {
        if self.expires_at <= now || self.expires_at > now.saturating_add(604800) {
            return Err(bad("Mission expiry must be in the next seven days"));
        }
        Ok(())
    }
    pub fn agent(&self, id: &str) -> Result<&Agent> {
        self.agents
            .iter()
            .find(|a| a.id == id)
            .ok_or(bad("Unknown mission delegate"))
    }
    fn reserve(&self) -> Result<BTreeMap<&str, Reserved>> {
        let mut budgets: BTreeMap<&str, Reserved> = BTreeMap::new();
        for (i, a) in self.agents.iter().enumerate() {
            if !a.valid() || (i == 0) != a.parent.is_none() || budgets.contains_key(a.id.as_str()) {
                return Err(bad(
                    "Expected a single ordered delegation tree with unique agent IDs",
                ));
            }
            if let Some(parent) = a.parent.as_deref() {
                let owner = self.agent(parent)?;
                budgets
                    .get_mut(parent)
                    .ok_or(bad("Parent must precede its delegates"))?
                    .take(owner, owner.contains(a), a.max_calls, a.max_decisions)?;
            }
            budgets.insert(a.id.as_str(), Reserved::default());
        }
        Ok(budgets)
    }
    pub fn compile(
        &self,
        scope: &str,
        mut build: impl FnMut(Value) -> Result<Plan>,
    ) -> Result<Vec<Plan>> {
        if self.format != 5
            || self.scope != scope
            || !text(&self.objective, 1200)
            || !(1..=12).contains(&self.agents.len())
            || !(1..=20).contains(&self.tasks.len())
            || !(1..=20).contains(&self.success.len())
        {
            return Err(bad(
                "Invalid mission version, target, objective or team size",
            ));
        }
        let mut budgets = self.reserve()?;
        let mut seen = BTreeSet::new();
        let mut plans = Vec::new();
        for task in &self.tasks {
            let agent = self.agent(&task.agent)?;
            if !name(&task.id)
                || !text(&task.instruction, 800)
                || !(1..=8).contains(&task.options.len())
                || task.when.keys().any(|key| !seen.contains(key))
                || !seen.insert(task.id.clone())
            {
                return Err(bad(
                    "Steps require distinct IDs, choices and earlier outcomes",
                ));
            }
            let mut ids = BTreeSet::new();
            let mut total = 0;
            let mut longest = 0;
            for option in &task.options {
                if !name(&option.id)
                    || !text(&option.label, 400)
                    || !ids.insert(&option.id)
                    || plans.len() >= 40
                {
                    return Err(bad("Invalid or duplicate alternative, or too many plans"));
                }
                let plan = build(option.action.program(scope, agent)?)?;
                if !plan.durable_eligible() || !option.action.observable(&plan) {
                    return Err(bad("Unadmitted program or unobservable result"));
                }
                let len = plan.contracts().len() as u64;
                total += len;
                longest = longest.max(len);
                plans.push(plan);
            }
            let decision = task.decision(agent);
            if task.try_remaining && !decision {
                return Err(bad("Ranked fallback needs a reviewed decision"));
            }
            budgets
                .get_mut(agent.id.as_str())
                .ok_or(bad("Missing reservation"))?
                .take(
                    agent,
                    true,
                    if decision && !task.try_remaining {
                        longest
                    } else {
                        total
                    },
                    u64::from(decision),
                )?;
        }
        if self.success.iter().any(|group| {
            group.is_empty() || !unique(group, 20) || group.iter().any(|key| !seen.contains(key))
        }) {
            return Err(bad("Each required outcome must reference known tasks"));
        }
        Ok(plans)
    }
    pub fn summary(&self) -> Value {
        json!({"objective":self.objective,"expiresAt":self.expires_at,"agents":self.agents,"tasks":self.tasks,"success":self.success,
            "maxCalls":self.agents[0].max_calls,"maxDecisions":self.agents[0].max_decisions,
            "prompt":veyndo_commerce_ir::digest(&json!(SYSTEM))})
    }
}
impl Action {
    fn program(&self, scope: &str, agent: &Agent) -> Result<Value> {
        let allowed = |op: &str| agent.operations.iter().any(|name| name == op);
        match self {
            Self::Basket {
                items,
                currency,
                scale,
                limit_minor,
            } => {
                let mut ids = BTreeSet::new();
                if !(1..=20).contains(&items.len())
                    || currency.len() != 3
                    || !currency.bytes().all(|b| b.is_ascii_uppercase())
                    || *scale > 6
                    || *limit_minor > 9_007_199_254_740_991
                    || items.iter().any(|i| {
                        !agent.resources.contains(&i.id)
                            || !(1..=1_000_000).contains(&i.quantity)
                            || !ids.insert(&i.id)
                    })
                    || !["cart.create", "cart.replace", "cart.quote"]
                        .iter()
                        .all(|op| allowed(op))
                {
                    return Err(bad(
                        "Basket exceeds delegated object scope, operation scope or amount bounds",
                    ));
                }
                Ok(veyndo_commerce_ir::trials::basket(scope, json!(items)))
            }
            Self::Probe {
                name,
                resource,
                field: _,
                equals: _,
            } => {
                if !allowed(name)
                    || resource
                        .as_ref()
                        .is_some_and(|id| !agent.resources.contains(id))
                {
                    return Err(bad("Probe outside delegated scope"));
                }
                let args = resource
                    .as_ref()
                    .map_or_else(|| json!({}), |id| json!({"id":id}));
                Ok(
                    json!({"scope":scope,"version":1,"maxCalls":1,"steps":[{"name":name,"arguments":args}]}),
                )
            }
        }
    }
    fn observable(&self, plan: &Plan) -> bool {
        match self {
            Self::Probe { field, equals, .. } => plan.observable(field, equals),
            Self::Basket { .. } => true,
        }
    }
    pub fn evaluate(&self, result: &Value) -> Result<(bool, Value)> {
        match self {
            Self::Probe {
                field,
                equals,
                resource,
                ..
            } => {
                if resource
                    .as_ref()
                    .is_some_and(|id| result.get("id").and_then(Value::as_str) != Some(id.as_str()))
                {
                    return Err(bad("Probe result belongs to a different resource"));
                }
                let actual = result.get(field).ok_or(bad("Missing probe result"))?;
                Ok((actual == equals, json!({"field":field})))
            }
            Self::Basket {
                items,
                currency,
                scale,
                limit_minor,
            } => {
                let price = result.get("price").ok_or(bad("Missing quote"))?;
                let total = price
                    .get("totalMinor")
                    .and_then(Value::as_str)
                    .and_then(|v| v.parse::<u64>().ok().filter(|n| n.to_string() == v))
                    .ok_or(bad("Invalid exact quote amount"))?;
                let lines = result
                    .get("lineItems")
                    .and_then(Value::as_array)
                    .ok_or(bad("Missing quote lines"))?;
                let same = items.len() == lines.len()
                    && items.iter().all(|item| {
                        lines.iter().any(|line| {
                            line.get("id").and_then(Value::as_str) == Some(&item.id)
                                && line.get("quantity").and_then(Value::as_u64)
                                    == Some(item.quantity)
                        })
                    });
                let unit = price.get("currency").and_then(Value::as_str) == Some(currency)
                    && price.get("currencyScale").and_then(Value::as_u64)
                        == Some(u64::from(*scale));
                Ok((
                    same && unit && total <= *limit_minor,
                    json!({"totalMinor":total.to_string(),"currency":price.get("currency"),
                    "scale":price.get("currencyScale"),"lineMatches":same,"currencyMatches":unit,"limitMinor":limit_minor}),
                ))
            }
        }
    }
}
