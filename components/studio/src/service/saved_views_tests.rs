//! Who may change a view, which parts a save accepts and what of a row leaves the server.
use super::{app_values, check_change, refuse_invented, shown_row, store};
use crate::domain::saved_view::{Column, Definition, Source, Step};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_app_platform::domain::extension_fields::Standings;
use veyndo_core::StatusCode;

fn reader(manages: bool) -> store::Reader {
    store::Reader {
        user: "ada".into(),
        role: "warehouse".into(),
        manages,
    }
}

fn saved(own: bool, role: Option<&str>) -> store::SavedView {
    store::SavedView {
        id: "due".into(),
        titles: BTreeMap::new(),
        definition: serde_json::from_value(json!({
            "source":"rentals","columns":["machine","colour"],"filter":{"state":["parked"]}
        }))
        .unwrap(),
        shared_role: role.map(ToOwned::to_owned),
        own,
        revision: 2,
    }
}

#[test]
fn sharing_belongs_to_who_manages_the_team() {
    let allowed = |before: Option<&store::SavedView>, manages, role| {
        check_change(before, &reader(manages), role).is_ok()
    };
    assert!(allowed(None, false, None));
    assert!(!allowed(None, false, Some("warehouse")));
    assert!(allowed(None, true, Some("warehouse")));
    // The author takes a view back without the right to share it, and nobody else makes it theirs.
    let mine = saved(true, Some("warehouse"));
    assert!(allowed(Some(&mine), false, None));
    assert!(!allowed(Some(&mine), false, Some("warehouse")));
    let theirs = saved(false, Some("warehouse"));
    assert!(!allowed(Some(&theirs), true, None));
    assert!(allowed(Some(&theirs), true, Some("sales")));
    assert!(!allowed(Some(&theirs), false, Some("warehouse")));
}

#[test]
fn a_lost_part_may_stay_in_a_view_and_cannot_be_put_into_one() {
    let source = Source {
        name: "rentals",
        about: "",
        rights: &[],
        filters: Vec::new(),
        columns: vec![Column::new("machine", &["resourceKey"])],
        orders: Vec::new(),
        actions: Vec::new(),
        identity: &["id"],
        resting: false,
    };
    let before = saved(true, None);
    let now = before
        .definition
        .resolve(&[source], &Standings::new(), &|_| true);
    assert_eq!(now.lost.len(), 2);
    assert!(refuse_invented(&now, Some(&before)).is_ok());
    let refused = refuse_invented(&now, None).unwrap_err();
    assert_eq!(refused.0, StatusCode::BAD_REQUEST);
}

#[test]
fn a_row_carries_the_chosen_columns_steps_and_app_fields() {
    let source = Source {
        name: "splits",
        about: "",
        rights: &[],
        filters: Vec::new(),
        columns: vec![
            Column::new("shares", &["shares"]),
            Column::new("total", &["grossMinor"]),
        ],
        orders: Vec::new(),
        actions: vec![
            Step {
                id: "release",
                right: "payments.manage",
            },
            Step {
                id: "refund",
                right: "payments.manage",
            },
        ],
        identity: &["orderId"],
        resting: false,
    };
    let row = json!({
        "orderId": "o1", "grossMinor": 900, "revision": 4,
        "actions": [{"id": "refund"}],
        "shares": [{"partyId": "p", "actions": [{"id": "release"}]}]
    });
    let shown = |columns: Value, actions: Value| {
        let view: Definition =
            serde_json::from_value(json!({"source":"splits","columns":columns,"actions":actions}))
                .unwrap();
        let resolved = view.resolve(std::slice::from_ref(&source), &Standings::new(), &|_| true);
        shown_row(&row, &source, &resolved)
    };
    assert_eq!(
        shown(json!(["shares"]), json!(["release"])),
        json!({"orderId":"o1","actions":[],"shares":[{"partyId":"p","actions":[{"id":"release"}]}]})
    );
    assert_eq!(
        shown(json!(["shares", "total"]), json!([])),
        json!({"orderId":"o1","grossMinor":900,"actions":[],"shares":[{"partyId":"p","actions":[]}]})
    );
}

#[test]
fn an_app_record_shows_the_chosen_fields_only() {
    let extension = json!({
        "app":"care","entity":"plan","label":{"en-GB":"Care plan"},"language":{"mainLocale":"en-GB"},
        "readAction":"plans","model":{"name":"plan","extends":{"field":"order"},"fields":[
            {"name":"visit","kind":"string"},{"name":"note","kind":"string"}]},
        "record":{"id":"r1","visit":"2026-12-22","note":"private"}
    });
    let shown = app_values(&extension, &["app:care:plan:visit"]).unwrap();
    assert_eq!(shown["record"], json!({"visit":"2026-12-22"}));
    assert_eq!(shown["model"]["fields"].as_array().unwrap().len(), 1);
    assert!(shown.get("readAction").is_none());
    assert_eq!(app_values(&extension, &["app:care:visit:visit"]), None);
}
