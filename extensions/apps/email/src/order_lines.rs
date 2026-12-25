//! What a buyer agreed to, line by line, as the order mail says it: the price, the booked time and what usage costs.
use chrono_tz::Tz;
use serde::Deserialize;
use serde_json::Value;
use veyndo_pricing::service::agreed_words::{Agreed, Speech};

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
    offer: Agreed,
}
/// One line of the order with everything agreed below it.
fn line(speech: Speech<'_>, stated: &Value, cart: &Cart, zone: Option<Tz>) -> Option<String> {
    let line = Line::deserialize(stated).ok()?;
    let offer = Sold::deserialize(stated).unwrap_or_default().offer;
    let total = line.price.total_price;
    let price = speech.counted(&offer, total).unwrap_or_else(|| {
        let price = speech.price(total, cart.currency());
        if cart.price.tax_status == "net" {
            format!("{price} {}", speech.say("net", &[]))
        } else {
            price
        }
    });
    let mut said = format!("{} × {}: {price}", line.quantity, line.label);
    for note in speech.notes(&offer, zone) {
        said.push_str("\n   ");
        said.push_str(&note);
    }
    Some(said)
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
        .filter_map(|stated| line(speech, stated, &cart, zone))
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
