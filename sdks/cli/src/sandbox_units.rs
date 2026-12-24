//! What a release unit is called in a terminal: its kind, its name, the agreements a change leaves on their terms and what has to be released with it.
use crate::output;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The kind a key names. Pages are app data of the site builder; a kind this version does not know keeps its own name.
pub fn kind(key: &str) -> &str {
    if key.starts_with("appdata:site_builder:pages:") {
        return "page";
    }
    match key.split(':').next().unwrap_or(key) {
        "model" => "business model",
        "offer" => "offer",
        "pool" => "capacity pool",
        "price-rule" => "price rule",
        "business" => "imported business",
        "settings" => "shop settings",
        "settings-channel" => "channel settings",
        "company" => "company",
        "company-channel" => "channel company",
        "experience" => "shop design",
        "order-workflow" => "order workflow",
        "appdata" => "app data",
        "channel" => "sales channel",
        "asset" => "product image",
        "sitemedia" => "page image",
        "document" => "knowledge source",
        "experiment" => "page test",
        "b2b-company" => "business customer",
        "b2b-unit" => "business unit",
        other => other,
    }
}

/// `fleet@2.0.0` as `fleet 2.0.0`; an order can add its own shape to the version after a plus sign.
fn sold(lock: &str) -> Option<String> {
    let (model, version) = lock.rsplit_once('@')?;
    let version = version.split('+').next().unwrap_or(version);
    Some(format!("{model} {version}"))
}

/// A text in the main language of the shop, otherwise in any language it has.
fn text(value: &Value, main: &str) -> Option<String> {
    let short = main.split('-').next().unwrap_or(main);
    let found = match value {
        Value::String(text) => text.as_str(),
        Value::Object(texts) => [main, short, "en-GB", "en"]
            .iter()
            .filter_map(|language| texts.get(*language)?.as_str())
            .chain(texts.values().filter_map(Value::as_str))
            .find(|text| !text.is_empty())?,
        _ => return None,
    };
    (!found.is_empty()).then(|| found.to_owned())
}

/// What the merchant calls the unit; the rest of its key when it has no name of its own.
pub fn name(key: &str, value: &Value, main: &str) -> String {
    let own = key.split_once(':').map_or("", |(_, rest)| rest);
    if key.starts_with("model:") {
        return sold(own).unwrap_or_else(|| own.to_owned());
    }
    if key.starts_with("offer:") {
        let lock = value["modelLockId"].as_str();
        return lock
            .or(own.strip_prefix("offer:"))
            .and_then(sold)
            .unwrap_or_else(|| own.to_owned());
    }
    if key.starts_with("pool:")
        && let (Some(total), Some(unit)) = (value["totalCapacity"].as_i64(), value["unit"].as_str())
    {
        return format!("{own} ({total} {unit})");
    }
    [
        "/name",
        "/title",
        "/manifest/name",
        "/data/name",
        "/filename",
    ]
    .iter()
    .find_map(|place| text(value.pointer(place)?, main))
    .unwrap_or_else(|| own.rsplit(':').next().unwrap_or(own).to_owned())
}

/// Kind and name in one line; the kind alone for a unit a shop has only one of.
pub fn full(key: &str, value: &Value, main: &str) -> String {
    format!("{} {}", kind(key), name(key, value, main))
        .trim_end()
        .to_owned()
}

/// A row of the table: the unit with its kind and name beside what the server said about it.
pub fn row(unit: &Value, main: &str) -> Value {
    let key = unit["key"].as_str().unwrap_or_default();
    let content = ["after", "value", "names", "before"]
        .iter()
        .map(|side| &unit[*side])
        .find(|value| !value.is_null());
    let mut row = unit.clone();
    row["kind"] = json!(kind(key));
    row["name"] = json!(name(key, content.unwrap_or(&Value::Null), main));
    row
}

/// A change of more single values than this is read with `--json`.
const LISTED: usize = 25;

/// Every single value that differs, with the names that lead to it.
fn differing(path: &str, old: Option<&Value>, new: Option<&Value>, found: &mut Vec<String>) {
    let below = |name: &str| {
        let dot = if path.is_empty() { "" } else { "." };
        format!("{path}{dot}{name}")
    };
    match (old, new) {
        (Some(Value::Object(old)), Some(Value::Object(new))) => {
            let names: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
            for name in names {
                differing(&below(name), old.get(name), new.get(name), found);
            }
        }
        (Some(Value::Array(old)), Some(Value::Array(new))) => {
            for at in 0..old.len().max(new.len()) {
                differing(&below(&at.to_string()), old.get(at), new.get(at), found);
            }
        }
        _ if output::cell(old) != output::cell(new) => found.push(format!(
            "  {path}: {} -> {}",
            output::cell(old),
            output::cell(new)
        )),
        _ => {}
    }
}

/// What a changed model, offer, pool, product, promotion or the settings set anew, compared with what the shop has or sells now.
fn values(change: &Value, main: &str) -> Vec<String> {
    let key = change["key"].as_str().unwrap_or_default();
    let new = change["before"].is_null();
    let old = if new {
        &change["replaces"]["value"]
    } else {
        &change["before"]
    };
    if old.is_null()
        || !matches!(
            key.split(':').next(),
            Some("model" | "offer" | "pool" | "product" | "promotion" | "settings")
        )
    {
        return Vec::new();
    }
    // The name states id and version; lock and digests follow from the rest.
    let part = |side: &Value| {
        if key.starts_with("offer:") {
            return json!({"parameters": side["parameters"], "active": side["active"]});
        }
        if key.starts_with("product:") {
            // Exact prices repeat their numbers, and nobody sets when a product was made.
            let mut product = side.clone();
            if let Some(fields) = product.as_object_mut() {
                fields.retain(|name, _| !name.ends_with("_decimal") && name != "created_at");
            }
            return product;
        }
        if !key.starts_with("model:") || side["definition"].is_null() {
            return side.clone();
        }
        let mut definition = side["definition"].clone();
        if let Some(fields) = definition.as_object_mut() {
            fields.retain(|name, _| name != "id" && name != "version");
        }
        definition
    };
    let mut found = Vec::new();
    let (old_part, new_part) = (part(old), part(&change["after"]));
    differing("", Some(&old_part), Some(&new_part), &mut found);
    if found.is_empty() || found.len() > LISTED {
        return Vec::new();
    }
    let against = match change["replaces"]["key"].as_str() {
        Some(replaced) if new => format!(" compared with {}", name(replaced, old, main)),
        _ => String::new(),
    };
    let heading = format!("{}{against}:", full(key, &change["after"], main));
    std::iter::once(heading).chain(found).collect()
}

/// The sentences a reviewer has to read before releasing these changes.
pub fn notes(changes: &[Value], main: &str) -> Vec<String> {
    let mut notes = Vec::new();
    for change in changes {
        notes.extend(values(change, main));
        for replaced in change["agreements"].as_array().into_iter().flatten() {
            let open = replaced["open"].as_i64().unwrap_or(0);
            let version = format!(
                "{} {}",
                output::cell(replaced.get("model")),
                output::cell(replaced.get("version"))
            );
            let note = match open {
                0 => format!("No agreement is open on {version}."),
                1 => format!("1 open agreement stays on {version} and keeps its terms."),
                _ => format!("{open} open agreements stay on {version} and keep their terms."),
            };
            if !notes.contains(&note) {
                notes.push(note);
            }
        }
        let needs: Vec<_> = change["needs"].as_array().into_iter().flatten().collect();
        if !needs.is_empty() {
            let key = change["key"].as_str().unwrap_or_default();
            notes.push(format!(
                "{} can only be released together with {}.",
                full(key, &change["after"], main),
                output::cell(change.get("needs"))
            ));
        }
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_are_named_by_kind_and_content() {
        let named = |key: &str, value: Value| {
            let row = row(&json!({"key": key, "after": value}), "it-IT");
            format!(
                "{}: {}",
                row["kind"].as_str().unwrap(),
                row["name"].as_str().unwrap()
            )
        };
        assert_eq!(
            named("model:fleet@2.0.0", json!({})),
            "business model: fleet 2.0.0"
        );
        assert_eq!(
            named(
                "offer:house",
                json!({"modelLockId": "house-plan@1.0.0+ab12"})
            ),
            "offer: house-plan 1.0.0"
        );
        assert_eq!(
            named("offer:offer:fleet@2.0.0", Value::Null),
            "offer: fleet 2.0.0"
        );
        assert_eq!(
            named("pool:room", json!({"totalCapacity": 3, "unit": "room"})),
            "capacity pool: room (3 room)"
        );
        assert_eq!(
            named(
                "appdata:site_builder:pages:home",
                json!({"title": {"it-IT": "Casa", "en-GB": "Home"}})
            ),
            "page: Casa"
        );
        assert_eq!(named("product:bag", json!({"name": "Bag"})), "product: Bag");
        assert_eq!(named("flow:tag", json!({"name": {}})), "flow: tag");
    }

    #[test]
    fn a_new_version_is_compared_with_the_one_on_sale() {
        let priced = |price: u32| json!({"definition": {"values": {"lines": [{"price": price}]}}, "lock": {"digest": price}});
        let change = json!({"key": "model:fleet@2.0.0", "before": null, "after": priced(5),
            "replaces": {"key": "model:fleet@1.0.0", "value": priced(2)}});
        assert_eq!(
            notes(&[change], ""),
            [
                "business model fleet 2.0.0 compared with fleet 1.0.0:",
                "  values.lines.0.price: 2 -> 5"
            ]
        );
        let pool = |total: u32| json!({"totalCapacity": total, "unit": "room"});
        let change = json!({"key": "pool:room", "before": pool(1), "after": pool(3)});
        assert_eq!(
            notes(&[change], ""),
            ["capacity pool room (3 room):", "  totalCapacity: 1 -> 3"]
        );
    }

    #[test]
    fn a_reviewer_reads_each_consequence_once() {
        let replaced = json!([{"model": "fleet", "version": "1.0.0", "open": 2}]);
        let changes = [
            json!({"key": "model:fleet@2.0.0", "agreements": replaced, "needs": []}),
            json!({"key": "settings", "agreements": replaced, "needs": ["model:fleet@2.0.0"]}),
        ];
        assert_eq!(
            notes(&changes, "en-GB"),
            [
                "2 open agreements stay on fleet 1.0.0 and keep their terms.",
                "shop settings can only be released together with model:fleet@2.0.0.",
            ]
        );
    }
}
