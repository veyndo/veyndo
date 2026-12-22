//! What a client may send as cart lines: at most 100 distinct products, each once, in a sane quantity, and never a price.
use serde_json::Value;
use std::collections::HashSet;
use veyndo_core::{Result, bad};
use veyndo_pricing::domain::cart::Item;

pub fn validate(items: &[Item]) -> Result<()> {
    if items.len() > 100 {
        return Err(bad("Maximum 100 distinct items"));
    }
    let mut seen = HashSet::new();
    for i in items {
        let key = (i.id.as_str(), i.offer.as_ref().map(|o| o.line_id.as_str()));
        if i.quantity == 0 || i.quantity > 10000 || !seen.insert(key) {
            return Err(bad(
                "Items must have unique IDs and quantities from 1 to 10000",
            ));
        }
    }
    Ok(())
}

/// Words that name money in a field, whatever its spelling.
const MONEY: [&str; 7] = [
    "price", "minor", "amount", "tax", "discount", "currency", "cost",
];

/// Refuses a cart line that states a price: the shop calculates it, and a client that believes otherwise must learn it.
pub fn refuse_price(line: &Value) -> Result<()> {
    let stated = line.as_object().into_iter().flatten().find(|(name, _)| {
        let name: String = name
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase();
        MONEY.iter().any(|word| name.contains(word))
    });
    match stated {
        None => Ok(()),
        Some((name, _)) => Err(bad(format!(
            "A cart line cannot state '{name}'; the shop calculates the price"
        ))),
    }
}

/// The lines a client sent for a whole cart.
pub fn read(lines: &Value) -> Result<Vec<Item>> {
    for line in lines.as_array().into_iter().flatten() {
        refuse_price(line)?;
    }
    serde_json::from_value(lines.clone()).map_err(|e| bad(e.to_string()))
}

/// The sent lines with the offers they were added with. A client that only changes a quantity names product and quantity;
/// where the cart holds that product under one offer, the line stays that offer.
pub fn keep_offers(stored: &[Item], mut lines: Vec<Item>) -> Vec<Item> {
    for line in lines.iter_mut().filter(|line| line.offer.is_none()) {
        let mut same = stored.iter().filter(|item| item.id == line.id);
        if let (Some(item), None) = (same.next(), same.next()) {
            line.offer.clone_from(&item.offer);
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::{keep_offers, read, refuse_price, validate};
    use serde_json::json;
    use veyndo_pricing::domain::cart::Item;

    fn item(id: &str, quantity: u32) -> Item {
        Item {
            id: id.into(),
            quantity,
            offer: None,
        }
    }

    #[test]
    fn a_line_never_states_a_price() {
        for name in [
            "price",
            "unitPrice",
            "unit_price",
            "price_minor",
            "unitMinor",
            "TAX-RATE",
            "total_amount",
            "currency",
        ] {
            let mut line = json!({"id": "a", "quantity": 1});
            assert!(refuse_price(&line).is_ok());
            line[name] = json!(1);
            assert!(refuse_price(&line).unwrap_err().1.contains(name));
            assert!(read(&json!([line])).is_err(), "{name}");
        }
        assert_eq!(read(&json!([{"id": "a", "quantity": 2}])).unwrap().len(), 1);
    }

    #[test]
    fn a_changed_quantity_keeps_the_offer_of_its_line() {
        let offer = |line: &str| {
            serde_json::from_value(json!({
                "lineId": line, "offerId": "offer:pass", "offerVersion": 2,
                "subject": {"tenant": "t", "source": "orders", "resourceType": "entitlement", "id": "pass", "version": "1"},
                "commitment": {"kind": "grant_access"}, "charge": {"kind": "once"}
            }))
            .unwrap()
        };
        let mut stored = vec![item("a", 1), item("b", 1)];
        stored[0].offer = Some(offer("access"));
        let lines = keep_offers(&stored, vec![item("a", 3), item("b", 1), item("c", 1)]);
        assert_eq!(lines[0].quantity, 3);
        assert_eq!(lines[0].offer, stored[0].offer);
        assert!(lines[1].offer.is_none() && lines[2].offer.is_none());
        // The same product under two offers leaves open which one is meant.
        stored[1] = item("a", 1);
        stored[1].offer = Some(offer("other"));
        assert!(keep_offers(&stored, vec![item("a", 3)])[0].offer.is_none());
    }

    #[test]
    fn lines_are_unique_bounded_and_at_most_a_hundred() {
        assert!(validate(&[]).is_ok());
        assert!(validate(&[item("a", 1), item("b", 10000)]).is_ok());
        assert!(validate(&[item("a", 0)]).is_err());
        assert!(validate(&[item("a", 10001)]).is_err());
        assert!(validate(&[item("a", 1), item("a", 2)]).is_err());
        let many = |n: usize| {
            (0..n)
                .map(|i| item(&format!("p{i}"), 1))
                .collect::<Vec<_>>()
        };
        assert!(validate(&many(100)).is_ok());
        assert!(validate(&many(101)).is_err());
    }
}
