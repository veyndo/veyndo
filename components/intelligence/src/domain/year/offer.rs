//! What a simulated year can sell: one thing for a time, what is used of it, what else comes with it, the parts a buyer chooses between and the parts a recorded fact adds later.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// An offer whose whole life the shop records by itself. Whatever a buyer chooses, exactly one thing is lent and its use is
/// metered at most once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bookable {
    /// The ID the cart names.
    pub offer: String,
    /// The version on sale.
    pub version: i32,
    /// The business model with its version.
    pub model: String,
    /// What every buyer gets.
    #[serde(flatten)]
    pub always: Lines,
    /// The groups of parts of which a buyer takes one each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Vec<Branch>>,
    /// The parts nobody orders.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub later: Vec<LaterPart>,
    /// From when on nothing is booked any more, in seconds since 1970; nothing when no booking lies ahead.
    pub booked_until: Option<i64>,
}

/// Lines of an offer that are sold together.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Lines {
    /// The line that lends the thing.
    pub loan: Option<LoanLine>,
    /// The line that meters its use.
    pub usage: Option<UsageLine>,
    /// What comes with it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extras: Vec<ExtraLine>,
}

/// One part of a choice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Branch {
    /// Its name in the model.
    pub part: String,
    /// What whoever takes it gets.
    #[serde(flatten)]
    pub lines: Lines,
}

/// A part that a recorded fact adds to an order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaterPart {
    /// Its name in the model.
    pub part: String,
    /// The facts that all have to be recorded before it comes.
    pub when: Vec<Fact>,
    /// What it promises.
    pub lines: Vec<LaterLine>,
}

/// A fact about a part of the order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    /// The part.
    pub from: String,
    /// What is recorded about it, such as `returned`.
    pub condition: String,
}

/// One promise of a part that comes later. It is free.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaterLine {
    /// Its name in the model.
    pub id: String,
    /// What is promised.
    pub promise: Promise,
}

/// The line of an offer that lends a thing for a time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoanLine {
    /// Its name in the model.
    pub id: String,
    /// The product that prices it.
    pub product: String,
    /// The price of that product in the main currency's minor unit.
    pub price_minor: i64,
    /// The pool it books from.
    pub resource: String,
    /// How many things the pool has.
    pub capacity: i64,
}

/// The line of an offer that bills use by the month.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageLine {
    /// Its name in the model.
    pub id: String,
    /// The product that carries it in the cart.
    pub product: String,
    /// The unit the meter counts.
    pub unit: String,
    /// What a month costs without any use.
    pub base_minor: i64,
    /// The units a month includes.
    pub included_units: i64,
    /// What every further unit costs.
    pub minor_per_unit: i64,
    /// Whether the month is paid before or after it.
    pub timing: String,
}

/// A line that is paid once with the order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtraLine {
    /// Its name in the model.
    pub id: String,
    /// What is promised.
    pub promise: Promise,
    /// The product that prices it.
    pub product: String,
    /// The price of that product in the main currency's minor unit.
    pub price_minor: i64,
    /// Whether it is charged when it is accepted; otherwise with the order.
    #[serde(default)]
    pub milestone: bool,
    /// How many the shop had when the year was asked for; nothing for what is not taken from the stock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock: Option<i64>,
    /// What the line is about, as the cart names it.
    pub subject: String,
}

/// What a simulated person can do for a buyer beside lending and metering.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Promise {
    /// Goods that are shipped and delivered.
    Deliver,
    /// A service somebody does and confirms.
    ProvideService,
    /// Access the shop opens by itself.
    GrantAccess,
}

impl Promise {
    /// The promise a commitment of a model stands for, when a year can keep it.
    pub fn of(commitment: &str) -> Option<Self> {
        match commitment {
            "deliver" => Some(Self::Deliver),
            "provide_service" => Some(Self::ProvideService),
            "grant_access" => Some(Self::GrantAccess),
            _ => None,
        }
    }
}

/// Why an offer cannot be played through a year.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Unplayable {
    /// Not every purchase lends exactly one thing.
    NoSingleLoan,
    /// It promises something no simulated person can do.
    OtherPromises,
    /// It does not bill use by the month at a stated price.
    NotMonthly,
    /// A purchase meters more than one use.
    TwoMeters,
    /// The thing is handed over only after something that comes with the payment or with the use.
    LoanWaits,
    /// A pool it books from does not exist.
    NoPool,
}

impl Bookable {
    /// What a buyer gets who took these parts, group by group.
    fn bought(&self, taken: &[String]) -> Vec<&Lines> {
        let chosen = self
            .branches()
            .filter(|branch| taken.contains(&branch.part))
            .map(|branch| &branch.lines);
        std::iter::once(&self.always).chain(chosen).collect()
    }

    /// Every part a buyer can choose.
    pub fn branches(&self) -> impl Iterator<Item = &Branch> {
        self.choices.iter().flatten()
    }

    /// What such a buyer borrows.
    pub fn loan(&self, taken: &[String]) -> Option<&LoanLine> {
        let bought = self.bought(taken).into_iter();
        bought.filter_map(|lines| lines.loan.as_ref()).next()
    }

    /// How the use of it is billed.
    pub fn usage(&self, taken: &[String]) -> Option<&UsageLine> {
        let bought = self.bought(taken).into_iter();
        bought.filter_map(|lines| lines.usage.as_ref()).next()
    }

    /// What else such a buyer orders.
    pub fn extras(&self, taken: &[String]) -> impl Iterator<Item = &ExtraLine> + use<'_> {
        (self.bought(taken).into_iter()).flat_map(|lines| &lines.extras)
    }

    /// What somebody has to do for such an order beside the loan, by the name of the line; later parts included.
    pub fn work(&self, taken: &[String]) -> BTreeMap<&str, Promise> {
        let sold = self
            .extras(taken)
            .map(|line| (line.id.as_str(), line.promise));
        let later = self.later.iter().flat_map(|part| &part.lines);
        let later = later.map(|line| (line.id.as_str(), line.promise));
        sold.chain(later)
            .filter(|(_, promise)| *promise != Promise::GrantAccess)
            .collect()
    }

    /// How many things the offer lends, over every pool a buyer can book from.
    pub fn capacity(&self) -> i64 {
        let pools: BTreeMap<&str, i64> = self
            .every()
            .filter_map(|lines| lines.loan.as_ref())
            .map(|loan| (loan.resource.as_str(), loan.capacity))
            .collect();
        pools.values().sum()
    }

    fn every(&self) -> impl Iterator<Item = &Lines> {
        std::iter::once(&self.always).chain(self.branches().map(|one| &one.lines))
    }

    /// How many of each product the shop had, for the goods it sells.
    pub fn stock(&self) -> BTreeMap<&str, i64> {
        self.every()
            .flat_map(|lines| &lines.extras)
            .filter_map(|extra| Some((extra.product.as_str(), extra.stock?)))
            .collect()
    }

    /// Whether something comes only when a thing comes back damaged.
    pub fn minds_damage(&self) -> bool {
        let mut facts = self.later.iter().flat_map(|part| &part.when);
        facts.any(|fact| fact.condition == "damaged")
    }
}

impl LaterPart {
    /// Whether an obligation of an order belongs to this part.
    pub fn holds(&self, node: &str) -> bool {
        self.lines.iter().any(|line| line.id == node)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use serde_json::json;

    /// A digger with a kit or a briefing, or a truck, and an inspection of what comes back damaged.
    pub fn choice() -> Bookable {
        let loan = |id: &str, resource: &str, capacity: i64| json!({"id":id,"product":id,"priceMinor":9_000,"resource":resource,"capacity":capacity});
        let extra = |id: &str, promise: &str| json!([{"id":id,"promise":promise,"product":id,"priceMinor":1_500,"subject":id}]);
        serde_json::from_value(json!({"offer":"offer:hire@1.0.0","version":1,"model":"hire@1.0.0","loan":null,"usage":null,"bookedUntil":null,
            "choices":[
                [{"part":"digger","loan":loan("digger:loan","diggers",2),"usage":null},{"part":"truck","loan":loan("truck:loan","trucks",1),"usage":null}],
                [{"part":"kit","extras":extra("kit:goods","deliver")},{"part":"start","extras":extra("start:service","provide_service")}]],
            "later":[
                {"part":"check","when":[{"from":"digger","condition":"damaged"}],"lines":[{"id":"check:service","promise":"provide_service"}]},
                {"part":"book","when":[{"from":"start","condition":"fulfilled"}],"lines":[{"id":"book:access","promise":"grant_access"}]}]}))
        .unwrap()
    }

    pub fn taken(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| (*part).to_owned()).collect()
    }

    #[test]
    fn a_purchase_is_what_every_buyer_gets_and_the_parts_somebody_took() {
        let offer = choice();
        let large = taken(&["truck", "kit"]);
        assert_eq!(offer.loan(&large).unwrap().resource, "trucks");
        assert_eq!(offer.usage(&large), None);
        assert_eq!(offer.extras(&large).count(), 1);
        assert_eq!(
            offer.work(&large),
            BTreeMap::from([
                ("check:service", Promise::ProvideService),
                ("kit:goods", Promise::Deliver),
            ]),
            "the shop opens access by itself"
        );
        assert_eq!(offer.capacity(), 3);
        assert!(offer.minds_damage());
        assert!(offer.later[0].holds("check:service") && !offer.later[0].holds("check:other"));
    }

    #[test]
    fn two_parts_that_book_one_pool_lend_the_things_of_one_pool() {
        let mut offer = choice();
        let loan = offer.choices[0][0].lines.loan.clone();
        offer.choices[0][1].lines.loan = loan;
        assert_eq!(offer.capacity(), 2);
    }

    #[test]
    fn a_year_that_was_queued_with_one_loan_is_read_as_before() {
        let stored = json!({"offer":"offer:rental@1.0.0","version":1,"model":"rental@1.0.0",
            "loan":{"id":"rental:loan","product":"month","priceMinor":9_000,"resource":"machines","capacity":4},"usage":null,"bookedUntil":null});
        let offer: Bookable = serde_json::from_value(stored.clone()).unwrap();
        assert_eq!(offer.loan(&[]).unwrap().capacity, 4);
        assert_eq!(json!(offer), stored);
    }
}
