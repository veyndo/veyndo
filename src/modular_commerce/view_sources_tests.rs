//! The lists of business records as a saved view sees them.
use super::{ActiveModels, Definition, Kind, Page, operations, query, source};
use crate::modular_commerce::offers;
use serde_json::json;
use veyndo_core::record_page::RecordFilter;
use veyndo_inventory::store::record_lists::PoolRecord;

fn models() -> ActiveModels {
    ActiveModels::of(&[
        ("tools", &["loan_and_return"]),
        ("laundry", &["meter_usage"]),
    ])
}

#[test]
fn every_list_names_its_parts_once_and_its_steps_have_a_right() {
    for kind in Kind::ALL {
        let source = source(kind, &models());
        let mut ids: Vec<&str> = source.columns.iter().map(|one| one.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), source.columns.len(), "{}", source.name);
        assert_eq!(
            source.actions.len(),
            operations(kind).len(),
            "{}",
            source.name
        );
        assert!(!source.identity.is_empty());
    }
}

#[test]
fn a_list_no_active_model_makes_records_for_rests() {
    assert!(!source(Kind::Rentals, &models()).resting);
    assert!(source(Kind::Splits, &models()).resting);
    let rentals = source(Kind::Rentals, &models());
    let model = &rentals.filters[0];
    let choices: Vec<&str> = model.choices.iter().map(|one| one.value.as_str()).collect();
    assert_eq!(choices, ["tools", "active", "unassigned"]);
}

#[test]
fn a_view_asks_the_list_for_what_it_names() {
    let view: Definition = serde_json::from_value(json!({
        "source": "rentals", "columns": ["machine"],
        "filter": {"model": "tools", "state": ["reserved", "handed_over"], "risk": ["overdue"], "due": "today"},
        "order": {"by": "end", "direction": "asc"}
    }))
    .unwrap();
    let page = Page {
        zone: "Europe/Berlin".into(),
        after: String::new(),
        limit: Some(5),
    };
    let asked: RecordFilter = query(&view, &page)
        .filter(Kind::Rentals, &models(), chrono::DateTime::UNIX_EPOCH)
        .unwrap();
    assert_eq!(asked.states.unwrap(), ["reserved", "handed_over"]);
    assert_eq!(asked.risks.unwrap(), ["overdue"]);
    assert_eq!(asked.models.unwrap()[0], "tools");
    assert!(asked.ends_from.is_some() && asked.sorted.ascending);
    assert_eq!((asked.limit, asked.after), (5, None));
}

#[test]
fn every_step_a_record_offers_is_a_step_of_its_list() {
    let every = |_: &str| true;
    let known = |kind| -> Vec<&str> { operations(kind).into_iter().map(|(id, _)| id).collect() };
    let pool = PoolRecord {
        resource_key: "drill".into(),
        total_capacity: 2,
        unit: "unit".into(),
        taken: 0,
        upcoming: 0,
    };
    for offer in offers::pool(&every, &pool) {
        assert!(known(Kind::Pools).contains(&offer.id));
    }
    for offer in offers::settle(&every, "a", 1, None) {
        assert!(known(Kind::Agreements).contains(&offer.id));
    }
}
