//! The texts of a document in the languages of the shop that takes it over: it keeps those it has, under the names it
//! stores them, and a flow speaks one of them.
use serde_json::{Map, Value, json};
use veyndo_core::document_release::{Kind, Own, child, release};
use veyndo_core::localized::Languages;
use veyndo_shop::types::settings::Settings;

/// The fields of a product that hold more than one text for each language.
const BY_LANGUAGE: [&str; 3] = [
    "/extra/richDescription",
    "/extra/seo",
    "/extra/specifications",
];

/// The places that hold a text for each language, as the released lists name them.
fn translated(kind: Kind, document: &Value) -> Vec<String> {
    let found = release(kind, document, &[], &Own::default()).leaving;
    let texts = found
        .into_iter()
        .filter(|field| ["label", "text"].contains(&field.class) && field.value.is_object());
    texts.map(|field| field.pointer).collect()
}
/// The formatted texts of a page, wherever its sections stand.
fn formatted(value: &Value, pointer: &str, places: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (name, item) in fields {
                let place = child(pointer, name);
                if name == "rich" {
                    places.push(place);
                } else {
                    formatted(item, &place, places);
                }
            }
        }
        Value::Array(items) => {
            for (at, item) in items.iter().enumerate() {
                formatted(item, &child(pointer, &at.to_string()), places);
            }
        }
        _ => {}
    }
}

/// The translated texts the owner of a document compares with the languages of the shop.
pub(crate) fn places(kind: Kind, document: &Value) -> Vec<String> {
    let mut places = match kind {
        Kind::Flow | Kind::Rule | Kind::Promotion => vec!["/name".to_owned()],
        Kind::Page | Kind::Product => translated(kind, document),
        _ => vec![],
    };
    if kind == Kind::Page {
        formatted(document, "", &mut places);
    }
    if kind == Kind::Product {
        places.extend(BY_LANGUAGE.map(str::to_owned));
    }
    if kind == Kind::Flow {
        places.push("/instruction".into());
        let steps = document
            .pointer("/pipeline/nodes")
            .and_then(Value::as_array);
        let steps = 0..steps.map_or(0, Vec::len);
        places.extend(steps.map(|at| format!("/pipeline/nodes/{at}/config/instruction")));
    }
    places
}

fn kept(texts: &mut Value, languages: Languages<'_>) {
    let Some(map) = texts.as_object_mut() else {
        return;
    };
    let kept: Map<String, Value> = std::mem::take(map)
        .into_iter()
        .filter_map(|(locale, text)| Some((languages.key(known(&locale, languages)?), text)))
        .collect();
    *map = kept;
}

/// The language of the shop a text in `locale` is read in.
pub(crate) fn known<'a>(locale: &str, languages: Languages<'a>) -> Option<&'a str> {
    let base = |locale: &str| locale.split('-').next().map(str::to_owned);
    let mut enabled = languages.enabled.iter();
    let own = enabled.find(|known| **known == locale || base(known) == base(locale))?;
    Some(own)
}

/// Keeps the languages this shop has.
pub(crate) fn heard(kind: Kind, document: &mut Value, settings: &Settings) {
    let languages = settings.languages();
    for place in places(kind, document) {
        if let Some(texts) = document.pointer_mut(&place) {
            kept(texts, languages);
        }
    }
    let Some(fields) = document.as_object_mut().filter(|_| kind == Kind::Flow) else {
        return;
    };
    let spoken = |locale: &Value| {
        locale
            .as_str()
            .is_some_and(|locale| settings.locales.iter().any(|l| l == locale))
    };
    if !fields.get("locale").is_some_and(spoken) {
        fields.insert("locale".into(), json!(settings.main_locale));
    }
}
