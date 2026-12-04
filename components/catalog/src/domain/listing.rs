//! Storefront listing projection rules without I/O: facet keys, price ranges, sort keys and cursors,
//! the text search configuration of a language, the configuration digest and the facet response shape.
use crate::domain::option_values::label;
use serde::Serialize;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use veyndo_core::{Result, bad};
use veyndo_pricing::catalog::Product;
use veyndo_pricing::decimal::Decimal;

/// Separates the parts of a facet key (`p` or `o`, the group, the value); never typed in a filter.
pub const SEP: char = '\u{1f}';
/// Facet keys one product contributes at most; further keys are left out of its facets.
const KEYS: usize = 96;
/// The longest group name or value that becomes a facet; longer free text is not a facet.
const PART: usize = 100;
/// Values per facet group and groups in one facet response.
pub const FACET_VALUES: usize = 30;
pub const FACET_GROUPS: usize = 20;
/// The deepest relevance page; relevance pages by offset.
pub const RELEVANCE_DEPTH: usize = 10_000;

/// A facet key: kind (`p` property, `o` option), group and value.
pub fn facet_key(kind: char, group: &str, value: &str) -> String {
    format!("{kind}{SEP}{group}{SEP}{value}")
}

/// The group part (`kind SEP group`) of a facet key.
pub fn facet_group(key: &str) -> &str {
    match key.match_indices(SEP).nth(1) {
        Some((at, _)) => &key[..at],
        None => key,
    }
}

fn scalars(value: &Value) -> Vec<String> {
    match value {
        Value::String(s) => vec![s.trim().to_owned()],
        Value::Number(n) => vec![n.to_string()],
        Value::Bool(b) => vec![b.to_string()],
        Value::Array(items) => items
            .iter()
            .filter(|v| !v.is_array() && !v.is_object())
            .flat_map(scalars)
            .collect(),
        _ => vec![],
    }
}

fn usable(part: &str) -> bool {
    !part.is_empty() && part.len() <= PART && !part.contains(SEP) && !part.contains('\0')
}

/// The facet keys of a family: the scalar properties of the root and its active variants (`p`)
/// and the option values of its variants (`o`), sorted, without duplicates, bounded.
pub fn facet_keys(family: &[&Product]) -> Vec<String> {
    let mut keys = std::collections::BTreeSet::new();
    for p in family {
        for (kind, object) in [('p', &p.properties), ('o', &p.options)] {
            let Some(object) = object.as_object() else {
                continue;
            };
            for (group, value) in object {
                for v in scalars(value) {
                    if usable(group) && usable(&v) {
                        keys.insert(facet_key(kind, group, &v));
                    }
                }
            }
        }
    }
    keys.into_iter().take(KEYS).collect()
}

/// Adds the facet keys of public custom fields (`p`, `custom:<field>`, value) to a family's keys,
/// within the same bound; values the facet grammar cannot carry are left out.
pub fn with_custom_facets(mut keys: Vec<String>, custom: &[(String, String)]) -> Vec<String> {
    let mut all: std::collections::BTreeSet<String> = keys.drain(..).collect();
    for (group, value) in custom {
        if usable(group) && usable(value) {
            all.insert(facet_key('p', group, value));
        }
    }
    all.into_iter().take(KEYS).collect()
}

/// The localized names of the option-value facet keys along the locale chain; only names that
/// differ from the value key are kept.
pub fn facet_labels(root: &Product, keys: &[String], locales: &[String]) -> Map<String, Value> {
    let names = root.extra.get("optionValues").and_then(Value::as_object);
    let mut labels = Map::new();
    for key in keys.iter().filter(|k| k.starts_with('o')) {
        let mut parts = key.splitn(3, SEP).skip(1);
        let (Some(group), Some(value)) = (parts.next(), parts.next()) else {
            continue;
        };
        let texts = names
            .and_then(|n| n.get(group))
            .and_then(Value::as_object)
            .and_then(|g| g.get(value))
            .and_then(Value::as_object);
        let name = label(texts, value, locales);
        if name != value {
            labels.insert(key.clone(), Value::String(name.to_owned()));
        }
    }
    labels
}

/// The lowest and highest of the given prices.
pub fn range(prices: impl IntoIterator<Item = Decimal>) -> Option<(Decimal, Decimal)> {
    prices.into_iter().fold(None, |acc, p| match acc {
        None => Some((p, p)),
        Some((lo, hi)) => Some((lo.min(p), hi.max(p))),
    })
}

/// Whether a member of the family can be bought now.
pub fn available(family: &[&Product]) -> bool {
    family.iter().any(|p| p.stock > 0)
}

/// The PostgreSQL text search configuration of a locale; `simple` when PostgreSQL has no stemmer.
pub fn text_config(locale: &str) -> &'static str {
    match locale.split(['-', '_']).next().unwrap_or("") {
        "de" => "german",
        "en" => "english",
        "fr" => "french",
        "es" => "spanish",
        "it" => "italian",
        "nl" => "dutch",
        "pt" => "portuguese",
        "sv" => "swedish",
        "da" => "danish",
        "nb" | "nn" | "no" => "norwegian",
        "fi" => "finnish",
        "ru" => "russian",
        "hu" => "hungarian",
        "ro" => "romanian",
        "tr" => "turkish",
        _ => "simple",
    }
}

/// The content keys option value names may be stored under for these locales: each locale and its base language.
pub fn name_keys(locales: &[String]) -> Vec<String> {
    let mut keys = Vec::new();
    for locale in locales {
        for key in [locale.as_str(), locale.split('-').next().unwrap_or(locale)] {
            if !keys.iter().any(|k| k == key) {
                keys.push(key.to_owned());
            }
        }
    }
    keys
}

/// The identity of what the projection was computed for: the language chains and the currency
/// configuration (codes, rates, strategies). A change starts a rebuild.
pub fn digest(chain_keys: &[String], currencies: &Value) -> String {
    let mut h = Sha256::new();
    h.update(serde_json::to_vec(&(chain_keys, currencies)).unwrap_or_default());
    h.finalize()[..12]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The sort orders of a listing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// Product ID: the default and the order of the live reads.
    Id,
    Relevance,
    PriceAsc,
    PriceDesc,
    Newest,
    Bestseller,
    Name,
}

impl Sort {
    pub fn parse(text: Option<&str>) -> Result<Self> {
        Ok(match text.unwrap_or("") {
            "" | "id" => Sort::Id,
            "relevance" => Sort::Relevance,
            "price-asc" => Sort::PriceAsc,
            "price-desc" => Sort::PriceDesc,
            "newest" => Sort::Newest,
            "bestseller" => Sort::Bestseller,
            "name-asc" => Sort::Name,
            _ => return Err(bad("Unknown sort")),
        })
    }
    pub fn code(self) -> &'static str {
        match self {
            Sort::Id => "id",
            Sort::Relevance => "relevance",
            Sort::PriceAsc => "price-asc",
            Sort::PriceDesc => "price-desc",
            Sort::Newest => "newest",
            Sort::Bestseller => "bestseller",
            Sort::Name => "name-asc",
        }
    }
}

/// Where the next page starts: after a product ID (ID order), after a sort key and ID (keyset),
/// or at an offset (relevance).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cursor {
    Start,
    Id(String),
    Key(String, String),
    Offset(usize),
}

/// The cursor text of a page; ID order keeps the plain product ID of the live reads.
pub fn encode(sort: Sort, cursor: &Cursor) -> Option<String> {
    match cursor {
        Cursor::Start => None,
        Cursor::Id(id) => Some(id.clone()),
        Cursor::Key(key, id) => Some(format!("{}{SEP}{key}{SEP}{id}", sort.code())),
        Cursor::Offset(n) => Some(format!("{}{SEP}{n}", sort.code())),
    }
}

/// Reads a cursor text for `sort`; a cursor of another sort is refused.
pub fn decode(sort: Sort, text: Option<&str>) -> Result<Cursor> {
    let Some(text) = text.filter(|t| !t.is_empty()) else {
        return Ok(Cursor::Start);
    };
    if sort == Sort::Id {
        return Ok(Cursor::Id(text.to_owned()));
    }
    let mut parts = text.splitn(3, SEP);
    if parts.next() != Some(sort.code()) {
        return Err(bad("The cursor belongs to another sort"));
    }
    let invalid = || bad("Invalid cursor");
    if sort == Sort::Relevance {
        let n: usize = parts
            .next()
            .and_then(|n| n.parse().ok())
            .ok_or_else(invalid)?;
        return if n > RELEVANCE_DEPTH {
            Err(bad("Relevance pages end after 10,000 products"))
        } else {
            Ok(Cursor::Offset(n))
        };
    }
    match (parts.next(), parts.next()) {
        (Some(key), Some(id)) if !id.is_empty() => Ok(Cursor::Key(key.to_owned(), id.to_owned())),
        _ => Err(invalid()),
    }
}

/// One facet value with its count and, for option values, its name in the request language.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FacetValue {
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub count: i64,
}

/// One facet group: a property or a variant option.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FacetGroup {
    pub name: String,
    pub values: Vec<FacetValue>,
}

/// The price range of the matching products in the selected currency and a count per bucket.
#[derive(Serialize, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PriceFacet {
    pub currency: String,
    pub min: Option<String>,
    pub max: Option<String>,
    pub buckets: Vec<PriceBucket>,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PriceBucket {
    pub from: String,
    pub to: String,
    pub count: i64,
}

/// The facets of a listing response.
#[derive(Serialize, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Facets {
    /// Whether every matching product was counted; false when more matched than one facet count
    /// reads (the counts then describe the first products found and `total` is `null`).
    pub complete: bool,
    pub properties: Vec<FacetGroup>,
    pub options: Vec<FacetGroup>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<PriceFacet>,
    pub available: i64,
}

/// Groups counted facet keys (`key`, label, count) into property and option groups: the most
/// frequent values first, at most [`FACET_VALUES`] per group and [`FACET_GROUPS`] groups.
pub fn group_facets(
    rows: Vec<(String, Option<String>, i64)>,
) -> (Vec<FacetGroup>, Vec<FacetGroup>) {
    let mut groups: BTreeMap<(char, String), Vec<FacetValue>> = BTreeMap::new();
    for (key, label, count) in rows {
        let mut parts = key.splitn(3, SEP);
        let (Some(kind), Some(group), Some(value)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Some(kind) = kind.chars().next() else {
            continue;
        };
        groups
            .entry((kind, group.to_owned()))
            .or_default()
            .push(FacetValue {
                value: value.to_owned(),
                label,
                count,
            });
    }
    let (mut properties, mut options) = (vec![], vec![]);
    for ((kind, name), mut values) in groups {
        values.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.value.cmp(&b.value)));
        values.truncate(FACET_VALUES);
        let group = FacetGroup { name, values };
        match kind {
            'p' if properties.len() < FACET_GROUPS => properties.push(group),
            'o' if options.len() < FACET_GROUPS => options.push(group),
            _ => {}
        }
    }
    (properties, options)
}

/// The selected facet keys of a filter: group name → accepted values, per kind; at most 20 groups
/// with 50 values each.
pub fn filter_keys(
    properties: &BTreeMap<String, Vec<String>>,
    options: &BTreeMap<String, Vec<String>>,
) -> Result<(Vec<String>, Vec<String>)> {
    let mut keys = vec![];
    let mut groups = vec![];
    for (kind, selected) in [('p', properties), ('o', options)] {
        for (group, values) in selected {
            if !usable(group) || values.is_empty() || values.len() > 50 {
                return Err(bad("Invalid facet filter"));
            }
            groups.push(format!("{kind}{SEP}{group}"));
            for v in values {
                if !usable(v.trim()) {
                    return Err(bad("Invalid facet filter"));
                }
                keys.push(facet_key(kind, group, v.trim()));
            }
        }
    }
    if groups.len() > FACET_GROUPS {
        return Err(bad("Too many facet filters"));
    }
    Ok((keys, groups))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn product(id: &str, properties: Value, options: Value, stock: i32) -> Product {
        serde_json::from_value(json!({"id":id,"name":id,"category":"c","description":"","price":10.0,
            "tax_rate":19.0,"stock":stock,"revision":1,"list_price":null,"regulation_price":null,
            "advanced_prices":[],"min_purchase":1,"purchase_steps":1,"max_purchase":null,
            "parent_id":null,"options":options,"media":[],"properties":properties,"delivery_days":2,"extra":{}}))
        .unwrap()
    }

    #[test]
    fn facet_keys_cover_properties_and_variant_options() {
        let root = product(
            "r",
            json!({"brand":"Acme","material":["oak","steel"],"note":{"x":1}}),
            json!({}),
            0,
        );
        let v = product(
            "v",
            json!({"brand":"Acme"}),
            json!({"color":"red","size":42}),
            3,
        );
        let keys = facet_keys(&[&root, &v]);
        assert_eq!(
            keys,
            vec![
                facet_key('o', "color", "red"),
                facet_key('o', "size", "42"),
                facet_key('p', "brand", "Acme"),
                facet_key('p', "material", "oak"),
                facet_key('p', "material", "steel"),
            ]
        );
        assert_eq!(facet_group(&keys[0]), format!("o{SEP}color"));
        assert!(available(&[&root, &v]));
        assert!(!available(&[&root]));
    }

    #[test]
    fn option_labels_follow_the_locale_chain() {
        let mut root = product("r", json!({}), json!({}), 1);
        root.extra = json!({"optionValues":{"color":{"red":{"de":"Rot","en":"Red"}}}});
        let keys = vec![
            facet_key('o', "color", "red"),
            facet_key('o', "color", "blue"),
        ];
        let labels = facet_labels(&root, &keys, &["de-CH".into(), "en-GB".into()]);
        assert_eq!(labels.get(&keys[0]), Some(&json!("Rot")));
        assert!(labels.get(&keys[1]).is_none());
    }

    #[test]
    fn cursors_round_trip_and_refuse_foreign_sorts() {
        assert_eq!(
            decode(Sort::Id, Some("p-9")).unwrap(),
            Cursor::Id("p-9".into())
        );
        let c = Cursor::Key("2026-11-30".into(), "p-1".into());
        let text = encode(Sort::Newest, &c).unwrap();
        assert_eq!(decode(Sort::Newest, Some(&text)).unwrap(), c);
        assert!(decode(Sort::PriceAsc, Some(&text)).is_err());
        let r = encode(Sort::Relevance, &Cursor::Offset(50)).unwrap();
        assert_eq!(
            decode(Sort::Relevance, Some(&r)).unwrap(),
            Cursor::Offset(50)
        );
        let deep = encode(Sort::Relevance, &Cursor::Offset(RELEVANCE_DEPTH + 1)).unwrap();
        assert!(decode(Sort::Relevance, Some(&deep)).is_err());
        assert_eq!(decode(Sort::Name, None).unwrap(), Cursor::Start);
        assert!(Sort::parse(Some("cheapest")).is_err());
    }

    #[test]
    fn facets_group_sort_and_bound() {
        let k = |g: &str, v: &str| facet_key('p', g, v);
        let rows = vec![
            (k("brand", "B"), None, 3),
            (k("brand", "A"), None, 3),
            (k("brand", "C"), None, 9),
            (facet_key('o', "color", "red"), Some("Rot".into()), 2),
        ];
        let (p, o) = group_facets(rows);
        assert_eq!(p[0].name, "brand");
        assert_eq!(
            p[0].values
                .iter()
                .map(|v| v.value.as_str())
                .collect::<Vec<_>>(),
            vec!["C", "A", "B"]
        );
        assert_eq!(o[0].values[0].label.as_deref(), Some("Rot"));
    }

    #[test]
    fn filters_and_buckets_are_bounded() {
        let mut props = BTreeMap::new();
        props.insert("brand".to_string(), vec!["Acme".to_string()]);
        let (keys, groups) = filter_keys(&props, &BTreeMap::new()).unwrap();
        assert_eq!(keys, vec![facet_key('p', "brand", "Acme")]);
        assert_eq!(groups, vec![format!("p{SEP}brand")]);
        props.insert("bad".into(), vec![]);
        assert!(filter_keys(&props, &BTreeMap::new()).is_err());
        let lo = Decimal::parse("1.00").unwrap();
        let hi = Decimal::parse("100.00").unwrap();
        assert_eq!(range([hi, lo]), Some((lo, hi)));
        assert_eq!(range(Vec::<Decimal>::new()), None);
        assert_eq!(text_config("de-CH"), "german");
        assert_eq!(text_config("ja-JP"), "simple");
        assert_eq!(
            digest(&["a".into()], &json!({})),
            digest(&["a".into()], &json!({}))
        );
        assert_ne!(
            digest(&["a".into()], &json!({})),
            digest(&["b".into()], &json!({}))
        );
    }
}
