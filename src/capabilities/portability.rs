//! Offline differential checks on TRANSCEND packages. Execute native domain
//! validators only. No plugin code, installation, service dispatch or grant.
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_model::{lifecycle, manifest::Manifest, settings};
use veyndo_app_platform::domain::{field_values, manifest_validation};
use veyndo_commerce_ir::digest;
use veyndo_core::{Result, bad};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Origin {
    platform: String,
    tree: String,
    synthetic: bool,
    scope: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Translation {
    app: String,
    summary: BTreeMap<String, usize>,
    rule_violations: Vec<Value>,
    steps: Vec<Step>,
}
#[derive(Deserialize)]
struct Step {
    node: String,
    kind: String,
    verdict: String,
    into: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Suite {
    format: String,
    source_tree: String,
    permissions: Vec<String>,
    cases: Vec<Case>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    node: String,
    target: String,
    before: Option<Value>,
    input: Value,
    expected: Value,
}

fn run_case(m: &Manifest, c: &Case) -> Result<Value> {
    if let Some(key) = c.target.strip_prefix("settings.") {
        if !m.settings.iter().any(|s| s.key == key)
            || c.input
                .as_object()
                .is_none_or(|o| o.len() != 1 || !o.contains_key(key))
        {
            return Err(bad("Check exactly one declared setting"));
        }
        let empty = json!({});
        let current = c.before.as_ref().unwrap_or(&empty);
        if !current.is_object()
            || c.before.is_some() && settings::prepare(&m.settings, &empty, current).is_err()
        {
            return Err(bad("Invalid settings precondition"));
        }
        return Ok(match settings::prepare(&m.settings, current, &c.input) {
            Ok(raw) => {
                let saved: Value = serde_json::from_str(&raw)
                    .map_err(|_| bad("Invalid native settings result"))?;
                json!({"accepted":true,"visible":settings::visible(&m.settings,&saved)})
            }
            Err(_) => json!({"accepted":false}),
        });
    }
    let entity = c
        .target
        .strip_prefix("entities.")
        .and_then(|name| m.entities.iter().find(|e| e.name == name))
        .ok_or(bad("Unknown entity projection"))?;
    if entity.extends.is_some()
        || entity.public_read
        || entity
            .fields
            .iter()
            .any(|f| f.references.is_some() || f.translatable)
        || !m
            .actions
            .iter()
            .any(|a| a.handler == "save" && !a.public && a.entity.as_deref() == Some(&entity.name))
    {
        return Err(bad(
            "This case requires a managed private entity without external references",
        ));
    }
    if let Some(old) = &c.before {
        field_values::validate(entity, old)?;
    }
    let accepted = field_values::validate(entity, &c.input).is_ok()
        && lifecycle::change(entity, c.before.as_ref(), &c.input).is_ok();
    Ok(json!({"accepted":accepted}))
}

fn required(plan: &Translation, unresolved: &mut Vec<Value>) -> Result<BTreeSet<(String, String)>> {
    let mut keys = BTreeSet::new();
    let mut counts = BTreeMap::new();
    let mut targets = BTreeSet::new();
    for step in &plan.steps {
        if step.node.trim().is_empty() || !keys.insert(&step.node) {
            return Err(bad("Duplicate or empty translation node"));
        }
        *counts.entry(step.verdict.clone()).or_insert(0usize) += 1;
        if step.verdict != "auto" || step.into.trim().is_empty() {
            unresolved.push(json!({"node":step.node,"reason":step.verdict}));
            if step.verdict != "partial" || step.into.trim().is_empty() {
                continue;
            }
        }
        if step.kind == "app.meta" {
            continue;
        }
        for target in step.into.split(',').map(str::trim) {
            if step.kind == "config.card" && target.starts_with("settings.")
                || step.kind == "app.custom-entity" && target.starts_with("entities.")
            {
                targets.insert((step.node.clone(), target.to_owned()));
            } else {
                unresolved.push(json!({"node":step.node,"target":target,"reason":"unexecuted"}));
            }
        }
    }
    if counts != plan.summary || keys.is_empty() {
        return Err(bad("Translation summary mismatch"));
    }
    Ok(targets)
}

pub(super) fn compare(origin: Value, plan: Value, manifest: Value, cases: Value) -> Result<Value> {
    let lock = digest(&json!([
        "veyndo.comparison/1",
        origin,
        plan,
        manifest,
        cases
    ]));
    let source: Origin =
        serde_json::from_value(origin).map_err(|_| bad("Missing translator origin"))?;
    let plan: Translation = serde_json::from_value(plan).map_err(|_| bad("Invalid translation"))?;
    let m: Manifest = serde_json::from_value(manifest).map_err(|_| bad("Invalid package shape"))?;
    let mut suite: Suite =
        serde_json::from_value(cases).map_err(|_| bad("Invalid conformance file"))?;
    if suite.format != "veyndo.comparison/1"
        || source.tree != suite.source_tree
        || source.tree.len() != 64
        || !source.tree.bytes().all(|v| v.is_ascii_hexdigit())
        || m.id != plan.app
        || !matches!(
            (source.platform.as_str(), source.scope.as_str()),
            ("woocommerce" | "magento2", "settingsProjection")
                | (
                    "shopware-app" | "shopware-plugin",
                    "packageGraph" | "settingsProjection"
                )
        )
        || suite.cases.is_empty()
        || suite.cases.len() > 256
        || plan.steps.len() > 512
    {
        return Err(bad(
            "Different tree, platform or package, or unbounded comparison",
        ));
    }
    manifest_validation::validate(&m, &json!({}))?;
    let mut unresolved = vec![];
    if source.scope == "settingsProjection" {
        unresolved.push(json!({"reason":"sourceRuntimeOutsideProjection"}));
    }
    if m.runtime != "declarative" || !plan.rule_violations.is_empty() {
        unresolved.push(json!({"reason":"residualRuntimeOrRuleViolation"}));
    }
    let mut grants = m.permissions.clone();
    grants.sort();
    suite.permissions.sort();
    if grants != suite.permissions {
        unresolved.push(json!({"reason":"permissionDifference"}));
    }
    let (outcomes, matched) = evaluate(&m, &plan, suite.cases, &mut unresolved)?;
    Ok(
        json!({"format":"veyndo.comparison/1","lock":lock,"app":m.id,"sourceTree":source.tree,"platform":source.platform,
        "synthetic":source.synthetic,"scope":source.scope,"cases":outcomes,"casesMatch":matched,"unresolved":unresolved,
        "equivalence":"unverified","installationAllowed":false,"sourceRuntimeExecuted":false,"nativeManifestValidated":true}),
    )
}

fn evaluate(
    m: &Manifest,
    plan: &Translation,
    cases: Vec<Case>,
    unresolved: &mut Vec<Value>,
) -> Result<(Vec<Value>, bool)> {
    let targets = required(plan, unresolved)?;
    let mut seen = BTreeSet::new();
    let mut covered = BTreeMap::new();
    let mut outcomes = vec![];
    let mut matched = true;
    for c in cases {
        let target = (c.node.clone(), c.target.clone());
        if c.id.trim().is_empty() || !seen.insert(c.id.clone()) || !targets.contains(&target) {
            return Err(bad("Case does not identify a unique mapped target"));
        }
        let actual = run_case(m, &c)?;
        let pass = actual == c.expected;
        matched &= pass;
        if pass {
            let positive = actual.get("accepted") == Some(&Value::Bool(true));
            covered.entry(target).or_insert([false; 2])[usize::from(positive)] = true;
        }
        outcomes.push(
            json!({"id":c.id,"node":c.node,"target":c.target,"matches":pass,
            "actualDigest":digest(&actual),"expectedDigest":digest(&c.expected)}),
        );
    }
    for target in &targets {
        if covered.get(target) != Some(&[true, true]) {
            unresolved.push(json!({"node":target.0,"target":target.1,"reason":"missingPositiveOrNegativeMatch"}));
        }
    }
    for key in m
        .settings
        .iter()
        .map(|s| format!("settings.{}", s.key))
        .chain(m.entities.iter().map(|e| format!("entities.{}", e.name)))
    {
        if !targets.iter().any(|(_, v)| v == &key) {
            unresolved.push(json!({"target":key,"reason":"unmappedDeclaration"}));
        }
    }
    Ok((outcomes, matched))
}
