//! Inspect TRANSCEND translation plans against their native package. Every unresolved entry blocks promotion.
use super::{Failure, Outcome, Value, hash, json};
use serde::Deserialize;
use std::collections::BTreeMap;
#[derive(Deserialize)]
struct Manifest {
    id: String,
    runtime: String,
    permissions: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Translation {
    app: String,
    summary: BTreeMap<String, usize>,
    rule_violations: Vec<Value>,
    steps: Vec<Entry>,
}
#[derive(Deserialize)]
struct Entry {
    node: String,
    kind: String,
    verdict: String,
    into: String,
}

pub(super) fn inspect(source: Value, manifest: Value) -> Outcome<Value> {
    let plan: Translation = serde_json::from_value(source.clone())
        .map_err(|_| Failure::invalid("Expected TRANSCEND plan"))?;
    let package: Manifest = serde_json::from_value(manifest.clone())
        .map_err(|_| Failure::invalid("Expected native Veyndo manifest"))?;
    if plan.app != package.id || plan.steps.is_empty() {
        return Err(Failure::invalid("Empty or unrelated translation"));
    }
    let mut counted = BTreeMap::new();
    let mut unresolved = Vec::new();
    for entry in &plan.steps {
        *counted.entry(entry.verdict.clone()).or_insert(0usize) += 1;
        if entry.verdict != "auto" || entry.into.trim().is_empty() {
            unresolved.push(json!({"node":entry.node,"kind":entry.kind,"verdict":entry.verdict}));
        }
    }
    if counted != plan.summary {
        return Err(Failure::invalid(
            "Translation summary disagrees with entry points",
        ));
    }
    let blocked = !unresolved.is_empty()
        || !plan.rule_violations.is_empty()
        || package.runtime != "declarative";
    Ok(
        json!({"app":plan.app,"planDigest":hash(&source),"documentDigest":hash(&manifest),
        "runtime":package.runtime,"permissions":package.permissions,"summary":counted,"unresolved":unresolved,
        "ruleViolations":plan.rule_violations.len(),"blocked":blocked,
        "equivalence":"unverified","installed":false}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unresolved_or_forged_translations_cannot_pass() {
        let manifest = json!({"id":"demo","permissions":[],"runtime":"declarative"});
        let mut plan = json!({"app":"demo","ruleViolations":[],"summary":{"manual":1},"steps":[{"node":"view","kind":"ui","verdict":"manual","into":""}]});
        assert_eq!(
            inspect(plan.clone(), manifest.clone()).unwrap()["blocked"],
            true
        );
        plan["summary"] = json!({"auto":1});
        assert!(inspect(plan.clone(), manifest.clone()).is_err());
        plan["steps"][0]["verdict"] = json!("auto");
        plan["steps"][0]["into"] = json!("views");
        assert_eq!(
            inspect(plan.clone(), manifest.clone()).unwrap()["equivalence"],
            "unverified"
        );
        plan["app"] = json!("other");
        assert!(inspect(plan, manifest).is_err());
    }
}
