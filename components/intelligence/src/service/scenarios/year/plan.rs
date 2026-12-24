//! What a person asked a simulated year to be: the offer, the first day, the number of days, the start value and the assumption sheet.
use super::super::identifier;
use crate::domain::year::offer::{Bookable, Branch};
use crate::domain::year::plan::{Arrival, Calendar, MOST_ARRIVALS, MOST_DAYS, People};
use crate::domain::year::shares::{Share, Shares};
use crate::domain::year::sheet::{Assumption, Sheet, Topic};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::{Result, bad};

/// The longest note about a source.
const NOTE: usize = 300;
/// The most parts all choices of an offer have together.
const MOST_PARTS: usize = 100;

/// The input schema of a simulated year.
pub fn schema() -> Value {
    let source = json!({"type":"object","required":["kind"],"additionalProperties":false,"properties":{
        "kind":{"type":"string","enum":["example","stated","measured"]},"note":{"type":"string","maxLength":NOTE}}});
    let share = json!({"type":"object","required":["part","value","low","high","source"],"additionalProperties":false,"properties":{
        "part":{"type":"string","minLength":1,"maxLength":200,"description":"One of the parts the offer lets a buyer choose between"},
        "value":{"type":"integer","description":"How many of a hundred buyers take it; the parts of one choice make 100"},
        "low":{"type":"integer"},"high":{"type":"integer"},"source":source}});
    let always = Topic::ALL
        .into_iter()
        .filter(|topic| topic.always())
        .count();
    let line = json!({"type":"object","required":["name","value","unit","low","high","source"],"additionalProperties":false,"properties":{
        "name":{"type":"string","enum":Topic::ALL.map(Topic::name)},"value":{"type":"integer"},
        "unit":{"type":"string","enum":["people","bookings","days","unitsPerDay","percent"]},
        "low":{"type":"integer"},"high":{"type":"integer"},"source":source}});
    json!({"type":"object","required":["requestId","title","offer","startDate","days","seed","assumptions"],"additionalProperties":false,"properties":{
        "requestId":{"type":"string","minLength":1,"maxLength":40},"title":{"type":"string","minLength":1,"maxLength":100},
        "offer":{"type":"string","minLength":1,"maxLength":200},"startDate":{"type":"string","minLength":10,"maxLength":10},
        "days":{"type":"integer","minimum":1,"maximum":MOST_DAYS},"seed":{"type":"integer","minimum":0,"maximum":4_294_967_295_u32},
        "assumptions":{"type":"array","minItems":always,"maxItems":Topic::ALL.len(),"items":line,
            "description":"The sheet; damagedReturns only for an offer with a part that comes with damage"},
        "shares":{"type":"array","maxItems":MOST_PARTS,"items":share,"description":"How buyers choose, for an offer that leaves them a choice"}}})
}

/// The wish as the caller sends it, already checked against the schema.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wish {
    /// The name of the run.
    pub request_id: String,
    /// The title in lists.
    pub title: String,
    /// The ID of the offer.
    pub offer: String,
    /// The first day.
    pub start_date: String,
    /// How many days customers arrive on.
    pub days: i64,
    /// The start value.
    pub seed: u64,
    /// The lines of the sheet, in any order.
    pub assumptions: Vec<Assumption>,
    /// How buyers choose, in any order.
    #[serde(default)]
    pub shares: Vec<Share>,
}

/// The parts of an offer a buyer chooses between.
pub fn choices(offer: &Bookable) -> Vec<Vec<String>> {
    let names = |group: &Vec<Branch>| group.iter().map(|branch| branch.part.clone()).collect();
    offer.choices.iter().map(names).collect()
}

/// The lines of the sheet an offer asks for beside those every offer has.
pub fn asked(offer: &Bookable) -> Vec<Topic> {
    let damage = offer.minds_damage().then_some(Topic::DamagedReturns);
    damage.into_iter().collect()
}

impl Wish {
    /// The calendar, the sheet and the shares of a wish that can be played with this offer.
    pub fn admitted(&self, offer: &Bookable) -> Result<(Calendar, Sheet, Shares)> {
        if !identifier(&self.request_id) {
            return Err(bad("Invalid scenario request ID"));
        }
        let calendar = Calendar::from_date(&self.start_date, self.days)
            .ok_or(bad("The first day is no date of the form 2031-01-31"))?;
        let sheet = Sheet::admitted(self.assumptions.clone(), &asked(offer)).map_err(bad)?;
        let shares = Shares::admitted(&choices(offer), self.shares.clone()).map_err(bad)?;
        let arrivals = sheet.value(Topic::Customers) * sheet.value(Topic::BookingsPerCustomer);
        if arrivals > MOST_ARRIVALS {
            return Err(bad(format!(
                "A year has at most {MOST_ARRIVALS} bookings; these assumptions ask for {arrivals}"
            )));
        }
        Ok((calendar, sheet, shares))
    }
}

/// A queued year as its worker reads it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// Always `year`.
    pub kind: String,
    /// The name of the run.
    pub group: String,
    /// The title in lists.
    pub title: String,
    /// The offer as it was on sale when the year was asked for.
    pub offer: Bookable,
    /// The days.
    pub calendar: Calendar,
    /// The start value.
    pub seed: u64,
    /// The assumption sheet.
    pub assumptions: Sheet,
    /// How buyers choose.
    #[serde(default, skip_serializing_if = "Shares::is_empty")]
    pub shares: Shares,
    /// The sales channel.
    pub channel: String,
    /// The language of the simulated people.
    pub locale: String,
    /// The currency code.
    pub currency: String,
    /// The number of decimal places of the currency.
    pub scale: u8,
    /// The digest of what the person asked for.
    pub input_digest: String,
    /// The number of runs of the scenario.
    pub members: u8,
}

/// The kind of a stored scenario that is a year.
pub const KIND: &str = "year";

/// The part of a stored run request that names its scenario.
#[derive(Deserialize)]
struct Saved {
    scenario: Plan,
}

impl Plan {
    /// The plan a run request carries.
    pub fn saved(request: &Value) -> Result<Self> {
        Saved::deserialize(request)
            .map(|saved| saved.scenario)
            .map_err(|_| bad("Invalid simulation request"))
    }

    /// Everybody who comes.
    pub fn arrivals(&self) -> Vec<Arrival> {
        let people = People {
            sheet: &self.assumptions,
            choices: &choices(&self.offer),
            shares: &self.shares,
        };
        self.calendar.arrivals(people, self.seed)
    }

    /// Whether another year brings the same customers with the same wishes.
    pub fn same_people(&self, other: &Self) -> bool {
        self.calendar == other.calendar
            && self.seed == other.seed
            && self.assumptions.changed(&other.assumptions).is_empty()
            && self.shares.changed(&other.shares).is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use veyndo_core::model_contract::validate_native;

    /// An offer with one loan; `more` is what it has beside it.
    fn offer(more: &Value) -> Bookable {
        let mut value = json!({"offer":"offer:rental@1.0.0","version":1,"model":"rental@1.0.0","bookedUntil":null,"usage":null,
            "loan":{"id":"loan","product":"month","priceMinor":9_000,"resource":"machines","capacity":4}});
        for (key, field) in more.as_object().unwrap() {
            value[key] = field.clone();
        }
        serde_json::from_value(value).unwrap()
    }

    fn wish(more: &Value) -> Result<(Calendar, Sheet, Shares)> {
        wish_for(&offer(&json!({})), more)
    }

    fn wish_for(offer: &Bookable, more: &Value) -> Result<(Calendar, Sheet, Shares)> {
        let mut value = json!({"requestId":"r","title":"t","offer":"offer:rental@1.0.0","startDate":"2031-01-01","days":365,"seed":1,"assumptions":Sheet::example()});
        for (key, field) in more.as_object().unwrap() {
            value[key] = field.clone();
        }
        validate_native(&schema(), &value)?;
        Wish::deserialize(&value).unwrap().admitted(offer)
    }

    #[test]
    fn a_year_has_a_date_a_bounded_length_and_a_complete_sheet() {
        assert!(wish(&json!({})).is_ok());
        let mut short = json!(Sheet::example());
        short.as_array_mut().unwrap().pop();
        for refused in [
            json!({"days":0}),
            json!({"days":367}),
            json!({"startDate":"2031-02-30"}),
            json!({"requestId":"a b"}),
            json!({"seed":-1}),
            json!({"assumptions":short}),
        ] {
            assert!(wish(&refused).is_err(), "{refused}");
        }
    }

    #[test]
    fn an_offer_with_a_choice_or_a_part_that_comes_with_damage_asks_how_often() {
        let part = |name: &str| json!({"part":name});
        let open = offer(&json!({"choices":[[part("kit"), part("start")]],
            "later":[{"part":"check","when":[{"from":"rental","condition":"damaged"}],"lines":[]}]}));
        let share = |name: &str, value: i64| json!({"part":name,"value":value,"low":0,"high":100,"source":{"kind":"stated"}});
        let mut sheet = json!(Sheet::example());
        let shares = json!([share("start", 30), share("kit", 70)]);
        let refused = wish_for(&open, &json!({ "shares": shares })).unwrap_err();
        assert!(
            refused.1.contains("damagedReturns is missing"),
            "{}",
            refused.1
        );
        let damaged = json!(Assumption::example(Topic::DamagedReturns));
        sheet.as_array_mut().unwrap().push(damaged);
        let refused = wish_for(&open, &json!({ "assumptions": sheet })).unwrap_err();
        assert!(refused.1.contains("take the part kit"), "{}", refused.1);
        let more = json!({"assumptions":sheet,"shares":shares});
        let (_, sheet, shares) = wish_for(&open, &more).unwrap();
        assert_eq!(shares.values(), [("kit", 70), ("start", 30)]);
        assert_eq!(sheet.value(Topic::DamagedReturns), 5);
        // An offer without a choice has nobody who could choose.
        assert!(wish(&json!({"shares":[share("kit", 100)]})).is_err());
    }

    #[test]
    fn a_year_with_too_many_bookings_is_refused_with_their_number() {
        let mut sheet = json!(Sheet::example());
        sheet[0]["value"] = json!(1_000);
        sheet[0]["high"] = json!(1_000);
        sheet[1]["value"] = json!(6);
        sheet[1]["high"] = json!(6);
        let refused = wish(&json!({"assumptions":sheet})).unwrap_err();
        assert!(refused.1.contains("6000"), "{}", refused.1);
    }
}
