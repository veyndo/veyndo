//! Translate a brief into typed example histories. No test expectations,
//! publisher keys, permission grants or executable handlers come from the model.
use super::business::{list, object, text};
use crate::{capabilities, commerce, foundation::App};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_cognition::inference::Choice;
use veyndo_commerce_ir::examples::{Module, Requirement};
use veyndo_core::{Error, RequestContext, Result, bad};

const SYSTEM: &str = include_str!("../../crates/cognition/prompts/commerce-extensions.v1.txt");

fn schema() -> Value {
    let field = object(
        json!({"id":text(40),"label":text(100),"kind":{"type":"string","enum":["string","integer","boolean"]},
        "sample":text(120),"immutable":{"type":"boolean"}}),
    );
    let state = object(json!({"id":text(40),"label":text(100)}));
    let path = object(json!({"states":list(text(40),2,16)}));
    let module = object(
        json!({"id":text(48),"port":text(80),"title":text(100),"entity":text(40),"intent":text(800),
        "statusLabel":text(100),"fields":list(field,1,16),"states":list(state,2,16),"paths":list(path,1,8),"consumes":list(text(80),0,8)}),
    );
    object(
        json!({"goal":text(1500),"operations":list(text(120),0,32),"unresolved":list(text(350),0,32),"modules":list(module,0,8)}),
    )
}

#[derive(Deserialize)]
struct Proposal {
    goal: String,
    operations: Vec<String>,
    unresolved: Vec<String>,
    modules: Vec<Process>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Process {
    id: String,
    port: String,
    title: String,
    entity: String,
    intent: String,
    status_label: String,
    fields: Vec<Field>,
    states: Vec<State>,
    paths: Vec<Path>,
    consumes: Vec<String>,
}
#[derive(Deserialize)]
struct Field {
    id: String,
    label: String,
    kind: String,
    sample: String,
    immutable: bool,
}
#[derive(Deserialize)]
struct State {
    id: String,
    label: String,
}
#[derive(Deserialize)]
struct Path {
    states: Vec<String>,
}

impl Process {
    fn module(self, locale: &str) -> Result<Module> {
        let mut labels = BTreeMap::from([("status".to_owned(), self.status_label)]);
        let mut immutable = vec![];
        let mut sample = BTreeMap::new();
        for f in self.fields {
            if labels.insert(f.id.clone(), f.label).is_some() {
                return Err(bad("Duplicate field"));
            }
            let value = match f.kind.as_str() {
                "string" => json!(f.sample),
                "boolean" => json!(
                    f.sample
                        .parse::<bool>()
                        .map_err(|_| bad("Expected boolean sample"))?
                ),
                "integer" => json!(
                    f.sample
                        .parse::<i64>()
                        .map_err(|_| bad("Expected integer sample"))?
                ),
                _ => return Err(bad("Unsupported sample type")),
            };
            if f.immutable {
                immutable.push(f.id.clone());
            }
            sample.insert(f.id, value);
        }
        let mut states = BTreeSet::new();
        for state in self.states {
            if labels.insert(state.id.clone(), state.label).is_some() {
                return Err(bad("Duplicate state or field"));
            }
            states.insert(state.id);
        }
        let mut seen = BTreeSet::new();
        let mut traces = vec![];
        for path in self.paths {
            let mut rows = vec![];
            for id in path.states {
                seen.insert(id.clone());
                sample.insert("status".into(), json!(id));
                rows.push(json!(sample));
            }
            traces.push(rows);
        }
        if seen != states {
            return Err(bad("Every state needs a label and example path"));
        }
        Ok(Module {
            id: self.id,
            port: self.port,
            version: "1.0.0".into(),
            title: self.title,
            locale: locale.into(),
            entity: self.entity,
            intent: self.intent,
            state: "status".into(),
            labels,
            immutable,
            agent_read: false,
            traces,
            consumes: self
                .consumes
                .into_iter()
                .map(|name| Requirement {
                    name,
                    version: "^1.0".into(),
                })
                .collect(),
        })
    }
}

fn prepare(value: Value, shape: &Value, locale: &str, stage: &str) -> Result<Value> {
    veyndo_core::model_contract::validate_native(shape, &value)?;
    let p: Proposal =
        serde_json::from_value(value).map_err(|_| bad("Invalid example histories"))?;
    let modules = p
        .modules
        .into_iter()
        .map(|m| m.module(locale))
        .collect::<Result<Vec<_>>>()?;
    let source = json!({"format":4,"goal":p.goal,"operations":p.operations,"modules":modules,"unresolved":p.unresolved,"checks":[]});
    let preview = capabilities::preview_extensions(&source, &json!({}))?;
    Ok(
        json!({"environment":stage,"extensionSource":source,"preview":preview,"promptEvidence":veyndo_cognition::prompts::evidence(SYSTEM)}),
    )
}

pub(super) async fn draft(
    a: &App,
    t: &str,
    h: &RequestContext,
    stage: &str,
    prompt: &str,
    choice: &Choice,
) -> Result<Value> {
    let (settings, _) = commerce::config(a, stage).await?;
    let locale = &settings.main_locale;
    let names = capabilities::OPERATIONS
        .iter()
        .filter(|op| op.admitted(a, h))
        .map(|op| op.name)
        .collect::<Vec<_>>();
    let _cluster = crate::performance::cluster_lease::Lease::acquire(a, t, "model", 2).await?;
    let context = json!({"locale":locale,"availableOperations":names,"brief":prompt});
    let shape = schema();
    let mut repair = String::new();
    for attempt in 0..2 {
        let out = a
            .models
            .inference
            .structured_with_images(
                Some(choice),
                SYSTEM,
                &format!("{context}{repair}"),
                &shape,
                &[],
            )
            .await
            .map_err(Error::from)?;
        match prepare(out.value, &shape, locale, stage) {
            Err(e) if attempt == 0 => {
                repair = format!("\nRebuild the whole proposal. Compiler feedback: {}", e.1)
            }
            result => return result,
        }
    }
    Err(bad("Invalid extension proposal"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn provider_cannot_supply_grants_or_its_own_oracle() {
        let mut response = json!({"goal":"Geräte vermieten","operations":[],"unresolved":[],"modules":[{
            "id":"rental_desk","entity":"loans","port":"rental.loans","title":"Ausleihe","intent":"Geräte ausgeben und zurücknehmen.",
            "statusLabel":"Status","fields":[{"id":"number","label":"Nummer","kind":"integer","immutable":true,"sample":"12"},
                {"id":"insured","label":"Versichert","kind":"boolean","immutable":false,"sample":"true"}],
            "states":[{"id":"out","label":"Verliehen"},{"id":"returned","label":"Zurück"}],
            "paths":[{"states":["out","returned"]}],"consumes":[]
        }]});
        let run = |v: &Value| prepare(v.clone(), &schema(), "de-DE", "test");
        let preview = run(&response).unwrap();
        let s = &preview["extensionSource"];
        assert_eq!(
            s["modules"][0]["traces"][0][0],
            json!({"number":12,"insured":true,"status":"out"})
        );
        assert_eq!(s["checks"], json!([]));
        assert_eq!(preview["preview"]["ready"], false);
        for key in ["agentRead", "checks", "permissions"] {
            let mut injected = response.clone();
            injected["modules"][0][key] = json!(true);
            assert!(run(&injected).is_err());
        }
        response["modules"][0]["fields"][1]["sample"] = json!("perhaps");
        assert!(run(&response).is_err());
    }
}
