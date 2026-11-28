//! Validates a document against the catalog and the host's admission: components, props, URLs, data, actions and slots.
//!
//! The same rules as `frontend/src/kit/catalog/validate.ts`. The frontend renders around refused nodes; the server
//! emits or stores a document only when nothing was refused ([`Report::ok`]).
use crate::catalog::{CATALOG_ID, Catalog, SlotRule, Surface, catalog};
use crate::document::{Format, RawNode, read};
use crate::schema::{Issue, check_props};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};

/// Why a node or document was refused; the names match the frontend's problem codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Code {
    Format,
    Catalog,
    Limits,
    UnknownComponent,
    NotAdmitted,
    InvalidProps,
    UnsafeUrl,
    UnsafeHtml,
    DataNotAdmitted,
    Slot,
    Placement,
    Action,
}

/// One refusal: the node (its document path), the code and a message for developers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub node: String,
    pub code: Code,
    pub message: String,
}

/// A host-owned component, such as a native Studio control; it takes no props from the document.
#[derive(Clone, Debug, Default)]
pub struct HostComponent {
    pub slots: BTreeMap<String, SlotRule>,
}

/// The data a document may bind to.
pub enum Data<'a> {
    /// No data: every binding is refused.
    None,
    /// The data the host resolved under the caller's rights; bindings must resolve in it.
    Values(&'a Value),
    /// Data known only by shape, as when a package is installed: the predicate admits binding paths.
    Paths(&'a dyn Fn(&str) -> bool),
}

/// What the host admits for one document. Nothing outside it passes.
pub struct Admission<'a> {
    pub surface: Surface,
    pub data: Data<'a>,
    /// Action names the host handles.
    pub actions: &'a [&'a str],
    /// https origins (`https://shop.example`) links and images may point to; relative URLs are always allowed.
    pub origins: &'a [String],
    /// Host-owned components by name; they may not shadow catalog entries.
    pub host: BTreeMap<String, HostComponent>,
    /// Further catalog ids the host accepts, such as its own workspace catalog.
    pub catalogs: &'a [&'a str],
}
impl<'a> Admission<'a> {
    /// An admission of `surface` without data, actions, origins or host components.
    pub fn new(surface: Surface) -> Self {
        Self {
            surface,
            data: Data::None,
            actions: &[],
            origins: &[],
            host: BTreeMap::new(),
            catalogs: &[],
        }
    }
}

/// The outcome of a validation.
#[derive(Debug)]
pub struct Report {
    /// The format the document was read as, when it could be read.
    pub format: Option<Format>,
    pub problems: Vec<Problem>,
}
impl Report {
    /// Whether the document passed without any refusal.
    pub fn ok(&self) -> bool {
        self.format.is_some() && self.problems.is_empty()
    }
    /// One line naming the first refusals, for errors returned to developers.
    pub fn summary(&self) -> String {
        self.problems
            .iter()
            .take(3)
            .map(|p| {
                format!(
                    "{} ({}): {}",
                    p.node,
                    serde_json::to_value(p.code)
                        .unwrap_or_default()
                        .as_str()
                        .unwrap_or(""),
                    p.message
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// Reads a JSON Pointer (`/products/0/name`) from data; `None` when absent.
pub fn pointer<'v>(data: &'v Value, path: &str) -> Option<&'v Value> {
    if path.is_empty() {
        return Some(data);
    }
    let rest = path.strip_prefix('/')?;
    let mut current = data;
    for raw in rest.split('/') {
        let part = raw.replace("~1", "/").replace("~0", "~");
        if matches!(part.as_str(), "__proto__" | "constructor" | "prototype") {
            return None;
        }
        current = match current {
            Value::Array(items) if !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) => {
                items.get(part.parse::<usize>().ok()?)?
            }
            Value::Object(object) => object.get(&part)?,
            _ => return None,
        };
    }
    Some(current)
}

fn binding(value: &Value) -> Option<&str> {
    let object = value.as_object()?;
    (object.len() == 1)
        .then(|| object.get("path")?.as_str())
        .flatten()
}

fn identifier(value: &Value) -> bool {
    value.as_str().is_some_and(|id| {
        let mut chars = id.chars();
        chars.next().is_some_and(|c| c.is_ascii_alphabetic())
            && id.len() <= 64
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    })
}

/// The bound action's name, or `None` when the action is malformed.
fn action_name(value: &Value) -> Option<&str> {
    if identifier(value) {
        return value.as_str();
    }
    let object = value.as_object()?;
    if object.keys().any(|key| key != "name" && key != "context")
        || !identifier(object.get("name")?)
    {
        return None;
    }
    if let Some(context) = object.get("context") {
        let context = context.as_object()?;
        let fits = context.iter().all(|(key, value)| {
            identifier(&Value::from(key.as_str()))
                && match value {
                    Value::String(text) => text.encode_utf16().count() <= 500,
                    Value::Number(_) | Value::Bool(_) => true,
                    _ => false,
                }
        });
        if !fits {
            return None;
        }
    }
    object.get("name")?.as_str()
}

fn origin(url: &str) -> Option<String> {
    url::Url::parse(url)
        .ok()
        .map(|url| url.origin().ascii_serialization())
}

struct Walk<'a, 'b> {
    catalog: &'static Catalog,
    admission: &'b Admission<'a>,
    actions: HashSet<&'b str>,
    problems: Vec<Problem>,
}
impl Walk<'_, '_> {
    fn refuse(&mut self, node: &RawNode, code: Code, message: String) {
        self.problems.push(Problem {
            node: node.id.clone(),
            code,
            message,
        });
    }

    fn slots(&mut self, node: &RawNode, rules: &BTreeMap<String, SlotRule>, parent: &str) {
        if let Some(slot) = node.slots.keys().find(|slot| !rules.contains_key(*slot)) {
            let message = format!("{parent} has no slot {slot}");
            return self.refuse(node, Code::Slot, message);
        }
        for (slot, rule) in rules {
            let children = node.slots.get(slot).map(Vec::as_slice).unwrap_or(&[]);
            if children.len() < rule.min.unwrap_or(0)
                || rule.max.is_some_and(|max| children.len() > max)
            {
                let message = format!(
                    "{parent}.{slot} takes {} to {} children",
                    rule.min.unwrap_or(0),
                    rule.max
                        .map_or("any number of".into(), |max| max.to_string())
                );
                return self.refuse(node, Code::Slot, message);
            }
            for child in children {
                let name = child.component.as_str().unwrap_or("");
                let entry = self.catalog.entry(name);
                if (self.admission.host.contains_key(name) || entry.is_some())
                    && !rule.accepts(name, entry.map(|e| e.kind.as_str()))
                {
                    self.refuse(
                        child,
                        Code::Slot,
                        format!("{parent}.{slot} does not accept {name}"),
                    );
                    continue;
                }
                self.visit(child, Some(parent));
            }
        }
    }

    fn visit(&mut self, node: &RawNode, parent: Option<&str>) {
        let Some(name) = node.component.as_str() else {
            return self.refuse(
                node,
                Code::UnknownComponent,
                "the component has no name".into(),
            );
        };
        if let Some(host) = self.admission.host.get(name) {
            if !node.props.is_empty() || node.action.is_some() {
                return self.refuse(
                    node,
                    Code::InvalidProps,
                    format!("{name} is a host component and takes no props"),
                );
            }
            let rules = host.slots.clone();
            return self.slots(node, &rules, name);
        }
        let Some(entry) = self.catalog.entry(name) else {
            return self.refuse(
                node,
                Code::UnknownComponent,
                format!("{name} is not in catalog {CATALOG_ID}"),
            );
        };
        let surface = self.admission.surface;
        if !entry.admitted_on(surface) {
            let message = entry.code_only.clone().unwrap_or_else(|| {
                format!("{name} is not admitted on the {} surface", surface.name())
            });
            return self.refuse(node, Code::NotAdmitted, message);
        }
        if let Some(within) = &entry.within
            && !parent.is_some_and(|p| within.iter().any(|w| w == p))
        {
            return self.refuse(
                node,
                Code::Placement,
                format!("{name} belongs inside {}", within.join(" or ")),
            );
        }
        // Bound props take the admitted value; with data known by shape only, their value stays open.
        let mut props = Map::new();
        let mut open = Vec::new();
        for (key, value) in &node.props {
            if let Some(path) = binding(value) {
                let resolved = match &self.admission.data {
                    Data::None => None,
                    Data::Values(data) => pointer(data, path).cloned().map(Some),
                    Data::Paths(admits) => admits(path).then_some(None),
                };
                match resolved {
                    None => {
                        let message =
                            format!("{name}.{key} binds {path}, which the host did not admit");
                        return self.refuse(node, Code::DataNotAdmitted, message);
                    }
                    Some(Some(value)) => {
                        props.insert(key.clone(), value);
                    }
                    Some(None) => open.push(key.as_str()),
                }
            } else if entry.host_data.iter().any(|k| k == key) {
                let message =
                    format!("{name}.{key} must be bound to host data, not stated by the document");
                return self.refuse(node, Code::DataNotAdmitted, message);
            } else {
                props.insert(key.clone(), value.clone());
            }
        }
        let urls = entry.url_props();
        if let Err(issue) = check_props(&entry.props, &props, &open, name) {
            let message = issue.message().to_string();
            let on_url = urls
                .iter()
                .any(|url| message.starts_with(&format!("{name}.{url}:")));
            let code = match issue {
                Issue::Markup(_) => Code::UnsafeHtml,
                Issue::Invalid(_) if on_url => Code::UnsafeUrl,
                Issue::Invalid(_) => Code::InvalidProps,
            };
            return self.refuse(node, code, message);
        }
        for key in urls {
            let literal = node.props.get(key).is_some_and(|v| binding(v).is_none());
            if let Some(Value::String(url)) = props.get(key)
                && url.starts_with("https://")
                && literal
            {
                let admitted = origin(url).is_some_and(|o| self.admission.origins.contains(&o));
                if !admitted {
                    let message = format!(
                        "{name}.{key} points to {}, which the host did not admit",
                        origin(url).unwrap_or_else(|| url.clone())
                    );
                    return self.refuse(node, Code::UnsafeUrl, message);
                }
            }
        }
        if let Some(action) = &node.action {
            if entry.events.is_empty() {
                return self.refuse(node, Code::Action, format!("{name} reports no events"));
            }
            let Some(action) = action_name(action) else {
                return self.refuse(node, Code::Action, format!("{name}.action is malformed"));
            };
            if !self.actions.contains(action) {
                return self.refuse(
                    node,
                    Code::Action,
                    format!("action {action} is not admitted here"),
                );
            }
        }
        self.slots(node, &entry.slots, name);
    }
}

/// Validates `document` for `admission`.
pub fn validate(document: &Value, admission: &Admission<'_>) -> Report {
    let catalog = catalog();
    let refused = |code, message: String| Report {
        format: None,
        problems: vec![Problem {
            node: "root".into(),
            code,
            message,
        }],
    };
    if let Some(name) = admission
        .host
        .keys()
        .find(|name| catalog.entry(name).is_some())
    {
        return refused(
            Code::Catalog,
            format!("host component {name} shadows a catalog entry"),
        );
    }
    let (format, id, root) = match read(document, catalog, &admission.host) {
        Ok(read) => read,
        Err((code, message)) => return refused(code, message),
    };
    if id != CATALOG_ID && !admission.catalogs.contains(&id.as_str()) {
        return refused(Code::Catalog, format!("catalog {id} is not accepted here"));
    }
    let mut walk = Walk {
        catalog,
        admission,
        actions: admission.actions.iter().copied().collect(),
        problems: Vec::new(),
    };
    walk.visit(&root, None);
    Report {
        format: Some(format),
        problems: walk.problems,
    }
}
