//! Withdrawals of single pieces and whole orders, and goods that come back without one: which stay, which come back, what they are worth and which go into the stock.
use super::returns::{
    Coming, Quantity, RETURNED, Taken, WITHDRAWN, Wanted, accepted_again, agreed_parcels, at_home,
    bring_back, divide, given_back, price_left, receive, restock, returned_minor, returns,
    sold_lines, take, wholly_withdrawn, with_buyer, withdrawn_articles, without_goods,
};
use serde_json::{Value, json};

fn pieces(parts: &[(&str, u64)]) -> Vec<Quantity> {
    parts
        .iter()
        .map(|(id, quantity)| Quantity {
            id: (*id).into(),
            quantity: *quantity,
        })
        .collect()
}

/// Three mugs for 10.00 and one lamp for 25.00, sent for 4.90.
fn order(parcels: Value) -> Value {
    json!({"id":"o","state":"in_progress","money":{"minor":3990,"currency":{"code":"EUR","scale":2}},
        "cart":{"price":{"taxStatus":"gross"},"lineItems":[
            {"id":"mug","referencedId":"mug","quantity":3,"price":{"totalPrice":10.0,"calculatedTaxes":[{"tax":1.6}]}},
            {"id":"lamp","referencedId":"lamp","quantity":1,"price":{"totalPrice":25.0,"calculatedTaxes":[{"tax":4.0}]}}]},
        "deliveries":parcels})
}

fn both(state: &str) -> Value {
    order(
        json!([{"state":state,"positions":[{"id":"mug","quantity":3},{"id":"lamp","quantity":1}]}]),
    )
}

fn withdraw(order: &mut Value, id: &str, parts: &[(&str, u64)]) -> Taken {
    let positions = pieces(parts);
    let wanted = Wanted {
        id,
        positions: &positions,
        parts: &[],
        goods_received: false,
        from_buyer: false,
        restock: None,
    };
    take(order, wanted).unwrap().unwrap()
}

fn refused(order: &Value, parts: &[(&str, u64)]) -> bool {
    let positions = pieces(parts);
    let wanted = Wanted {
        id: "x",
        parts: &[],
        positions: &positions,
        goods_received: false,
        from_buyer: false,
        restock: None,
    };
    take(&mut order.clone(), wanted).is_err()
}

fn states(order: &Value) -> Vec<&str> {
    let parcels = order["deliveries"].as_array().unwrap();
    parcels
        .iter()
        .map(|parcel| parcel["state"].as_str().unwrap())
        .collect()
}

#[test]
fn a_whole_withdrawal_keeps_every_parcel_that_did_not_leave() {
    let mut o = both("open");
    let taken = withdraw(&mut o, "w", &[]);
    assert_eq!(states(&o), [WITHDRAWN]);
    assert!(taken.entry.whole && taken.entry.received() && given_back(&o));
    assert_eq!(taken.value_minor, 3990, "the delivery is paid back as well");
    assert_eq!(taken.free, pieces(&[("lamp", 1), ("mug", 3)]));
    let again = Wanted {
        id: "w2",
        parts: &[],
        positions: &[],
        goods_received: false,
        from_buyer: false,
        restock: None,
    };
    assert_eq!(take(&mut o, again).unwrap(), None);
}

#[test]
fn single_pieces_stay_in_a_parcel_of_their_own_and_the_rest_still_leaves() {
    let mut o = both("open");
    let taken = withdraw(&mut o, "w", &[("mug", 1)]);
    assert_eq!(states(&o), ["open", WITHDRAWN]);
    assert_eq!(
        o["deliveries"][0]["positions"],
        json!([{"id":"mug","quantity":2},{"id":"lamp","quantity":1}])
    );
    assert_eq!(
        o["deliveries"][1]["positions"],
        json!([{"id":"mug","quantity":1}])
    );
    assert!(!taken.entry.whole && !given_back(&o));
    assert_eq!(
        (taken.value_minor, taken.free),
        (333, pieces(&[("mug", 1)]))
    );
    // The pieces of a line add up to its price, and nobody withdraws more than there is.
    assert!(
        refused(&o, &[("mug", 3)]) && refused(&o, &[("vase", 1)]) && refused(&o, &[("mug", 0)])
    );
    assert_eq!(withdraw(&mut o, "w2", &[("mug", 2)]).value_minor, 667);
    // The last article ends the contract.
    let last = withdraw(&mut o, "w3", &[("lamp", 1)]);
    assert!(last.entry.whole && given_back(&o));
    assert_eq!(
        last.value_minor, 3990,
        "the credit of the others was not divided here"
    );
}

#[test]
fn goods_that_left_come_back_first_and_then_their_parcel_is_over() {
    let mut o = order(json!([
        {"state":"delivered","positions":[{"id":"mug","quantity":2}]},
        {"state":"open","positions":[{"id":"mug","quantity":1},{"id":"lamp","quantity":1}]}]));
    // What is still here is taken first.
    let taken = withdraw(&mut o, "w", &[("mug", 2)]);
    assert_eq!(taken.free, pieces(&[("mug", 1)]));
    assert_eq!(
        taken.entry.coming,
        [Coming {
            delivery_index: 0,
            id: "mug".into(),
            quantity: 1
        }]
    );
    assert!(!taken.entry.received());
    assert_eq!(states(&o), ["delivered", "open", WITHDRAWN]);
    assert!(receive(&mut o, "unknown").is_err());
    assert!(receive(&mut o, "w").unwrap().received());
    assert_eq!(states(&o)[0], "delivered", "one mug stayed with the buyer");
    assert!(receive(&mut o, "w").is_err(), "goods come back once");
    withdraw(&mut o, "w2", &[("mug", 1)]);
    receive(&mut o, "w2").unwrap();
    assert_eq!(states(&o)[0], RETURNED);
    // Only what never left is sellable again when the rest is cancelled.
    assert_eq!(at_home(&o), Some(pieces(&[("lamp", 1)])));
    assert_eq!(at_home(&both("open")), None);
}

#[test]
fn goods_that_are_back_already_end_the_return_at_once() {
    let mut o = both("shipped");
    let wanted = Wanted {
        id: "w",
        parts: &[],
        positions: &[],
        goods_received: true,
        from_buyer: false,
        restock: None,
    };
    let taken = take(&mut o, wanted).unwrap().unwrap();
    assert!(taken.entry.received() && taken.entry.coming.len() == 2);
    assert!(taken.free.is_empty(), "the shop looks at them first");
    assert_eq!(states(&o), [RETURNED]);
}

#[test]
fn a_booked_parcel_has_to_be_released_by_its_carrier_first() {
    let mut o = both("open");
    o["deliveries"][0]["booking"] = json!({"sourceApp":"dhl"});
    assert!(refused(&o, &[]) && refused(&o, &[("lamp", 1)]));
    // A printed label stays with what still leaves.
    let mut o = both("open");
    o["deliveries"][0]["label"] = json!({"id":"doc"});
    withdraw(&mut o, "w", &[("lamp", 1)]);
    assert!(o["deliveries"][0]["label"].is_object() && o["deliveries"][1]["label"].is_null());
}

#[test]
fn what_is_lent_booked_or_granted_is_withdrawn_with_the_whole_order() {
    // A promise names the article, or the lent resource at the place of its line.
    for subject in ["lamp", "gear"] {
        let mut o = both("open");
        o["obligations"] = json!([{"subject":{"id":"mug"},"fulfilment":{"kind":"shipment"}},
            {"subject":{"id":subject},"fulfilment":{"kind":"rental_handover"}}]);
        assert!(refused(&o, &[("lamp", 1)]), "{subject}");
        assert!(!withdraw(&mut o, "w", &[("mug", 3)]).entry.whole);
    }
    // An order without parcels is withdrawn as a whole.
    let mut access = order(Value::Null);
    let taken = withdraw(&mut access, "w", &[]);
    assert!(taken.entry.whole && given_back(&access));
    assert_eq!(taken.free, pieces(&[("lamp", 1), ("mug", 3)]));
}

#[test]
fn a_parcel_that_lists_only_access_neither_leaves_nor_comes_back() {
    let with_access = |state: &str| {
        let mut o = both(state);
        o["obligations"] = json!([{"subject":{"id":"mug"},"fulfilment":{"kind":"shipment"}},
            {"subject":{"id":"ent-lamp"},"fulfilment":{"kind":"entitlement"}}]);
        o
    };
    assert_eq!(without_goods(&both("open")), [false]);
    assert_eq!(without_goods(&with_access("open")), [false]);
    // The goods stay here; what is left of the parcel waits for nothing.
    let mut o = with_access("open");
    withdraw(&mut o, "w", &[("mug", 3)]);
    assert_eq!(states(&o), ["open", WITHDRAWN]);
    assert_eq!(without_goods(&o), [true, false]);
    // Only goods come back, and with them the parcel is over although it lists the access.
    let mut o = with_access("delivered");
    withdraw(&mut o, "w", &[("mug", 3)]);
    receive(&mut o, "w").unwrap();
    assert_eq!(states(&o), [RETURNED]);
    let rest = withdraw(&mut o, "all", &[]);
    assert!(rest.entry.whole && rest.entry.received() && rest.entry.coming.is_empty());
    assert_eq!(rest.entry.positions, pieces(&[("lamp", 1)]));
    let taken = withdraw(&mut with_access("shipped"), "w", &[]);
    assert_eq!(
        taken.entry.coming,
        [Coming {
            delivery_index: 0,
            id: "mug".into(),
            quantity: 3
        }]
    );
    // An article that is sold as goods as well travels.
    let mut o = with_access("open");
    o["obligations"] = json!([{"subject":{"id":"lamp"},"fulfilment":{"kind":"shipment"}},
        {"subject":{"id":"lamp"},"fulfilment":{"kind":"entitlement"}}]);
    o["deliveries"][0]["positions"] = json!([{"id":"lamp","quantity":2}]);
    assert_eq!(without_goods(&o), [false]);
}

#[test]
fn net_prices_include_their_taxes() {
    let mut o = both("open");
    o["cart"]["price"]["taxStatus"] = json!("net");
    assert_eq!(withdraw(&mut o, "w", &[("lamp", 1)]).value_minor, 2900);
}

#[test]
fn unpaid_money_is_waived_and_paid_money_goes_back() {
    for ((open, paid, promised), wanted) in [
        ((3990, 0, 0), (2500, 0)),
        ((0, 3990, 0), (0, 2500)),
        ((990, 3000, 0), (990, 1510)),
        // Another withdrawal already takes most of what was paid.
        ((0, 3990, 3000), (0, 990)),
        ((-100, 3990, 0), (0, 2500)),
    ] {
        let mut o = both("open");
        let taken = withdraw(&mut o, "w", &[("lamp", 1)]);
        let entry = divide(&mut o, &taken, (open, paid, promised)).unwrap();
        assert_eq!((entry.credit_minor, entry.refund_minor), wanted);
        assert_eq!(returned_minor(&o), wanted.0 + wanted.1);
        assert_eq!(returns(&o), [entry]);
    }
}

#[test]
fn an_article_in_no_parcel_is_withdrawn_like_any_other() {
    let guide = ["lamp"];
    let parcel = json!([{"state":"open","positions":[{"id":"mug","quantity":3}]}]);
    let mut o = order(parcel.clone());
    let taken = withdraw(&mut o, "a", &[("lamp", 1)]);
    assert!(!taken.entry.whole && taken.entry.received());
    assert_eq!(
        (taken.value_minor, taken.free),
        (2500, pieces(&[("lamp", 1)]))
    );
    assert_eq!(states(&o), ["open"]);
    assert!(withdrawn_articles(&o, &guide) && !withdrawn_articles(&o, &["mug"]));
    assert!(refused(&o, &[("lamp", 1)]));
    assert!(withdraw(&mut o, "b", &[("mug", 3)]).entry.whole);

    let mut o = order(parcel);
    assert!(!withdraw(&mut o, "a", &[("mug", 3)]).entry.whole);
    assert!(!withdrawn_articles(&o, &guide) && !withdrawn_articles(&o, &["other"]));
}

#[test]
fn a_booked_part_in_no_parcel_goes_with_the_whole_order_or_as_a_part() {
    let booked = |parcels: Value| {
        let mut o = order(parcels);
        o["obligations"] = json!([
            {"lineId":"day:goods","subject":{"id":"mug"},"fulfilment":{"kind":"shipment"}},
            {"lineId":"day:room","subject":{"id":"window-7"},"fulfilment":{"kind":"capacity_reservation"}}]);
        o
    };
    // Nothing of this order travels, and a withdrawal still names what it takes.
    let mut o = booked(json!([]));
    let taken = withdraw(&mut o, "w", &[]);
    assert!(taken.entry.whole && taken.entry.received() && given_back(&o));
    assert_eq!(taken.entry.positions, pieces(&[("lamp", 1), ("mug", 3)]));
    assert_eq!(taken.value_minor, 3990);
    let sent = json!([{"state":"open","positions":[{"id":"mug","quantity":3}]}]);
    let mut o = booked(sent.clone());
    assert!(refused(&o, &[("lamp", 1)]));
    let goods = withdraw(&mut o, "w", &[("mug", 3)]);
    assert!(!goods.entry.whole && states(&o) == [WITHDRAWN]);
    // The part of the offer goes alone when it is named as one.
    let mut o = booked(sent);
    let part = Wanted {
        id: "p",
        positions: &[],
        parts: &["lamp".to_owned()],
        goods_received: false,
        from_buyer: false,
        restock: None,
    };
    let taken = take(&mut o, part).unwrap().unwrap();
    assert_eq!(taken.entry.positions, pieces(&[("lamp", 1)]));
    assert!(!taken.entry.whole && states(&o) == ["open"]);
}

/// A marketplace names the goods of an order only once: its parcel lists none.
#[test]
fn a_parcel_that_lists_nothing_holds_what_no_other_parcel_lists() {
    let mut whole = order(json!([{"state":"open"}]));
    let taken = withdraw(&mut whole, "w", &[]);
    assert_eq!(states(&whole), [WITHDRAWN]);
    assert_eq!(
        (taken.entry.positions, taken.free),
        (
            pieces(&[("lamp", 1), ("mug", 3)]),
            pieces(&[("lamp", 1), ("mug", 3)])
        )
    );

    let mut part =
        order(json!([{"state":"open","positions":[{"id":"lamp","quantity":1}]},{"state":"open"}]));
    withdraw(&mut part, "w", &[("mug", 1)]);
    assert_eq!(states(&part), ["open", "open", WITHDRAWN]);
    assert_eq!(
        part["deliveries"][1]["positions"],
        json!([{"id":"mug","quantity":2}])
    );
    assert!(refused(&part, &[("mug", 3)]));

    let mut sent = order(json!([{"state":"shipped"}]));
    assert_eq!(at_home(&sent), Some(vec![]));
    let taken = withdraw(&mut sent, "w", &[]);
    assert!(!taken.entry.received() && taken.free.is_empty());
    receive(&mut sent, "w").unwrap();
    assert_eq!(states(&sent), [RETURNED]);

    // What the buyer gets in another way is in no parcel.
    let mut mixed = order(json!([{"state":"open"}]));
    mixed["obligations"] = json!([{"subject":{"id":"lamp"},"fulfilment":{"kind":"appointment"}}]);
    let taken = withdraw(&mut mixed, "w", &[("mug", 3)]);
    assert!(!taken.entry.whole && states(&mixed) == [WITHDRAWN]);
}

#[test]
fn an_accepted_withdrawal_is_repeated_with_the_same_pieces_only() {
    let positions = |parts: &[(&str, u64)]| pieces(parts);
    let again = |order: &Value, parts: &[(&str, u64)], goods_received: bool| {
        let positions = positions(parts);
        let wanted = Wanted {
            id: "w",
            parts: &[],
            positions: &positions,
            goods_received,
            from_buyer: false,
            restock: None,
        };
        accepted_again(order, wanted).is_ok()
    };
    let mut o = both("shipped");
    withdraw(&mut o, "w", &[("mug", 1)]);
    assert!(again(&o, &[("mug", 1)], false) && !again(&o, &[("mug", 2)], false));
    assert!(
        !again(&o, &[], false),
        "without pieces it covers everything"
    );
    assert!(!again(&o, &[("mug", 1)], true));
    receive(&mut o, "w").unwrap();
    assert!(again(&o, &[("mug", 1)], true));
    let mut o = both("open");
    withdraw(&mut o, "w", &[]);
    assert!(again(&o, &[], false) && again(&o, &[("lamp", 1), ("mug", 3)], false));
    assert!(!again(&o, &[("lamp", 1)], false));
}

#[test]
fn the_agreed_parcels_have_every_piece_that_was_withdrawn() {
    let mut o = order(json!([
        {"id":"p","state":"open","positions":[{"id":"mug","quantity":3},{"id":"lamp","quantity":1}]}
    ]));
    let agreed = agreed_parcels(&o).unwrap();
    withdraw(&mut o, "w1", &[("mug", 1)]);
    o["deliveries"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"split","state":"open","positions":[{"id":"mug","quantity":1}]}));
    o["deliveries"][0]["positions"][0]["quantity"] = json!(1);
    withdraw(&mut o, "w2", &[("lamp", 1)]);
    assert_eq!(states(&o), ["open", WITHDRAWN, "open", WITHDRAWN]);
    assert!(!wholly_withdrawn(&o));
    let parcels = agreed_parcels(&o).unwrap();
    assert_eq!(parcels.len(), 2);
    assert_eq!(
        parcels[0]["positions"],
        json!([{"id":"mug","quantity":2},{"id":"lamp","quantity":1}])
    );
    assert_eq!(parcels[1], o["deliveries"][2]);
    assert_eq!(
        agreed[0]["positions"],
        both("open")["deliveries"][0]["positions"]
    );
}

/// A machine for 150.00 with access for 10.00 and a kit for 15.00, all sold as one offer.
fn hire() -> Value {
    let line = |article: &str, price: f64| {
        json!({"id": article, "referencedId": article, "quantity": 1,
            "price": {"totalPrice": price, "calculatedTaxes": []}})
    };
    let promise = |line: &str, kind: &str, subject: &str| json!({"lineId": line, "fulfilment": {"kind": kind}, "subject": {"id": subject}});
    let all: Vec<Value> = ["machine", "access", "kit"]
        .iter()
        .map(|id| json!({"id": id, "quantity": 1}))
        .collect();
    json!({"id": "h", "state": "placed", "money": {"minor": 17500, "currency": {"code": "EUR", "scale": 2}},
        "cart": {"price": {"taxStatus": "gross"}, "lineItems": [line("machine", 150.0), line("access", 10.0), line("kit", 15.0)]},
        "obligations": [promise("rental:loan", "reservation", "window"), promise("club:open", "entitlement", "right"), promise("box:goods", "shipment", "kit")],
        "deliveries": [{"state": "open", "positions": all}]})
}

fn end(order: &mut Value, id: &str, named: &[(&str, u64)], parts: &[&str]) -> Option<Taken> {
    let positions = pieces(named);
    let parts: Vec<String> = parts.iter().map(|part| (*part).to_owned()).collect();
    let wanted = Wanted {
        id,
        positions: &positions,
        parts: &parts,
        goods_received: false,
        from_buyer: false,
        restock: None,
    };
    take(order, wanted).unwrap()
}

#[test]
fn a_part_of_an_offer_goes_as_a_whole_and_with_what_belongs_to_it() {
    let mut o = hire();
    assert!(refused(&o, &[("machine", 1)]) && refused(&o, &[("access", 1)]));
    let left = |o: &Value, article: &str| price_left(o, &[article.to_owned()]).unwrap();
    assert_eq!((left(&o, "machine"), left(&o, "access")), (15000, 1000));

    let taken = end(&mut o, "w", &[("machine", 1)], &["machine", "access"]).unwrap();
    assert_eq!((taken.value_minor, taken.entry.whole), (16000, false));
    assert_eq!(
        taken.entry.positions,
        pieces(&[("access", 1), ("machine", 1)])
    );
    assert_eq!(taken.entry.along, pieces(&[("access", 1)]));
    // The kit still leaves, and what was withdrawn has nothing to come back.
    assert!(taken.entry.received() && states(&o).contains(&"open") && !given_back(&o));
    assert_eq!((left(&o, "machine"), left(&o, "kit")), (0, 1500));
    let sold = sold_lines(&o);
    let sold: Vec<(&str, u64, bool)> = (sold.iter())
        .map(|line| (line.line.as_str(), line.left, line.shared))
        .collect();
    assert_eq!(
        sold,
        [
            ("rental:loan", 0, false),
            ("club:open", 0, false),
            ("box:goods", 1, false)
        ]
    );
    // Accepted once more with the same words, it is the same withdrawal.
    let again = |named: &[(&str, u64)]| {
        let positions = pieces(named);
        let wanted = Wanted {
            id: "w",
            positions: &positions,
            parts: &[],
            goods_received: false,
            from_buyer: false,
            restock: None,
        };
        accepted_again(&o, wanted).is_ok()
    };
    assert!(again(&[("machine", 1)]) && !again(&[("kit", 1)]));

    // With its last part the whole order is over, and what is left of its price goes back.
    let last = end(&mut o, "w2", &[], &["kit"]).unwrap();
    assert!(last.entry.whole && last.entry.along.is_empty() && given_back(&o));
}

/// Goods the merchant took back at the till, with their price going back as well.
fn brought(
    order: &mut Value,
    id: &str,
    parts: &[(&str, u64)],
    restock: Option<&[Quantity]>,
) -> Taken {
    let positions = pieces(parts);
    let wanted = Wanted {
        id,
        positions: &positions,
        parts: &[],
        goods_received: true,
        from_buyer: true,
        restock,
    };
    take(order, wanted).unwrap().unwrap()
}

#[test]
fn goods_that_are_back_are_taken_from_what_left_and_never_from_what_is_still_here() {
    let mut o = order(json!([
        {"state":"delivered","positions":[{"id":"mug","quantity":2}]},
        {"state":"open","positions":[{"id":"mug","quantity":1},{"id":"lamp","quantity":1}]}]));
    assert_eq!(with_buyer(&o, true), pieces(&[("mug", 2)]));
    let taken = brought(&mut o, "b", &[("mug", 1)], Some(&pieces(&[("mug", 1)])));
    assert_eq!((taken.value_minor, taken.free.len()), (333, 0));
    assert!(taken.entry.received() && !taken.entry.undecided);
    assert_eq!(taken.entry.sellable(), pieces(&[("mug", 1)]));
    assert_eq!(states(&o), ["delivered", "open"]);
    assert_eq!(with_buyer(&o, false), pieces(&[("mug", 1)]));
    // The second mug ends its parcel, and the open one does not count as goods that are back.
    let last = brought(&mut o, "b2", &[("mug", 1)], None);
    assert!(last.entry.undecided && !last.entry.whole);
    assert_eq!(states(&o), [RETURNED, "open"]);
    let positions = pieces(&[("mug", 1)]);
    let more = Wanted {
        id: "b3",
        positions: &positions,
        parts: &[],
        goods_received: true,
        from_buyer: true,
        restock: None,
    };
    assert!(take(&mut o.clone(), more).is_err());
    assert_eq!(withdraw(&mut o, "w", &[("mug", 1)]).free, positions);
}

#[test]
fn goods_come_back_without_ending_their_contract_and_can_be_withdrawn_later() {
    let mut o = both("delivered");
    let entry = bring_back(&mut o, "b", &pieces(&[("mug", 2)])).unwrap();
    assert!(entry.received() && entry.undecided && entry.positions.is_empty());
    assert_eq!(entry.pieces(), pieces(&[("mug", 2)]));
    assert_eq!((entry.refund_minor, returned_minor(&o)), (0, 0));
    // They are with the buyer no more, but still paid for.
    assert_eq!(with_buyer(&o, true), pieces(&[("lamp", 1), ("mug", 1)]));
    assert!(bring_back(&mut o.clone(), "c", &pieces(&[("mug", 2)])).is_err());
    assert!(refused(&o, &[("mug", 4)]));
    let some = withdraw(&mut o.clone(), "w", &[("mug", 3)]);
    assert_eq!(some.value_minor, 1000);
    assert_eq!(
        some.entry.pieces(),
        pieces(&[("mug", 1)]),
        "only one has to travel"
    );
    assert!(!some.entry.whole);
    let whole = withdraw(&mut o.clone(), "w", &[]);
    assert!(whole.entry.whole && whole.value_minor == 3990);
    assert_eq!(whole.entry.positions, pieces(&[("lamp", 1), ("mug", 3)]));
    assert_eq!(whole.entry.pieces(), pieces(&[("lamp", 1), ("mug", 1)]));
    // Everything named piece by piece is the same as everything.
    assert!(
        withdraw(&mut o, "w", &[("mug", 3), ("lamp", 1)])
            .entry
            .whole
    );
    let everything = pieces(&[("mug", 3), ("lamp", 1)]);
    let mut kept = both("delivered");
    bring_back(&mut kept, "b", &everything).unwrap();
    assert_eq!(states(&kept), [RETURNED]);
    let paid = withdraw(&mut kept, "w", &[]);
    assert!(paid.entry.received() && given_back(&kept) && paid.free.is_empty());
}

#[test]
fn a_parcel_that_is_under_way_comes_back_with_its_price_only() {
    let mut o = both("shipped");
    assert_eq!(with_buyer(&o, true), pieces(&[]));
    assert_eq!(with_buyer(&o, false), pieces(&[("lamp", 1), ("mug", 3)]));
    assert!(bring_back(&mut o.clone(), "b", &pieces(&[("mug", 1)])).is_err());
    let taken = brought(&mut o, "b", &[("mug", 3), ("lamp", 1)], None);
    assert!(taken.entry.whole && taken.value_minor == 3990);
    assert_eq!(states(&o), [RETURNED]);
}

#[test]
fn the_stock_decision_is_made_once_and_only_about_goods_that_are_back() {
    let mut o = both("delivered");
    withdraw(&mut o, "w", &[("mug", 2)]);
    let one = pieces(&[("mug", 1)]);
    assert!(restock(&mut o.clone(), "w", &one).is_err(), "not back yet");
    receive(&mut o, "w").unwrap();
    for wrong in [
        pieces(&[("mug", 3)]),
        pieces(&[("lamp", 1)]),
        pieces(&[("mug", 0)]),
        pieces(&[("mug", 1), ("mug", 1)]),
    ] {
        assert!(restock(&mut o.clone(), "w", &wrong).is_err(), "{wrong:?}");
    }
    let mut damaged = o.clone();
    assert_eq!(
        restock(&mut damaged, "w", &[]).unwrap().restocked,
        Some(vec![])
    );
    assert_eq!(
        restock(&mut o, "w", &one).unwrap().restocked,
        Some(one.clone())
    );
    for decided in [&mut o, &mut damaged] {
        assert!(restock(decided, "w", &one).is_err());
    }
}

#[test]
fn only_the_sold_pieces_of_an_article_that_is_lent_as_well_come_back_here() {
    let o = json!({"money":{"minor":5000,"currency":{"scale":2}},"cart":{"lineItems":[
            {"id":"lift","quantity":2},{"id":"other","referencedId":"lift","quantity":1}]},
        "obligations":[{"lineId":"a","subject":{"id":"lift"},"fulfilment":{"kind":"shipment"}},
            {"lineId":"b","subject":{"id":"lift"},"fulfilment":{"kind":"rental"}}],
        "deliveries":[{"state":"delivered","positions":[{"id":"lift","quantity":3}]}]});
    assert_eq!(with_buyer(&o, true), pieces(&[("lift", 2)]));
    let hired = hire();
    assert!(with_buyer(&hired, false).is_empty(), "{hired}");
}

#[test]
fn an_article_that_two_lines_sell_is_priced_line_by_line() {
    let mut o = json!({"money":{"minor":3500,"currency":{"scale":2}},"cart":{"price":{"taxStatus":"gross"},"lineItems":[
            {"id":"a","referencedId":"mug","quantity":1,"price":{"totalPrice":10.0}},
            {"id":"b","referencedId":"mug","quantity":2,"price":{"totalPrice":15.0}},
            {"id":"lamp","quantity":1,"price":{"totalPrice":10.0}}]},
        "deliveries":[{"state":"delivered","positions":[{"id":"mug","quantity":3},{"id":"lamp","quantity":1}]}]});
    assert_eq!(
        withdraw(&mut o.clone(), "w", &[("mug", 3)]).value_minor,
        2500
    );
    let each = ["w1", "w2", "w3"].map(|id| withdraw(&mut o, id, &[("mug", 1)]).value_minor);
    assert_eq!(each, [1000, 750, 750]);
}
