//! What the partners of an order do for its buyer. A model names partners and their shares, not their steps, so the steps say
//! it: the work that is done for the buyer if there is any, else the booked time, the hire, and at last the goods.
use super::offer_texts::Reader;
use super::sold_names::{LineNames, SoldNames};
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
    (windows.into_iter())
        .filter_map(|window| {
            let all = by_order.get(window.order_id.as_str());
            let all = all.map(Vec::as_slice).unwrap_or_default();
            let kind = done_by_partners(all.iter().map(|step| step.type_uri.as_str()))?;
            let own = |step: &&&OrderStep| LineKind::of_obligation(&step.type_uri) == Some(kind);
            let mut open = all.iter().filter(own).filter(|step| step.open).peekable();
            open.peek()?;
            Some(Appointment {
                work: names.of_steps(open.copied()),
                order_number: String::new(),
                offer: None,
                id: window.id,
                order_id: window.order_id,
                starts_at: window.starts_at,
                ends_at: window.ends_at,
                quantity: window.quantity,
                resource_key: window.resource_key,
            })
        })
        .collect()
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

    #[test]
    fn a_partner_is_needed_until_its_own_work_is_done_and_reads_that_work_alone() {
        let window = |id: &str, order: &str| PartnerWindow {
            id: id.into(),
            order_id: order.into(),
            resource_key: "room".into(),
            starts_at: 100,
            ends_at: 200,
            quantity: 1,
        };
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
            window("w1", "open"),
            window("w2", "done"),
            window("w3", "unknown"),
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
