//! Evaluate reviewed postconditions against schema-checked receipts without exposing observed values.
use super::{Contract, Cursor, Program, wire};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Expectation {
    pub operation: String,
    pub field: String,
    pub equals: Value,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub after: BTreeSet<String>,
}

impl Expectation {
    pub(super) fn bounded(&self) -> bool {
        !self.operation.trim().is_empty()
            && self.operation.len() <= 120
            && self.field.len() <= 128
            && self.after.len() <= 16
            && self
                .after
                .iter()
                .all(|n| !n.is_empty() && n.len() <= 120 && n != &self.operation)
    }
}

/// A guarded read may compare a required Boolean, safe integer or closed enum.
/// Never expose arbitrary text or turn credentials into equality oracles.
pub(super) fn observable(contract: &Contract, field: &str, expected: &Value) -> bool {
    if !contract.read_only
        || contract.facts.writes
        || field.is_empty()
        || field.contains(['/', '~'])
    {
        return false;
    }
    let Some(schema) = contract.output_schema.as_ref() else {
        return false;
    };
    let path = format!("/{field}");
    if contract
        .ports
        .outputs
        .get(&path)
        .is_some_and(|s| s.ends_with(".credential"))
    {
        return false;
    }
    match wire(schema, &path, true) {
        Some("integer") => expected
            .as_i64()
            .is_some_and(|v| v.unsigned_abs() <= 9_007_199_254_740_991),
        Some("boolean") => expected.is_boolean(),
        Some("string") => schema
            .pointer(&format!("/properties/{field}/enum"))
            .and_then(Value::as_array)
            .is_some_and(|items| expected.is_string() && items.contains(expected)),
        _ => false,
    }
}

pub(super) fn validate(program: &Program, contracts: &[Contract]) -> Result<(), String> {
    let mut keys = BTreeSet::new();
    if program.expect.len() > 16 {
        return Err("At most sixteen expectations".into());
    }
    for e in &program.expect {
        if !e.bounded() || !keys.insert((&e.operation, &e.field)) {
            return Err("Invalid or conflicting expectations".into());
        }
        let mut steps = contracts
            .iter()
            .enumerate()
            .filter(|(i, _)| program.steps[*i].key() == e.operation);
        let (index, reader) = steps.next().ok_or("Missing observation")?;
        if steps.next().is_some()
            || !observable(reader, &e.field, &e.equals)
            || reader.facts.data.pii
        {
            return Err("Expected one observable read of a required scalar".into());
        }
        for predecessor in &e.after {
            if program
                .steps
                .iter()
                .rposition(|s| s.key() == predecessor)
                .is_none_or(|i| i >= index)
            {
                return Err("Observation must follow all named prerequisites".into());
            }
        }
    }
    Ok(())
}

#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Unknown,
    Observed,
    Satisfied,
    Unmet,
}

#[derive(Serialize, Debug)]
pub struct Evidence {
    pub state: State,
    pub validated: usize,
    pub checks: Vec<Check>,
}

#[derive(Clone, Serialize, Debug)]
pub struct Check {
    pub step: usize,
    pub expectation: usize,
    pub matched: bool,
}

impl Cursor<'_> {
    /// Called only after schema and resource checks. Replaying a receipt follows the same path.
    pub(super) fn observe(&mut self, step: usize, row: &Value) {
        let name = self.plan.program.steps[step].key();
        for (i, e) in self
            .plan
            .program
            .expect
            .iter()
            .enumerate()
            .filter(|(_, e)| e.operation == name)
        {
            self.observations.push(Check {
                step,
                expectation: i,
                matched: row.get(&e.field) == Some(&e.equals),
            });
        }
    }

    pub fn evidence(&self) -> Evidence {
        let checks = self.observations.clone();
        let validated = self.results.len();
        let state = if self.pending
            || validated != self.plan.contracts.len()
            || checks.len() != self.plan.program.expect.len()
            || self
                .plan
                .contracts
                .iter()
                .any(|c| c.output_schema.is_none())
        {
            State::Unknown
        } else if checks.is_empty() {
            State::Observed
        } else if checks.iter().all(|c| c.matched) {
            State::Satisfied
        } else {
            State::Unmet
        };
        Evidence {
            state,
            validated: self.plan.contracts[..validated]
                .iter()
                .filter(|c| c.output_schema.is_some())
                .count(),
            checks,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::State;
    use crate::program::{compile, derive::resolve};
    use serde_json::{Value, json};

    fn contract(name: &str) -> Value {
        json!({"name":name,"readOnly":true,"requiresApproval":false,"cost":"low",
            "preconditions":{"expectedRevision":false,"idempotencyKey":false,"explicitApproval":false},
            "inputSchema":{"type":"object","properties":{},"additionalProperties":false},
            "outputSchema":{"type":"object","additionalProperties":true,"required":["ready","clock","label","mode"],
                "properties":{"ready":{"type":"boolean"},"clock":{"type":"integer"},"label":{"type":"string"},
                    "mode":{"type":"string","enum":["idle","done"]},"maybe":{"type":"boolean"}}},
            "ports":{"inputs":{},"outputs":{}},
            "facts":{"requires":[],"permissions":[],"effects":[],"conditions":[],"writes":false,"audience":"internal",
                "risk":"low","reversibility":{"kind":"reversible"},"data":{"pii":false,"stock":false,"entities":[],"money":false}}})
    }

    #[test]
    fn replay_uses_the_same_validated_observations_in_dependency_order() {
        let doc = json!({"format":6,"scope":"test","maxCalls":2,"expect":[
            {"operation":"a","after":["z"],"field":"ready","equals":true},
            {"operation":"z","field":"clock","equals":2},
            {"operation":"a","field":"mode","equals":"done"}]});
        let run = |d| {
            resolve(d, "test", [contract("a"), contract("z")], false)
                .unwrap()
                .selection()
                .unwrap()
        };
        let (program, lock) = run(doc.clone());
        assert_eq!(program["steps"][0]["name"], "z");
        let mut changed = doc.clone();
        changed["expect"][0]["equals"] = json!(false);
        assert_ne!(lock, run(changed).1);
        let plan = compile(program.clone(), "test", |n| Some(contract(n))).unwrap();
        let row = |ready: bool| json!({"ready":ready,"clock":2,"mode":"done","label":"private","extra":"secret"});
        let mut first = plan.cursor();
        assert_eq!(first.evidence().state, State::Unknown);
        first.next_call("test").unwrap();
        let saved = first.checkpoint(&row(true)).unwrap();
        first.accept(saved.clone()).unwrap();
        assert_eq!(first.evidence().state, State::Unknown);
        for ready in [true, false] {
            let mut cursor = plan.cursor();
            cursor.next_call("test").unwrap();
            cursor.accept(saved.clone()).unwrap();
            cursor.next_call("test").unwrap();
            cursor.accept(row(ready)).unwrap();
            let evidence = cursor.evidence();
            assert_eq!(evidence.validated, 2);
            assert_eq!(
                evidence.state,
                if ready {
                    State::Satisfied
                } else {
                    State::Unmet
                }
            );
            assert_eq!(evidence.checks.len(), 3);
            assert!(!json!(evidence).to_string().contains("private"));
        }
        first.next_call("test").unwrap();
        assert!(first.accept(json!({"ready":true})).is_err());
        assert_eq!(first.evidence().state, State::Unknown);
        let mut reversed = program;
        reversed["steps"].as_array_mut().unwrap().reverse();
        assert!(compile(reversed, "test", |n| Some(contract(n))).is_err());
    }

    #[test]
    fn no_vacuous_success_untrusted_comparisons_or_cyclic_observations() {
        let doc = json!({"format":6,"scope":"test","maxCalls":2,"expect":[{"operation":"a","field":"ready","equals":true}]});
        let unsupported = |d, c| {
            resolve(d, "test", [c, contract("b")], false)
                .unwrap()
                .selection()
                .is_none()
        };
        for (field, v) in [
            ("maybe", json!(true)),
            ("label", json!("private")),
            ("mode", json!("other")),
            ("clock", json!(false)),
        ] {
            let mut d = doc.clone();
            d["expect"][0]["field"] = json!(field);
            d["expect"][0]["equals"] = v;
            assert!(unsupported(d, contract("a")));
        }
        let mut sensitive = contract("a");
        sensitive["facts"]["data"]["pii"] = json!(true);
        assert!(unsupported(doc.clone(), sensitive));
        let mut cyclic = doc;
        cyclic["expect"][0]["after"] = json!(["b"]);
        cyclic["expect"]
            .as_array_mut()
            .unwrap()
            .push(json!({"operation":"b","after":["a"],"field":"ready","equals":true}));
        assert!(unsupported(cyclic, contract("a")));
        let program =
            json!({"version":1,"scope":"test","maxCalls":1,"steps":[{"name":"a","arguments":{}}]});
        let plan = compile(program, "test", |n| Some(contract(n))).unwrap();
        let mut cursor = plan.cursor();
        cursor.next_call("test").unwrap();
        cursor
            .accept(json!({"ready":false,"clock":1,"mode":"idle","label":"private"}))
            .unwrap();
        assert_eq!(cursor.evidence().state, State::Observed);
    }
}
