//! Which lines of a cart travel to the buyer, and which of them together and by when.
use super::quote_view::digital;
use std::collections::BTreeMap;
use veyndo_orders::domain::sold_parts::needed_at;
use veyndo_pricing::cart::Item;
use veyndo_pricing::catalog::Product;
use veyndo_pricing::offer::OfferLineRef;

/// Goods that leave the shop together, because they are promised for the same time.
#[derive(Debug)]
pub struct Journey<'a> {
    /// When the booked time begins they are needed for; none for goods that leave as soon as the shop can send them.
    pub starts_at: Option<i64>,
    pub items: Vec<&'a Item>,
}

/// Whether a line is something that changes hands. Access, a booked place, usage, services and digital products are not.
fn travels(item: &Item, products: &[Product]) -> bool {
    let promised = (item.offer.as_ref()).is_none_or(|offer| offer.commitment.travels());
    promised
        && !products
            .iter()
            .any(|p| p.id == item.id && digital(&p.extra))
}

/// Whether the buyer has to say how the cart reaches them. An empty one can still get goods.
pub fn requires_shipping(items: &[Item], products: &[Product]) -> bool {
    items.is_empty() || items.iter().any(|item| travels(item, products))
}

/// The goods of a cart by the time they are promised for: first what leaves as soon as it can, then by booked start.
pub fn journeys<'a>(items: &'a [Item], products: &[Product]) -> Vec<Journey<'a>> {
    let sold: Vec<&OfferLineRef> = items
        .iter()
        .filter_map(|item| item.offer.as_ref())
        .collect();
    let mut by_start: BTreeMap<Option<i64>, Vec<&Item>> = BTreeMap::new();
    for item in items.iter().filter(|item| travels(item, products)) {
        let start = (item.offer.as_ref()).and_then(|offer| needed_at(offer, &sold));
        by_start.entry(start).or_default().push(item);
    }
    (by_start.into_iter())
        .map(|(starts_at, items)| Journey { starts_at, items })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const MORNING: i64 = 1_818_054_000;
    const DAY: i64 = 86_400;

    fn line(id: &str, offer: &str, commitment: &str, start: Option<i64>) -> Item {
        let commitment = match commitment {
            "provide_service" => json!({"kind":"custom","code":commitment}),
            kind => json!({ "kind": kind }),
        };
        let term = start.map(|start| json!({"startEpochSecs":start,"endEpochSecs":start + DAY}));
        serde_json::from_value(json!({"id":id,"quantity":1,"offer":{"lineId":id,"offerId":offer,"offerVersion":1,
            "subject":{"tenant":"hall","source":"inventory","resourceType":"window","id":id,"version":"1"},
            "commitment":commitment,"charge":{"kind":"once"},"term":term}}))
        .unwrap()
    }

    fn sold(id: &str) -> Item {
        serde_json::from_value(json!({"id":id,"quantity":1})).unwrap()
    }

    fn product(id: &str, extra: Value) -> Product {
        serde_json::from_value(json!({"extra":extra,"id":id,"name":id,"category":"","description":"",
            "price":1,"tax_rate":19,"stock":1,"revision":1,"list_price":null,"regulation_price":null,
            "reference_price":null,"advanced_prices":[],"min_purchase":1,"purchase_steps":1,
            "max_purchase":null,"parent_id":null,"options":{},"media":[],"properties":{},"delivery_days":1}))
        .unwrap()
    }

    fn plan(items: &[Item], products: &[Product]) -> Vec<(Option<i64>, Vec<String>)> {
        (journeys(items, products).iter())
            .map(|journey| {
                let ids = journey.items.iter().map(|item| item.id.clone()).collect();
                (journey.starts_at, ids)
            })
            .collect()
    }

    #[test]
    fn what_is_booked_metered_granted_or_done_never_travels() {
        let stays = [
            line("room", "day", "reserve_window", Some(MORNING)),
            line("light", "day", "provide_service", None),
            line("power", "day", "process_usage", None),
            line("films", "day", "grant_access", None),
            sold("ebook"),
        ];
        let products = [product("ebook", json!({"digital":true}))];
        assert!(!requires_shipping(&stays, &products));
        assert!(journeys(&stays, &products).is_empty());
        // Nobody knows yet what an empty cart will hold.
        assert!(requires_shipping(&[], &[]));
        assert!(requires_shipping(
            &[stays[0].clone(), sold("mug")],
            &products
        ));
    }

    #[test]
    fn hired_goods_are_needed_when_their_time_begins_and_so_is_what_is_sold_with_them() {
        let items = [
            line("beans", "party", "deliver", None),
            line("machine", "party", "loan_and_return", Some(MORNING)),
            line("later", "other", "loan_and_return", Some(MORNING + DAY)),
            line("box", "plan", "deliver", None),
            sold("mug"),
        ];
        let named = |ids: &[&str]| ids.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(
            plan(&items, &[]),
            [
                (None, named(&["box", "mug"])),
                (Some(MORNING), named(&["beans", "machine"])),
                (Some(MORNING + DAY), named(&["later"])),
            ]
        );
    }
}
