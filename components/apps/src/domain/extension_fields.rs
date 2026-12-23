//! The fields apps add to a native record, as a list can show them: their id, their names and how each stands for the reader.
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_model::manifest::Manifest;
use veyndo_app_model::{Choice, Entity, Field, Object};

/// The prefix of a field's id: `app:<app>:<entity>:<field>`, the name of its column in every grid.
const PREFIX: &str = "app:";

/// A field the reader may read now.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionField {
    pub id: String,
    /// The names of the app's record and of the field, by language.
    pub label: Value,
    pub kind: String,
    /// Whether a list can be narrowed to an exact value of it.
    pub indexed: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Value>,
}

/// How a field someone asked for earlier stands for the reader now.
#[derive(Clone, Debug)]
pub enum Standing {
    /// Readable.
    Read(ExtensionField),
    /// The app is removed or switched off.
    Removed,
    /// The reader may not read the app's records.
    Withheld,
    /// The installed version of the app has no such field.
    Dropped,
}

/// Fields by their id, with how each stands.
pub type Standings = BTreeMap<String, Standing>;

/// The app, the entity and the field an id names.
pub fn named(id: &str) -> Option<(&str, &str, &str)> {
    let mut parts = id.strip_prefix(PREFIX)?.split(':');
    let field = (parts.next()?, parts.next()?, parts.next()?);
    parts.next().is_none().then_some(field)
}

pub fn id(app: &str, entity: &str, field: &str) -> String {
    format!("{PREFIX}{app}:{entity}:{field}")
}

/// Whether a record field is one of the list: the reference to the native record itself is none.
fn shown(entity: &Entity, field: &Field) -> bool {
    entity
        .extends
        .as_ref()
        .is_none_or(|native| native.field != field.name)
}

/// The fields of one readable app record.
pub fn fields<'a>(app: &'a str, entity: &'a Entity) -> impl Iterator<Item = ExtensionField> + 'a {
    let choice = |choice: &Choice| json!({"value": choice.value, "label": choice.label});
    entity
        .fields
        .iter()
        .filter(|field| shown(entity, field))
        .map(move |field| ExtensionField {
            id: id(app, &entity.name, &field.name),
            label: json!({"entity": entity.label, "field": field.label}),
            kind: field.kind.clone(),
            indexed: field.indexed
                && !field.translatable
                && matches!(field.kind.as_str(), "string" | "integer" | "boolean"),
            choices: field.choices.iter().map(choice).collect(),
        })
}

/// How a field stands that is not among the readable ones: `package` is the active package of its app.
pub fn unread(package: Option<&Manifest>, object: Object, entity: &str, field: &str) -> Standing {
    let Some(package) = package else {
        return Standing::Removed;
    };
    let declared = package.entities.iter().any(|one| {
        one.name == entity
            && one
                .extends
                .as_ref()
                .is_some_and(|native| native.object == object)
            && one
                .fields
                .iter()
                .any(|own| own.name == field && shown(one, own))
    });
    if declared {
        Standing::Withheld
    } else {
        Standing::Dropped
    }
}

/// The apps of the ids that are not readable.
pub fn apps_of<'a>(ids: impl Iterator<Item = &'a String>) -> BTreeSet<&'a str> {
    ids.filter_map(|id| named(id))
        .map(|(app, _, _)| app)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package() -> Manifest {
        serde_json::from_value(json!({
            "id":"care","name":{"en-GB":"Care"},"version":"1.0.0","coreApi":"1","runtime":"managed","permissions":[],
            "entities":[{"name":"plan","label":{"en-GB":"Care plan"},
                "extends":{"version":1,"object":"order","field":"order"},
                "fields":[
                    {"name":"order","kind":"string","label":{}},
                    {"name":"visit","kind":"string","indexed":true,"label":{"en-GB":"Visit"}},
                    {"name":"note","kind":"string","translatable":true,"label":{"en-GB":"Note"}}
                ]}]
        }))
        .unwrap()
    }

    #[test]
    fn a_field_is_named_by_its_app_record_and_field() {
        assert_eq!(
            named("app:care:plan:visit"),
            Some(("care", "plan", "visit"))
        );
        for id in ["number", "app:care:plan", "app:care:plan:visit:more"] {
            assert_eq!(named(id), None, "{id}");
        }
    }

    #[test]
    fn the_reference_to_the_native_record_is_no_field_of_the_list() {
        let package = package();
        let fields: Vec<ExtensionField> = fields("care", &package.entities[0]).collect();
        let ids: Vec<&str> = fields.iter().map(|field| field.id.as_str()).collect();
        assert_eq!(ids, ["app:care:plan:visit", "app:care:plan:note"]);
        assert!(fields[0].indexed && !fields[1].indexed);
    }

    #[test]
    fn a_field_nobody_can_read_says_whether_the_app_the_field_or_the_right_is_missing() {
        let package = package();
        let standing = |package, object, field| unread(package, object, "plan", field);
        assert!(matches!(
            standing(None, Object::Order, "visit"),
            Standing::Removed
        ));
        let order = |field| standing(Some(&package), Object::Order, field);
        assert!(matches!(order("visit"), Standing::Withheld));
        assert!(matches!(order("order"), Standing::Dropped));
        assert!(matches!(order("phase"), Standing::Dropped));
        assert!(matches!(
            standing(Some(&package), Object::Customer, "visit"),
            Standing::Dropped
        ));
    }
}
