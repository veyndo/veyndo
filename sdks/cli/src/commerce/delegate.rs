//! Request a constrained team proposal and independently compare every action
//! and success group with the merchant's local mandate. Never enqueue on draft.
use super::{Failure, Outcome, Run, Value, hash, json, sandbox};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use veyndo_sdk::RequestOptions;

fn array(value: &Value) -> Outcome<&Vec<Value>> {
    value
        .as_array()
        .ok_or_else(|| Failure::invalid("Expected a mission array"))
}
fn id(value: &Value) -> Outcome<String> {
    value
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| Failure::invalid("Missing task or alternative ID"))
}

fn verify(response: &Value, request: &Value) -> Outcome<Value> {
    let source = &response["missionSource"];
    let menu = &request["mandate"];
    let root = &source["agents"][0];
    if response["queued"] != false
        || response["admissionChecked"] != false
        || response["mandateDigest"] != hash(menu)
        || response["environment"] != request["environment"]
        || source["scope"] != request["environment"]
        || source["format"] != 5
        || source["objective"] != request["prompt"]
        || response["planner"] != request["inference"]
        || root["maxCalls"] != menu["maxCalls"]
        || root["maxDecisions"] != menu["maxDecisions"]
        || source["expiresAt"] != menu["expiresAt"]
    {
        return Err(Failure::invalid(
            "Planner changed the mandate or destination",
        ));
    }
    for agent in array(&source["agents"])? {
        if !agent["inference"].is_null() && agent["inference"] != request["inference"] {
            return Err(Failure::invalid("Unexpected provider"));
        }
    }
    let mut options = BTreeMap::new();
    for row in array(&menu["options"])? {
        let mut item = row.clone();
        if item["action"]["kind"] == "probe" && item["action"].get("resource").is_none() {
            item["action"]["resource"] = Value::Null;
        }
        if options.insert(id(&row["id"])?, item).is_some() {
            return Err(Failure::invalid("Duplicate option"));
        }
    }
    let mut tasks = BTreeMap::new();
    for task in array(&source["tasks"])? {
        let model_task = array(&source["agents"])?
            .iter()
            .any(|a| a["id"] == task["agent"] && !a["inference"].is_null())
            && array(&task["options"])?.len() > 1;
        if task["tryRemaining"].as_bool().unwrap_or(false)
            != (menu["tryRemaining"] == true && model_task)
        {
            return Err(Failure::invalid("Changed fallback policy"));
        }
        let mut ids = BTreeSet::new();
        for entry in array(&task["options"])? {
            let key = id(&entry["id"])?;
            if options.remove(&key).as_ref() != Some(entry) {
                return Err(Failure::invalid("Changed action or selection criteria"));
            }
            ids.insert(key);
        }
        if ids.is_empty() || tasks.insert(id(&task["id"])?, ids).is_some() {
            return Err(Failure::invalid("Empty or duplicate task"));
        }
    }
    let outcomes = array(&menu["outcomes"])?;
    let success = array(&source["success"])?;
    if !options.is_empty() || success.len() != outcomes.len() || outcomes.is_empty() {
        return Err(Failure::invalid("Missing options or required outcomes"));
    }
    for (group, expected) in success.iter().zip(outcomes) {
        let mut actual = BTreeSet::new();
        for name in array(group)? {
            actual.extend(
                tasks
                    .remove(&id(name)?)
                    .ok_or_else(|| Failure::invalid("Invalid task reference"))?,
            );
        }
        let expected = array(expected)?
            .iter()
            .map(id)
            .collect::<Outcome<BTreeSet<String>>>()?;
        if actual != expected || actual.is_empty() {
            return Err(Failure::invalid("Planner changed the success criteria"));
        }
    }
    if !tasks.is_empty() {
        return Err(Failure::invalid("Unreviewed task"));
    }
    Ok(source.clone())
}

pub(super) async fn design(
    run: &Run,
    scope: &str,
    mut document: Value,
    provider: &str,
    model: &str,
    destination: &Path,
) -> Outcome<Value> {
    if destination.exists()
        || !matches!(provider, "ollama" | "openai" | "anthropic")
        || model.trim().is_empty()
    {
        return Err(Failure::invalid(
            "Select a provider, model and new destination",
        ));
    }
    let data = document
        .as_object_mut()
        .ok_or_else(|| Failure::invalid("Expected mandate document"))?;
    let objective = data
        .remove("objective")
        .ok_or_else(|| Failure::invalid("Missing objective"))?;
    let ttl = data
        .remove("validSeconds")
        .and_then(|v| v.as_u64())
        .filter(|v| (1..=604800).contains(v))
        .ok_or_else(|| Failure::invalid("Choose a validity period of 1 to 604800 seconds"))?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Failure::invalid("System clock unavailable"))?
        .as_secs();
    if data.insert("expiresAt".into(), json!(now + ttl)).is_some() {
        return Err(Failure::invalid("Use validSeconds for a new mission"));
    }
    sandbox::known(run, scope).await?;
    let request = json!({"mode":"mission","environment":scope,"prompt":objective,
        "mandate":document,"inference":{"provider":provider,"model":model}});
    let result = run
        .context
        .client()?
        .apps()
        .post_developer_generate(RequestOptions::json(request.clone()))
        .await?;
    let source = verify(&result, &request)?;
    let mut options = std::fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let bytes = serde_json::to_vec_pretty(&source)
        .map_err(|_| Failure::invalid("Invalid generated source"))?;
    options.open(destination)?.write_all(&bytes)?;
    Ok(
        json!({"source":destination,"digest":hash(&source),"sandbox":scope,"expiresAt":source["expiresAt"],
        "planner":result["planner"],"queued":false,"installed":false}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verify_every_action_group_and_model() {
        let doc: Value =
            serde_json::from_str(include_str!("../../examples/missions/sourcing.json")).unwrap();
        let menu = json!({"maxCalls":9,"maxDecisions":2,"expiresAt":0,
        "options":doc["tasks"].as_array().unwrap().iter().flat_map(|t|t["options"].as_array().unwrap()).collect::<Vec<_>>(),
        "outcomes":[["mix","espresso","decaf","small_mix"],["regular"]]});
        let request = json!({"mandate":menu,"environment":doc["scope"],"prompt":doc["objective"],"inference":doc["agents"][1]["inference"]});
        let response = json!({"environment":doc["scope"],"planner":request["inference"],"mandateDigest":hash(&menu),
            "missionSource":doc,"admissionChecked":false,"queued":false});
        assert_eq!(verify(&response, &request).unwrap(), doc);
        for path in [
            "/missionSource/success/0/0",
            "/missionSource/agents/2/inference/model",
            "/missionSource/tasks/1/options/0/action/limitMinor",
            "/missionSource/expiresAt",
            "/queued",
        ] {
            let mut changed = response.clone();
            *changed.pointer_mut(path).unwrap() = json!("changed");
            assert!(verify(&changed, &request).is_err());
        }
    }
}
