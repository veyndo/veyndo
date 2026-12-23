//! What a person asked a simulated year to be: the offer, the first day, the number of days, the start value and the assumption sheet.
use super::super::identifier;
use crate::domain::year::plan::{Calendar, MOST_ARRIVALS, MOST_DAYS};
use crate::domain::year::sheet::{Assumption, Sheet, Topic};
use crate::ports::Bookable;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::{Result, bad};

/// The longest note about a source.
const NOTE: usize = 300;

/// The input schema of a simulated year.
pub fn schema() -> Value {
    let line = json!({"type":"object","required":["name","value","unit","low","high","source"],"additionalProperties":false,"properties":{
        "name":{"type":"string","enum":Topic::ALL.map(Topic::name)},"value":{"type":"integer"},
        "unit":{"type":"string","enum":["people","bookings","days","unitsPerDay","percent"]},
        "low":{"type":"integer"},"high":{"type":"integer"},
        "source":{"type":"object","required":["kind"],"additionalProperties":false,"properties":{
            "kind":{"type":"string","enum":["example","stated","measured"]},"note":{"type":"string","maxLength":NOTE}}}}});
    json!({"type":"object","required":["requestId","title","offer","startDate","days","seed","assumptions"],"additionalProperties":false,"properties":{
        "requestId":{"type":"string","minLength":1,"maxLength":40},"title":{"type":"string","minLength":1,"maxLength":100},
        "offer":{"type":"string","minLength":1,"maxLength":200},"startDate":{"type":"string","minLength":10,"maxLength":10},
        "days":{"type":"integer","minimum":1,"maximum":MOST_DAYS},"seed":{"type":"integer","minimum":0,"maximum":4_294_967_295_u32},
        "assumptions":{"type":"array","minItems":Topic::ALL.len(),"maxItems":Topic::ALL.len(),"items":line}}})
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
}

impl Wish {
    /// The calendar and the sheet of a wish that can be played.
    pub fn admitted(&self) -> Result<(Calendar, Sheet)> {
        if !identifier(&self.request_id) {
            return Err(bad("Invalid scenario request ID"));
        }
        let calendar = Calendar::from_date(&self.start_date, self.days)
            .ok_or(bad("The first day is no date of the form 2031-01-31"))?;
        let sheet = Sheet::admitted(self.assumptions.clone()).map_err(bad)?;
        let arrivals = sheet.value(Topic::Customers) * sheet.value(Topic::BookingsPerCustomer);
        if arrivals > MOST_ARRIVALS {
            return Err(bad(format!(
                "A year has at most {MOST_ARRIVALS} bookings; these assumptions ask for {arrivals}"
            )));
        }
        Ok((calendar, sheet))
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use veyndo_core::model_contract::validate_native;

    fn wish(more: &Value) -> Result<(Calendar, Sheet)> {
        let mut value = json!({"requestId":"r","title":"t","offer":"offer:rental@1.0.0","startDate":"2031-01-01","days":365,"seed":1,"assumptions":Sheet::example()});
        for (key, field) in more.as_object().unwrap() {
            value[key] = field.clone();
        }
        validate_native(&schema(), &value)?;
        Wish::deserialize(&value).unwrap().admitted()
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
