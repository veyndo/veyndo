//! Unit and conformance tests of the onX mapping: exact money, addresses, captured orders and the onX entity schemas.
use super::{
    CaptureContext, Kept, NativeOrder, OnxAddress, Stamp, address_in, address_out, capture,
    fulfillments_out, minor, money, native_money, order_out, timestamp,
};
use serde_json::Value;
use serde_json::json;
use std::collections::HashMap;
use veyndo_core::document::view;

fn schema(name: &str) -> Value {
    let text = match name {
        "order" => include_str!("../../fixtures/onx/1.0.0/schemas/order.json"),
        "fulfillment" => include_str!("../../fixtures/onx/1.0.0/schemas/fulfillment.json"),
        "inventory" => include_str!("../../fixtures/onx/1.0.0/schemas/inventory.json"),
        "return" => include_str!("../../fixtures/onx/1.0.0/schemas/return.json"),
        _ => unreachable!(),
    };
    serde_json::from_str(text).unwrap()
}

/// The spec's date-time pattern, which the structural validator does not evaluate.
fn spec_time(value: &str) -> bool {
    timestamp(value, "t").is_ok_and(|normalized| normalized.starts_with(&value[..16]))
}

#[test]
fn money_converts_exactly_or_refuses() {
    for (value, scale, expected) in [
        (json!(19.99), 2, Some(1999)),
        (json!(19.9), 2, Some(1990)),
        (json!(20), 2, Some(2000)),
        (json!(0), 2, Some(0)),
        (json!(1500), 0, Some(1500)),
        (json!(1.234), 3, Some(1234)),
        (json!(0.1), 2, Some(10)),
        (json!(1e-7), 2, None),
        (json!(19.999), 2, None),
        (json!(-1), 2, None),
        (json!(1e16), 2, None),
        (json!("19.99"), 2, None),
        (Value::Null, 2, None),
    ] {
        assert_eq!(
            minor(&value, scale, "x").ok(),
            expected,
            "{value} at {scale}"
        );
    }
    assert_eq!(money(1999, 2), json!(19.99));
    assert_eq!(money(5, 2), json!(0.05));
    assert_eq!(money(1500, 0), json!(1500.0));
    assert_eq!(money(-250, 2), json!(-2.5));
    assert_eq!(native_money(26.979_999_999, 2), json!(26.98));
    // Round trip: every minor amount survives number formatting unchanged.
    for m in [0_i64, 1, 9, 10, 99, 100, 101, 12_345, 99_999_999_999_999] {
        for scale in [0_u8, 2, 3] {
            assert_eq!(minor(&money(m, scale), scale, "x").unwrap(), m);
        }
    }
}

#[test]
fn timestamps_follow_the_spec_pattern() {
    assert_eq!(
        timestamp("2026-12-01T10:00Z", "t").unwrap(),
        "2026-12-01T10:00:00Z"
    );
    assert!(timestamp("2026-12-01T10:00:00.123Z", "t").is_ok());
    for bad in [
        "2026-12-01",
        "2026-12-01T10:00:00+01:00",
        "2026-13-01T10:00:00Z",
        "yesterday",
    ] {
        assert!(timestamp(bad, "t").is_err(), "{bad}");
    }
}

#[test]
fn addresses_map_both_ways_with_iso_subdivisions() {
    let mut kept = Kept::default();
    let onx: OnxAddress = view(
        &json!({"firstName":"Ada","lastName":"Lovelace","address1":"5th Ave 1","address2":"Apt 4B","city":"New York","stateOrProvince":"NY","zipCodeOrPostalCode":"10001","country":"us","phone":"+1-555-123-4567","email":"ada@example.test","locationIdentifier":"store-7"}),
    );
    let native = address_in(&onx, "order.shippingAddress", &mut kept).unwrap();
    assert_eq!(native["countryStateId"], "US-NY");
    assert_eq!(native["country"], "US");
    assert_eq!(native["name"], "Ada Lovelace");
    assert_eq!(native["street"], "5th Ave 1");
    assert_eq!(native["additionalAddressLine1"], "Apt 4B");
    assert_eq!(kept.fields(), ["order.shippingAddress.locationIdentifier"]);
    let mut contract: veyndo_pricing::customer::Address =
        serde_json::from_value(native.clone()).unwrap();
    contract.validate().unwrap();
    let back = address_out(&view(&native), Some("ada@example.test"));
    assert_eq!(back["stateOrProvince"], "NY");
    assert_eq!(back["address1"], "5th Ave 1");
    assert_eq!(back["zipCodeOrPostalCode"], "10001");
    assert_eq!(back["email"], "ada@example.test");
    let company_only: OnxAddress = view(
        &json!({"company":"ACME","address1":"Weg 1","city":"Berlin","zipCodeOrPostalCode":"10115","country":"DE"}),
    );
    assert_eq!(
        address_in(&company_only, "a", &mut Kept::default()).unwrap()["name"],
        "ACME"
    );
    assert!(address_in(&view(&json!({"city":"Berlin"})), "a", &mut Kept::default()).is_err());
}

fn products() -> HashMap<String, String> {
    HashMap::from([
        ("TSHIRT-BLK-S".to_owned(), "tshirt-s".to_owned()),
        ("MUG".to_owned(), "mug".to_owned()),
    ])
}

fn captured() -> Value {
    json!({
        "externalId":"NePwSfGwgbySgybR","name":"SO157","currency":"EUR","paymentStatus":"paid","giftNote":"Happy birthday",
        "customer":{"id":"c1","email":"buyer@example.test","createdAt":"2026-12-01T10:00:00Z","updatedAt":"2026-12-01T10:00:00Z","tenantId":"ignored"},
        "shippingAddress":{"firstName":"Max","lastName":"Muster","address1":"Weg 1","city":"Berlin","zipCodeOrPostalCode":"10115","country":"DE"},
        "lineItems":[
            {"sku":"TSHIRT-BLK-S","quantity":2,"unitPrice":19.99,"unitDiscount":2,"totalPrice":35.98,"customFields":[{"name":"veyndo:taxRate","value":"19"},{"name":"veyndo:taxAmount","value":"5.74"},{"name":"color","value":"black"}]},
            {"sku":"MUG","quantity":1,"totalPrice":10.7,"customFields":[{"name":"veyndo:taxRate","value":7},{"name":"veyndo:taxAmount","value":0.7}]}
        ],
        "subTotalPrice":46.68,"shippingPrice":4.9,"orderTax":7.22,"totalPrice":51.58,
        "customFields":[{"name":"veyndo:shippingTaxRate","value":"19"},{"name":"veyndo:shippingTaxAmount","value":"0.78"}]
    })
}

fn context(products: &HashMap<String, String>) -> CaptureContext<'_> {
    CaptureContext {
        sales_channel_id: "market",
        locale: "de-DE",
        scale: 2,
        products,
    }
}

#[test]
fn a_captured_order_becomes_the_exact_native_paid_snapshot() {
    let products = products();
    let c = capture(&captured(), &context(&products)).unwrap();
    let mut paid: veyndo_pricing::external_order::PaidOrder =
        serde_json::from_value(c.paid_order.clone()).unwrap();
    paid.validate().unwrap();
    assert_eq!(
        c.paid_order["lines"][0]["amount"],
        json!({"grossMinor":3598,"taxMinor":574,"taxRateBasisPoints":1900})
    );
    assert_eq!(
        c.paid_order["lines"][1]["amount"],
        json!({"grossMinor":1070,"taxMinor":70,"taxRateBasisPoints":700})
    );
    assert_eq!(
        c.paid_order["shipping"],
        json!({"grossMinor":490,"taxMinor":78,"taxRateBasisPoints":1900})
    );
    assert_eq!(c.paid_order["totalMinor"], 5158);
    assert_eq!(
        c.paid_order["billingAddress"],
        c.paid_order["shippingAddress"]
    );
    assert_eq!(c.paid_order["email"], "buyer@example.test");
    let fields = c.kept.fields();
    for kept in [
        "order.giftNote",
        "order.name",
        "order.customer",
        "order.lineItems[0].customFields",
        "order.paymentStatus",
    ] {
        assert!(
            fields.iter().any(|f| f == kept),
            "{kept} missing in {fields:?}"
        );
    }
    assert!(
        !fields
            .iter()
            .any(|f| f.contains("orderTax") || f.contains("totalPrice"))
    );
}

#[test]
fn a_captured_order_is_refused_instead_of_guessed() {
    let products = products();
    let cx = context(&products);
    let refused = |change: &dyn Fn(&mut Value)| {
        let mut order = captured();
        change(&mut order);
        capture(&order, &cx).err().map(|i| i.field)
    };
    assert_eq!(
        refused(&|o| o["externalId"] = Value::Null).as_deref(),
        Some("order.externalId")
    );
    assert_eq!(
        refused(&|o| o["paymentStatus"] = json!("pending")).as_deref(),
        Some("order.paymentStatus")
    );
    assert_eq!(
        refused(&|o| o["lineItems"][0]["sku"] = json!("UNKNOWN")).as_deref(),
        Some("order.lineItems[0].sku")
    );
    assert_eq!(
        refused(&|o| o["lineItems"][0]["totalPrice"] = json!(35.97)).as_deref(),
        Some("order.lineItems[0].totalPrice")
    );
    assert_eq!(
        refused(&|o| o["lineItems"][0]["unitPrice"] = json!(19.995)).as_deref(),
        Some("order.lineItems[0].unitPrice")
    );
    assert_eq!(
        refused(&|o| o["lineItems"][0]["quantity"] = json!(1.5)).as_deref(),
        Some("order.lineItems[0].quantity")
    );
    assert_eq!(
        refused(&|o| o["orderTax"] = json!(7.21)).as_deref(),
        Some("order.orderTax")
    );
    assert_eq!(
        refused(&|o| o["orderTax"] = Value::Null).as_deref(),
        Some("order.orderTax")
    );
    assert_eq!(
        refused(&|o| o["subTotalPrice"] = json!(46.67)).as_deref(),
        Some("order.subTotalPrice")
    );
    assert_eq!(
        refused(&|o| o["orderDiscount"] = json!(1)).as_deref(),
        Some("order.orderDiscount")
    );
    assert_eq!(
        refused(&|o| o["discounts"] = json!([{"code":"X"}])).as_deref(),
        Some("order.discounts")
    );
    assert_eq!(
        refused(&|o| o["lineItems"][1]["customFields"] = json!([])).as_deref(),
        Some("order.lineItems[1]")
    );
    assert_eq!(
        refused(&|o| o["shippingAddress"] = Value::Null).as_deref(),
        Some("order.shippingAddress")
    );
    // A total that does not reconcile passes the mapping but not the native paid-order contract.
    let mut order = captured();
    order["totalPrice"] = json!(51.57);
    let c = capture(&order, &cx).unwrap();
    let mut paid: veyndo_pricing::external_order::PaidOrder =
        serde_json::from_value(c.paid_order).unwrap();
    assert!(paid.validate().is_err());
}

#[test]
fn a_tax_free_order_needs_no_tax_fields() {
    let products = products();
    let order = json!({"externalId":"x1","currency":"EUR","paymentStatus":"Captured","orderTax":0,"totalPrice":20,
        "shippingAddress":{"company":"ACME","address1":"Weg 1","city":"Berlin","zipCodeOrPostalCode":"10115","country":"DE","email":"b@example.test"},
        "lineItems":[{"sku":"MUG","quantity":2,"unitPrice":10}]});
    let c = capture(&order, &context(&products)).unwrap();
    assert_eq!(
        c.paid_order["lines"][0]["amount"],
        json!({"grossMinor":2000,"taxMinor":0,"taxRateBasisPoints":0})
    );
    assert_eq!(c.paid_order["email"], "b@example.test");
}

fn native_order() -> Value {
    json!({"id":"o1","orderNumber":"RAC-o1","state":"in_progress","revision":3,"salesChannelId":"market",
        "money":{"minor":5158,"currency":{"code":"EUR","scale":2}},"amountTotal":51.58,"amountNet":44.36,"shippingTotal":4.9,
        "payment":{"state":"captured"},
        "orderCustomer":{"email":"buyer@example.test","firstName":"Max","lastName":"Muster","customerId":null},
        "billingAddress":{"name":"Max Muster","firstName":"Max","lastName":"Muster","street":"Weg 1","postalCode":"10115","city":"Berlin","country":"DE","countryStateId":""},
        "shippingAddress":null,
        "external":{"appId":"onx","partnerId":"p1","orderId":"NePwSfGwgbySgybR"},
        "lineItems":[{"id":"tshirt-s","label":"T-Shirt","productNumber":"TSHIRT-BLK-S","quantity":2,"price":{"unitPrice":17.99,"totalPrice":35.98,"totalMinor":"3598"}},
                     {"id":"mug","label":"Mug","productNumber":"MUG","quantity":1,"price":{"unitPrice":10.7,"totalPrice":10.7}}],
        "deliveries":[{"state":"shipped","trackingCode":"TRACK-1","positions":[{"id":"tshirt-s","quantity":2}],"shippingMethod":{"id":"external-marketplace"},"shippingCosts":{"totalPrice":4.9}},
                      {"state":"open","positions":[{"id":"mug","quantity":1}]}]})
}

fn stamp() -> Stamp<'static> {
    Stamp {
        tenant: "shop",
        created: "2026-12-01T10:00:00.000Z",
        updated: "2026-12-01T11:00:00.000Z",
    }
}

#[test]
fn native_orders_conform_to_the_onx_order_schema() {
    let o: NativeOrder = view(&native_order());
    let out = order_out(&o, &stamp(), true);
    veyndo_core::model_contract::validate_value(&schema("order"), &out).unwrap();
    assert!(spec_time(out["createdAt"].as_str().unwrap()));
    assert_eq!(out["externalId"], "NePwSfGwgbySgybR");
    assert_eq!(out["name"], "RAC-o1");
    assert_eq!(out["totalPrice"], json!(51.58));
    assert_eq!(out["orderTax"], json!(7.22));
    assert_eq!(out["subTotalPrice"], json!(46.68));
    assert_eq!(out["shippingAddress"]["address1"], "Weg 1");
    assert_eq!(out["lineItems"][0]["sku"], "TSHIRT-BLK-S");
    assert_eq!(out["lineItems"][0]["totalPrice"], json!(35.98));
    assert_eq!(out["customer"]["id"], "guest-o1");
    let without = order_out(&o, &stamp(), false);
    assert_eq!(without["lineItems"], json!([]));
    veyndo_core::model_contract::validate_value(&schema("order"), &without).unwrap();
}

#[test]
fn shipped_deliveries_conform_to_the_onx_fulfillment_schema() {
    let o: NativeOrder = view(&native_order());
    let out = fulfillments_out(&o, &stamp());
    assert_eq!(out.len(), 1, "open deliveries are not fulfilments yet");
    veyndo_core::model_contract::validate_value(&schema("fulfillment"), &out[0]).unwrap();
    assert_eq!(out[0]["id"], "o1-d0");
    assert_eq!(out[0]["trackingNumbers"], json!(["TRACK-1"]));
    assert_eq!(
        out[0]["lineItems"],
        json!([{"sku":"TSHIRT-BLK-S","quantity":2}])
    );
    assert_eq!(out[0]["shippingPrice"], json!(4.9));
}

#[test]
fn the_vendored_schemas_reject_what_onx_forbids() {
    let mut bad = order_out(&view(&native_order()), &stamp(), true);
    bad["unknownField"] = json!(1);
    assert!(veyndo_core::model_contract::validate_value(&schema("order"), &bad).is_err());
    let inventory = json!({"tenantId":"shop","locationId":"default","sku":"MUG","available":3});
    veyndo_core::model_contract::validate_value(&schema("inventory"), &inventory).unwrap();
    assert!(
        veyndo_core::model_contract::validate_value(&schema("inventory"), &json!({"sku":"MUG"}))
            .is_err()
    );
    let ret = json!({"id":"r1","tenantId":"shop","createdAt":"2026-12-01T10:00:00Z","updatedAt":"2026-12-01T10:00:00Z","orderId":"o1","outcome":"refund","status":"new","returnLineItems":[{"orderLineItemId":"mug","sku":"MUG","quantityReturned":1,"returnReason":"defective"}]});
    veyndo_core::model_contract::validate_value(&schema("return"), &ret).unwrap();
}
