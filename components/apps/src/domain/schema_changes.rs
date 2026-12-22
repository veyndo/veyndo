//! Native error and Manifest adapters for the shared pure evolution planner; transactional execution uses shared schema_upgrade through required native validation.
use crate::domain::model_contract;
use veyndo_app_model::Entity;
pub use veyndo_app_model::evolution::Migration;
use veyndo_app_model::evolution::Step;
use veyndo_app_model::manifest::Manifest;
use veyndo_core::Result;

/// The entities after an upgrade, or why the new package cannot follow the old one.
pub fn shape(old: &Manifest, next: &Manifest, path: Option<&Migration>) -> Result<Vec<Entity>> {
    veyndo_app_model::evolution::shape(&old.entities, &next.entities, path)
        .map_err(model_contract::error)
}

/// The data steps that return the records of `current` to the `earlier` version it replaced, or none
/// when that version could not take them over: it renames back what the upgrade renamed and drops the
/// fields the upgrade added. A model it does not know, a changed field or a value it requires and the
/// current records do not have stay with the current version.
pub fn undone(current: &Manifest, earlier: &Manifest) -> Option<Vec<Step>> {
    let forward = current
        .schema_migrations
        .iter()
        .find(|path| path.from_version == earlier.version);
    let mut steps = Vec::new();
    for step in forward.iter().flat_map(|path| path.steps.iter().rev()) {
        if let Step::Rename { entity, field, to } = step {
            steps.push(Step::Rename {
                entity: entity.clone(),
                field: to.clone(),
                to: field.clone(),
            });
        }
    }
    for entity in &current.entities {
        let before = earlier.entities.iter().find(|e| e.name == entity.name)?;
        let renamed = |name: &str| {
            steps.iter().any(|step| {
                matches!(step, Step::Rename { entity: e, field, .. } if *e == entity.name && field == name)
            })
        };
        let added: Vec<Step> = entity
            .fields
            .iter()
            .filter(|f| !renamed(&f.name) && before.fields.iter().all(|b| b.name != f.name))
            .map(|f| Step::Remove {
                entity: entity.name.clone(),
                field: f.name.clone(),
            })
            .collect();
        steps.extend(added);
    }
    let path = Migration {
        from_version: current.version.clone(),
        steps,
    };
    let left = shape(current, earlier, Some(&path)).ok()?;
    let known = |entity: &str, field: &str| {
        left.iter()
            .any(|e| e.name == entity && e.fields.iter().any(|f| f.name == field))
    };
    let kept = earlier.entities.iter().all(|e| {
        current.entities.iter().all(|c| c.name != e.name)
            || e.fields
                .iter()
                .all(|f| !f.required || known(&e.name, &f.name))
    });
    kept.then_some(path.steps)
}

#[cfg(test)]
mod tests {
    use super::{shape, undone};
    use crate::domain::approval::built_in;
    use veyndo_app_model::manifest::Manifest;

    #[test]
    fn an_unchanged_package_keeps_its_entities_and_a_removed_one_needs_a_migration() {
        let m: Manifest = serde_json::from_str(built_in("engraving").unwrap()).unwrap();
        assert!(!m.entities.is_empty());
        let same = shape(&m, &m, None).unwrap();
        assert_eq!(
            same.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
            m.entities
                .iter()
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>()
        );
        let mut removed = serde_json::from_str::<Manifest>(built_in("engraving").unwrap()).unwrap();
        removed.entities.clear();
        assert!(shape(&m, &removed, None).is_err());
    }

    /// Two versions of one app: `next` changes the `note` model of version 1.0.0.
    fn versions(change: impl FnOnce(&mut serde_json::Value)) -> (Manifest, Manifest) {
        let field = |name: &str, required: bool| serde_json::json!({"name":name,"kind":"string","label":{"en":name},"required":required});
        let mut value: serde_json::Value =
            serde_json::from_str(built_in("engraving").unwrap()).unwrap();
        value["version"] = "1.0.0".into();
        value["entities"] = serde_json::json!([{"name":"note","label":{"en":"Note"},"fields":[field("text", true), field("tag", false)]}]);
        let earlier = serde_json::from_value(value.clone()).unwrap();
        value["version"] = "1.1.0".into();
        change(&mut value);
        (serde_json::from_value(value).unwrap(), earlier)
    }
    fn steps(change: impl FnOnce(&mut serde_json::Value)) -> Option<serde_json::Value> {
        let (current, earlier) = versions(change);
        undone(&current, &earlier).map(|steps| serde_json::to_value(steps).unwrap())
    }

    #[test]
    fn the_way_back_drops_what_was_added_and_renames_back() {
        let extra = serde_json::json!({"name":"color","kind":"string","label":{"en":"Color"}});
        assert_eq!(steps(|_| {}), Some(serde_json::json!([])));
        assert_eq!(
            steps(|v| v["entities"][0]["fields"]
                .as_array_mut()
                .unwrap()
                .push(extra)),
            Some(serde_json::json!([{"op":"remove","entity":"note","field":"color"}]))
        );
        assert_eq!(
            steps(|v| {
                v["entities"][0]["fields"][1]["name"] = "label".into();
                v["schemaMigrations"] = serde_json::json!([{"fromVersion":"1.0.0","steps":[
                    {"op":"rename","entity":"note","field":"tag","to":"label"}]}]);
            }),
            Some(serde_json::json!([{"op":"rename","entity":"note","field":"label","to":"tag"}]))
        );
    }

    #[test]
    fn records_an_earlier_version_cannot_take_over_stay_with_the_current_one() {
        // A model the earlier version does not know, a value it requires and a field it reads differently.
        assert!(
            steps(|v| {
                let mut other = v["entities"][0].clone();
                other["name"] = "photo".into();
                v["entities"].as_array_mut().unwrap().push(other);
            })
            .is_none()
        );
        assert!(
            steps(|v| {
                v["entities"][0]["fields"].as_array_mut().unwrap().remove(0);
                v["schemaMigrations"] = serde_json::json!([{"fromVersion":"1.0.0","steps":[
                {"op":"remove","entity":"note","field":"text"}]}]);
            })
            .is_none()
        );
        assert!(steps(|v| v["entities"][0]["fields"][1]["kind"] = "integer".into()).is_none());
    }
}
