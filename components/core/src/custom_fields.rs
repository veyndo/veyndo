//! Custom types and their field values: the definition grammar, its bounds, compatible changes, value validation with content-language inheritance, and the exact filter documents of indexed fields. Pure: no SQL, network or identity.
use crate::localized::Languages;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The resources a custom type can apply to.
pub const RESOURCES: [&str; 7] = [
    "product",
    "variant",
    "category",
    "customer",
    "cart",
    "line-item",
    "order",
];
/// At most this many types per shop.
pub const MAX_TYPES: i64 = 100;
/// At most this many fields per type.
pub const MAX_FIELDS: usize = 50;
/// At most this many indexed (filterable) fields per type.
pub const MAX_INDEXED: usize = 8;
/// At most this many public (storefront facet) fields per type.
pub const MAX_PUBLIC: usize = 4;
/// The largest stored value document of one object, in bytes.
pub const MAX_VALUE_BYTES: usize = 16 * 1024;
/// At most this many line items carry custom values per cart or order.
pub const MAX_LINE_ITEMS: usize = 200;
/// At most this many conjoined predicates per filter.
pub const MAX_PREDICATES: usize = 4;

/// The value kind of a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    String,
    Text,
    Integer,
    Number,
    Boolean,
    Date,
    DateTime,
    Enum,
}

impl Kind {
    /// Kinds whose single value an exact filter and a facet can compare.
    fn indexable(self) -> bool {
        matches!(
            self,
            Kind::String | Kind::Integer | Kind::Boolean | Kind::Date | Kind::Enum
        )
    }
}

/// One field of a custom type.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Field {
    pub name: String,
    pub kind: Kind,
    /// The field label per content language; the main language is required.
    pub label: BTreeMap<String, Value>,
    #[serde(default)]
    pub required: bool,
    /// The value is a localized field: one string per content language, missing keys inherit.
    #[serde(default)]
    pub localized: bool,
    /// Exact filters may use this field (search lists, exports).
    #[serde(default)]
    pub indexed: bool,
    /// Storefront facets show this field (products, variants and categories only; requires `indexed`).
    #[serde(default)]
    pub public: bool,
    /// The allowed values of an enum field.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    /// The longest string value (string and text fields), at most 4,000; default 1,000.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_length: Option<u32>,
}

/// A custom type as the API reads and writes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Definition {
    pub id: String,
    pub resources: Vec<String>,
    pub label: BTreeMap<String, Value>,
    #[serde(default)]
    pub description: BTreeMap<String, Value>,
    pub fields: Vec<Field>,
}

fn identifier(name: &str, max: usize) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && name.len() <= max
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A type id: lower case letters, digits and dashes, starting with a letter.
pub fn valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && id.len() <= 63
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Labels and descriptions: enabled languages only, each `null` (inherit) or a bounded string; a label needs the main language.
fn texts(
    values: &BTreeMap<String, Value>,
    languages: Languages<'_>,
    required: bool,
    max: usize,
) -> Result<(), String> {
    if values.len() > 100 {
        return Err("Too many translated texts".into());
    }
    for (key, value) in values {
        if !languages.allowed(key) {
            return Err(format!("Language {key} is not enabled in this shop"));
        }
        if !value.is_null() && value.as_str().is_none_or(|s| s.len() > max) {
            return Err(format!("Invalid translated text for {key}"));
        }
    }
    if required {
        let main = languages.key(languages.main);
        let set = [languages.main, main.as_str()].iter().any(|k| {
            values
                .get(*k)
                .and_then(Value::as_str)
                .is_some_and(|s| !s.trim().is_empty())
        });
        if !set {
            return Err("A label in the shop's main language is required".into());
        }
    }
    Ok(())
}

impl Definition {
    /// Checks the whole definition against its bounds and the shop's content languages.
    pub fn validate(&self, languages: Languages<'_>) -> Result<(), String> {
        if !valid_id(&self.id) {
            return Err("Type id must be 1-63 lower case letters, digits or dashes".into());
        }
        if self.resources.is_empty()
            || self
                .resources
                .iter()
                .any(|r| !RESOURCES.contains(&r.as_str()))
        {
            return Err("Unknown or missing custom type resource".into());
        }
        let mut seen = self.resources.clone();
        seen.sort();
        seen.dedup();
        if seen.len() != self.resources.len() {
            return Err("Resources must not repeat".into());
        }
        // Cart values travel to the order when it is placed, so the same type must apply there.
        if self.applies("cart") && !self.applies("order") {
            return Err("A cart type must also apply to orders".into());
        }
        texts(&self.label, languages, true, 200)?;
        texts(&self.description, languages, false, 2000)?;
        if self.fields.len() > MAX_FIELDS {
            return Err(format!("At most {MAX_FIELDS} fields per type"));
        }
        let storefront = self
            .resources
            .iter()
            .all(|r| ["product", "variant", "category"].contains(&r.as_str()));
        let mut names = Vec::new();
        for f in &self.fields {
            if !identifier(&f.name, 48) {
                return Err(format!("Invalid field name {}", f.name));
            }
            if names.contains(&f.name.as_str()) {
                return Err(format!("Field {} is declared twice", f.name));
            }
            names.push(&f.name);
            texts(&f.label, languages, true, 200)?;
            if f.localized && !matches!(f.kind, Kind::Text) {
                return Err(format!("Only text fields are localized ({})", f.name));
            }
            if matches!(f.kind, Kind::Text) && !f.localized {
                return Err(format!(
                    "Text fields are localized; use string for {}",
                    f.name
                ));
            }
            if f.indexed && (!f.kind.indexable() || f.localized) {
                return Err(format!("Field {} cannot be indexed", f.name));
            }
            if f.public && (!f.indexed || !storefront) {
                return Err(format!(
                    "Public field {} must be indexed and the type must apply only to products, variants or categories",
                    f.name
                ));
            }
            match f.kind {
                Kind::Enum => {
                    if f.values.is_empty()
                        || f.values.len() > 100
                        || f.values.iter().any(|v| !identifier(v, 100))
                    {
                        return Err(format!("Enum {} needs 1-100 identifier values", f.name));
                    }
                    let mut v = f.values.clone();
                    v.sort();
                    v.dedup();
                    if v.len() != f.values.len() {
                        return Err(format!("Enum {} repeats a value", f.name));
                    }
                }
                _ if !f.values.is_empty() => {
                    return Err(format!("Only enum fields have values ({})", f.name));
                }
                _ => {}
            }
            if f.max_length
                .is_some_and(|m| m == 0 || m > 4000 || !matches!(f.kind, Kind::String | Kind::Text))
            {
                return Err(format!("Invalid maximum length of {}", f.name));
            }
        }
        if self.fields.iter().filter(|f| f.indexed).count() > MAX_INDEXED {
            return Err(format!("At most {MAX_INDEXED} indexed fields per type"));
        }
        if self.fields.iter().filter(|f| f.public).count() > MAX_PUBLIC {
            return Err(format!("At most {MAX_PUBLIC} public fields per type"));
        }
        Ok(())
    }

    pub fn applies(&self, resource: &str) -> bool {
        self.resources.iter().any(|r| r == resource)
    }

    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name)
    }

    /// A stored type may only change compatibly: the id stays, no resource or field disappears, a
    /// field keeps its kind and localization, an optional field stays optional, enum values are
    /// only added, and a new field is optional. Labels, indexing and public flags may change.
    pub fn compatible(&self, next: &Definition) -> Result<(), String> {
        if self.id != next.id {
            return Err("The type id cannot change".into());
        }
        if self.resources.iter().any(|r| !next.applies(r)) {
            return Err("A resource cannot be removed from a type".into());
        }
        for old in &self.fields {
            let Some(new) = next.field(&old.name) else {
                return Err(format!("Field {} cannot be removed", old.name));
            };
            if old.kind != new.kind || old.localized != new.localized {
                return Err(format!("Field {} keeps its kind", old.name));
            }
            if new.required && !old.required {
                return Err(format!("Field {} cannot become required", old.name));
            }
            if old.values.iter().any(|v| !new.values.contains(v)) {
                return Err(format!("Enum values of {} can only be added", old.name));
            }
            if new.max_length.unwrap_or(1000) < old.max_length.unwrap_or(1000) {
                return Err(format!("The maximum length of {} cannot shrink", old.name));
            }
        }
        if next
            .fields
            .iter()
            .any(|f| f.required && self.field(&f.name).is_none())
        {
            return Err("A new field must be optional".into());
        }
        Ok(())
    }

    /// Validates the field values of one object and returns them normalized: unknown fields,
    /// wrong kinds, disabled languages and oversized strings are refused; `null` removes a value;
    /// a localized value keeps `null` (inherit) and explicitly empty strings apart.
    pub fn values(&self, input: &Value, languages: Languages<'_>) -> Result<Value, String> {
        let map = input
            .as_object()
            .ok_or_else(|| "Custom fields must be an object".to_string())?;
        let mut out = Map::new();
        for (name, value) in map {
            let f = self
                .field(name)
                .ok_or_else(|| format!("Unknown custom field {name}"))?;
            if value.is_null() {
                continue;
            }
            out.insert(name.clone(), checked(f, value, languages)?);
        }
        for f in &self.fields {
            if f.required && !out.contains_key(&f.name) {
                return Err(format!("Custom field {} is required", f.name));
            }
        }
        Ok(Value::Object(out))
    }

    /// The containment document of an exact filter: `[{"field","value"}]` on indexed fields only.
    pub fn filter(&self, predicates: &Value) -> Result<Value, String> {
        let list = predicates
            .as_array()
            .filter(|l| !l.is_empty() && l.len() <= MAX_PREDICATES)
            .ok_or_else(|| format!("A custom filter has 1-{MAX_PREDICATES} predicates"))?;
        let mut fields = Map::new();
        for p in list {
            let p: Predicate = serde_json::from_value(p.clone())
                .map_err(|_| "A custom filter predicate is {\"field\", \"value\"}".to_string())?;
            let name = p.field.as_str();
            let f = self
                .field(name)
                .filter(|f| f.indexed)
                .ok_or_else(|| format!("Field {name} is not an indexed field of {}", self.id))?;
            let value = checked(
                f,
                &p.value,
                Languages {
                    main: "",
                    enabled: &[],
                },
            )?;
            if fields.insert(name.into(), value).is_some() {
                return Err(format!("Field {name} is filtered twice"));
            }
        }
        Ok(json!({"type": self.id, "fields": fields}))
    }

    /// The storefront facet keys of the public fields of a stored value: `custom:<field>` and value.
    pub fn facets(&self, stored: &Value) -> Vec<(String, String)> {
        let Ok(stored) = Stored::deserialize(stored) else {
            return vec![];
        };
        if stored.type_id.as_deref() != Some(self.id.as_str()) {
            return vec![];
        }
        self.fields
            .iter()
            .filter(|f| f.public)
            .filter_map(|f| {
                let text = match stored.fields.get(&f.name)? {
                    Value::String(s) => s.clone(),
                    Value::Bool(b) => b.to_string(),
                    Value::Number(n) => n.to_string(),
                    _ => return None,
                };
                Some((format!("custom:{}", f.name), text))
            })
            .collect()
    }
}

/// One predicate of an exact filter.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Predicate {
    field: String,
    value: Value,
}

/// The parts of a stored value document the facets read.
#[derive(Deserialize)]
struct Stored {
    #[serde(rename = "type")]
    type_id: Option<String>,
    #[serde(default)]
    fields: Map<String, Value>,
}

fn checked(f: &Field, value: &Value, languages: Languages<'_>) -> Result<Value, String> {
    let max = f.max_length.unwrap_or(1000) as usize;
    let bad = || format!("Invalid value for custom field {}", f.name);
    let short =
        |s: &str| s.chars().count() <= max && !s.chars().any(|c| c.is_control() && c != '\n');
    Ok(match f.kind {
        Kind::String => match value.as_str() {
            Some(s) if short(s) => value.clone(),
            _ => return Err(bad()),
        },
        Kind::Text => {
            let map = value.as_object().ok_or_else(bad)?;
            let mut out = Map::new();
            for (key, v) in map {
                if !languages.allowed(key) {
                    return Err(format!("Language {key} is not enabled in this shop"));
                }
                match v {
                    Value::Null => {}
                    Value::String(s) if short(s) => {
                        out.insert(key.clone(), v.clone());
                    }
                    _ => return Err(bad()),
                }
            }
            Value::Object(out)
        }
        Kind::Integer => match value.as_i64() {
            Some(_) => value.clone(),
            None => return Err(bad()),
        },
        Kind::Number => match value {
            Value::Number(n) if n.as_f64().is_some_and(f64::is_finite) => value.clone(),
            _ => return Err(bad()),
        },
        Kind::Boolean => match value {
            Value::Bool(_) => value.clone(),
            _ => return Err(bad()),
        },
        Kind::Date => match value.as_str() {
            Some(s)
                if chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok() && s.len() == 10 =>
            {
                value.clone()
            }
            _ => return Err(bad()),
        },
        Kind::DateTime => match value.as_str() {
            Some(s) if chrono::DateTime::parse_from_rfc3339(s).is_ok() && s.len() <= 40 => {
                value.clone()
            }
            _ => return Err(bad()),
        },
        Kind::Enum => match value.as_str() {
            Some(s) if f.values.iter().any(|v| v == s) => value.clone(),
            _ => return Err(bad()),
        },
    })
}

/// The stored value document of one object: type, normalized fields and the next revision.
pub fn document(type_id: &str, fields: Value, revision: i64) -> Result<Value, String> {
    let doc = json!({"type": type_id, "fields": fields, "revision": revision});
    if doc.to_string().len() > MAX_VALUE_BYTES {
        return Err(format!(
            "Custom values exceed {} KiB",
            MAX_VALUE_BYTES / 1024
        ));
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn langs() -> Vec<String> {
        vec![
            "de-DE".into(),
            "en-GB".into(),
            "es-ES".into(),
            "fr-FR".into(),
            "it-IT".into(),
        ]
    }
    fn def() -> Definition {
        serde_json::from_value(json!({
            "id": "order-meta", "resources": ["cart", "order"],
            "label": {"de-DE": "Bestelldaten"},
            "fields": [
                {"name": "priority", "kind": "enum", "values": ["low", "high"], "indexed": true, "label": {"de-DE": "Priorität"}},
                {"name": "note", "kind": "text", "localized": true, "label": {"de-DE": "Notiz", "it-IT": null}},
                {"name": "weight", "kind": "number", "label": {"de-DE": "Gewicht"}},
                {"name": "due", "kind": "date", "indexed": true, "label": {"de-DE": "Fällig"}}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn definitions_are_bounded_and_use_enabled_languages() {
        let l = langs();
        let languages = Languages {
            main: "de-DE",
            enabled: &l,
        };
        assert_eq!(def().validate(languages), Ok(()));
        let mut d = def();
        d.label = BTreeMap::from([("en-GB".into(), json!("Order data"))]);
        assert!(d.validate(languages).unwrap_err().contains("main language"));
        let mut d = def();
        d.fields[0].label.insert("xx-XX".into(), json!("?"));
        assert!(d.validate(languages).is_err());
        let mut d = def();
        d.resources = vec!["cart".into()];
        assert!(d.validate(languages).unwrap_err().contains("orders"));
        let mut d = def();
        d.fields[1].indexed = true;
        assert!(
            d.validate(languages).is_err(),
            "localized fields are not indexable"
        );
        let mut d = def();
        d.fields[0].public = true;
        assert!(
            d.validate(languages).is_err(),
            "public fields only on storefront resources"
        );
        let mut d = def();
        for i in 0..8 {
            d.fields.push(serde_json::from_value(json!({"name": format!("f{i}"), "kind": "string", "indexed": true, "label": {"de-DE": "x"}})).unwrap());
        }
        assert!(d.validate(languages).unwrap_err().contains("indexed"));
    }

    #[test]
    fn values_are_typed_and_localized_values_inherit() {
        let l = langs();
        let languages = Languages {
            main: "de-DE",
            enabled: &l,
        };
        let v = def()
            .values(&json!({"priority": "high", "note": {"de-DE": "", "it-IT": "Fragile", "fr-FR": null}, "weight": 2.5, "due": null}), languages)
            .unwrap();
        assert_eq!(
            v,
            json!({"priority": "high", "note": {"de-DE": "", "it-IT": "Fragile"}, "weight": 2.5})
        );
        for bad in [
            json!({"priority": "urgent"}),
            json!({"unknown": 1}),
            json!({"note": {"pt-PT": "x"}}),
            json!({"note": "plain"}),
            json!({"weight": "2"}),
            json!({"due": "2026-13-01"}),
        ] {
            assert!(def().values(&bad, languages).is_err(), "{bad}");
        }
        let mut d = def();
        d.fields[2].required = true;
        assert!(d.values(&json!({}), languages).is_err());
    }

    #[test]
    fn only_compatible_changes_are_accepted() {
        let old = def();
        let mut next = def();
        next.fields[0].values.push("urgent".into());
        next.fields.push(
            serde_json::from_value(
                json!({"name": "extra", "kind": "boolean", "label": {"de-DE": "x"}}),
            )
            .unwrap(),
        );
        assert_eq!(old.compatible(&next), Ok(()));
        let mut removed = def();
        removed.fields.pop();
        assert!(old.compatible(&removed).is_err());
        let mut kind = def();
        kind.fields[2].kind = Kind::Integer;
        assert!(old.compatible(&kind).is_err());
        let mut enum_removed = def();
        enum_removed.fields[0].values.pop();
        assert!(old.compatible(&enum_removed).is_err());
        let mut required = def();
        required.fields.push(
            serde_json::from_value(
                json!({"name": "x", "kind": "boolean", "required": true, "label": {"de-DE": "x"}}),
            )
            .unwrap(),
        );
        assert!(old.compatible(&required).is_err());
    }

    #[test]
    fn filters_use_indexed_fields_only() {
        assert_eq!(
            def()
                .filter(&json!([{"field": "priority", "value": "high"}]))
                .unwrap(),
            json!({"type": "order-meta", "fields": {"priority": "high"}})
        );
        assert!(
            def()
                .filter(&json!([{"field": "weight", "value": 1}]))
                .is_err()
        );
        assert!(
            def()
                .filter(&json!([{"field": "priority", "value": "nope"}]))
                .is_err()
        );
        assert!(def().filter(&json!([])).is_err());
    }

    #[test]
    fn public_fields_become_facets() {
        let d: Definition = serde_json::from_value(json!({
            "id": "material", "resources": ["product"], "label": {"de-DE": "Material"},
            "fields": [{"name": "fabric", "kind": "enum", "values": ["linen", "wool"], "indexed": true, "public": true, "label": {"de-DE": "Stoff"}}]
        })).unwrap();
        let l = langs();
        assert_eq!(
            d.validate(Languages {
                main: "de-DE",
                enabled: &l
            }),
            Ok(())
        );
        assert_eq!(
            d.facets(&json!({"type": "material", "fields": {"fabric": "wool"}})),
            vec![("custom:fabric".to_string(), "wool".to_string())]
        );
        assert!(
            d.facets(&json!({"type": "other", "fields": {"fabric": "wool"}}))
                .is_empty()
        );
    }
}
