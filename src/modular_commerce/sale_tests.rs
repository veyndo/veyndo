//! What a cart line may say about a published offer, and which price of an offer the order accepts.
use super::{
    AccessTerms, CHOOSE, CURRENCY, DIFFERS, NO_TIME, ONE_OF, OnSale, PRICE, PRODUCT, Part,
    SET_TIME, Sold, TIME, UNPRICED, WHOLE, admit_overall_price, admit_parameters,
};
use crate::ports::orders_kernel::price::LinePrice;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::Result;
use veyndo_host::model_relations::{Composition, OpenParts};
use veyndo_host::profile::CommitmentSpec;
use veyndo_inventory::store::allocations::AllocationRow;
use veyndo_kernel::binding::ModelLock;
use veyndo_kernel::valuation::TaxBasis;
use veyndo_pricing::domain::cart::Item;
use veyndo_pricing::domain::offer::{ChargeKind, CommitmentKind, OfferLineRef, TermWindow};

fn line(spec: Value) -> CommitmentSpec {
    serde_json::from_value(spec).unwrap()
}

/// An offer of a room for a time and access for thirty days, sold at the prices of two products.
fn studio(parameters: Value) -> OnSale {
    let mut stated: BTreeMap<String, Value> = serde_json::from_value(json!({
        "priceProducts": {"room": "room-1", "pass": "pass-1"},
        "accessTerms": {"pass": {"days": 30, "maxUses": 5}},
    }))
    .unwrap();
    stated.extend(serde_json::from_value::<BTreeMap<String, Value>>(parameters).unwrap());
    OnSale {
        id: "offer:studio".into(),
        version: 3,
        model_id: "studio".into(),
        composition: None,
        lines: vec![
            line(
                json!({"lineId": "room", "commitment": "reserve_window", "charge": "once",
                "resourceType": "capacity_window", "resourceKey": "studio-room", "requiresSlot": true}),
            ),
            line(
                json!({"lineId": "pass", "commitment": "grant_access", "charge": "once",
                "resourceType": "entitlement"}),
            ),
        ],
        open: OpenParts::default(),
        same_booking: Vec::new(),
        says: Composition::default(),
        parameters: stated,
    }
}

/// The two cart lines that buy it as published.
fn cart(quantity: u32) -> Vec<Item> {
    let item = |product: &str, offer: Value| Item {
        id: product.into(),
        quantity,
        offer: Some(serde_json::from_value(offer).unwrap()),
    };
    let subject = |source: &str, kind: &str, id: &str| json!({"tenant": "shop", "source": source, "resourceType": kind, "id": id, "version": "1"});
    vec![
        item(
            "room-1",
            json!({"lineId": "room", "offerId": "offer:studio", "offerVersion": 3,
                "subject": subject("inventory", "window", "alloc:a-1"),
                "commitment": {"kind": "reserve_window"}, "charge": {"kind": "once"},
                "term": {"startEpochSecs": 100, "endEpochSecs": 200}}),
        ),
        item(
            "pass-1",
            json!({"lineId": "pass", "offerId": "offer:studio", "offerVersion": 3,
                "subject": subject("orders", "entitlement", "ent-studio-pass"),
                "commitment": {"kind": "grant_access"}, "charge": {"kind": "once"}}),
        ),
    ]
}

fn sold(offer: OnSale, items: &[Item]) -> Sold {
    let parts = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let stated = item.offer.as_ref().unwrap();
            let (spec, slot) = offer.line(&stated.line_id).unwrap();
            Part {
                index,
                line_id: stated.line_id.clone(),
                quantity: item.quantity,
                offer: 0,
                spec: spec.clone(),
                slot,
            }
        })
        .collect();
    Sold {
        offers: vec![offer],
        parts,
    }
}

fn said(result: Result<()>) -> String {
    result.unwrap_err().1
}

#[test]
fn a_line_is_admitted_only_as_the_offer_states_it() {
    let offer = studio(json!({}));
    let admits = |item: &Item, number: Option<&str>| {
        let stated = item.offer.as_ref().unwrap();
        let (spec, _) = offer.line(&stated.line_id).unwrap();
        offer.admits("shop", spec, item, stated, number)
    };
    let items = cart(1);
    assert!(items.iter().all(|item| admits(item, None).is_ok()));

    // The offer can name a product by its number as well.
    let mut numbered = items[0].clone();
    numbered.id = "019a-room".into();
    assert!(admits(&numbered, Some("room-1")).is_ok());
    assert_eq!(said(admits(&numbered, Some("other"))), PRODUCT);

    let changed = |index: usize, change: fn(&mut OfferLineRef)| {
        let mut item = items[index].clone();
        change(item.offer.as_mut().unwrap());
        said(admits(&item, None))
    };
    assert_eq!(
        changed(1, |line| line.commitment = CommitmentKind::Deliver),
        DIFFERS
    );
    assert_eq!(
        changed(1, |line| line.charge = ChargeKind::Milestone {
            schedule: "acceptance".into()
        }),
        DIFFERS
    );
    for change in [
        (|line| line.subject.id = "somebody-elses".into()) as fn(&mut OfferLineRef),
        |line| line.subject.tenant = "other-shop".into(),
        |line| line.subject.resource_type = "product".into(),
        |line| line.subject.version = "2".into(),
    ] {
        assert_eq!(changed(1, change), DIFFERS);
    }
    assert_eq!(changed(0, |line| line.term = None), NO_TIME);
    // How long access runs is a term of the offer, not of the cart.
    let years = |line: &mut OfferLineRef| {
        line.term = Some(TermWindow {
            start_epoch_secs: 100,
            end_epoch_secs: 100_000_000,
        });
    };
    assert_eq!(changed(1, years), SET_TIME);
}

#[test]
fn an_offer_without_a_price_product_is_not_sold() {
    let mut offer = studio(json!({"priceProducts": {}}));
    let items = cart(1);
    let pass = items[1].offer.as_ref().unwrap();
    // A built-in offer prices access with the product that carries its name.
    assert_eq!(
        offer.price_product(&offer.lines[1]).as_deref(),
        Some("ent-studio-pass")
    );
    offer.composition = Some(ModelLock {
        id: "studio@1.0.0".into(),
        model_id: "studio".into(),
        version: "1.0.0".into(),
        digest: String::new(),
        project_lock_digest: String::new(),
        definition: serde_json::from_value(json!({"modelId": "studio", "version": "1.0.0",
            "obligations": [], "edges": [], "parameters": {}, "requiredCapabilities": []}))
        .unwrap(),
    });
    let refused = offer.admits("shop", &offer.lines[1], &items[1], pass, None);
    assert_eq!(said(refused), UNPRICED);
}

#[test]
fn an_offer_is_bought_with_all_of_its_parts() {
    let items = cart(2);
    let whole = sold(studio(json!({})), &items);
    assert_eq!(whole.units().unwrap(), BTreeMap::from([((0, ""), 2)]));
    let one = &items[..1];
    assert_eq!(
        said(sold(studio(json!({})), one).units().map(|_| ())),
        WHOLE
    );
    let mut uneven = cart(2);
    uneven[1].quantity = 1;
    assert_eq!(
        said(sold(studio(json!({})), &uneven).units().map(|_| ())),
        WHOLE
    );
}

#[test]
fn one_part_of_a_choice_is_bought_with_everything_else() {
    let promise = |id: &str| {
        line(
            json!({"lineId": id, "commitment": "provide_service", "charge": "once", "resourceType": "service_milestone"}),
        )
    };
    let group = |parts: &[&str]| parts.iter().map(ToString::to_string).collect::<Vec<_>>();
    let mut offer = studio(json!({}));
    let names = ["hire:a", "hire:b", "kit:a", "kit:b", "start:a", "check:a"];
    offer.lines = names.map(promise).into();
    offer.open = OpenParts {
        choices: vec![group(&["kit", "start"])],
        later: group(&["check"]),
    };
    let says = |lines: &[&str]| {
        let refused = offer.admits_parts(&lines.iter().copied().collect::<BTreeSet<_>>());
        refused.map_err(|refused| refused.1)
    };
    let hire = ["hire:a", "hire:b"];
    let with = |more: &[&'static str]| [&hire[..], more].concat();
    assert_eq!(says(&with(&["kit:a", "kit:b"])), Ok(()));
    assert_eq!(says(&with(&["start:a"])), Ok(()));
    assert_eq!(says(&hire), Err(CHOOSE.into()));
    let both = with(&["kit:a", "kit:b", "start:a"]);
    assert_eq!(says(&both), Err(ONE_OF.into()));
    // Half of the chosen part, or of what everybody takes, is no whole purchase.
    assert_eq!(says(&with(&["kit:a"])), Err(WHOLE.into()));
    assert_eq!(says(&["hire:a", "start:a"]), Err(WHOLE.into()));
    assert!(offer.comes_later("check:a") && !offer.comes_later("checkers:a"));

    // Bought again, the offer brings the part chosen before and never the one that comes later.
    let again = |before: &[&str]| {
        let lines = offer.taken_again(&before.iter().copied().collect())?;
        Some(
            lines
                .into_iter()
                .map(|line| line.line_id.as_str())
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(again(&["kit:a"]), Some(with(&["kit:a", "kit:b"])));
    assert_eq!(again(&["start:a", "check:a"]), Some(with(&["start:a"])));
    assert_eq!(again(&hire), None);
    assert_eq!(again(&["kit:a", "start:a"]), None);

    let priced = |parameters: Value| serde_json::from_value(parameters).unwrap();
    assert!(admit_overall_price(&offer.open, &priced(json!({"taxBps": 1900}))).is_ok());
    let refused = admit_overall_price(&offer.open, &priced(json!({"unitMinor": 1})));
    assert!(said(refused).starts_with("An offer with a choice has no overall price"));
    let whole = OpenParts::default();
    assert!(admit_overall_price(&whole, &priced(json!({"unitMinor": 1}))).is_ok());
}

#[test]
fn every_unit_of_a_pass_brings_its_own_uses() {
    let terms = |quantity: u32, parameters: Value| {
        sold(studio(parameters), &cart(quantity))
            .access("pass")
            .unwrap()
    };
    let one = terms(1, json!({}));
    assert_eq!((one.days, one.max_uses), (Some(30), Some(5)));
    let three = terms(3, json!({}));
    assert_eq!((three.days, three.max_uses), (Some(30), Some(15)));
    let open = terms(3, json!({"accessTerms": {"pass": {"days": 30}}}));
    assert_eq!((open.days, open.max_uses), (Some(30), None));
    let other = sold(studio(json!({})), &cart(2)).access("room").unwrap();
    assert_eq!(other, AccessTerms::default());
}

#[test]
fn a_reserved_window_is_the_one_the_line_books() {
    let items = cart(1);
    let sold = sold(studio(json!({})), &items);
    let window = |change: fn(&mut AllocationRow)| {
        let mut row = AllocationRow {
            id: "a-1".into(),
            resource_key: "studio-room".into(),
            order_id: None,
            starts_at: 100,
            ends_at: 200,
            quantity: 1,
            state: "held".into(),
            expires_at: None,
        };
        change(&mut row);
        sold.admits_windows(&items, &BTreeMap::from([("room".to_string(), row)]))
    };
    assert!(window(|_| {}).is_ok());
    for change in [
        (|row| row.resource_key = "cheap-room".into()) as fn(&mut AllocationRow),
        |row| row.ends_at = 300,
        |row| row.starts_at = 0,
        |row| row.quantity = 2,
    ] {
        assert_eq!(said(window(change)), TIME);
    }
}

#[test]
fn a_price_the_offer_states_binds_the_order() {
    let items = cart(2);
    let price = |line, unit_minor, basis| LinePrice {
        line,
        unit_minor,
        quantity: 2,
        tax_bps: 1900,
        basis,
    };
    let ask = |parameters: Value, currency: &str, prices: Vec<LinePrice>| {
        sold(studio(parameters), &items).admits_prices(currency, || Ok(prices))
    };
    let net = || vec![price(0, 3000, TaxBasis::Net), price(1, 1000, TaxBasis::Net)];
    // Without a price of its own an offer costs what its products cost.
    assert!(ask(json!({}), "EUR", net()).is_ok());
    let stated = json!({"unitMinor": 4000, "taxBps": 1900, "currency": "EUR"});
    assert!(ask(stated.clone(), "eur", net()).is_ok());
    let gross = vec![
        price(0, 3570, TaxBasis::Gross),
        price(1, 1190, TaxBasis::Gross),
    ];
    assert!(ask(stated.clone(), "EUR", gross).is_ok());
    assert_eq!(said(ask(stated.clone(), "USD", net())), CURRENCY);
    let mut cheaper = net();
    cheaper[1].unit_minor = 999;
    assert_eq!(said(ask(stated.clone(), "EUR", cheaper)), PRICE);
    let mut untaxed = net();
    untaxed[0].tax_bps = 0;
    assert_eq!(said(ask(stated.clone(), "EUR", untaxed)), PRICE);
    assert_eq!(said(ask(stated, "EUR", Vec::new())), PRICE);
}

#[test]
fn a_term_nobody_reads_is_refused_by_its_name() {
    let admit = |parameters: Value| {
        let parameters: BTreeMap<String, Value> = serde_json::from_value(parameters).unwrap();
        admit_parameters(&parameters)
    };
    assert!(
        admit(json!({"unitMinor": 1, "taxBps": 1900, "studio::resourceKey": "room", "note_x": 1}))
            .is_ok()
    );
    for (name, known) in [
        ("unit_minor", "unitMinor"),
        ("price_minor", "priceMinor"),
        ("studio::tax_bps", "taxBps"),
        ("price_products", "priceProducts"),
        ("Currency", "currency"),
    ] {
        let refused = said(admit(json!({name: 1})));
        assert!(refused.ends_with(&format!("write '{known}'")), "{refused}");
    }
    assert!(said(admit(json!({"setup_fee_minor": 1}))).starts_with("Unknown price parameter"));
    let terms = |value: Value| admit(json!({"accessTerms": {"pass": value}}));
    assert!(terms(json!({"days": 30})).is_ok());
    assert!(said(terms(json!({"valid_days": 30}))).starts_with("accessTerms"));
    assert!(said(terms(json!({"days": -1}))).starts_with("accessTerms"));
}
