//! What a buyer agreed to for one line beside its price, as mails and printed documents say it: the booked time and what usage or a period costs. The words are the storefront's: `agreed-words.json` is written from them, and a test on each side keeps both equal.
use crate::domain::offer::{TaxBasis, UsageTariff};
use crate::types::currency::scale;
use chrono::{DateTime, Datelike, TimeZone, Timelike};
use chrono_tz::Tz;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// The storefront's words in one language.
#[derive(Deserialize)]
struct Words {
    text: BTreeMap<String, String>,
    weekdays: Vec<String>,
    months: Vec<String>,
    /// How this language writes a currency beside an amount; any other is written with its code.
    currencies: BTreeMap<String, String>,
}

/// The names of a counted unit in every language, for one and for several.
type Unit = BTreeMap<String, [String; 2]>;

#[derive(Deserialize)]
struct Vocabulary {
    languages: BTreeMap<String, Words>,
    units: Vec<Unit>,
}

static WORDS: LazyLock<Vocabulary> = LazyLock::new(|| {
    serde_json::from_str(include_str!("agreed-words.json")).expect("agreed words")
});

/// What was agreed for a line of an offer beside its price, as the cart and the order state it.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Agreed {
    /// The line of the offer, which tells two lines of one product apart.
    #[serde(rename = "lineId")]
    pub line_id: Option<String>,
    charge: String,
    period: Option<String>,
    tariff: Option<UsageTariff>,
    pub time: Option<Booked>,
}

/// The time a line is booked for, in seconds since 1970.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Booked {
    starts_at: i64,
    ends_at: i64,
}

/// One language, and how it writes numbers, amounts and times.
#[derive(Clone, Copy)]
pub struct Speech<'a> {
    language: &'a str,
    words: &'a Words,
}

impl<'a> Speech<'a> {
    /// The words of a language by its two letters; English for one nobody wrote them in.
    pub fn of(language: &'a str) -> Self {
        let known = &WORDS.languages;
        let (language, words) = (known.get_key_value(language))
            .or_else(|| known.get_key_value("en"))
            .expect("English words");
        Self { language, words }
    }

    /// A word of the storefront by its key, with its parameters filled in.
    pub fn say(&self, key: &str, values: &[(&str, &str)]) -> String {
        let text = self.words.text.get(key).map_or("", String::as_str);
        values.iter().fold(text.to_owned(), |text, (name, value)| {
            text.replace(&format!("{{{name}}}"), value)
        })
    }

    /// A whole number in groups of three; Spanish groups from ten thousand on.
    fn number(&self, count: u64) -> String {
        let digits = count.to_string();
        if self.language == "es" && digits.len() < 5 {
            return digits;
        }
        let group = match self.language {
            "de" | "es" => '.',
            "fr" => '\u{202f}',
            _ => ',',
        };
        let mut grouped = String::new();
        for (at, digit) in digits.chars().enumerate() {
            if at > 0 && (digits.len() - at).is_multiple_of(3) {
                grouped.push(group);
            }
            grouped.push(digit);
        }
        grouped
    }

    fn money(&self, minor: i64, currency: &str) -> String {
        let decimals = scale(currency).unwrap_or(2);
        let unit = 10_u64.pow(decimals.into());
        let whole = minor.unsigned_abs();
        let mut amount = self.number(whole / unit);
        if decimals > 0 {
            let point = if self.language == "en" { '.' } else { ',' };
            let rest = whole % unit;
            amount.push_str(&format!(
                "{point}{rest:0width$}",
                width = usize::from(decimals)
            ));
        }
        let sign = if minor < 0 { "-" } else { "" };
        let symbol = self.words.currencies.get(currency);
        match (self.language, symbol) {
            ("en", Some(symbol)) => format!("{sign}{symbol}{amount}"),
            ("en", None) => format!("{sign}{currency}\u{a0}{amount}"),
            (_, symbol) => {
                let symbol = symbol.map_or(currency, String::as_str);
                format!("{sign}{amount}\u{a0}{symbol}")
            }
        }
    }

    /// An amount the cart states as a decimal number.
    pub fn price(&self, amount: f64, currency: &str) -> String {
        let unit = 10_f64.powi(scale(currency).unwrap_or(2).into());
        self.money((amount * unit).round() as i64, currency)
    }

    /// A unit as it reads after `count`. One that is a symbol or a word of the shop's own stays as the shop wrote it.
    fn unit(&self, count: u64, unit: &str) -> String {
        let one = count == 1 || (self.language == "fr" && count == 0);
        let asked = unit.trim().to_lowercase();
        let known = |names: &&Unit| {
            let mut forms = names.values().flatten();
            forms.any(|form| form.to_lowercase() == asked)
        };
        (WORDS.units.iter().find(known))
            .and_then(|names| names.get(self.language))
            .map_or_else(|| unit.to_owned(), |forms| forms[usize::from(!one)].clone())
    }

    /// "a month", or each bill where the shop closes the periods by hand.
    fn per_period(&self, period: Option<&str>) -> String {
        self.say(
            match period {
                Some("day") => "perDay",
                Some("week") => "perWeek",
                Some("month") => "perMonth",
                Some("quarter") => "perQuarter",
                Some("year") => "perYear",
                _ => "perBill",
            },
            &[],
        )
    }

    fn every_period(&self, period: Option<&str>) -> String {
        self.say(
            match period {
                Some("day") => "everyDay",
                Some("week") => "everyWeek",
                Some("month") => "everyMonth",
                Some("quarter") => "everyQuarter",
                Some("year") => "everyYear",
                _ => "recurring",
            },
            &[],
        )
    }

    /// What usage costs, sentence by sentence as the offer page says it.
    fn tariff(&self, tariff: &UsageTariff, period: Option<&str>) -> String {
        let currency = tariff.currency.as_deref().unwrap_or("EUR");
        let every = self.per_period(period);
        let unit = (tariff.unit.as_deref()).filter(|unit| !unit.is_empty());
        let named = |count| self.unit(count, unit.unwrap_or("unit"));
        let one = named(1);
        let price = self.money(tariff.minor_per_unit, currency);
        let base = (tariff.base_minor != 0)
            .then(|| format!("{} {every}", self.money(tariff.base_minor, currency)));
        let mut said = Vec::new();
        if tariff.included_units > 0 {
            let included = self.number(tariff.included_units);
            let several = named(tariff.included_units);
            said.push(match &base {
                Some(base) => self.say(
                    "usageTariff",
                    &[("base", base), ("included", &included), ("unit", &several)],
                ),
                None => self.say(
                    "usageIncluded",
                    &[
                        ("included", &included),
                        ("unit", &several),
                        ("period", &every),
                    ],
                ),
            });
            if tariff.minor_per_unit != 0 {
                said.push(self.say("usageThen", &[("price", &price), ("unit", &one)]));
            }
        } else {
            said.push(match &base {
                None => self.say("usageOnly", &[("price", &price), ("unit", &one)]),
                Some(base) if tariff.minor_per_unit != 0 => self.say(
                    "usagePlus",
                    &[("base", base), ("price", &price), ("unit", &one)],
                ),
                Some(base) => format!("{base}."),
            });
        }
        if let Some(cap) = tariff.cap_minor {
            let cap = format!("{} {every}", self.money(cap, currency));
            said.push(self.say("usageCap", &[("cap", &cap)]));
        }
        if tariff.tax_basis == Some(TaxBasis::Net) {
            said.push(self.say("plusTax", &[]));
        }
        // A price on its own is a note, not a sentence.
        match said.as_slice() {
            [only] => only.trim_end_matches('.').to_owned(),
            _ => said.join(" "),
        }
    }

    fn date<Z: TimeZone>(&self, at: &DateTime<Z>) -> String {
        let month = &self.words.months[at.month0() as usize];
        let (day, year) = (at.day(), at.year());
        match self.language {
            "de" => format!("{day}. {month} {year}"),
            "es" => format!("{day} de {month} de {year}"),
            _ => format!("{day} {month} {year}"),
        }
    }

    fn weekday<Z: TimeZone>(&self, at: &DateTime<Z>) -> String {
        let name = &self.words.weekdays[at.weekday().num_days_from_monday() as usize];
        let date = self.date(at);
        match self.language {
            "de" | "es" => format!("{name}, {date}"),
            _ => format!("{name} {date}"),
        }
    }

    fn clock<Z: TimeZone>(&self, at: &DateTime<Z>) -> String {
        let (hour, minute) = (at.hour(), at.minute());
        match (self.language, minute) {
            ("de", 0) => format!("{hour}"),
            ("de", _) => format!("{hour}:{minute:02}"),
            ("fr", 0) => format!("{hour} h"),
            ("fr", _) => format!("{hour} h {minute:02}"),
            ("es", _) => format!("{hour}:{minute:02}"),
            _ => {
                let half = if hour < 12 { "am" } else { "pm" };
                let hour = if hour % 12 == 0 { 12 } else { hour % 12 };
                if minute == 0 {
                    format!("{hour}{half}")
                } else {
                    format!("{hour}:{minute:02}{half}")
                }
            }
        }
    }

    /// The booked time in the zone the buyer ordered in. Without one it is told in UTC, and says so.
    pub fn time(&self, booked: &Booked, zone: Option<Tz>) -> Option<String> {
        const FOUR_WEEKS: i64 = 28 * 86_400;
        let at = |seconds| {
            DateTime::from_timestamp(seconds, 0)
                .map(|moment| moment.with_timezone(&zone.unwrap_or(Tz::UTC)))
        };
        let (start, end) = (at(booked.starts_at)?, at(booked.ends_at)?);
        let (from, to) = (self.clock(&start), self.clock(&end));
        let said = if booked.ends_at - booked.starts_at >= FOUR_WEEKS && from == to {
            self.say(
                "timeDays",
                &[("day", &self.date(&start)), ("end", &self.date(&end))],
            )
        } else if start.date_naive() == end.date_naive() {
            self.say(
                "timeOnDay",
                &[("day", &self.weekday(&start)), ("from", &from), ("to", &to)],
            )
        } else {
            let (day, last) = (self.weekday(&start), self.weekday(&end));
            self.say(
                "timeAcross",
                &[("day", &day), ("from", &from), ("end", &last), ("to", &to)],
            )
        };
        Some(if zone.is_some() {
            said
        } else {
            format!("{said} (UTC)")
        })
    }

    /// Everything agreed for a line beside its price, one note each: the booked time, and the price rule of what is paid
    /// again or by usage.
    pub fn notes(&self, offer: &Agreed, zone: Option<Tz>) -> Vec<String> {
        let time = (offer.time.as_ref()).and_then(|booked| self.time(booked, zone));
        let period = offer.period.as_deref();
        let rule = match &offer.tariff {
            Some(tariff) => Some(self.tariff(tariff, period)),
            None => (offer.charge == "recurring").then(|| self.every_period(period)),
        };
        [time, rule].into_iter().flatten().collect()
    }

    /// What stands in place of the price of a line whose usage is counted later.
    pub fn counted(&self, offer: &Agreed, total: f64) -> Option<String> {
        (offer.charge == "usage" && total == 0.).then(|| self.say("priceByUsage", &[]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Case {
        tariff: UsageTariff,
        period: Option<String>,
        said: BTreeMap<String, String>,
    }

    #[test]
    fn usage_costs_what_the_offer_page_says_in_every_language() {
        let cases: Vec<Case> =
            serde_json::from_str(include_str!("agreed-words.fixture.json")).unwrap();
        for Case {
            tariff,
            period,
            said,
        } in &cases
        {
            assert_eq!(said.len(), 4);
            for (language, said) in said {
                let mail = Speech::of(language).tariff(tariff, period.as_deref());
                assert_eq!(&mail, said, "{language}");
            }
        }
    }

    /// Saturday, 2 January 2027, ten in the morning in Berlin.
    const TEN: i64 = 1_798_880_400;

    #[test]
    fn a_window_over_night_or_over_weeks_names_both_days() {
        let speech = Speech::of("de");
        let berlin = Some(chrono_tz::Europe::Berlin);
        let told = |hours: i64| {
            let ends_at = TEN + hours * 3600;
            let starts_at = TEN;
            speech.time(&Booked { starts_at, ends_at }, berlin).unwrap()
        };
        assert_eq!(
            told(26),
            "Samstag, 2. Januar 2027, 10 Uhr bis Sonntag, 3. Januar 2027, 12 Uhr"
        );
        assert_eq!(told(24 * 28), "2. Januar 2027 bis 30. Januar 2027");
    }

    #[test]
    fn a_line_says_its_time_its_price_rule_and_nothing_it_did_not_agree_to() {
        let said = |offer: serde_json::Value| {
            let offer = Agreed::deserialize(offer).unwrap();
            let speech = Speech::of("en");
            let notes = speech.notes(&offer, Some(chrono_tz::Europe::Berlin));
            (notes, speech.counted(&offer, 0.))
        };
        let time = serde_json::json!({"startsAt": TEN, "endsAt": TEN + 3600});
        assert_eq!(
            said(serde_json::json!({"charge": "recurring", "period": "month", "time": time})),
            (
                vec![
                    "Saturday 2 January 2027, 10am to 11am".into(),
                    "every month".into()
                ],
                None
            )
        );
        let tariff = serde_json::json!({"unit": "kWh", "minorPerUnit": 42});
        assert_eq!(
            said(serde_json::json!({"charge": "usage", "tariff": tariff})),
            (vec!["€0.42 per kWh".into()], Some("by usage".into()))
        );
        assert_eq!(
            said(serde_json::json!({"charge": "once"})),
            (Vec::new(), None)
        );
    }
}
