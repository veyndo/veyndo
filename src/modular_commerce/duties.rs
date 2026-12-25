//! What an order still owes: every obligation of its agreement with who owes it, what it waits for, the record behind it and what the signed-in member can do about it.
use super::listing::{
    ActiveModels, Kind, ModelName, Row, SplitRow, member, metered, name_people, split_row,
};
use super::offer_texts::Reader;
use super::offers::{self, Member, NewRecord, Offer, Offers, Share};
use super::partner_debts::Partners;
use super::partner_work::done_by_partners;
use super::sold_names::{SoldNames, part_title};
use super::{is_open, map_kernel_err, open_count, settlement_revision};
use crate::foundation::{App, merchant};
use crate::ports::orders_kernel::facts::claimed_records;
use crate::ports::orders_kernel::parts::{PartStanding, standing, window_of};
use crate::ports::orders_kernel::price::promised_day;
use crate::ports::orders_kernel::shares::{SHOP, stated};
use axum::Json;
use axum::extract::{Path, State};
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::document::view;
use veyndo_core::record_page::RecordFilter;
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::header;
use veyndo_core::{Error, Result, StatusCode, economic_time, uid};
use veyndo_inventory::store::record_lists::{ReservationRecord, reservations};
use veyndo_kernel::binding::{Agreement, AgreementProjection};
use veyndo_kernel::obligation_dag::{ObligationNode, ObligationState};
use veyndo_kernel::store::PgKernelStore;
use veyndo_orders::domain::entitlements::right_of_line;
use veyndo_orders::domain::kernel_steps::{
    ACCEPT_QUOTE, ACCEPT_SERVICE, FULFIL_EXTENSION, HAND_OVER_RENTAL, LineKind, PERFORM_SERVICE,
    PROVIDE_CAPACITY, RETURN_RENTAL, SETTLE_DEPOSIT, line_of,
};
use veyndo_orders::domain::shown_facts::over;
use veyndo_orders::ports::{mirror_of, order_of};
use veyndo_orders::service::kernel_lifecycle::stays_at_register;
use veyndo_orders::store::commerce_models::get_agreement;
use veyndo_orders::store::deadlines::{Moments, moments};
use veyndo_orders::store::offer_names::lines_in_orders;
use veyndo_orders::store::payment_ledger::find_order_document;
use veyndo_orders::store::record_lists::{EntitlementRecord, RentalRecord, entitlements, rentals};
use veyndo_orders::types::order_document::OrderControl;
use veyndo_payments::domain::payouts::ShareState;
use veyndo_payments::store::split_list::splits;
use veyndo_pricing::store::usage_periods::PeriodRecord;
use veyndo_pricing::types::currency::scale;

/// More records of one order than this are named in the panel but offer no steps there.
const RECORDS: i64 = 100;

/// The record behind an obligation.
#[derive(Clone, Debug, Serialize)]
struct RecordName {
    kind: &'static str,
    id: String,
    /// What the record is about: the rented or booked resource, or what an access right opens.
    name: Option<String>,
    state: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Duty {
    node_key: String,
    #[serde(rename = "type")]
    type_uri: String,
    state: &'static str,
    debtor: String,
    creditor: String,
    /// The partners who do the step for the shop, by the ID of their company.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    partners: Vec<String>,
    /// The open obligations that come first.
    waits_for: Vec<String>,
    /// When an open step is due: by its record, such as the end of a rental, else by the date the agreement states.
    due_at: Option<i64>,
    /// The day a step is due, for goods and a payment that are promised for a day. A moment would read as another day in
    /// another time zone.
    #[serde(skip_serializing_if = "Option::is_none")]
    due_on: Option<String>,
    /// When the shop marked the step overdue. It stays after the step is done.
    overdue_at: Option<i64>,
    record: Option<RecordName>,
    actions: Vec<Offer>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Duties {
    order_id: String,
    /// Whether the order has an agreement; without one nothing is recorded about what it owes.
    agreed: bool,
    model: Option<ModelName>,
    open: usize,
    obligations: Vec<Duty>,
    /// The parts of the offer the order was sold as; none for an offer without parts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    parts: Vec<Part>,
    /// What partners owe back or paid back because money of the order was refunded after their payout.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    after_payout: Vec<AfterPayout>,
    create: Vec<Offer>,
    /// Kinds of records the member's rights leave out.
    withheld: Vec<&'static str>,
}

/// A partner of the order whose account goes on after the payout.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AfterPayout {
    /// The period the share belongs to; none for the payment of the order itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    period_key: Option<String>,
    currency: String,
    #[serde(flatten)]
    share: Share,
}

/// A part of the offer with what the member can do about it as a whole.
#[derive(Serialize)]
struct Part {
    #[serde(flatten)]
    stands: PartStanding,
    /// What the buyer read; the parts a fact adds later were never in a cart.
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    actions: Vec<Offer>,
}

/// The parts of an order, each to be ended while it is still agreed and the order goes on.
async fn parts_of(
    conn: &mut PgConnection,
    tenant: &str,
    (agreement, document): (&Agreement, Option<&Value>),
    (records, may): (&Records, Member<'_>),
) -> Result<Vec<Part>> {
    let order = order_of(agreement);
    let found = standing(&mut *conn, tenant, agreement).await?;
    if found.is_empty() {
        return Ok(Vec::new());
    }
    let lines = lines_in_orders(&mut *conn, tenant, &[order.to_owned()]).await?;
    let goes_on = document.is_some_and(|order| !over(order));
    let revision = document.map_or(1, |order| {
        view::<OrderControl>(order).revision.as_u64().unwrap_or(1)
    });
    // Access that ran out by itself is over without a fact in the agreement.
    let ran_out = |line: &String| {
        let right = records.access.get(&right_of_line(order, line));
        right.is_some_and(|right| right.state == "expired")
    };
    Ok((found.into_iter())
        .map(|mut stands| {
            if stands.state == "running" && stands.lines.iter().all(ran_out) {
                stands.state = "fulfilled";
            }
            let title = part_title(&lines, order, &stands.part);
            // What is done stays with the order; giving money back for it is a refund.
            let agreed = !matches!(stands.state, "fulfilled" | "ended" | "withdrawn");
            let actions = if agreed && goes_on && title.is_some() {
                offers::end_part(may, order, &stands.part, revision)
            } else {
                Vec::new()
            };
            Part {
                stands,
                title,
                actions,
            }
        })
        .collect())
}

/// The records of the order as the member may read them.
struct Records {
    rentals: BTreeMap<String, RentalRecord>,
    access: BTreeMap<String, EntitlementRecord>,
    windows: BTreeMap<String, ReservationRecord>,
    periods: Vec<PeriodRecord>,
    splits: Vec<Row<SplitRow>>,
}

impl Records {
    async fn read(
        conn: &mut PgConnection,
        tenant: &str,
        order: &str,
        active: &ActiveModels,
        h: &RequestContext,
    ) -> Result<Self> {
        let filter = RecordFilter {
            orders: Some(vec![order.into()]),
            limit: RECORDS,
            ..RecordFilter::default()
        };
        let rentals = rentals(&mut *conn, tenant, &filter).await?.elements;
        let access = entitlements(&mut *conn, tenant, &filter).await?.elements;
        let windows = reservations(&mut *conn, tenant, &filter).await?.elements;
        let (periods, _) = metered(&mut *conn, tenant, &filter, h).await?;
        let splits = if Kind::Splits.readable(h) {
            let found = splits(&mut *conn, tenant, &filter).await?.elements;
            let partners = Partners::read(conn, tenant, &found).await?;
            let may = member(h);
            found
                .into_iter()
                .map(|row| split_row(&may, active, row, &partners))
                .collect::<Result<_>>()?
        } else {
            Vec::new()
        };
        Ok(Self {
            rentals: rentals.into_iter().map(|r| (r.id.clone(), r)).collect(),
            access: access.into_iter().map(|r| (r.id.clone(), r)).collect(),
            windows: windows.into_iter().map(|r| (r.id.clone(), r)).collect(),
            periods: periods.elements,
            splits,
        })
    }

    /// The partners somebody gave a share of the order by hand.
    fn partners(&self) -> Vec<String> {
        let shares = self.splits.iter().flat_map(|split| &split.record.shares);
        let theirs = shares.filter(|share| share.state != ShareState::Own);
        let parties: BTreeSet<&String> = theirs.map(|share| &share.party_id).collect();
        parties.into_iter().cloned().collect()
    }

    /// The partners whose account goes on after the payout. The step that pays the shares out may be done by then.
    fn after_payout(&self) -> Vec<AfterPayout> {
        let splits = self.splits.iter().map(|split| &split.record);
        splits
            .flat_map(|split| {
                let theirs = split.shares.iter().filter(|share| share.after_payout);
                theirs.map(|share| AfterPayout {
                    period_key: split.period_key.clone(),
                    currency: split.currency.clone(),
                    share: share.clone(),
                })
            })
            .collect()
    }

    fn name(&self, kind: LineKind, id: &str) -> Option<RecordName> {
        let (list, found) = match kind {
            LineKind::Rental => (
                Kind::Rentals,
                self.rentals.get(id).map(|r| (&r.resource_key, &r.state)),
            ),
            LineKind::Access => (
                Kind::Entitlements,
                self.access.get(id).map(|r| (&r.subject_id, &r.state)),
            ),
            LineKind::Capacity => (
                Kind::Reservations,
                (self.windows.get(window_of(id))).map(|r| (&r.resource_key, &r.state)),
            ),
            _ => return None,
        };
        Some(RecordName {
            kind: list.name(),
            id: window_of(id).into(),
            name: found.map(|(name, _)| name.clone()),
            state: found.map(|(_, state)| state.clone()),
        })
    }

    /// When work without a record is done: in the one time everything else of the order is booked for.
    fn work_starts(&self) -> Option<i64> {
        let booked = self.windows.values().map(|window| window.starts_at);
        let hired = self.rentals.values().filter_map(|rental| rental.starts_at);
        let starts: BTreeSet<i64> = booked.chain(hired).collect();
        (starts.len() == 1).then(|| starts.first().copied())?
    }

    /// When a step is due: a rental starts and comes back at its agreed times, a booked window begins at its start. `lent_apart`
    /// says that a step of its own has yet to hand the rental over.
    fn due(&self, type_uri: &str, id: &str, lent_apart: bool) -> Option<i64> {
        match (LineKind::of_obligation(type_uri)?, type_uri) {
            (LineKind::Rental, step) => {
                let rental = self.rentals.get(id)?;
                let starts = step == HAND_OVER_RENTAL
                    || (!matches!(step, RETURN_RENTAL | SETTLE_DEPOSIT)
                        && !lent_apart
                        && rental.state == "reserved");
                if starts {
                    rental.starts_at
                } else {
                    rental.due_at
                }
            }
            (LineKind::Capacity, _) => self
                .windows
                .get(window_of(id))
                .map(|window| window.starts_at),
            _ => None,
        }
    }
}

/// The steps of a rental that bring an obligation closer to its end. A hire that is handed over in a step of its own is
/// only taken back in the other one.
fn rental_step(type_uri: &str, step: &str, lent_apart: bool) -> bool {
    match type_uri {
        HAND_OVER_RENTAL => step == "handover",
        RETURN_RENTAL => step != "handover",
        SETTLE_DEPOSIT => matches!(step, "claim_damage" | "close"),
        _ => !lent_apart || step != "handover",
    }
}

/// The step of its own that has yet to hand over what this one lends; none where one step does both.
fn handover_before<'a>(
    nodes: &'a [(String, ObligationNode)],
    lent: &ObligationNode,
) -> Option<&'a ObligationNode> {
    let mut nodes = nodes.iter().map(|(_, node)| node);
    nodes.find(|node| {
        node.type_uri == HAND_OVER_RENTAL
            && line_of(node) == Some(lent.node_key.as_str())
            && is_open(node.state)
            && is_open(lent.state)
    })
}

/// What the member can do about an obligation whose turn it is.
struct Steps<'a> {
    member: Member<'a>,
    records: &'a Records,
    new: NewRecord<'a>,
    revision: i64,
    /// Whether the member may read splits, and so tell whether the order has one.
    splits: bool,
    /// The time of the shop.
    now: i64,
}

impl Steps<'_> {
    fn of(&self, node: &ObligationNode, record: Option<&str>, lent_apart: bool) -> Vec<Offer> {
        let settle = || {
            offers::settle(
                self.member,
                self.new.order,
                self.revision,
                Some(&node.node_key),
            )
        };
        let Some(kind) = LineKind::of_obligation(&node.type_uri) else {
            return Vec::new();
        };
        match (kind, node.type_uri.as_str()) {
            (_, PROVIDE_CAPACITY | PERFORM_SERVICE | ACCEPT_SERVICE | ACCEPT_QUOTE)
            | (_, FULFIL_EXTENSION)
            | (LineKind::Service | LineKind::Quote | LineKind::Extension, _) => settle(),
            (LineKind::Rental, step) => match record {
                None => self.new.rental(Offers::new(self.member)),
                Some(id) => self
                    .records
                    .rentals
                    .get(id)
                    .map(|row| offers::rental(self.member, row))
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|offer| rental_step(step, offer.id, lent_apart))
                    .collect(),
            },
            (LineKind::Access, _) => match record {
                None => self.new.access(Offers::new(self.member)),
                Some(id) => self
                    .records
                    .access
                    .get(id)
                    .map(|row| offers::entitlement(self.member, row, self.now))
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|offer| offer.id == "activate")
                    .collect(),
            },
            (LineKind::Capacity, _) if record.is_none() => {
                self.new.window(Offers::new(self.member))
            }
            (LineKind::Capacity, _) => settle(),
            (LineKind::Usage, _) => self.usage(),
            (LineKind::Settlement, _) => self.settlement(settle),
            (LineKind::Delivery | LineKind::Return, _) => Vec::new(),
        }
    }

    fn usage(&self) -> Vec<Offer> {
        let open = |row: &&PeriodRecord| row.state == "open";
        let mut offers = Vec::new();
        for row in self.records.periods.iter().filter(open) {
            for mut offer in offers::period(self.member, row, &uid()) {
                offer.subject = Some(row.period_key.clone());
                offers.push(offer);
            }
        }
        if offers.is_empty() {
            offers = offers::first_reading(self.member, self.new.order, &uid());
        }
        offers
    }

    fn settlement(&self, settle: impl Fn() -> Vec<Offer>) -> Vec<Offer> {
        let splits = &self.records.splits;
        if splits.is_empty() {
            return if self.splits {
                self.new.split(Offers::new(self.member))
            } else {
                Vec::new()
            };
        }
        if splits.iter().all(|split| split.record.is_paid()) {
            return settle();
        }
        let mut offers = Vec::new();
        let shares = splits.iter().flat_map(|split| &split.record.shares);
        for share in shares.filter(|share| !share.after_payout) {
            for mut offer in share.actions.clone() {
                offer.subject = Some(share.party_id.clone());
                offers.push(offer);
            }
        }
        offers
    }
}

fn duties(
    projection: &AgreementProjection,
    moments: &BTreeMap<String, Moments>,
    (records, partners): (&Records, &[String]),
    steps: &Steps<'_>,
) -> Vec<Duty> {
    let types = (projection.obligations.iter()).map(|(_, node)| node.type_uri.as_str());
    let by_partners = done_by_partners(types);
    let claimed = claimed_records(&projection.attestations);
    let nodes = &projection.obligations;
    let record_of = |id: &str, node: &ObligationNode| {
        claimed.get(id).or_else(|| {
            let line = line_of(node)?;
            nodes
                .iter()
                .filter(|(_, other)| line_of(other) == Some(line) || other.node_key == line)
                .find_map(|(id, _)| claimed.get(id.as_str()))
        })
    };
    let open: BTreeMap<&str, bool> = nodes
        .iter()
        .map(|(_, node)| (node.node_key.as_str(), is_open(node.state)))
        .collect();
    nodes
        .iter()
        .map(|(id, node)| {
            let kind = LineKind::of_obligation(&node.type_uri);
            let record = record_of(id, node).map(String::as_str);
            let first = handover_before(nodes, node);
            let waits_for = projection
                .edges
                .iter()
                .filter(|edge| edge.to_node == node.node_key && is_open(node.state))
                .filter(|edge| open.get(edge.from_node.as_str()) == Some(&true))
                .map(|edge| edge.from_node.clone())
                .chain(first.map(|first| first.node_key.clone()))
                .collect();
            let agreed = moments.get(&node.node_key).cloned().unwrap_or_default();
            let own = if kind == Some(LineKind::Service) && node.type_uri != ACCEPT_SERVICE {
                records.work_starts()
            } else {
                record.and_then(|record| records.due(&node.type_uri, record, first.is_some()))
            };
            let due_at = own.or(agreed.due_at).filter(|_| is_open(node.state));
            Duty {
                node_key: node.node_key.clone(),
                type_uri: node.type_uri.clone(),
                state: node.state.as_str(),
                debtor: node.debtor_party.clone(),
                creditor: node.creditor_party.clone(),
                partners: if node.debtor_party == SHOP && kind.is_some() && kind == by_partners {
                    partners.to_vec()
                } else {
                    Vec::new()
                },
                waits_for,
                due_at,
                due_on: due_at.filter(|_| own.is_none()).and_then(promised_day),
                overdue_at: agreed.overdue_at,
                record: kind
                    .zip(record)
                    .and_then(|(kind, record)| records.name(kind, record)),
                actions: if node.state == ObligationState::Ready {
                    steps.of(node, record, first.is_some())
                } else {
                    Vec::new()
                },
            }
        })
        .collect()
}

async fn read(
    a: &App,
    h: &RequestContext,
    conn: &mut PgConnection,
    tenant: &str,
    reference: &str,
) -> Result<Duties> {
    let splits = Kind::Splits.readable(h);
    let withheld = if splits { Vec::new() } else { vec!["splits"] };
    let projection = veyndo_orders::ports::kernel()?
        .rebuild_order_projection(&mut *conn, tenant, reference)
        .await?;
    let Some(mut projection) = projection else {
        find_order_document(conn, tenant, reference)
            .await?
            .ok_or_else(|| Error(StatusCode::NOT_FOUND, "Order not found".into()))?;
        return Ok(Duties {
            order_id: reference.into(),
            agreed: false,
            model: None,
            open: 0,
            obligations: Vec::new(),
            parts: Vec::new(),
            after_payout: Vec::new(),
            create: Vec::new(),
            withheld,
        });
    };
    let sold = order_of(&projection.agreement);
    let document = find_order_document(&mut *conn, tenant, sold).await?;
    if let Some(document) = &document {
        projection.obligations.retain(|(_, node)| {
            !is_open(node.state) || !stays_at_register(document, &node.type_uri)
        });
    }
    let agreement = &projection.agreement;
    let order = order_of(agreement);
    let quote = PgKernelStore::get_quote_in_conn(&mut *conn, tenant, &agreement.quote_id)
        .await
        .map_err(map_kernel_err)?;
    let revision = get_agreement(&mut *conn, tenant, &mirror_of(agreement))
        .await?
        .map_or_else(
            || settlement_revision(agreement, &projection.obligations),
            |row| row.revision,
        );
    let (settings, _) = super::shop_settings(&a.core, tenant).await?;
    let active = ActiveModels::read(&mut *conn, tenant, &settings.active_business_models).await?;
    let moments = moments(&mut *conn, tenant, &agreement.id).await?;
    let now = economic_time::seconds(&mut *conn, tenant).await?;
    let records = Records::read(&mut *conn, tenant, order, &active, h).await?;
    let may = member(h);
    let steps = Steps {
        member: &may,
        records: &records,
        new: NewRecord {
            order,
            currency: &quote.currency,
            currency_scale: i16::from(scale(&quote.currency).unwrap_or(2)),
            total_minor: quote.total_minor,
        },
        revision,
        splits,
        now,
    };
    let key = [agreement.idempotency_key.clone()];
    let reader = Reader {
        locale: header(h, "x-commerce-locale").unwrap_or_default(),
        main: &settings.main_locale,
    };
    let names = SoldNames::of_orders(&mut *conn, tenant, &[order.to_string()], reader)
        .await?
        .with_agreements(&mut *conn, tenant, &key, reader)
        .await?;
    let partners = match stated(&mut *conn, tenant, agreement).await? {
        Some(shares) => shares.parties(),
        None => records.partners(),
    };
    let sale = (agreement, document.as_ref());
    let parts = parts_of(conn, tenant, sale, (&records, &may)).await?;
    let open = open_count(&projection.obligations);
    let create = if open == 0 {
        Vec::new()
    } else {
        additions(&steps, &active)
    };
    Ok(Duties {
        order_id: order.into(),
        agreed: true,
        model: names.titled(order, active.model_name(Some(&agreement.model_lock_id))),
        open,
        obligations: duties(&projection, &moments, (&records, &partners), &steps),
        parts,
        after_payout: records.after_payout(),
        create,
        withheld,
    })
}

/// What the member can add to an order that is not done, as far as an active model promises it.
fn additions(steps: &Steps<'_>, active: &ActiveModels) -> Vec<Offer> {
    let new = |kind, offer: &dyn Fn(Offers<'_>) -> Vec<Offer>| {
        if active.all_names(kind).is_some() {
            offer(Offers::new(steps.member))
        } else {
            Vec::new()
        }
    };
    let mut list = new(Kind::Entitlements, &|offers| steps.new.access(offers));
    list.extend(new(Kind::Rentals, &|offers| steps.new.rental(offers)));
    if steps.splits && steps.records.splits.is_empty() {
        list.extend(new(Kind::Splits, &|offers| steps.new.split(offers)));
    }
    list
}

/// `GET /api/merchant/commerce/orders/{id}/obligations`
pub(super) async fn obligations_http(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Duties>> {
    let tenant = merchant(&a, &h)?;
    let mut tx = a.core.db.begin_read_snapshot().await?;
    let mut duties = read(&a, &h, &mut tx, &tenant, &id).await?;
    tx.commit().await?;
    let shares = duties.after_payout.iter_mut().map(|one| &mut one.share);
    name_people(&a.core, &tenant, shares).await?;
    Ok(Json(duties))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(key: &str, type_uri: &str, state: ObligationState) -> (String, ObligationNode) {
        let line = key.strip_suffix(":hand_over");
        let node = json!({"nodeKey": key, "debtorParty": "merchant", "creditorParty": "buyer", "typeUri": type_uri,
            "payload": {"line": line}});
        let mut node: ObligationNode = serde_json::from_value(node).expect("an obligation");
        node.state = state;
        (format!("agr:{key}"), node)
    }

    #[test]
    fn a_hire_with_a_handover_of_its_own_is_only_taken_back() {
        use ObligationState::{Pending, Ready, Satisfied};
        let loan = "veyndo:commitment:loan_and_return";
        let lent = node("hire:loan", loan, Ready);
        for (state, waits) in [(Ready, true), (Pending, true), (Satisfied, false)] {
            let nodes = [
                node("other:loan:hand_over", HAND_OVER_RENTAL, Ready),
                node("hire:loan:hand_over", HAND_OVER_RENTAL, state),
                lent.clone(),
            ];
            let first = handover_before(&nodes, &lent.1).map(|one| one.node_key.as_str());
            assert_eq!(first, waits.then_some("hire:loan:hand_over"), "{state:?}");
        }
        assert!(handover_before(std::slice::from_ref(&lent), &lent.1).is_none());
        assert!(!rental_step(loan, "handover", true) && rental_step(loan, "return_clean", true));
        assert!(
            rental_step(loan, "handover", false),
            "one step lends and takes back"
        );
        assert!(rental_step(HAND_OVER_RENTAL, "handover", true));
    }
}
