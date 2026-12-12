//! Lower related private business entities to native workspaces, routes, managed actions and planner facts.
use super::digest;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_model::{
    Entity, declarations, lifecycle,
    manifest::{Manifest, canonical_digest},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Workspace {
    format: u8,
    id: String,
    version: String,
    name: BTreeMap<String, String>,
    intent: BTreeMap<String, String>,
    read_permission: String,
    write_permission: String,
    entities: Vec<Entity>,
    #[serde(default)]
    agent_reads: BTreeSet<String>,
    #[serde(default)]
    transitions: Vec<Case>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    entity: String,
    before: Option<Value>,
    after: Value,
    allowed: bool,
}

fn view(entity: &Entity, list: &str, save: &str) -> Value {
    let id = &entity.name;
    json!({"id":id,"layout":"form","blocks":[
        {"id":"records","kind":"table","title":entity.label,"entity":id,"readAction":list,
            "geometry":{"x":0,"y":0,"w":6,"h":10}},
        {"id":"editor","kind":"form","title":entity.label,"entity":id,"readAction":list,"writeAction":save,
            "geometry":{"x":6,"y":0,"w":6,"h":10}},
        {"id":"save","kind":"button","title":{"en":"Save","de":"Speichern","fr":"Enregistrer","es":"Guardar"},
            "geometry":{"x":6,"y":10,"w":6,"h":2},"handlers":{"click":[{"op":"validate","target":"editor"},
                {"op":"call","action":save,"input":{"kind":"record","block":"editor"}},{"op":"refresh","target":"records"}]}}
    ]})
}
pub(super) fn compile(source: &Value) -> Result<(Value, Value, Value), &'static str> {
    for_language(source, "en")
}
/// An inferred workspace keeps the source language instead of inventing translations.
pub(super) fn for_language(
    source: &Value,
    language: &str,
) -> Result<(Value, Value, Value), &'static str> {
    let localized = |text: &BTreeMap<String, String>| {
        text.contains_key(language)
            && text.len() <= 100
            && text.iter().all(|(k, v)| {
                !k.is_empty() && k.len() <= 35 && !v.trim().is_empty() && v.len() <= 1000
            })
    };
    let s: Workspace =
        serde_json::from_value(source.clone()).map_err(|_| "Invalid workspace declaration")?;
    if s.format != 2
        || !declarations::identifier(&s.id)
        || s.entities.is_empty()
        || s.transitions.len() > 64
        || !localized(&s.name)
        || !localized(&s.intent)
        || s.agent_reads
            .iter()
            .any(|id| !s.entities.iter().any(|e| e.name == *id))
        || !matches!(
            (s.read_permission.as_str(), s.write_permission.as_str()),
            ("catalog.read", "catalog.write")
                | ("orders.read", "orders.write")
                | ("b2b.read", "b2b.manage")
        )
    {
        return Err("Invalid workspace, agent exposure or permission pair");
    }
    declarations::validate(&s.entities, &super::capability::Reference)
        .map_err(|_| "Invalid entity, reference or workflow")?;
    for case in &s.transitions {
        let entity = s
            .entities
            .iter()
            .find(|e| e.name == case.entity)
            .ok_or("Unknown workflow entity")?;
        if entity.workflow.is_none()
            || !case.after.is_object()
            || case.before.as_ref().is_some_and(|v| !v.is_object())
            || lifecycle::change(entity, case.before.as_ref(), &case.after).is_ok() != case.allowed
        {
            return Err("Workflow example failed");
        }
    }
    let mut actions = vec![];
    let mut views = vec![];
    let mut surfaces = vec![];
    let mut facts = BTreeMap::new();
    let mut tools = vec![];
    for e in &s.entities {
        if e.public_read
            || e.extends.is_some()
            || e.name.len() > 26
            || e.label.is_empty()
            || e.fields.iter().any(|f| f.core_reference.is_some())
        {
            return Err("Private workspaces require named app entities with local references");
        }
        let list = format!("list_{}", e.name);
        let save = format!("save_{}", e.name);
        let agent = s.agent_reads.contains(&e.name);
        if agent {
            tools.push(list.clone())
        }
        actions.push(json!({"name":list,"entity":e.name,"handler":"list","description":format!("List {}",e.name),
            "permission":s.read_permission,"readOnly":true,"mcp":agent,"inputSchema":{"type":"object","properties":{
                "limit":{"type":"integer"},"after":{"type":"string"},"filter":{"type":"object"}},"additionalProperties":false}}));
        actions.push(json!({"name":save,"entity":e.name,"handler":"save","description":format!("Save {}",e.name),
            "permission":s.write_permission,"requiredPermissions":[s.read_permission],"mcp":false,"inputSchema":{"type":"object","properties":{
                "id":{"type":"string"},"revision":{"type":"integer"},"fields":{"type":"object"}},"required":["id","fields"],"additionalProperties":false}}));
        views.push(view(e, &list, &save));
        surfaces.push(json!({"id":e.name,"location":"admin.navigation","label":e.label,"uiPath":format!("native/{}",e.name),
            "actions":[list,save],"permission":s.read_permission}));
        let data = json!({"entities":[],"pii":true,"money":e.fields.iter().any(|f|f.kind=="money"),"stock":false});
        facts.insert(
            list,
            json!({"reversibility":{"kind":"reversible"},"risk":"medium","data":data}),
        );
        facts.insert(
            save,
            json!({"reversibility":{"kind":"irreversible"},"risk":"high","data":data}),
        );
    }
    let manifest = json!({"id":s.id,"version":s.version,"coreApi":"1","runtime":"declarative","name":s.name,
        "category":"operations","permissions":["data.read","data.write","admin.slot"],
        "entities":s.entities,"actions":actions,"views":views,"surfaces":surfaces,
        "intelligence":{"description":s.intent,"tools":tools,"entities":[]},"capability":{"version":1,"intent":s.intent}});
    let typed: Manifest =
        serde_json::from_value(manifest.clone()).map_err(|_| "Invalid generated workspace")?;
    let contract = json!({"app":s.id,"version":s.version,"tools":facts});
    let lock = json!({"compiler":1,"source":digest(source),"manifest":digest(&manifest),"contract":digest(&contract),
        "manifestDigest":canonical_digest(&typed),"examples":s.transitions.len()});
    Ok((manifest, contract, lock))
}
