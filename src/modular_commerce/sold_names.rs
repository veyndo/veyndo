//! What a sold offer is called: the name the version that was sold has in the language of the reader, else the one its buyer
//! read, as the lines of the order keep it. An agreement that no order stands for takes the name of the offer version it was
//! made on, a right the label of the line that grants it, and a record the product its line was sold with.
use super::listing::ModelName;
use super::map_kernel_err;
use super::offer_texts::{self, Reader};
use super::relations::is_in;
use super::sale::offer_id;
use crate::ports::orders_kernel::parts::{self, RightStanding};
use serde::Serialize;
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use veyndo_catalog::store::imported_lines::labels;
use veyndo_core::Result;
use veyndo_kernel::store::PgKernelStore;
use veyndo_orders::domain::entitlements::right_of_line;
use veyndo_orders::store::offer_names::{SoldLine, SoldOffer, lines_in_orders, names_in_orders};
use veyndo_orders::store::order_steps::OrderStep;

#[derive(Default)]
pub(super) struct SoldNames {
    orders: Vec<SoldOffer>,
    agreements: HashMap<String, String>,
}

impl SoldNames {
    /// The names in these orders for a reader. The texts belong to the version that was sold, so a new name changes nothing.
    pub(super) async fn of_orders(
        conn: &mut PgConnection,
        tenant: &str,
        orders: &[String],
        reader: Reader<'_>,
    ) -> Result<Self> {
        let mut orders = names_in_orders(&mut *conn, tenant, orders).await?;
        let ids: BTreeSet<String> = orders.iter().map(|sold| offer_id(&sold.offer_id)).collect();
        let ids: Vec<String> = ids.into_iter().collect();
        let versions = PgKernelStore::versions_of_offers_in_conn(conn, tenant, &ids)
            .await
            .map_err(map_kernel_err)?;
        for sold in &mut orders {
            let id = offer_id(&sold.offer_id);
            let version = versions.iter().find(|version| {
                version.id == id && sold.offer_version == Some(i64::from(version.offer_version))
            });
            let name = version.and_then(|v| offer_texts::shown(&v.parameters, reader).name);
            if let Some(name) = name {
                sold.name = name;
            }
        }
        Ok(Self {
            orders,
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

    /// The name of what an order bought.
    pub(super) fn offer(&self, order: &str) -> Option<&str> {
        let mut sold = self.orders.iter().filter(|sold| sold.order_id == order);
        sold.next().map(|sold| sold.name.as_str())
    }

    /// The model of a record under the name it was sold as.
    pub(super) fn titled(&self, record: &str, model: Option<ModelName>) -> Option<ModelName> {
        let mut model = model?;
        model.title = self.name(record, &model.id).map(ToString::to_string);
        Some(model)
    }
}

/// What the lines of orders are called for a reader: the product as the shop calls it in the reader's language, and what the
/// buyer read where the product is gone.
#[derive(Default)]
pub(super) struct LineNames(HashMap<(String, String), String>);

impl LineNames {
    pub(super) async fn of_orders(
        conn: &mut PgConnection,
        tenant: &str,
        orders: &[String],
        reader: Reader<'_>,
    ) -> Result<Self> {
        let lines = lines_in_orders(&mut *conn, tenant, orders).await?;
        let products: BTreeSet<&String> =
            (lines.iter().filter_map(|line| line.product_id.as_ref())).collect();
        let products: Vec<String> = products.into_iter().cloned().collect();
        let chain = [reader.locale.to_owned(), reader.main.to_owned()];
        let names: HashMap<String, String> = labels(conn, tenant, &products, &chain)
            .await?
            .into_iter()
            .map(|label| (label.id, label.name))
            .collect();
        Ok(Self::named(lines, &names))
    }

    pub(super) fn named(lines: Vec<SoldLine>, names: &HashMap<String, String>) -> Self {
        let named = lines.into_iter().map(|line| {
            let name = line.product_id.as_ref().and_then(|id| names.get(id));
            let name = name.cloned().unwrap_or(line.label);
            ((line.order_id, line.line_id), name)
        });
        Self(named.collect())
    }

    /// What a right of the order was bought with; none for one somebody gave by hand.
    pub(super) fn of_right(&self, order: &str, right: &str) -> Option<String> {
        let mut lines = self.0.iter().filter(|((sold, _), _)| sold == order);
        lines
            .find(|((sold, line), _)| right_of_line(sold, line) == right)
            .map(|(_, name)| name.clone())
    }

    /// What these steps of an order are about, each name once.
    pub(super) fn of_steps<'a>(&self, steps: impl Iterator<Item = &'a OrderStep>) -> Vec<String> {
        let mut told = Vec::new();
        for step in steps {
            let key = (step.order_id.clone(), step.line_id.clone());
            let name = self.0.get(&key);
            if let Some(name) = name.filter(|name| !told.contains(*name)) {
                told.push(name.clone());
            }
        }
        told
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
            product_id: None,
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
            product_id: None,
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
    fn a_line_is_called_what_the_shop_calls_its_product_and_what_the_buyer_read_once_that_is_gone()
    {
        let line = |line: &str, product: Option<&str>, label: &str| SoldLine {
            order_id: "o-1".into(),
            line_id: line.into(),
            product_id: product.map(Into::into),
            label: label.into(),
        };
        let lines = vec![
            line("room", Some("p-room"), "Studio 1"),
            line("light", Some("gone"), "Lichttechnik"),
            line("spare", Some("p-room"), "Studio 1"),
        ];
        let shop = HashMap::from([("p-room".to_string(), "Studio one".to_string())]);
        let names = LineNames::named(lines, &shop);
        let step = |line: &str| OrderStep {
            order_id: "o-1".into(),
            line_id: line.into(),
            ..OrderStep::default()
        };
        let steps = [step("room"), step("light"), step("spare"), step("other")];
        assert_eq!(names.of_steps(steps.iter()), ["Studio one", "Lichttechnik"]);
    }

    #[test]
    fn a_record_takes_the_name_its_own_order_was_sold_under() {
        let sold = |order: &str, offer: &str, name: &str| SoldOffer {
            order_id: order.into(),
            offer_id: offer.into(),
            offer_version: Some(1),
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
