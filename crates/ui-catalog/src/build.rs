//! Builders for the documents the server emits: `veyndo-ui/1` trees and A2UI v1.0 surfaces.
use crate::catalog::CATALOG_ID;
use serde_json::{Map, Value, json};

/// One `veyndo-ui/1` node under construction.
#[derive(Clone, Debug)]
pub struct Node {
    component: String,
    props: Map<String, Value>,
    action: Option<Value>,
    children: Vec<Value>,
    slots: Map<String, Value>,
}
impl Node {
    /// A node of catalog component `component`.
    pub fn new(component: &str) -> Self {
        Self {
            component: component.into(),
            props: Map::new(),
            action: None,
            children: Vec::new(),
            slots: Map::new(),
        }
    }
    /// Sets a literal prop.
    #[must_use]
    pub fn prop(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.props.insert(key.into(), value.into());
        self
    }
    /// Binds a prop to the host data at JSON Pointer `path`.
    #[must_use]
    pub fn bind(mut self, key: &str, path: &str) -> Self {
        self.props.insert(key.into(), json!({ "path": path }));
        self
    }
    /// Binds the component's events to the host action `name`.
    #[must_use]
    pub fn action(mut self, name: &str) -> Self {
        self.action = Some(Value::from(name));
        self
    }
    /// Appends a child to the default slot.
    #[must_use]
    pub fn child(mut self, child: Node) -> Self {
        self.children.push(child.into_value());
        self
    }
    /// Appends children to the default slot.
    #[must_use]
    pub fn children(mut self, children: impl IntoIterator<Item = Node>) -> Self {
        self.children
            .extend(children.into_iter().map(Node::into_value));
        self
    }
    /// Appends a child to the named slot.
    #[must_use]
    pub fn slot(mut self, slot: &str, child: Node) -> Self {
        let list = self
            .slots
            .entry(slot)
            .or_insert_with(|| Value::Array(Vec::new()));
        if let Value::Array(items) = list {
            items.push(child.into_value());
        }
        self
    }
    /// The node as document JSON.
    pub fn into_value(self) -> Value {
        let mut node = Map::new();
        node.insert("component".into(), Value::from(self.component));
        if !self.props.is_empty() {
            node.insert("props".into(), Value::Object(self.props));
        }
        if let Some(action) = self.action {
            node.insert("action".into(), action);
        }
        if !self.children.is_empty() {
            node.insert("children".into(), Value::Array(self.children));
        }
        if !self.slots.is_empty() {
            node.insert("slots".into(), Value::Object(self.slots));
        }
        Value::Object(node)
    }
}

/// A `veyndo-ui/1` document of the component catalog with `root` as its root.
pub fn tree(root: Node) -> Value {
    json!({ "format": "veyndo-ui/1", "catalog": CATALOG_ID, "root": root.into_value() })
}

/// An A2UI v1.0 surface: `createSurface` naming `catalog`, then one `updateComponents` with flat `components`.
pub fn a2ui(surface: &str, catalog: &str, components: Vec<Value>) -> Value {
    json!([
        { "version": "1.0", "createSurface": { "surfaceId": surface, "catalogId": catalog } },
        { "version": "1.0", "updateComponents": { "surfaceId": surface, "components": components } },
    ])
}
