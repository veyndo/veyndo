//! Actual Rust parsers, encryption and template consumers reject escalation/injection and preserve language behavior.
use super::*;
use veyndo_provider_email::templates;
#[test]
fn settings_have_compiler_types_and_fail_closed_runtime_boundaries() {
    let s = config::parse(&json!({})).unwrap();
    assert!(!s.enabled);
    assert!(s.dry_run);
    assert!(s.notify_consumer_requests);
    for v in [
        json!({"enabled":"true"}),
        json!({"dryRun":0}),
        json!({"provider":"shell"}),
        json!({"smtpPort":65536}),
        json!({"smtpPort":0}),
        json!({"locale":"xx"}),
        json!({"fromName":"ok\r\nBCC: bad"}),
        json!({"smtpHost":"http://internal"}),
        json!({"templates":{"xx":{}}}),
        json!({"templates":{"en":{"execute":"rm"}}}),
        json!({"apiKey":"leaked"}),
    ] {
        assert!(config::parse(&v).is_err(), "{v}");
    }
}
#[test]
fn encryption_is_randomized_authenticated_and_tenant_app_bound() {
    let cipher = crypto::Crypto::new("BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=").unwrap();
    let value = json!({"password":"private-fixture-secret"});
    let a = cipher.seal("one", "email", &value).unwrap();
    let b = cipher.seal("one", "email", &value).unwrap();
    assert_ne!(a, b);
    assert!(!String::from_utf8_lossy(&a).contains("private-fixture-secret"));
    assert_eq!(cipher.open("one", "email", &a).unwrap(), value);
    assert!(cipher.open("two", "email", &a).is_err());
    assert!(cipher.open("one", "gmail", &a).is_err());
    let mut changed = a;
    changed[15] ^= 1;
    assert!(cipher.open("one", "email", &changed).is_err());
    assert!(crypto::Crypto::new("short").is_err());
}
#[test]
fn envelopes_reject_header_injection_and_unsafe_recipient_lists() {
    let s = config::Settings::default();
    for v in [
        json!({"to":"a@example.test","subject":"x\r\nBcc: injected","text":"x"}),
        json!({"to":"a@example.test","subject":"x","text":1}),
        json!({"to":[],"subject":"x","text":"x"}),
        json!({"to":"a@example.test","subject":"x","text":""}),
        json!({"to":"a@example.test","subject":"x","text":"x","execute":true}),
        json!({"to":"a@example.test\nother","subject":"x","text":"x"}),
    ] {
        assert!(templates::envelope(&v, &s).is_err());
    }
    let many = vec!["a@example.test"; 11];
    assert!(templates::envelope(&json!({"to":many,"subject":"x","text":"x"}), &s).is_err());
    assert!(
        templates::envelope(
            &json!({"to":"a@example.test","subject":"x","text":"x","bcc":["b@example.test"]}),
            &s
        )
        .is_ok()
    );
}
#[test]
fn real_order_template_is_localized_and_html_variables_are_escaped() {
    let mut s = config::Settings::default();
    let event = json!({"order":{"orderNumber":"RAC-42","currencyId":"EUR","orderCustomer":{"email":"buyer@example.test","firstName":"<Ada>"},"cart":{"price":{"totalPrice":12.5}}}});
    let mut subjects = std::collections::BTreeSet::new();
    for locale in ["en", "de", "fr", "es"] {
        let mail = templates::order(&json!({"event":event,"locale":locale}), &s).unwrap();
        assert!(mail.subject.contains("RAC-42"));
        subjects.insert(mail.subject);
        assert!(
            mail.text
                .contains(if locale == "en" { "12.50" } else { "12,50" })
        );
    }
    assert_eq!(subjects.len(), 4);
    s.templates.insert(
        "en".into(),
        config::Template {
            html: Some("<p>{firstName}</p>".into()),
            ..Default::default()
        },
    );
    assert_eq!(
        templates::order(&json!({"event":event}), &s).unwrap().html,
        "<p>&lt;Ada&gt;</p>"
    );
    s.templates.get_mut("en").unwrap().subject = Some("{unknown}".into());
    assert!(templates::order(&json!({"event":event}), &s).is_err());
    assert!(templates::order(&json!({"event":{}}), &s).is_err());
}

#[test]
fn order_mail_uses_frozen_currency_precision_and_exact_amount() {
    let s = config::Settings::default();
    for (code, scale, minor, rendered) in [("JPY", 0, 1234, "1234"), ("KWD", 3, 7123, "7.123")] {
        let event = json!({"order":{"orderNumber":"FX-1","currencyId":"EUR",
            "money":{"minor":minor,"currency":{"code":code,"scale":scale}},
            "orderCustomer":{"email":"buyer@example.test","firstName":"Ada"},
            "cart":{"price":{"totalPrice":999.99}}}});
        let mail = templates::order(&json!({"event":event,"locale":"en"}), &s).unwrap();
        assert!(mail.text.contains(&format!("{rendered} {code}")));
        assert!(!mail.text.contains("999.99"));
        let mail = templates::order(&json!({"event":event,"locale":"de"}), &s).unwrap();
        assert!(mail.text.contains(&rendered.replace('.', ",")));
    }
}
#[test]
fn order_mail_lists_what_was_agreed_and_an_old_saved_template_does_too() {
    let mut s = config::Settings::default();
    let event = json!({"order":{"orderNumber":"RAC-7","currencyId":"EUR","orderCustomer":{"email":"buyer@example.test","firstName":"Ada"},
        "cart":{"locale":"de-DE","timeZone":"Europe/Berlin","price":{"currency":"EUR","totalPrice":0.0},"lineItems":[
            {"label":"Strom <Halle>","quantity":1,"price":{"totalPrice":0.0},"offer":{"charge":"usage","tariff":{"unit":"kWh","currency":"EUR","minorPerUnit":42}}}]}}});
    let mail = |s: &config::Settings| templates::order(&json!({"event":event}), s).unwrap();
    let listed = "RAC-7.\n\n1 × Strom <Halle>: nach Verbrauch\n   0,42\u{a0}€ je kWh\n\nGesamtbetrag: 0,00 EUR.";
    assert!(mail(&s).text.ends_with(listed), "{}", mail(&s).text);
    // Studio saves every field of a template, so a changed subject kept the default text of its day.
    let saved = config::Template {
        subject: Some("Danke für {orderNumber}".into()),
        text: Some("Hallo {firstName},\nvielen Dank für deine Bestellung {orderNumber}. Gesamtbetrag: {totalPrice} {currency}.".into()),
        html: Some("<p>{items}</p>".into()),
    };
    s.templates.insert("de".into(), saved);
    assert_eq!(mail(&s).subject, "Danke für RAC-7");
    assert!(mail(&s).text.ends_with(listed));
    assert_eq!(
        mail(&s).html,
        "<p>1 × Strom &lt;Halle&gt;: nach Verbrauch<br>\n   0,42\u{a0}€ je kWh</p>"
    );
    s.templates.get_mut("de").unwrap().text = Some("Bestellung {orderNumber}".into());
    assert_eq!(mail(&s).text, "Bestellung RAC-7");
}
#[test]
fn a_guest_without_a_name_is_greeted_without_a_hole() {
    let mut s = config::Settings::default();
    let mail = |customer: Value, locale: &str, s: &config::Settings| {
        let mut customer = customer;
        customer["email"] = json!("guest@example.test");
        let event = json!({"order":{"orderNumber":"RAC-8","currencyId":"EUR","orderCustomer":customer,"cart":{"price":{"totalPrice":1}}}});
        templates::order(&json!({"event":event,"locale":locale}), s).unwrap()
    };
    for (locale, greeting) in [
        ("en", "Hello"),
        ("de", "Hallo"),
        ("fr", "Bonjour"),
        ("es", "Hola"),
    ] {
        let first = |customer: Value| {
            let mail = mail(customer, locale, &s);
            mail.text.lines().next().unwrap().to_owned()
        };
        for nobody in [
            json!({}),
            json!({"firstName":""}),
            json!({"firstName":" ","name":""}),
        ] {
            assert_eq!(first(nobody), format!("{greeting},"));
        }
        assert_eq!(
            first(json!({"firstName":"Ada","name":"Ada L"})),
            format!("{greeting} Ada,")
        );
        assert_eq!(
            first(json!({"firstName":"","name":"Ada L"})),
            format!("{greeting} Ada L,")
        );
    }
    let own = config::Template {
        subject: Some("{firstName}, danke für {orderNumber}".into()),
        text: Some("{firstName}, danke.\nBis bald!".into()),
        html: Some("<p>Moin {firstName}!</p>".into()),
    };
    s.templates.insert("de".into(), own);
    let nobody = mail(json!({}), "de", &s);
    assert_eq!(nobody.subject, "danke für RAC-8");
    assert_eq!(nobody.text, "danke.\nBis bald!");
    assert_eq!(nobody.html, "<p>Moin!</p>");
    assert_eq!(
        mail(json!({"firstName":"Ada"}), "de", &s).subject,
        "Ada, danke für RAC-8"
    );
    // An address of the API can break its name over two lines or fill the whole field; neither may stop the mail.
    let broken = mail(
        json!({"firstName":"","name":"Ada\r\n Love\u{0}lace"}),
        "de",
        &s,
    );
    assert_eq!(broken.subject, "Ada Love lace, danke für RAC-8");
    assert_eq!(broken.text, "Ada Love lace, danke.\nBis bald!");
    let long = "Ada ".repeat(40);
    let wide = config::Template {
        subject: Some(
            "{firstName}, vielen herzlichen Dank für deine Bestellung {orderNumber}".into(),
        ),
        ..s.templates["de"].clone()
    };
    s.templates.insert("de".into(), wide);
    let long = mail(json!({"firstName":"","name":long}), "de", &s);
    assert_eq!(
        long.subject,
        "vielen herzlichen Dank für deine Bestellung RAC-8"
    );
    assert!(long.text.starts_with("Ada Ada"));
}
#[test]
fn consumer_receipts_preserve_declaration_and_do_not_claim_resolution() {
    let s = config::Settings::default();
    for locale in ["en", "de", "fr", "es"] {
        let event = json!({"requestId":"req-42","kind":"withdrawal","receipt":{"locale":locale,"email":"buyer@example.test","name":"Synthetic Buyer","message":"withdraw","reference":"RAC-42","receivedAt":"2026-10-07T00:00:00Z"}});
        let receipt = templates::consumer(&event, &s).unwrap();
        let m = templates::envelope(&receipt, &s).unwrap();
        assert!(m.text.contains("req-42"));
        assert!(m.text.contains("receivedAt"));
        assert!(m.text.contains("RAC-42"));
    }
}
#[test]
fn notification_retry_policy_denies_ambiguous_results_and_attempt_eight() {
    for n in [0, 1, 7] {
        assert!(veyndo_kernel::verified_kernel::notification_retry_admissible(true, n));
    }
    for n in [0, 1, 7, 8, u64::MAX] {
        assert!(!veyndo_kernel::verified_kernel::notification_retry_admissible(false, n));
    }
    for n in [8, 9, u64::MAX] {
        assert!(!veyndo_kernel::verified_kernel::notification_retry_admissible(true, n));
    }
}
