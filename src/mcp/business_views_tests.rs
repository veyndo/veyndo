//! The part of each business-model and kernel tool, from answers as the running tools give them.
use super::{Reader, shown};
use crate::capabilities::OPERATIONS;
use crate::mcp::storefront_views;
use serde_json::{Value, json};

const ORIGIN: Option<&str> = Some("https://shop.example");

fn reader(locale: Option<&'static str>) -> Reader<'static> {
    Reader {
        locale,
        shop: "dev shop",
        origin: ORIGIN,
    }
}
fn payload(name: &str, input: &Value, answer: &Value, reader: &Reader) -> Option<Value> {
    super::payload(name, input, answer, reader).map(|sent| serde_json::to_value(sent).unwrap())
}
fn part(name: &str, answer: Value) -> Option<Value> {
    payload(name, &Value::Null, &answer, &reader(Some("de-DE")))
}
fn receipt(result: Value) -> Value {
    json!({"operation":"x","tenant":"dev shop","revision":1,"nextActions":[],"result":result})
}
fn commitments() -> Value {
    json!([{"lineId":"rental:asset-loan","commitment":"loan_and_return","charge":"once","resourceKey":"Bagger 7","resourceType":"capacity_window","requiresSlot":true},
        {"lineId":"usage-billing:usage-meter","commitment":"meter_usage","charge":"usage","resourceType":"meter","requiresSlot":false}])
}

#[test]
fn every_linked_business_tool_exists_and_other_tools_stay_without_a_view() {
    for name in [
        "commerce.models.compile",
        "commerce.tasks.plan",
        "commerce.records.list",
        "commerce.capacity.reserve",
        "commerce.entitlements.grant",
        "commerce.entitlements.transition",
        "commerce.metering.record",
        "commerce.metering.rate",
        "commerce.eis.discover_offers",
        "commerce.eis.request_quote",
        "commerce.eis.commit_agreement",
        "commerce.eis.reserve_allocation",
        "commerce.eis.close_billing_period",
    ] {
        assert!(OPERATIONS.iter().any(|o| o.name == name), "{name}");
        let mut tool = json!({"name":name});
        storefront_views::link(name, &mut tool);
        assert_eq!(
            tool["_meta"]["ui"]["resourceUri"],
            storefront_views::URI,
            "{name}"
        );
    }
    // Shoppers and members reach the kernel verbs and the price rules under their short names.
    assert!(shown("eis.discover_offers") && shown("eis.port.eval_linear_1_0_0"));
    for name in [
        "commerce.splits.record",
        "commerce.eis.read_ledger_statement",
        "eis.submit_attestation",
        "discover_offers",
        "checkout.complete",
    ] {
        assert!(!shown(name), "{name}");
    }
}

#[test]
fn a_model_shows_the_lines_it_declares_before_and_after_publishing() {
    let preview = json!({"rootId":"two","offerPlan":{"lines":commitments()},"surfaces":[]});
    let published = json!({"rootId":"two","rootVersion":"1.0.0",
        "parameterBindings":{"":{"commitments":commitments(),"composedOf":{}},"c0":{"commitments":[]}}});
    for answer in [preview, published] {
        let shown = part("commerce.models.compile", answer).unwrap();
        assert_eq!(shown["part"], "offer-bundle");
        assert_eq!(shown["props"]["bundleId"], "two");
        assert_eq!(
            shown["props"]["lines"],
            json!([
                {"id":"rental:asset-loan","label":"Bagger 7","commitment":"loan_and_return","charge":"once"},
                {"id":"usage-billing:usage-meter","label":"usage-billing:usage-meter","commitment":"meter_usage","charge":"usage"}])
        );
        // Nobody can buy a model its merchant is still looking at.
        assert_eq!(shown["links"], json!({}));
    }
    assert!(part("commerce.models.compile", json!({"rootId":"two"})).is_none());
}

#[test]
fn an_offer_goes_by_the_name_the_shop_gave_it() {
    let named =
        json!({"rootId":"two","offerName":"Machine day","offerPlan":{"lines":commitments()}});
    let shown = part("commerce.models.compile", named).unwrap();
    assert_eq!(
        (&shown["props"]["bundleId"], &shown["props"]["title"]),
        (&json!("two"), &json!("Machine day"))
    );
    let offer = |id: &str| {
        json!({"offer":{"active":true,"id":id,"modelLockId":format!("{id}@1.0.0"),"offerVersion":1,
        "parameters":{"commitments":commitments()}}})
    };
    let names = json!({"offer:hire":{"name":"Maschinentag","description":"Ein Bagger für einen Tag"},"offer:yard":{"name":null,"description":""}});
    let answer =
        receipt(json!({"offers":[offer("offer:hire"),offer("offer:yard")],"offerNames":names}));
    let shown = part("commerce.eis.discover_offers", answer).unwrap();
    let title = |at: usize| shown["items"][at]["title"].clone();
    assert_eq!((title(0), title(1)), (json!("Maschinentag"), json!("yard")));
    // An empty description stays empty, so there is nothing to show.
    let said = |at: usize| shown["items"][at].get("description").cloned();
    assert_eq!(
        (said(0), said(1)),
        (Some(json!("Ein Bagger für einen Tag")), None)
    );
}

#[test]
fn published_offers_open_their_page_in_the_shop() {
    let offer = |id: &str, active: bool| {
        json!({"modelLockDigest":"d","obligations":[],"offer":{"active":active,"id":format!("offer:{id}@1.0.0"),
        "modelLockId":format!("{id}@1.0.0"),"offerVersion":1,"parameters":{"commitments":commitments(),"priceProducts":{"rental:asset-loan":"bag"}}}})
    };
    let answer = receipt(
        json!({"evaluators":[],"offers":[offer("machine-hire", true),offer("old", false),offer("yard", true)]}),
    );
    let shown = part("commerce.eis.discover_offers", answer.clone()).unwrap();
    let items = shown["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["title"], "machine-hire");
    // The answer names the product that decides the price, not the price.
    assert!(items[0]["lines"][0].get("price").is_none());
    assert_eq!(
        shown["links"]["machine-hire"],
        "https://shop.example/?shop=dev%20shop#commerce-flow/machine-hire"
    );
    assert_eq!(
        shown["links"]["rental:asset-loan"],
        "https://shop.example/?shop=dev%20shop#commerce-flow/yard"
    );
    let local = Reader {
        origin: None,
        ..reader(None)
    };
    let shown = payload("eis.discover_offers", &Value::Null, &answer, &local).unwrap();
    assert_eq!(shown["links"], json!({}));
    // The view then speaks the language of its host.
    assert!(shown.get("locale").is_none());
}

#[test]
fn a_quote_shows_the_price_of_the_kernel_and_until_when_it_holds() {
    let answer = |accepted: bool| {
        receipt(
            json!({"quote":{"id":"q-1","offerId":"offer:machine-hire@1.0.0","offerVersion":1,"currency":"EUR",
            "expiresAtEpochSecs":1_797_975_331,"totalMinor":5950,"valuationOutput":{"accepted":accepted,
            "lines":[{"lineId":"offer:machine-hire@1.0.0","quantity":2,"totalMinor":5000,"unitMinor":2500,"unit":"EUR"}]}}}),
        )
    };
    for name in [
        "commerce.eis.request_quote",
        "eis.request_quote",
        "eis.port.eval_linear_1_0_0",
    ] {
        let shown = part(name, answer(true)).unwrap();
        assert_eq!(
            shown["props"],
            json!({"bundleId":"machine-hire","title":"machine-hire","stage":"quote","validUntil":1_797_975_331,
                "totalPrice":59.5,"currency":"EUR",
                "lines":[{"id":"offer:machine-hire@1.0.0","label":"2 × machine-hire","price":50.0,"currency":"EUR"}]})
        );
    }
    assert!(part("eis.request_quote", answer(false)).is_none());
}

#[test]
fn an_agreement_shows_its_newest_terms_in_its_own_currency() {
    let version = |minor: i64| {
        json!({"seq":0,"terms":{"currency":{"code":"BHD","minorDigits":3},
        "positions":[{"key":"rental:asset-loan","amount":{"quantity":1,"totalMinor":minor,"unitMinor":minor}}]}})
    };
    let answer = receipt(
        json!({"agreement":{"id":"a","offerId":"offer:machine-hire@1.0.0"},
        "agreed":{"dueDates":{},"terms":[version(1000), version(2500)]}}),
    );
    let shown = part("commerce.eis.commit_agreement", answer).unwrap();
    assert_eq!(shown["props"]["stage"], "agreement");
    assert_eq!(shown["props"]["lines"][0]["price"], 2.5);
    assert_eq!(shown["props"]["lines"][0]["currency"], "BHD");
    // The terms state no total, so none is shown.
    assert!(shown["props"].get("totalPrice").is_none());
}

#[test]
fn a_booked_window_shows_its_times_and_how_much_it_takes() {
    let window = json!({"id":"b396","resourceKey":"Bagger 7","startsAt":1_900_000_000,"endsAt":1_900_086_400,
        "quantity":2,"orderId":null,"state":"committed","authority":"kernel"});
    let slot = json!({"id":"b396","startsAt":1_900_000_000,"endsAt":1_900_086_400,"held":2,"selected":true});
    let shown = part("commerce.capacity.reserve", window).unwrap();
    assert_eq!(shown["part"], "capacity-slot");
    assert_eq!(
        shown["props"],
        json!({"resourceKey":"Bagger 7","title":"Bagger 7","slots":[slot]})
    );
    let held = |window: Value| {
        receipt(
            json!({"allocation":{"id":"b396","poolId":"pool:Bagger 7","quantity":2,"state":"held","window":window}}),
        )
    };
    let window = json!({"startEpochSecs":1_900_000_000,"endEpochSecs":1_900_086_400});
    let kernel = part("eis.reserve_allocation", held(window)).unwrap();
    assert_eq!(kernel["props"]["slots"], json!([slot]));
    assert!(part("eis.reserve_allocation", held(Value::Null)).is_none());
}

#[test]
fn rights_and_usage_show_what_the_server_counted_and_rated() {
    let right = json!({"id":"r1","subjectId":"club:member","holderId":"someone","state":"active",
        "usedCount":1,"maxUses":5,"kernelAgreementId":"k"});
    for name in [
        "commerce.entitlements.grant",
        "commerce.entitlements.transition",
    ] {
        let shown = part(name, right.clone()).unwrap();
        assert_eq!(shown["part"], "entitlement-list");
        assert_eq!(
            shown["props"],
            json!({"holderLabel":"someone","entitlements":[
                {"id":"r1","subjectLabel":"club:member","state":"active","usedCount":1,"maxUses":5}]})
        );
    }
    let request =
        json!({"subscriptionId":"Z 4712","periodKey":"2026-12","meterUnit":"kWh","quantity":20});
    let recorded = json!({"subscriptionId":"Z 4712","periodTotalUnits":45,"acceptedAsNew":true});
    let shown = payload(
        "commerce.metering.record",
        &request,
        &recorded,
        &reader(None),
    )
    .unwrap();
    // The counted total of the period, not the one reading; nothing says it was billed.
    assert_eq!(
        shown["props"],
        json!({"title":"Z 4712","periodKey":"2026-12","unit":"kWh","consumed":45})
    );
    let line = json!({"key":"usage-billing:usage-meter","unit":"kWh","units":150,"includedUnits":100,"totalMinor":750});
    let rated = json!({"subscriptionId":"Z 4712","periodKey":"2026-12","currency":"EUR","totalUnits":150,"rated":line});
    let expected = |title: &str| {
        json!({"title":title,"periodKey":"2026-12","unit":"kWh","consumed":150,
        "included":100,"ratedCharge":7.5,"currency":"EUR"})
    };
    let shown = part("commerce.metering.rate", rated).unwrap();
    assert_eq!(shown["props"], expected("Z 4712"));
    let bill = receipt(
        json!({"periodKey":"2026-12","totalQuantity":150,"bill":{"currency":"EUR","totalMinor":750,"rated":[line]}}),
    );
    let shown = part("commerce.eis.close_billing_period", bill).unwrap();
    assert_eq!(shown["props"], expected("usage-billing:usage-meter"));
}

#[test]
fn a_list_of_records_takes_the_part_of_its_kind() {
    let list = |kind: &str, elements: Value, withheld: Value| {
        part(
            "commerce.records.list",
            json!({"kind":kind,"total":2,"elements":elements,"withheld":withheld}),
        )
    };
    let pools = json!([{"resourceKey":"Bagger 7","totalCapacity":3,"taken":1,"upcoming":2,"unit":"device"},
        {"resourceKey":"Yard","totalCapacity":2,"taken":4,"unit":"place"}]);
    let shown = list("pools", pools, json!([])).unwrap();
    assert_eq!(
        shown["items"][0]["slots"],
        json!([{"id":"Bagger 7","remaining":2,"total":3,"selected":false}])
    );
    assert_eq!(shown["items"][1]["slots"][0]["remaining"], 0);
    let window = |id: &str, state: &str| json!({"id":id,"resourceKey":"Yard","state":state,"startsAt":10,"endsAt":20,"quantity":1});
    let shown = list(
        "reservations",
        json!([window("a", "committed"), window("b", "released")]),
        json!([]),
    )
    .unwrap();
    assert_eq!(
        shown["props"]["slots"],
        json!([{"id":"a","startsAt":10,"endsAt":20,"held":1,"selected":false}])
    );
    // A contract goes by the name its offer had when it was sold.
    let deal = |id: &str, model: Value| json!({"agreementId":id,"status":"open","openObligations":1,"createdAt":10,"model":model});
    let deals = json!([
        deal(
            "a",
            json!({"id":"hire","version":"1.0.0","title":"Machine day"})
        ),
        deal("b", json!({"id":"hire","version":"1.0.0"}))
    ]);
    let shown = list("agreements", deals, json!([])).unwrap();
    let rows = &shown["props"]["records"];
    assert_eq!(
        (&rows[0]["title"], &rows[1]["title"]),
        (&json!("Machine day 1.0.0"), &json!("hire 1.0.0"))
    );
    // A share stands where the list says it stands, and what the shop keeps is no payout.
    let share = |party: &str, state: &str, more: Value| {
        let mut share = json!({"partyId":party,"role":"service","shareMinor":1000,"refundedMinor":0,"released":false,"state":state});
        share
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        share
    };
    let split = json!([{"orderId":"o","currency":"EUR","currencyScale":2,"state":"to_recover","createdAt":10,"shares":[
        share("mill", "to_recover", json!({"released":true,"refundedMinor":1000,"owedBackMinor":400,"repaidMinor":600,"setOffMinor":200})),
        share("shop", "own", json!({})), share("yard", "open", json!({}))]}]);
    let shown = list("splits", split, json!([])).unwrap();
    let rows = shown["props"]["records"].as_array().unwrap();
    let states: Vec<_> = (rows.iter())
        .map(|row| (row["title"].as_str(), row["state"].as_str()))
        .collect();
    assert_eq!(
        states,
        [
            (Some("mill"), Some("to_recover")),
            (Some("yard"), Some("open"))
        ]
    );
    assert_eq!(
        rows[0]["amounts"],
        json!([{"kind":"share","amount":10.0,"currency":"EUR"},{"kind":"refunded","amount":10.0,"currency":"EUR"},
            {"kind":"owed_back","amount":4.0,"currency":"EUR"},{"kind":"paid_back","amount":6.0,"currency":"EUR"},
            {"kind":"set_off","amount":2.0,"currency":"EUR"}])
    );
    let usage = json!([{"subscriptionId":"Z","periodKey":"2026-12","totalUnits":150,"meterUnit":"kWh",
        "includedUnits":100,"totalMinor":750,"currency":"EUR","state":"rated"},
        {"subscriptionId":"Z","periodKey":"2027-01","totalUnits":9,"meterUnit":"kWh","state":"open"}]);
    let shown = list("usage", usage.clone(), json!([])).unwrap();
    assert_eq!(shown["items"][0]["ratedCharge"], 7.5);
    assert!(shown["items"][1].get("ratedCharge").is_none());
    // Somebody who may not see amounts does not read a billed period as an open one.
    assert!(list("usage", usage, json!(["amounts"])).is_none());
    let right = |holder: &str| json!({"id":holder,"subjectId":"s","holderId":holder,"state":"pending","usedCount":0});
    let shown = list(
        "entitlements",
        json!([right("a"), right("b"), right("a")]),
        json!([]),
    )
    .unwrap();
    assert_eq!(shown["items"].as_array().unwrap().len(), 2);
    assert_eq!(
        shown["items"][0]["entitlements"].as_array().unwrap().len(),
        2
    );
    let named = json!([{"id":"r","subjectId":"orders:entitlement:member_tier","holderId":"0c37","state":"active","usedCount":0,
        "title":"Hall pass","holderName":"Rosa Keller"}]);
    let shown = list("entitlements", named, json!([])).unwrap();
    assert_eq!(shown["props"]["holderLabel"], "Rosa Keller");
    assert_eq!(
        shown["props"]["entitlements"][0]["subjectLabel"],
        "Hall pass"
    );
    assert!(list("agreements", json!([{"agreementId":"a"}]), json!([])).is_none());
    assert!(list("pools", json!([]), json!([])).is_none());
}

#[test]
fn the_steps_of_an_offer_keep_their_words_and_actions() {
    let answer = json!({"profileId":"machine-hire","channel":"storefront","tasks":[
        {"id":"contract.checkout.purchase","pattern":"settlement","goalKey":"title","locales":{"de":{"title":"Kauf abschließen"}},
         "dataSchema":{"type":"object"},"actions":[{"id":"empty_to_open","operation":"cart.create","fromStates":["empty"]}]}]});
    let shown = part("commerce.tasks.plan", answer.clone()).unwrap();
    assert_eq!(shown["part"], "commerce-flow");
    assert_eq!(
        shown["props"]["tasks"],
        json!([{"id":"contract.checkout.purchase","capability":"settlement","goal":"Kauf abschließen",
            "actions":[{"id":"empty_to_open","operation":"cart.create"}]}])
    );
    let other = payload(
        "commerce.tasks.plan",
        &Value::Null,
        &answer,
        &reader(Some("it-IT")),
    )
    .unwrap();
    assert!(other["props"]["tasks"][0].get("goal").is_none());
}

/// The same cases render in `frontend/tests/unit/kit-mcp-app.test.tsx`, so the server and the view agree on every payload.
#[test]
fn the_view_shows_the_payloads_the_server_sends() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../../fixtures/business-tool-views.json")).unwrap();
    assert_eq!(cases.len(), 11);
    let reader = Reader {
        shop: "s",
        ..reader(Some("de-DE"))
    };
    for case in cases {
        let name = case["tool"].as_str().unwrap();
        let sent = payload(name, &case["input"], &case["answer"], &reader);
        assert_eq!(sent.as_ref(), Some(&case["payload"]), "{name}");
    }
}
