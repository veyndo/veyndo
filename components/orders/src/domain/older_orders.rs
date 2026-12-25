//! What an order says about its offers that was placed before its lines stated time and price rule: its deliveries kept the purchased lines, and nothing else is guessed.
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
#[serde(default)]
struct Parcel {
    #[serde(deserialize_with = "lenient_list")]
    positions: Vec<Position>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Position {
    #[serde(deserialize_with = "lenient")]
    offer: Option<OfferLineRef>,
}

/// The days of a delivery.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DatedDelivery {
    delivery_date: DeliveryDays,
}

/// The purchased lines of the offers in an order whose lines do not say their terms; none for any other order.
pub fn unstated(order: &Value) -> Vec<OfferLineRef> {
    let order: Placed = view(order);
    let older = |line: &PlacedLine| {
        line.offer
            .as_ref()
            .is_some_and(|part| part.charge.is_none())
    };
    if !order.cart.line_items.iter().any(older) {
        return Vec::new();
    }
    let positions = order
        .deliveries
        .into_iter()
        .flat_map(|parcel| parcel.positions);
    positions.filter_map(|position| position.offer).collect()
}

/// Lets an older order say what an order says today: the booked time and the price rule of its lines, and as the day of a
/// delivery the start of the booked time instead of one counted from the day it was placed. Its deliveries stay as they are;
/// for its buyer those that nothing travels in are left out.
pub fn state(
    order: &mut Value,
    sold: &[OfferLineRef],
    terms: &OfferTerms,
    for_buyer: bool,
) -> Result<()> {
    let sold: Vec<&OfferLineRef> = sold.iter().collect();
    let zone = view::<Placed>(order).cart.time_zone;
    let zone = (zone.and_then(|zone| zone.parse().ok())).unwrap_or(chrono_tz::Tz::UTC);
    let lines = field(field(order, "cart")?, "lineItems")?.as_array_mut();
    for line in lines.into_iter().flatten() {
        let Some(part) = view::<PlacedLine>(line).offer else {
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
        // What was put into one parcel with goods for no time at all left with them.
        let starts: Option<Vec<i64>> = (view::<Parcel>(delivery).positions.iter())
            .filter(|position| travels_or_waits(position, &sold))
            .map(|position| needed_at(position.offer.as_ref()?, &sold))
            .collect();
        let first = starts.and_then(|starts| starts.into_iter().min());
        if let Some(delivery_date) = first.and_then(|start| DeliveryDays::booked(start, zone)) {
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
