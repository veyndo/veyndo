//! Lower a localized product or order capability to the native manifest and tool contract.
use super::digest as hash;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_app_model::{
    declarations, lifecycle,
    manifest::{Manifest, canonical_digest},
};

type Text = BTreeMap<String, String>;
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Source {
    format: u8,
    id: String,
    version: String,
    name: Text,
    intent: Text,
    context: String,
    #[serde(default)]
    storefront: bool,
    #[serde(default)]
    agent_read: bool,
    #[serde(default)]
    fields: BTreeMap<String, Value>,
    #[serde(default)]
    workflow: Option<lifecycle::Workflow>,
    #[serde(default)]
    transitions: Vec<Example>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Example {
    before: Option<Value>,
    after: Value,
    allowed: bool,
}

pub(super) struct Reference;
impl declarations::ReferencePolicy for Reference {
    fn admitted(&self, product: bool, private: bool) -> bool {
        product || private
    }
}
pub(super) fn localized(t: &Text) -> bool {
    t.contains_key("en")
        && t.len() <= 100
        && t.iter()
            .all(|(k, v)| !k.is_empty() && k.len() <= 35 && !v.trim().is_empty() && v.len() <= 1000)
}
pub fn compile(source: &Value) -> Result<(Value, Value, Value), &'static str> {
    if source.get("format").and_then(Value::as_u64) == Some(2) {
        return super::workspace::compile(source);
    }
    let s: Source =
        serde_json::from_value(source.clone()).map_err(|_| "Invalid capability document")?;
    if s.format != 1
        || !declarations::identifier(&s.id)
        || s.id.len() < 2
        || semver::Version::parse(&s.version).is_err()
        || !localized(&s.name)
        || !localized(&s.intent)
        || s.transitions.len() > 64
    {
        return Err("Expected format 1, an app ID, semantic version and localized name and intent");
    }
    let template = match s.context.as_str() {
        "product" => include_str!("../../../extensions/apps/product-advisor/manifest.json"),
        "order" if !s.storefront => {
            include_str!("../../../extensions/apps/returns-workspace/manifest.json")
        }
        _ => return Err("Use product or private order context"),
    };
    let mut typed: Manifest =
        serde_json::from_str(template).map_err(|_| "Invalid built-in recipe")?;
    typed.id = s.id.clone();
    typed.version = s.version.clone();
    typed.name = s.name.into_iter().collect();
    let intent: std::collections::HashMap<_, _> = s.intent.into_iter().collect();
    typed.capability = Some(veyndo_app_model::business_capability::Contract {
        version: 1,
        intent: intent.clone(),
        assumptions: vec![],
        examples: vec![],
    });
    let intelligence = typed
        .intelligence
        .as_mut()
        .ok_or("Missing intelligence recipe")?;
    intelligence.description = intent.clone();
    typed
        .presentation
        .as_mut()
        .ok_or("Missing presentation")?
        .description = intent;
    let entity = typed.entities.first_mut().ok_or("Missing recipe entity")?;
    entity.label = typed.name.clone();
    entity.public_read = s.storefront;
    entity.fields.truncate(3);
    for (name, mut field) in s.fields {
        let record = field.as_object_mut().ok_or("Expected field declaration")?;
        if record.insert("name".into(), json!(name)).is_some()
            || record.contains_key("coreReference")
        {
            return Err("Additional fields cannot rebind the core object");
        }
        let field: veyndo_app_model::Field =
            serde_json::from_value(field).map_err(|_| "Invalid field")?;
        if !localized(
            &field
                .label
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        ) {
            return Err("Expected localized field label");
        }
        entity.fields.push(field);
    }
    entity.workflow = s.workflow;
    if !s.storefront {
        typed.surfaces.truncate(1);
        typed.views.truncate(1);
        typed.api_routes.clear();
        typed.permissions.retain(|p| p != "storefront.slot");
        typed.actions[0].public = false;
        if s.context == "product" {
            typed.actions[0].permission = Some("catalog.read".into());
        }
    }
    for view in &mut typed.views {
        view.blocks[0].title = typed.name.clone();
    }
    for surface in &mut typed.surfaces {
        surface.label = typed.name.clone();
    }
    if s.agent_read {
        typed.actions[0].mcp = Some(true);
        intelligence.tools = vec!["list_entries".into()];
    }
    let m = json!(typed);
    declarations::validate(&typed.entities, &Reference)
        .map_err(|_| "Invalid field, reference or workflow")?;
    if !s.transitions.is_empty() && typed.entities[0].workflow.is_none() {
        return Err("Transition examples need a workflow");
    }
    for example in &s.transitions {
        if !example.after.is_object()
            || example.before.as_ref().is_some_and(|v| !v.is_object())
            || lifecycle::change(&typed.entities[0], example.before.as_ref(), &example.after)
                .is_ok()
                != example.allowed
        {
            return Err("Workflow example failed");
        }
    }
    let contract = json!({"app":s.id,"version":s.version,"tools":{
        "list_entries":{"reversibility":{"kind":"reversible"},"risk":"low"},
        "save_entries":{"reversibility":{"kind":"irreversible"},"risk":"high"}
    }});
    let lock = json!({"compiler":1,"source":hash(source),"manifest":hash(&m),"contract":hash(&contract),
        "manifestDigest":canonical_digest(&typed),"examples":s.transitions.len()});
    Ok((m, contract, lock))
}
