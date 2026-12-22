//! Kit part configurations checked against the JSON Schemas generated from the frontend part contracts.
//!
//! `part-schemas.json` is written by `frontend/tests/unit/site-parts.test.tsx`
//! (`WRITE_PART_SCHEMAS=1`) and that test fails on drift. This validator supports
//! exactly the keywords the contracts emit; a test rejects any other keyword.
use serde_json::{Map, Value};
use std::sync::OnceLock;

/// The placeable parts: id → `{version, config}` JSON Schema.
pub(crate) fn catalogue() -> &'static Map<String, Value> {
    static CATALOGUE: OnceLock<Map<String, Value>> = OnceLock::new();
    CATALOGUE.get_or_init(|| {
        serde_json::from_str(include_str!("part-schemas.json"))
            .expect("generated part schemas are valid JSON")
    })
}

/// A failed check: the field path (from the schema, never from input) and the rule.
pub(crate) type Violation = (String, String);

/// Validates one placed part and returns the product IDs its configuration names.
pub(crate) fn validate(id: &str, version: u64, config: &Value) -> Result<Vec<String>, Violation> {
    let Some(entry) = catalogue().get(id) else {
        let ids = catalogue().keys().cloned().collect::<Vec<_>>().join(", ");
        return Err(("part.id".into(), format!("use a placeable part: {ids}")));
    };
    let expected = entry["version"].as_u64().unwrap_or(0);
    if version != expected {
        return Err(("part.version".into(), format!("use version {expected}")));
    }
    let mut products = Vec::new();
    check(&entry["config"], config, "part.config", &mut products)?;
    // Rules a JSON Schema cannot state: stage app items name an installed app's element by identifier.
    if id == "cinema-stage" {
        let ident = |v: &Value| {
            v.as_str().is_some_and(|s| {
                s.len() <= 32
                    && s.starts_with(|c: char| c.is_ascii_lowercase())
                    && s.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            })
        };
        for (i, item) in config["items"].as_array().into_iter().flatten().enumerate() {
            let element = &item["element"];
            if item["kind"] == "app"
                && !(ident(&element["app"])
                    && ident(&element["surface"])
                    && element["app"] != "site_builder")
            {
                return Err(fail(
                    &format!("part.config.items[{i}].element"),
                    "name an installed app element",
                ));
            }
        }
    }
    // Rules a JSON Schema cannot state: an offer section names what it sells, a time picker what it books.
    let names = |field: &str| config.get(field).is_some();
    if id == "offer-bundle" && !names("modelId") && !names("productId") {
        return Err(fail("part.config.modelId", "choose an offer or a product"));
    }
    if id == "capacity-slot" && !names("resourceKey") && !(names("modelId") && names("lineId")) {
        return Err(fail(
            "part.config.modelId",
            "choose an offer with its line, or a capacity pool",
        ));
    }
    // Rules a JSON Schema cannot state: a hero video always has a poster image.
    if id == "cinema-hero" && config.get("video").is_some() && config.get("poster").is_none() {
        return Err(fail("part.config.poster", "a video needs a poster image"));
    }
    Ok(products)
}

/// An HTTPS MP4/WebM address without credentials.
fn video(s: &str) -> bool {
    reqwest::Url::parse(s).is_ok_and(|u| {
        u.scheme() == "https"
            && u.username().is_empty()
            && u.password().is_none()
            && (u.path().ends_with(".mp4") || u.path().ends_with(".webm"))
    })
}
fn fail(path: &str, rule: &str) -> Violation {
    (path.to_string(), rule.to_string())
}

fn check(
    schema: &Value,
    value: &Value,
    path: &str,
    products: &mut Vec<String>,
) -> Result<(), Violation> {
    if let Some(options) = schema.get("enum").and_then(Value::as_array)
        && !options.contains(value)
    {
        let names = options
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        return Err(fail(path, &format!("use one of {names}")));
    }
    match schema.get("type").and_then(Value::as_str) {
        Some("object") => {
            let object = value
                .as_object()
                .ok_or_else(|| fail(path, "use an object"))?;
            // A record (text per content language): bounded keys, every value checked alike.
            if let Some(values) = schema.get("additionalProperties").filter(|v| v.is_object()) {
                let keys = schema.get("propertyNames").cloned().unwrap_or(Value::Null);
                if object.len() > 40 {
                    return Err(fail(path, "use at most 40 entries"));
                }
                for (key, item) in object {
                    if !keys.is_null() {
                        check(&keys, &Value::String(key.clone()), path, products)?;
                    }
                    check(values, item, &format!("{path}.*"), products)?;
                }
                return Ok(());
            }
            let empty = Map::new();
            let properties = schema
                .get("properties")
                .and_then(Value::as_object)
                .unwrap_or(&empty);
            if object.keys().any(|key| !properties.contains_key(key)) {
                let names = properties.keys().cloned().collect::<Vec<_>>().join(", ");
                return Err(fail(path, &format!("use only the fields {names}")));
            }
            for required in schema
                .get("required")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let name = required.as_str().unwrap_or_default();
                if !object.contains_key(name) {
                    return Err(fail(&format!("{path}.{name}"), "required"));
                }
            }
            for (name, spec) in properties {
                if let Some(field) = object.get(name) {
                    check(spec, field, &format!("{path}.{name}"), products)?;
                }
            }
            // A button target follows the same rules as section links; product targets must be owned.
            if schema.get("format").and_then(Value::as_str) == Some("site-link") {
                super::commands::link(value, path).map_err(|_| fail(path, "use a valid link"))?;
                if object.get("kind").and_then(Value::as_str) == Some("product")
                    && let Some(target) = object.get("target").and_then(Value::as_str)
                {
                    products.push(target.to_string());
                }
            }
        }
        Some("array") => {
            let items = value.as_array().ok_or_else(|| fail(path, "use a list"))?;
            let min = schema.get("minItems").and_then(Value::as_u64).unwrap_or(0);
            let max = schema.get("maxItems").and_then(Value::as_u64).unwrap_or(64);
            if (items.len() as u64) < min || (items.len() as u64) > max {
                return Err(fail(path, &format!("use {min}–{max} entries")));
            }
            let spec = schema
                .get("items")
                .ok_or_else(|| fail(path, "unsupported part schema"))?;
            for (i, item) in items.iter().enumerate() {
                check(spec, item, &format!("{path}[{i}]"), products)?;
            }
        }
        Some("string") => {
            let text = value.as_str().ok_or_else(|| fail(path, "use a string"))?;
            // Zod counts UTF-16 code units; match it exactly.
            let length = text.encode_utf16().count() as u64;
            let min = schema.get("minLength").and_then(Value::as_u64).unwrap_or(0);
            let max = schema
                .get("maxLength")
                .and_then(Value::as_u64)
                .unwrap_or(u64::MAX);
            if length < min || length > max {
                return Err(fail(path, &format!("use {min}–{max} characters")));
            }
            match schema.get("format").and_then(Value::as_str) {
                Some("product-id") => products.push(text.to_string()),
                Some("site-image") if !super::safe_image(text) => {
                    return Err(fail(path, "use an owned or HTTPS image"));
                }
                Some("video-url") if !video(text) => {
                    return Err(fail(path, "use an HTTPS MP4 or WebM video"));
                }
                Some("date-time") if chrono::DateTime::parse_from_rfc3339(text).is_err() => {
                    return Err(fail(path, "use an ISO 8601 date and time"));
                }
                _ => {}
            }
        }
        Some(kind @ ("number" | "integer")) => {
            let number = value
                .as_f64()
                .filter(|n| n.is_finite())
                .ok_or_else(|| fail(path, "use a number"))?;
            if kind == "integer" && !(value.is_i64() || value.is_u64()) {
                return Err(fail(path, "use a whole number"));
            }
            let min = schema
                .get("minimum")
                .and_then(Value::as_f64)
                .unwrap_or(f64::MIN);
            let max = schema
                .get("maximum")
                .and_then(Value::as_f64)
                .unwrap_or(f64::MAX);
            if number < min || number > max {
                return Err(fail(path, &format!("use a value from {min} to {max}")));
            }
        }
        Some("boolean") => {
            if !value.is_boolean() {
                return Err(fail(path, "use true or false"));
            }
        }
        _ => return Err(fail(path, "unsupported part schema")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SUPPORTED: &[&str] = &[
        "$schema",
        "type",
        "properties",
        "required",
        "enum",
        "default",
        "minLength",
        "maxLength",
        "format",
        "minimum",
        "maximum",
        "items",
        "minItems",
        "maxItems",
        "propertyNames",
        "additionalProperties",
    ];

    fn keywords(schema: &Value) {
        let object = schema.as_object().expect("schema object");
        for (key, value) in object {
            assert!(
                SUPPORTED.contains(&key.as_str()),
                "unsupported keyword {key}"
            );
            if key == "properties" {
                value.as_object().unwrap().values().for_each(keywords);
            }
            if ["items", "propertyNames", "additionalProperties"].contains(&key.as_str()) {
                keywords(value);
            }
        }
    }

    #[test]
    fn generated_schemas_use_only_supported_keywords() {
        assert!(catalogue().contains_key("product-card"));
        for entry in catalogue().values() {
            assert!(entry["version"].as_u64().is_some());
            keywords(&entry["config"]);
        }
    }

    #[test]
    fn offer_parts_name_what_they_sell_and_book() {
        assert_eq!(
            validate("offer-bundle", 1, &json!({"productId":"bag"})),
            Ok(vec!["bag".to_string()]),
            "a product of an offer is owned-product checked"
        );
        assert_eq!(
            validate("offer-bundle", 1, &json!({"modelId":"fleet"})),
            Ok(vec![])
        );
        for (part, config) in [
            ("offer-bundle", json!({})),
            ("offer-bundle", json!({"modelId":""})),
            ("offer-bundle", json!({"modelId":"fleet","lineId":"truck"})),
            ("capacity-slot", json!({})),
            ("capacity-slot", json!({"modelId":"fleet"})),
            ("capacity-slot", json!({"lineId":"truck"})),
        ] {
            assert!(validate(part, 1, &config).is_err(), "{part} {config}");
        }
        for (part, config) in [
            ("capacity-slot", json!({"modelId":"fleet","lineId":"truck"})),
            ("capacity-slot", json!({"resourceKey":"truck-pool"})),
            ("entitlement-list", json!({})),
            ("usage-meter", json!({})),
            (
                "usage-meter",
                json!({"modelId":"energy","periodKey":"2026-11"}),
            ),
        ] {
            assert_eq!(validate(part, 1, &config), Ok(vec![]), "{part} {config}");
        }
    }

    #[test]
    fn cinematic_elements_are_checked_with_lists_text_media_links_and_cross_rules() {
        let hero = |extra: Value| {
            let mut v = json!({"headline":{"en-GB":"Spring"}});
            v.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            validate("cinema-hero", 1, &v)
        };
        assert!(hero(json!({"image":"/media/demo/fashion/bag.webp"})).is_ok());
        assert!(hero(json!({"image":"javascript:alert(1)"})).is_err());
        assert!(
            hero(json!({"video":"https://cdn.example/a.mp4"})).is_err(),
            "a video needs a poster"
        );
        assert!(
            hero(
                json!({"video":"https://cdn.example/a.mp4","poster":"/media/demo/fashion/bag.webp"})
            )
            .is_ok()
        );
        assert!(
            hero(
                json!({"video":"http://cdn.example/a.mp4","poster":"/media/demo/fashion/bag.webp"})
            )
            .is_err()
        );
        assert!(hero(json!({"headline":{"en-GB":"x".repeat(121)}})).is_err());
        assert!(hero(json!({"cta":{"kind":"url","target":"javascript:alert(1)"}})).is_err());
        assert_eq!(
            hero(json!({"cta":{"kind":"product","target":"bag"}})),
            Ok(vec!["bag".to_string()]),
            "product buttons are owned-product checked"
        );
        let looks = validate(
            "cinema-lookbook",
            1,
            &json!({"image":"/media/demo/fashion/bag.webp","hotspots":[{"productId":"coat","x":40,"y":50}]}),
        );
        assert_eq!(looks, Ok(vec!["coat".to_string()]));
        assert!(
            validate(
                "cinema-lookbook",
                1,
                &json!({"image":"/media/demo/a.webp","hotspots":[]})
            )
            .is_err()
        );
        assert!(
            validate(
                "cinema-countdown",
                1,
                &json!({"headline":{},"endsAt":"tomorrow-ish-and-long"})
            )
            .is_err()
        );
        assert!(
            validate(
                "cinema-countdown",
                1,
                &json!({"headline":{},"endsAt":"2026-12-01T00:00:00Z"})
            )
            .is_ok()
        );
        let stage = |item: Value| validate("cinema-stage", 1, &json!({"items":[item]}));
        assert!(
            stage(json!({"kind":"text","x":1,"y":1,"w":4,"h":1,"text":{"en-GB":"New"}})).is_ok()
        );
        assert!(stage(json!({"kind":"app","x":1,"y":1,"w":4,"h":2,"element":{"app":"cinema_highlights","surface":"highlight_cards"}})).is_ok());
        assert!(stage(json!({"kind":"app","x":1,"y":1,"w":4,"h":2})).is_err());
        assert!(stage(json!({"kind":"app","x":1,"y":1,"w":4,"h":2,"element":{"app":"site_builder","surface":"x"}})).is_err());
        assert!(
            stage(
                json!({"kind":"app","x":1,"y":1,"w":4,"h":2,"element":{"app":"../x","surface":"x"}})
            )
            .is_err()
        );
        assert!(stage(json!({"kind":"text","x":13,"y":1,"w":4,"h":1})).is_err());
    }

    #[test]
    fn configurations_are_checked_against_the_contract() {
        assert_eq!(
            validate(
                "product-card",
                1,
                &json!({"productId": "bag", "priceKind": "net"})
            ),
            Ok(vec!["bag".to_string()])
        );
        let rejected = [
            ("product-card", 1, json!({})),
            ("product-card", 1, json!({"productId": ""})),
            (
                "product-card",
                1,
                json!({"productId": "bag", "priceKind": "free"}),
            ),
            (
                "product-card",
                1,
                json!({"productId": "bag", "script": "x"}),
            ),
            ("product-card", 1, json!({"productId": 7})),
            ("product-card", 1, json!("bag")),
            ("product-card", 2, json!({"productId": "bag"})),
            ("cart-summary", 1, json!({})),
        ];
        for (id, version, config) in rejected {
            assert!(validate(id, version, &config).is_err(), "{id} {config}");
        }
        let (path, rule) =
            validate("product-card", 1, &json!({"productId": "bag", "<b>": 1})).unwrap_err();
        assert_eq!(path, "part.config");
        assert!(!rule.contains("<b>"), "errors never echo input");
        let long = "x".repeat(201);
        assert!(validate("product-summary", 1, &json!({"productId": long})).is_err());
    }
}
