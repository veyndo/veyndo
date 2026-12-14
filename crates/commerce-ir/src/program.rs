//! Compile a bounded dependency DAG against the caller's registry. Resolve only declared paths from this invocation.
use crate::digest;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_model::schema::validate_native;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Program {
    pub version: u8,
    pub scope: String,
    pub max_calls: usize,
    pub steps: Vec<Step>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expect: Vec<outcome::Expectation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub basis: Vec<basis::Basis>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub after: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<i64>,
    pub name: String,
    pub arguments: Value,
    #[serde(default)]
    pub bindings: Vec<Binding>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub from: usize,
    pub source: String,
    pub target: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contract {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    commitment: Option<String>,
    name: String,
    input_schema: Value,
    output_schema: Option<Value>,
    facts: Facts,
    cost: String,
    preconditions: Conditions,
    requires_approval: bool,
    read_only: bool,
    ports: Ports,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Facts {
    requires: Vec<String>,
    permissions: Vec<String>,
    effects: Vec<String>,
    conditions: Vec<String>,
    audience: String,
    risk: String,
    reversibility: Reversibility,
    writes: bool,
    data: Data,
}
#[derive(Deserialize, Serialize)]
struct Ports {
    inputs: BTreeMap<String, String>,
    outputs: BTreeMap<String, String>,
}
#[derive(Deserialize, Serialize)]
struct Reversibility {
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    by: Option<String>,
}
#[derive(Deserialize, Serialize)]
struct Data {
    pii: bool,
    money: bool,
    stock: bool,
    entities: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Conditions {
    explicit_approval: bool,
    idempotency_key: bool,
    expected_revision: bool,
}
/// Observed versions keyed by operation and object within one authenticated run.
pub type ReadVersions = BTreeMap<(String, String), i64>;

pub struct Plan {
    eligible: bool,
    program: Program,
    contracts: Vec<Contract>,
    pub report: Value,
}
impl Step {
    fn key(&self) -> &str {
        self.instance.as_deref().unwrap_or(&self.name)
    }
}
fn valid_instance(id: &str) -> bool {
    (2..=64).contains(&id.len())
        && id.starts_with('@')
        && id[1..]
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
fn wire<'a>(mut schema: &'a Value, path: &str, required: bool) -> Option<&'a str> {
    for key in path.strip_prefix('/')?.split('/') {
        if required && !schema.get("required")?.as_array()?.iter().any(|v| v == key) {
            return None;
        }
        schema = schema.get("properties")?.get(key)?;
    }
    schema.get("type")?.as_str()
}
fn bind(i: usize, steps: &[Step], contracts: &[Contract]) -> Result<(Value, Vec<Value>), String> {
    let step = &steps[i];
    let mut args = step.arguments.clone();
    if !args.is_object() {
        return Err("Expected object arguments".into());
    }
    let mut edges = Vec::new();
    let mut origins = BTreeMap::new();
    let ports = &contracts[i].ports;
    for edge in &step.bindings {
        if edge.from >= i {
            return Err("Bindings must reference earlier steps".into());
        }
        let origin = &contracts[edge.from].ports;
        let ty = ports
            .inputs
            .get(edge.target.as_str())
            .ok_or("Undeclared input port")?;
        if origin.outputs.get(edge.source.as_str()) != Some(ty) {
            return Err("Incompatible semantic types".into());
        }
        let domain = ty.split('.').next().unwrap();
        if origins
            .insert(domain, edge.from)
            .is_some_and(|prior| prior != edge.from)
        {
            return Err("Mixed resource identities or revisions".into());
        }
        if (edge.from + 1..i).any(|j| {
            let s = &steps[j];
            s.bindings.iter().any(|b| b.from == edge.from)
                && contracts[j]
                    .ports
                    .outputs
                    .values()
                    .any(|t| t.split('.').next() == Some(domain))
        }) {
            return Err("Superseded resource version".into());
        }
        let kind = wire(
            contracts[edge.from]
                .output_schema
                .as_ref()
                .ok_or("Missing output contract")?,
            &edge.source,
            true,
        )
        .ok_or("Result field is optional or missing")?;
        if Some(kind) != wire(&contracts[i].input_schema, &edge.target, false) {
            return Err("Incompatible wire types".into());
        }
        let key = edge.target.strip_prefix('/').ok_or("Invalid target")?;
        if key.is_empty() || key.contains(['/', '~']) || args.get(key).is_some() {
            return Err("Duplicate or literal binding".into());
        }
        args[key] = match kind {
            "integer" => json!(1),
            "string" => json!("bound"),
            _ => return Err("Unsupported scalar".into()),
        };
        edges.push(
            json!({"from":edge.from,"source":edge.source,"target":edge.target,"semantic":ty}),
        );
    }
    for (path, ty) in &ports.inputs {
        if origins.contains_key(ty.split('.').next().unwrap())
            && !step.bindings.iter().any(|b| b.target == *path)
        {
            return Err("Bind the entire resource from one producer".into());
        }
        if ty.ends_with(".credential") && !step.bindings.iter().any(|b| b.target == *path) {
            return Err("Credentials must come from the current program".into());
        }
    }
    validate_native(&contracts[i].input_schema, &args)
        .map_err(|_| "Invalid operation arguments")?;
    Ok((args, edges))
}

pub fn compile(
    document: Value,
    scope: &str,
    mut lookup: impl FnMut(&str) -> Option<Value>,
) -> Result<Plan, String> {
    if document.to_string().len() > 65536 {
        return Err("Program exceeds 64 KiB".into());
    }
    let program: Program = serde_json::from_value(document).map_err(|_| "Invalid program shape")?;
    if program.version != 1
        || program.scope != scope
        || scope.trim().is_empty()
        || !(1..=50).contains(&program.max_calls)
        || program.steps.is_empty()
        || program.steps.len() > program.max_calls
    {
        return Err("Invalid program version, scope or budget".into());
    }
    let mut contracts: Vec<Contract> = Vec::new();
    let mut nodes = Vec::new();
    let mut missing = BTreeSet::new();
    let mut permissions = BTreeSet::new();
    let mut effects = BTreeSet::new();
    let mut approvals = Vec::new();
    let mut keys = BTreeSet::new();
    for (i, step) in program.steps.iter().enumerate() {
        let op = lookup(&step.name).ok_or_else(|| format!("Step {i} is unavailable"))?;
        let op: Contract = serde_json::from_value(op)
            .map_err(|_| format!("Invalid operation contract at step {i}"))?;
        if op.name != step.name || !op.input_schema.is_object() || step.bindings.len() > 16 {
            return Err(format!("Invalid contract at step {i}"));
        }
        if step.name.starts_with('@')
            || step
                .instance
                .as_ref()
                .is_some_and(|id| !valid_instance(id) || !keys.insert(id))
        {
            return Err("Invalid or duplicate invocation identity".into());
        }
        if let Some(rev) = step.revision
            && (rev < 0
                || step.instance.is_none()
                || op
                    .output_schema
                    .as_ref()
                    .and_then(|schema| wire(schema, "/revision", true))
                    != Some("integer"))
        {
            return Err(
                "A pinned revision needs a named invocation with a required revision".into(),
            );
        }
        let facts = &op.facts;
        let mut dependencies = BTreeSet::new();
        let mut candidates = Vec::new();
        for (target, ty) in &op.ports.inputs {
            if step.arguments.pointer(target).is_some()
                || step.bindings.iter().any(|b| b.target == *target)
            {
                continue;
            }
            for (index, earlier) in contracts.iter().enumerate() {
                for (source, kind) in &earlier.ports.outputs {
                    if kind == ty
                        && earlier
                            .output_schema
                            .as_ref()
                            .and_then(|schema| wire(schema, source, true))
                            .is_some()
                    {
                        candidates.push(
                            json!({"from":index,"source":source,"target":target,"semantic":ty}),
                        );
                    }
                }
            }
        }
        if step.after.len() > 16 {
            return Err("Too many explicit prerequisites".into());
        }
        for prerequisite in &step.after {
            let index = program.steps[..i]
                .iter()
                .rposition(|prior| prior.key() == prerequisite)
                .ok_or("Missing prerequisite or invalid order")?;
            dependencies.insert(index);
        }
        for name in &facts.requires {
            if let Some(index) = program.steps[..i].iter().rposition(|s| s.name == *name) {
                dependencies.insert(index);
            } else {
                missing.insert(name.clone());
            }
        }
        permissions.extend(facts.permissions.iter().cloned());
        effects.extend(facts.effects.iter().cloned());
        if op.requires_approval
            || op.preconditions.explicit_approval
            || (facts.writes && op.input_schema.pointer("/properties/approve").is_some())
        {
            approvals.push(i);
        }
        dependencies.extend(step.bindings.iter().map(|b| b.from));
        contracts.push(op);
        let (_, edges) =
            bind(i, &program.steps, &contracts).map_err(|reason| format!("Step {i}: {reason}"))?;
        let op = &contracts[i];
        nodes.push(
            json!({"index":i,"name":step.name,"dependencies":dependencies,"bindings":edges,"candidates":candidates,
            "facts":op.facts,"cost":op.cost,"preconditions":op.preconditions}),
        );
        if let Some(id) = &step.instance {
            nodes[i]["instance"] = json!(id);
            nodes[i]["revision"] = json!(step.revision);
        }
    }
    basis::validate(&program.basis, scope)?;
    if program.basis.iter().any(|b| {
        program
            .steps
            .iter()
            .filter(|s| s.key() == b.operation)
            .count()
            != 1
    }) {
        return Err("Source must bind exactly one step".into());
    }
    outcome::validate(&program, &contracts)?;
    let digest = digest(&json!({"compiler":1,"program":program,"contracts":contracts}));
    let mut report = json!({"version":1,"scope":scope,"digest":digest,"steps":nodes,"maxCalls":program.max_calls,
        "unresolved":missing,"permissions":permissions,"effects":effects,"approvalSteps":approvals,"executed":false});
    if !program.basis.is_empty() {
        report
            .as_object_mut()
            .unwrap()
            .insert("basis".into(), json!(&program.basis));
    }
    if !program.expect.is_empty() {
        report
            .as_object_mut()
            .unwrap()
            .insert("expect".into(), json!(&program.expect));
    }
    Ok(Plan {
        eligible: missing.is_empty() && approvals.is_empty(),
        program,
        contracts,
        report,
    })
}

impl Plan {
    /// Only effect-free reads and reversible shopper cart changes. The host still checks rights on each call.
    pub fn sandbox_eligible(&self) -> bool {
        self.program.steps.len() <= 16
            && self.eligible
            && self
                .contracts
                .iter()
                .zip(&self.program.steps)
                .all(|(op, step)| {
                    let facts = &op.facts;
                    !step.name.starts_with("merchant.operations.")
                        && !step.name.starts_with("app.")
                        && facts.effects.is_empty()
                        && facts.conditions.is_empty()
                        && !facts.data.pii
                        && !facts.data.stock
                        && facts.risk == "low"
                        && facts.reversibility.kind == "reversible"
                        && ((op.read_only && !facts.writes)
                            || (facts.writes
                                && facts.audience == "shopper"
                                && facts.data.entities == ["cart"]
                                && op.output_schema.is_some()
                                && (step.arguments == json!({}) && step.name == "cart.create"
                                    || step.bindings.iter().any(|b| b.target == "/cartToken"))))
                })
    }
    /// Durable programs can only retain typed projections. Exclude opaque payloads
    /// and operations that might loop back into the worker or use a caller session.
    pub fn durable_eligible(&self) -> bool {
        self.sandbox_eligible()
            && self
                .contracts
                .iter()
                .zip(&self.program.steps)
                .all(|(op, step)| {
                    op.output_schema.is_some()
                        && match op.name.as_str() {
                            "cart.create" | "cart.replace" | "cart.quote" | "cart.offer" => true,
                            "offer.verify" => {
                                step.arguments == json!({}) && step.bindings.len() == 2
                            }
                            _ => {
                                op.read_only
                                    && !op.name.starts_with("merchant.run.")
                                    && step
                                        .arguments
                                        .as_object()
                                        .is_some_and(|args| args.keys().all(|k| k == "id"))
                            }
                        }
                })
    }

    pub fn writes(&self, index: usize) -> bool {
        self.contracts.get(index).is_none_or(|op| op.facts.writes)
    }
    pub fn cursor(&self) -> Cursor<'_> {
        Cursor {
            plan: self,
            results: Vec::new(),
            pending: false,
            observations: Vec::new(),
        }
    }
    pub fn contracts(&self) -> &[Contract] {
        &self.contracts
    }
}
pub struct Cursor<'a> {
    plan: &'a Plan,
    results: Vec<Value>,
    pending: bool,
    observations: Vec<outcome::Check>,
}
impl<'a> Cursor<'a> {
    pub fn next_call(&mut self, scope: &str) -> Result<Option<(&'a str, Value)>, String> {
        if self.pending || self.plan.program.scope != scope {
            return Err("Unresolved call or wrong scope".into());
        }
        let index = self.results.len();
        let Some(step) = self.plan.program.steps.get(index) else {
            return Ok(None);
        };
        let mut args = step.arguments.clone();
        for edge in &step.bindings {
            let value = self.results[edge.from]
                .pointer(&edge.source)
                .ok_or("Missing result")?;
            args[&edge.target[1..]] = value.clone();
        }
        validate_native(&self.plan.contracts[index].input_schema, &args)
            .map_err(|_| "Invalid resolved arguments")?;
        self.pending = true;
        Ok(Some((&step.name, args)))
    }
    /// The journal stores a sealed projection. Replayed steps re-enter accept
    /// with the same validators, including cart identity and offer verification.
    pub fn checkpoint(&self, value: &Value) -> Result<Value, String> {
        if !self.pending {
            return Err("No pending call".into());
        }
        let contract = &self.plan.contracts[self.results.len()];
        let schema = contract
            .output_schema
            .as_ref()
            .ok_or("Missing checkpoint schema")?;
        let mut projected = project(schema, value);
        if matches!(
            contract.name.as_str(),
            "cart.create" | "cart.replace" | "cart.quote"
        ) && let Some(items) = value.get("lineItems").and_then(Value::as_array)
        {
            let lines = Value::Array(
                items
                    .iter()
                    .map(|line| json!({"id":line.get("id"),"quantity":line.get("quantity")}))
                    .collect(),
            );
            projected
                .as_object_mut()
                .ok_or("Expected a cart")?
                .insert("lineItems".into(), lines);
        }
        Ok(projected)
    }

    pub fn accept(&mut self, value: Value) -> Result<(), String> {
        if !self.pending {
            return Err("No pending call".into());
        }
        let index = self.results.len();
        let contract = &self.plan.contracts[index];
        let mut retained = json!({});
        if let Some(schema) = contract.output_schema.as_ref() {
            let projected = project(schema, &value);
            validate_native(schema, &projected)
                .map_err(|_| "Invalid result. Reconcile before continuing")?;
            let step = &self.plan.program.steps[index];
            let out = &contract.ports;
            if let Some(id) = projected.get("id") {
                retained
                    .as_object_mut()
                    .unwrap()
                    .insert("id".into(), id.clone());
            }
            for key in out.outputs.keys() {
                let first = key.split('/').nth(1).ok_or("Invalid output port")?;
                retained[first] = projected[first].clone();
            }
            if step
                .revision
                .is_some_and(|r| projected.get("revision").and_then(Value::as_i64) != Some(r))
            {
                return Err("Observed revision differs from the reviewed revision".into());
            }
            if step.instance.is_some()
                && let Some(id) = step.arguments.get("id")
                && projected.get("id").is_some_and(|observed| observed != id)
            {
                return Err("Result changed the requested object".into());
            }
            verify_identity(step, &self.results, &projected)?;
            if step.name == "offer.verify"
                && projected.get("valid").and_then(Value::as_bool) != Some(true)
            {
                return Err("Offer verification failed".into());
            }
            self.observe(index, &projected);
        }
        self.results.push(retained);
        self.pending = false;
        Ok(())
    }
}
fn verify_identity(step: &Step, results: &[Value], value: &Value) -> Result<(), String> {
    let Some(edge) = step.bindings.first() else {
        return Ok(());
    };
    let prior = &results[edge.from];
    let previous = prior.get("cart").unwrap_or(prior);
    for key in ["id", "taskId"] {
        if let (Some(a), Some(b)) = (previous.get(key), value.get(key))
            && a != b
        {
            return Err("Result changed resource identity".into());
        }
    }
    if let (Some(a), Some(b)) = (
        previous.get("revision").and_then(Value::as_i64),
        value.get("revision").and_then(Value::as_i64),
    ) && b < a
    {
        return Err("Revision went backwards".into());
    }
    Ok(())
}
pub fn project(schema: &Value, value: &Value) -> Value {
    if schema.get("additionalProperties").and_then(Value::as_bool) == Some(true)
        && value.is_object()
        && let Some(props) = schema.get("properties").and_then(Value::as_object)
    {
        return Value::Object(
            props
                .iter()
                .filter_map(|(key, child)| value.get(key).map(|v| (key.clone(), project(child, v))))
                .collect(),
        );
    }
    if let (Some(items), Some(values)) = (schema.get("items"), value.as_array()) {
        return Value::Array(values.iter().map(|v| project(items, v)).collect());
    }
    value.clone()
}

impl Plan {
    /// A delegate may compare a required Boolean, integer or closed enum without
    /// exposing text, credentials, other return fields or opaque app payloads.
    pub fn observable(&self, field: &str, expected: &Value) -> bool {
        self.contracts
            .last()
            .is_some_and(|c| outcome::observable(c, field, expected))
    }
}
pub mod basis;
pub mod derive;
pub mod outcome;
