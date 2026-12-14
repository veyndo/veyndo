//! Pure counterfactual evaluation over one immutable set of typed observations. No clock, I/O or authority.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_model::manifest::value_digest;
use veyndo_core::{Result, bad};

pub type Values = BTreeMap<String, Value>;
pub type Keys = BTreeSet<String>;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub unit: String,
    pub field: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub inputs: BTreeMap<String, Input>,
    #[serde(default)]
    pub assumptions: Values,
    #[serde(default)]
    pub rules: BTreeMap<String, Rule>,
    pub expect: Values,
    pub variants: BTreeMap<String, Keys>,
    #[serde(default)]
    pub requires: BTreeMap<String, Keys>,
    #[serde(default)]
    pub undo: BTreeMap<String, String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    op: Operator,
    left: String,
    right: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Operator {
    Equal,
    Less,
    AtLeast,
    Add,
    Subtract,
    Multiply,
    And,
    Or,
}

/// The host supplies only admitted scalar fields. Neither a missing field nor
/// an unsupported calculation is evidence for a successful comparison.
pub fn scalar(v: &Value) -> bool {
    v.is_boolean()
        || v.as_str().is_some_and(|s| s.len() <= 1024)
        || v.as_i64()
            .is_some_and(|n| n.unsigned_abs() <= 9_007_199_254_740_991)
}
impl Rule {
    fn calculate(&self, values: &Values) -> Option<Value> {
        let a = values.get(&self.left)?;
        let b = values.get(&self.right)?;
        if !scalar(a) || !scalar(b) {
            return None;
        }
        let result = match self.op {
            Operator::Equal
                if a.is_number() == b.is_number() && a.is_boolean() == b.is_boolean() =>
            {
                json!(a == b)
            }
            Operator::Equal => return None,
            Operator::Less => json!(a.as_i64()? < b.as_i64()?),
            Operator::AtLeast => json!(a.as_i64()? >= b.as_i64()?),
            Operator::And => json!(a.as_bool()? & b.as_bool()?),
            Operator::Or => json!(a.as_bool()? | b.as_bool()?),
            Operator::Add => json!(a.as_i64()?.checked_add(b.as_i64()?)?),
            Operator::Subtract => json!(a.as_i64()?.checked_sub(b.as_i64()?)?),
            Operator::Multiply => json!(a.as_i64()?.checked_mul(b.as_i64()?)?),
        };
        scalar(&result).then_some(result)
    }
}

fn label(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

impl Model {
    /// Resolve declared dependencies without touching state. Cycles, unreachable
    /// requirements and implicit inputs prevent admission of the entire model.
    pub fn validate(&self) -> Result<Keys> {
        if !(1..=64).contains(&self.inputs.len())
            || self.assumptions.len() > 64
            || self.rules.len() > 64
            || !(1..=32).contains(&self.expect.len())
            || !(1..=16).contains(&self.variants.len())
            || self.variants.keys().any(|k| !label(k) || k == "control")
            || self.variants.values().any(Keys::is_empty)
            || self
                .assumptions
                .values()
                .chain(self.expect.values())
                .any(|v| !scalar(v))
        {
            return Err(bad("Invalid decision bounds, goals or assumptions"));
        }
        let mut names = Keys::new();
        if self
            .inputs
            .keys()
            .chain(self.assumptions.keys())
            .chain(self.rules.keys())
            .any(|k| !label(k) || !names.insert(k.clone()))
            || self
                .inputs
                .values()
                .any(|i| i.field.len() > 160 || !i.field.starts_with('/'))
        {
            return Err(bad("Invalid or ambiguous decision input"));
        }
        let mut supported = self.inputs.keys().cloned().collect::<Keys>();
        for name in self.order()? {
            let rule = &self.rules[name];
            if supported.contains(&rule.left) || supported.contains(&rule.right) {
                supported.insert(name.clone());
            }
        }
        if self.expect.keys().any(|k| !supported.contains(k)) {
            return Err(bad("A goal must depend on an observed input"));
        }
        let mut all = Keys::new();
        for roots in self.variants.values() {
            all.extend(self.closure(roots)?);
        }
        // An approved goal must cover every unit, including transitive prerequisites.
        let mut relevant = self.expect.keys().cloned().collect::<Keys>();
        for name in self.order()?.into_iter().rev() {
            if relevant.contains(name) {
                let rule = &self.rules[name];
                relevant.extend([rule.left.clone(), rule.right.clone()]);
            }
        }
        let units = self
            .inputs
            .iter()
            .filter(|(k, _)| relevant.contains(*k))
            .map(|(_, i)| i.unit.clone())
            .collect::<Keys>();
        if !all.is_subset(&units) {
            return Err(bad("Every selected unit needs a goal observation"));
        }
        if all.len() > 50
            || self
                .requires
                .keys()
                .chain(self.undo.keys())
                .any(|k| !all.contains(k))
        {
            return Err(bad("Extraneous or oversized change graph"));
        }
        Ok(all)
    }
    fn order(&self) -> Result<Vec<&String>> {
        let mut known = self
            .inputs
            .keys()
            .chain(self.assumptions.keys())
            .collect::<BTreeSet<_>>();
        let mut order = vec![];
        while order.len() < self.rules.len() {
            let (id, _) = self
                .rules
                .iter()
                .find(|(k, r)| {
                    !known.contains(*k) && known.contains(&r.left) && known.contains(&r.right)
                })
                .ok_or(bad("Missing rule input or cycle"))?;
            known.insert(id);
            order.push(id);
        }
        Ok(order)
    }
    pub fn closure(&self, roots: &Keys) -> Result<Keys> {
        let mut all = roots.clone();
        loop {
            let n = all.len();
            for (key, required) in &self.requires {
                if all.contains(key) {
                    all.extend(required.iter().cloned());
                }
            }
            if all.len() > 50 {
                return Err(bad("Too many dependent changes"));
            }
            if n == all.len() {
                break;
            }
        }
        let mut visited = Keys::new();
        while visited.len() < all.len() {
            let next = all
                .iter()
                .find(|key| {
                    !visited.contains(*key)
                        && self
                            .requires
                            .get(*key)
                            .is_none_or(|deps| deps.is_subset(&visited))
                })
                .ok_or(bad("Cyclic change requirements"))?;
            visited.insert(next.clone());
        }
        Ok(all)
    }
    pub fn evaluate(&self, mut values: Values) -> Result<Evaluation> {
        for key in self.inputs.keys() {
            values.entry(key.clone()).or_default();
        }
        values.extend(self.assumptions.clone());
        for key in self.order()? {
            let output = self.rules[key].calculate(&values).unwrap_or_default();
            values.insert(key.clone(), output);
        }
        let checks = self
            .expect
            .iter()
            .map(|(key, target)| {
                let matched = values.get(key).filter(|v| scalar(v)).map(|v| v == target);
                (key.clone(), matched)
            })
            .collect::<BTreeMap<_, _>>();
        let unknown = values
            .iter()
            .filter(|(_, v)| !scalar(v))
            .map(|(k, _)| k.clone())
            .collect::<Keys>();
        let passed = unknown
            .is_empty()
            .then(|| !checks.is_empty() && checks.values().all(|v| *v == Some(true)));
        Ok(Evaluation {
            values,
            checks,
            unknown,
            passed,
        })
    }
}
#[derive(Serialize, PartialEq, Debug)]
pub struct Evaluation {
    pub values: Values,
    pub checks: BTreeMap<String, Option<bool>>,
    pub unknown: Keys,
    pub passed: Option<bool>,
}

/// Both sides contain the same projected vocabulary. Only fields belonging
/// to the selected closure can change when evaluating an alternative.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub context: String,
    pub originals: BTreeMap<String, String>,
    pub locks: BTreeMap<String, String>,
    pub before: Values,
    pub proposed: Values,
}
impl Frame {
    pub fn branch(&self, model: &Model, keys: &Keys) -> Result<Evaluation> {
        let mut values = self.before.clone();
        for (name, input) in &model.inputs {
            if keys.contains(&input.unit) {
                values.insert(
                    name.clone(),
                    self.proposed.get(name).cloned().unwrap_or_default(),
                );
            }
        }
        model.evaluate(values)
    }
    pub fn fingerprint(&self) -> String {
        value_digest(&json!(["veyndo.decision.frame/1", self]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn model() -> Model {
        serde_json::from_value(json!({
            "inputs":{"a":{"unit":"one","field":"/a"},"b":{"unit":"two","field":"/b"},"c":{"unit":"three","field":"/c"}},
            "assumptions":{"limit":10},
            "rules":{"sum":{"op":"add","left":"a","right":"b"},
                     "cost":{"op":"multiply","left":"sum","right":"c"},
                     "below":{"op":"less","left":"cost","right":"limit"}},
            "variants":{"small":["one"],"full":["three"]},
            "requires":{"three":["two"],"two":["one"]},"expect":{"below":true}
        })).unwrap()
    }
    #[test]
    fn replay_in_either_order_is_identical_and_does_not_mutate_control() {
        let m = model();
        let all = m.validate().unwrap();
        assert_eq!(all.len(), 3);
        let frame = Frame {
            context: "epoch".into(),
            originals: BTreeMap::new(),
            locks: BTreeMap::new(),
            before: serde_json::from_value(json!({"a":3,"b":5,"c":3})).unwrap(),
            proposed: serde_json::from_value(json!({"a":2,"b":2,"c":2})).unwrap(),
        };
        let snapshot = frame.fingerprint();
        let branch = |name: &str| {
            frame
                .branch(&m, &m.closure(&m.variants[name]).unwrap())
                .unwrap()
        };
        let full = branch("full");
        let small = branch("small");
        assert_eq!(small.passed, Some(false));
        assert_eq!(full.passed, Some(true));
        assert_eq!(small, branch("small"));
        assert_eq!(full, branch("full"));
        assert_eq!(frame.fingerprint(), snapshot);
        assert_eq!(
            frame.branch(&m, &Keys::new()).unwrap().values.get("cost"),
            Some(&json!(24))
        );
    }
    #[test]
    fn missing_overflow_and_type_mismatch_are_not_evidence() {
        let m = model();
        for v in [
            json!({"a":1,"b":1}),
            json!({"a":9007199254740990i64,"b":1,"c":10000}),
            json!({"a":false,"b":1,"c":1}),
        ] {
            let report = m.evaluate(serde_json::from_value(v).unwrap()).unwrap();
            assert!(report.unknown.contains("below"));
            assert_eq!(report.passed, None);
        }
    }
    #[test]
    fn cycles_hidden_changes_and_goals_supported_only_by_constants_fail() {
        let mut m = model();
        m.requires
            .insert("one".into(), Keys::from(["three".into()]));
        assert!(m.validate().is_err());
        let mut m = model();
        m.rules.get_mut("sum").unwrap().left = "below".into();
        assert!(m.validate().is_err());
        let mut m = model();
        m.variants.get_mut("full").unwrap().insert("hidden".into());
        assert!(m.validate().is_err());
        let mut m = model();
        m.expect.insert("limit".into(), json!(10));
        assert!(m.validate().is_err());
    }
}
