//! Check commitments independently, hand off a sealed source and install only on
//! the explicitly reviewed server, parent shop and private environment.
use super::{Failure, Outcome, Run, Value, hash, json, sandbox};
use std::io::Write;
use std::path::Path;

fn verify(report: &Value, source: &Value, parent: &str, env: &str) -> Outcome {
    let mut unsigned = source.clone();
    if let Some(obj) = unsigned.as_object_mut() {
        obj.remove("ticket");
    }
    let lock = &report["lock"];
    let target = &report["target"];
    if source["format"] != 4
        || report["format"] != 4
        || parent == env
        || env.is_empty()
        || target["scope"] != env
        || target["parent"] != parent
        || report["installed"] != false
        || report["published"] != false
        || !report["permissions"].is_array()
        || !lock["order"].is_array()
        || !report["gaps"].is_array()
        || lock["source"] != hash(&unsigned)
        || lock["modules"] != hash(&report["modules"])
        || lock["operations"] != hash(&report["operations"])
        || lock["acceptance"] != hash(&source["checks"])
        || report["reviewDigest"]
            != hash(&json!([
                "extension.review.v1",
                target,
                lock,
                report["permissions"],
                report["gaps"]
            ]))
    {
        return Err(Failure::invalid(
            "The source, checks, destination or reviewed package changed",
        ));
    }
    Ok(())
}

fn changes(prior: &Value, current: &Value) -> Outcome<Value> {
    use std::collections::{BTreeMap, BTreeSet};
    if prior["target"] != current["target"] {
        return Err(Failure::invalid("The sandbox changed during comparison"));
    }
    fn index(report: &Value) -> Outcome<BTreeMap<&str, &Value>> {
        let mut modules = BTreeMap::new();
        for row in report["modules"]
            .as_array()
            .ok_or_else(|| Failure::invalid("Missing modules"))?
        {
            let port = row["port"]
                .as_str()
                .ok_or_else(|| Failure::invalid("Missing port"))?;
            if modules.insert(port, row).is_some() {
                return Err(Failure::invalid("Ambiguous provider"));
            }
        }
        Ok(modules)
    }
    let old = index(prior)?;
    let new = index(current)?;
    let mut modules = vec![];
    for key in old.keys().chain(new.keys()).collect::<BTreeSet<_>>() {
        let (a, b) = (old.get(key), new.get(key));
        if a != b {
            modules.push(json!({"port":key,"before":a,"after":b}));
        }
    }
    let mut diffs = serde_json::Map::new();
    for field in ["goal", "permissions", "gaps", "operations"] {
        if prior[field] != current[field] {
            diffs.insert(
                field.into(),
                json!({"before":prior[field],"after":current[field]}),
            );
        }
    }
    for field in ["acceptance", "bindings", "order", "source"] {
        if prior["lock"][field] != current["lock"][field] {
            diffs.insert(
                field.into(),
                json!({"before":prior["lock"][field],"after":current["lock"][field]}),
            );
        }
    }
    Ok(json!({"target":current["target"],"changes":diffs,"modules":modules,"installed":false}))
}

pub(super) async fn extend(
    run: &Run,
    env: &str,
    mut source: Value,
    handoff: Option<&Path>,
    approve: Option<String>,
    against: Option<&Path>,
) -> Outcome<Value> {
    let parent = run.context.require_shop()?;
    sandbox::known(run, env).await?;
    let client = run.context.client_for(env)?;
    let mut report = client
        .mcp()
        .call_raw("merchant.operations.package", json!({"source":source}))
        .await?;
    verify(&report, &source, &parent, env)?;
    if let Some(other) = against {
        let original = super::read(other)?;
        let prior = client
            .mcp()
            .call_raw("merchant.operations.package", json!({"source":original}))
            .await?;
        verify(&prior, &original, &parent, env)?;
        return changes(&prior, &report);
    }
    let ticket = report.as_object_mut().and_then(|o| o.remove("ticket"));
    let token = hash(&json!({"server":run.context.server,"review":report["reviewDigest"]}));
    let ready = report["ready"] == true
        && report["gaps"] == json!([])
        && report["lock"]["order"][0].is_string();
    if let Some(path) = handoff {
        if !ready || !source["ticket"].is_null() || approve.is_some() {
            return Err(Failure::invalid("A fresh reviewable proposal is required"));
        }
        source["ticket"] = ticket
            .filter(Value::is_string)
            .ok_or_else(|| Failure::invalid("Missing handoff ticket"))?;
        let mut options = std::fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options
            .open(path)?
            .write_all(source.to_string().as_bytes())?;
        return Ok(json!({"handoff":path,"report":report}));
    }
    let Some(approval) = approve else {
        return Ok(json!({"report":report,"server":run.context.server,"approvalDigest":token}));
    };
    if !ready
        || approval != token
        || !source["ticket"].is_string()
        || report["independentReviewer"] != true
    {
        return Err(Failure::invalid(
            "Use a current handoff and a different personal session to review and approve",
        ));
    }
    let receipt=client.mcp().call_raw("merchant.operations.launch",json!({"source":source,"approve":true,"digest":report["reviewDigest"],"permissions":report["permissions"]})).await?;
    if receipt["scope"] != env
        || receipt["published"] != false
        || receipt["digest"] != report["reviewDigest"]
        || receipt["installations"]
            .as_array()
            .map(|rows| rows.iter().map(|row| &row["app"]).collect::<Vec<_>>())
            != report["lock"]["order"]
                .as_array()
                .map(|ids| ids.iter().collect())
    {
        return Err(Failure::invalid(
            "Installation response did not match the reviewed plan. Check the sandbox before retrying",
        ));
    }
    Ok(receipt)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compares_by_port_without_exposing_handoffs() {
        let a = json!({"ticket":"sensitive","modules":[{"port":"a","version":1},{"port":"b","version":1}],"target":{"scope":"stage"}});
        let mut b = a.clone();
        b["modules"] = json!([{"port":"b","version":1},{"port":"a","version":2}]);
        let result = changes(&a, &b).unwrap();
        assert_eq!(result["modules"].as_array().unwrap().len(), 1);
        assert_eq!(result["modules"][0]["port"], "a");
        assert!(!result.to_string().contains("sensitive"));
        b["target"]["scope"] = json!("another");
        assert!(changes(&a, &b).is_err());
    }
    #[test]
    fn ticket_does_not_change_the_source_commitment_but_checks_and_builds_do() {
        let mut source = json!({"format":4,"checks":[]});
        let target = json!({"scope":"private","parent":"shop"});
        let lock = json!({"source":hash(&source),"order":["a"],"modules":hash(&json!([{"id":"a"}])),"operations":hash(&json!([])),"acceptance":hash(&json!([]))});
        let mut report = json!({"target":target,"format":4,"installed":false,"published":false,"lock":lock,"permissions":[],"modules":[{"id":"a"}],"operations":[],"gaps":[],
            "reviewDigest":hash(&json!(["extension.review.v1",target,lock,[],[]]))});
        source["ticket"] = json!("opaque");
        assert!(verify(&report, &source, "shop", "private").is_ok());
        assert!(verify(&report, &source, "other", "private").is_err());
        let mut changed = source.clone();
        changed["checks"] = json!([{}]);
        assert!(verify(&report, &changed, "shop", "private").is_err());
        report["modules"][0]["id"] = json!("b");
        assert!(verify(&report, &source, "shop", "private").is_err());
    }
}
