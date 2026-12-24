//! How buyers choose where an offer leaves them a choice: how many of a hundred take each part. It is an assumption of the person who starts the year, with a range and a source like every other one.
use super::sheet::{Origin, Source, estimate};
use crate::domain::actors::rules::Draw;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Everybody.
const ALL: i64 = 100;

/// How many of a hundred buyers take one part of a choice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Share {
    /// The part, by its name in the model.
    pub part: String,
    /// The value the run takes.
    pub value: i64,
    /// The lowest value the person thinks possible.
    pub low: i64,
    /// The highest one.
    pub high: i64,
    /// Where the value comes from.
    pub source: Source,
}

/// The shares of an offer in the order of its choices. Those of one choice make a hundred.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Shares(Vec<Share>);

impl Shares {
    /// What a person starts with: every part of a choice as often as the others. Every line says that it is an example.
    pub fn example(choices: &[Vec<String>]) -> Self {
        let evenly = |group: &Vec<String>| {
            let count = i64::try_from(group.len()).unwrap_or(ALL).max(1);
            let first = ALL - ALL / count * (count - 1);
            let share = |(place, part): (usize, &String)| Share {
                part: part.clone(),
                value: if place == 0 { first } else { ALL / count },
                low: 0,
                high: ALL,
                source: Source {
                    kind: Origin::Example,
                    note: String::new(),
                },
            };
            group.iter().enumerate().map(share).collect::<Vec<_>>()
        };
        Self(choices.iter().flat_map(evenly).collect())
    }

    /// Puts the shares in the order of the choices. A part that is missing, stated twice or not a part of a choice is
    /// refused with its name, and so is a choice whose shares do not make a hundred.
    pub fn admitted(choices: &[Vec<String>], mut lines: Vec<Share>) -> Result<Self, String> {
        let mut named = BTreeSet::new();
        for line in &mut lines {
            let about = format!("The share of the part {}", line.part);
            if !choices.iter().flatten().any(|part| *part == line.part) {
                return Err(format!(
                    "The offer leaves no choice of a part {}",
                    line.part
                ));
            }
            if !named.insert(line.part.clone()) {
                return Err(format!("{about} is stated twice"));
            }
            estimate(
                &about,
                (line.low, line.value, line.high),
                (0, ALL),
                &mut line.source,
            )?;
        }
        let mut ordered = Vec::new();
        for group in choices {
            let of_group = ordered.len();
            for part in group {
                let place = lines.iter().position(|line| line.part == *part);
                let place = place.ok_or_else(|| {
                    format!("Say how many of a hundred buyers take the part {part}")
                })?;
                ordered.push(lines.swap_remove(place));
            }
            let together: i64 = ordered[of_group..].iter().map(|line| line.value).sum();
            if together != ALL {
                return Err(format!(
                    "A buyer takes exactly one of {}, so their shares have to make 100 and not {together}",
                    group.join(", ")
                ));
            }
        }
        Ok(Self(ordered))
    }

    fn value(&self, part: &str) -> i64 {
        let line = self.0.iter().find(|line| line.part == part);
        line.map_or(0, |line| line.value)
    }

    /// The part of every choice one buyer takes.
    pub(super) fn choose(&self, choices: &[Vec<String>], draw: &mut Draw) -> Vec<String> {
        let one = |group: &Vec<String>| {
            let drawn = i64::try_from(draw.below(ALL.unsigned_abs())).unwrap_or_default();
            let mut until = 0;
            let taken = group.iter().find(|part| {
                until += self.value(part);
                drawn < until
            });
            taken.cloned()
        };
        choices.iter().filter_map(one).collect()
    }

    /// Every part with its value: what a run depends on.
    pub fn values(&self) -> Vec<(&str, i64)> {
        let lines = self.0.iter();
        lines.map(|line| (line.part.as_str(), line.value)).collect()
    }

    /// Whether there is nothing to choose.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The parts whose share differs from that in another year, with both; a year without the part has none.
    pub fn changed(&self, other: &Self) -> Vec<(String, Option<i64>, Option<i64>)> {
        let of = |shares: &Self, part: &str| {
            let line = shares.0.iter().find(|line| line.part == part);
            line.map(|line| line.value)
        };
        let mut parts: Vec<&String> = self.0.iter().map(|line| &line.part).collect();
        let more = other.0.iter().map(|line| &line.part);
        parts.extend(more.filter(|part| of(self, part).is_none()));
        parts
            .into_iter()
            .map(|part| (part.clone(), of(self, part), of(other, part)))
            .filter(|(_, left, right)| left != right)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn choices() -> Vec<Vec<String>> {
        [vec!["digger", "truck"], vec!["kit", "start", "none"]]
            .map(|group| group.into_iter().map(str::to_owned).collect())
            .into()
    }

    fn stated(lines: &[(&str, i64)]) -> Vec<Share> {
        lines
            .iter()
            .map(|(part, value)| {
                serde_json::from_value(json!({"part":part,"value":value,"low":0,"high":100,"source":{"kind":"stated"}}))
                    .unwrap()
            })
            .collect()
    }

    #[test]
    fn an_example_shares_every_choice_evenly_and_says_what_it_is() {
        let example = Shares::example(&choices());
        assert_eq!(
            example.values(),
            [
                ("digger", 50),
                ("truck", 50),
                ("kit", 34),
                ("start", 33),
                ("none", 33)
            ]
        );
        assert!(
            example
                .0
                .iter()
                .all(|line| line.source.kind == Origin::Example)
        );
        assert_eq!(Shares::admitted(&choices(), example.0.clone()), Ok(example));
    }

    #[test]
    fn a_choice_without_all_of_its_shares_is_refused_by_name() {
        let whole = [
            ("start", 10),
            ("none", 20),
            ("kit", 70),
            ("truck", 0),
            ("digger", 100),
        ];
        let shares = Shares::admitted(&choices(), stated(&whole)).unwrap();
        assert_eq!(
            shares.values()[0],
            ("digger", 100),
            "in the order of the offer"
        );
        let refused =
            |lines: &[(&str, i64)]| Shares::admitted(&choices(), stated(lines)).unwrap_err();
        assert!(refused(&whole[..4]).contains("take the part digger"));
        assert!(refused(&[("lift", 5)]).contains("no choice of a part lift"));
        assert!(refused(&[("kit", 5), ("kit", 6)]).contains("part kit is stated twice"));
        assert!(refused(&[("kit", 101)]).contains("from 0 to 100"));
        let mut short = whole;
        short[0].1 = 9;
        assert!(refused(&short).contains("kit, start, none") && refused(&short).contains("not 99"));
        assert!(Shares::admitted(&[], stated(&[])).unwrap().is_empty());
    }

    #[test]
    fn as_many_buyers_take_a_part_as_its_share_says() {
        let lines = [
            ("digger", 100),
            ("truck", 0),
            ("kit", 70),
            ("start", 10),
            ("none", 20),
        ];
        let shares = Shares::admitted(&choices(), stated(&lines)).unwrap();
        let taken: Vec<Vec<String>> = (0..2_000)
            .map(|buyer| shares.choose(&choices(), &mut Draw::at(5, buyer)))
            .collect();
        assert!(taken.iter().all(|one| one.len() == 2 && one[0] == "digger"));
        let count = |part: &str| taken.iter().filter(|one| one[1] == part).count();
        assert!((1_330..1_470).contains(&count("kit")), "{}", count("kit"));
        assert!((150..250).contains(&count("start")), "{}", count("start"));
    }

    #[test]
    fn two_years_differ_in_the_shares_that_changed_and_in_parts_only_one_has() {
        let one =
            Shares::admitted(&choices()[..1], stated(&[("digger", 40), ("truck", 60)])).unwrap();
        let other = Shares::admitted(
            &[vec!["digger".into(), "van".into()]],
            stated(&[("digger", 40), ("van", 60)]),
        )
        .unwrap();
        assert_eq!(
            one.changed(&other),
            [
                ("truck".into(), Some(60), None),
                ("van".into(), None, Some(60))
            ]
        );
        assert!(one.changed(&one).is_empty());
    }
}
