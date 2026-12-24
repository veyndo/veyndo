//! The assumption sheet of a simulated year: what a person believes about customers, with a range and a source. Nothing on it was calculated by the shop.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What the sheet assumes. The number of machines and every price are no assumptions: they belong to the variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Topic {
    /// How many people buy in the year.
    Customers,
    /// How often each of them books.
    BookingsPerCustomer,
    /// How far ahead a booking is made, on average.
    LeadDays,
    /// How long a booking lasts, on average.
    BookedDays,
    /// How many units a customer uses on a day, on average.
    UsagePerDay,
    /// How many of a hundred leave after they reserved.
    Leavers,
    /// How many of a hundred orders are paid late.
    LatePayers,
    /// How late these are paid, on average.
    PaymentDelay,
    /// How many of a hundred bookings come back late.
    LateReturns,
    /// How late these come back, on average.
    ReturnDelay,
    /// How many of a hundred things come back damaged. Only an offer with a part that comes with damage asks for it.
    DamagedReturns,
}

/// What a value counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Measure {
    /// People.
    People,
    /// Bookings.
    Bookings,
    /// Days.
    Days,
    /// Units of the meter on one day.
    UnitsPerDay,
    /// How many of a hundred.
    Percent,
}

impl Topic {
    /// Every assumption, in the order the sheet shows them.
    pub const ALL: [Self; 11] = [
        Self::Customers,
        Self::BookingsPerCustomer,
        Self::LeadDays,
        Self::BookedDays,
        Self::UsagePerDay,
        Self::Leavers,
        Self::LatePayers,
        Self::PaymentDelay,
        Self::LateReturns,
        Self::ReturnDelay,
        Self::DamagedReturns,
    ];

    /// Whether every sheet has the line. Without the others a sheet says that nothing of the kind happens.
    pub fn always(self) -> bool {
        self != Self::DamagedReturns
    }

    /// The stable name in requests and reports.
    pub fn name(self) -> &'static str {
        match self {
            Self::Customers => "customers",
            Self::BookingsPerCustomer => "bookingsPerCustomer",
            Self::LeadDays => "leadDays",
            Self::BookedDays => "bookedDays",
            Self::UsagePerDay => "usagePerDay",
            Self::Leavers => "leavers",
            Self::LatePayers => "latePayers",
            Self::PaymentDelay => "paymentDelay",
            Self::LateReturns => "lateReturns",
            Self::ReturnDelay => "returnDelay",
            Self::DamagedReturns => "damagedReturns",
        }
    }

    /// What the value counts. It never changes, so two sheets can be compared line by line.
    pub fn unit(self) -> Measure {
        match self {
            Self::Customers => Measure::People,
            Self::BookingsPerCustomer => Measure::Bookings,
            Self::LeadDays | Self::BookedDays | Self::PaymentDelay | Self::ReturnDelay => {
                Measure::Days
            }
            Self::UsagePerDay => Measure::UnitsPerDay,
            Self::Leavers | Self::LatePayers | Self::LateReturns | Self::DamagedReturns => {
                Measure::Percent
            }
        }
    }

    /// The smallest and the largest value a run takes.
    pub fn bounds(self) -> (i64, i64) {
        match self {
            Self::Customers => (1, 1_000),
            Self::BookingsPerCustomer => (1, 12),
            Self::LeadDays => (1, 90),
            Self::BookedDays => (1, 120),
            Self::UsagePerDay => (0, 1_000),
            Self::Leavers | Self::LatePayers | Self::LateReturns | Self::DamagedReturns => (0, 100),
            Self::PaymentDelay => (1, 60),
            Self::ReturnDelay => (1, 30),
        }
    }

    /// The example a sheet starts with: value, low and high. It describes no real business.
    fn numbers(self) -> (i64, i64, i64) {
        match self {
            Self::Customers => (100, 60, 150),
            Self::BookingsPerCustomer => (3, 2, 4),
            Self::LeadDays => (10, 5, 20),
            Self::BookedDays => (28, 14, 42),
            Self::UsagePerDay => (6, 4, 8),
            Self::Leavers => (5, 2, 10),
            Self::LatePayers => (10, 5, 20),
            Self::PaymentDelay => (14, 7, 30),
            Self::LateReturns => (8, 3, 15),
            Self::ReturnDelay => (3, 1, 7),
            Self::DamagedReturns => (5, 2, 10),
        }
    }
}

/// Where a value comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// An example of this software that nobody checked against a business.
    Example,
    /// A person states it.
    Stated,
    /// It was measured; the note says where.
    Measured,
}

/// The source of a value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Source {
    /// The kind of source.
    pub kind: Origin,
    /// What it is, in the words of whoever entered it.
    #[serde(default)]
    pub note: String,
}

/// One line of the sheet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Assumption {
    /// What is assumed.
    pub name: Topic,
    /// The value the run takes.
    pub value: i64,
    /// What it counts.
    pub unit: Measure,
    /// The lowest value the person thinks possible.
    pub low: i64,
    /// The highest one.
    pub high: i64,
    /// Where the value comes from.
    pub source: Source,
}

impl Assumption {
    /// The line a person starts with. It says that it is an example.
    pub fn example(name: Topic) -> Self {
        let (value, low, high) = name.numbers();
        Self {
            name,
            value,
            unit: name.unit(),
            low,
            high,
            source: Source {
                kind: Origin::Example,
                note: String::new(),
            },
        }
    }
}

/// Checks what a person estimates: a value between a low and a high that a run takes, and a source with a place if it was
/// measured. `about` names it in the refusal.
pub(super) fn estimate(
    about: &str,
    (low, value, high): (i64, i64, i64),
    (least, most): (i64, i64),
    source: &mut Source,
) -> Result<(), String> {
    if [low, value, high]
        .iter()
        .any(|value| !(least..=most).contains(value))
    {
        return Err(format!("{about} takes values from {least} to {most}"));
    }
    if low > value || value > high {
        return Err(format!(
            "{about} has to have its value between its low and its high"
        ));
    }
    source.note = source.note.trim().to_owned();
    if source.kind == Origin::Measured && source.note.is_empty() {
        return Err(format!("{about} was measured; say where"));
    }
    Ok(())
}

/// A complete sheet: every topic an offer asks for once, in the order of [`Topic::ALL`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Sheet(Vec<Assumption>);

impl Sheet {
    /// The sheet a person starts with. Every line says that it is an example.
    pub fn example() -> Self {
        let always = Topic::ALL.into_iter().filter(|topic| topic.always());
        Self(always.map(Assumption::example).collect())
    }

    /// Puts the lines in their order. A missing, repeated or impossible line is refused with its name; `asked` are the
    /// lines beside those of every sheet that the offer needs.
    pub fn admitted(mut lines: Vec<Assumption>, asked: &[Topic]) -> Result<Self, String> {
        let mut named = BTreeSet::new();
        for line in &mut lines {
            let about = format!("The assumption {}", line.name.name());
            if !named.insert(line.name) {
                return Err(format!("{about} is stated twice"));
            }
            if line.unit != line.name.unit() {
                return Err(format!("{about} counts something else"));
            }
            let numbers = (line.low, line.value, line.high);
            estimate(&about, numbers, line.name.bounds(), &mut line.source)?;
        }
        let needed = |topic: &Topic| topic.always() || asked.contains(topic);
        let mut needed = Topic::ALL.into_iter().filter(needed);
        if let Some(missing) = needed.find(|topic| !named.contains(topic)) {
            return Err(format!("The assumption {} is missing", missing.name()));
        }
        lines.sort_by_key(|line| Topic::ALL.iter().position(|topic| *topic == line.name));
        Ok(Self(lines))
    }

    /// The value of a line; one that no part of the offer asked for is zero.
    pub fn value(&self, topic: Topic) -> i64 {
        self.0
            .iter()
            .find(|line| line.name == topic)
            .map_or(0, |line| line.value)
    }

    /// The lines whose value differs from another sheet, with both values.
    pub fn changed(&self, other: &Self) -> Vec<(Topic, i64, i64)> {
        Topic::ALL
            .into_iter()
            .map(|topic| (topic, self.value(topic), other.value(topic)))
            .filter(|(_, left, right)| left != right)
            .collect()
    }

    /// Every value without its range and source: what a run depends on.
    pub fn values(&self) -> Vec<(Topic, i64)> {
        self.0.iter().map(|line| (line.name, line.value)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_example_is_a_complete_sheet_that_says_what_it_is() {
        let Sheet(lines) = Sheet::example();
        assert!(lines.iter().all(|line| line.source.kind == Origin::Example));
        let mut shuffled = lines.clone();
        shuffled.reverse();
        assert_eq!(Sheet::admitted(shuffled, &[]), Ok(Sheet::example()));
        assert_eq!(
            json!(lines[0]),
            json!({"name":"customers","value":100,"unit":"people","low":60,"high":150,"source":{"kind":"example","note":""}})
        );
    }

    #[test]
    fn a_sheet_with_a_gap_a_repetition_or_an_impossible_value_is_refused_by_name() {
        let broken = |change: &dyn Fn(&mut Vec<Assumption>)| {
            let Sheet(mut lines) = Sheet::example();
            change(&mut lines);
            Sheet::admitted(lines, &[]).unwrap_err()
        };
        assert_eq!(
            broken(&|lines| drop(lines.remove(3))),
            "The assumption bookedDays is missing"
        );
        assert_eq!(
            broken(&|lines| lines.push(lines[0].clone())),
            "The assumption customers is stated twice"
        );
        assert!(broken(&|lines| lines[0].value = 1_001).contains("from 1 to 1000"));
        assert!(broken(&|lines| lines[0].low = 101).contains("between its low and its high"));
        assert!(broken(&|lines| lines[5].unit = Measure::Days).contains("counts something else"));
        assert!(
            broken(&|lines| lines[1].source.kind = Origin::Measured).contains("say where"),
            "a measurement without a place is none"
        );
    }

    #[test]
    fn a_line_only_some_offers_ask_for_is_missed_by_them_alone() {
        let Sheet(mut lines) = Sheet::example();
        assert_eq!(Sheet::example().value(Topic::DamagedReturns), 0);
        let asked = [Topic::DamagedReturns];
        let refused = Sheet::admitted(lines.clone(), &asked).unwrap_err();
        assert_eq!(refused, "The assumption damagedReturns is missing");
        lines.insert(0, Assumption::example(Topic::DamagedReturns));
        let sheet = Sheet::admitted(lines, &asked).unwrap();
        assert_eq!(sheet.value(Topic::DamagedReturns), 5);
        assert_eq!(
            Sheet::example().changed(&sheet),
            [(Topic::DamagedReturns, 0, 5)]
        );
    }

    #[test]
    fn only_values_make_two_sheets_different() {
        let Sheet(mut lines) = Sheet::example();
        lines[0].high = 200;
        lines[0].source.kind = Origin::Stated;
        let same = Sheet::admitted(lines.clone(), &[]).unwrap();
        assert!(Sheet::example().changed(&same).is_empty());
        lines[0].value = 90;
        let fewer = Sheet::admitted(lines, &[]).unwrap();
        assert_eq!(
            Sheet::example().changed(&fewer),
            [(Topic::Customers, 100, 90)]
        );
    }
}
