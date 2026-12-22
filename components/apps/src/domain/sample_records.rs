//! A plausible record of an app entity, built from its declaration alone. The behaviour review saves it in a
//! transaction that is rolled back; it never reaches a shop.
use serde_json::{Map, Value, json};
use veyndo_app_model::{Entity, Field};

/// Integers and lengths a constraint of the declaration demands.
fn at_least(f: &Field, member: &str, otherwise: i64) -> i64 {
    f.validation
        .as_ref()
        .and_then(|v| v.get(member))
        .and_then(Value::as_i64)
        .unwrap_or(otherwise)
}

fn text(f: &Field) -> String {
    let shortest = usize::try_from(at_least(f, "minLength", 1)).unwrap_or(1);
    let longest = usize::try_from(at_least(f, "maxLength", 2000)).unwrap_or(2000);
    let mut text = "Sample".to_owned();
    while text.len() < shortest {
        text.push_str(" sample");
    }
    text.truncate(longest);
    text
}

/// The value of one field, or why none can be made up.
fn value(f: &Field, main: &str) -> Result<Value, &'static str> {
    if f.core_reference.is_some() || f.references.is_some() {
        return Err("reference");
    }
    let plain = if let Some(choice) = f.choices.first() {
        json!(choice.value)
    } else if let Some(allowed) = f
        .validation
        .as_ref()
        .and_then(|v| v.get("enum"))
        .and_then(Value::as_array)
        .and_then(|values| values.first())
    {
        allowed.clone()
    } else {
        match f.kind.as_str() {
            "integer" => json!(at_least(f, "minimum", 1).min(at_least(f, "maximum", i64::MAX))),
            "boolean" => json!(true),
            "date" => json!("2026-01-15"),
            "datetime" => json!("2026-01-15T10:00:00Z"),
            "decimal" => json!("1.50"),
            "money" => json!({"minor": 1999, "currency": {"code": "EUR", "scale": 2}}),
            "string" => json!(text(f)),
            "image" | "file" => return Err("asset"),
            _ => return Err("structure"),
        }
    };
    Ok(if f.translatable {
        json!({ main: plain })
    } else {
        plain
    })
}

/// The fields of a sample record. A required field nothing can be made up for refuses the whole record.
pub fn fields(entity: &Entity, main: &str) -> Result<Value, String> {
    let mut fields = Map::new();
    for f in &entity.fields {
        match value(f, main) {
            Ok(value) => {
                fields.insert(f.name.clone(), value);
            }
            Err(kind) if f.required => return Err(format!("{} needs a real {kind}", f.name)),
            Err(_) => {}
        }
    }
    Ok(Value::Object(fields))
}

/// A row as the native views read it, for showing a view without any data of a shop. What cannot be made up
/// carries a visible placeholder; such a row is never saved.
pub fn row(entity: &Entity, main: &str, number: u64) -> Value {
    let mut row = Map::new();
    for f in &entity.fields {
        let shown = value(f, main).unwrap_or_else(|kind| match f.kind.as_str() {
            "relations" => json!([]),
            "json" => json!({}),
            "richtext" => json!({"type": "doc", "content": []}),
            _ if kind == "asset" => Value::Null,
            _ => json!(format!("SAMPLE-{number}")),
        });
        row.insert(f.name.clone(), shown);
    }
    row.insert("id".into(), json!(format!("sample-{number}")));
    row.insert("revision".into(), json!(1));
    Value::Object(row)
}

#[cfg(test)]
mod tests {
    use super::fields;
    use crate::domain::field_values;
    use serde_json::{Value, json};
    use veyndo_app_model::Entity;

    fn entity(fields: Value) -> Entity {
        serde_json::from_value(json!({"name":"notes","fields":fields})).unwrap()
    }

    #[test]
    fn a_sample_passes_the_field_rules_of_its_entity() {
        let e = entity(json!([
            {"name":"title","kind":"string","translatable":true,"required":true},
            {"name":"code","kind":"string","validation":{"minLength":12,"maxLength":14}},
            {"name":"amount","kind":"integer","validation":{"minimum":5,"maximum":9}},
            {"name":"state","kind":"string","choices":[{"value":"open","label":{"en":"Open"}}]},
            {"name":"price","kind":"money"},{"name":"rate","kind":"decimal"},{"name":"day","kind":"date"},
            {"name":"at","kind":"datetime"},{"name":"done","kind":"boolean"},{"name":"photo","kind":"image"}
        ]));
        let sample = fields(&e, "de-DE").unwrap();
        field_values::validate(&e, &sample).unwrap();
        assert_eq!(sample["title"], json!({"de-DE":"Sample"}));
        assert_eq!(sample["amount"], 5);
        assert!(sample.get("photo").is_none());
    }

    #[test]
    fn a_required_reference_is_never_invented() {
        let e = entity(
            json!([{"name":"product","kind":"string","required":true,"indexed":true,"coreReference":"product"}]),
        );
        assert_eq!(
            fields(&e, "en-GB").unwrap_err(),
            "product needs a real reference"
        );
    }
}
