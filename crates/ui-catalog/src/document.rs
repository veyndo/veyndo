//! Reads `veyndo-ui/1` and A2UI v1.0 documents into one untrusted node tree within the catalog's limits.
//!
//! The same reading rules as `frontend/src/kit/catalog/document.ts`. OpenUI Lang is parsed only by the frontend
//! renderer (it needs the OpenUI parser); the server neither emits nor admits it, so it refuses such documents.
use crate::catalog::{Catalog, Limits};
use crate::validate::{Code, HostComponent};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The document formats the server reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    VeyndoUi,
    A2ui,
}
impl Format {
    /// The format name documents and the catalog use.
    pub fn name(self) -> &'static str {
        match self {
            Self::VeyndoUi => "veyndo-ui/1",
            Self::A2ui => "a2ui/1.0",
        }
    }
}

/// A node as the document stated it: component name, raw props, action and slot children.
#[derive(Debug)]
pub(crate) struct RawNode {
    pub id: String,
    pub component: Value,
    pub props: Map<String, Value>,
    pub action: Option<Value>,
    pub slots: BTreeMap<String, Vec<RawNode>>,
}

/// A read document, or why it could not be read.
pub(crate) type Read = Result<(Format, String, RawNode), (Code, String)>;

enum Stop {
    Limit(String),
    Shape(String),
}

struct Budget {
    limits: Limits,
    nodes: usize,
}
impl Budget {
    fn take(&mut self, depth: usize) -> Result<(), Stop> {
        self.nodes += 1;
        if self.nodes > self.limits.nodes {
            return Err(Stop::Limit(format!(
                "more than {} nodes",
                self.limits.nodes
            )));
        }
        if depth > self.limits.depth {
            return Err(Stop::Limit(format!(
                "deeper than {} levels",
                self.limits.depth
            )));
        }
        Ok(())
    }
}

/// Slot names of an entry or host component; `children` is always the default slot.
fn slot_names(
    catalog: &Catalog,
    host: &BTreeMap<String, HostComponent>,
    component: &Value,
) -> HashSet<String> {
    let mut names = HashSet::from(["children".to_string()]);
    if let Some(name) = component.as_str() {
        if let Some(entry) = catalog.entry(name) {
            names.extend(entry.slots.keys().cloned());
        } else if let Some(own) = host.get(name) {
            names.extend(own.slots.keys().cloned());
        }
    }
    names
}

fn tree_node(value: &Value, id: &str, depth: usize, budget: &mut Budget) -> Result<RawNode, Stop> {
    budget.take(depth)?;
    let Some(object) = value.as_object() else {
        return Err(Stop::Shape(format!("{id}: a node must be an object")));
    };
    let unknown = object
        .keys()
        .filter(|key| {
            !matches!(
                key.as_str(),
                "component" | "props" | "action" | "children" | "slots"
            )
        })
        .cloned()
        .collect::<Vec<_>>();
    if !unknown.is_empty() {
        return Err(Stop::Shape(format!(
            "{id}: unknown node keys {}",
            unknown.join(", ")
        )));
    }
    let empty = Value::Object(Map::new());
    let (Some(props), Some(slots)) = (
        object.get("props").unwrap_or(&empty).as_object(),
        object.get("slots").unwrap_or(&empty).as_object(),
    ) else {
        return Err(Stop::Shape(format!(
            "{id}: props and slots must be objects"
        )));
    };
    let mut read = |list: &Value, slot: &str| -> Result<Vec<RawNode>, Stop> {
        let Some(list) = list.as_array() else {
            return Err(Stop::Shape(format!("{id}: slot {slot} must be a list")));
        };
        list.iter()
            .enumerate()
            .map(|(index, child)| {
                tree_node(child, &format!("{id}.{slot}.{index}"), depth + 1, budget)
            })
            .collect()
    };
    let mut out = BTreeMap::new();
    if let Some(children) = object.get("children") {
        out.insert("children".to_string(), read(children, "children")?);
    }
    for (slot, list) in slots {
        out.insert(slot.clone(), read(list, slot)?);
    }
    Ok(RawNode {
        id: id.to_string(),
        component: object.get("component").cloned().unwrap_or(Value::Null),
        props: props.clone(),
        action: object.get("action").cloned(),
        slots: out,
    })
}

fn read_tree(value: &Map<String, Value>, limits: Limits) -> Read {
    let Some(catalog) = value.get("catalog").and_then(Value::as_str) else {
        return Err((Code::Catalog, "the document names no catalog".into()));
    };
    if value.contains_key("data") {
        return Err((
            Code::DataNotAdmitted,
            "documents cannot supply data; hosts admit it".into(),
        ));
    }
    let mut budget = Budget { limits, nodes: 0 };
    let root = tree_node(
        value.get("root").unwrap_or(&Value::Null),
        "root",
        1,
        &mut budget,
    )
    .map_err(stopped)?;
    Ok((Format::VeyndoUi, catalog.to_string(), root))
}

fn stopped(stop: Stop) -> (Code, String) {
    match stop {
        Stop::Limit(message) => (Code::Limits, message),
        Stop::Shape(message) => (Code::Format, message),
    }
}

struct A2ui<'a> {
    catalog: &'a Catalog,
    host: &'a BTreeMap<String, HostComponent>,
    components: HashMap<String, &'a Map<String, Value>>,
    used: HashSet<String>,
    budget: Budget,
}
impl A2ui<'_> {
    fn build(&mut self, id: &str, depth: usize) -> Result<RawNode, Stop> {
        let Some(component) = self.components.get(id).copied() else {
            return Err(Stop::Shape(format!(
                "component {id} is referenced but not defined"
            )));
        };
        if !self.used.insert(id.to_string()) {
            return Err(Stop::Shape(format!(
                "component {id} appears twice or in a cycle"
            )));
        }
        self.budget.take(depth)?;
        let name = component.get("component").cloned().unwrap_or(Value::Null);
        let slots = slot_names(self.catalog, self.host, &name);
        let mut props = Map::new();
        let mut out = BTreeMap::new();
        let mut action = None;
        for (key, value) in component {
            if key == "id" || key == "component" {
                continue;
            }
            if key == "action" {
                action = Some(value.clone());
            } else if key == "child"
                || key == "children"
                || (slots.contains(key) && (value.is_string() || value.is_array()))
            {
                let ids = match value {
                    Value::Array(ids) if key != "child" => ids.clone(),
                    other => vec![other.clone()],
                };
                let mut children = Vec::with_capacity(ids.len());
                for reference in &ids {
                    let Some(reference) = reference.as_str() else {
                        return Err(Stop::Shape(format!("{id}: {key} must name component ids")));
                    };
                    children.push(self.build(reference, depth + 1)?);
                }
                out.insert(
                    if key == "child" {
                        "children".into()
                    } else {
                        key.clone()
                    },
                    children,
                );
            } else {
                props.insert(key.clone(), value.clone());
            }
        }
        Ok(RawNode {
            id: id.to_string(),
            component: name,
            props,
            action,
            slots: out,
        })
    }
}

/// A2UI v1.0: `createSurface` names the catalog, `updateComponents` lists flat components that refer to each other by id.
fn read_a2ui(
    messages: &[Value],
    catalog: &Catalog,
    host: &BTreeMap<String, HostComponent>,
) -> Read {
    let mut surface_catalog = None;
    let mut components = HashMap::new();
    for message in messages {
        let Some(message) = message
            .as_object()
            .filter(|m| m.get("version") == Some(&Value::from("1.0")))
        else {
            return Err((
                Code::Format,
                "every A2UI message must have version 1.0".into(),
            ));
        };
        if let Some(create) = message.get("createSurface").and_then(Value::as_object) {
            let Some(id) = create.get("catalogId").and_then(Value::as_str) else {
                return Err((Code::Format, "createSurface needs a catalogId".into()));
            };
            surface_catalog = Some(id.to_string());
        } else if let Some(update) = message.get("updateComponents").and_then(Value::as_object) {
            let Some(list) = update.get("components").and_then(Value::as_array) else {
                return Err((Code::Format, "updateComponents needs components".into()));
            };
            for component in list {
                let Some((id, object)) = component
                    .as_object()
                    .and_then(|object| Some((object.get("id")?.as_str()?, object)))
                else {
                    return Err((Code::Format, "every component needs an id".into()));
                };
                components.insert(id.to_string(), object);
            }
        } else if message.contains_key("updateDataModel") {
            return Err((
                Code::DataNotAdmitted,
                "documents cannot supply a data model; hosts admit data".into(),
            ));
        } else if !message.contains_key("deleteSurface") {
            let keys = message.keys().cloned().collect::<Vec<_>>().join(", ");
            return Err((Code::Format, format!("unsupported A2UI message {keys}")));
        }
    }
    let Some(surface_catalog) = surface_catalog else {
        return Err((Code::Catalog, "no createSurface names a catalog".into()));
    };
    if components.len() > catalog.limits.nodes {
        return Err((
            Code::Limits,
            format!("more than {} nodes", catalog.limits.nodes),
        ));
    }
    let mut reader = A2ui {
        catalog,
        host,
        components,
        used: HashSet::new(),
        budget: Budget {
            limits: catalog.limits,
            nodes: 0,
        },
    };
    let root = reader.build("root", 1).map_err(stopped)?;
    Ok((Format::A2ui, surface_catalog, root))
}

/// Reads a document in a format the server admits.
pub(crate) fn read(
    input: &Value,
    catalog: &Catalog,
    host: &BTreeMap<String, HostComponent>,
) -> Read {
    let size = match input {
        Value::String(text) => text.encode_utf16().count(),
        other => other.to_string().encode_utf16().count(),
    };
    if size > catalog.limits.bytes {
        return Err((
            Code::Limits,
            format!("larger than {} bytes", catalog.limits.bytes),
        ));
    }
    match input {
        Value::String(text) => {
            let text = text.trim();
            if text.starts_with('{') || text.starts_with('[') {
                return match serde_json::from_str::<Value>(text) {
                    Ok(value) => read(&value, catalog, host),
                    Err(error) => Err((Code::Format, error.to_string())),
                };
            }
            Err((
                Code::Format,
                "OpenUI Lang documents render in the frontend only; the server admits veyndo-ui/1 and A2UI v1.0".into(),
            ))
        }
        Value::Array(messages) => read_a2ui(messages, catalog, host),
        Value::Object(object) => match (object.get("messages"), object.get("format")) {
            (Some(Value::Array(messages)), _) => read_a2ui(messages, catalog, host),
            (_, Some(format)) if format == "veyndo-ui/1" => read_tree(object, catalog.limits),
            _ => Err((
                Code::Format,
                "not a veyndo-ui/1 or A2UI v1.0 document".into(),
            )),
        },
        _ => Err((
            Code::Format,
            "not a veyndo-ui/1 or A2UI v1.0 document".into(),
        )),
    }
}
