//! The units of a shop in the form a package has them, and the other way round. A package holds a model with all its
//! parts and an app as its definition; every other unit is the document the release chain knows.
use crate::modular_commerce::sharing;
use crate::sharing::languages;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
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
        Kind::App => value.get("manifest").cloned().unwrap_or_default(),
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
    if kind != Kind::Product {
        let mut value = value.clone();
        languages::heard(kind, &mut value, settings);
        return Some(value);
    }
    let own = settings.languages();
    let mut told = retold(value, from, own.main)?;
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
    if kind == Kind::Product {
        if let Some((base, arrived)) = &arrived
            && TOLD.iter().all(|name| arrived.get(name) == value.get(name))
        {
            let mut value = value.clone();
            for name in TOLD {
                value[name] = base.get(name).cloned().unwrap_or_default();
            }
            return Some(value);
        }
        return retold(value, &settings.main_locale, main);
    }
    let mut value = value.clone();
    if let Some((base, arrived)) = arrived {
        let mut places = languages::places(kind, &value);
        places.push("/locale".into());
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
    Some(value)
}

/// The units the release chain writes for one unit of a package whose inputs are filled in.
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
        Kind::Model => return sharing::release_units(value),
        Kind::App => {
            return Ok(vec![(
                key.to_owned(),
                json!({"manifest": value, "active": true}),
            )]);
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
