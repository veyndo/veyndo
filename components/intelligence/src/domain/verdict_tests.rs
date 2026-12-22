//! What a verdict may rest on: only entries the caller's index holds, the closest ones weighed before anything is built.
use super::{
    Availability, Entry, Need, NeedIndex, NextStep, Refusal, Said, Stated, VerdictKind, schema,
    settle,
};
use serde_json::{Value, json};
use veyndo_core::StatusCode;

fn entry(id: &str, availability: Availability) -> Entry {
    let app = id
        .strip_prefix("app.")
        .and_then(|rest| rest.split('.').next())
        .map(str::to_owned);
    let names = match id {
        "app.slack" => vec!["slack".into(), "Slack-Benachrichtigungen".into()],
        "app.engraving" => vec!["engraving".into(), "Produktpersonalisierung".into()],
        _ => vec![],
    };
    Entry {
        view: Some(if app.is_some() { "apps" } else { "automation" }.into()),
        id: id.into(),
        availability,
        app,
        title: None,
        drafted: id == "automation.save",
        names,
    }
}
fn index(slack: Availability) -> NeedIndex {
    NeedIndex {
        readable: true,
        entries: vec![
            entry("marketing", Availability::Native),
            entry("automation.save", Availability::Native),
            entry("app.slack", slack),
            entry("app.slack.notify", slack),
            entry("app.engraving", Availability::Installable),
        ],
        withheld: vec![],
    }
}
fn need<'a>(text: &'a str, index: &'a NeedIndex) -> Need<'a> {
    Need {
        text,
        index,
        rests_on: &[],
        changes: false,
        opens: None,
        private: false,
        may_develop: true,
    }
}
fn said(value: Value) -> Option<Stated> {
    Some(serde_json::from_value(value).unwrap())
}
fn verdict(kind: &str, entries: &[&str]) -> Option<Stated> {
    said(json!({"kind":kind,"entries":entries,"reason":"Because.","refusal":null,"work":null}))
}
fn build(app: &str, brief: &str, entries: &[&str]) -> Option<Stated> {
    said(
        json!({"kind":"build","entries":entries,"reason":"Nothing fits.","refusal":null,"work":{"app":app,"brief":brief}}),
    )
}
fn refused(stated: Option<Stated>, need: &Need<'_>) -> String {
    let error = settle(stated, "", need).unwrap_err();
    assert_eq!(error.0, StatusCode::BAD_REQUEST);
    error.1
}

const ALERT: &str = "Benachrichtige das Team in Slack bei großen Bestellungen";

#[test]
fn every_verdict_leads_to_its_own_next_step() {
    let active = index(Availability::Active);
    let mut alert = need(ALERT, &active);
    let v = settle(
        verdict("combine", &["automation.save", "app.slack.notify"]),
        "",
        &alert,
    )
    .unwrap()
    .unwrap();
    assert_eq!(v.next_step, NextStep::Workspace);
    alert.private = true;
    let v = settle(verdict("use", &["marketing"]), "", &alert)
        .unwrap()
        .unwrap();
    assert_eq!(
        v.next_step,
        NextStep::Open {
            view: "automation".into()
        }
    );
    for (state, step) in [
        (
            Availability::Installable,
            NextStep::Install {
                app: "slack".into(),
            },
        ),
        (
            Availability::Inactive,
            NextStep::Activate {
                app: "slack".into(),
            },
        ),
    ] {
        let missing = index(state);
        let v = settle(
            verdict("install", &["marketing", "app.slack"]),
            "",
            &need(ALERT, &missing),
        )
        .unwrap()
        .unwrap();
        assert_eq!(v.next_step, step);
    }
    let v = settle(
        build(
            "warranty_cards",
            "Print a warranty card per order.",
            &["marketing"],
        ),
        "",
        &need("Warranty cards for every order", &active),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        v.next_step,
        NextStep::Develop {
            app: "warranty_cards".into()
        }
    );
    let v = settle(
        said(json!({"kind":"refuse","entries":[],"reason":"No.","refusal":"unsafe","work":null})),
        "",
        &need("Delete all invoices", &active),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        (v.next_step, v.refusal),
        (NextStep::None, Some(Refusal::Unsafe))
    );
}

#[test]
fn what_exists_is_not_built_again() {
    let installable = index(Availability::Installable);
    let alert = need(ALERT, &installable);
    // The index was not in front of the model: it names nothing, or invents an entry.
    assert!(refused(build("team_alerts", "Alert the team.", &[]), &alert).contains("app.slack"));
    assert!(
        refused(
            build("team_alerts", "Alert the team.", &["app.alerts"]),
            &alert
        )
        .contains("does not offer")
    );
    // The app the need names is not left out silently.
    assert!(
        refused(
            build("team_alerts", "Alert the team.", &["marketing"]),
            &alert
        )
        .contains("app.slack")
    );
    // An existing identifier is never built a second time.
    assert!(
        refused(
            build("engraving", "Engrave.", &["app.engraving"]),
            &need("Gravur", &installable)
        )
        .contains("already exists")
    );
    // Weighed and found insufficient is a reason to build.
    assert!(
        settle(
            build("team_alerts", "Alert by pager.", &["app.slack"]),
            "",
            &alert
        )
        .is_ok()
    );
    let mut hidden = index(Availability::Installable);
    hidden.readable = false;
    hidden.entries.retain(|e| e.app.is_none());
    assert!(
        refused(
            build("team_alerts", "Alert the team.", &["marketing"]),
            &need(ALERT, &hidden)
        )
        .contains("readable system index")
    );
}

#[test]
fn an_app_without_the_right_is_neither_offered_nor_rebuilt() {
    let mut limited = index(Availability::Installable);
    limited
        .entries
        .retain(|e| e.app.as_deref() != Some("slack"));
    limited
        .withheld
        .push(vec!["slack".into(), "Slack-Benachrichtigungen".into()]);
    let alert = need(ALERT, &limited);
    assert!(refused(verdict("install", &["app.slack"]), &alert).contains("does not offer"));
    let message = refused(
        build("team_alerts", "Alert the team.", &["marketing"]),
        &alert,
    );
    assert!(message.contains("missingRight") && !message.contains("slack"));
    let mut reader = need("Warranty cards", &limited);
    reader.may_develop = false;
    assert!(
        refused(
            build("warranty_cards", "Print cards.", &["marketing"]),
            &reader
        )
        .contains("missingRight")
    );
}

#[test]
fn changes_decide_between_use_and_combine_and_never_refuse() {
    let active = index(Availability::Active);
    let one = ["automation.save".to_owned()];
    let two = ["automation.save".to_owned(), "app.slack.notify".to_owned()];
    let mut alert = need(ALERT, &active);
    alert.changes = true;
    alert.rests_on = &one;
    let v = settle(None, "Flow", &alert).unwrap().unwrap();
    assert_eq!(
        (v.kind, v.derived, v.next_step, v.reason.as_str()),
        (VerdictKind::Use, true, NextStep::Review, "Flow")
    );
    assert!(refused(verdict("install", &["app.slack"]), &alert).contains("propose no changes"));
    alert.rests_on = &two;
    let v = settle(verdict("use", &[]), "", &alert).unwrap().unwrap();
    assert_eq!(
        (v.kind, v.derived, v.entries.len()),
        (VerdictKind::Combine, false, 2)
    );
    // A question without a need ends without a verdict, unless the proposal itself opens or changes something.
    assert_eq!(
        settle(None, "Three orders today", &need("How many?", &active)).unwrap(),
        None
    );
    let question = || verdict("question", &[]);
    assert_eq!(question().unwrap().kind(), None);
    assert_eq!(
        settle(question(), "", &need("How many?", &active)).unwrap(),
        None
    );
    let v = settle(question(), "Flow", &alert).unwrap().unwrap();
    assert_eq!((v.kind, v.derived), (VerdictKind::Combine, true));
}

#[test]
fn changes_count_for_a_caller_who_may_only_propose_them() {
    // An agent key may prepare a price but never save a product, so its index does not hold that operation.
    let active = index(Availability::Active);
    let rests_on = ["merchant.product.save".to_owned()];
    let mut price = need("Clearance price for the notebook", &active);
    price.changes = true;
    price.rests_on = &rests_on;
    for (stated, derived) in [(verdict("use", &[]), false), (None, true)] {
        let v = settle(stated, "12 EUR", &price).unwrap().unwrap();
        assert_eq!(
            (v.kind, v.derived, v.next_step, v.entries[0].id.as_str()),
            (
                VerdictKind::Use,
                derived,
                NextStep::Review,
                "merchant.product.save"
            )
        );
    }
    let other = refused(verdict("use", &["merchant.product.update"]), &price);
    assert!(other.contains("does not offer"));
}

#[test]
fn a_composed_draft_may_rest_on_more_entries_than_a_verdict_may_name() {
    let active = index(Availability::Active);
    let long: Vec<String> = (0..9).map(|n| format!("app.gifts.step_{n}")).collect();
    let mut work = need(ALERT, &active);
    work.changes = true;
    work.rests_on = &long;
    for stated in [verdict("combine", &["automation.save"]), None] {
        let v = settle(stated, "Nine steps", &work).unwrap().unwrap();
        assert_eq!(v.kind, VerdictKind::Combine);
        assert!(v.entries.len() >= long.len(), "{:?}", v.entries);
    }
}

#[test]
fn a_brief_fits_the_build_that_reads_it() {
    let active = index(Availability::Active);
    let wrap = need("Wrap presents", &active);
    let stated = |brief: String| build("gift_wrap", &brief, &["marketing"]);
    let v = settle(stated("ü".repeat(4000)), "", &wrap)
        .unwrap()
        .unwrap();
    assert_eq!(v.kind, VerdictKind::Build);
    // 3000 characters of three bytes are more than a build accepts.
    assert!(refused(stated("包".repeat(3000)), &wrap).contains("8000 bytes"));
}

#[test]
fn a_model_must_say_what_a_message_is() {
    let schema = schema();
    assert_eq!(schema["type"], "object", "An empty verdict is no answer");
    let kinds = schema["properties"]["kind"]["enum"].as_array().unwrap();
    for kind in kinds {
        assert!(
            serde_json::from_value::<Said>(kind.clone()).is_ok(),
            "{kind}"
        );
    }
    assert_eq!(kinds.len(), 7);
}

#[test]
fn incomplete_answers_are_refused() {
    let active = index(Availability::Active);
    let any = need("Something", &active);
    for (stated, reason) in [
        (
            json!({"kind":"later","entries":["marketing"],"reason":"x"}),
            "A verdict is",
        ),
        (
            json!({"kind":"use","entries":["marketing"],"reason":" "}),
            "needs its reason",
        ),
        (
            json!({"kind":"use","entries":[],"reason":"x"}),
            "names the entry",
        ),
        (
            json!({"kind":"combine","entries":["marketing","marketing"],"reason":"x"}),
            "at least two",
        ),
        (
            json!({"kind":"use","entries":["app.engraving"],"reason":"x"}),
            "install",
        ),
        (
            json!({"kind":"install","entries":["app.slack"],"reason":"x"}),
            "already runs",
        ),
        (
            json!({"kind":"refuse","entries":[],"reason":"x"}),
            "states its refusal",
        ),
        (
            json!({"kind":"build","entries":["marketing"],"reason":"x"}),
            "brief",
        ),
        (
            json!({"kind":"build","entries":["marketing"],"reason":"x","work":{"app":"Not An Id","brief":"x"}}),
            "identifier",
        ),
    ] {
        let message = refused(said(stated.clone()), &any);
        assert!(message.contains(reason), "{stated}: {message}");
    }
}

/// The index with one offer of another shop that was found for the need.
fn offered() -> NeedIndex {
    let mut index = index(Availability::Active);
    index.entries.push(Entry {
        title: Some("Packing checklist".into()),
        view: None,
        ..entry("shared.offer-1", Availability::Shared)
    });
    index
}

#[test]
fn an_offer_of_another_shop_is_taken_over_and_never_installed_or_built_again() {
    let index = offered();
    let packing = need("A checklist at the packing station", &index);
    let v = settle(
        verdict("reuse", &["orders", "shared.offer-1"]),
        "",
        &packing,
    );
    assert!(v.is_err(), "an invented entry beside it is still refused");
    let v = settle(verdict("reuse", &["shared.offer-1"]), "", &packing)
        .unwrap()
        .unwrap();
    assert_eq!(v.kind, VerdictKind::Reuse);
    assert_eq!(
        json!(v.next_step),
        json!({"kind":"reuse","capability":"offer-1"})
    );
    assert_eq!(v.entries[0].title.as_deref(), Some("Packing checklist"));
    for (kind, reason) in [("use", "is reuse"), ("install", "is reuse")] {
        let said = refused(verdict(kind, &["shared.offer-1"]), &packing);
        assert!(said.contains(reason), "{said}");
    }
    assert!(refused(verdict("reuse", &["marketing"]), &packing).contains("the shared entry"));
    // Development comes after the offer was weighed.
    let brief = "Keep a checklist per order.";
    let said = refused(build("packing_list", brief, &["marketing"]), &packing);
    assert!(
        said.contains("shared.offer-1") && said.contains("reuse"),
        "{said}"
    );
    let weighed = build("packing_list", brief, &["marketing", "shared.offer-1"]);
    assert_eq!(
        settle(weighed, "", &packing).unwrap().unwrap().kind,
        VerdictKind::Build
    );
    // An offer rests on no change of this shop.
    let changes = Need {
        changes: true,
        ..need("A checklist", &index)
    };
    assert!(refused(verdict("reuse", &["shared.offer-1"]), &changes).contains("no changes"));
}
