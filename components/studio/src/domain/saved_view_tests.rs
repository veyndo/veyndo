//! What a reader gets of a saved view when a right, an app, a model or a name is gone.
use super::{
    Choice, Column, Definition, Entry, FilterField, Lost, Part, Reason, Resolved, Source, Step,
    picked,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use veyndo_app_platform::domain::extension_fields::{ExtensionField, Standing, Standings};

fn source() -> Source {
    Source {
        name: "usage",
        about: "",
        rights: &["orders.read"],
        filters: vec![
            FilterField::new("model", Entry::Word)
                .of(Choice::all(&["laundry"]))
                .outliving(Reason::Model),
            FilterField::new("state", Entry::Words).of(Choice::all(&["open", "rated"])),
            FilterField::new("since", Entry::Date),
            FilterField::new("paid", Entry::Flag),
            FilterField::new("query", Entry::Text),
            FilterField::new("appFilter", Entry::Fields),
        ],
        columns: vec![
            Column::new("period", &["periodKey"]),
            Column::new("amount", &["totalMinor"]).needing("payments.read"),
        ],
        orders: vec!["created"],
        actions: vec![Step {
            id: "rate",
            right: "orders.write",
        }],
        identity: &["periodKey"],
        resting: false,
    }
}

fn view(value: Value) -> Definition {
    serde_json::from_value(value).unwrap()
}

fn read(view: &Definition, apps: &Standings, rights: &[&str]) -> Resolved {
    view.resolve(&[source()], apps, &|right| rights.contains(&right))
}

const EVERY: &[&str] = &["orders.read", "orders.write", "payments.read"];

fn field(id: &str, indexed: bool) -> (String, Standing) {
    let read = ExtensionField {
        id: id.into(),
        label: json!({"entity": {}, "field": {"en-GB": "Visit"}}),
        kind: "string".into(),
        indexed,
        choices: Vec::new(),
    };
    (id.into(), Standing::Read(read))
}

fn whole() -> Definition {
    view(json!({
        "source": "usage",
        "filter": {"state": ["open"], "model": "laundry"},
        "columns": ["period", "amount", "app:care:plan:visit"],
        "order": {"by": "created", "direction": "desc"},
        "actions": ["rate"]
    }))
}

#[test]
fn a_view_whose_parts_all_stand_is_shown_as_saved() {
    let apps = Standings::from([field("app:care:plan:visit", true)]);
    let resolved = read(&whole(), &apps, EVERY);
    assert_eq!(resolved.lost, Vec::new());
    assert_eq!(resolved.works, whole());
    assert!(resolved.readable);
}

#[test]
fn a_missing_right_takes_its_column_and_step_and_nothing_else() {
    let apps = Standings::from([field("app:care:plan:visit", true)]);
    let resolved = read(&whole(), &apps, &["orders.read"]);
    assert_eq!(resolved.works.columns, ["period", "app:care:plan:visit"]);
    assert_eq!(resolved.works.actions, Vec::<String>::new());
    assert_eq!(resolved.works.filter, whole().filter);
    assert_eq!(
        resolved.lost,
        [
            Lost::new(Part::Column, "amount", Reason::Right).about("payments.read"),
            Lost::new(Part::Action, "rate", Reason::Right).about("orders.write"),
        ]
    );
}

#[test]
fn without_the_right_of_the_list_nothing_of_it_is_read() {
    let resolved = read(&whole(), &Standings::new(), &["payments.read"]);
    assert!(!resolved.readable && resolved.columns.is_empty());
    assert_eq!(
        resolved.lost,
        [Lost::new(Part::Source, "usage", Reason::Right).about("orders.read")]
    );
}

#[test]
fn an_app_field_says_why_it_is_gone() {
    let id = "app:care:plan:visit";
    let lost = |standing: Option<Standing>| {
        let apps = standing
            .map(|one| (id.to_owned(), one))
            .into_iter()
            .collect();
        let mut resolved = read(&whole(), &apps, EVERY);
        assert_eq!(resolved.works.columns, ["period", "amount"]);
        resolved.lost.remove(0)
    };
    let app = |reason| Lost::new(Part::Column, id, reason).about("care");
    assert_eq!(lost(None), app(Reason::App));
    assert_eq!(lost(Some(Standing::Removed)), app(Reason::App));
    assert_eq!(lost(Some(Standing::Dropped)), app(Reason::App));
    assert_eq!(lost(Some(Standing::Withheld)), app(Reason::Right));
}

#[test]
fn a_filter_on_a_model_that_is_no_longer_active_still_finds_its_records() {
    let view =
        view(json!({"source": "usage", "columns": ["period"], "filter": {"model": "kiosk"}}));
    let resolved = read(&view, &Standings::new(), EVERY);
    assert_eq!(resolved.works.filter, view.filter);
    assert_eq!(
        resolved.lost,
        [Lost::new(Part::Filter, "model", Reason::Model)
            .about("kiosk")
            .kept()]
    );
}

#[test]
fn a_word_the_list_no_longer_knows_leaves_the_others_in_place() {
    let filtered = |filter: Value| {
        let view = view(json!({"source": "usage", "columns": ["period"], "filter": filter}));
        let resolved = read(&view, &Standings::new(), EVERY);
        (json!(resolved.works.filter), resolved.lost.len())
    };
    assert_eq!(
        filtered(json!({"state": ["open", "parked"]})),
        (json!({"state": ["open"]}), 1)
    );
    // Nothing of the filter is left, so the list is not narrowed by it and says so.
    assert_eq!(filtered(json!({"state": ["parked"]})), (json!({}), 1));
    assert_eq!(filtered(json!({"colour": "red"})), (json!({}), 1));
    assert_eq!(filtered(json!({"paid": "yes"})), (json!({}), 1));
    assert_eq!(filtered(json!({"since": "yesterday"})), (json!({}), 1));
    let typed = json!({"since": "2026-12-01", "paid": false, "query": "bike"});
    assert_eq!(filtered(typed.clone()), (typed, 0));
}

#[test]
fn a_filter_on_an_app_field_needs_the_field_to_be_searchable() {
    let filter = json!([{"app": "care", "entity": "plan", "field": "visit", "value": "x"}]);
    let view = view(json!({"source":"usage","columns":["period"],"filter":{"appFilter":filter}}));
    let id = "app:care:plan:visit";
    assert_eq!(view.app_fields(), BTreeSet::from([id.to_owned()]));
    let narrowed = |indexed| {
        let resolved = read(&view, &Standings::from([field(id, indexed)]), EVERY);
        (resolved.works.filter.len(), resolved.lost.len())
    };
    assert_eq!(narrowed(true), (1, 0));
    assert_eq!(narrowed(false), (0, 1));
}

#[test]
fn a_model_that_no_longer_makes_such_records_leaves_the_recorded_ones_readable() {
    let mut resting = source();
    resting.resting = true;
    let resolved = whole().resolve(&[resting], &Standings::new(), &|_| true);
    assert!(resolved.readable);
    assert_eq!(
        resolved.lost[0],
        Lost::new(Part::Source, "usage", Reason::Model).kept()
    );
    let unknown = view(json!({"source": "ledger", "columns": ["period"]}));
    let resolved = read(&unknown, &Standings::new(), EVERY);
    assert!(!resolved.readable && resolved.lost[0].reason == Reason::Unknown);
}

#[test]
fn a_definition_carries_no_query_right_or_row() {
    assert!(whole().validate().is_ok());
    for field in ["tenant", "sql", "rows", "permissions", "limit"] {
        let mut value = json!(whole());
        value[field] = json!("foreign");
        assert!(serde_json::from_value::<Definition>(value).is_err());
    }
    for (field, value) in [
        ("columns", json!([])),
        ("columns", json!(["period", "period"])),
        ("columns", json!(["period; DROP TABLE orders"])),
        ("actions", json!(["rate", "rate"])),
        ("filter", json!({"state": []})),
        ("filter", json!({"query": "  "})),
        ("filter", json!({"state": {"$ne": "open"}})),
        ("source", json!("")),
    ] {
        let mut changed = json!(whole());
        changed[field] = value;
        assert!(view(changed.clone()).validate().is_err(), "{changed}");
    }
}

#[test]
fn only_the_named_values_of_a_row_are_shown() {
    let row = json!({
        "id": "o1", "token": "t", "payment": {"state": "paid", "reference": "r"},
        "deliveries": [{"state": "open", "address": "a"}, {"state": "shipped"}], "note": null
    });
    assert_eq!(
        picked(
            &row,
            &[
                "id",
                "payment.state",
                "deliveries.state",
                "note",
                "missing.value"
            ]
        ),
        json!({"id":"o1","payment":{"state":"paid"},"deliveries":[{"state":"open"},{"state":"shipped"}],"note":null})
    );
}
