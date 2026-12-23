//! The inputs of a package in the shop it arrives in. What the shop answered for an earlier version stays its answer, and a
//! person states the rest. A flow and a rule go on naming an input, under a name this shop has free, so another value later
//! needs no change of them; everywhere else the value itself stands.
use super::origin::Base;
use super::review::refused;
use super::units::{self, Locales};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::document::view;
use veyndo_core::document_release::{Kind, fill, input};
use veyndo_core::{Error, Result, StatusCode};
use veyndo_marketing::domain::inputs::{Input, InputKind, parse};

type Texts = BTreeMap<String, String>;

pub(super) struct Inputs {
    /// What the shop answered already, by the name in the package.
    pub settled: Texts,
    values: Texts,
    /// The names flows and rules of this shop use, by the name in the package.
    names: Texts,
    /// The inputs this shop does not have yet, by their key.
    fresh: BTreeMap<String, Value>,
}

/// Whether a document of this kind goes on naming its inputs.
fn names_them(kind: Kind) -> bool {
    [Kind::Flow, Kind::Rule].contains(&kind)
}

/// The input a flow or a rule can name, if this kind of value is one a shop keeps by name.
fn kept(kind: &str, name: &str) -> Option<InputKind> {
    parse(&format!("input:{kind}:{name}")).map(|(kind, _)| kind)
}

fn stored(shop: &Map<String, Value>, name: &str) -> Option<Input> {
    view(shop.get(&format!("input:{name}"))?)
}

/// What stands at the same place of another version: an element of a list is known by its id, wherever it stands now.
fn counterpart<'a>(signed: &Value, there: &'a Value, pointer: &str) -> Option<&'a Value> {
    let (mut signed, mut there) = (signed, there);
    for part in pointer.split('/').skip(1) {
        let name = part.replace("~1", "/").replace("~0", "~");
        if let Value::Array(items) = signed {
            let at: usize = name.parse().ok()?;
            signed = items.get(at)?;
            let here = there.as_array()?;
            there = match signed.get("id") {
                Some(id) => here.iter().find(|item| item.get("id") == Some(id))?,
                None => here.get(at)?,
            };
        } else {
            signed = signed.get(&name)?;
            there = there.get(&name)?;
        }
    }
    Some(there)
}

/// The answers the shop gave to an earlier version, read where its signed units ask: the names in flows and rules and the
/// values.
fn answered(base: &Base, shop: &Map<String, Value>, locales: &Locales) -> (Texts, Texts) {
    let (mut names, mut values) = (Texts::new(), Texts::new());
    for (key, signed) in &base.units {
        let Some(kind) = units::kind(key).filter(|kind| *kind != Kind::Model) else {
            continue;
        };
        let Some(there) = shop.get(key) else {
            continue;
        };
        let there = units::document(kind, there, locales);
        units::texts(signed, "", &mut |pointer, text| {
            let Some((of, name)) = input(text) else {
                return;
            };
            let now = counterpart(signed, &there, pointer).and_then(Value::as_str);
            let Some(now) = now.filter(|now| !now.trim().is_empty()) else {
                return;
            };
            if names_them(kind) && kept(of, name).is_some() {
                let own = parse(now).filter(|(kind, _)| kept(of, name) == Some(*kind));
                if let Some((_, own)) = own
                    && let Some(value) = stored(shop, own).and_then(|input| input.value)
                {
                    names.entry(name.to_owned()).or_insert(own.to_owned());
                    values.entry(name.to_owned()).or_insert(value);
                }
            } else if input(now).is_none() {
                values.entry(name.to_owned()).or_insert(now.to_owned());
            }
        });
    }
    (names, values)
}

fn refuse(name: &str, detail: String) -> Error {
    refused(StatusCode::CONFLICT, "input", name, detail)
}

impl Inputs {
    /// `asked` are the inputs of the package that arrives, `stated` the values a person gave for them.
    pub(super) fn of(
        asked: &Texts,
        base: Option<&Base>,
        (shop, locales): (&Map<String, Value>, &Locales),
        stated: &Texts,
    ) -> Result<Self> {
        let (mut names, mut values) = base
            .map(|base| answered(base, shop, locales))
            .unwrap_or_default();
        let mut kinds = base
            .map(|base| base.head.inputs.clone())
            .unwrap_or_default();
        // A name that stands for something else now is asked anew.
        for (name, kind) in asked {
            if kinds.get(name).is_some_and(|before| before != kind) {
                names.remove(name);
                values.remove(name);
            }
        }
        kinds.extend(asked.clone());
        let settled: Texts = values
            .iter()
            .filter(|(name, _)| asked.contains_key(*name))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        for (name, value) in stated {
            if settled.get(name).is_some_and(|own| own != value) {
                return Err(refuse(
                    name,
                    format!("This shop has a value for {name} already; change it there"),
                ));
            }
            values.insert(name.clone(), value.clone());
        }
        let mut fresh = BTreeMap::new();
        for (name, kind) in &kinds {
            let Some(kind) = kept(kind, name) else {
                continue;
            };
            if names.contains_key(name) {
                continue;
            }
            let Some(value) = values.get(name) else {
                // Nobody stated it yet, so it stands as the package names it.
                names.insert(name.clone(), name.clone());
                continue;
            };
            let answer = Input {
                kind,
                value: Some(value.clone()),
            };
            let unit = json!(answer);
            Input::read(&unit).map_err(|error| refuse(name, error.1))?;
            let numbered = (2..).map(|number| format!("{name}_{number}"));
            let free = std::iter::once(name.clone()).chain(numbered).find(|name| {
                let key = format!("input:{name}");
                let there = shop.get(&key).or_else(|| fresh.get(&key));
                there.is_none_or(|there| view::<Option<Input>>(there).as_ref() == Some(&answer))
            });
            if let Some(free) = free {
                let key = format!("input:{free}");
                if !shop.contains_key(&key) {
                    fresh.insert(key, unit);
                }
                names.insert(name.clone(), free);
            }
        }
        Ok(Self {
            settled,
            values,
            names,
            fresh,
        })
    }

    /// Puts what this shop answered in the places of the inputs.
    pub(super) fn fill(&self, kind: Kind, value: &mut Value) {
        if !names_them(kind) {
            fill(value, &self.values);
            return;
        }
        units::replace(value, &|kind, name| {
            if kept(kind, name).is_some() {
                Some(format!("input:{kind}:{}", self.names.get(name)?))
            } else {
                self.values.get(name).cloned()
            }
        });
    }

    /// The inputs the shop needs for these units and does not have.
    pub(super) fn arriving<'a>(
        &'a self,
        units: impl Iterator<Item = &'a Value>,
    ) -> Vec<(String, Value)> {
        let mut named = BTreeSet::new();
        for unit in units {
            units::texts(unit, "", &mut |_, text| {
                if let Some((_, name)) = parse(text) {
                    named.insert(format!("input:{name}"));
                }
            });
        }
        let fresh = self.fresh.iter().filter(|(key, _)| named.contains(*key));
        fresh
            .map(|(key, unit)| (key.clone(), unit.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_found_where_the_step_stands_now() {
        let signed = json!({"nodes": [
            {"id": "a", "config": {"to": "input:mail:office"}}, {"id": "b", "config": {"to": "input:mail:other"}},
        ]});
        let there = json!({"nodes": [
            {"id": "new", "config": {"to": "input:mail:third"}}, {"id": "b", "config": {"to": "input:mail:two"}},
            {"id": "a", "config": {"to": "input:mail:one"}},
        ]});
        let at = |pointer| counterpart(&signed, &there, pointer).and_then(Value::as_str);
        assert_eq!(at("/nodes/0/config/to"), Some("input:mail:one"));
        assert_eq!(at("/nodes/1/config/to"), Some("input:mail:two"));
        assert_eq!(at("/nodes/2/config/to"), None);
    }

    #[test]
    fn an_input_gets_a_name_the_shop_has_free_and_arrives_only_where_it_is_named() {
        let shop: Map<String, Value> = [(
            "input:office".to_owned(),
            json!({"kind": "mail", "value": "a@example.test"}),
        )]
        .into_iter()
        .collect();
        let locales = Locales {
            main: "en".into(),
            ids: BTreeMap::new(),
        };
        let asked = Texts::from([
            ("office".into(), "mail".into()),
            ("spare".into(), "mail".into()),
        ]);
        let stated = Texts::from([
            ("office".into(), "b@example.test".into()),
            ("spare".into(), "c@example.test".into()),
        ]);
        let inputs = Inputs::of(&asked, None, (&shop, &locales), &stated).unwrap();
        let mut flow = json!({"to": "input:mail:office"});
        inputs.fill(Kind::Flow, &mut flow);
        assert_eq!(flow, json!({"to": "input:mail:office_2"}));
        let arriving = inputs.arriving(std::iter::once(&flow));
        assert_eq!(
            arriving,
            [(
                "input:office_2".to_owned(),
                json!({"kind": "mail", "value": "b@example.test"})
            )]
        );
        let mut page = json!({"to": "input:mail:office"});
        inputs.fill(Kind::Page, &mut page);
        assert_eq!(page, json!({"to": "b@example.test"}));
    }
}
