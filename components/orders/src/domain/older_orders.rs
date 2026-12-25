//! What an order says about its offers that was placed before its lines stated time and price rule: its deliveries kept the purchased lines, and nothing is guessed that they do not say.
use super::sold_parts::{DeliveryDays, OfferPart, OfferTerms, needed_at};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use veyndo_core::Result;
use veyndo_core::document::{lenient, lenient_list, merge, view};
use veyndo_core::document_slot::field;
use veyndo_pricing::offer::OfferLineRef;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Placed {
    #[serde(deserialize_with = "lenient")]
    cart: PlacedCart,
    #[serde(deserialize_with = "lenient_list")]
    deliveries: Vec<Parcel>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PlacedCart {
    #[serde(deserialize_with = "lenient_list")]
    line_items: Vec<PlacedLine>,
    #[serde(deserialize_with = "lenient")]
    time_zone: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PlacedLine {
    id: Value,
    quantity: Value,
    #[serde(deserialize_with = "lenient")]
    offer: Option<StatedPart>,
}

/// The part a line of an order names. Without `charge` the order is older than the terms of its lines.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct StatedPart {
    line_id: String,
    offer_id: String,
    #[serde(deserialize_with = "lenient")]
    charge: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Parcel {
    #[serde(deserialize_with = "lenient_list")]
    positions: Vec<Position>,
    #[serde(deserialize_with = "lenient")]
    delivery_date: CountedDay,
}

/// The first day the shop counted for a delivery when the order was placed.
#[derive(Deserialize, Default)]
#[serde(default)]
struct CountedDay {
    earliest: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Position {
    id: Value,
    quantity: Value,
    #[serde(deserialize_with = "lenient")]
    offer: Option<OfferLineRef>,
}

/// A line with the part of an offer it stands for.
#[derive(Serialize)]
struct OfferedLine<'a> {
    offer: OfferPart<'a>,
}

/// The days of a delivery.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DatedDelivery {
    delivery_date: DeliveryDays,
}

/// The purchased lines of the offers in an order whose lines do not say their terms; none for any other order. The main release
/// named an offer with the delivered positions only, so none of its lines names one.
pub fn unstated(order: &Value) -> Vec<OfferLineRef> {
    let order: Placed = view(order);
    let lines = &order.cart.line_items;
    let without_terms = |line: &PlacedLine| {
        line.offer
            .as_ref()
            .is_some_and(|part| part.charge.is_none())
    };
    if !lines.iter().any(without_terms) && lines.iter().any(|line| line.offer.is_some()) {
        return Vec::new();
    }
    let positions = order
        .deliveries
        .into_iter()
        .flat_map(|parcel| parcel.positions);
    positions.filter_map(|position| position.offer).collect()
}

/// The one delivered position that is a line of the main release: of the same product in the same quantity. Where several fit
/// or none, nothing says which part of an offer the line was.
fn delivered<'a>(line: &PlacedLine, positions: &'a [Position]) -> Option<&'a OfferLineRef> {
    let mut fitting = (positions.iter()).filter(|p| p.id == line.id && p.quantity == line.quantity);
    let only = fitting.next().filter(|_| fitting.next().is_none())?;
    only.offer.as_ref()
}

/// Lets an older order say what an order says today: the booked time and the price rule of its lines, and as the day of a
/// delivery the start of the booked time instead of one counted from the day it was placed, unless that one is later. Its
/// deliveries stay as they are; for its buyer those that nothing travels in are left out.
pub fn state(
    order: &mut Value,
    sold: &[OfferLineRef],
    terms: &OfferTerms,
    for_buyer: bool,
) -> Result<()> {
    let sold: Vec<&OfferLineRef> = sold.iter().collect();
    let placed: Placed = view(order);
    let zone = placed.cart.time_zone.and_then(|zone| zone.parse().ok());
    let zone = zone.unwrap_or(chrono_tz::Tz::UTC);
    let positions: Vec<Position> = (placed.deliveries.into_iter())
        .flat_map(|parcel| parcel.positions)
        .collect();
    let unnamed = !placed
        .cart
        .line_items
        .iter()
        .any(|line| line.offer.is_some());
    let lines = field(field(order, "cart")?, "lineItems")?.as_array_mut();
    for line in lines.into_iter().flatten() {
        let placed: PlacedLine = view(line);
        let Some(part) = &placed.offer else {
            if let Some(bought) = delivered(&placed, &positions).filter(|_| unnamed) {
                let offer = OfferPart::of(bought, &sold, terms);
                merge(line, OfferedLine { offer })?;
            }
            continue;
        };
        let bought = (sold.iter())
            .find(|offer| offer.line_id == part.line_id && offer.offer_id == part.offer_id);
        if let Some(offer) = bought.filter(|_| part.charge.is_none()) {
            let offer = OfferPart::of(offer, &sold, terms);
            merge(field(line, "offer")?, offer)?;
        }
    }
    let Some(deliveries) = field(order, "deliveries")?.as_array_mut() else {
        return Ok(());
    };
    if for_buyer {
        for delivery in &mut *deliveries {
            if let Some(positions) = field(delivery, "positions")?.as_array_mut() {
                positions.retain(|position| {
                    let offer = view::<Position>(position).offer;
                    offer.is_none_or(|offer| offer.commitment.travels())
                });
            }
        }
        deliveries.retain(|delivery| !view::<Parcel>(delivery).positions.is_empty());
    }
    for delivery in deliveries {
        let parcel: Parcel = view(delivery);
        // What was put into one parcel with goods for no time at all left with them.
        let starts: Option<Vec<i64>> = (parcel.positions.iter())
            .filter(|position| travels_or_waits(position, &sold))
            .map(|position| needed_at(position.offer.as_ref()?, &sold))
            .collect();
        let first = starts.and_then(|starts| starts.into_iter().min());
        let booked = first.and_then(|start| DeliveryDays::booked(start, zone));
        if let Some(delivery_date) =
            booked.filter(|day| parcel.delivery_date.earliest <= day.earliest)
        {
            merge(delivery, DatedDelivery { delivery_date })?;
        }
    }
    Ok(())
}

/// Whether a position says when its parcel is needed: goods, and what a time is booked for. Access and usage say nothing.
fn travels_or_waits(position: &Position, sold: &[&OfferLineRef]) -> bool {
    (position.offer.as_ref())
        .is_none_or(|offer| offer.commitment.travels() || needed_at(offer, sold).is_some())
}

#[cfg(test)]
mod tests {
    use super::super::sold_parts::UsageRule;
    use super::*;
    use serde_json::json;

    /// Wednesday, 30 December 2026, eight in the morning in Berlin, for twelve hours.
    const START: i64 = 1_798_614_000;

    fn line(id: &str, commitment: Value, charge: Value, booked: bool) -> Value {
        let mut offer = json!({"lineId":format!("{id}-line"),"offerId":"offer:day@1","offerVersion":1,"commitment":commitment,"charge":charge,
            "subject":{"tenant":"hall","source":"inventory","resourceType":"window","id":"alloc:1","version":"1"}});
        if booked {
            offer["term"] = json!({"startEpochSecs":START,"endEpochSecs":START + 43_200});
        }
        json!({"id":id,"quantity":1,"offer":offer})
    }

    fn day_of_filming(positions: &[Value]) -> Value {
        let named = |line: &Value| json!({"id":line["id"],"label":"A day","offer":{"lineId":line["offer"]["lineId"],"offerId":"offer:day@1","offerVersion":1,"name":"A day"}});
        json!({"cart":{"lineItems":positions.iter().map(named).collect::<Vec<_>>()},
            "deliveries":[{"state":"open","positions":positions,"deliveryDate":{"earliest":"2026-12-25","latest":"2026-12-25","basis":"calendar-days"}}]})
    }

    fn day() -> [Value; 4] {
        let once = || json!({"kind":"once"});
        [
            line("room", json!({"kind":"reserve_window"}), once(), true),
            line("camera", json!({"kind":"loan_and_return"}), once(), true),
            line(
                "light",
                json!({"kind":"custom","code":"provide_service"}),
                once(),
                false,
            ),
            line(
                "power",
                json!({"kind":"process_usage"}),
                json!({"kind":"metered","unit":"kWh","included":0,"timing":"arrears"}),
                false,
            ),
        ]
    }

    fn read(order: &Value, for_buyer: bool) -> Value {
        let mut order = order.clone();
        let sold = unstated(&order);
        let tariff = serde_json::from_value(json!({"unit":"kWh","minorPerUnit":42})).unwrap();
        let mut terms = OfferTerms::default();
        let part = ("offer:day@1".to_owned(), "power-line".to_owned());
        let rule = UsageRule {
            tariff,
            period: None,
        };
        terms.usage.insert(part, rule);
        state(&mut order, &sold, &terms, for_buyer).unwrap();
        order
    }

    #[test]
    fn an_older_order_says_time_and_price_rule_from_what_it_kept() {
        let order = read(&day_of_filming(&day()), true);
        let offer = |at: usize| &order["cart"]["lineItems"][at]["offer"];
        for booked in 0..3 {
            assert_eq!(offer(booked)["time"]["startsAt"], START, "{booked}");
            assert_eq!(offer(booked)["name"], "A day");
        }
        assert_eq!(offer(3)["charge"], "usage");
        assert_eq!(offer(3)["tariff"]["minorPerUnit"], 42);
        assert_eq!(offer(3)["time"], Value::Null);
        // Only the camera travels, for the day it is hired on.
        let positions = order["deliveries"][0]["positions"].as_array().unwrap();
        assert!(positions.len() == 1 && positions[0]["id"] == "camera");
        assert_eq!(
            order["deliveries"][0]["deliveryDate"],
            json!({"earliest":"2026-12-30","latest":"2026-12-30","basis":"booked-start","startsAt":START})
        );
    }

    #[test]
    fn a_buyer_waits_for_no_parcel_when_nothing_travels_and_the_merchant_keeps_the_step() {
        let [room, _, light, power] = day();
        let placed = day_of_filming(&[room, light, power]);
        assert_eq!(read(&placed, true)["deliveries"], json!([]));
        let kept = read(&placed, false);
        assert_eq!(
            kept["deliveries"][0]["positions"],
            placed["deliveries"][0]["positions"]
        );
        assert_eq!(kept["deliveries"][0]["deliveryDate"]["startsAt"], START);
    }

    /// The main release kept the offer with the positions of the one delivery only; its lines name product and quantity.
    fn day_of_the_main_release(positions: &[Value]) -> Value {
        let mut order = day_of_filming(positions);
        let named = |position: &Value| json!({"id":position["id"],"referencedId":position["id"],"label":"A day","quantity":position["quantity"]});
        order["cart"]["lineItems"] = positions.iter().map(named).collect();
        order
    }

    #[test]
    fn an_order_of_the_main_release_is_completed_from_its_delivery() {
        let placed = day_of_the_main_release(&day());
        let order = read(&placed, true);
        let offer = |at: usize| &order["cart"]["lineItems"][at]["offer"];
        assert_eq!(
            offer(0),
            &json!({"lineId":"room-line","offerId":"offer:day@1","offerVersion":1,"charge":"once",
                "time":{"startsAt":START,"endsAt":START + 43_200,"reserved":true}})
        );
        assert_eq!(offer(2)["time"]["startsAt"], START);
        assert_eq!(offer(3)["tariff"]["minorPerUnit"], 42);
        let positions = order["deliveries"][0]["positions"].as_array().unwrap();
        assert!(positions.len() == 1 && positions[0]["id"] == "camera");
        assert_eq!(order["deliveries"][0]["deliveryDate"]["startsAt"], START);
        // The merchant keeps every position there is to handle.
        let kept = read(&placed, false);
        assert_eq!(kept["cart"], order["cart"]);
        assert_eq!(
            kept["deliveries"][0]["positions"],
            placed["deliveries"][0]["positions"]
        );
    }

    #[test]
    fn a_line_that_fits_no_position_or_several_is_left_alone() {
        let [_, camera, ..] = day();
        let loose = json!({"id":"camera","quantity":1});
        let mut more = loose.clone();
        more["quantity"] = json!(2);
        let offered = |positions: &[Value]| {
            let order = read(&day_of_the_main_release(positions), true);
            let lines = order["cart"]["lineItems"].as_array().unwrap().iter();
            lines
                .map(|line| line["offer"].is_object())
                .collect::<Vec<_>>()
        };
        assert_eq!(offered(&[camera.clone(), more.clone()]), [true, false]);
        assert_eq!(offered(&[camera.clone(), loose]), [false, false]);
        // A delivery that was split says how much is in each parcel, not what the line was.
        let mut split = day_of_the_main_release(&[more]);
        split["deliveries"][0]["positions"] = json!([camera]);
        let line = |order: &Value| order["cart"]["lineItems"][0]["offer"].clone();
        assert_eq!(line(&read(&split, true)), Value::Null);
        // An order of today says the terms of every part and nothing of what was sold on its own.
        let mut today = day_of_the_main_release(&[camera]);
        let once = json!({"lineId":"camera-line","offerId":"offer:day@1","charge":"once"});
        today["cart"]["lineItems"] =
            json!([{"id":"camera","quantity":2},{"id":"camera","quantity":1,"offer":once}]);
        assert!(unstated(&today).is_empty());
    }

    #[test]
    fn an_older_order_keeps_a_day_that_its_goods_cannot_be_there_before() {
        let [_, camera, ..] = day();
        let mut placed = day_of_filming(&[camera]);
        let late = json!({"earliest":"2026-12-31","latest":"2027-01-02","basis":"calendar-days"});
        placed["deliveries"][0]["deliveryDate"] = late.clone();
        assert_eq!(read(&placed, true)["deliveries"][0]["deliveryDate"], late);
    }

    #[test]
    fn goods_for_no_time_keep_the_day_their_parcel_was_promised_for() {
        let [_, camera, ..] = day();
        let placed = day_of_filming(&[camera, json!({"id":"mug","quantity":1})]);
        let order = read(&placed, true);
        assert_eq!(
            order["deliveries"][0]["deliveryDate"],
            placed["deliveries"][0]["deliveryDate"]
        );
        // An order that states its terms, and one without offers, are not read again.
        assert!(unstated(&order).is_empty());
        assert!(unstated(&json!({"cart":{"lineItems":[{"id":"mug"}]}})).is_empty());
        assert!(unstated(&json!(null)).is_empty());
    }
}
