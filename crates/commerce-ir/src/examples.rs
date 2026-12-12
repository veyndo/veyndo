//! Infer private workspaces from positive record histories. Acceptance cases are
//! deliberately absent from this compiler's input. No arbitrary code or effects.
use super::workspace;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_model::declarations::identifier;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Module {
    pub id: String,
    pub version: String,
    pub port: String,
    pub entity: String,
    pub locale: String,
    pub title: String,
    pub intent: String,
    pub state: String,
    pub labels: BTreeMap<String, String>,
    #[serde(default)]
    pub immutable: Vec<String>,
    #[serde(default)]
    pub agent_read: bool,
    #[serde(default)]
    pub consumes: Vec<Requirement>,
    pub traces: Vec<Vec<Value>>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    pub name: String,
    pub version: String,
}

type Result<T> = std::result::Result<T, &'static str>;

#[derive(Default)]
struct Observations {
    fields: BTreeMap<String, (&'static str, usize)>,
    states: BTreeSet<String>,
    initial: Option<String>,
    edges: BTreeSet<(String, String)>,
    records: usize,
}

fn kind(value: &Value) -> Result<&'static str> {
    match value {
        Value::Bool(_) => Ok("boolean"),
        Value::String(s) if s.len() <= 2048 => Ok("string"),
        Value::Number(n)
            if n.as_i64()
                .is_some_and(|v| v.unsigned_abs() <= 9_007_199_254_740_991) =>
        {
            Ok("integer")
        }
        _ => Err(
            "Traces need strings, safe integers or booleans. Use explicit CommerceIR for other types",
        ),
    }
}

impl Observations {
    fn learn(&mut self, module: &Module, trace: &[Value]) -> Result<()> {
        if trace.is_empty() || trace.len() > 32 {
            return Err("Expected 1..32 records per trace");
        }
        let mut previous: Option<String> = None;
        for row in trace {
            self.records += 1;
            let fields = row
                .as_object()
                .filter(|v| v.len() <= 24)
                .ok_or("Expected a bounded record")?;
            for (key, value) in fields {
                let t = kind(value)?;
                let (prior, count) = self.fields.entry(key.clone()).or_insert((t, 0));
                if !identifier(key) || *prior != t {
                    return Err("Invalid field ID or inconsistent trace types");
                }
                *count += 1;
            }
            if module
                .immutable
                .iter()
                .any(|key| row.get(key).is_none() || row.get(key) != trace[0].get(key))
            {
                return Err("An immutable field was missing or changed in a positive trace");
            }
            let state = row
                .get(&module.state)
                .and_then(Value::as_str)
                .filter(|s| identifier(s))
                .ok_or("Each record needs a stable state ID")?;
            self.states.insert(state.to_owned());
            if let Some(from) = previous {
                if from != state {
                    self.edges.insert((from, state.into()));
                }
            } else if self.initial.get_or_insert_with(|| state.into()) != state {
                return Err("Traces disagree about the initial state");
            }
            previous = Some(state.into());
        }
        Ok(())
    }
}

impl Module {
    pub fn workspace(&self) -> Result<Value> {
        if self.traces.is_empty()
            || self.traces.len() > 16
            || self.consumes.len() > 8
            || self.title.trim().is_empty()
            || self.intent.trim().is_empty()
            || self.title.len() > 100
            || self.intent.len() > 1200
            || self.labels.len() > 48
            || self.immutable.len() > 16
            || self.locale.is_empty()
            || self.locale.len() > 32
            || self
                .labels
                .values()
                .any(|s| s.trim().is_empty() || s.len() > 100)
        {
            return Err("Invalid module bounds or missing merchant labels");
        }
        let mut observations = Observations::default();
        for trace in &self.traces {
            observations.learn(self, trace)?;
        }
        if observations.fields.len() > 24
            || observations.states.len() > 16
            || observations.edges.len() > 32
        {
            return Err("Split large workflows into separate capabilities");
        }
        let text = |v: &str| json!({(&self.locale):v});
        let label = |key: &str| {
            self.labels
                .get(key)
                .map(|s| text(s))
                .ok_or("Provide field and state labels in the shop language")
        };
        let choices = observations
            .states
            .iter()
            .map(|state| Ok(json!({"value":state,"label":label(state)?})))
            .collect::<Result<Vec<_>>>()?;
        let mut fields = Vec::new();
        for (name, (kind, count)) in observations.fields {
            let mut field = json!({"name":name,"kind":kind,"label":label(&name)?,"required":count==observations.records});
            if name == self.state {
                field
                    .as_object_mut()
                    .unwrap()
                    .insert("choices".into(), json!(choices));
            }
            fields.push(field);
        }
        let edges = observations
            .edges
            .iter()
            .map(|(from, to)| json!({"from":from,"to":to}))
            .collect::<Vec<_>>();
        let agent_reads = if self.agent_read {
            vec![&self.entity]
        } else {
            vec![]
        };
        Ok(
            json!({"format":2,"id":self.id,"version":self.version,"name":text(&self.title),"intent":text(&self.intent),
            "readPermission":"catalog.read","writePermission":"catalog.write","agentReads":agent_reads,
            "entities":[{"name":self.entity,"label":text(&self.title),"fields":fields,
                "workflow":{"field":self.state,"initial":observations.initial,"immutableFields":self.immutable,"transitions":edges}}]}),
        )
    }

    /// The provided interface can list records. Save is always a separate
    /// permission checked merchant action, never an agent tool.
    pub fn compile(&self) -> Result<(Value, Value, Value)> {
        let source = self.workspace()?;
        let (mut manifest, mut contract, _) = workspace::for_language(&source, &self.locale)?;
        let action = manifest
            .pointer_mut("/actions/0")
            .and_then(Value::as_object_mut)
            .ok_or("No native read action")?;
        if action.get("handler").and_then(Value::as_str) != Some("list") {
            return Err("Expected managed list");
        }
        let output = json!({"type":"object","properties":{"elements":{"type":"array","items":{"type":"object"}}},"required":["elements"]});
        action.insert("outputSchema".into(), output.clone());
        let supplied = json!({"name":self.port,"version":self.version,"action":action.get("name"),
            "inputSchema":action.get("inputSchema"),"outputSchema":output});
        let c = contract.as_object_mut().ok_or("Invalid contract")?;
        c.insert("provides".into(), json!([supplied]));
        c.insert("consumes".into(), json!(self.consumes));
        Ok((source, manifest, contract))
    }
}

#[cfg(test)]
mod tests {
    use super::{Module, json};
    fn fixture() -> Module {
        serde_json::from_value(json!({"id":"repairs","version":"1.0.0","port":"repair.read","entity":"cases","locale":"de-DE","title":"Reparaturen","intent":"Reparaturen verfolgen","state":"status",
            "labels":{"status":"Status","serial":"Nummer","received":"Eingegangen","sent":"Versendet","days":"Dauer"},
            "immutable":["serial"],"traces":[[{"serial":"A","status":"received"},{"serial":"A","status":"sent","days":2}]]})).unwrap()
    }
    #[test]
    fn infers_requiredness_and_only_observed_transitions() {
        let (source, manifest, contract) = fixture().compile().unwrap();
        assert_eq!(source["entities"][0]["fields"][0]["required"], false);
        assert_eq!(
            source["entities"][0]["workflow"]["transitions"],
            json!([{"from":"received","to":"sent"}])
        );
        assert_eq!(manifest["actions"][1]["mcp"], false);
        assert_eq!(contract["provides"][0]["action"], "list_cases");
    }
    #[test]
    fn rejects_contradictory_types_identity_and_initial_states() {
        let mut m = fixture();
        m.traces[0][1]["serial"] = json!("B");
        assert!(m.compile().is_err());
        let mut m = fixture();
        m.traces[0][0]["days"] = json!("1");
        assert!(m.compile().is_err());
        let mut m = fixture();
        m.traces.push(vec![json!({"status":"sent","serial":"C"})]);
        assert!(m.compile().is_err());
    }
}
