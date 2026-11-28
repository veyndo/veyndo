//! The catalog document as typed data: entries with their props schema, slots, events, placement and surfaces.
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Documents name this id (A2UI `catalogId`, `veyndo-ui/1` `catalog`).
pub const CATALOG_ID: &str = "veyndo:components/1";

/// Where a document is rendered; each surface admits its own subset of the catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Studio,
    Storefront,
    App,
    McpApp,
}
impl Surface {
    /// The surface name the catalog uses.
    pub fn name(self) -> &'static str {
        match self {
            Self::Studio => "studio",
            Self::Storefront => "storefront",
            Self::App => "app",
            Self::McpApp => "mcp-app",
        }
    }
}

/// Bounds every document must stay within, whatever its format.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Limits {
    pub bytes: usize,
    pub nodes: usize,
    pub depth: usize,
}

/// The children a slot accepts: named components, every inline entry, or any component.
#[derive(Clone, Debug, Deserialize)]
pub struct SlotRule {
    #[serde(default)]
    pub description: String,
    /// A list of component names, `"inline"` (content, atoms, molecules) or `"any"`.
    pub accepts: Value,
    #[serde(default)]
    pub min: Option<usize>,
    #[serde(default)]
    pub max: Option<usize>,
}
impl SlotRule {
    /// A slot that accepts the named components, at most `max` of them.
    pub fn of(names: &[&str], max: Option<usize>) -> Self {
        Self {
            description: String::new(),
            accepts: Value::from(names.to_vec()),
            min: None,
            max,
        }
    }
    /// Whether the slot accepts component `name` of catalog kind `kind`.
    pub(crate) fn accepts(&self, name: &str, kind: Option<&str>) -> bool {
        match &self.accepts {
            Value::String(rule) if rule == "any" => true,
            Value::String(rule) if rule == "inline" => {
                matches!(kind, Some("content" | "atom" | "molecule"))
            }
            Value::Array(names) => names.iter().any(|n| n == name),
            _ => false,
        }
    }
}

/// One catalog entry as the catalog document states it.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    pub kind: String,
    pub surfaces: Vec<String>,
    #[serde(default)]
    pub code_only: Option<String>,
    #[serde(default)]
    pub within: Option<Vec<String>>,
    /// JSON Schema (draft 2020-12 subset) of the document props.
    pub props: Value,
    /// Props that must be bound to host data; literal values are refused.
    #[serde(default)]
    pub host_data: Vec<String>,
    #[serde(default)]
    pub slots: BTreeMap<String, SlotRule>,
    #[serde(default)]
    pub events: BTreeMap<String, Value>,
}
impl Entry {
    /// Whether documents on `surface` may use the entry.
    pub fn admitted_on(&self, surface: Surface) -> bool {
        self.surfaces.iter().any(|s| s == surface.name())
    }
    /// Top-level props whose schema is the catalog's safe URL field.
    pub(crate) fn url_props(&self) -> Vec<&str> {
        self.props
            .get("properties")
            .and_then(Value::as_object)
            .map(|properties| {
                properties
                    .iter()
                    .filter(|(_, schema)| schema.get("format") == Some(&Value::from("safe-url")))
                    .map(|(key, _)| key.as_str())
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// The catalog document.
#[derive(Debug, Deserialize)]
pub struct Catalog {
    pub id: String,
    pub version: String,
    pub formats: Vec<String>,
    pub surfaces: Vec<String>,
    pub limits: Limits,
    pub entries: Vec<Entry>,
}
impl Catalog {
    /// The entry called `name`, if the catalog has it.
    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.name == name)
    }
}

/// The source text of the checked-in catalog document.
pub(crate) const SOURCE: &str = include_str!("../catalog.json");

/// The catalog, parsed once.
pub fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let catalog: Catalog =
            serde_json::from_str(SOURCE).expect("the checked-in catalog document is valid");
        assert_eq!(catalog.id, CATALOG_ID, "catalog id");
        catalog
    })
}
