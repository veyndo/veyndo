//! Destination tax-class resolution and net-preserving price conversion.
use crate::domain::quote_view::flags;
use chrono::NaiveDate;
use serde_json::json;
use std::collections::HashMap;
use veyndo_core::document_slot::field;
use veyndo_core::{Result, bad};
use veyndo_pricing::catalog::Product;
use veyndo_pricing::decimal::{Decimal, Ratio};
use veyndo_pricing::service::conversion::exact_amount;
use veyndo_shop::domain::tax_rules::destination_rate;
use veyndo_shop::types::settings::{CheckoutSelection, Settings};

/// Whether any tax rule of the settings has a condition.
pub fn conditional(s: &Settings) -> bool {
    s.taxes
        .iter()
        .any(|t| t.rules.iter().any(|r| r.condition.is_some()))
}

/// Whether every tax class has one rate for both places, so that a price is the same for both. Conditions are settled on a cart,
/// so they can tell two places apart that the rates do not.
pub fn taxed_alike(
    a: &CheckoutSelection,
    b: &CheckoutSelection,
    s: &Settings,
    today: NaiveDate,
) -> Result<bool> {
    let place = |c: &CheckoutSelection| {
        let region = c.address.as_ref();
        let region = region.map(|at| (at.country_state_id.clone(), at.postal_code.clone()));
        (c.country.clone(), region)
    };
    if place(a) == place(b) {
        return Ok(true);
    }
    let today = today.to_string();
    for tax in &s.taxes {
        if destination_rate(tax, a, &today)? != destination_rate(tax, b, &today)? {
            return Ok(false);
        }
    }
    Ok(!conditional(s))
}

/// Products at the tax rates of the destination on the day `today` of the shop.
pub fn tax_products(
    ps: &[Product],
    c: &CheckoutSelection,
    s: &Settings,
    today: NaiveDate,
) -> Result<Vec<Product>> {
    if !s.countries.contains(&c.country) {
        return Err(bad("Country is not supported"));
    }
    let today = today.to_string();
    let mut rates = HashMap::new();
    ps.iter()
        .map(|p| {
            let mut p = p.clone();
            let class = flags(&p.extra).tax_class_id;
            let tax = s
                .taxes
                .iter()
                .find(|t| {
                    t.id == if let Some(id) = class.as_str() {
                        id
                    } else if p.tax_rate == Decimal::integer(7) {
                        "reduced"
                    } else {
                        "standard"
                    }
                })
                .ok_or(bad("Tax class missing"))?;
            let rate = if let Some(rate) = rates.get(&tax.id) {
                *rate
            } else {
                let rate = destination_rate(tax, c, &today)?;
                rates.insert(tax.id.clone(), rate);
                rate
            };
            // The net-preserving factor `(100 + rate) / (100 + product rate)`, exact. A converted
            // price is kept at fifteen significant digits, so the snapshot's JSON number names
            // exactly that decimal, and the calculation rounds it once.
            let one = Ratio::integer(1);
            let hundred = Ratio::integer(100);
            let gross_of = |rate: Decimal| hundred.checked_add(rate.ratio());
            let product_rate = p.tax_rate;
            let factor = gross_of(rate)
                .and_then(|g| g.checked_div(gross_of(product_rate)?))
                .map_err(bad)?;
            let scaled = |value: Decimal| {
                value
                    .ratio()
                    .checked_mul(factor)
                    .and_then(|v| v.significant(15))
                    .map_err(bad)
            };
            if factor != one
                && let Some(prices) = field(&mut p.extra, "currencyPrices")?.as_object_mut()
            {
                for (code, entry) in prices {
                    if let Some(d) = s.currencies.definitions.iter().find(|d| d.code == *code) {
                        for key in ["price", "listPrice", "regulationPrice"] {
                            if let Some(text) = entry[key].as_str() {
                                let value = Decimal::parse(text)
                                    .map_err(|_| bad("Invalid fixed currency price"))?;
                                let converted = scaled(value)?;
                                entry[key] =
                                    json!(exact_amount(converted, code, d.scale)?.decimal());
                            }
                        }
                    }
                }
            }
            let stored = |value: Decimal| -> Result<Decimal> {
                if factor == one {
                    return Ok(value);
                }
                scaled(value)
            };
            p.price = stored(p.price)?;
            p.list_price = p.list_price.map(stored).transpose()?;
            p.regulation_price = p.regulation_price.map(stored).transpose()?;
            p.tax_rate = rate;
            Ok(p)
        })
        .collect()
}
// Parents remain the six listing entries; actual child SKUs carry their own prices/stock.

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use serde_json::{Value, json};
    use veyndo_core::Result;
    use veyndo_pricing::catalog::Product;
    use veyndo_pricing::decimal::Decimal;
    use veyndo_shop::types::settings::{CheckoutSelection, Settings};

    fn d(text: &str) -> Decimal {
        Decimal::parse(text).unwrap()
    }

    fn product(tax_rate: f64, extra: Value) -> Product {
        serde_json::from_value(json!({
            "extra":extra,"id":"p1","name":"Lamp","category":"","description":"","price":119.0,
            "tax_rate":tax_rate,"stock":1,"revision":1,"list_price":238.0,"regulation_price":null,
            "reference_price":null,"advanced_prices":[],"min_purchase":1,"purchase_steps":1,
            "max_purchase":null,"parent_id":null,"options":{},"media":[],"properties":{},
            "delivery_days":1
        }))
        .unwrap()
    }

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    /// The products on a day no rule of the demo shop names.
    fn tax_products(ps: &[Product], c: &CheckoutSelection, s: &Settings) -> Result<Vec<Product>> {
        super::tax_products(ps, c, s, day("2026-07-01"))
    }

    fn selection(country: &str) -> CheckoutSelection {
        let mut c = CheckoutSelection::defaults();
        c.country = country.into();
        c
    }

    #[test]
    fn the_destination_rate_replaces_the_product_rate_and_keeps_the_net_price() {
        let s: Settings =
            serde_json::from_str(include_str!("../../../../fixtures/demo-settings.json")).unwrap();
        let ps = [
            product(19., json!({})),
            product(7., json!({})),
            product(19., json!({"taxClassId":"reduced"})),
        ];
        let home = tax_products(&ps, &selection("DE"), &s).unwrap();
        assert_eq!(
            home.iter()
                .map(|p| (p.price, p.tax_rate))
                .collect::<Vec<_>>(),
            // 119 × 107 / 119 is exactly 107 (binary64 had 107.00000000000001).
            [(d("119"), d("19")), (d("119"), d("7")), (d("107"), d("7"))]
        );
        let abroad = tax_products(&ps, &selection("AT"), &s).unwrap();
        assert_eq!(
            abroad.iter().map(|p| p.tax_rate).collect::<Vec<_>>(),
            [d("20"), d("10"), d("10")]
        );
        assert_eq!(abroad[0].price, d("120"));
        assert_eq!(abroad[0].list_price, Some(d("240")));
        assert_eq!(abroad[0].regulation_price, None);
        // 119 × 110 / 107 at fifteen significant digits.
        assert_eq!(abroad[1].price, d("122.336448598131"));
    }

    #[test]
    fn a_rule_applies_on_the_days_of_the_shop_it_names() {
        let mut s: Settings =
            serde_json::from_str(include_str!("../../../../fixtures/demo-settings.json")).unwrap();
        let standard = s.taxes.iter_mut().find(|t| t.id == "standard").unwrap();
        standard.rules = serde_json::from_value(json!([
            {"id":"summer","country":"DE","rate":16.0,"activeFrom":"2030-07-01","activeUntil":"2030-12-31"}
        ]))
        .unwrap();
        let rate = |today: &str| {
            super::tax_products(&[product(19., json!({}))], &selection("DE"), &s, day(today))
                .unwrap()[0]
                .tax_rate
        };
        assert_eq!(rate("2030-06-30"), d("19"));
        assert_eq!(rate("2030-07-01"), d("16"));
        assert_eq!(rate("2030-12-31"), d("16"));
        assert_eq!(rate("2031-01-01"), d("19"));
    }

    #[test]
    fn two_places_are_taxed_alike_unless_a_rate_or_a_condition_tells_them_apart() {
        let mut s: Settings =
            serde_json::from_str(include_str!("../../../../fixtures/demo-settings.json")).unwrap();
        let at = |country: &str, postal: &str| {
            let mut c = selection(country);
            c.address = serde_json::from_value(json!({"name":"Ada","street":"Weg 1","postalCode":postal,"city":"C","country":country})).unwrap();
            c
        };
        let alike = |s: &Settings, a: &CheckoutSelection, b: &CheckoutSelection| {
            super::taxed_alike(a, b, s, day("2030-01-01")).unwrap()
        };
        let berlin = at("DE", "10115");
        assert!(alike(&s, &berlin, &at("DE", "80331")));
        assert!(alike(&s, &berlin, &selection("DE")));
        assert!(!alike(&s, &berlin, &at("AT", "1010")));
        let standard = s.taxes.iter_mut().find(|t| t.id == "standard").unwrap();
        standard.rules = serde_json::from_value(json!([
            {"id":"island","country":"DE","rate":0.0,"postalPrefixes":["27498"]}
        ]))
        .unwrap();
        assert!(!alike(&s, &berlin, &at("DE", "27498")));
        assert!(alike(&s, &berlin, &at("DE", "80331")));
        // What a condition says about another place is known with the cart only.
        s.taxes[0].rules[0].condition = Some(json!({"field":"goodsCount"}));
        assert!(!alike(&s, &berlin, &at("DE", "80331")));
        assert!(alike(&s, &berlin, &berlin.clone()));
    }

    #[test]
    fn an_unsupported_country_or_unknown_tax_class_is_refused() {
        let s: Settings =
            serde_json::from_str(include_str!("../../../../fixtures/demo-settings.json")).unwrap();
        assert!(tax_products(&[product(19., json!({}))], &selection("IT"), &s).is_err());
        assert!(
            tax_products(
                &[product(19., json!({"taxClassId":"luxury"}))],
                &selection("DE"),
                &s
            )
            .is_err()
        );
        assert!(tax_products(&[], &selection("DE"), &s).is_ok_and(|ps| ps.is_empty()));
    }
}
