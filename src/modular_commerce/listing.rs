//! The records of the business models as paged lists: which records belong to an active model, how many there are, and what the signed-in member may do with each.
use super::due_days::{self, DueDay};
use super::offer_texts::Reader;
use super::offers::{self, Offer};
use super::partner_debts::Partners;
use super::sold_names::{LineNames, SoldNames};
use super::{internal, permission, published_model};
use crate::foundation::{App, merchant};
use crate::ports::orders_kernel::capacity;
use axum::Json;
use axum::extract::{Path, Query, State as Shared};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use veyndo_core::record_page::{
    NO_MODEL, RecordFilter, RecordOrder, RecordPage, RecordSort, unknown_page,
};
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::header;
use veyndo_core::store::planning::plan_for_values;
use veyndo_core::{Result, State, bad, economic_time, uid};
use veyndo_customers::store::references::names;
use veyndo_identity::permit;
use veyndo_identity::store::shop_reads::actor_names;
use veyndo_inventory::store::record_lists as windows;
use veyndo_orders::store::commerce_models::list_model_definitions;
use veyndo_orders::store::payment_ledger::order_numbers;
use veyndo_orders::store::record_lists as orders;
use veyndo_orders::store::references::{buyer_names, found_by_text};
use veyndo_payments::domain::payouts::order_of_split;
use veyndo_payments::store::split_list;
use veyndo_pricing::store::usage_periods;
use veyndo_shop::types::settings::BusinessModelRef;

/// The models of orders that name none: goods, and lines that promise more without a model.
const UNNAMED: [&str; 3] = [NO_MODEL, "offer-lines", "dtc-retail"];
/// The filter value for records of such orders.
const UNASSIGNED: &str = "unassigned";
/// The filter value for the records every figure of the dashboard counts: those of the active models together.
const ACTIVE: &str = "active";
const PAGE: i64 = 30;
const LARGEST_PAGE: i64 = 100;

/// A kind of record with its own list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Rentals,
    Entitlements,
    Reservations,
    Pools,
    Usage,
    Splits,
    Agreements,
}

impl Kind {
    pub(super) const ALL: [Self; 7] = [
        Self::Rentals,
        Self::Entitlements,
        Self::Reservations,
        Self::Pools,
        Self::Usage,
        Self::Splits,
        Self::Agreements,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Rentals => "rentals",
            Self::Entitlements => "entitlements",
            Self::Reservations => "reservations",
            Self::Pools => "pools",
            Self::Usage => "usage",
            Self::Splits => "splits",
            Self::Agreements => "agreements",
        }
    }

    pub(super) fn named(name: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
            .ok_or_else(|| bad("Unknown kind of record"))
    }

    pub(super) fn states(self) -> &'static [&'static str] {
        match self {
            Self::Rentals => &["reserved", "handed_over", "returned", "damaged", "closed"],
            Self::Entitlements => &["pending", "active", "suspended", "expired", "revoked"],
            Self::Reservations => &["tentative", "committed", "consumed", "released"],
            Self::Pools => &[],
            Self::Usage => &["open", "rated"],
            Self::Splits => &["open", "released", "to_recover", "refunded"],
            Self::Agreements => &["open", "settled", "cancelled"],
        }
    }

    /// The promises of a model that create this kind of record; none when every model has it.
    fn promises(self) -> Option<&'static [&'static str]> {
        match self {
            Self::Rentals => Some(&["loan_and_return"]),
            Self::Entitlements => Some(&["grant_access"]),
            Self::Reservations | Self::Pools => Some(&["reserve_window", "loan_and_return"]),
            Self::Usage => Some(&["meter_usage"]),
            Self::Splits => Some(&["split_settlement"]),
            Self::Agreements => None,
        }
    }

    /// What the list can be ordered by. Pools are listed by name and periods by the period.
    pub(super) fn sorts(self) -> &'static [RecordSort] {
        match self {
            Self::Rentals | Self::Reservations | Self::Entitlements => {
                &[RecordSort::Created, RecordSort::Start, RecordSort::End]
            }
            Self::Splits | Self::Agreements => &[RecordSort::Created],
            Self::Pools | Self::Usage => &[],
        }
    }

    /// Whether its records have an agreed end a list can be narrowed to.
    pub(super) fn is_due(self) -> bool {
        matches!(self, Self::Rentals | Self::Reservations)
    }

    /// The reasons its records can need attention for.
    pub(super) fn risks(self) -> &'static [&'static str] {
        match self {
            Self::Rentals => &["overdue", "needed", "not_collected"],
            _ => &[],
        }
    }

    /// Money of others needs the payment right next to the order right.
    pub(super) fn rights(self) -> &'static [&'static str] {
        match self {
            Self::Splits => &["orders.read", "payments.read"],
            _ => &["orders.read"],
        }
    }

    /// Whether the member may read the list.
    pub(super) fn readable(self, h: &RequestContext) -> bool {
        self.rights().iter().all(|right| permit(h, right).is_ok())
    }
}

/// The active models of the shop with what each promises.
pub(super) struct ActiveModels(Vec<(String, BTreeSet<String>)>);

impl ActiveModels {
    #[cfg(test)]
    pub(super) fn of(list: &[(&str, &[&str])]) -> Self {
        let promises = |names: &[&str]| names.iter().map(ToString::to_string).collect();
        Self(
            list.iter()
                .map(|(id, names)| (id.to_string(), promises(names)))
                .collect(),
        )
    }

    pub(super) async fn read(
        conn: &mut PgConnection,
        tenant: &str,
        active: &[BusinessModelRef],
    ) -> Result<Self> {
        if active.is_empty() {
            return Ok(Self(Vec::new()));
        }
        let definitions = list_model_definitions(conn, tenant).await?;
        Ok(Self(
            active
                .iter()
                .filter_map(|model| published_model(&definitions, model))
                .map(|(_, profile)| {
                    let promises = profile.commitments.iter().map(|c| c.commitment.clone());
                    (profile.id.clone(), promises.collect())
                })
                .collect(),
        ))
    }

    fn promising(&self, kind: Kind) -> Vec<&str> {
        self.0
            .iter()
            .filter(|(_, promises)| {
                kind.promises()
                    .is_none_or(|wanted| wanted.iter().any(|one| promises.contains(*one)))
            })
            .map(|(id, _)| id.as_str())
            .collect()
    }

    /// What a list of the kind can be narrowed to: each model that promises it, all active ones, or none.
    pub(super) fn choices(&self, kind: Kind) -> Vec<&str> {
        let mut choices = self.promising(kind);
        choices.extend([ACTIVE, UNASSIGNED]);
        choices
    }

    /// The names that stand for no model here: not those of a model the shop itself has active.
    fn unnamed(&self) -> impl Iterator<Item = String> + '_ {
        UNNAMED
            .iter()
            .filter(|name| !self.0.iter().any(|(id, _)| id == *name))
            .map(ToString::to_string)
    }

    /// The model a lock names, as the lists of the active models show it. A lock is named `<model>@<version>`.
    pub(super) fn model_name(&self, lock: Option<&str>) -> Option<ModelName> {
        let (id, version) = lock?.split_once('@')?;
        self.named(id, version)
    }

    /// The version as it was published: after a `+` a lock names the lines or parts of one order, which no reader knows.
    pub(super) fn named(&self, id: &str, version: &str) -> Option<ModelName> {
        let version = version.split('+').next().unwrap_or(version);
        (!self.unnamed().any(|name| name == id)).then(|| ModelName {
            id: id.into(),
            version: version.into(),
            title: None,
        })
    }

    /// The names records of `model` carry. A record whose order names no model belongs to the one active model that
    /// promises this kind; with several such models it belongs to none of them.
    fn names(&self, kind: Kind, model: &str) -> Vec<String> {
        if model == UNASSIGNED {
            return self.unnamed().collect();
        }
        if model == ACTIVE {
            return self.every_name(kind);
        }
        let mut names = vec![model.to_string()];
        if self.promising(kind) == [model] {
            names.extend(self.unnamed());
        }
        names
    }

    /// The names records of any active model carry, also of one that got a record of a kind it does not promise. The
    /// records whose order names no model belong to them as soon as one of them promises the kind.
    fn every_name(&self, kind: Kind) -> Vec<String> {
        let mut names: Vec<String> = self.0.iter().map(|(id, _)| id.clone()).collect();
        if !self.promising(kind).is_empty() {
            names.extend(self.unnamed());
        }
        names
    }

    /// The names behind a figure of the kind; none when no active model promises it, and then there is no figure.
    pub(super) fn all_names(&self, kind: Kind) -> Option<Vec<String>> {
        (!self.promising(kind).is_empty()).then(|| self.every_name(kind))
    }
}

/// What a list is asked for.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RecordQuery {
    /// The kind for the operation; the route names it in its path.
    pub(super) kind: Option<String>,
    /// The id of a business model, `active` for every active one, or `unassigned` for records whose order names none.
    pub(super) model: Option<String>,
    /// One state or several, separated by commas.
    pub(super) state: Option<String>,
    pub(super) order: Option<String>,
    pub(super) query: Option<String>,
    /// Only records whose agreed end lies at this moment or later, in seconds since 1970.
    pub(super) ends_from: Option<i64>,
    /// Only records whose agreed end lies before this moment, in seconds since 1970.
    pub(super) ends_before: Option<i64>,
    /// Only records whose agreed end is `overdue`, `today`, `tomorrow` or within the `week`, in the time zone `zone`.
    pub(super) due: Option<String>,
    pub(super) zone: Option<String>,
    /// Only records that need attention: one reason or several, separated by commas.
    pub(super) risk: Option<String>,
    pub(super) sort: Option<String>,
    /// `asc` or `desc`.
    pub(super) direction: Option<String>,
    pub(super) after: Option<String>,
    pub(super) limit: Option<i64>,
}

fn text(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToString::to_string)
}

/// The words of a list that are separated by commas, each one of `known`.
fn words(value: &Option<String>, known: &[&str], refuse: &str) -> Result<Option<Vec<String>>> {
    let Some(value) = text(value) else {
        return Ok(None);
    };
    let words: Vec<String> = value.split(',').map(|word| word.trim().into()).collect();
    match words.iter().find(|word| !known.contains(&word.as_str())) {
        Some(unknown) => Err(bad(format!("{refuse} {unknown}"))),
        None => Ok(Some(words)),
    }
}

impl RecordQuery {
    /// The order the list is asked for; the newest first without one.
    fn sorted(&self, kind: Kind) -> Result<RecordOrder> {
        let by = match text(&self.sort) {
            None => RecordSort::default(),
            Some(name) => *kind
                .sorts()
                .iter()
                .find(|sort| sort.name() == name)
                .ok_or_else(|| bad(format!("{} cannot be ordered by {name}", kind.name())))?,
        };
        match text(&self.direction).as_deref() {
            Some("asc") if !kind.sorts().is_empty() => Ok(RecordOrder {
                by,
                ascending: true,
            }),
            None | Some("desc") => Ok(RecordOrder {
                by,
                ascending: false,
            }),
            Some(_) => Err(bad("Invalid sort direction")),
        }
    }

    /// The agreed ends the list is narrowed to.
    fn ends(&self, kind: Kind, now: DateTime<Utc>) -> Result<(Option<i64>, Option<i64>)> {
        let due = text(&self.due);
        if !kind.is_due() && (due.is_some() || self.ends_from.or(self.ends_before).is_some()) {
            return Err(bad(format!("{} have no agreed end", kind.name())));
        }
        let Some(due) = due else {
            return Ok((self.ends_from, self.ends_before));
        };
        if self.ends_from.or(self.ends_before).is_some() {
            return Err(bad("Name either a day in words or its moments"));
        }
        let day = DueDay::named(&due).ok_or_else(|| bad(format!("Unknown day {due}")))?;
        let zone = due_days::zone(text(&self.zone).as_deref())?;
        let (from, before) = day.span(now, zone);
        Ok((from, Some(before)))
    }

    /// What the list reads; `now` is the economic time of the shop, which a day in words counts from.
    pub(super) fn filter(
        &self,
        kind: Kind,
        active: &ActiveModels,
        now: DateTime<Utc>,
    ) -> Result<RecordFilter> {
        let states = words(
            &self.state,
            kind.states(),
            &format!("{} have no state", kind.name()),
        )?;
        let risks = words(
            &self.risk,
            kind.risks(),
            &format!("{} have no reason for attention", kind.name()),
        )?;
        let model = text(&self.model);
        if kind == Kind::Pools && (model.is_some() || self.order.is_some()) {
            return Err(bad(
                "A pool serves every model and order; it has neither filter",
            ));
        }
        let limit = self.limit.unwrap_or(PAGE);
        if !(1..=LARGEST_PAGE).contains(&limit) {
            return Err(bad("A page has 1 to 100 records"));
        }
        let (ends_from, ends_before) = self.ends(kind, now)?;
        Ok(RecordFilter {
            models: model.map(|model| active.names(kind, &model)),
            states,
            orders: text(&self.order).map(|order| vec![order]),
            text: text(&self.query),
            found: Vec::new(),
            party: None,
            ends_from,
            ends_before,
            risks,
            sorted: self.sorted(kind)?,
            after: text(&self.after),
            limit,
        })
    }
}

/// The model of a record as its agreement and the buyer's order name it.
#[derive(Clone, Debug, Serialize)]
pub(super) struct ModelName {
    pub(super) id: String,
    version: String,
    /// What its offer was called when the record was sold; none for an offer without a name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) title: Option<String>,
}

/// A record with its model and what the member can do with it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Row<T> {
    #[serde(flatten)]
    pub(super) record: T,
    model: Option<ModelName>,
    pub(super) actions: Vec<Offer>,
}

/// A split with its shares, each with its own steps.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SplitRow {
    /// The name of the split: its order, or the billed period of one.
    reference: String,
    pub(super) order_id: String,
    /// The period of metered use whose payment it divides; none for the price of the order.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) period_key: Option<String>,
    pub(super) currency: String,
    currency_scale: i16,
    gross_minor: i64,
    refunded_minor: i64,
    revision: i64,
    state: String,
    created_at: i64,
    pub(super) shares: Vec<offers::Share>,
}

impl SplitRow {
    /// Whether no share waits to be paid out.
    pub(super) fn is_paid(&self) -> bool {
        self.state != "open"
    }
}

/// An access right under the names people know: what was bought and who may use it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Access {
    #[serde(flatten)]
    record: orders::EntitlementRecord,
    /// The product the right was bought with; none for a right somebody gave by hand.
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    /// The name of the holder; none where the member may not read it or nobody has the reference as an account.
    #[serde(skip_serializing_if = "Option::is_none")]
    holder_name: Option<String>,
}

/// One page of any kind.
#[derive(Serialize)]
#[serde(untagged)]
enum Elements {
    Rentals(Vec<Row<orders::RentalRecord>>),
    Entitlements(Vec<Row<Access>>),
    Reservations(Vec<Row<windows::ReservationRecord>>),
    Pools(Vec<Row<windows::PoolRecord>>),
    Usage(Vec<Row<usage_periods::PeriodRecord>>),
    Splits(Vec<Row<SplitRow>>),
    Agreements(Vec<Row<orders::AgreementRecord>>),
}

impl Elements {
    /// Every record that belongs to a model, with the order it was sold in or the agreement it stands for.
    fn name_models(&mut self, names: &SoldNames) {
        fn each<T>(
            rows: &mut [Row<T>],
            names: &SoldNames,
            sold_in: impl Fn(&T) -> Option<&String>,
        ) {
            for row in rows {
                if let (Some(model), Some(sold_in)) = (&mut row.model, sold_in(&row.record)) {
                    model.title = names.name(sold_in, &model.id).map(ToString::to_string);
                }
            }
        }
        match self {
            Self::Rentals(rows) => each(rows, names, |r| Some(&r.order_id)),
            Self::Entitlements(rows) => each(rows, names, |r| Some(&r.record.order_id)),
            Self::Reservations(rows) => each(rows, names, |r| r.order_id.as_ref()),
            Self::Pools(_) => {}
            Self::Usage(rows) => each(rows, names, |r| Some(&r.subscription_id)),
            Self::Splits(rows) => each(rows, names, |r| Some(&r.order_id)),
            Self::Agreements(rows) => each(rows, names, |r| {
                Some(r.order_id.as_ref().unwrap_or(&r.agreement_id))
            }),
        }
    }

    /// The agreements on the page that no order stands for.
    fn agreements_by_hand(&self) -> Vec<String> {
        let Self::Agreements(rows) = self else {
            return Vec::new();
        };
        rows.iter()
            .filter(|row| row.record.order_id.is_none())
            .map(|row| row.record.agreement_id.clone())
            .collect()
    }

    /// The orders the page names. A meter without an order names its subscription, which is no order then.
    fn orders(&self) -> Vec<String> {
        let mut orders: Vec<String> = match self {
            Self::Rentals(rows) => rows.iter().map(|r| r.record.order_id.clone()).collect(),
            Self::Entitlements(rows) => (rows.iter())
                .map(|r| r.record.record.order_id.clone())
                .collect(),
            Self::Reservations(rows) => rows
                .iter()
                .filter_map(|r| r.record.order_id.clone())
                .collect(),
            Self::Pools(_) => Vec::new(),
            Self::Usage(rows) => rows
                .iter()
                .map(|r| r.record.subscription_id.clone())
                .collect(),
            Self::Splits(rows) => rows.iter().map(|r| r.record.order_id.clone()).collect(),
            Self::Agreements(rows) => rows
                .iter()
                .filter_map(|r| r.record.order_id.clone())
                .collect(),
        };
        orders.sort_unstable();
        orders.dedup();
        orders
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RecordListing {
    kind: &'static str,
    model: Option<String>,
    /// Whether the model's list also holds records whose order names no model.
    includes_unassigned: bool,
    total: i64,
    elements: Elements,
    next_cursor: Option<String>,
    /// The number of each order of the shop that the page names. A record can also carry a reference from outside.
    order_numbers: HashMap<String, Option<String>>,
    /// The time of the shop in seconds, for filters and labels that depend on it.
    now: i64,
    /// What the member can add next to the list.
    create: Vec<Offer>,
    /// Values of the records that the member's rights leave out.
    withheld: Vec<&'static str>,
    /// Whether a connected provider can pay shares out; only for splits.
    #[serde(skip_serializing_if = "Option::is_none")]
    payout_provider: Option<bool>,
}

fn rows<T>(
    page: RecordPage<T>,
    model: impl Fn(&T) -> Option<ModelName>,
    actions: impl Fn(&T) -> Vec<Offer>,
) -> (Vec<Row<T>>, i64, Option<String>) {
    let elements = page
        .elements
        .into_iter()
        .map(|record| Row {
            model: model(&record),
            actions: actions(&record),
            record,
        })
        .collect();
    (elements, page.total, page.next_cursor)
}

pub(super) fn split_row(
    member: offers::Member<'_>,
    active: &ActiveModels,
    row: split_list::SplitRecord,
    partners: &Partners,
) -> Result<Row<SplitRow>> {
    let (order, period) = order_of_split(&row.order_id);
    let (order_id, period_key) = (order.to_owned(), period.map(str::to_owned));
    Ok(Row {
        model: active.model_name(row.model_lock.as_deref()),
        actions: offers::split(member, &row),
        record: SplitRow {
            shares: offers::shares(member, &row, partners)?,
            reference: row.order_id,
            order_id,
            period_key,
            currency: row.currency,
            currency_scale: row.currency_scale,
            gross_minor: row.gross_minor,
            refunded_minor: row.refunded_minor,
            revision: row.revision,
            state: row.state,
            created_at: row.created_at,
        },
    })
}

/// Names who recorded the repayments of these shares.
pub(super) async fn name_people<'a>(
    a: &State,
    tenant: &str,
    shares: impl Iterator<Item = &'a mut offers::Share>,
) -> Result<()> {
    let mut repayments: Vec<_> = shares.flat_map(|share| &mut share.repayments).collect();
    if repayments.is_empty() {
        return Ok(());
    }
    let people: Vec<String> = repayments
        .iter()
        .map(|one| one.recorded_by.clone())
        .collect();
    let names = actor_names(a, tenant, &people).await?;
    for one in &mut repayments {
        one.recorded_by_name = names.get(&one.recorded_by).cloned();
    }
    Ok(())
}

/// The amounts of a metered period are for members who may read payments.
fn without_amounts(row: &mut usage_periods::PeriodRecord) {
    row.total_minor = None;
    row.paid_minor = None;
    row.positions = None;
}

/// The metered periods as the member may read them, and whether their amounts are left out.
pub(super) async fn metered(
    conn: &mut PgConnection,
    tenant: &str,
    filter: &RecordFilter,
    h: &RequestContext,
) -> Result<(RecordPage<usage_periods::PeriodRecord>, bool)> {
    let mut page = usage_periods::periods(conn, tenant, filter).await?;
    let withheld = permit(h, "payments.read").is_err();
    if withheld {
        page.elements.iter_mut().for_each(without_amounts);
    }
    Ok((page, withheld))
}

async fn read(
    conn: &mut PgConnection,
    tenant: &str,
    kind: Kind,
    filter: &RecordFilter,
    active: &ActiveModels,
    (h, reader): (&RequestContext, Reader<'_>),
) -> Result<RecordListing> {
    let may = member(h);
    let may: offers::Member<'_> = &may;
    let (mut withheld, mut payout_provider, mut create) = (Vec::new(), None, Vec::new());
    let now = economic_time::seconds(&mut *conn, tenant).await?;
    let (mut elements, total, next_cursor) = match kind {
        Kind::Rentals => {
            let page = orders::rentals(&mut *conn, tenant, filter).await?;
            let model = |r: &orders::RentalRecord| active.model_name(r.model_lock.as_deref());
            let (list, total, next) = rows(page, model, |r| offers::rental(may, r));
            (Elements::Rentals(list), total, next)
        }
        Kind::Entitlements => {
            let page = orders::entitlements(&mut *conn, tenant, filter).await?;
            let model = |r: &orders::EntitlementRecord| active.model_name(r.model_lock.as_deref());
            let (list, total, next) = rows(page, model, |r| offers::entitlement(may, r, now));
            let list = named_access(&mut *conn, tenant, list, (h, reader)).await?;
            (Elements::Entitlements(list), total, next)
        }
        Kind::Reservations => {
            let page = windows::reservations(&mut *conn, tenant, filter).await?;
            let model = |r: &windows::ReservationRecord| active.model_name(r.model_lock.as_deref());
            let (list, total, next) = rows(page, model, |r| offers::reservation(may, r));
            (Elements::Reservations(list), total, next)
        }
        Kind::Pools => {
            create = offers::new_pool(may);
            let mut page = windows::pools(&mut *conn, tenant, filter).await?;
            capacity::count_kernel_only(&mut *conn, tenant, &mut page.elements).await?;
            let (list, total, next) = rows(page, |_| None, |r| offers::pool(may, r));
            (Elements::Pools(list), total, next)
        }
        Kind::Usage => {
            let (page, without) = metered(&mut *conn, tenant, filter, h).await?;
            if without {
                withheld.push("amounts");
            }
            let model =
                |r: &usage_periods::PeriodRecord| active.model_name(r.model_lock.as_deref());
            let (list, total, next) = rows(page, model, |r| offers::period(may, r, &uid()));
            (Elements::Usage(list), total, next)
        }
        Kind::Splits => {
            let page = split_list::splits(&mut *conn, tenant, filter).await?;
            let partners = Partners::read(&mut *conn, tenant, &page.elements).await?;
            payout_provider = Some(partners.provider);
            let list = page.elements.into_iter();
            let list = list
                .map(|row| split_row(may, active, row, &partners))
                .collect::<Result<_>>()?;
            (Elements::Splits(list), page.total, page.next_cursor)
        }
        Kind::Agreements => {
            let page = orders::agreements(&mut *conn, tenant, filter).await?;
            let model = |r: &orders::AgreementRecord| active.named(&r.model_id, &r.model_version);
            let (list, total, next) = rows(page, model, |r| offers::agreement(may, r));
            (Elements::Agreements(list), total, next)
        }
    };
    let orders = elements.orders();
    let names = SoldNames::of_orders(&mut *conn, tenant, &orders, reader)
        .await?
        .with_agreements(&mut *conn, tenant, &elements.agreements_by_hand(), reader)
        .await?;
    elements.name_models(&names);
    Ok(RecordListing {
        order_numbers: order_numbers(conn, tenant, &orders).await?,
        kind: kind.name(),
        model: None,
        includes_unassigned: false,
        total,
        elements,
        next_cursor,
        now,
        create,
        withheld,
        payout_provider,
    })
}

/// The access rights with the names of their products and holders. The name of a person is for members who may read it.
async fn named_access(
    conn: &mut PgConnection,
    tenant: &str,
    rows: Vec<Row<orders::EntitlementRecord>>,
    (h, reader): (&RequestContext, Reader<'_>),
) -> Result<Vec<Row<Access>>> {
    let sold: Vec<String> = rows.iter().map(|r| r.record.order_id.clone()).collect();
    let lines = LineNames::of_orders(&mut *conn, tenant, &sold, reader).await?;
    let (mut accounts, mut buyers) = (HashMap::new(), HashMap::new());
    if permit(h, "customers.pii").is_ok() {
        let holders: Vec<String> = rows.iter().map(|r| r.record.holder_id.clone()).collect();
        accounts.extend(names(&mut *conn, tenant, &holders).await?);
        let bought = buyer_names(&mut *conn, tenant, &sold).await?.into_iter();
        buyers.extend(bought.filter_map(|buyer| Some((buyer.order, buyer.name?))));
    }
    let name = |row: Row<orders::EntitlementRecord>| {
        let right = row.record;
        // Who ordered without an account holds the right through the cart; the order names the person.
        let holder_name = if right.holder_id.starts_with("cart:") {
            buyers.get(&right.order_id)
        } else {
            accounts.get(&right.holder_id)
        };
        Row {
            model: row.model,
            actions: row.actions,
            record: Access {
                title: lines.of_right(&right.order_id, &right.id),
                holder_name: holder_name.cloned(),
                record: right,
            },
        }
    };
    Ok(rows.into_iter().map(name).collect())
}

/// Whether the signed-in member holds the right of an operation. The operation checks it again when it runs.
pub(super) fn member(h: &RequestContext) -> impl Fn(&str) -> bool + Sync + '_ {
    |operation| permission(operation).is_some_and(|right| permit(h, right).is_ok())
}

/// One page of a kind of record of the shop. Every read shares one snapshot, so the number and the page agree.
pub(super) async fn list_records(
    a: &State,
    h: &RequestContext,
    tenant: &str,
    kind: &str,
    query: &RecordQuery,
) -> Result<RecordListing> {
    let kind = Kind::named(kind)?;
    for right in kind.rights() {
        permit(h, right)?;
    }
    let (settings, _) = super::shop_settings(a, tenant).await?;
    let mut tx = a.db.begin_read_snapshot().await?;
    plan_for_values(&mut tx).await?;
    let active = ActiveModels::read(&mut tx, tenant, &settings.active_business_models).await?;
    let now = economic_time::now(&mut *tx, tenant).await?;
    let mut filter = query.filter(kind, &active, now)?;
    if let Some(text) = &filter.text {
        let buyers = permit(h, "customers.pii").is_ok();
        filter.found = found_by_text(&mut tx, tenant, text, buyers).await?;
    }
    let reader = Reader {
        locale: header(h, "x-commerce-locale").unwrap_or_default(),
        main: &settings.main_locale,
    };
    let mut listing = read(&mut tx, tenant, kind, &filter, &active, (h, reader)).await?;
    tx.commit().await?;
    if let Elements::Splits(rows) = &mut listing.elements {
        let shares = rows.iter_mut().flat_map(|row| &mut row.record.shares);
        name_people(a, tenant, shares).await?;
    }
    listing.model.clone_from(&query.model);
    listing.includes_unassigned = filter
        .models
        .is_some_and(|names| names.iter().any(|name| name == NO_MODEL));
    Ok(listing)
}

/// The input of the `commerce.records.list` operation.
pub(super) fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "kind": {"type": "string", "enum": Kind::ALL.map(Kind::name)},
            "model": {"type": "string", "description": "The id of a business model, active for every active one, or unassigned for records whose order names none."},
            "state": {"type": "string", "description": "One state or several, separated by commas."},
            "order": {"type": "string", "description": "The order, or for metered usage the subscription, the records belong to."},
            "query": {"type": "string"},
            "endsFrom": {"type": "integer", "description": "Only rentals and reservations whose agreed end lies at this moment or later, in seconds since 1970."},
            "endsBefore": {"type": "integer", "description": "Only rentals and reservations whose agreed end lies before this moment, in seconds since 1970."},
            "due": {"type": "string", "enum": DueDay::ALL.map(DueDay::name), "description": "Only rentals and reservations whose agreed end is on this day, in the time zone zone."},
            "zone": {"type": "string", "description": "The IANA time zone of due; UTC without one."},
            "risk": {"type": "string", "description": "Only rentals that need attention: overdue, needed for a later booking, or not_collected; several separated by commas."},
            "sort": {"type": "string", "enum": ["created", "start", "end"]},
            "direction": {"type": "string", "enum": ["asc", "desc"]},
            "after": {"type": "string", "description": "The nextCursor of the page before."},
            "limit": {"type": "integer", "minimum": 1, "maximum": LARGEST_PAGE}
        },
        "required": ["kind"],
        "additionalProperties": false
    })
}

/// The operation `commerce.records.list`: the same page, with the kind among its arguments.
pub(super) async fn invoke(
    a: &App,
    h: &RequestContext,
    tenant: &str,
    arguments: &Value,
) -> Result<Value> {
    let query: RecordQuery =
        serde_json::from_value(arguments.clone()).map_err(|e| bad(e.to_string()))?;
    let kind = query.kind.as_deref().unwrap_or_default();
    let page = list_records(&a.core, h, tenant, kind, &query).await?;
    serde_json::to_value(page).map_err(internal)
}

/// `GET /api/merchant/commerce/records/{kind}`
pub(super) async fn records_http(
    Shared(a): Shared<App>,
    h: RequestContext,
    Path(kind): Path<String>,
    Query(query): Query<RecordQuery>,
) -> Result<Json<RecordListing>> {
    let tenant = merchant(&a, &h)?;
    Ok(Json(
        list_records(&a.core, &h, &tenant, &kind, &query).await?,
    ))
}

/// The model whose units are asked for and the unit the page starts after.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct UnitsQuery {
    model: Option<String>,
    after: Option<String>,
}

/// A page of the units open periods counted. The cursor names the unit, behind a word no other list uses.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct UnitsPage {
    elements: Vec<usage_periods::OpenUnits>,
    next_cursor: Option<String>,
}

const UNIT: &str = "unit:";

/// `GET /api/merchant/commerce/usage/units`: what the open periods counted so far, per unit.
pub(super) async fn units_http(
    Shared(a): Shared<App>,
    h: RequestContext,
    Query(query): Query<UnitsQuery>,
) -> Result<Json<UnitsPage>> {
    let tenant = merchant(&a, &h)?;
    for right in Kind::Usage.rights() {
        permit(&h, right)?;
    }
    let after = text(&query.after)
        .map(|after| after.strip_prefix(UNIT).map(ToString::to_string))
        .map(|unit| unit.ok_or_else(unknown_page))
        .transpose()?;
    let (settings, _) = super::shop_settings(&a.core, &tenant).await?;
    let mut tx = a.core.db.begin_read_snapshot().await?;
    plan_for_values(&mut tx).await?;
    let active = ActiveModels::read(&mut tx, &tenant, &settings.active_business_models).await?;
    let model = text(&query.model).unwrap_or_else(|| ACTIVE.into());
    let names = active.names(Kind::Usage, &model);
    let (elements, next) =
        usage_periods::open_units(&mut tx, &tenant, Some(&names), after.as_deref()).await?;
    tx.commit().await?;
    Ok(Json(UnitsPage {
        elements,
        next_cursor: next.map(|unit| format!("{UNIT}{unit}")),
    }))
}

/// How many records of each kind the shop has, for the kinds the member may read.
pub(super) async fn totals(
    conn: &mut PgConnection,
    tenant: &str,
    h: &RequestContext,
) -> Result<BTreeMap<&'static str, i64>> {
    let every = RecordFilter::default();
    let mut totals = BTreeMap::new();
    for kind in Kind::ALL.into_iter().filter(|kind| kind.readable(h)) {
        totals.insert(kind.name(), count(conn, tenant, kind, &every).await?);
    }
    Ok(totals)
}

pub(super) async fn count(
    conn: &mut PgConnection,
    tenant: &str,
    kind: Kind,
    filter: &RecordFilter,
) -> Result<i64> {
    match kind {
        Kind::Rentals => orders::count_rentals(conn, tenant, filter).await,
        Kind::Entitlements => orders::count_entitlements(conn, tenant, filter).await,
        Kind::Reservations => windows::count_reservations(conn, tenant, filter).await,
        Kind::Pools => windows::count_pools(conn, tenant, filter).await,
        Kind::Usage => usage_periods::count_periods(conn, tenant, filter).await,
        Kind::Splits => split_list::count_splits(conn, tenant, filter).await,
        Kind::Agreements => orders::count_agreements(conn, tenant, filter).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_without_a_model_belongs_to_the_only_model_that_promises_it() {
        let one = ActiveModels::of(&[
            ("tool-rental", &["loan_and_return"]),
            ("music", &["grant_access"]),
        ]);
        assert_eq!(
            one.names(Kind::Rentals, "tool-rental"),
            ["tool-rental", "", "offer-lines", "dtc-retail"]
        );
        assert_eq!(one.names(Kind::Rentals, "music"), ["music"]);
        let two = ActiveModels::of(&[
            ("tool-rental", &["loan_and_return"]),
            ("bikes", &["loan_and_return"]),
        ]);
        assert_eq!(two.names(Kind::Rentals, "tool-rental"), ["tool-rental"]);
        assert_eq!(
            two.names(Kind::Rentals, UNASSIGNED),
            ["", "offer-lines", "dtc-retail"]
        );
        assert_eq!(two.all_names(Kind::Entitlements), None);
        // Retail without a model of its own names none; as an active model it keeps its records to itself.
        let retail = ActiveModels::of(&[
            ("tool-rental", &["loan_and_return"]),
            ("dtc-retail", &["deliver"]),
        ]);
        assert_eq!(
            retail.names(Kind::Rentals, "tool-rental"),
            ["tool-rental", "", "offer-lines"]
        );
        assert_eq!(retail.names(Kind::Rentals, UNASSIGNED), ["", "offer-lines"]);
        assert_eq!(
            retail.all_names(Kind::Rentals).unwrap_or_default(),
            ["tool-rental", "dtc-retail", "", "offer-lines"]
        );
        let lock = Some("dtc-retail@1.0.0+goods");
        assert!(one.model_name(lock).is_none() && retail.model_name(lock).is_some());
        // A record of an active model counts even when another active model is the one that promises its kind.
        assert_eq!(
            one.all_names(Kind::Rentals).unwrap_or_default()[..2],
            ["tool-rental", "music"]
        );
        assert_eq!(
            two.names(Kind::Entitlements, ACTIVE),
            ["tool-rental", "bikes"]
        );
        assert_eq!(
            two.all_names(Kind::Rentals).map(|names| names.len()),
            Some(5)
        );
    }

    #[test]
    fn a_filter_names_only_what_the_kind_has() {
        let none = ActiveModels::of(&[]);
        let refused = |kind, query: RecordQuery| query.filter(kind, &none, Utc::now()).is_err();
        let state = |state: &str| RecordQuery {
            state: Some(state.into()),
            ..RecordQuery::default()
        };
        assert!(refused(Kind::Rentals, state("returnd")));
        assert!(refused(Kind::Pools, state("open")));
        assert!(!refused(Kind::Rentals, state("returned, damaged")));
        let model = RecordQuery {
            model: Some("tool-rental".into()),
            ..RecordQuery::default()
        };
        assert!(refused(Kind::Pools, model.clone()));
        assert!(!refused(Kind::Splits, model));
        for limit in [0, 101] {
            let limit = Some(limit);
            assert!(refused(
                Kind::Rentals,
                RecordQuery {
                    limit,
                    ..RecordQuery::default()
                }
            ));
        }
        let due = RecordQuery {
            ends_before: Some(1),
            ..RecordQuery::default()
        };
        assert!(refused(Kind::Splits, due.clone()));
        assert!(!refused(Kind::Rentals, due));
    }

    #[test]
    fn the_name_of_a_model_is_read_from_its_lock() {
        let none = ActiveModels::of(&[]);
        let name = none
            .model_name(Some("tool-rental@2.1.0+named.1.rental.1"))
            .unwrap();
        assert_eq!(
            (name.id.as_str(), name.version.as_str()),
            ("tool-rental", "2.1.0")
        );
        assert!(
            none.model_name(Some("offer-lines@1.0.0+named.1.rental.1"))
                .is_none()
        );
        assert!(none.model_name(None).is_none());
    }
}
