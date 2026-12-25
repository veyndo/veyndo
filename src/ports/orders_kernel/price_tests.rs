//! What the agreement of an order states: positions, tax split and basis from its document, and the due date of each step.
use super::{OrderPrice, Origin, due_rules, promised_day};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_kernel::obligation_dag::ObligationNode;
use veyndo_kernel::terms::{DueRule, PositionPrice};
use veyndo_kernel::traits::ValuationPort;
use veyndo_kernel::valuation::{SettledTaxValuation, TaxBasis, ValuationInput};
use veyndo_orders::domain::kernel_steps::{LineKind, order_blueprint};
use veyndo_orders::domain::obligations::Obligation;

fn promise(line: &str, kind: &str, term: Option<(i64, i64)>) -> Obligation {
    serde_json::from_value(json!({
        "id": format!("o:{line}"), "orderId": "o", "lineId": line, "quantity": 1, "fulfilledQuantity": 0,
        "state": "pending", "fulfilment": {"kind": kind},
        "subject": {"tenant": "t", "source": "inventory", "resourceType": "thing", "id": line, "version": "1"},
        "term": term.map(|(start, end)| json!({"startEpochSecs": start, "endEpochSecs": end})),
    }))
    .unwrap()
}

fn tax(rate: f64, tax: f64, price: f64) -> Value {
    json!({"taxRate": rate, "tax": tax, "price": price})
}

fn amounts(price: &OrderPrice) -> Vec<(&str, u32, i64, u64, i64, i64)> {
    price
        .positions
        .iter()
        .map(|position| {
            let PositionPrice::Amount(amount) = &position.price else {
                panic!("an order states amounts");
            };
            (
                position.key.as_str(),
                position.tax_bps,
                amount.unit_minor,
                amount.quantity,
                amount.total_minor,
                amount.tax_minor,
            )
        })
        .collect()
}

/// The price rule of an order gives back the total and the tax of the cart.
fn priced(price: &OrderPrice) -> (i64, i64) {
    let priced = SettledTaxValuation::new()
        .evaluate(ValuationInput {
            selection_key: "order:o".into(),
            unit_minor: price.stated_minor(),
            quantity: 1,
            usage_units: 0,
            tax_bps: price.highest_rate(),
            currency: "EUR".into(),
            time_epoch_secs: 1,
            context: BTreeMap::from([
                veyndo_kernel::terms::settled_taxes(&price.taxes),
                (
                    SettledTaxValuation::BASIS.to_string(),
                    price.basis.as_str().to_string(),
                ),
            ]),
        })
        .unwrap();
    (priced.total_minor, priced.tax_minor)
}

#[test]
fn a_gross_cart_states_its_lines_and_the_shipping_by_tax_rate() {
    let order = json!({"cart": {
        "price": {"taxStatus": "gross", "currencyScale": 2, "totalPrice": 47.05, "tax": 5.41},
        "lineItems": [
            {"id": "shirt", "quantity": 2, "price": {"unitPrice": 11.9, "totalPrice": 23.8, "calculatedTaxes": [tax(19., 3.8, 23.8)]}},
            {"id": "book", "quantity": 1, "price": {"unitPrice": 18.35, "totalPrice": 18.35, "calculatedTaxes": [tax(7., 1.2, 18.35)]}},
        ],
        "shippingCosts": {"unitPrice": 4.9, "totalPrice": 4.9, "calculatedTaxes": [tax(19., 0.44, 2.77), tax(7., 0.14, 2.12)]},
    }});
    let lines = [promise("goods", "shipment", None)];
    let price = OrderPrice::of(&order, &lines, "EUR", 4_705);
    // The promise names its line; the cent the split leaves over belongs to its last rate.
    assert_eq!(
        amounts(&price),
        [
            ("goods", 1_900, 1_190, 2, 2_380, 380),
            ("book", 700, 1_835, 1, 1_835, 120),
            ("shipping:1900", 1_900, 277, 1, 277, 44),
            ("shipping:700", 700, 213, 1, 213, 14),
        ]
    );
    assert_eq!(price.basis, TaxBasis::Gross);
    assert_eq!(priced(&price), (4_705, 558));
    assert_eq!(price.highest_rate(), 1_900);
}

#[test]
fn a_net_cart_adds_its_tax_and_a_currency_without_minor_units_has_none() {
    let order = json!({"cart": {
        "price": {"taxStatus": "net", "currencyScale": 2, "tax": 38.93},
        "lineItems": [{"id": "desk", "quantity": 2, "price": {"unitPrice": 100, "totalPrice": 200, "calculatedTaxes": [tax(19., 38., 200.)]}}],
        // Shipping is a gross amount in every cart; its unit price follows the buyer.
        "shippingCosts": {"unitPrice": 4.9, "totalPrice": 5.83, "calculatedTaxes": [tax(19., 0.93, 5.83)]},
    }});
    let price = OrderPrice::of(&order, &[], "EUR", 24_383);
    assert_eq!(
        amounts(&price),
        [
            ("desk", 1_900, 10_000, 2, 23_800, 3_800),
            ("shipping", 1_900, 490, 1, 583, 93),
        ]
    );
    assert_eq!((price.basis, price.stated_minor()), (TaxBasis::Net, 20_490));
    assert_eq!(priced(&price), (24_383, 3_893));

    let yen = json!({"cart": {
        "price": {"currencyScale": 0},
        "lineItems": [{"id": "tea", "quantity": 1, "price": {"unitPrice": 1080, "totalPrice": 1080, "calculatedTaxes": [tax(8., 80., 1080.)]}}],
    }});
    let price = OrderPrice::of(&yen, &[], "JPY", 1_080);
    assert_eq!(amounts(&price), [("tea", 800, 1_080, 1, 1_080, 80)]);
    assert_eq!(price.minor_digits, Some(0));
}

#[test]
fn positions_always_add_up_to_the_order() {
    let line = |id: &str| json!({"id": id, "quantity": 1, "price": {"unitPrice": 10, "totalPrice": 10, "calculatedTaxes": [tax(19., 1.6, 10.)]}});
    let order =
        json!({"cart": {"price": {"currencyScale": 2}, "lineItems": [line("a"), line("a")]}});
    let price = OrderPrice::of(&order, &[], "EUR", 1_950);
    assert_eq!(
        amounts(&price),
        [
            ("a", 1_900, 1_000, 1, 1_000, 160),
            ("a#2", 1_900, 1_000, 1, 1_000, 160),
            ("adjustment", 0, -50, 1, -50, 0),
        ]
    );
    assert_eq!(priced(&price), (1_950, 320));

    // Lines nobody can read leave the total and the tax the document names.
    let imported =
        json!({"cart": {"price": {"currencyScale": 2, "tax": 3.2}, "lineItems": [{"id": "x"}]}});
    let price = OrderPrice::of(&imported, &[], "EUR", 2_000);
    assert_eq!(amounts(&price), [("order", 0, 2_000, 1, 2_000, 320)]);
    assert_eq!(priced(&price), (2_000, 320));
    let bare = OrderPrice::of(&json!({}), &[], "EUR", 2_000);
    assert_eq!(priced(&bare), (2_000, 0));
}

#[test]
fn each_step_is_due_when_the_order_promises_it() {
    use LineKind::{Access, Capacity, Delivery, Rental, Usage};
    let nodes = order_blueprint(
        "offer-lines",
        "1.0.0",
        Vec::new(),
        &[Delivery, Rental, Rental, Capacity, Access, Usage],
    )
    .obligations;
    let order = json!({"deliveries": [{"deliveryDate": {"earliest": "2027-01-04", "latest": "2027-01-06"}}]});
    let lines = [
        promise("goods", "shipment", None),
        promise("first", "rental_handover", Some((100, 200))),
        promise("second", "rental_handover", Some((300, 400))),
        promise("room", "capacity_reservation", Some((500, 600))),
        promise("pass", "entitlement", None),
        promise("meter", "metered_settlement", None),
    ];
    // 7 January 2027 minus one second.
    let delivered = DueRule::At(1_799_279_999);
    let due = due_rules(&order, &lines, &nodes, Origin::Checkout);
    assert_eq!(
        due,
        BTreeMap::from(
            [
                ("capture_payment", DueRule::AfterSecs(0)),
                ("ship_parcel", delivered),
                ("attest_delivery", delivered),
                ("rental_1_hand_over", DueRule::At(100)),
                ("rental_1_return", DueRule::At(200)),
                ("rental_2_hand_over", DueRule::At(300)),
                ("rental_2_return", DueRule::At(400)),
                ("capacity_1_provide", DueRule::At(600)),
            ]
            .map(|(key, rule)| (key.to_string(), rule))
        )
    );
    // The payment of an order recorded later was due before its agreement existed.
    let recorded = due_rules(&order, &lines, &nodes, Origin::Recorded);
    assert_eq!(recorded.len(), due.len() - 1);
    assert!(!recorded.contains_key("capture_payment"));
    assert!(due_rules(&order, &lines, &nodes, Origin::History).is_empty());
    // A payment term moves the payment to the end of its last day, whenever the agreement is opened.
    let mut later = order.clone();
    later["cart"]["paymentTerms"] = json!({"netDays": 30, "dueDate": "2027-01-06"});
    for origin in [Origin::Checkout, Origin::Recorded] {
        assert_eq!(
            due_rules(&later, &lines, &nodes, origin)["capture_payment"],
            delivered
        );
    }
    assert!(due_rules(&later, &lines, &nodes, Origin::History).is_empty());

    // A composition binds one obligation per line, named like the line.
    let composed = |key: &str, kind: LineKind| ObligationNode {
        node_key: key.into(),
        type_uri: kind.composed_type(),
        ..nodes[0].clone()
    };
    let nodes = [
        composed("goods", Delivery),
        composed("first", Rental),
        composed("room", Capacity),
        composed("meter", Usage),
    ];
    let due = due_rules(&order, &lines, &nodes, Origin::Checkout);
    assert_eq!(
        due,
        BTreeMap::from(
            [
                ("goods", delivered),
                ("first", DueRule::At(200)),
                ("room", DueRule::At(600)),
            ]
            .map(|(key, rule)| (key.to_string(), rule))
        )
    );
}

#[test]
fn goods_are_due_with_their_own_delivery_and_work_with_the_time_it_was_sold_for() {
    let part = |line: &str| json!({"id": line, "offer": {"lineId": line}});
    let order = json!({
        "cart": {"lineItems": [
            {"id": "mug"}, part("beans"), part("camera"),
            {"id": "light", "offer": {"lineId": "light", "time": {"startsAt": 500, "endsAt": 600, "reserved": false}}},
            {"id": "tailor", "offer": {"lineId": "tailor"}},
        ]},
        "deliveries": [
            {"deliveryDate": {"latest": "2027-01-06"}, "positions": [{"id": "mug"}]},
            {"deliveryDate": {"latest": "2027-08-11", "startsAt": 1_818_023_400}, "positions": [part("beans"), part("camera")]},
        ],
        "obligations": [
            promise("line-1", "shipment", None), promise("beans", "shipment", None),
            promise("camera", "rental_handover", Some((1_818_023_400, 1_818_059_400))),
        ],
    });
    let lines = [
        promise("beans", "shipment", None),
        promise("camera", "rental_handover", Some((1, 2))),
        serde_json::from_value({
            let mut light = json!(promise("light", "shipment", None));
            light["fulfilment"] = json!({"kind": "extension", "code": "provide_service"});
            light
        })
        .unwrap(),
    ];
    let nodes =
        order_blueprint("offer-lines", "1.0.0", Vec::new(), &[LineKind::Service]).obligations;
    let composed = |key: &str, kind: LineKind| ObligationNode {
        node_key: key.into(),
        type_uri: kind.composed_type(),
        ..nodes[0].clone()
    };
    let steps = [
        composed("line-1", LineKind::Delivery),
        composed("beans", LineKind::Delivery),
        composed("light", LineKind::Service),
        composed("tailor", LineKind::Service),
    ];
    let due = due_rules(&order, &lines, &steps, Origin::Checkout);
    // Both wait for the booked time: the beans in the parcel of the hire, and the order as a whole for its last parcel.
    assert_eq!(due["beans"], DueRule::At(1_818_023_400));
    assert_eq!(due["line-1"], DueRule::At(1_818_023_400));
    assert_eq!(due["light"], DueRule::At(600));
    assert!(!due.contains_key("tailor"));
    let alone = due_rules(&order, &lines[2..], &nodes, Origin::Checkout);
    assert_eq!(alone["service_1_perform"], DueRule::At(600));
    assert!(!alone.contains_key("service_1_accept"));
    // Goods that cannot be there by the booked time are due by the days they were promised for.
    let mut late = order.clone();
    late["deliveries"][1]["deliveryDate"] =
        json!({"earliest": "2027-08-12", "latest": "2027-08-13", "basis": "calendar-days"});
    let due = due_rules(&late, &lines, &steps, Origin::Checkout);
    assert_eq!(due["beans"], DueRule::At(1_818_201_599));
    // A delivery that only holds the hire is no parcel and sets no day for the goods.
    let mut hire = order.clone();
    hire["deliveries"][1]["positions"] = json!([part("camera")]);
    let due = due_rules(&hire, &lines, &steps, Origin::Checkout);
    assert_eq!(due["line-1"], DueRule::At(1_799_279_999));
}

#[test]
fn a_step_promised_for_a_day_names_that_day() {
    // The last second of 25 December in UTC is the 26th in Berlin; the promise is still for the 25th.
    let end = chrono::DateTime::parse_from_rfc3339("2026-12-25T23:59:59Z").unwrap();
    assert_eq!(promised_day(end.timestamp()).as_deref(), Some("2026-12-25"));
    // The end of a rental is a moment and stays one.
    assert_eq!(promised_day(end.timestamp() - 59), None);
    assert_eq!(promised_day(end.timestamp() + 1), None);
}
