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
    pub const ALL: [Self; 10] = [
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
    ];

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
            Self::Leavers | Self::LatePayers | Self::LateReturns => Measure::Percent,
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
            Self::Leavers | Self::LatePayers | Self::LateReturns => (0, 100),
            Self::PaymentDelay => (1, 60),
            Self::ReturnDelay => (1, 30),
        }
    }

    /// The example a sheet starts with: value, low and high. It describes no real business.
    fn example(self) -> (i64, i64, i64) {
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

/// A complete sheet: every topic once, in the order of [`Topic::ALL`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Sheet(Vec<Assumption>);

impl Sheet {
    /// The sheet a person starts with. Every line says that it is an example.
    pub fn example() -> Self {
        Self(
            Topic::ALL
                .into_iter()
                .map(|name| {
                    let (value, low, high) = name.example();
                    Assumption {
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
                })
                .collect(),
        )
    }

    /// Puts the lines in their order. A missing, repeated or impossible line is refused with its name.
    pub fn admitted(mut lines: Vec<Assumption>) -> Result<Self, String> {
        let mut named = BTreeSet::new();
        for line in &mut lines {
            let name = line.name.name();
            if !named.insert(line.name) {
                return Err(format!("The assumption {name} is stated twice"));
            }
            if line.unit != line.name.unit() {
                return Err(format!("The assumption {name} counts something else"));
            }
            let (least, most) = line.name.bounds();
            if [line.low, line.value, line.high]
                .iter()
                .any(|value| !(least..=most).contains(value))
            {
                return Err(format!(
                    "The assumption {name} takes values from {least} to {most}"
                ));
            }
            if line.low > line.value || line.value > line.high {
                return Err(format!(
                    "The value of the assumption {name} has to lie between its low and its high"
                ));
            }
            line.source.note = line.source.note.trim().to_owned();
            if line.source.kind == Origin::Measured && line.source.note.is_empty() {
                return Err(format!(
                    "Say where the measured assumption {name} comes from"
                ));
            }
        }
        if let Some(missing) = Topic::ALL.into_iter().find(|topic| !named.contains(topic)) {
            return Err(format!("The assumption {} is missing", missing.name()));
        }
        lines.sort_by_key(|line| Topic::ALL.iter().position(|topic| *topic == line.name));
        Ok(Self(lines))
    }

    /// The value of a line; a complete sheet has one for every topic.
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
        assert_eq!(Sheet::admitted(shuffled), Ok(Sheet::example()));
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
            Sheet::admitted(lines).unwrap_err()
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
            broken(&|lines| lines[1].source.kind = Origin::Measured).contains("Say where"),
            "a measurement without a place is none"
        );
    }

    #[test]
    fn only_values_make_two_sheets_different() {
        let Sheet(mut lines) = Sheet::example();
        lines[0].high = 200;
        lines[0].source.kind = Origin::Stated;
        let same = Sheet::admitted(lines.clone()).unwrap();
        assert!(Sheet::example().changed(&same).is_empty());
        lines[0].value = 90;
        let fewer = Sheet::admitted(lines).unwrap();
        assert_eq!(
            Sheet::example().changed(&fewer),
            [(Topic::Customers, 100, 90)]
        );
    }
}
