//! What a sold offer is called: the name the buyer read in the cart, as the lines of the order keep it. An agreement that no
//! order stands for takes the name of the offer version it was made on, and a right the label of the line that grants it.
use super::listing::ModelName;
use super::map_kernel_err;
use super::offer_texts::{self, Reader};
use super::relations::is_in;
use crate::ports::orders_kernel::parts::{self, RightStanding};
use serde::Serialize;
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use veyndo_core::Result;
use veyndo_kernel::store::PgKernelStore;
use veyndo_orders::domain::entitlements::right_of_line;
use veyndo_orders::store::offer_names::{SoldLine, SoldOffer, lines_in_orders, names_in_orders};

#[derive(Default)]
pub(super) struct SoldNames {
    orders: Vec<SoldOffer>,
    agreements: HashMap<String, String>,
}

impl SoldNames {
    /// The names in these orders.
    pub(super) async fn of_orders(
        conn: &mut PgConnection,
        tenant: &str,
        orders: &[String],
    ) -> Result<Self> {
        Ok(Self {
            orders: names_in_orders(conn, tenant, orders).await?,
            agreements: HashMap::new(),
        })
    }

    /// Add the names of the offers these agreements were made on, for agreements without an order.
    pub(super) async fn with_agreements(
        mut self,
        conn: &mut PgConnection,
        tenant: &str,
        agreements: &[String],
        reader: Reader<'_>,
    ) -> Result<Self> {
        let pinned = PgKernelStore::offers_of_agreements_in_conn(conn, tenant, agreements)
            .await
            .map_err(map_kernel_err)?;
        for (agreement, parameters) in pinned {
            if let Some(name) = offer_texts::shown(&parameters, reader).name {
                self.agreements.insert(agreement, name);
            }
        }
        Ok(self)
    }

    /// The name of the offer that sold `model` in a record's order, or in the agreement without one.
    pub(super) fn name(&self, record: &str, model: &str) -> Option<&str> {
        self.orders
            .iter()
            .find(|sold| sold.order_id == record && sold.sells(model))
            .map(|sold| sold.name.as_str())
            .or_else(|| self.agreements.get(record).map(String::as_str))
    }

    /// The model of a record under the name it was sold as.
    pub(super) fn titled(&self, record: &str, model: Option<ModelName>) -> Option<ModelName> {
        let mut model = model?;
        model.title = self.name(record, &model.id).map(ToString::to_string);
        Some(model)
    }
}

/// Another part of the offer whose step comes before a right.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ComesFirst {
    /// What the buyer read; none for a part that was never in the cart.
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    /// Whether the right starts when the part is handed over; otherwise the part has to be done.
    handover: bool,
}

/// An access right as its buyer reads it: with the label of the order line that grants it, which a right a merchant granted
/// by hand does not have, and with what it waits for or since when and with what it is over.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Granted<T> {
    #[serde(flatten)]
    right: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    waits_for: Vec<ComesFirst>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ended_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ended_with: Option<String>,
}

/// What a part of an offer is called in an order: the label of its first line there.
pub(super) fn part_title(lines: &[SoldLine], order: &str, part: &str) -> Option<String> {
    (lines.iter())
        .find(|line| line.order_id == order && is_in(&line.line_id, part))
        .map(|line| line.label.clone())
}

/// The rights as their buyer reads them; `key` gives the order, the ID and the state of a right.
pub(super) async fn granted<T>(
    conn: &mut PgConnection,
    tenant: &str,
    rights: Vec<T>,
    key: impl Fn(&T) -> [&str; 3],
) -> Result<Vec<Granted<T>>> {
    let orders: BTreeSet<&str> = rights.iter().map(|right| key(right)[0]).collect();
    let orders: Vec<String> = orders.into_iter().map(ToString::to_string).collect();
    let lines = lines_in_orders(&mut *conn, tenant, &orders).await?;
    let told: Vec<(&str, &str)> = (rights.iter().map(&key))
        .filter(|[_, _, state]| matches!(*state, "pending" | "revoked"))
        .map(|[order, right, _]| (order, right))
        .collect();
    let standing = parts::standing_of_rights(conn, tenant, &told).await?;
    Ok(labelled(rights, &lines, standing, key))
}

fn labelled<T>(
    rights: Vec<T>,
    lines: &[SoldLine],
    mut standing: BTreeMap<String, RightStanding>,
    key: impl Fn(&T) -> [&str; 3],
) -> Vec<Granted<T>> {
    let labels: HashMap<String, &str> = (lines.iter())
        .map(|line| (right_of_line(&line.order_id, &line.line_id), &*line.label))
        .collect();
    rights
        .into_iter()
        .map(|right| {
            let [order, id, state] = key(&right);
            let stands = standing.remove(id).unwrap_or_default();
            let (waits, over) = (state == "pending", state == "revoked");
            let title = |part: &str| part_title(lines, order, part);
            Granted {
                title: labels.get(id).map(ToString::to_string),
                waits_for: (stands.waits_for.iter().filter(|_| waits))
                    .map(|(part, handover)| ComesFirst {
                        title: title(part),
                        handover: *handover,
                    })
                    .collect(),
                ended_at: stands.ended_at.filter(|_| over),
                ended_with: (stands.ended_with.filter(|_| over)).and_then(|part| title(&part)),
                right,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_right_takes_the_label_of_the_line_that_grants_it() {
        let line = |order: &str, line: &str, label: &str| SoldLine {
            order_id: order.into(),
            line_id: line.into(),
            label: label.into(),
        };
        let lines = vec![
            line("first", "access:unlock", "Kursraum – Zugang"),
            line("first", "goods:delivery", "Kursraum – Paket"),
            line("second", "access:unlock", "Seminarraum – Zugang"),
        ];
        let rights = vec![
            "ent_second_access:unlock",
            "ent_first_access:unlock",
            "by-hand",
        ];
        let titles: Vec<_> = labelled(rights, &lines, BTreeMap::new(), |id| ["", id, "active"])
            .into_iter()
            .map(|row| row.title)
            .collect();
        let bought = |label: &str| Some(label.to_string());
        let expected = [
            bought("Seminarraum – Zugang"),
            bought("Kursraum – Zugang"),
            None,
        ];
        assert_eq!(titles, expected);
    }

    #[test]
    fn a_right_says_what_it_waits_for_and_what_it_ended_with() {
        let line = |line: &str, label: &str| SoldLine {
            order_id: "hire".into(),
            line_id: line.into(),
            label: label.into(),
        };
        let lines = [
            line("machine:loan", "Excavator"),
            line("access:unlock", "Manual"),
        ];
        let told = |state: &'static str| {
            let stands = RightStanding {
                waits_for: vec![("machine".into(), true), ("check".into(), false)],
                ended_at: Some(60),
                ended_with: Some("machine".into()),
            };
            let standing = BTreeMap::from([("right".to_string(), stands)]);
            let rights = vec![["hire", "right", state]];
            labelled(rights, &lines, standing, |right| *right).remove(0)
        };
        let waiting = told("pending");
        let first: Vec<_> = (waiting.waits_for.iter())
            .map(|one| (one.title.as_deref(), one.handover))
            .collect();
        assert_eq!(first, [(Some("Excavator"), true), (None, false)]);
        assert_eq!((waiting.ended_at, waiting.ended_with), (None, None));
        let over = told("revoked");
        assert!(over.waits_for.is_empty());
        assert_eq!(over.ended_at, Some(60));
        assert_eq!(over.ended_with.as_deref(), Some("Excavator"));
        let open = told("active");
        assert!(open.waits_for.is_empty() && open.ended_at.is_none());
    }

    #[test]
    fn a_record_takes_the_name_its_own_order_was_sold_under() {
        let sold = |order: &str, offer: &str, name: &str| SoldOffer {
            order_id: order.into(),
            offer_id: offer.into(),
            name: name.into(),
        };
        let names = SoldNames {
            orders: vec![
                sold("first", "offer:room@1.0.0", "Kursraum"),
                sold("second", "room", "Seminarraum"),
                sold("second", "offer:room-key", "Schlüssel"),
            ],
            agreements: HashMap::from([("by-hand".into(), "Rahmenvertrag".into())]),
        };
        assert_eq!(names.name("first", "room"), Some("Kursraum"));
        assert_eq!(names.name("second", "room"), Some("Seminarraum"));
        assert_eq!(names.name("second", "room-key"), Some("Schlüssel"));
        assert_eq!(names.name("first", "room-key"), None);
        assert_eq!(names.name("by-hand", "supply"), Some("Rahmenvertrag"));
    }
}
