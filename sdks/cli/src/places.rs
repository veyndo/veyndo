//! Places two sides changed: a person answers them with `--mine` and `--other`, and every place without an answer is printed with both values.
use crate::failure::{Exit, Failure, Outcome};
use crate::output;
use clap::Args;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The answers of the command line.
#[derive(Args, Debug, Default, Clone)]
pub struct Places {
    /// Keep what stands at a place both sides changed (repeatable; UNIT alone: at every such place of it)
    #[arg(long = "mine", value_name = "UNIT#POINTER")]
    mine: Vec<String>,
    /// Take the other side at a place both sides changed (repeatable; UNIT alone: at every such place of it)
    #[arg(long = "other", value_name = "UNIT#POINTER")]
    other: Vec<String>,
}

/// `product:a#/price` as the unit and the place; the pointer of the whole unit is empty, and none names every place.
fn parts(stated: &str) -> (&str, Option<&str>) {
    if let Some(at) = stated.find("#/") {
        return (&stated[..at], Some(&stated[at + 1..]));
    }
    match stated.strip_suffix('#') {
        Some(unit) => (unit, Some("")),
        None => (stated, None),
    }
}

/// The places of a unit both sides changed.
fn conflicts(merge: &Value) -> impl Iterator<Item = &Value> {
    merge["conflicts"].as_array().into_iter().flatten()
}

impl Places {
    pub fn is_empty(&self) -> bool {
        self.mine.is_empty() && self.other.is_empty()
    }

    /// The decisions by unit as the server reads them. Every answer has to name a place that is there.
    pub fn decisions<'a>(
        &self,
        merges: impl IntoIterator<Item = (&'a str, &'a Value)>,
    ) -> Outcome<BTreeMap<String, Value>> {
        let merges: BTreeMap<&str, &Value> = merges.into_iter().collect();
        let mut chosen: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
        for (side, stated) in [("mine", &self.mine), ("ai", &self.other)] {
            for one in stated {
                let (unit, place) = parts(one);
                let merge = merges.get(unit).copied().unwrap_or(&Value::Null);
                let pointers: Vec<&str> = conflicts(merge)
                    .filter_map(|conflict| conflict["pointer"].as_str())
                    .filter(|pointer| place.is_none_or(|place| place == *pointer))
                    .collect();
                if pointers.is_empty() {
                    return Err(Failure::new(
                        Exit::NotFound,
                        format!("{one} is no place both sides changed"),
                    ));
                }
                let answers = chosen.entry(unit.to_owned()).or_default();
                for pointer in pointers {
                    answers.insert(pointer.to_owned(), json!(side));
                }
            }
        }
        let revision = |unit: &str| merges.get(unit).map_or(json!(0), |m| m["revision"].clone());
        Ok(chosen
            .into_iter()
            .map(|(unit, answers)| {
                let decided = json!({"revision": revision(&unit), "decisions": answers});
                (unit, decided)
            })
            .collect())
    }
}

/// Every place of a unit without an answer, with what each side has there.
pub fn waiting(
    unit: &str,
    merge: &Value,
    decided: Option<&Value>,
    (mine, other): (&str, &str),
) -> Vec<String> {
    let answered =
        |pointer: &str| decided.is_some_and(|decided| decided["decisions"].get(pointer).is_some());
    conflicts(merge)
        .filter_map(|conflict| Some((conflict["pointer"].as_str()?, conflict)))
        .filter(|(pointer, _)| !answered(pointer))
        .flat_map(|(pointer, conflict)| {
            [
                format!("{unit}#{pointer}"),
                format!("  --mine   {mine}: {}", output::cell(conflict.get("human"))),
                format!("  --other  {other}: {}", output::cell(conflict.get("ai"))),
            ]
        })
        .collect()
}

/// Ends a command that shows places nobody answered.
pub fn unanswered(lines: &[String]) -> Failure {
    let count = lines.iter().filter(|line| !line.starts_with(' ')).count();
    Failure::new(
        Exit::Conflict,
        format!(
            "{count} place(s) changed on both sides wait for --mine or --other; nothing was changed"
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stated(mine: &[&str], other: &[&str]) -> Places {
        let all = |of: &[&str]| of.iter().map(|one| (*one).to_owned()).collect();
        Places {
            mine: all(mine),
            other: all(other),
        }
    }

    #[test]
    fn an_answer_names_a_place_or_every_place_of_a_unit() {
        let product = json!({"revision": 0, "conflicts": [
            {"pointer": "/price", "human": 5, "ai": 4},
            {"pointer": "/name", "human": "Bag", "ai": "Sack"},
        ]});
        let gone = json!({"revision": 0, "conflicts": [{"pointer": "", "human": null, "ai": {}}]});
        let merges = || [("product:a", &product), ("rule:b", &gone)];
        let decided = stated(&["product:a"], &["product:a#/price", "rule:b#"])
            .decisions(merges())
            .unwrap();
        assert_eq!(
            decided["product:a"],
            json!({"revision": 0, "decisions": {"/name": "mine", "/price": "ai"}})
        );
        assert_eq!(decided["rule:b"]["decisions"], json!({"": "ai"}));
        for unknown in ["product:a#/stock", "product:c", "rule:b#/name"] {
            let refused = stated(&[unknown], &[]).decisions(merges()).unwrap_err();
            assert_eq!(refused.exit, Exit::NotFound, "{unknown}");
        }
    }

    #[test]
    fn what_waits_is_printed_with_both_sides() {
        let product = json!({"conflicts": [
            {"pointer": "/price", "human": 5, "ai": 4},
            {"pointer": "/name", "human": "Bag", "ai": "Sack"},
        ]});
        let decided = json!({"decisions": {"/name": "mine"}});
        let lines = waiting("product:a", &product, Some(&decided), ("live", "sandbox"));
        assert_eq!(
            lines,
            [
                "product:a#/price",
                "  --mine   live: 5",
                "  --other  sandbox: 4"
            ]
        );
        assert_eq!(unanswered(&lines).exit, Exit::Conflict);
        assert!(unanswered(&lines).message.starts_with("1 place"));
    }
}
