//! Which lines of a cart travel to the buyer, which of them together and by when, and which address counts when none does.
use super::quote_view::digital;
use std::collections::BTreeMap;
use veyndo_orders::domain::sold_parts::needed_at;
use veyndo_pricing::cart::Item;
use veyndo_pricing::catalog::Product;
use veyndo_pricing::offer::OfferLineRef;
use veyndo_shop::types::cart::{Cart, selection};
use veyndo_shop::types::settings::CheckoutSelection;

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

/// The selection by the address of the invoice. It decides alone over a purchase of which nothing travels, because it is the
/// one address the buyer then confirms; it takes the place of an address for a delivery, and who has none gets none. None
/// where the selection counts as it was made: at a till, where the buyer stands in the shop, before the buyer named an address
/// for the invoice, and when the shop does not sell to its country.
pub fn undelivered(cart: &Cart, countries: &[String]) -> Option<CheckoutSelection> {
    let mut chosen = selection(cart);
    let invoiced = chosen.billing_address.clone()?;
    if cart.pos_actor.is_some() || !countries.contains(&invoiced.country) {
        return None;
    }
    chosen.country.clone_from(&invoiced.country);
    if chosen.address.is_some() {
        chosen
            .shipping_address_id
            .clone_from(&chosen.billing_address_id);
        chosen.address = Some(invoiced);
    }
    Some(chosen)
}

/// The selection by the address of the invoice for a cart it decides alone over.
fn decided(cart: &Cart, products: &[Product], countries: &[String]) -> Option<CheckoutSelection> {
    let travels = requires_shipping(&cart.items, products);
    (!travels).then(|| undelivered(cart, countries)).flatten()
}

/// The selection a cart is priced, paid and ordered by: when nothing travels, the one by the address of the invoice. An address
/// for a delivery that was chosen before waits for goods that may follow, until the buyer saves the checkout; then the address
/// that counts takes its place in the cart. The address book keeps both.
pub fn counted(cart: &Cart, products: &[Product], countries: &[String]) -> CheckoutSelection {
    decided(cart, products, countries).unwrap_or_else(|| selection(cart))
}

/// Where a purchase of which nothing travels is taxed: at the address of the invoice even if the buyer has none for a delivery,
/// because a region or a postal code can have a rate of its own.
pub fn invoiced(mut undelivered: CheckoutSelection) -> CheckoutSelection {
    if undelivered.address.is_none() {
        undelivered.address.clone_from(&undelivered.billing_address);
    }
    undelivered
}

/// Where a cart is taxed, by the selection that counts for it.
pub fn taxed(cart: &Cart, products: &[Product], countries: &[String]) -> CheckoutSelection {
    decided(cart, products, countries).map_or_else(|| selection(cart), invoiced)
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
    fn one_address_counts_when_nothing_travels() {
        let address = |street: &str, country: &str| json!({"name":"Ada","street":street,"postalCode":"1","city":"C","country":country});
        let (home, vienna) = (address("Weg 1", "DE"), address("Ring 1", "AT"));
        let countries = ["DE", "AT"].map(String::from);
        // The address that counts, with its country and its entry in the address book.
        let counts = |items: &[Item], till: bool, billing: &Value, delivery: &Value| {
            let cart: Cart = serde_json::from_value(json!({"items":items,"group":"consumer","session":"s",
                "pos_actor":till.then_some("cashier"),"checkout":{"country":"AT","shippingMethodId":"standard",
                "address":delivery,"shippingAddressId":"away","billingAddress":billing,"billingAddressId":"home"}}))
            .unwrap();
            let one = counted(&cart, &[], &countries);
            let street = one.address.map(|address| address.street);
            (one.country, street, one.shipping_address_id.unwrap())
        };
        let said = |country: &str, street: Option<&str>, entry: &str| {
            (country.into(), street.map(String::from), entry.into())
        };
        let room = [line("room", "day", "reserve_window", Some(MORNING))];
        let invoice = said("DE", Some("Weg 1"), "home");
        let delivery = said("AT", Some("Ring 1"), "away");
        assert_eq!(counts(&room, false, &home, &vienna), invoice);
        // Half an address or one in a country nobody sells to stops nothing once it no longer counts.
        for hidden in [address("", "AT"), address("Main Street 1", "US")] {
            assert_eq!(counts(&room, false, &home, &hidden), invoice);
        }
        // Goods go where they were sent, and a till sells where it stands.
        assert_eq!(counts(&[sold("mug")], false, &home, &vienna), delivery);
        assert_eq!(counts(&[], false, &home, &vienna), delivery);
        assert_eq!(counts(&room, true, &home, &vienna), delivery);
        // Without an invoice address the shop can sell to, the choice stays.
        assert_eq!(counts(&room, false, &Value::Null, &vienna), delivery);
        assert_eq!(
            counts(&room, false, &address("Main Street 1", "US"), &vienna),
            delivery
        );
        let nowhere = &Value::Null;
        assert_eq!(counts(&room, false, nowhere, nowhere).0, "AT");
        // The country of the invoice counts without a delivery address too, and the order gets none.
        assert_eq!(
            counts(&room, false, &home, nowhere),
            said("DE", None, "away")
        );
        assert_eq!(
            counts(&[sold("mug")], false, &home, nowhere),
            said("AT", None, "away")
        );
        assert_eq!(
            counts(&room, true, &home, nowhere),
            said("AT", None, "away")
        );
    }

    #[test]
    fn a_region_taxes_what_does_not_travel_by_the_address_of_the_invoice() {
        let cart = |items: Vec<Item>, delivery: Value| -> Cart {
            serde_json::from_value(json!({"items":items,"group":"consumer","session":"s","checkout":{"country":"DE",
                "shippingMethodId":"pickup","address":delivery,"billingAddress":{"name":"Ada","street":"Main 1",
                "postalCode":"10001","city":"NY","country":"US","countryStateId":"US-NY"}}}))
            .unwrap()
        };
        let at = |cart: Cart| {
            let place = taxed(&cart, &[], &["DE", "US"].map(String::from));
            let region = place.address.map(|address| address.country_state_id);
            (place.country, region)
        };
        let room = || vec![line("room", "day", "reserve_window", Some(MORNING))];
        let berlin =
            json!({"name":"Ada","street":"Weg 1","postalCode":"1","city":"B","country":"DE"});
        let york = ("US".into(), Some("US-NY".into()));
        assert_eq!(at(cart(room(), Value::Null)), york);
        assert_eq!(at(cart(room(), berlin.clone())), york);
        // Goods are taxed where they go, and by the country alone while nobody said where.
        assert_eq!(
            at(cart(vec![sold("mug")], berlin)),
            ("DE".into(), Some(String::new()))
        );
        assert_eq!(
            at(cart(vec![sold("mug")], Value::Null)),
            ("DE".into(), None)
        );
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
