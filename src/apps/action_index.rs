//! Finds overlaps between installed packages, and between packages and native operations: the same port, shopper placement, cart hook, payment method, app route or call contract. A finding is a candidate for review, never an error, and names why and who.
use crate::capabilities::OPERATIONS;
use crate::project::Package;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use veyndo_app_model::manifest::{Manifest, value_digest};
use veyndo_app_model::{Action, Entity};
use veyndo_app_platform::domain::action_policy::readonly;
use veyndo_app_platform::domain::package_contract::tool_name;

/// Why two owners overlap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Reason {
    /// Two packages serve the same named interface; the port resolver would pick one.
    ProvidedPort,
    /// Two packages put the same view on the same place in the storefront.
    StorefrontPlacement,
    /// Two packages change the same step of the cart calculation, one after the other.
    CommerceHook,
    /// Two providers offer the same payment method.
    PaymentMethod,
    /// Two packages publish the same method and path below their own address.
    ApiRoute,
    /// Two package actions take and return the same data in the same way.
    CallContract,
    /// A package action takes and returns what a native operation already does.
    NativeOperation,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Participant {
    /// The module, such as `app.engraving` or `checkout`.
    pub(crate) module: String,
    /// What overlaps there: an operation, surface, hook, method, port or route.
    pub(crate) id: String,
    pub(crate) active: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Duplicate {
    pub(crate) reason: Reason,
    /// The shared name, or the fingerprint of the shared contract.
    pub(crate) subject: String,
    pub(crate) participants: Vec<Participant>,
}

/// Collects who shares a subject for one reason.
#[derive(Default)]
struct Overlaps(BTreeMap<(Reason, String), Vec<Participant>>);
impl Overlaps {
    fn add(&mut self, reason: Reason, subject: String, participant: Participant) {
        let shared = self.0.entry((reason, subject)).or_default();
        if !shared.contains(&participant) {
            shared.push(participant);
        }
    }
    /// Overlaps need two different owners; one package may reuse its own names.
    fn found(self) -> Vec<Duplicate> {
        self.0
            .into_iter()
            .filter(|(_, participants)| {
                participants
                    .iter()
                    .any(|p| p.module != participants[0].module)
            })
            .map(|((reason, subject), participants)| Duplicate {
                reason,
                subject,
                participants,
            })
            .collect()
    }
}

/// Texts for people do not change what a call accepts or returns.
fn normalized(schema: &Value) -> Value {
    match schema {
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .filter(|(key, value)| {
                    !(["title", "description", "examples", "$comment"].contains(&key.as_str())
                        && !value.is_object())
                })
                .map(|(key, value)| (key.clone(), normalized(value)))
                .collect::<Map<_, _>>(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(normalized).collect()),
        other => other.clone(),
    }
}
fn has_properties(schema: &Value) -> bool {
    schema
        .get("properties")
        .and_then(Value::as_object)
        .is_some_and(|properties| !properties.is_empty())
}
/// The data shape of a managed entity without its name, texts or display order.
fn shape(entity: &Entity) -> Value {
    let mut fields: Vec<_> = entity
        .fields
        .iter()
        .map(|f| json!([f.name, f.kind, f.required, f.translatable, f.core_reference]))
        .collect();
    fields.sort_by_key(Value::to_string);
    json!({"extends":entity.extends,"fields":fields})
}
/// What an action does as data: how it runs, what it takes and returns, and the records it works on. An action that says none of this has nothing to compare.
fn call_contract(m: &Manifest, action: &Action) -> Option<Value> {
    let entity = m
        .entities
        .iter()
        .find(|e| action.entity.as_deref() == Some(&e.name))
        .map(shape);
    let output = action.output_schema.as_ref().map(normalized);
    if entity.is_none()
        && !has_properties(&action.input_schema)
        && !output.as_ref().is_some_and(has_properties)
    {
        return None;
    }
    Some(
        json!({"handler":action.handler,"public":action.public,"readOnly":readonly(action),
        "input":normalized(&action.input_schema),"output":output,"entity":entity}),
    )
}
/// The comparable part of a native operation and of an app action beside it: reading or writing, with declared input and output.
fn exchange(reads: bool, input: &Value, output: Option<&Value>) -> Option<String> {
    let output = output.filter(|schema| has_properties(schema))?;
    has_properties(input).then(|| {
        value_digest(
            &json!({"readOnly":reads,"input":normalized(input),"output":normalized(output)}),
        )
    })
}

/// Every overlap among the installed packages of a shop and with the native operations of this build.
pub(crate) fn duplicates(packages: &[Package]) -> Vec<Duplicate> {
    let mut overlaps = Overlaps::default();
    let mut exchanges = BTreeMap::<String, Vec<Participant>>::new();
    for package in packages {
        let m = &package.manifest;
        let participant = |id: String| Participant {
            module: format!("app.{}", m.id),
            id,
            active: package.active,
        };
        for port in package.contract.iter().flat_map(|c| &c.provides) {
            overlaps.add(
                Reason::ProvidedPort,
                port.name.clone(),
                participant(format!("app.{}.{}", m.id, port.action)),
            );
        }
        let placements = m
            .surfaces
            .iter()
            .map(|s| (&s.location, &s.ui_path, &s.id))
            .chain(
                m.slots
                    .iter()
                    .map(|s| (&s.location, &s.component, &s.component)),
            );
        for (location, target, id) in placements.filter(|(l, _, _)| !l.starts_with("admin.")) {
            overlaps.add(
                Reason::StorefrontPlacement,
                format!("{location}:{target}"),
                participant(id.clone()),
            );
        }
        for hook in m.commerce_hooks.iter().flat_map(|c| &c.hooks) {
            overlaps.add(
                Reason::CommerceHook,
                hook.clone(),
                participant(hook.clone()),
            );
        }
        for method in m.payment_provider.iter().flat_map(|p| &p.methods) {
            overlaps.add(
                Reason::PaymentMethod,
                method.id.clone(),
                participant(method.id.clone()),
            );
        }
        for route in &m.api_routes {
            overlaps.add(
                Reason::ApiRoute,
                format!("{} {} {}", route.method, route.scope, route.path),
                participant(format!("app.{}.{}", m.id, route.action)),
            );
        }
        for action in &m.actions {
            let id = tool_name(m, action);
            if let Some(contract) = call_contract(m, action) {
                overlaps.add(
                    Reason::CallContract,
                    value_digest(&contract),
                    participant(id.clone()),
                );
            }
            let exchange = exchange(
                readonly(action),
                &action.input_schema,
                action.output_schema.as_ref(),
            );
            if let Some(exchange) = exchange {
                exchanges.entry(exchange).or_default().push(participant(id));
            }
        }
    }
    if !exchanges.is_empty() {
        for native in OPERATIONS.iter() {
            let exchange = exchange(
                !native.facts().writes,
                &native.input_schema(),
                native.output_schema(),
            );
            let Some(apps) = exchange.and_then(|key| exchanges.get(&key)) else {
                continue;
            };
            let owner = crate::project::module_of(native.name)
                .map(|(name, _)| name)
                .unwrap_or("host");
            overlaps.add(
                Reason::NativeOperation,
                native.name.into(),
                Participant {
                    module: owner.into(),
                    id: native.name.into(),
                    active: true,
                },
            );
            for app in apps {
                overlaps.add(Reason::NativeOperation, native.name.into(), app.clone());
            }
        }
    }
    overlaps.found()
}
