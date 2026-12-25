//! What a buyer agreed to, line by line, as the order mail says it: the price, the booked time and what usage costs. The
//! words are the storefront's: `offer-words.json` is written from them, and a test on each side keeps both equal.
use chrono::{DateTime, Datelike, TimeZone, Timelike};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::LazyLock;
use veyndo_pricing::domain::offer::{TaxBasis, UsageTariff};
use veyndo_pricing::types::currency::scale;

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

static WORDS: LazyLock<Vocabulary> =
    LazyLock::new(|| serde_json::from_str(include_str!("offer-words.json")).expect("offer words"));

/// The part of an order its lines are told from. A line that states something unreadable is told without it.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Cart {
    line_items: Vec<Value>,
    shipping_costs: Total,
    price: CartPrice,
    time_zone: Value,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct CartPrice {
    currency: String,
    tax_status: String,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Total {
    total_price: f64,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Line {
    label: String,
    quantity: u64,
    price: Total,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Sold {
    offer: Offer,
}
/// The offer a line is part of, as the cart states it.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Offer {
    charge: String,
    period: Option<String>,
    tariff: Option<UsageTariff>,
    time: Option<Booked>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Booked {
    starts_at: i64,
    ends_at: i64,
}

/// One language, and how it writes numbers, amounts and times.
#[derive(Clone, Copy)]
struct Speech<'a> {
    language: &'a str,
    words: &'a Words,
}

impl<'a> Speech<'a> {
    fn of(language: &'a str) -> Self {
        let words = &WORDS.languages;
        let words = words.get(language).unwrap_or(&words["en"]);
        Self { language, words }
    }

    fn say(&self, key: &str, values: &[(&str, &str)]) -> String {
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
    fn price(&self, amount: f64, currency: &str) -> String {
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
    fn time(&self, booked: &Booked, zone: Option<chrono_tz::Tz>) -> Option<String> {
        const FOUR_WEEKS: i64 = 28 * 86_400;
        let at = |seconds| {
            DateTime::from_timestamp(seconds, 0)
                .map(|moment| moment.with_timezone(&zone.unwrap_or(chrono_tz::Tz::UTC)))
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

    /// One line of the order with everything agreed below it.
    fn line(&self, stated: &Value, cart: &Cart, zone: Option<chrono_tz::Tz>) -> Option<String> {
        let line = Line::deserialize(stated).ok()?;
        let offer = Sold::deserialize(stated).unwrap_or_default().offer;
        let counted = offer.charge == "usage" && line.price.total_price == 0.;
        let price = if counted {
            self.say("priceByUsage", &[])
        } else {
            let price = self.price(line.price.total_price, cart.currency());
            if cart.price.tax_status == "net" {
                format!("{price} {}", self.say("net", &[]))
            } else {
                price
            }
        };
        let agreed = match &offer.tariff {
            Some(tariff) => Some(self.tariff(tariff, offer.period.as_deref())),
            None => {
                (offer.charge == "recurring").then(|| self.every_period(offer.period.as_deref()))
            }
        };
        let time = offer.time.and_then(|booked| self.time(&booked, zone));
        let mut said = format!("{} × {}: {price}", line.quantity, line.label);
        for note in [time, agreed].into_iter().flatten() {
            said.push_str("\n   ");
            said.push_str(&note);
        }
        Some(said)
    }
}

impl Cart {
    fn currency(&self) -> &str {
        match self.price.currency.as_str() {
            "" => "EUR",
            code => code,
        }
    }
}

/// How many lines the mail leaves out.
fn more(language: &str, count: usize) -> String {
    match language {
        "de" => format!("… und {count} weitere Positionen"),
        "fr" => format!("… et {count} autres articles"),
        "es" => format!("… y {count} artículos más"),
        _ => format!("… and {count} more items"),
    }
}

/// The lines of an order and what its delivery costs, one paragraph each, in at most `limit` bytes. Empty for an order that
/// states no lines.
pub fn told(cart: &Value, language: &str, limit: usize) -> String {
    let cart = Cart::deserialize(cart).unwrap_or_default();
    let zone = (cart.time_zone.as_str()).and_then(|zone| zone.parse().ok());
    let speech = Speech::of(language);
    let lines: Vec<String> = (cart.line_items.iter())
        .filter_map(|line| speech.line(line, &cart, zone))
        .collect();
    let mut said = String::new();
    for (at, line) in lines.iter().enumerate() {
        if said.len() + line.len() > limit {
            if at > 0 {
                said.push_str(&more(language, lines.len() - at));
            }
            return said.trim_end().to_owned();
        }
        said.push_str(line);
        said.push('\n');
    }
    if !lines.is_empty() && cart.shipping_costs.total_price > 0. {
        let price = speech.price(cart.shipping_costs.total_price, cart.currency());
        said.push_str(&format!("{}: {price}", speech.say("shipping", &[])));
    }
    said.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[derive(Deserialize)]
    struct Case {
        tariff: UsageTariff,
        period: Option<String>,
        said: BTreeMap<String, String>,
    }

    #[test]
    fn usage_costs_what_the_offer_page_says_in_every_language() {
        let cases: Vec<Case> =
            serde_json::from_str(include_str!("offer-words.fixture.json")).unwrap();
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

    fn cart(zone: Value) -> Value {
        json!({
            "timeZone": zone,
            "price": {"currency": "EUR", "taxStatus": "gross", "totalPrice": 394.9},
            "shippingCosts": {"totalPrice": 4.9},
            "lineItems": [
                {"label": "Drehtag – Studio", "quantity": 1, "price": {"totalPrice": 390.0},
                 "offer": {"charge": "once", "time": {"startsAt": TEN, "endsAt": TEN + 8 * 3600, "reserved": true}}},
                {"label": "Drehtag – Strom", "quantity": 1, "price": {"totalPrice": 0.0},
                 "offer": {"charge": "usage", "tariff": {"unit": "kWh", "currency": "EUR", "minorPerUnit": 42}}},
                {"label": "Schlüsselfach", "quantity": 2, "price": {"totalPrice": 0.0},
                 "offer": {"charge": "recurring", "period": "month"}}
            ]
        })
    }

    #[test]
    fn every_line_names_its_booked_time_and_what_is_paid_later() {
        let plain = |text: String| text.replace('\u{a0}', " ");
        assert_eq!(
            plain(told(&cart(json!("Europe/Berlin")), "de", 8000)),
            "1 × Drehtag – Studio: 390,00 €\n   Samstag, 2. Januar 2027, 10 bis 18 Uhr\n\
             1 × Drehtag – Strom: nach Verbrauch\n   0,42 € je kWh\n\
             2 × Schlüsselfach: 0,00 €\n   jeden Monat\nVersand: 4,90 €"
        );
        let english = plain(told(&cart(json!("Europe/Berlin")), "en", 8000));
        assert!(english.contains("Saturday 2 January 2027, 10am to 6pm"));
        assert!(english.contains("by usage\n   €0.42 per kWh"));
        let french = plain(told(&cart(json!("Europe/Berlin")), "fr", 8000));
        assert!(french.contains("samedi 2 janvier 2027, de 10 h à 18 h"));
        let spanish = plain(told(&cart(json!("America/New_York")), "es", 8000));
        assert!(spanish.contains("sábado, 2 de enero de 2027, de 4:00 a 12:00"));
        // Nobody knows the clock of a buyer whose client stated none.
        for unknown in [Value::Null, json!("Mars/Olympus"), json!(7)] {
            let told = told(&cart(unknown.clone()), "de", 8000);
            assert!(told.contains("9 bis 17 Uhr (UTC)"), "{unknown}: {told}");
        }
    }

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
    fn a_long_order_says_how_many_lines_are_left_out() {
        let line = json!({"label": "Schraube", "quantity": 1, "price": {"totalPrice": 1.0}});
        let cart = json!({"lineItems": vec![line; 30]});
        let told = told(&cart, "de", 200);
        assert!(told.len() < 260, "{told}");
        let listed = told.matches("Schraube").count();
        assert!(told.ends_with(&format!("… und {} weitere Positionen", 30 - listed)));
        assert_eq!(super::told(&cart, "de", 0), "");
        assert_eq!(super::told(&Value::Null, "de", 8000), "");
    }
}
