//! What a running plan was shown of the installed apps, compared with what the same request reads now: a newer
//! version of a record is a later edit that a proposal is merged with; a record, action or app that is gone is withdrawn.
use serde::Deserialize;
use serde_json::Value;
use veyndo_core::document::{lenient, lenient_list, view};

/// An installed app as its planning context shows it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct App {
    app: Value,
    actions: Value,
    intelligence: Value,
    #[serde(deserialize_with = "lenient_list")]
    records: Vec<Entity>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Entity {
    entity: Value,
    #[serde(deserialize_with = "lenient")]
    records: Page,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Page {
    #[serde(deserialize_with = "lenient_list")]
    elements: Vec<Row>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Row {
    id: Value,
}

/// Whether anything a saved context showed is no longer offered: an app, its actions and model contract, or a record.
pub fn withdrawn(saved: &Value, now: &Value) -> bool {
    let apps = |v: &Value| Some(v.as_array()?.iter().map(view).collect::<Vec<App>>());
    match (apps(saved), apps(now)) {
        (Some(saved), Some(now)) => !saved.iter().all(|a| now.iter().any(|b| offers(b, a))),
        _ => saved != now,
    }
}
fn offers(now: &App, saved: &App) -> bool {
    now.app == saved.app
        && now.actions == saved.actions
        && now.intelligence == saved.intelligence
        && saved.records.iter().all(|entity| {
            let current = now.records.iter().find(|e| e.entity == entity.entity);
            let ids = current.map(|e| &e.records.elements);
            let kept = |row: &Row| ids.is_some_and(|rows| rows.iter().any(|r| r.id == row.id));
            entity.records.elements.iter().all(kept)
        })
}

#[cfg(test)]
mod tests {
    use super::withdrawn;
    use serde_json::{Value, json};

    fn context(actions: Value, rows: Value) -> Value {
        json!([{"app":"site_builder","actions":actions,"intelligence":null,
            "records":[{"entity":"pages","records":{"elements":rows}}]}])
    }

    #[test]
    fn a_later_edit_is_not_a_withdrawal() {
        let save = json!([{"name":"save_page"}]);
        let home = json!({"id":"home","revision":1,"title":"Shop"});
        let saved = context(save.clone(), json!([home]));
        assert!(!withdrawn(&saved, &saved));
        let edited = json!([{"id":"about","revision":1},{"id":"home","revision":2,"title":"New"}]);
        assert!(!withdrawn(&saved, &context(save.clone(), edited)));
        // The record is gone, the action changed, the entity or the app is no longer offered.
        assert!(withdrawn(
            &saved,
            &context(save, json!([{"id":"about","revision":1}]))
        ));
        assert!(withdrawn(&saved, &context(json!([]), json!([home]))));
        assert!(withdrawn(
            &saved,
            &json!([{"app":"site_builder","actions":[{"name":"save_page"}],"intelligence":null,"records":[]}])
        ));
        assert!(withdrawn(&saved, &json!([])) && withdrawn(&saved, &json!(null)));
    }
}
