//! What a client may send as cart lines: at most 100 distinct products, each once, in a sane quantity, and never a price.
use serde_json::{Value, json};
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

/// The cart with more lines in it: more of a product it holds, or a new line. An offer that is added again as it is sold
/// now takes the place of the one from before, with its time and version.
pub fn add(stored: &[Item], added: Vec<Item>) -> Result<Vec<Item>> {
    let mut lines = stored.to_vec();
    for new in added {
        let same = lines.iter_mut().find(|line| {
            line.id == new.id
                && match (&line.offer, &new.offer) {
                    (None, None) => true,
                    (Some(a), Some(b)) => a.line_id == b.line_id,
                    _ => false,
                }
        });
        match same {
            Some(line) if line.offer == new.offer => {
                line.quantity = line
                    .quantity
                    .checked_add(new.quantity)
                    .ok_or(bad("Quantity overflow"))?;
            }
            Some(line) => *line = new,
            None => lines.push(new),
        }
    }
    Ok(lines)
}

/// The published line a cart line is bought as, for the tools of a cashier: the shop compares every part of it with the
/// version on sale.
pub fn offer_schema() -> Value {
    let text = json!({"type": "string", "minLength": 1, "maxLength": 200});
    let time = json!({"type": "integer"});
    let kind = |fields: Value| json!({"type": "object", "properties": fields, "required": ["kind"], "additionalProperties": false});
    json!({
        "type": "object",
        "description": "A line of a published offer exactly as the shop publishes it. All lines of an offer are added together.",
        "properties": {
            "lineId": text,
            "offerId": text,
            "offerVersion": {"type": "integer", "minimum": 1},
            "subject": {
                "type": "object",
                "properties": {"tenant": text, "source": text, "resourceType": text, "id": text, "version": text},
                "required": ["tenant", "source", "resourceType", "id", "version"],
                "additionalProperties": false
            },
            "commitment": kind(json!({"kind": text, "code": text})),
            "charge": kind(json!({"kind": text, "period": text, "timing": text, "unit": text, "included": {"type": "integer", "minimum": 0}, "schedule": text})),
            "term": {
                "type": "object",
                "properties": {"startEpochSecs": time, "endEpochSecs": time},
                "required": ["startEpochSecs", "endEpochSecs"],
                "additionalProperties": false
            }
        },
        "required": ["lineId", "offerId", "offerVersion", "subject", "commitment", "charge"],
        "additionalProperties": false
    })
}

#[cfg(test)]
mod tests {
    use super::{add, keep_offers, offer_schema, read, refuse_price, validate};
    use serde_json::{Value, json};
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

    fn stated(line: &str, version: u32) -> Value {
        json!({
            "lineId": line, "offerId": "offer:pass", "offerVersion": version,
            "subject": {"tenant": "t", "source": "orders", "resourceType": "entitlement", "id": "pass", "version": "1"},
            "commitment": {"kind": "grant_access"}, "charge": {"kind": "once"}
        })
    }

    #[test]
    fn an_offer_added_again_takes_the_place_of_the_one_before() {
        let line = |version, quantity| Item {
            offer: Some(serde_json::from_value(stated("access", version)).unwrap()),
            ..item("a", quantity)
        };
        let stored = [item("a", 1), line(1, 1)];
        let more = add(&stored, vec![item("a", 2), line(1, 1), item("b", 1)]).unwrap();
        let quantities: Vec<_> = more.iter().map(|l| (l.id.as_str(), l.quantity)).collect();
        assert_eq!(quantities, [("a", 3), ("a", 2), ("b", 1)]);
        let newer = add(&stored, vec![line(2, 1)]).unwrap();
        assert_eq!(newer.len(), 2);
        assert_eq!((newer[1].quantity, &newer[1].offer), (1, &line(2, 1).offer));
        assert!(add(&[item("a", u32::MAX)], vec![item("a", 1)]).is_err());
    }

    #[test]
    fn the_schema_of_an_offer_names_every_field_a_line_can_state() {
        let mut full = stated("access", 1);
        full["term"] = json!({"startEpochSecs": 1, "endEpochSecs": 2});
        let schema = offer_schema();
        let named = |at: &str, value: &Value| {
            for name in value.as_object().unwrap().keys() {
                assert!(
                    schema.pointer(&format!("{at}/properties/{name}")).is_some(),
                    "{at} {name}"
                );
            }
        };
        named("", &full);
        for part in ["subject", "commitment", "charge", "term"] {
            named(&format!("/properties/{part}"), &full[part]);
        }
    }

    #[test]
    fn a_changed_quantity_keeps_the_offer_of_its_line() {
        let offer = |line: &str| serde_json::from_value(stated(line, 2)).unwrap();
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
