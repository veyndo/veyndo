//! Translate unordered obligations into native programs using the registry snapshot supplied by the host.
use super::{Binding, Contract, Program, Step, compile, wire};
use crate::{
    digest,
    synthesis::{self, Proof, Rule},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

type Bundle = BTreeMap<String, String>;

#[derive(Serialize, Clone, Ord, PartialOrd, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Need {
    Call(String),
    Resource(Bundle),
    Argument { operation: String, field: String },
    AllowWrite(String),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Intent {
    format: u8,
    scope: String,
    max_calls: usize,
    #[serde(default)]
    calls: BTreeSet<String>,
    #[serde(default)]
    expect: Vec<super::outcome::Expectation>,
    #[serde(default)]
    basis: Vec<super::basis::Basis>,
    #[serde(default)]
    resources: Vec<Bundle>,
    #[serde(default)]
    arguments: BTreeMap<String, serde_json::Map<String, Value>>,
    #[serde(default)]
    allow_writes: BTreeSet<String>,
    select: Option<String>,
    #[serde(default)]
    previous: BTreeMap<String, String>,
}

fn domain(ty: &str) -> &str {
    ty.split('.').next().unwrap()
}

impl Intent {
    fn goals(&self, scope: &str) -> Result<BTreeSet<Need>, String> {
        if self.format != 6
            || self.scope != scope
            || scope.trim().is_empty()
            || scope.len() > 128
            || !(1..=50).contains(&self.max_calls)
            || !(1..=16).contains(&(self.calls.len() + self.resources.len() + self.expect.len()))
            || self.calls.iter().any(|id| id.is_empty() || id.len() > 120)
        {
            return Err("Invalid goal format, scope, budget or target count".into());
        }
        super::basis::validate(&self.basis, scope)?;
        let mut goals: BTreeSet<_> = self.calls.iter().cloned().map(Need::Call).collect();
        let mut keys = BTreeSet::new();
        for e in &self.expect {
            if !e.bounded() || !keys.insert((&e.operation, &e.field)) {
                return Err("Invalid or conflicting expectations".into());
            }
            goals.insert(Need::Call(e.operation.clone()));
        }
        for bundle in &self.resources {
            if !(1..=16).contains(&bundle.len())
                || bundle.iter().any(|(ty, kind)| {
                    !ty.contains('.')
                        || ty.len() > 128
                        || !matches!(kind.as_str(), "integer" | "string")
                        || domain(ty) != domain(bundle.keys().next().unwrap())
                })
            {
                return Err("A resource must describe one typed family".into());
            }
            goals.insert(Need::Resource(bundle.clone()));
        }
        Ok(goals)
    }

    fn args(&self, id: &str) -> Value {
        Value::Object(self.arguments.get(id).cloned().unwrap_or_default())
    }

    fn rule(&self, c: &Contract) -> Rule<Need> {
        let args = self.args(&c.name);
        let mut needs: BTreeSet<_> = c.facts.requires.iter().cloned().map(Need::Call).collect();
        for e in self.expect.iter().filter(|e| e.operation == c.name) {
            needs.extend(e.after.iter().cloned().map(Need::Call));
        }
        if (!c.read_only || c.facts.writes) && !self.allow_writes.contains(&c.name) {
            needs.insert(Need::AllowWrite(c.name.clone()));
        }
        let mut families = BTreeSet::new();
        for key in c
            .input_schema
            .get("required")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if args.get(key).is_some() {
                continue;
            }
            if let Some(ty) = c.ports.inputs.get(&format!("/{key}")) {
                families.insert(domain(ty));
            } else {
                needs.insert(Need::Argument {
                    operation: c.name.clone(),
                    field: key.into(),
                });
            }
        }
        for ty in c
            .ports
            .inputs
            .values()
            .filter(|ty| ty.ends_with(".credential"))
        {
            families.insert(domain(ty));
        }
        for family in families {
            let mut bundle = Bundle::new();
            for (path, ty) in &c.ports.inputs {
                if domain(ty) == family {
                    let kind = wire(&c.input_schema, path, false).unwrap_or("unsupported");
                    bundle.insert(ty.clone(), kind.into());
                }
            }
            needs.insert(Need::Resource(bundle));
        }
        let sources = self
            .basis
            .iter()
            .filter(|b| b.operation == c.name)
            .collect::<Vec<_>>();
        let revision = if sources.is_empty() {
            digest(&json!([c, args]))
        } else {
            digest(&json!([c, args, sources]))
        };
        Rule {
            revision,
            needs,
            yields: BTreeSet::from([Need::Call(c.name.clone())]),
        }
    }
}

/// Require a unique, mandatory field. Optional projections and string coincidences do not count.
fn source<'a>(c: &'a Contract, ty: &str, kind: &str) -> Option<&'a String> {
    let schema = c.output_schema.as_ref()?;
    let mut paths = c.ports.outputs.iter().filter(|(p, t)| {
        *t == ty && matches!(kind, "string" | "integer") && wire(schema, p, true) == Some(kind)
    });
    let (path, _) = paths.next()?;
    paths.next().is_none().then_some(path)
}

struct Snapshot {
    contracts: BTreeMap<String, Contract>,
    rules: BTreeMap<String, Rule<Need>>,
}

impl Snapshot {
    fn build(
        intent: &Intent,
        goals: &BTreeSet<Need>,
        registry: impl IntoIterator<Item = Value>,
    ) -> Result<Self, String> {
        let mut contracts = BTreeMap::new();
        let mut rules = BTreeMap::new();
        let mut requests = goals.clone();
        for doc in registry {
            let c: Contract = serde_json::from_value(doc).map_err(|_| "Invalid registry entry")?;
            let rule = intent.rule(&c);
            requests.extend(rule.needs.iter().cloned());
            rules.insert(c.name.clone(), rule);
            if contracts.insert(c.name.clone(), c).is_some() {
                return Err("Ambiguous registry identity".into());
            }
        }
        if intent
            .arguments
            .keys()
            .chain(&intent.allow_writes)
            .any(|k| !contracts.contains_key(k))
        {
            return Err("Arguments or write constraints reference an unavailable operation".into());
        }
        for (id, rule) in &mut rules {
            for need in &requests {
                if let Need::Resource(bundle) = need
                    && bundle
                        .iter()
                        .all(|(ty, kind)| source(&contracts[id], ty, kind).is_some())
                {
                    rule.yields.insert(need.clone());
                }
            }
        }
        Ok(Self { contracts, rules })
    }

    fn lower(
        &self,
        intent: &Intent,
        proof: &Proof<Need>,
        durable_only: bool,
    ) -> Result<Candidate, String> {
        let mut indices = BTreeMap::new();
        let mut steps = vec![];
        for node in &proof.nodes {
            let c = &self.contracts[&node.id];
            let mut bindings = vec![];
            for edge in &node.inputs {
                if let Need::Resource(bundle) = &edge.need {
                    for (path, ty) in &c.ports.inputs {
                        if let Some(kind) = bundle.get(ty) {
                            bindings.push(Binding {
                                from: indices[&edge.from],
                                source: source(&self.contracts[&edge.from], ty, kind)
                                    .ok_or("Missing source")?
                                    .clone(),
                                target: path.clone(),
                            });
                        }
                    }
                }
            }
            indices.insert(node.id.clone(), steps.len());
            steps.push(Step {
                name: node.id.clone(),
                arguments: intent.args(&node.id),
                bindings,
            });
        }
        let program = json!(Program {
            version: 1,
            scope: intent.scope.clone(),
            max_calls: intent.max_calls,
            steps,
            expect: intent.expect.clone(),
            basis: intent.basis.clone()
        });
        let plan = compile(program.clone(), &intent.scope, |name| {
            self.contracts.get(name).map(|c| json!(c))
        })?;
        if !plan
            .report
            .get("unresolved")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
        {
            return Err("Unresolved dependencies".into());
        }
        if durable_only && !plan.durable_eligible() {
            return Err("Outside durable sandbox contract".into());
        }
        Ok(Candidate {
            program,
            sandbox_eligible: plan.sandbox_eligible(),
            durable_eligible: plan.durable_eligible(),
            report: plan.report,
            stamps: proof.stamps(),
            changed: proof.changed(&intent.previous),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    program: Value,
    report: Value,
    sandbox_eligible: bool,
    durable_eligible: bool,
    stamps: BTreeMap<String, String>,
    changed: BTreeSet<String>,
}

#[derive(Serialize)]
struct Choice {
    proof: Proof<Need>,
    #[serde(flatten)]
    plan: Candidate,
}

#[derive(Serialize)]
pub struct Resolution {
    format: u8,
    scope: String,
    choices: Vec<Choice>,
    selected: Option<usize>,
    lock: Option<String>,
    diagnostics: synthesis::Diagnostics<Need>,
    executed: bool,
}

impl Resolution {
    pub fn selection(&self) -> Option<(Value, String)> {
        let choice = self.choices.get(self.selected?)?;
        Some((choice.plan.program.clone(), self.lock.clone()?))
    }
}

/// No execution or implicit tie breaking. The host must review and recompile the selected program.
pub fn resolve(
    mut doc: Value,
    scope: &str,
    registry: impl IntoIterator<Item = Value>,
    durable_only: bool,
) -> Result<Resolution, String> {
    if doc.to_string().len() > 65536 {
        return Err("Intent exceeds 64 KiB".into());
    }
    let intent: Intent = serde_json::from_value(doc.clone()).map_err(|_| "Invalid intent")?;
    let goals = intent.goals(scope)?;
    let snapshot = Snapshot::build(&intent, &goals, registry)?;
    let search = synthesis::solve(scope, &snapshot.rules, goals, intent.max_calls, 2048, |p| {
        snapshot.lower(&intent, p, durable_only)
    });
    let mut choices = search
        .choices
        .into_iter()
        .map(|(proof, plan)| Choice { proof, plan })
        .collect::<Vec<_>>();
    choices.sort_by(|a, b| a.proof.digest.cmp(&b.proof.digest));
    let selected = if search.diagnostics.truncated {
        None
    } else if let Some(id) = &intent.select {
        Some(
            choices
                .iter()
                .position(|c| c.proof.digest == *id)
                .ok_or("Selected derivation is stale or unavailable")?,
        )
    } else {
        (choices.len() == 1).then_some(0)
    };
    let object = doc.as_object_mut().ok_or("Expected intent")?;
    object.remove("previous");
    object.remove("select");
    let lock = selected.map(|i| {
        digest(&json!([
            6,
            doc,
            choices[i].proof.digest,
            choices[i].plan.report.get("digest")
        ]))
    });
    Ok(Resolution {
        format: 6,
        scope: scope.into(),
        choices,
        selected,
        lock,
        diagnostics: search.diagnostics,
        executed: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn resolve(
        doc: Value,
        scope: &str,
        registry: impl IntoIterator<Item = Value>,
        durable_only: bool,
    ) -> Result<Value, String> {
        super::resolve(doc, scope, registry, durable_only).map(|result| json!(result))
    }
    fn contract(name: &str, producer: bool) -> Value {
        let schema = json!({"type":"object","properties":{"a":{"type":"string"},"b":{"type":"integer"}},"required":["a","b"],"additionalProperties":false});
        let empty = json!({"type":"object","properties":{},"additionalProperties":false});
        let ports = json!({"/a":"opaque.id","/b":"opaque.revision"});
        json!({"name":name,"readOnly":true,"requiresApproval":false,"cost":"low",
            "preconditions":{"expectedRevision":false,"idempotencyKey":false,"explicitApproval":false},
            "inputSchema":if producer{&empty}else{&schema},"outputSchema":if producer{&schema}else{&empty},
            "ports":if producer{json!({"inputs":{},"outputs":ports})}else{json!({"inputs":ports,"outputs":{}})},
            "facts":{"requires":[],"permissions":[],"effects":[],"conditions":[],"writes":false,"audience":"internal",
                "risk":"low","reversibility":{"kind":"reversible"},"data":{"pii":false,"stock":false,"money":false,"entities":[]}}})
    }

    #[test]
    fn ambiguous_contracts_require_choice_and_are_independent_of_discovery_order() {
        let mut doc = json!({"format":6,"scope":"s","maxCalls":2,"calls":["end"]});
        let mut registry = [
            contract("α", true),
            contract("β", true),
            contract("end", false),
        ];
        let run = |d: &Value, r: &[Value]| resolve(d.clone(), "s", r.iter().cloned(), false);
        let first = run(&doc, &registry).unwrap();
        assert_eq!(first["choices"].as_array().unwrap().len(), 2);
        assert!(first["selected"].is_null() && first["lock"].is_null());
        registry.reverse();
        assert_eq!(first, run(&doc, &registry).unwrap());
        doc["select"] = first["choices"][1]["proof"]["digest"].clone();
        let selected = run(&doc, &registry).unwrap();
        assert_eq!(selected["selected"], 1);
        assert!(selected["lock"].is_string());
        assert_eq!(
            selected["choices"][1]["program"]["steps"][1]["bindings"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        registry[0]["facts"]["permissions"] = json!(["new"]);
        assert!(run(&doc, &registry).is_err());
    }

    #[test]
    fn incomplete_optional_or_split_identity_is_never_synthesized() {
        let mut left = contract("l", true);
        let mut right = contract("r", true);
        let end = contract("end", false);
        left["outputSchema"]["required"] = json!(["a"]);
        right["outputSchema"]["required"] = json!(["b"]);
        let doc = json!({"format":6,"scope":"s","maxCalls":3,"calls":["end"]});
        let result = resolve(doc.clone(), "s", [left, right, end.clone()], false).unwrap();
        assert!(result["selected"].is_null());
        assert_eq!(
            result["diagnostics"]["missing"][0]["resource"],
            json!({"opaque.id":"string","opaque.revision":"integer"})
        );
        let result = resolve(
            doc.clone(),
            "s",
            [contract("new", true), end.clone()],
            false,
        )
        .unwrap();
        assert_eq!(result["selected"], 0);
        let mut mixed = doc.clone();
        mixed["arguments"] = json!({"end":{"a":"literal"}});
        assert!(
            resolve(mixed, "s", [contract("new", true), end.clone()], false).unwrap()["selected"]
                .is_null()
        );
        assert!(resolve(doc, "another", [end], false).is_err());
    }
}
