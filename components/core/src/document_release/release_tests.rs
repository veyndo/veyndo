//! Which fields leave per kind of document, what every planted value is stopped by, and what a decision changes.
use super::{
    Choice, Decision, Kind, Lookup, Own, Reason, Release, fill, name_keys, release, serves,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn own() -> Own {
    Own {
        names: ["Anna  Muster-Klein", "Holzwerk Nord GmbH", "Berta Lang"]
            .iter()
            .flat_map(|name| name_keys(name))
            .collect(),
        records: [
            ("ORD-10023".to_owned(), "order".to_owned()),
            ("b2b_gold".to_owned(), "customerGroup".to_owned()),
        ]
        .into(),
        shop: vec!["holzwerk-nord".into(), "holzwerk.example".into()],
        inputs: [
            ("vip", "vip-kreis"),
            ("group_b2b_gold", "b2b_gold"),
            ("group_business", "business"),
            ("group", "b2b_silver"),
        ]
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .into(),
        ..Own::default()
    }
}
fn open(release: &Release) -> Vec<(&str, Reason)> {
    release
        .open()
        .map(|finding| (finding.pointer.as_str(), finding.reason))
        .collect()
}
fn let_go(release: &Release) -> Vec<Decision> {
    release
        .findings
        .iter()
        .filter(|finding| finding.releasable)
        .map(|finding| Decision {
            pointer: finding.pointer.clone(),
            reason: finding.reason,
            choice: Choice::Release,
        })
        .collect()
}
fn app(description: &str) -> Value {
    json!({"id":"length_check","version":"1.0.0","coreApi":"1","runtime":"declarative","name":{"en":"Length check","de":"Längenprüfung"},
        "permissions":["data.read"],"entities":[],"slots":[],"events":[],
        "actions":[{"name":"list_limits","description":description,"handler":"list","entity":"limits",
            "inputSchema":{"type":"object","properties":{"query":{"type":"string","maxLength":80}},"additionalProperties":false}}]})
}
fn flow() -> Value {
    json!({"name":{"de":"Dank an Stammkunden"},"active":true,"event":"order.placed","locale":"de-DE","action":"pipeline",
        "instruction":{},"actor":"user-1","inference":{"provider":"platform","model":null},"appAction":null,
        "condition":{"type":"andContainer","children":[
            {"type":"customerGroup","values":["b2b_gold"],"operator":"="},
            {"type":"salesChannel","values":["default"],"operator":"="},
            {"type":"shopwareCondition","name":"customerCustomerGroup","config":{"operator":"=","customerGroupIds":["input:customerGroup:vip"]}}]},
        "pipeline":{"entry":"tag","nodes":[
            {"kind":"action","id":"tag","action":"action.add.order.tag","config":{"tags":["Stammkunde"]},"next":"mail"},
            {"kind":"action","id":"mail","action":"action.mail.send","config":{"templateId":"order_confirmation"},"next":null}]}})
}

/// The complete Manifest of the packages this build knows, field by field.
#[test]
fn the_list_knows_every_field_of_an_app_and_leaves_three_out_on_purpose() {
    let fixture: Value =
        serde_json::from_str(include_str!("../../../../fixtures/app-every-field.json")).unwrap();
    let found = release(Kind::App, &fixture["manifest"], &[], &Own::default());
    let unknown: Vec<_> = found
        .findings
        .iter()
        .filter(|finding| finding.reason == Reason::UnknownField)
        .map(|finding| finding.pointer.as_str())
        .collect();
    // The release of a publisher, a payment provider and the delivery of events to an outside address stay with the
    // operator of the installation.
    assert_eq!(
        unknown,
        ["/distribution", "/eventDelivery", "/paymentProvider"]
    );
    assert!(found.stays.is_empty() && found.inputs.is_empty());
    let decided = release(
        Kind::App,
        &fixture["manifest"],
        &let_go(&found),
        &Own::default(),
    );
    assert_eq!(open(&decided).len(), 3);
    let mut rest = fixture["manifest"].clone();
    for name in ["distribution", "eventDelivery", "paymentProvider"] {
        rest.as_object_mut().unwrap().remove(name);
    }
    assert_eq!(decided.document, rest);
}

#[test]
fn an_app_leaves_unchanged_once_its_texts_are_released() {
    let document = app("Shows the limits of each carrier");
    let first = release(Kind::App, &document, &[], &own());
    let at = "/actions/0/description";
    assert_eq!(open(&first), [(at, Reason::FreeText)]);
    assert_eq!(
        first.findings[0].excerpt,
        "Shows the limits of each carrier"
    );
    let decided = release(Kind::App, &document, &let_go(&first), &own());
    assert!(open(&decided).is_empty());
    assert_eq!(decided.document, document);
    let sentences = decided.sentences();
    assert!(sentences.contains(&"Längenprüfung".to_owned()));
    assert!(sentences.contains(&"Shows the limits of each carrier".to_owned()));
    assert!(!sentences.iter().any(|text| text == "list_limits"));
}

#[test]
fn every_planted_value_stops_the_publication_at_its_place() {
    let at = "/actions/0/description";
    for (text, reason) in [
        ("Ask anna@holz.test", Reason::MailAddress),
        ("Ask +49 2555 928850", Reason::PhoneNumber),
        ("Uses ghp_0123456789abcdefghij0123", Reason::Secret),
        ("Made for anna muster-klein", Reason::Person),
        ("Made for Muster-Klein, Anna", Reason::Person),
        ("Made for Holzwerk Nord GmbH", Reason::Person),
        ("Copied from ORD-10023", Reason::OwnRecord),
        ("Runs on Holzwerk-Nord", Reason::ShopName),
        ("See https://intern.test/a", Reason::WebAddress),
        ("Key q7Rt91LmZx04PvKe88YwBn2s", Reason::RandomValue),
    ] {
        let found = release(Kind::App, &app(text), &[], &own());
        assert_eq!(
            open(&found),
            if reason == Reason::Secret {
                [(at, Reason::Secret), (at, Reason::FreeText)]
            } else {
                [(at, Reason::FreeText), (at, reason)]
            },
            "{text}"
        );
        // The decision about a free text says nothing about the person in it.
        let text_only: Vec<_> = let_go(&found)
            .into_iter()
            .filter(|decision| decision.reason == Reason::FreeText)
            .collect();
        let half = release(Kind::App, &app(text), &text_only, &own());
        assert_eq!(open(&half), [(at, reason)], "{text}");
        let all = release(Kind::App, &app(text), &let_go(&found), &own());
        assert_eq!(open(&all).is_empty(), reason != Reason::Secret, "{text}");
    }
    let secret = release(Kind::App, &app("ghp_0123456789abcdefghij0123"), &[], &own());
    assert_eq!(secret.findings[0].excerpt, "");
    // A decision that names something else decides nothing.
    let wrong = [Decision {
        pointer: at.into(),
        reason: Reason::Secret,
        choice: Choice::Release,
    }];
    let still = release(
        Kind::App,
        &app("ghp_0123456789abcdefghij0123"),
        &wrong,
        &own(),
    );
    assert_eq!(open(&still).len(), 2);
}

/// What waits for a decision about a text or an address must not show the credential in it, and the decision does not
/// let the credential go.
#[test]
fn a_credential_is_shown_nowhere_and_held_inside_an_address_too() {
    let id = "0f3a9c5e7b1d4826a0c4e8f213579bdf";
    for key in [
        format!("rac_{id}{id}"),
        "sk_live_0123456789abcdef".to_owned(),
    ] {
        let mut document = app(&format!("Sends {key} along"));
        document["name"]["en"] = json!(key);
        document["presentation"] = json!({"icon": format!("https://cdn.test/i.png?key={key}")});
        let found = release(Kind::App, &document, &[], &own());
        let secrets = ["/actions/0/description", "/name/en", "/presentation/icon"];
        let held: Vec<_> = found
            .findings
            .iter()
            .filter(|finding| finding.reason == Reason::Secret)
            .map(|finding| finding.pointer.as_str())
            .collect();
        assert_eq!(held, secrets, "{key}");
        assert!(!json!(found).to_string().contains(&key), "{key}");
        let decided = release(Kind::App, &document, &let_go(&found), &own());
        assert_eq!(open(&decided), secrets.map(|at| (at, Reason::Secret)));
    }
    let mut document = app("Shows limits");
    document["presentation"] =
        json!({"icon": "https://cdn.test/anna-muster/anna_muster-klein.png"});
    let found = release(Kind::App, &document, &[], &own());
    let at = "/presentation/icon";
    assert!(open(&found).contains(&(at, Reason::Person)));
    assert!(open(&found).contains(&(at, Reason::WebAddress)));
}

#[test]
fn a_field_the_list_does_not_name_is_held_at_any_depth() {
    let mut document = app("Shows limits");
    document["internalNote"] = json!("x");
    document["actions"][0]["inputSchema"]["properties"]["query"]["$comment"] = json!("x");
    let found = release(Kind::App, &document, &[], &own());
    let unknown: Vec<_> = found
        .findings
        .iter()
        .filter(|finding| finding.reason == Reason::UnknownField)
        .map(|finding| finding.pointer.as_str())
        .collect();
    assert_eq!(
        unknown,
        [
            "/actions/0/inputSchema/properties/query/$comment",
            "/internalNote"
        ]
    );
    assert!(found.document.get("internalNote").is_none());
    let forced = [Decision {
        pointer: "/internalNote".into(),
        reason: Reason::UnknownField,
        choice: Choice::Release,
    }];
    let still = release(Kind::App, &document, &forced, &own());
    assert!(open(&still).contains(&("/internalNote", Reason::UnknownField)));
    // The keys of a step's settings depend on its action.
    let mut document = flow();
    document["pipeline"]["nodes"][0]["config"]["templateId"] = json!("order_confirmation");
    let found = release(Kind::Flow, &document, &[], &own());
    let at = "/pipeline/nodes/0/config/templateId";
    assert!(open(&found).contains(&(at, Reason::UnknownField)));
}

#[test]
fn what_belongs_to_a_shop_leaves_a_flow_only_as_a_named_input() {
    let found = release(Kind::Flow, &flow(), &[], &own());
    let at = "/condition/children/0/values/0";
    assert_eq!(open(&found), [(at, Reason::ShopValue)]);
    assert_eq!(found.findings[0].input.as_deref(), Some("customerGroup"));
    assert_eq!(found.stays, ["/active", "/actor", "/inference"]);
    let choose = |choice| {
        [Decision {
            pointer: at.into(),
            reason: Reason::ShopValue,
            choice,
        }]
    };
    let kept = choose(Choice::Release);
    assert_eq!(open(&release(Kind::Flow, &flow(), &kept, &own())).len(), 1);
    let named = choose(Choice::Input {
        name: "regulars".into(),
    });
    let decided = release(Kind::Flow, &flow(), &named, &own());
    assert!(open(&decided).is_empty());
    assert_eq!(
        decided.document.pointer(at).unwrap(),
        "input:customerGroup:regulars"
    );
    assert_eq!(decided.inputs["regulars"], "customerGroup");
    assert_eq!(decided.inputs["vip"], "customerGroup");
    for name in ["active", "actor", "inference"] {
        assert!(decided.document.get(name).is_none(), "{name}");
    }
    assert!(!decided.document.to_string().contains("b2b_gold"));
    // The other shop puts its own value there.
    let mut taken = decided.document;
    let values = BTreeMap::from([("regulars".to_owned(), "gold".to_owned())]);
    let missing = fill(&mut taken, &values);
    assert_eq!(missing.into_iter().collect::<Vec<_>>(), ["vip"]);
    assert_eq!(taken.pointer(at).unwrap(), "gold");
}

#[test]
fn the_name_of_an_input_gives_no_id_or_customer_of_the_shop_away() {
    let named = |first: &str, second: &str| {
        let mut document = flow();
        document["condition"]["children"][0]["values"] = json!([first]);
        document["condition"]["children"][2]["config"]["customerGroupIds"] = json!([second]);
        document
    };
    let decided = |name: &str| {
        [Decision {
            pointer: "/condition/children/0/values/0".into(),
            reason: Reason::ShopValue,
            choice: Choice::Input { name: name.into() },
        }]
    };
    let vip = "input:customerGroup:vip";
    let at = "/condition/children/0/values/0";
    for telling in ["group_b2b_gold", "group_berta_lang", "holzwerk_nord"] {
        let document = named(&format!("input:customerGroup:{telling}"), vip);
        let held = release(Kind::Flow, &document, &[], &own());
        assert_eq!(open(&held), [(at, Reason::ShopValue)], "{telling}");
        assert_eq!(held.findings[0].input.as_deref(), Some("customerGroup"));
        assert!(!held.document.to_string().contains(telling), "{telling}");
        let free = release(Kind::Flow, &document, &decided("regulars"), &own());
        assert!(open(&free).is_empty());
        assert_eq!(
            free.inputs.keys().collect::<Vec<_>>(),
            ["regulars", "vip"],
            "{telling}"
        );
        assert!(!free.document.to_string().contains(telling), "{telling}");
        // Whoever takes it over projects it again without knowing this shop, and gets the same document.
        let again = release(Kind::Flow, &document, &decided("regulars"), &Own::default());
        assert_eq!(again.document, free.document, "{telling}");
    }
    // Every shop has this group, and a name that says nothing may stay.
    for telling_nothing in ["group_business", "group"] {
        let text = format!("input:customerGroup:{telling_nothing}");
        let found = release(Kind::Flow, &named(&text, vip), &[], &own());
        assert!(open(&found).is_empty(), "{telling_nothing}");
        assert_eq!(found.document.pointer(at).unwrap(), &json!(text));
    }
    // One name covers one value: `vip` is another group already, wherever it stands.
    let telling = "input:customerGroup:group_b2b_gold";
    for document in [named(telling, vip), named(vip, telling)] {
        let choice = |pointer: &str| Decision {
            pointer: pointer.into(),
            reason: Reason::ShopValue,
            choice: Choice::Input { name: "vip".into() },
        };
        let both = [
            choice(at),
            choice("/condition/children/2/config/customerGroupIds/0"),
        ];
        let found = release(Kind::Flow, &document, &both, &own());
        assert_eq!(open(&found).len(), 1, "{:?}", found.findings);
    }
}

#[test]
fn an_input_in_the_place_of_a_text_is_no_text() {
    let mut document = flow();
    document["pipeline"]["nodes"][1] = json!({"kind":"action","id":"mail","action":"app_action",
        "config":{"app":"slack","action":"post","arguments":{"to":"input:mail:team","hook":"input:webhook:room"}},"next":null});
    document["condition"]["children"][0]["values"] = json!(["input:customerGroup:vip"]);
    let found = release(Kind::Flow, &document, &[], &own());
    assert!(open(&found).is_empty(), "{:?}", found.findings);
    assert_eq!(found.inputs["team"], "mail");
    assert_eq!(found.inputs["room"], "webhook");
}

#[test]
fn a_model_leaves_with_its_terms_decided_and_without_the_products_of_the_shop() {
    let line = json!({"lineId":"access","commitment":"meter_usage","charge":"usage","resourceType":"meter","resourceKey":"heat","requiresSlot":false,
        "tariff":{"unit":"kwh","unitPriceMinor":32,"currency":"EUR"}});
    // Only a line that takes a time books a pool of the shop; the others name what the model itself grants or counts.
    let window = json!({"lineId":"room","commitment":"reserve_window","charge":"once","resourceType":"capacity_window","resourceKey":"boiler-room","requiresSlot":true});
    let document = json!({"root":{"id":"heat_service","version":"1.0.0"},"definitions":[{"id":"heat_service","version":"1.0.0",
        "parameters":{"commitments":{"valueType":"array","required":true},"priceProducts":{"valueType":"object","required":true}},
        "values":{"commitments":[line,window],"priceProducts":{"usage:access":"heat-meter-1"}},
        "entries":[{"kind":"capability","entryId":"c0","capability":"kernel.usage","version":"^1.0.0"}],"exports":[]}]});
    let found = release(Kind::Model, &document, &[], &own());
    let values = "/definitions/0/values";
    assert_eq!(
        open(&found),
        [
            (
                format!("{values}/commitments/1/resourceKey").as_str(),
                Reason::ShopValue
            ),
            (
                format!("{values}/priceProducts/usage:access").as_str(),
                Reason::ShopValue
            ),
            (
                format!("{values}/commitments/0/tariff").as_str(),
                Reason::Terms
            ),
        ]
    );
    let mut own_value = document.clone();
    own_value["definitions"][0]["values"]["marginPercent"] = json!(42);
    let found = release(Kind::Model, &own_value, &[], &own());
    assert_eq!(
        open(&found)[0],
        (
            format!("{values}/marginPercent").as_str(),
            Reason::UnknownField
        )
    );
}

#[test]
fn a_name_is_known_with_its_last_word_at_either_end() {
    for (name, keys) in [
        (
            " Anna  Maria Muster",
            ["anna maria muster", "muster anna maria"],
        ),
        ("Holzwerk", ["holzwerk", "holzwerk"]),
        (" ", ["", ""]),
    ] {
        assert_eq!(name_keys(name), keys);
    }
}

#[test]
fn the_host_is_asked_for_names_and_numbers_but_not_for_programs() {
    let document = json!({"a":"Made for Anna Muster-Klein","b":"see ORD-10023","c":"AGFzbQ0AAQAAAA-1234",
            "fields":[{"berta_lang":{"type":"string"},"ORD-10024":null}]});
    let lookup = Lookup::of(&[&document]);
    for name in ["anna muster-klein", "berta lang"] {
        assert!(lookup.names.contains(name), "{name}");
    }
    for id in ["ORD-10023", "ORD-10024"] {
        assert!(lookup.records.contains(id), "{id}");
    }
    assert!(!lookup.records.iter().any(|id| id.starts_with("AGF")));
}

/// A shop shows a missing text in its main language, so every text has to have it.
#[test]
fn a_document_serves_the_shops_whose_main_language_all_its_texts_have() {
    let mut document = app("List limits");
    let languages =
        |document: &Value| release(Kind::App, document, &[], &Own::default()).languages();
    assert_eq!(languages(&document).unwrap(), ["de", "en"]);
    document["entities"] = json!([{"name":"limits","label":{"de-DE":"Grenzen","en":"Limits","es":"Límites"},"fields":[]}]);
    let common = languages(&document).unwrap();
    assert_eq!(common, ["de-DE", "en"]);
    for (main, served) in [
        ("de-DE", true),
        ("en-GB", true),
        ("de-AT", false),
        ("es-ES", false),
    ] {
        assert_eq!(serves(Some(&common), main), served, "{main}");
    }
    document["name"] = json!({"fr":"Longueur"});
    assert_eq!(languages(&document).unwrap(), Vec::<String>::new());
    document["name"] = json!({});
    document["entities"] = json!([]);
    assert_eq!(languages(&document), None);
    assert!(serves(None, "it-IT"));
}

/// A product, a promotion and a page as the snapshot of a shop has them.
fn sale() -> [(Kind, Value); 3] {
    [
        (
            Kind::Product,
            json!({"id":"device-10023","name":"Bagger, ein Tag","description":"Mietpreis je Tag","product_number":"ORD-10023","parent_id":null,
                "active":true,"price_decimal":119.0,"price":119.0,"tax_rate_decimal":19.0,"category":"objects","categoryIds":["tools-1"],
                "advanced_prices":[{"rule_id":"loyal","quantity_start":3,"quantity_end":null,"discount":0.1}],
                "media":[{"url":"/store-api/assets/a?shop=x"}],"translations":[{"locale":"en","name":"Excavator, one day","description":null}],
                "extra":{"taxClassId":"standard","seo":{"en":{"slug":"excavator"}}}}),
        ),
        (
            Kind::Promotion,
            json!({"name":{"en":"Two at once"},"active":true,"code":"TWO","kind":"percentage","amount":10.0,"exclusive":false,"priority":1,
                "maxUses":null,"start":null,"end":null,"rule":{"type":"andContainer","children":[{"type":"ruleReference","ruleId":"loyal"},
                {"type":"customerGroup","values":["b2b_gold"],"operator":"="}]}}),
        ),
        (
            Kind::Page,
            json!({"id":"rent","channel":"*","slug":"rent","title":"Rent","kind":"page","status":"published","starts_at":null,"author":"user-1",
                "seo":{"description":{"en":"Rent a device"}},"theme":{"accent":"#112233"},"content":{"blocks":[
                {"id":"b1","kind":"image","image":"/store-api/assets/b?shop=x","text":{"en":"Pick a day"},"products":["device-10023","lamp-7"],
                 "link":{"kind":"url","target":"https://partner.test/x","label":{"en":"More"}}},
                {"id":"b2","kind":"part","part":{"id":"product-card","version":1,"config":{"productId":"lamp-7","priceKind":"net"}}}]}}),
        ),
    ]
}

#[test]
fn records_that_leave_together_keep_their_ids_and_the_others_become_inputs() {
    let mut own = own();
    own.records.insert("device-10023".into(), "product".into());
    let carried = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect();
    own.carried = [
        (
            "product".to_owned(),
            carried(&["device-10023", "ORD-10023"]),
        ),
        ("rule".to_owned(), carried(&["loyal"])),
    ]
    .into();
    let first = sale().map(|(kind, document)| release(kind, &document, &[], &own));
    let unnamed: Vec<_> = first.iter().flat_map(|r| r.unnamed.clone()).collect();
    assert_eq!(
        unnamed,
        [
            ("customerGroup", "b2b_gold"),
            ("address", "/store-api/assets/b?shop=x"),
            ("address", "https://partner.test/x"),
            ("product", "lamp-7"),
        ]
        .map(|(kind, value)| (kind.to_owned(), value.to_owned()))
    );
    own.assigned = unnamed
        .into_iter()
        .enumerate()
        .map(|(at, key)| (key, format!("value_{at}")))
        .collect();
    let [product, promotion, page] =
        sale().map(|(kind, document)| release(kind, &document, &[], &own));
    for (left, kind) in [(&product, "terms"), (&promotion, "terms"), (&page, "text")] {
        assert!(left.leaving.iter().any(|field| field.class == kind));
        assert!(
            left.open()
                .all(|f| matches!(f.reason, Reason::Terms | Reason::FreeText))
        );
        assert!(left.unnamed.is_empty());
    }
    assert!(product.stays.contains(&"/media".to_owned()));
    assert_eq!(product.document["product_number"], "ORD-10023");
    assert_eq!(product.document.get("category"), None);
    assert_eq!(
        promotion
            .document
            .pointer("/rule/children/1/values/0")
            .unwrap(),
        "input:customerGroup:value_0"
    );
    let block = &page.document["content"]["blocks"][0];
    assert_eq!(block["image"], "input:address:value_1");
    assert_eq!(block["link"]["target"], "input:address:value_2");
    assert_eq!(
        block["products"],
        json!(["device-10023", "input:product:value_3"])
    );
    assert_eq!(page.document.get("author"), None);
    assert_eq!(page.inputs.len(), 3);
    // Whoever receives the documents reads them with the same list and finds nothing that has to stay.
    let theirs = Own {
        carried: own.carried,
        ..Own::default()
    };
    for (kind, left) in [
        (Kind::Product, product),
        (Kind::Promotion, promotion),
        (Kind::Page, page),
    ] {
        let read = release(kind, &left.document, &[], &theirs);
        assert_eq!(
            (&read.document, &read.inputs),
            (&left.document, &left.inputs)
        );
        assert!(read.stays.is_empty() && read.unnamed.is_empty());
    }
}

#[test]
fn a_field_that_is_not_on_the_list_of_a_product_or_page_stops_it() {
    for (kind, mut document) in sale() {
        document["stock"] = json!(4);
        let found = release(kind, &document, &[], &own());
        assert!(
            open(&found).contains(&("/stock", Reason::UnknownField)),
            "{kind:?}"
        );
    }
}
