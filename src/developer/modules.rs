//! Native Rust modules in App Studio. A shop sees their contract, runs its contract test against the running server
//! and hands a coding task to a developer or coding agent. Work comes back as a descriptor, which installs nothing:
//! it counts as installed only while its hashes are the ones of the module this server was built with.
use super::agent_connection;
use crate::auth::{SecureRoutes, permit};
use crate::capabilities::operation;
use crate::foundation::App;
use crate::project::{self, native_report};
use crate::staging;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_app_platform::store::developer_modules::{self, Descriptor};
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad};
use veyndo_host::Module;
use veyndo_identity::route_policy;

const TASK: &str = include_str!("../../crates/cognition/prompts/native-module-task.v1.txt");
/// Gaps the contract report names that are no failure of the running module.
const REMARKS: [&str; 2] = [
    "missing_executable_examples",
    "operation_without_transition",
];

fn running(name: &str) -> Result<&'static Module> {
    project::compiled_catalog().get(name).ok_or(Error(
        StatusCode::NOT_FOUND,
        "Native module not found".into(),
    ))
}

/// Whether a descriptor describes the module this server runs.
fn installed(name: &str, source: &str, contract: &str) -> bool {
    project::compiled_catalog()
        .get(name)
        .is_some_and(|m| m.source_hash == source && m.contract_hash == contract)
}

/// One module of the running server, short enough for a list.
fn summary(name: &str, module: &Module) -> Value {
    json!({"name":name,"id":module.id,"version":module.version,"contractHash":module.contract_hash,
        "sourceHash":module.source_hash,"title":module.capability.as_ref().map(|c|&c.title),
        "operations":module.operations.len(),"routes":module.routes.len(),"tables":module.tables.len(),
        "ports":module.ports.len()})
}

/// A stored descriptor with the state the running server gives it.
fn described(d: &Descriptor) -> Value {
    let state = if installed(&d.module, &d.source_sha256, &d.contract_digest) {
        "installed"
    } else {
        "not_installed"
    };
    json!({"module":d.module,"state":state,"sourceHash":d.source_sha256,"contractHash":d.contract_digest,
        "createdBy":d.created_by,"createdAt":d.created_at,"descriptor":d.descriptor})
}

async fn list(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    permit(&h, "developer.read")?;
    let t = staging::live(&a, &h).await?;
    let mut tx = a.core.db.begin().await?;
    let descriptors = developer_modules::list(&mut tx, &t).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "modules": project::compiled_catalog().iter().map(|(name, m)| summary(name, m)).collect::<Vec<_>>(),
        "descriptors": descriptors.iter().map(described).collect::<Vec<_>>(),
    })))
}

async fn show(
    State(a): State<App>,
    h: RequestContext,
    Path(name): Path<String>,
) -> Result<Json<Value>> {
    permit(&h, "developer.read")?;
    let t = staging::live(&a, &h).await?;
    let module = running(&name)?;
    let report = native_report(&name, module, project::module_for_shop(&t, &name));
    Ok(Json(
        json!({"name":name,"module":module,"contracts":report.contracts,"gaps":report.unmapped_gaps}),
    ))
}

/// One observed fact of the contract test.
#[derive(Debug, PartialEq, Eq, Serialize)]
struct Observed {
    check: &'static str,
    subject: String,
    passed: bool,
    detail: String,
}
fn observed(check: &'static str, subject: &str, problem: Option<&str>) -> Observed {
    Observed {
        check,
        subject: subject.to_owned(),
        passed: problem.is_none(),
        detail: problem.unwrap_or_default().to_owned(),
    }
}

/// Only merchant addresses are registered with a permission; storefront and protocol addresses are public.
fn merchant_route(id: &str) -> bool {
    id.split_once(' ')
        .is_none_or(|(_, path)| path.starts_with("/api/"))
}

/// Compares the declared operations, merchant routes and capability with what this process serves.
fn served(
    name: &str,
    module: &Module,
    active: bool,
    route: impl Fn(&str, &str) -> bool,
) -> Vec<Observed> {
    let mut found = vec![];
    for (id, declared) in &module.operations {
        let problem = match operation(id) {
            None => Some("not served"),
            Some(op)
                if !op.matches_contract(
                    &declared.permissions,
                    &declared.requires,
                    declared.has_output,
                    declared.requires_approval,
                    &declared.schema_hash,
                ) =>
            {
                Some("served with other permissions, prerequisites, approval or schema")
            }
            Some(_) => None,
        };
        found.push(observed("operation", id, problem));
    }
    for id in module.routes.iter().filter(|id| merchant_route(id)) {
        let known = id
            .split_once(' ')
            .is_some_and(|(method, path)| route(path, method));
        found.push(observed(
            "route",
            id,
            (!known).then_some("not registered with a permission"),
        ));
    }
    if module.capability.is_some() {
        let failures: Vec<_> = native_report(name, module, active)
            .unmapped_gaps
            .into_iter()
            .filter(|gap| !REMARKS.iter().any(|remark| gap.starts_with(remark)))
            .collect();
        let problem = failures.join(", ");
        found.push(observed(
            "capability",
            &module.id,
            (!problem.is_empty()).then_some(problem.as_str()),
        ));
    }
    found
}

/// Runs the contract of a module against the running server and its database.
async fn test(
    State(a): State<App>,
    h: RequestContext,
    Path(name): Path<String>,
) -> Result<Json<Value>> {
    permit(&h, "developer.read")?;
    let t = staging::live(&a, &h).await?;
    let module = running(&name)?;
    let mut found = served(
        &name,
        module,
        project::module_for_shop(&t, &name),
        |path, method| route_policy::lookup(path, method).is_some(),
    );
    let present: BTreeMap<String, bool> = developer_modules::tables(&a.core.db, &module.tables)
        .await?
        .into_iter()
        .collect();
    for table in &module.tables {
        let problem = match present.get(table) {
            None => Some("missing in the database"),
            Some(false) => Some("has a tenant column without forced row security"),
            Some(true) => None,
        };
        found.push(observed("table", table, problem));
    }
    Ok(Json(
        json!({"module":name,"contractHash":module.contract_hash,"sourceHash":module.source_hash,
        "passed":found.iter().all(|o| o.passed),"observed":found,
        "notObserved":module.routes.iter().filter(|id| !merchant_route(id)).collect::<Vec<_>>()}),
    ))
}

/// A task for a developer or coding agent who works on the source of this server.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Assignment {
    prompt: String,
    #[serde(default)]
    agent: Option<String>,
}

async fn task(
    State(a): State<App>,
    h: RequestContext,
    Path(name): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    permit(&h, "developer.manage")?;
    let t = staging::live(&a, &h).await?;
    let module = running(&name)?;
    let assignment: Assignment =
        serde_json::from_value(v).map_err(|_| bad("A module task needs a prompt"))?;
    let prompt = assignment.prompt.trim();
    if prompt.is_empty() || prompt.len() > 8000 {
        return Err(bad("Prompt required, maximum 8000 bytes"));
    }
    let suites = if module.tests.is_empty() {
        "none declared; add one".to_owned()
    } else {
        module.tests.join(", ")
    };
    let text = TASK
        .replace("{module}", &name)
        .replace("{source}", &module.source_hash)
        .replace("{suites}", &suites)
        .replace("{prompt}", prompt);
    Ok(Json(
        json!({"task":text,"module":name,"contract":module,"agent":assignment.agent,
        "source":format!("components/{name}"),"suites":module.tests,
        "mcpEndpoint":"/mcp","mcpConfig":agent_connection::configuration(&t)?,
        "handIn":{"method":"POST","path":"/api/developer/modules","body":"{\"module\": name, \"descriptor\": its entry in src/project/catalog.json}"},
        "credentials":"Use your personal merchant session. Export does not include credentials."}),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HandedIn {
    module: String,
    descriptor: Value,
}

/// Accepts a descriptor in the exact shape of the module catalogue.
fn admitted(v: Value) -> Result<(String, Module, Value)> {
    let input: HandedIn = serde_json::from_value(v)
        .map_err(|_| bad("A module name and its catalogue entry are required"))?;
    let module: Module = serde_json::from_value(input.descriptor.clone())
        .map_err(|e| bad(format!("This is no entry of the module catalogue: {e}")))?;
    let hash = |v: &str| v.len() == 64 && v.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let name = !input.module.is_empty()
        && input.module.len() <= 60
        && input
            .module
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if !name
        || module.package.is_some()
        || !hash(&module.source_hash)
        || !hash(&module.contract_hash)
        || semver::Version::parse(&module.version).is_err()
        || input.descriptor.to_string().len() > 256 * 1024
    {
        return Err(bad(
            "A native module needs its name, version and both hashes from the module catalogue",
        ));
    }
    Ok((input.module, module, input.descriptor))
}

async fn hand_in(
    State(a): State<App>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    permit(&h, "developer.manage")?;
    let t = staging::live(&a, &h).await?;
    let (name, module, descriptor) = admitted(v)?;
    let stored = Descriptor {
        module: name,
        source_sha256: module.source_hash,
        contract_digest: module.contract_hash,
        descriptor,
        created_by: h
            .principal
            .user
            .clone()
            .unwrap_or_else(|| "credential".into()),
        created_at: String::new(),
    };
    let mut tx = a.core.db.begin().await?;
    developer_modules::store(&mut tx, &t, &stored).await?;
    let all = developer_modules::list(&mut tx, &t).await?;
    tx.commit().await?;
    let found = all
        .iter()
        .find(|d| d.module == stored.module && d.source_sha256 == stored.source_sha256)
        .map(described);
    Ok(Json(json!(found)))
}

pub(super) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/developer/modules",
            &[("GET", "developer.read"), ("POST", "developer.manage")],
            get(list)
                .post(hand_in)
                .layer(axum::extract::DefaultBodyLimit::max(512 * 1024)),
        )
        .secure_route(
            "/api/developer/modules/{name}",
            &[("GET", "developer.read")],
            get(show),
        )
        .secure_route(
            "/api/developer/modules/{name}/test",
            &[("POST", "developer.read")],
            post(test),
        )
        .secure_route(
            "/api/developer/modules/{name}/task",
            &[("POST", "developer.manage")],
            post(task),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_running_module_meets_its_declared_operations_and_capability() {
        for (name, module) in project::compiled_catalog() {
            let wrong: Vec<_> = served(name, module, true, |_, _| true)
                .into_iter()
                .filter(|o| !o.passed)
                .collect();
            assert_eq!(wrong, [], "{name}");
        }
    }

    #[test]
    fn a_changed_contract_is_observed() {
        let mut module = running("shipping").unwrap().clone();
        let split = module
            .operations
            .get_mut("merchant.delivery.split")
            .unwrap();
        split.permissions.pop();
        module.routes.push("GET /api/nowhere".into());
        module.operations.insert(
            "merchant.delivery.vanish".into(),
            running("shipping").unwrap().operations["merchant.delivery.split"].clone(),
        );
        let wrong: Vec<_> = served("shipping", &module, true, |path, _| path != "/api/nowhere")
            .into_iter()
            .filter(|o| !o.passed)
            .map(|o| o.subject)
            .collect();
        assert_eq!(
            wrong,
            [
                "merchant.delivery.split",
                "merchant.delivery.vanish",
                "GET /api/nowhere"
            ]
        );
    }

    #[test]
    fn a_descriptor_with_other_hashes_is_not_installed() {
        let module = running("shipping").unwrap();
        let entry = json!(module);
        let (name, read, _) = admitted(json!({"module":"shipping","descriptor":entry})).unwrap();
        assert!(installed(&name, &read.source_hash, &read.contract_hash));
        assert!(!installed(&name, &"0".repeat(64), &read.contract_hash));
        assert!(!installed(&name, &read.source_hash, &"0".repeat(64)));
        assert!(!installed(
            "robotics",
            &read.source_hash,
            &read.contract_hash
        ));
        for (field, value) in [
            ("sourceHash", json!("x")),
            ("version", json!("one")),
            ("extra", json!(1)),
        ] {
            let mut wrong = entry.clone();
            wrong[field] = value;
            assert!(
                admitted(json!({"module":"shipping","descriptor":wrong})).is_err(),
                "{field}"
            );
        }
        assert!(admitted(json!({"module":"../x","descriptor":entry})).is_err());
    }
}
