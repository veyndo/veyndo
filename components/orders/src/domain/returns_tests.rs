//! Withdrawals of single pieces and whole orders: which goods stay, which come back, and what they are worth.
use super::returns::{
    Coming, Quantity, RETURNED, Taken, WITHDRAWN, Wanted, at_home, divide, given_back, receive,
    returns, take,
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
        goods_received: false,
    };
    take(order, wanted).unwrap().unwrap()
}

fn refused(order: &Value, parts: &[(&str, u64)]) -> bool {
    let positions = pieces(parts);
    let wanted = Wanted {
        id: "x",
        positions: &positions,
        goods_received: false,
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
        positions: &[],
        goods_received: false,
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
        positions: &[],
        goods_received: true,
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
fn only_articles_of_a_parcel_are_withdrawn_one_by_one() {
    let mut o = both("open");
    o["obligations"] = json!([{"subject":{"id":"lamp"},"fulfilment":{"kind":"rental_handover"}},
        {"subject":{"id":"mug"},"fulfilment":{"kind":"shipment"}}]);
    assert!(refused(&o, &[("lamp", 1)]));
    assert!(!withdraw(&mut o, "w", &[("mug", 3)]).entry.whole);
    // An order without parcels is withdrawn as a whole.
    let mut access = order(Value::Null);
    let taken = withdraw(&mut access, "w", &[]);
    assert!(taken.entry.whole && given_back(&access));
    assert_eq!(taken.free, pieces(&[("lamp", 1), ("mug", 3)]));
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
        assert_eq!(returns(&o), [entry]);
    }
}
