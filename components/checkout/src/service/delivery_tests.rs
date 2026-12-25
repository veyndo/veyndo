//! What a cart of booked, hired, metered, granted and sold lines costs to ship and by which day its goods arrive.
use super::{DeliveryDays, dates_in, enrich, promise};
use crate::domain::cart_quote::quote;
use chrono_tz::Tz;
use serde_json::{Value, json};
use veyndo_pricing::catalog::Product;
use veyndo_shop::Settings;
use veyndo_shop::types::cart::StoredCart;

/// 12 August 2027, half past midnight in Berlin and still the day before in UTC.
const START: i64 = 1_818_023_400;

fn product(id: &str, extra: Value, days: u32) -> Product {
    serde_json::from_value(json!({
        "extra":extra,"id":id,"name":id,"category":"","description":"","price":10.0,
        "tax_rate":19.0,"stock":5,"revision":1,"list_price":null,"regulation_price":null,
        "reference_price":null,"advanced_prices":[],"min_purchase":1,"purchase_steps":1,
        "max_purchase":null,"parent_id":null,"options":{},"media":[],"properties":{},
        "delivery_days":days
    }))
    .unwrap()
}

fn part(id: &str, commitment: Value) -> Value {
    let booked = matches!(
        commitment["kind"].as_str(),
        Some("reserve_window" | "loan_and_return")
    );
    let term = booked.then(|| json!({"startEpochSecs":START,"endEpochSecs":START + 36_000}));
    json!({"id":id,"quantity":1,"offer":{"lineId":id,"offerId":"offer:day","offerVersion":1,
        "subject":{"tenant":"demo","source":"inventory","resourceType":"window","id":id,"version":"1"},
        "commitment":commitment,"charge":{"kind":"once"},"term":term}})
}

fn cart(items: &[Value], method: &str) -> StoredCart {
    StoredCart {
        id: "c1".into(),
        tenant: "demo".into(),
        token: "t".into(),
        data: serde_json::from_value(
            json!({"items":items,"group":"consumer","email":null,"company":null,
            "session":"s","buyer":null,"order":null,
            "checkout":{"country":"DE","shippingMethodId":method,"paymentMethodId":"demo-card"}}),
        )
        .unwrap(),
        revision: 3,
        status: "open".into(),
    }
}

fn settings() -> Settings {
    serde_json::from_str(include_str!("../../../../fixtures/demo-settings.json")).unwrap()
}

fn delivered(items: &[Value], method: &str, adjustment: i64) -> veyndo_core::Result<Value> {
    let ps = [
        product("room", json!({}), 9),
        product("camera", json!({}), 9),
        product("light", json!({}), 9),
        product("power", json!({}), 9),
        product("films", json!({}), 9),
        product("beans", json!({}), 1),
        product("mug", json!({}), 3),
        product("ebook", json!({"digital":true}), 9),
    ];
    let (c, s) = (cart(items, method), settings());
    let mut q = quote(&c, &ps, &s)?;
    q["appShippingAdjustmentMinor"] = json!(adjustment);
    enrich(q, &c, &ps, &s, 7)
}

fn stays() -> Vec<Value> {
    vec![
        part("room", json!({"kind":"reserve_window"})),
        part("light", json!({"kind":"custom","code":"provide_service"})),
        part("power", json!({"kind":"process_usage"})),
        part("films", json!({"kind":"grant_access"})),
    ]
}

#[test]
fn an_offer_of_which_nothing_travels_has_no_method_no_shipping_cost_and_no_day() {
    // Not even a method the shop does not have any more, or the surcharge of an app, stops or costs anything.
    for method in ["standard", "gone", ""] {
        let q = delivered(&stays(), method, 500).unwrap();
        assert_eq!(q["requiresShipping"], false);
        assert_eq!(q["deliveries"], json!([]));
        assert_eq!(q["shippingMethodOptions"], json!([]));
        assert_eq!(q["availableShippingMethods"], json!([]));
        assert_eq!(q["shippingCosts"]["totalPrice"], 0.0);
        assert_eq!(q["price"]["totalPrice"], q["price"]["positionPrice"]);
        assert!(!q["availablePaymentMethods"].as_array().unwrap().is_empty());
    }
    let ebook = json!({"id":"ebook","quantity":1});
    assert_eq!(
        delivered(&[ebook], "standard", 0).unwrap()["requiresShipping"],
        false
    );
}

#[test]
fn hired_goods_keep_a_method_and_arrive_when_their_booked_time_begins() {
    let mut items = stays();
    items.push(part("camera", json!({"kind":"loan_and_return"})));
    assert!(delivered(&items, "gone", 0).is_err());
    let q = delivered(&items, "standard", 0).unwrap();
    assert_eq!(q["requiresShipping"], true);
    assert_eq!(q["shippingCosts"]["totalPrice"], 4.9);
    let deliveries = q["deliveries"].as_array().unwrap();
    assert_eq!(deliveries.len(), 1);
    let date = json!({"earliest":"2027-08-11","latest":"2027-08-11","basis":"booked-start","startsAt":START});
    assert_eq!(deliveries[0]["deliveryDate"], date);
    let positions = deliveries[0]["positions"].as_array().unwrap();
    assert_eq!(positions.len(), 1);
    assert_eq!(positions[0]["id"], "camera");
    // An order names the day its buyer has when the time begins.
    let mut placed = q["deliveries"].clone();
    dates_in(&mut placed, Tz::Europe__Berlin).unwrap();
    assert_eq!(placed[0]["deliveryDate"]["latest"], "2027-08-12");
    assert_eq!(placed[0]["deliveryDate"]["startsAt"], START);
}

#[test]
fn a_booked_start_is_promised_only_where_the_goods_can_be_there_by_then() {
    let camera = [part("camera", json!({"kind":"loan_and_return"}))];
    let promised = |earliest: &str, latest: &str| {
        let mut placed = delivered(&camera, "standard", 0).unwrap()["deliveries"].clone();
        promise(
            &mut placed[0],
            DeliveryDays::counted(earliest.into(), latest.into()),
        )
        .unwrap();
        // The order keeps what the cart said, also in the buyer's own time zone.
        dates_in(&mut placed, Tz::UTC).unwrap();
        placed[0]["deliveryDate"].clone()
    };
    let booked = json!({"earliest":"2027-08-11","latest":"2027-08-11","basis":"booked-start","startsAt":START});
    assert_eq!(promised("2027-08-02", "2027-08-04"), booked);
    assert_eq!(promised("2027-08-11", "2027-08-13"), booked);
    let late = json!({"earliest":"2027-08-12","latest":"2027-08-14","basis":"calendar-days"});
    assert_eq!(promised("2027-08-12", "2027-08-14"), late);
}

#[test]
fn goods_that_leave_now_and_hired_ones_are_two_deliveries_and_one_shipping_price() {
    let items = [
        part("camera", json!({"kind":"loan_and_return"})),
        part("beans", json!({"kind":"deliver"})),
        json!({"id":"mug","quantity":1}),
        json!({"id":"ebook","quantity":1}),
    ];
    let q = delivered(&items, "standard", 0).unwrap();
    let deliveries = q["deliveries"].as_array().unwrap();
    let holds = |delivery: &Value| {
        let positions = delivery["positions"].as_array().unwrap().iter();
        positions
            .map(|p| p["id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    // What leaves now is counted from today, so its day follows with the clock of the shop.
    assert_eq!(holds(&deliveries[0]), ["mug"]);
    assert!(deliveries[0]["deliveryDate"].is_null());
    assert_eq!(
        deliveries[0]["deliveryTime"],
        json!({"minDays":3,"maxDays":4})
    );
    assert_eq!(
        deliveries[0]["shippingCosts"]["totalPrice"],
        q["shippingCosts"]["totalPrice"]
    );
    // The beans are sold with the hire and are needed with it.
    assert_eq!(holds(&deliveries[1]), ["camera", "beans"]);
    assert_eq!(deliveries[1]["deliveryDate"]["startsAt"], START);
    assert_eq!(deliveries[1]["shippingCosts"]["totalPrice"], 0);
    // Naming the buyer's day touches booked deliveries alone.
    let mut placed = q["deliveries"].clone();
    dates_in(&mut placed, Tz::Europe__Berlin).unwrap();
    assert_eq!(placed[0], deliveries[0]);
}
