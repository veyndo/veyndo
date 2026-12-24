//! What of each unit leaves: the released document, what still holds it back, and the names of the values the other shop
//! states itself. A business that came in a package answers most of it with that package: what still says what the
//! publisher signed needs no second decision, and an input keeps its name.
use super::selection::Business;
use super::units::{self, texts};
use crate::modular_commerce::{release_units, sharing};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use veyndo_core::document_release::{
    ADDRESS, Choice, Decision, Kind, Own, Reason, Release, input, release, tells,
};
use veyndo_core::{Error, Result};

/// What the owner may release for the whole business at once: prices and texts people wrote for it.
pub(super) const TOGETHER: [Reason; 2] = [Reason::FreeText, Reason::Terms];

/// The decisions of the owner.
pub(super) struct Decided<'a> {
    pub units: &'a BTreeMap<String, Vec<Decision>>,
    pub together: &'a BTreeSet<Reason>,
}

/// The names the package this business came in gives the values at the places of a unit.
fn named(base: &Value) -> Vec<Decision> {
    let mut found = Vec::new();
    texts(base, "", &mut |pointer, text| {
        if let Some((kind, name)) = input(text) {
            found.push(Decision {
                pointer: pointer.to_owned(),
                reason: if kind == ADDRESS {
                    Reason::WebAddress
                } else {
                    Reason::ShopValue
                },
                choice: Choice::Input {
                    name: name.to_owned(),
                },
            });
        }
    });
    found
}

/// Accepts every open place the test lets through. A place that is released can show another reason, so it looks again.
fn accept(
    (kind, value, own): (Kind, &Value, &Own),
    decisions: &mut Vec<Decision>,
    test: impl Fn(&Value, &str, Reason) -> bool,
) -> Release {
    loop {
        let found = release(kind, value, decisions, own);
        let more: Vec<Decision> = found
            .open()
            .filter(|place| place.releasable && test(&found.document, &place.pointer, place.reason))
            .map(|place| Decision {
                pointer: place.pointer.clone(),
                reason: place.reason,
                choice: Choice::Release,
            })
            .collect();
        if more.is_empty() {
            return found;
        }
        decisions.extend(more);
    }
}

/// Whether a place still says what the publisher signed.
fn unchanged(document: &Value, base: &Value, pointer: &str) -> bool {
    let now = document.pointer(pointer);
    now.is_some() && now == base.pointer(pointer)
}

/// A place where the shop gave a value a name of its own since it came, and the publisher signed the value itself.
fn restored(value: &Value, base: &Value, inputs: &HashMap<String, String>) -> Value {
    let mut value = value.clone();
    let mut places = Vec::new();
    texts(&value, "", &mut |pointer, text| {
        let signed = base.pointer(pointer).and_then(Value::as_str);
        let stated = input(text).and_then(|(_, name)| inputs.get(name));
        if let (Some(signed), Some(stated)) = (signed, stated)
            && signed == stated
        {
            places.push((pointer.to_owned(), signed.to_owned()));
        }
    });
    for (pointer, text) in places {
        if let Some(place) = value.pointer_mut(&pointer) {
            *place = Value::String(text);
        }
    }
    value
}

/// One unit as it would leave.
fn unit(
    kind: Kind,
    value: &Value,
    base: Option<&Value>,
    decided: &[Decision],
    (own, together): (&Own, &BTreeSet<Reason>),
) -> Release {
    let mut decisions = decided.to_vec();
    let restored = base.map(|base| restored(value, base, &own.inputs));
    let value = restored.as_ref().unwrap_or(value);
    if let Some(base) = base {
        let known: BTreeSet<(String, Reason)> = decisions
            .iter()
            .map(|decision| (decision.pointer.clone(), decision.reason))
            .collect();
        let names = named(base).into_iter();
        decisions
            .extend(names.filter(|name| !known.contains(&(name.pointer.clone(), name.reason))));
    }
    accept(
        (kind, value, own),
        &mut decisions,
        |document, pointer, reason| {
            TOGETHER.contains(&reason) && together.contains(&reason)
                || base.is_some_and(|base| unchanged(document, base, pointer))
        },
    )
}

/// A name for the value of an input that says what it is and where it belongs, never what it is in this shop.
fn name(kind: &str, unit: &str, value: &str, own: &Own, taken: &BTreeSet<String>) -> String {
    let id = unit.rsplit([':', '/']).next().unwrap_or(unit);
    let id = id.split('@').next().unwrap_or(id);
    let mut readable = format!("{kind}_");
    readable.extend(
        id.chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }),
    );
    readable.truncate(24);
    let silent = |name: &str| {
        !tells(name, value)
            && !own.names.iter().any(|known| name.contains(known.as_str()))
            && !own.shop.iter().any(|shop| tells(name, shop))
    };
    let base = if silent(&readable) {
        readable
    } else {
        kind.to_owned()
    };
    let numbered = (2..).map(|number| format!("{base}_{number}"));
    std::iter::once(base.clone())
        .chain(numbered)
        .find(|name| !taken.contains(name))
        .unwrap_or(base)
}

/// What each input of the package stands for in this shop. A name covers one value in the whole package.
fn meanings(
    found: &BTreeMap<String, Release>,
    values: &HashMap<String, String>,
) -> Result<BTreeMap<String, String>> {
    let mut known: BTreeMap<String, String> = BTreeMap::new();
    for (key, release) in found {
        for (name, stated) in &release.meaning {
            let value = match input(stated) {
                Some((_, own)) => values.get(own).unwrap_or(stated),
                None => stated,
            };
            let kind = release.inputs.get(name).map_or("", String::as_str);
            let value = format!("{kind}:{value}");
            if known.entry(name.clone()).or_insert_with(|| value.clone()) != &value {
                return Err(Error::validation(
                    "/decisions",
                    format!(
                        "The input {name} of {key} stands for another value elsewhere; give it another name"
                    ),
                ));
            }
        }
    }
    Ok(known)
}

/// The ids of the units of a package by what they are called where another unit names them.
pub(super) fn carried<'a>(
    units: impl Iterator<Item = (&'a str, &'a Value)>,
) -> HashMap<String, HashSet<String>> {
    let mut carried: HashMap<String, HashSet<String>> = HashMap::new();
    let mut carry = |kind: &str, id: &str| {
        let ids = carried.entry(kind.to_owned()).or_default();
        ids.insert(id.to_owned());
    };
    for (key, value) in units {
        let (kind, id) = key.split_once(':').unwrap_or(("", key));
        match kind {
            "product" => {
                carry("product", id);
                if let Some(number) = value.get("product_number").and_then(Value::as_str) {
                    carry("productNumber", number);
                }
            }
            "pool" => carry("resource", id),
            "rule" => carry("rule", id),
            _ => carry("unit", id),
        }
    }
    carried
}

/// Every unit of the business as it would leave. `own` knows what the shop does of the words in it.
pub(super) fn all(
    business: &Business,
    base: Option<&BTreeMap<String, Value>>,
    decided: &Decided<'_>,
    own: &mut Own,
) -> Result<BTreeMap<String, Release>> {
    let units = business.units.iter();
    own.carried = carried(units.map(|(key, unit)| (key.as_str(), &unit.value)));
    let read = |own: &Own| -> BTreeMap<String, Release> {
        business
            .units
            .iter()
            .map(|(key, chosen)| {
                let decisions = decided.units.get(key).map_or(&[][..], Vec::as_slice);
                let base = base.and_then(|base| base.get(key));
                let left = unit(
                    chosen.kind,
                    &chosen.value,
                    base,
                    decisions,
                    (own, decided.together),
                );
                (key.clone(), left)
            })
            .collect()
    };
    let first = read(own);
    let mut taken: BTreeSet<String> = own.inputs.keys().cloned().collect();
    taken.extend(
        first
            .values()
            .flat_map(|release| release.inputs.keys().cloned()),
    );
    let mut assigned = HashMap::new();
    for (key, release) in &first {
        for (kind, value) in &release.unnamed {
            if assigned.contains_key(&(kind.clone(), value.clone())) {
                continue;
            }
            let name = name(kind, key, value, own, &taken);
            taken.insert(name.clone());
            assigned.insert((kind.clone(), value.clone()), name);
        }
    }
    if assigned.is_empty() {
        meanings(&first, &own.inputs)?;
        return Ok(first);
    }
    own.assigned = assigned;
    let found = read(own);
    meanings(&found, &own.inputs)?;
    Ok(found)
}

/// Writes the digests models and offers state about themselves over what leaves, and gives those of the models by their
/// unit. As long as a place is open, a document is not what will leave and may have none.
pub(super) fn state_digests(
    found: &mut BTreeMap<String, Release>,
) -> Result<BTreeMap<String, String>> {
    let mut models = BTreeMap::new();
    for (key, release) in found {
        let open = release.open().next().is_some();
        let stated = match units::kind(key) {
            Some(Kind::Model) => sharing::state_digest(&mut release.document).map(Some),
            Some(Kind::Offer) if !release.inputs.is_empty() => {
                release_units::state_digest(&mut release.document).map(|()| None)
            }
            _ => continue,
        };
        match stated {
            Ok(Some(digest)) => {
                models.insert(key.clone(), digest);
            }
            Ok(None) => {}
            Err(_) if open => {}
            Err(refused) => return Err(refused),
        }
    }
    Ok(models)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::business_packages::selection::Chosen;
    use serde_json::json;

    fn business(units: &[(&str, Kind, Value)]) -> Business {
        let units = units.iter().map(|(key, kind, value)| {
            let chosen = Chosen {
                kind: *kind,
                value: value.clone(),
                needed_by: BTreeSet::new(),
            };
            ((*key).to_owned(), chosen)
        });
        Business {
            units: units.collect(),
            ..Business::default()
        }
    }
    fn read(
        business: &Business,
        base: Option<&BTreeMap<String, Value>>,
        together: &[Reason],
    ) -> BTreeMap<String, Release> {
        let together = together.iter().copied().collect();
        let units = BTreeMap::new();
        let decided = Decided {
            units: &units,
            together: &together,
        };
        all(business, base, &decided, &mut Own::default()).unwrap()
    }
    fn rule(group: &str) -> Value {
        json!({"name": {"en": "Fleet"}, "active": true, "condition": {"type": "customerGroup", "operator": "=", "values": [group]}})
    }

    #[test]
    fn a_value_of_this_shop_leaves_as_an_input_with_one_name_in_the_whole_package() {
        let shop = business(&[
            ("rule:first", Kind::Rule, rule("vip-7")),
            ("rule:second", Kind::Rule, rule("vip-7")),
            ("rule:third", Kind::Rule, rule("gold-9")),
        ]);
        let left = read(&shop, None, &[]);
        let value = |key: &str| left[key].document.pointer("/condition/values/0").cloned();
        assert_eq!(
            value("rule:first"),
            Some(json!("input:customerGroup:customerGroup_first"))
        );
        assert_eq!(value("rule:second"), value("rule:first"));
        assert_eq!(
            value("rule:third"),
            Some(json!("input:customerGroup:customerGroup_third"))
        );
        assert!(left.values().all(|release| release.open().next().is_none()));
    }

    #[test]
    fn prices_and_texts_wait_for_the_owner_and_products_of_the_package_need_no_input() {
        let shop = business(&[
            (
                "product:bike-1",
                Kind::Product,
                json!({"id": "bike-1", "description": "Two wheels", "price_decimal": 9}),
            ),
            (
                "rule:bikes",
                Kind::Rule,
                json!({"condition": {"type": "lineItemId", "operator": "=", "values": ["bike-1"]}}),
            ),
        ]);
        let left = read(&shop, None, &[]);
        let open: Vec<_> = left["product:bike-1"]
            .open()
            .map(|place| place.reason)
            .collect();
        assert_eq!(open, TOGETHER);
        assert_eq!(
            left["rule:bikes"].document["condition"]["values"][0],
            "bike-1"
        );
        let left = read(&shop, None, &TOGETHER);
        assert!(left.values().all(|release| release.open().next().is_none()));
    }

    #[test]
    fn what_still_says_what_was_signed_leaves_again_without_a_decision() {
        let signed = BTreeMap::from([(
            "product:bike-1".to_owned(),
            json!({"id": "bike-1", "description": "Two wheels", "price_decimal": 9, "parent_id": "input:product:frame"}),
        )]);
        let mut now = json!({"id": "bike-1", "description": "Two wheels", "price_decimal": 9, "parent_id": "p-3"});
        let left = read(
            &business(&[("product:bike-1", Kind::Product, now.clone())]),
            Some(&signed),
            &[],
        );
        assert_eq!(left["product:bike-1"].document, signed["product:bike-1"]);
        assert!(left["product:bike-1"].open().next().is_none());
        now["price_decimal"] = json!(11);
        let left = read(
            &business(&[("product:bike-1", Kind::Product, now)]),
            Some(&signed),
            &[],
        );
        let open: Vec<_> = left["product:bike-1"]
            .open()
            .map(|place| place.pointer.clone())
            .collect();
        assert_eq!(open, ["/price_decimal"]);
    }
}
