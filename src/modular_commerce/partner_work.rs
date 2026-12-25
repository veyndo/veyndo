//! What the partners of an order do for its buyer. A model names partners and their shares, not their steps, so the steps say
//! it: the work that is done for the buyer if there is any, else the booked time, the hire, and at last the goods.
use super::offer_texts::Reader;
use super::sold_names::{LineNames, SoldNames};
use crate::ports::orders_kernel::parts::window_of;
use serde::Serialize;
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::Result;
use veyndo_inventory::store::record_lists::{PartnerWindow, windows_of_partner};
use veyndo_orders::domain::kernel_steps::LineKind;
use veyndo_orders::store::order_steps::{OrderStep, steps_of_orders};
use veyndo_orders::store::payment_ledger::order_numbers;

/// The kind of line partners take care of in an order with these steps.
pub(super) fn done_by_partners<'a>(
    types: impl Iterator<Item = &'a str> + Clone,
) -> Option<LineKind> {
    let kinds = types.filter_map(LineKind::of_obligation);
    [
        LineKind::Service,
        LineKind::Capacity,
        LineKind::Rental,
        LineKind::Delivery,
    ]
    .into_iter()
    .find(|kind| kinds.clone().any(|one| one == *kind))
}

/// A booked time a partner is needed at. It names the order and what is to do there, and nothing about the buyer.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Appointment {
    pub(super) id: String,
    #[serde(skip)]
    pub(super) order_id: String,
    pub(super) order_number: String,
    pub(super) starts_at: i64,
    pub(super) ends_at: i64,
    pub(super) quantity: i32,
    pub(super) resource_key: String,
    /// What the partner does then: the lines of the offer, by the names of their products.
    pub(super) work: Vec<String>,
    /// What the offer is called.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) offer: Option<String>,
}

/// More appointments than these are not listed at once; the next ones come first.
const NEXT: i64 = 100;

/// The next appointments of the partner `party`; `shared` are the orders of the shares the partner reads anyway.
pub(super) async fn appointments(
    conn: &mut PgConnection,
    tenant: &str,
    (party, shared): (&str, &[String]),
    now: i64,
    reader: Reader<'_>,
) -> Result<Vec<Appointment>> {
    let windows = windows_of_partner(&mut *conn, tenant, party, shared, now, NEXT).await?;
    let orders: BTreeSet<&String> = windows.iter().map(|window| &window.order_id).collect();
    let orders: Vec<String> = orders.into_iter().cloned().collect();
    let steps = steps_of_orders(&mut *conn, tenant, &orders).await?;
    let lines = LineNames::of_orders(&mut *conn, tenant, &orders, reader).await?;
    let offers = SoldNames::of_orders(&mut *conn, tenant, &orders, reader).await?;
    let numbers = order_numbers(&mut *conn, tenant, &orders).await?;
    let mut found = needed(windows, &steps, &lines);
    for one in &mut found {
        one.offer = offers.offer(&one.order_id).map(ToOwned::to_owned);
        let number = numbers.get(&one.order_id).cloned().flatten();
        one.order_number = number.unwrap_or_default();
    }
    Ok(found)
}

/// The windows somebody of the partner has to come to. A time whose work is done or was called off is none any more.
fn needed(windows: Vec<PartnerWindow>, steps: &[OrderStep], names: &LineNames) -> Vec<Appointment> {
    let mut by_order: BTreeMap<&str, Vec<&OrderStep>> = BTreeMap::new();
    for step in steps {
        by_order.entry(&step.order_id).or_default().push(step);
    }
    let mut of_order: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for window in &windows {
        let ids = of_order.entry(window.order_id.clone()).or_default();
        ids.push(&window.id);
    }
    let places: BTreeMap<&str, Option<LineKind>> = (of_order.iter())
        .map(|(order, ids)| {
            let all = by_order.get(order.as_str());
            (
                order.as_str(),
                place_of(all.map(Vec::as_slice).unwrap_or_default(), ids),
            )
        })
        .collect();
    let mut told = BTreeSet::new();
    (windows.iter())
        .filter_map(|window| {
            let all = by_order.get(window.order_id.as_str());
            let all = all.map(Vec::as_slice).unwrap_or_default();
            let kind = done_by_partners(all.iter().map(|step| step.type_uri.as_str()))?;
            let place = places.get(window.order_id.as_str()).copied().flatten();
            if place.is_some_and(|place| !takes(all, place, &window.id)) {
                return None;
            }
            // Where the time itself is the work, only the line this time was booked for counts. A later step of a line, such
            // as taking a thing back, does not say which line it is.
            let whole = place != Some(kind);
            let own = |step: &OrderStep| {
                kind_of(step) == Some(kind)
                    && (whole || step.record.is_none() || is_for(step, &window.id))
            };
            if !all.iter().any(|step| step.open && own(step)) {
                return None;
            }
            let named = |step: &OrderStep| match whole {
                true => step.open && own(step),
                false => own(step) && is_for(step, &window.id),
            };
            let work = names.of_steps(all.iter().filter(|step| named(step)).copied());
            // Two things booked for the same hours are one appointment.
            let once = (
                &window.order_id,
                window.starts_at,
                window.ends_at,
                work.clone(),
            );
            told.insert(once).then(|| Appointment {
                work,
                order_number: String::new(),
                offer: None,
                id: window.id.clone(),
                order_id: window.order_id.clone(),
                starts_at: window.starts_at,
                ends_at: window.ends_at,
                quantity: window.quantity,
                resource_key: window.resource_key.clone(),
            })
        })
        .collect()
}

fn kind_of(step: &OrderStep) -> Option<LineKind> {
    LineKind::of_obligation(&step.type_uri)
}

/// Whether the line of the step was booked for this time.
fn is_for(step: &OrderStep, window: &str) -> bool {
    (step.record.as_deref()).is_some_and(|record| window_of(record) == window)
}

fn takes(steps: &[&OrderStep], kind: LineKind, window: &str) -> bool {
    (steps.iter()).any(|step| kind_of(step) == Some(kind) && is_for(step, window))
}

/// Which of the booked times of an order say when its partners come: a room or a date before the hire of a thing. None when
/// no line says what a time was booked for; then every one counts.
fn place_of(steps: &[&OrderStep], windows: &[&str]) -> Option<LineKind> {
    [LineKind::Capacity, LineKind::Rental]
        .into_iter()
        .find(|kind| windows.iter().any(|window| takes(steps, *kind, window)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use veyndo_orders::store::offer_names::SoldLine;

    const SERVICE: &str = "veyndo:commitment:provide_service";
    const WINDOW: &str = "veyndo:commitment:reserve_window";
    const LOAN: &str = "veyndo:commitment:loan_and_return";
    const HAND_OVER: &str = "veyndo:rental:handover";
    const SHIP: &str = "veyndo:obligation:shipment";

    #[test]
    fn partners_do_the_work_and_without_any_the_time_the_hire_or_the_goods() {
        let kind = |types: &[&str]| done_by_partners(types.iter().copied());
        assert_eq!(
            kind(&[WINDOW, LOAN, HAND_OVER, SERVICE]),
            Some(LineKind::Service)
        );
        assert_eq!(kind(&[SHIP, WINDOW]), Some(LineKind::Capacity));
        assert_eq!(kind(&[SHIP, HAND_OVER]), Some(LineKind::Rental));
        assert_eq!(kind(&[SHIP]), Some(LineKind::Delivery));
        assert_eq!(kind(&["veyndo:ledger:receivable"]), None);
    }

    fn step(order: &str, line: &str, type_uri: &str, open: bool) -> OrderStep {
        OrderStep {
            order_id: order.into(),
            line_id: line.into(),
            type_uri: type_uri.into(),
            open,
            record: None,
        }
    }

    fn booked(line: &str, type_uri: &str, open: bool, record: &str) -> OrderStep {
        OrderStep {
            record: Some(record.into()),
            ..step("day", line, type_uri, open)
        }
    }

    fn window(id: &str, order: &str, starts_at: i64) -> PartnerWindow {
        PartnerWindow {
            id: id.into(),
            order_id: order.into(),
            resource_key: "room".into(),
            starts_at,
            ends_at: starts_at + 100,
            quantity: 1,
        }
    }

    fn day() -> LineNames {
        let sold = [
            ("room", "Course room"),
            ("lift", "Scissor lift"),
            ("light", "Light"),
        ];
        let sold = sold.map(|(line, label)| SoldLine {
            order_id: "day".into(),
            line_id: line.into(),
            product_id: None,
            label: label.into(),
        });
        LineNames::named(sold.to_vec(), &HashMap::default())
    }

    #[test]
    fn a_time_booked_for_another_part_of_the_order_calls_nobody() {
        let read = |steps: &[OrderStep], starts: [i64; 2]| {
            let windows = vec![
                window("w-lift", "day", starts[0]),
                window("w-room", "day", starts[1]),
            ];
            let found = needed(windows, steps, &day());
            let told = |one: Appointment| (one.id, one.work.join(", "));
            found.into_iter().map(told).collect::<Vec<_>>()
        };
        let room = booked("room", WINDOW, true, "w-room");
        let lift = booked("lift", LOAN, true, "w-lift");
        let told = [("w-room".to_owned(), "Course room".to_owned())];
        // Who looks after the room comes for the room, at the same hours as well as at others.
        for starts in [[100, 100], [50, 100]] {
            assert_eq!(read(&[room.clone(), lift.clone()], starts), told);
        }
        // Somebody who works there comes when the room is booked, not for as long as the lift is out.
        let light = step("day", "light", SERVICE, true);
        let with_light = [room, lift.clone(), light];
        assert_eq!(
            read(&with_light, [50, 100]),
            [("w-room".to_owned(), "Light".to_owned())]
        );
        // Two rooms are two appointments as long as the hours differ, and one of them ends with its own step.
        let rooms = |first| {
            let one = booked("lift", WINDOW, first, "w-lift");
            [one, booked("room", WINDOW, true, "w-room")]
        };
        assert_eq!(read(&rooms(true), [50, 100]).len(), 2);
        assert_eq!(read(&rooms(false), [50, 100]), told);
        // A thing that is out still has to be fetched, although the step that names it is done.
        let out = OrderStep {
            open: false,
            ..lift
        };
        let back = step("day", "day-lift-return", HAND_OVER, true);
        assert_eq!(
            read(&[out, back], [50, 100]),
            [("w-lift".to_owned(), "Scissor lift".to_owned())]
        );
    }

    #[test]
    fn a_time_nobody_names_counts_once_for_the_same_hours() {
        let windows = |second| vec![window("w1", "day", 100), window("w2", "day", second)];
        let steps = [step("day", "light", SERVICE, true)];
        let count = |second| needed(windows(second), &steps, &day()).len();
        assert_eq!((count(100), count(300)), (1, 2));
    }

    #[test]
    fn a_partner_is_needed_until_its_own_work_is_done_and_reads_that_work_alone() {
        let names = |order: &str| {
            [("light", "Lichttechnik"), ("room", "Studio 1")].map(|(line, label)| SoldLine {
                order_id: order.into(),
                line_id: line.into(),
                product_id: None,
                label: label.into(),
            })
        };
        let lines = LineNames::named([names("open"), names("done")].concat(), &HashMap::default());
        let steps = [
            step("open", "light", SERVICE, true),
            step("open", "room", WINDOW, true),
            // The room is still booked, but the technician is through.
            step("done", "light", SERVICE, false),
            step("done", "room", WINDOW, true),
        ];
        let windows = vec![
            window("w1", "open", 100),
            window("w2", "done", 100),
            window("w3", "unknown", 100),
        ];
        let found = needed(windows, &steps, &lines);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "w1");
        assert_eq!(found[0].work, ["Lichttechnik"]);
        // The answer names the order by its number only.
        let told = serde_json::to_value(&found[0]).unwrap();
        assert!(told.get("orderId").is_none());
    }
}
