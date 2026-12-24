//! The units of a shop in the form a package has them, and the other way round. A package holds a model with all its
//! parts and an app as its definition with its contract; every other unit is the document the release chain knows.
use crate::sharing::languages;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use veyndo_app_platform::domain::package_contract::{apart, together};
use veyndo_core::document::view;
use veyndo_core::document_release::{Kind, child, input};
use veyndo_core::{Result, bad};
use veyndo_host::business_package as format;
use veyndo_shop::store::languages::registered;
use veyndo_shop::types::settings::Settings;

/// The app whose records are the pages of a shop.
pub(super) const PAGES: &str = "site_builder";

/// The kind of document a unit of a package is.
pub(super) fn kind(key: &str) -> Option<Kind> {
    let (name, _) = format::unit(key)?;
    Kind::ALL.into_iter().find(|kind| kind.name() == name)
}

/// Whether a unit is about what its key names. The writers of a release go by the document, a comparison with the shop by
/// the key. A flow, a rule and a promotion have no name but their key.
pub(super) fn is_named(key: &str, kind: Kind, value: &Value) -> bool {
    let of = |place: &str| value.pointer(place).and_then(Value::as_str);
    let versioned = |name: &str, version: &str| Some(format!("{}@{}", of(name)?, of(version)?));
    let stated = match kind {
        Kind::Flow | Kind::Rule | Kind::Promotion => return true,
        Kind::Model => versioned("/root/id", "/root/version"),
        Kind::PriceRule => versioned("/name", "/version"),
        Kind::Pool => of("/resourceKey").map(str::to_owned),
        Kind::Surface => of("/surface").map(str::to_owned),
        _ => of("/id").map(str::to_owned),
    };
    format::unit(key)
        .zip(stated)
        .is_some_and(|((_, id), stated)| id == stated)
}

/// The languages a shop keeps the texts of a product in.
pub(super) struct Locales {
    /// Its main language. The texts in it are the name and the description of the product itself.
    pub main: String,
    /// The locales of the installation by the ids it stores a translation under. No package names such an id.
    pub ids: BTreeMap<String, String>,
}
impl Locales {
    pub(super) async fn of(tx: &mut sqlx::PgConnection, shop: &Map<String, Value>) -> Result<Self> {
        #[derive(Default, Deserialize)]
        #[serde(default, rename_all = "camelCase")]
        struct Main {
            main_locale: String,
        }
        Ok(Self {
            main: shop
                .get("settings")
                .map(view::<Main>)
                .unwrap_or_default()
                .main_locale,
            ids: registered(tx).await?,
        })
    }
}

/// A translation of a product: as this installation stores it, or as a package states it.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Text {
    language_id: String,
    locale: String,
    name: Option<Value>,
    description: Option<Value>,
}
impl Text {
    fn told(&self, locale: &str) -> Value {
        json!({"locale": locale, "name": self.name, "description": self.description})
    }
    /// Whether it says what the product says itself.
    fn repeats(&self, product: &Value) -> bool {
        let same = |text: &Option<Value>, name: &str| {
            text.as_ref()
                .is_none_or(|text| text.is_null() || product.get(name) == Some(text))
        };
        same(&self.name, "name") && same(&self.description, "description")
    }
}
fn translations(product: &Value) -> Vec<Text> {
    product
        .get("translations")
        .map(view::<Vec<Text>>)
        .unwrap_or_default()
}

/// The document of a unit of the shop. A model is read from its definitions instead. An editor may store the texts of the
/// main language a second time as a translation; a document has them once.
pub(super) fn document(kind: Kind, value: &Value, locales: &Locales) -> Value {
    match kind {
        Kind::App => {
            let of = |name: &str| value.get(name).cloned();
            together(of("manifest").unwrap_or_default(), of("contract"))
        }
        Kind::Product => {
            let mut value = value.clone();
            let mut texts = BTreeMap::new();
            for text in translations(&value) {
                if let Some(locale) = locales.ids.get(&text.language_id)
                    && !(*locale == locales.main && text.repeats(&value))
                {
                    texts.insert(locale.clone(), text.told(locale));
                }
            }
            if let Some(fields) = value.as_object_mut() {
                fields.insert("translations".into(), texts.into_values().collect());
            }
            value
        }
        _ => value.clone(),
    }
}

/// Visits every text of a document with the place it stands in.
pub(super) fn texts(value: &Value, pointer: &str, visit: &mut impl FnMut(&str, &str)) {
    match value {
        Value::String(text) => visit(pointer, text),
        Value::Array(items) => {
            for (at, item) in items.iter().enumerate() {
                texts(item, &child(pointer, &at.to_string()), visit);
            }
        }
        Value::Object(fields) => {
            for (name, item) in fields {
                texts(item, &child(pointer, name), visit);
            }
        }
        _ => {}
    }
}

/// Puts another text in the place of every input `other` knows one for.
pub(super) fn replace(value: &mut Value, other: &impl Fn(&str, &str) -> Option<String>) {
    match value {
        Value::String(text) => {
            if let Some(new) = input(text).and_then(|(kind, name)| other(kind, name)) {
                *text = new;
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| replace(item, other)),
        Value::Object(fields) => fields.values_mut().for_each(|item| replace(item, other)),
        _ => {}
    }
}

/// The apps the steps of a flow or the parts of a page run.
pub(super) fn apps(kind: Kind, document: &Value) -> Vec<String> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Named {
        app: String,
    }
    fn collect(value: &Value, found: &mut Vec<String>) {
        match value {
            Value::Object(fields) => {
                for (name, item) in fields {
                    if ["appAction", "extension", "element", "config"].contains(&name.as_str()) {
                        found.push(view::<Named>(item).app);
                    }
                    collect(item, found);
                }
            }
            Value::Array(items) => items.iter().for_each(|item| collect(item, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    match kind {
        Kind::Flow => collect(document, &mut found),
        Kind::Page => {
            found.push(PAGES.to_owned());
            collect(document, &mut found);
        }
        _ => {}
    }
    found.retain(|app| !app.is_empty());
    found
}

/// The prices of a product in other currencies than that of the business.
const PRICES: &str = "/extra/currencyPrices";
/// The texts of a product: its name and description in the main language, and its translations.
const TOLD: [&str; 3] = ["name", "description", "translations"];

/// The names and descriptions of a product in the main language of `to` instead of `from`. `None` when it lacks that
/// language.
fn retold(product: &Value, from: &str, to: &str) -> Option<Value> {
    if from == to {
        return Some(product.clone());
    }
    let mut told = product.as_object()?.clone();
    let mut texts: BTreeMap<String, Text> = translations(product)
        .into_iter()
        .map(|text| (text.locale.clone(), text))
        .collect();
    let base = |locale: &str| locale.split('-').next().unwrap_or_default().to_owned();
    let main = texts.remove(to).or_else(|| texts.remove(&base(to)))?;
    let old = Text {
        name: told.get("name").cloned(),
        description: told.get("description").cloned(),
        ..Text::default()
    };
    texts.insert(from.to_owned(), old);
    told.insert("name".into(), main.name.filter(|name| !name.is_null())?);
    let description = main.description.filter(|text| !text.is_null());
    told.insert(
        "description".into(),
        description.unwrap_or_else(|| json!("")),
    );
    let texts = texts.iter().map(|(locale, text)| text.told(locale));
    told.insert("translations".into(), texts.collect());
    Some(Value::Object(told))
}

/// A unit of a package with its texts as this shop keeps them. `from` is the main language of the package; `None` when a
/// product has no name in the one of the shop.
pub(super) fn heard(kind: Kind, value: &Value, from: &str, settings: &Settings) -> Option<Value> {
    let mut value = value.clone();
    languages::heard(kind, &mut value, settings);
    if kind != Kind::Product {
        return Some(value);
    }
    // A shop keeps prices only in currencies it has.
    if let Some(prices) = value.pointer_mut(PRICES).and_then(Value::as_object_mut) {
        let known = &settings.currencies.definitions;
        prices.retain(|code, _| known.iter().any(|known| known.code == *code));
    }
    let own = settings.languages();
    let mut told = retold(&value, from, own.main)?;
    let mut kept: BTreeMap<String, Value> = BTreeMap::new();
    for text in translations(&told) {
        let Some(own) = languages::known(&text.locale, own) else {
            continue;
        };
        // The text in exactly this language comes before one of the same family.
        if own == text.locale || !kept.contains_key(own) {
            kept.insert(own.to_owned(), text.told(own));
        }
    }
    told.as_object_mut()?
        .insert("translations".into(), kept.into_values().collect());
    Some(told)
}

/// A unit of this shop with its texts as the package has to state them. What still says what arrived says what was signed,
/// also in the languages this shop does not have.
pub(super) fn told(
    kind: Kind,
    value: &Value,
    base: Option<&Value>,
    main: &str,
    settings: &Settings,
) -> Option<Value> {
    let arrived = base.and_then(|base| Some((base, heard(kind, base, main, settings)?)));
    let mut value = value.clone();
    if let Some((base, arrived)) = &arrived {
        let mut places = languages::places(kind, base);
        places.extend(["/locale".to_owned(), PRICES.to_owned()]);
        for place in places {
            let (Some(signed), Some(heard)) = (base.pointer(&place), arrived.pointer(&place))
            else {
                continue;
            };
            if let Some(now) = value.pointer_mut(&place).filter(|now| *now == heard) {
                *now = signed.clone();
            }
        }
    }
    if kind != Kind::Product {
        return Some(value);
    }
    if let Some((base, arrived)) = &arrived
        && TOLD.iter().all(|name| arrived.get(name) == value.get(name))
    {
        for name in TOLD {
            value[name] = base.get(name).cloned().unwrap_or_default();
        }
        return Some(value);
    }
    retold(&value, &settings.main_locale, main)
}

/// What the editor of a product would send for a product that arrives here, so its own check answers for it.
pub(super) fn edited(product: &Value, settings: &Settings) -> Value {
    let of = |name: &str| product.get(name).cloned().unwrap_or(Value::Null);
    let main = json!({"name": of("name"), "description": of("description")});
    let texts = translations(product).into_iter().map(|text| {
        (
            settings.languages().key(&text.locale),
            json!({"name": text.name, "description": text.description}),
        )
    });
    let mut texts: Map<String, Value> = texts.collect();
    texts.insert(settings.languages().key(&settings.main_locale), main);
    let extra = product.get("extra").cloned().unwrap_or_else(|| json!({}));
    json!({
        "id": of("id"), "translations": texts, "extra": extra,
        "commerce": {
            "price": of("price_decimal"), "taxRate": of("tax_rate_decimal"),
            "listPrice": of("list_price_decimal"), "regulationPrice": of("regulation_price_decimal"),
            "referencePrice": of("reference_price"), "advancedPrices": of("advanced_prices"),
            "minPurchase": of("min_purchase"), "purchaseSteps": of("purchase_steps"), "maxPurchase": of("max_purchase"),
            "deliveryDays": of("delivery_days"), "properties": of("properties"), "media": [],
        },
        "catalog": {
            "active": of("active"), "productNumber": of("product_number"), "categoryIds": [],
            "parentId": of("parent_id"), "options": of("options"),
        },
    })
}

/// The units the release chain writes for one unit of a package whose inputs are filled in. A model has units of its own,
/// see `sharing::release_units`.
pub(super) fn received(
    key: &str,
    kind: Kind,
    value: &Value,
    locales: &Locales,
) -> Result<Vec<(String, Value)>> {
    let mut fields: Map<String, Value> = value
        .as_object()
        .cloned()
        .ok_or_else(|| bad(format!("Invalid unit {key}")))?;
    let mut set = |name: &str, value: Value| {
        fields.insert(name.to_owned(), value);
    };
    match kind {
        Kind::App => {
            let (manifest, contract) = apart(value.clone());
            let stated = [
                ("manifest", Some(manifest)),
                ("active", Some(json!(true))),
                ("contract", contract),
            ];
            let unit = stated
                .into_iter()
                .filter_map(|(name, value)| Some((name.to_owned(), value?)));
            return Ok(vec![(key.to_owned(), Value::Object(unit.collect()))]);
        }
        // It runs only after a person in this shop switched it on.
        Kind::Flow => set("active", json!(false)),
        Kind::Product => {
            let of = |name: &str| value.get(name).cloned().unwrap_or(Value::Null);
            for name in ["price", "tax_rate", "list_price", "regulation_price"] {
                set(name, of(&format!("{name}_decimal")));
            }
            let mut texts: BTreeMap<&String, Value> = BTreeMap::new();
            for text in translations(value) {
                let mut ids = locales.ids.iter();
                if let Some((id, _)) = ids.find(|(_, locale)| **locale == text.locale) {
                    texts.insert(id, json!({"language_id": id, "name": text.name, "description": text.description}));
                }
            }
            set("translations", texts.into_values().collect());
            set("category", json!(""));
            set("media", json!([]));
        }
        _ => {}
    }
    Ok(vec![(key.to_owned(), Value::Object(fields))])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shop(main: &str, locales: &[&str]) -> Settings {
        let demo = include_str!("../../fixtures/demo-settings.json");
        let mut settings: Settings = serde_json::from_str(demo).unwrap();
        settings.main_locale = main.into();
        settings.locales = locales.iter().map(|locale| (*locale).to_owned()).collect();
        settings
    }

    #[test]
    fn a_product_that_arrives_in_another_main_language_leaves_as_it_was_signed() {
        let signed = json!({"id": "bike", "name": "Rad", "description": "", "translations": [
            {"locale": "en", "name": "Bike", "description": "Two wheels"},
            {"locale": "fr", "name": "Vélo", "description": null},
        ]});
        let shop = shop("en", &["en", "de"]);
        let arrived = heard(Kind::Product, &signed, "de", &shop).unwrap();
        assert_eq!(
            (&arrived["name"], &arrived["description"]),
            (&json!("Bike"), &json!("Two wheels"))
        );
        assert_eq!(
            arrived["translations"],
            json!([{"locale": "de", "name": "Rad", "description": ""}])
        );
        assert_eq!(
            told(Kind::Product, &arrived, Some(&signed), "de", &shop).unwrap(),
            signed
        );
        let mut renamed = arrived;
        renamed["name"] = json!("Bicycle");
        let told = told(Kind::Product, &renamed, Some(&signed), "de", &shop).unwrap();
        assert_eq!(told["name"], "Rad");
        assert_eq!(told["translations"][0]["name"], "Bicycle");
        assert_eq!(
            heard(Kind::Product, &signed, "de", &self::shop("es", &["es"])),
            None
        );
    }

    #[test]
    fn a_product_names_languages_and_no_id_of_an_installation() {
        let ids = |one: &str, two: &str| {
            let ids = [(one.into(), "de-DE".into()), (two.into(), "en-GB".into())].into();
            let main = "de-DE".into();
            Locales { main, ids }
        };
        let text =
            |id: &str, name: &str| json!({"language_id": id, "name": name, "description": null});
        let stored = json!({"id": "bike", "name": "Rad", "translations": [text("1", "Rad"), text("2", "Bike")]});
        let document = document(Kind::Product, &stored, &ids("1", "2"));
        assert_eq!(
            document["translations"],
            json!([{"locale": "en-GB", "name": "Bike", "description": null}])
        );
        let differs = json!({"id": "bike", "name": "Fahrrad", "translations": [text("1", "Rad")]});
        let differs = super::document(Kind::Product, &differs, &ids("1", "2"));
        assert_eq!(differs["translations"][0]["locale"], "de-DE");
        // The other installation counts its languages in another order.
        let received = received("product:bike", Kind::Product, &document, &ids("9", "3")).unwrap();
        assert_eq!(received[0].1["translations"], json!([text("3", "Bike")]));
    }

    #[test]
    fn a_flow_keeps_the_languages_of_the_shop_and_leaves_with_all_that_were_signed() {
        let signed = json!({"name": {"de": "Prüfen", "fr": "Vérifier"}, "locale": "fr", "pipeline": {"nodes": [
            {"config": {"instruction": {"de": "Lesen", "fr": "Lire"}}},
        ]}});
        let shop = shop("de", &["de", "en"]);
        let arrived = heard(Kind::Flow, &signed, "de", &shop).unwrap();
        assert_eq!(
            (&arrived["name"], &arrived["locale"]),
            (&json!({"de": "Prüfen"}), &json!("de"))
        );
        assert_eq!(
            told(Kind::Flow, &arrived, Some(&signed), "de", &shop).unwrap(),
            signed
        );
        let mut changed = arrived;
        changed["name"] = json!({"de": "Freigeben"});
        let left = told(Kind::Flow, &changed, Some(&signed), "de", &shop).unwrap();
        assert_eq!(left["name"], json!({"de": "Freigeben"}));
        assert_eq!(left["pipeline"], signed["pipeline"]);
    }

    /// The editors of a page and of a product refuse a language or a currency the shop does not have.
    #[test]
    fn a_page_and_a_product_keep_what_the_shop_has_and_leave_as_they_were_signed() {
        let texts = |text: &str| json!({"de": text, "en": text, "es": text});
        let only = |text: &str| json!({"es": text});
        let rich = json!([{"type": "paragraph", "text": "x"}]);
        let page = |texts: &dyn Fn(&str) -> Value, rich: Value| {
            json!({"id": "day", "slug": "day", "title": "Day", "content": {"blocks": [
                {"id": "a", "kind": "text", "text": texts("Hola"), "rich": rich, "link": {"kind": "page", "target": "x", "label": texts("Ir")}},
                {"id": "b", "kind": "columns", "cells": [{"id": "c", "blocks": [{"id": "d", "kind": "image", "imageAlt": texts("Foto")}]}]},
                {"id": "e", "kind": "part", "part": {"id": "cinema-hero", "version": 1, "config": {"headline": texts("Banco")}}},
            ]}})
        };
        let product = |extra: Value| json!({"id": "bike", "name": "Bici", "description": "", "translations": [], "extra": extra});
        let shop = shop("es", &["es"]);
        for (kind, signed, kept) in [
            (
                Kind::Page,
                page(&texts, json!({"de": rich, "es": rich})),
                page(&only, json!({"es": rich})),
            ),
            (
                Kind::Product,
                product(json!({
                    "seo": {"de": {"title": "Rad"}, "es": {"title": "Bici"}}, "specifications": {"de": {"a": "b"}},
                    "richDescription": {"en": rich, "es": rich}, "optionValues": {"Color": {"red": texts("Rojo")}},
                    "currencyPrices": {"EUR": {"price": "1.00"}, "XAU": {"price": "2.00"}},
                })),
                product(json!({
                    "seo": {"es": {"title": "Bici"}}, "specifications": {},
                    "richDescription": {"es": rich}, "optionValues": {"Color": {"red": only("Rojo")}},
                    "currencyPrices": {"EUR": {"price": "1.00"}},
                })),
            ),
        ] {
            let arrived = heard(kind, &signed, "es", &shop).unwrap();
            assert_eq!(arrived, kept);
            let told = told(kind, &arrived, Some(&signed), "es", &shop).unwrap();
            assert_eq!(told, signed);
        }
    }

    #[test]
    fn a_product_that_arrives_is_checked_like_one_an_editor_sends() {
        let shop = shop("de", &["de", "en"]);
        let product = |change: &dyn Fn(&mut Value)| {
            let mut product = json!({
                "id": "bike", "name": "Rad", "description": "", "translations": [{"locale": "en", "name": "Bike", "description": null}],
                "price_decimal": 60, "tax_rate_decimal": 19, "list_price_decimal": null, "regulation_price_decimal": null,
                "reference_price": {"purchase_unit": 1, "reference_unit": 1, "unit_name": "l"},
                "advanced_prices": [{"rule_id": "big", "quantity_start": 2, "quantity_end": null, "discount": 0.1}],
                "min_purchase": 1, "purchase_steps": 1, "max_purchase": null, "delivery_days": 2, "properties": {"a": "b"},
                "active": true, "product_number": "1", "parent_id": null, "options": {}, "extra": {"digital": true},
            });
            change(&mut product);
            veyndo_studio::service::catalog_import::check(&shop, &edited(&product, &shop))
                .map(|_| ())
        };
        assert!(product(&|_| {}).is_ok());
        let wrong = [
            ("/tax_rate_decimal", json!(900)),
            ("/price_decimal", json!(-1)),
            ("/min_purchase", json!(0)),
            ("/advanced_prices/0/discount", json!(300)),
            ("/extra/digital", json!("maybe")),
            ("/delivery_days", json!(-7)),
        ];
        for (place, value) in wrong {
            let found = product(&|product| *product.pointer_mut(place).unwrap() = value.clone());
            assert!(found.is_err(), "{place}");
        }
    }

    #[test]
    fn a_key_follows_from_the_document() {
        for (key, kind, value) in [
            ("product:bike", Kind::Product, json!({"id": "bike"})),
            (
                "offer:offer:day@1.0.0",
                Kind::Offer,
                json!({"id": "offer:day@1.0.0"}),
            ),
            ("pool:room", Kind::Pool, json!({"resourceKey": "room"})),
            ("app:notes", Kind::App, json!({"id": "notes"})),
            (
                "appdata:site_builder:pages:day",
                Kind::Page,
                json!({"id": "day"}),
            ),
            (
                "price-rule:tenth@1.0.0",
                Kind::PriceRule,
                json!({"name": "tenth", "version": "1.0.0"}),
            ),
            (
                "model:day@1.0.0",
                Kind::Model,
                json!({"root": {"id": "day", "version": "1.0.0"}}),
            ),
        ] {
            assert!(is_named(key, kind, &value), "{key}");
            assert!(!is_named(&format!("{key}2"), kind, &value), "{key}");
            assert!(!is_named(key, kind, &json!({})), "{key}");
        }
        assert!(is_named("rule:big", Kind::Rule, &json!({})));
    }

    #[test]
    fn the_apps_of_a_flow_are_those_its_steps_run() {
        let flow = json!({"action": "pipeline", "pipeline": {"nodes": [
            {"kind": "action", "action": "app_action", "config": {"app": "webhooks", "arguments": {"app": "none"}}},
            {"kind": "action", "action": "note", "config": {"instruction": "x"}},
        ]}});
        assert_eq!(apps(Kind::Flow, &flow), ["webhooks"]);
        assert!(apps(Kind::Rule, &flow).is_empty());
    }
}
