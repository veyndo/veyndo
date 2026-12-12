//! Resolve a merchant's capability request against admitted operations and active
//! app ports. Only missing modules are proposed. This layer has no write access.
mod admission;
pub(super) mod artifact;
use super::registry;
pub(super) use admission::invoke;
use artifact::{Artifact, Bundle};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_model::{lifecycle, manifest::Manifest};
use veyndo_app_platform::domain::{
    action_admission, field_values, manifest_validation,
    package_contract::{self, Contract},
    port_wiring::{self, Installed},
};
use veyndo_commerce_ir::{digest, examples::Module};
use veyndo_core::{RequestContext, Result, bad};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    format: u8,
    goal: String,
    #[serde(default)]
    operations: Vec<String>,
    #[serde(default)]
    unresolved: Vec<String>,
    modules: Vec<Module>,
    checks: Vec<Check>,
    #[serde(default)]
    mirror: Vec<Bundle>,
    ticket: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    port: String,
    before: Option<Value>,
    after: Value,
    allowed: bool,
}

fn request(document: &Value) -> Result<Request> {
    let req: Request =
        serde_json::from_value(document.clone()).map_err(|_| bad("Invalid capability request"))?;
    if req.format != 4
        || req.goal.trim().is_empty()
        || req.goal.len() > 2000
        || req.unresolved.len() > 32
        || req.modules.len() > 8
        || req.operations.len() > 32
        || req.mirror.len() > 12
        || req.checks.len() > 128
        || req.modules.is_empty() && req.operations.is_empty() && req.unresolved.is_empty()
        || document.to_string().len() > 262144
    {
        return Err(bad(
            "Expected a goal, at most 8 modules, 32 operations, 128 checks and 12 mirror packages within 256 KiB",
        ));
    }
    let mut ids = BTreeSet::new();
    let mut ports = BTreeSet::new();
    for m in &req.modules {
        if !ids.insert(&m.id) || !ports.insert(&m.port) {
            return Err(bad("Duplicate module ID or port"));
        }
    }
    if req.checks.iter().any(|c| !ports.contains(&c.port)) {
        return Err(bad("Check has no corresponding module"));
    }
    Ok(req)
}

type Catalogue = BTreeMap<String, Contract>;

/// Use the same resolver used on actual app-to-app calls and at install time.
/// A package can only depend on a provider installed earlier in the transaction.
fn order(
    active: &Catalogue,
    candidates: &BTreeMap<String, Artifact>,
    gaps: &mut Vec<Value>,
) -> (Vec<String>, Vec<Value>) {
    let mut orders = vec![];
    let mut bindings = vec![];
    let mut installed: Vec<_> = active
        .iter()
        .map(|(app, contract)| Installed { app, contract })
        .collect();
    let prior = installed.clone();
    let mut pending = BTreeSet::from_iter(candidates.keys());
    while !pending.is_empty() {
        let Some(id) = pending
            .iter()
            .find(|id| port_wiring::admit(id, &candidates[**id].contract, &installed).is_ok())
            .copied()
        else {
            for id in pending {
                gaps.push(json!({"kind":"missingIncompatibleOrCyclicDependency","app":id,"requires":candidates[id].contract.consumes}));
            }
            break;
        };
        pending.remove(id);
        orders.push(id.clone());
        installed.push(Installed {
            app: id,
            contract: &candidates[id].contract,
        });
    }
    // A later provider can change which compatible version wins. Pin final wiring.
    for consumer in &installed {
        for need in &consumer.contract.consumes {
            if let Some((provider, p)) = port_wiring::resolve(consumer.app, need, &installed) {
                if active.contains_key(consumer.app) {
                    if port_wiring::resolve(consumer.app, need, &prior).map(|p| p.0)
                        != Some(provider)
                    {
                        gaps.push(json!({"kind":"existingBindingWouldChange","consumer":consumer.app,"port":need.name}));
                    }
                    continue;
                }
                bindings.push(json!({"consumer":consumer.app,"provider":provider,"port":p.name,"version":p.version,
                    "action":p.action,"schema":digest(&json!([p.input_schema,p.output_schema]))}));
            }
        }
    }
    (orders, bindings)
}

/// Both sides of a negative case must be valid records. An invalid shape must
/// not count as a successful negative lifecycle test.
fn evaluate(
    module: &Module,
    manifest: &Manifest,
    checks: &[Check],
    gaps: &mut Vec<Value>,
) -> Result<Vec<Value>> {
    let e = manifest
        .entities
        .iter()
        .find(|e| e.name == module.entity)
        .ok_or(bad("Missing workspace entity"))?;
    let valid = |row: &Value| field_values::validate(e, row).is_ok();
    for trace in &module.traces {
        let mut previous = None;
        for row in trace {
            if !valid(row) || lifecycle::change(e, previous, row).is_err() {
                return Err(bad("Invalid positive trace"));
            }
            previous = Some(row);
        }
    }
    let mut outcomes = vec![];
    let mut covered = [false; 2];
    for (i, c) in checks
        .iter()
        .enumerate()
        .filter(|(_, c)| c.port == module.port)
    {
        let shape = valid(&c.after) && c.before.as_ref().is_none_or(valid);
        let copied = module
            .traces
            .iter()
            .flatten()
            .any(|row| row == &c.after || Some(row) == c.before.as_ref());
        let actual = shape.then(|| lifecycle::change(e, c.before.as_ref(), &c.after).is_ok());
        let passed = actual == Some(c.allowed) && !copied;
        if passed {
            if !c.allowed
                || c.before
                    .as_ref()
                    .is_some_and(|b| b.get(&module.state) != c.after.get(&module.state))
            {
                covered[usize::from(c.allowed)] = true;
            }
        } else {
            gaps.push(json!({"kind":"acceptanceFailed","port":module.port,"index":i}));
        }
        outcomes.push(json!({"index":i,"expected":c.allowed,"actual":actual,"validRecords":shape,"overlapsTrace":copied,"passed":passed}));
    }
    if covered != [true, true] {
        gaps.push(
            json!({"kind":"independentPositiveAndNegativeChecksRequired","port":module.port}),
        );
    }
    Ok(outcomes)
}

struct Plan {
    report: Value,
    artifacts: BTreeMap<String, Artifact>,
    order: Vec<String>,
    ready: bool,
    review: String,
}
struct Context<'a> {
    keys: &'a Value,
    active: &'a Catalogue,
    registered: &'a BTreeMap<String, Value>,
    target: Value,
    actor: Option<&'a RequestContext>,
    tools: BTreeMap<String, Value>,
}
fn inventory(req: &Request, ctx: &Context<'_>, gaps: &mut Vec<Value>) -> Vec<Value> {
    req.operations
        .iter()
        .map(|name| {
            if let Some(op) =
                registry::find(name).filter(|op| ctx.actor.is_none_or(|h| op.admitted_now(h)))
            {
                return json!({"operation":name,"origin":"native","contract":op.plan()});
            }
            if let Some(tool) = ctx.tools.get(name) {
                return json!({"operation":name,"origin":"installed","contract":tool});
            }
            gaps.push(json!({"kind":"operationUnavailable","operation":name}));
            json!({"operation":name,"origin":"unavailable"})
        })
        .collect()
}

fn candidates(
    req: &Request,
    ctx: &Context<'_>,
    gaps: &mut Vec<Value>,
) -> Result<(BTreeMap<String, Artifact>, Vec<Value>)> {
    let mut available = BTreeMap::new();
    for entry in &req.mirror {
        let artifact = entry.verify(ctx.keys)?;
        let id = (
            artifact.manifest.id.clone(),
            artifact.manifest.version.clone(),
        );
        if available.insert(id, artifact).is_some() {
            return Err(bad("Duplicate version in mirror"));
        }
    }
    let mut results = vec![];
    let mut built = BTreeMap::new();
    for m in &req.modules {
        let installed = ctx.active.iter().find(|(_, c)| {
            c.provides
                .iter()
                .any(|p| p.name == m.port && p.version == m.version)
        });
        if let Some((id, c)) = installed {
            let manifest: Manifest = serde_json::from_value(
                ctx.registered
                    .get(id)
                    .ok_or(bad("Missing active provider"))?
                    .clone(),
            )
            .map_err(|_| bad("Invalid provider"))?;
            manifest_validation::validate(&manifest, ctx.keys)?;
            package_contract::validate(&manifest, c, ctx.keys)?;
            let requested = Artifact::build(m)?;
            let compatible = c.provides.iter().any(|p| {
                requested.contract.provides.contains(p)
                    && manifest.actions.iter().any(|a| {
                        a.name == p.action
                            && !a.public
                            && a.entity.as_deref() == Some(m.entity.as_str())
                            && a.handler == "list"
                            && ctx.actor.is_none_or(|h| action_admission::authorized(h, a))
                    })
            });
            if !compatible || !m.consumes.is_empty() && c.consumes != requested.contract.consumes {
                gaps.push(json!({"kind":"incompatibleProvider","port":m.port}));
                continue;
            }
            let checks = evaluate(m, &manifest, &req.checks, gaps)?;
            results.push(
                json!({"id":id,"port":m.port,"version":m.version,"origin":{"kind":"installed"},
                "contractDigest":package_contract::digest(c),"checks":checks,"effects":[]}),
            );
            continue;
        }
        if ctx.registered.contains_key(&m.id) {
            gaps.push(json!({"kind":"explicitUpgradeRequired","app":m.id}));
            continue;
        }
        let candidate = if let Some(found) = available.remove(&(m.id.clone(), m.version.clone())) {
            let requested = Artifact::build(m)?;
            let mut unsigned = found.contract.clone();
            unsigned.signature = None;
            if found.source != requested.source || unsigned != requested.contract {
                return Err(bad(
                    "Registry package differs from the requested workspace or authority",
                ));
            }
            found
        } else {
            Artifact::build(m)?
        };
        let checks = evaluate(m, &candidate.manifest, &req.checks, gaps)?;
        if let Some(locale) = ctx.target.get("locale").and_then(Value::as_str)
            && locale != m.locale
        {
            gaps.push(json!({"kind":"languageMismatch","app":m.id,"expected":locale}));
        }
        results.push(json!({"id":m.id,"version":m.version,"port":m.port,"origin":candidate.origin,
            "checks":checks,"workspace":candidate.source,"manifest":candidate.manifest,
            "contract":candidate.contract,"example":{"action":format!("save_{}",m.entity),
                "arguments":{"id":"example","revision":0,"fields":m.traces.first().and_then(|r|r.first())}},
            "migration":"createOnly","effects":["createPrivateWorkspace","installPackage"]}));
        built.insert(m.id.clone(), candidate);
    }
    Ok((built, results))
}

fn compile(document: &Value, req: &Request, ctx: &Context<'_>) -> Result<Plan> {
    let acceptance = digest(
        document
            .get("checks")
            .ok_or(bad("Missing acceptance cases"))?,
    );
    let mut input = document.clone();
    input
        .as_object_mut()
        .ok_or(bad("Expected document"))?
        .remove("ticket");
    let mut gaps = req
        .unresolved
        .iter()
        .map(|message| json!({"kind":"unresolved","message":message}))
        .collect::<Vec<_>>();
    let operations = inventory(req, ctx, &mut gaps);
    let (artifacts, modules) = candidates(req, ctx, &mut gaps)?;
    let (order, bindings) = order(ctx.active, &artifacts, &mut gaps);
    let permissions = artifacts
        .values()
        .flat_map(|a| a.manifest.permissions.iter())
        .collect::<BTreeSet<_>>();
    let ready = gaps.is_empty() && !order.is_empty();
    let lock = json!({"compiler":"veyndo.examples/1","source":digest(&input),"acceptance":acceptance,
        "installed":digest(&json!(ctx.active)),"operations":digest(&json!(operations)),"modules":digest(&json!(modules)),
        "bindings":bindings,"order":order});
    let review = digest(&json!([
        "extension.review.v1",
        ctx.target,
        lock,
        permissions,
        gaps
    ]));
    let report = json!({"format":4,"goal":req.goal,"target":ctx.target,"operations":operations,"modules":modules,
        "permissions":permissions,"gaps":gaps,"lock":lock,"reviewDigest":review,"ready":ready,"installed":false,"published":false});
    Ok(Plan {
        report,
        artifacts,
        order,
        ready,
        review,
    })
}

pub(crate) fn offline(source: &Value, keys: &Value) -> Result<Value> {
    let request = request(source)?;
    let ctx = Context {
        keys,
        active: &Catalogue::new(),
        registered: &BTreeMap::new(),
        target: json!({"offline":true,"admissionChecked":false}),
        actor: None,
        tools: BTreeMap::new(),
    };
    Ok(compile(source, &request, &ctx)?.report)
}
#[cfg(test)]
mod planner_tests;
