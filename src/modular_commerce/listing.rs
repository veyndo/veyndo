//! The records of the business models as paged lists: which records belong to an active model, how many there are, and what the signed-in member may do with each.
use super::offers::{self, Offer};
use super::{internal, permission, published_model};
use crate::foundation::{App, merchant};
use crate::ports::orders_kernel::capacity;
use axum::Json;
use axum::extract::{Path, Query, State};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use veyndo_core::record_page::{NO_MODEL, RecordFilter, RecordPage};
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Result, bad, economic_time, uid};
use veyndo_identity::permit;
use veyndo_inventory::store::record_lists as windows;
use veyndo_orders::store::commerce_models::list_model_definitions;
use veyndo_orders::store::payment_ledger::order_numbers;
use veyndo_orders::store::record_lists as orders;
use veyndo_payments::service::payout_provider;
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

    fn named(name: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
            .ok_or_else(|| bad("Unknown kind of record"))
    }

    fn states(self) -> &'static [&'static str] {
        match self {
            Self::Rentals => &["reserved", "handed_over", "returned", "damaged", "closed"],
            Self::Entitlements => &["pending", "active", "suspended", "expired", "revoked"],
            Self::Reservations => &["tentative", "committed", "consumed", "released"],
            Self::Pools => &[],
            Self::Usage => &["open", "rated"],
            Self::Splits => &["open", "released", "refunded"],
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

    /// The names that stand for no model here: not those of a model the shop itself has active.
    fn unnamed(&self) -> impl Iterator<Item = String> + '_ {
        UNNAMED
            .iter()
            .filter(|name| !self.0.iter().any(|(id, _)| id == *name))
            .map(ToString::to_string)
    }

    /// The model a lock names, as the lists of the active models show it. A lock is named `<model>@<version>`, with the
    /// shape of the order's lines after a `+`.
    pub(super) fn model_name(&self, lock: Option<&str>) -> Option<ModelName> {
        let (id, version) = lock?.split_once('@')?;
        self.named(id, version.split('+').next().unwrap_or(version))
    }

    fn named(&self, id: &str, version: &str) -> Option<ModelName> {
        (!self.unnamed().any(|name| name == id)).then(|| ModelName {
            id: id.into(),
            version: version.into(),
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
    kind: Option<String>,
    /// The id of a business model, `active` for every active one, or `unassigned` for records whose order names none.
    model: Option<String>,
    /// One state or several, separated by commas.
    state: Option<String>,
    order: Option<String>,
    query: Option<String>,
    /// Only records whose agreed end lies before this moment, in seconds since 1970.
    ends_before: Option<i64>,
    after: Option<String>,
    limit: Option<i64>,
}

impl RecordQuery {
    fn filter(&self, kind: Kind, active: &ActiveModels) -> Result<RecordFilter> {
        let text = |value: &Option<String>| {
            value
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(ToString::to_string)
        };
        let states = text(&self.state).map(|states| {
            let states: Vec<String> = states.split(',').map(|s| s.trim().into()).collect();
            states
        });
        if let Some(unknown) = states
            .iter()
            .flatten()
            .find(|state| !kind.states().contains(&state.as_str()))
        {
            return Err(bad(format!("{} have no state {unknown}", kind.name())));
        }
        let model = text(&self.model);
        if kind == Kind::Pools && (model.is_some() || self.order.is_some()) {
            return Err(bad(
                "A pool serves every model and order; it has neither filter",
            ));
        }
        if self.ends_before.is_some() && !matches!(kind, Kind::Rentals | Kind::Reservations) {
            return Err(bad(format!("{} have no agreed end", kind.name())));
        }
        let limit = self.limit.unwrap_or(PAGE);
        if !(1..=LARGEST_PAGE).contains(&limit) {
            return Err(bad("A page has 1 to 100 records"));
        }
        Ok(RecordFilter {
            models: model.map(|model| active.names(kind, &model)),
            states,
            order: text(&self.order),
            text: text(&self.query),
            ends_before: self.ends_before,
            after: text(&self.after),
            limit,
        })
    }
}

/// The model of a record as its agreement names it.
#[derive(Clone, Debug, Serialize)]
pub(super) struct ModelName {
    id: String,
    version: String,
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
    pub(super) order_id: String,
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

/// One page of any kind.
#[derive(Serialize)]
#[serde(untagged)]
enum Elements {
    Rentals(Vec<Row<orders::RentalRecord>>),
    Entitlements(Vec<Row<orders::EntitlementRecord>>),
    Reservations(Vec<Row<windows::ReservationRecord>>),
    Pools(Vec<Row<windows::PoolRecord>>),
    Usage(Vec<Row<usage_periods::PeriodRecord>>),
    Splits(Vec<Row<SplitRow>>),
    Agreements(Vec<Row<orders::AgreementRecord>>),
}

impl Elements {
    /// The orders the page names. A meter without an order names its subscription, which is no order then.
    fn orders(&self) -> Vec<String> {
        let mut orders: Vec<String> = match self {
            Self::Rentals(rows) => rows.iter().map(|r| r.record.order_id.clone()).collect(),
            Self::Entitlements(rows) => rows.iter().map(|r| r.record.order_id.clone()).collect(),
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
    provider: bool,
) -> Row<SplitRow> {
    Row {
        model: active.model_name(row.model_lock.as_deref()),
        actions: offers::split(member, &row),
        record: SplitRow {
            shares: offers::shares(member, &row, provider),
            order_id: row.order_id,
            currency: row.currency,
            currency_scale: row.currency_scale,
            gross_minor: row.gross_minor,
            refunded_minor: row.refunded_minor,
            revision: row.revision,
            state: row.state,
            created_at: row.created_at,
        },
    }
}

/// The amounts of a metered period are for members who may read payments.
fn without_amounts(row: &mut usage_periods::PeriodRecord) {
    row.total_minor = None;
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
    h: &RequestContext,
) -> Result<RecordListing> {
    let may = member(h);
    let may: offers::Member<'_> = &may;
    let (mut withheld, mut payout_provider, mut create) = (Vec::new(), None, Vec::new());
    let (elements, total, next_cursor) = match kind {
        Kind::Rentals => {
            let page = orders::rentals(&mut *conn, tenant, filter).await?;
            let model = |r: &orders::RentalRecord| active.model_name(r.model_lock.as_deref());
            let (list, total, next) = rows(page, model, |r| offers::rental(may, r));
            (Elements::Rentals(list), total, next)
        }
        Kind::Entitlements => {
            let page = orders::entitlements(&mut *conn, tenant, filter).await?;
            let now = economic_time::seconds(&mut *conn, tenant).await?;
            let model = |r: &orders::EntitlementRecord| active.model_name(r.model_lock.as_deref());
            let (list, total, next) = rows(page, model, |r| offers::entitlement(may, r, now));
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
            let provider = payout_provider::connected(&mut *conn, tenant).await?;
            payout_provider = Some(provider);
            let page = split_list::splits(&mut *conn, tenant, filter).await?;
            let list = page.elements.into_iter();
            let list = list
                .map(|row| split_row(may, active, row, provider))
                .collect();
            (Elements::Splits(list), page.total, page.next_cursor)
        }
        Kind::Agreements => {
            let page = orders::agreements(&mut *conn, tenant, filter).await?;
            let model = |r: &orders::AgreementRecord| active.named(&r.model_id, &r.model_version);
            let (list, total, next) = rows(page, model, |r| offers::agreement(may, r));
            (Elements::Agreements(list), total, next)
        }
    };
    Ok(RecordListing {
        order_numbers: order_numbers(conn, tenant, &elements.orders()).await?,
        kind: kind.name(),
        model: None,
        includes_unassigned: false,
        total,
        elements,
        next_cursor,
        create,
        withheld,
        payout_provider,
    })
}

/// Whether the signed-in member holds the right of an operation. The operation checks it again when it runs.
pub(super) fn member(h: &RequestContext) -> impl Fn(&str) -> bool + Sync + '_ {
    |operation| permission(operation).is_some_and(|right| permit(h, right).is_ok())
}

/// One page of a kind of record of the shop. Every read shares one snapshot, so the number and the page agree.
async fn list_records(
    a: &App,
    h: &RequestContext,
    tenant: &str,
    kind: &str,
    query: &RecordQuery,
) -> Result<RecordListing> {
    let kind = Kind::named(kind)?;
    for right in kind.rights() {
        permit(h, right)?;
    }
    let (settings, _) = super::shop_settings(&a.core, tenant).await?;
    let mut tx = a.core.db.begin_read_snapshot().await?;
    let active = ActiveModels::read(&mut tx, tenant, &settings.active_business_models).await?;
    let filter = query.filter(kind, &active)?;
    let mut listing = read(&mut tx, tenant, kind, &filter, &active, h).await?;
    tx.commit().await?;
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
            "endsBefore": {"type": "integer", "description": "Only rentals and reservations whose agreed end lies before this moment, in seconds since 1970."},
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
    let page = list_records(a, h, tenant, kind, &query).await?;
    serde_json::to_value(page).map_err(internal)
}

/// `GET /api/merchant/commerce/records/{kind}`
pub(super) async fn records_http(
    State(a): State<App>,
    h: RequestContext,
    Path(kind): Path<String>,
    Query(query): Query<RecordQuery>,
) -> Result<Json<RecordListing>> {
    let tenant = merchant(&a, &h)?;
    Ok(Json(list_records(&a, &h, &tenant, &kind, &query).await?))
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

    fn models(list: &[(&str, &[&str])]) -> ActiveModels {
        ActiveModels(
            list.iter()
                .map(|(id, promises)| {
                    let promises = promises.iter().map(ToString::to_string).collect();
                    (id.to_string(), promises)
                })
                .collect(),
        )
    }

    #[test]
    fn a_record_without_a_model_belongs_to_the_only_model_that_promises_it() {
        let one = models(&[
            ("tool-rental", &["loan_and_return"]),
            ("music", &["grant_access"]),
        ]);
        assert_eq!(
            one.names(Kind::Rentals, "tool-rental"),
            ["tool-rental", "", "offer-lines", "dtc-retail"]
        );
        assert_eq!(one.names(Kind::Rentals, "music"), ["music"]);
        let two = models(&[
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
        let retail = models(&[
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
        let none = models(&[]);
        let refused = |kind, query: RecordQuery| query.filter(kind, &none).is_err();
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
        let none = models(&[]);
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
