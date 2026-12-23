//! What a sold offer is called: the name the buyer read in the cart, as the lines of the order keep it. An agreement that no
//! order stands for takes the name of the offer version it was made on, and a right the label of the line that grants it.
use super::listing::ModelName;
use super::map_kernel_err;
use super::offer_texts::{self, Reader};
use serde::Serialize;
use sqlx::PgConnection;
use std::collections::{BTreeSet, HashMap};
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

/// An access right with the label of the order line that grants it; a right a merchant granted by hand has none.
#[derive(Serialize)]
pub(super) struct Granted<T> {
    #[serde(flatten)]
    right: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
}

/// The rights as their buyer reads them; `key` gives the order and the ID of a right.
pub(super) async fn granted<T>(
    conn: &mut PgConnection,
    tenant: &str,
    rights: Vec<T>,
    key: impl Fn(&T) -> (&str, &str),
) -> Result<Vec<Granted<T>>> {
    let orders: BTreeSet<&str> = rights.iter().map(|right| key(right).0).collect();
    let orders: Vec<String> = orders.into_iter().map(ToString::to_string).collect();
    let lines = lines_in_orders(conn, tenant, &orders).await?;
    Ok(labelled(rights, lines, key))
}

fn labelled<T>(
    rights: Vec<T>,
    lines: Vec<SoldLine>,
    key: impl Fn(&T) -> (&str, &str),
) -> Vec<Granted<T>> {
    let labels: HashMap<String, String> = lines
        .into_iter()
        .map(|line| (right_of_line(&line.order_id, &line.line_id), line.label))
        .collect();
    rights
        .into_iter()
        .map(|right| Granted {
            title: labels.get(key(&right).1).cloned(),
            right,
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
        let titles: Vec<_> = labelled(rights, lines, |id| ("", id))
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
