//! What the published business means for the person in the shop: the rentals, times, access rights, usage and contracts of their own orders, or, with a company they belong to, those of its units and what the shop pays the company as its partner.
//!
//! The customer session alone decides who asks. A company is answered only to its employees, its orders only as far as
//! their seat reaches, and of a split only the shares of that company: no other partner, buyer or total is named.
use super::listing::{ActiveModels, ModelName};
use super::offer_texts::Reader;
use super::offers;
use super::partner_debts::Partners;
use super::partner_work::{Appointment, appointments};
use super::sold_names::{Granted, LineNames, SoldNames, granted};
use crate::eis_access::Seats;
use crate::foundation::App;
use crate::ports::orders_kernel::parts::window_of;
use axum::Json;
use axum::extract::{Query, State};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use veyndo_core::record_page::{RecordFilter, RecordPage};
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::header;
use veyndo_core::{Error, Result, StatusCode, economic_time};
use veyndo_inventory::store::record_lists as windows;
use veyndo_inventory::store::record_lists::ReservationRecord;
use veyndo_orders::store::order_steps::{OrderStep, steps_of_orders};
use veyndo_orders::store::payment_ledger::{OrderHead, order_heads, order_numbers};
use veyndo_orders::store::record_lists::RentalRecord;
use veyndo_orders::store::{commerce_models as order_store, machine, record_lists, unit_orders};
use veyndo_payments::domain::payouts::ShareState;
use veyndo_payments::domain::payouts::order_of_split;
use veyndo_payments::store::split_list;
use veyndo_pricing::store::metering;

/// The newest records of each kind; `more` names the kinds that have older ones.
const NEWEST: i64 = 100;

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct BuyerQuery {
    /// The company the person acts for; without one the answer is about the person.
    company: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Usage {
    /// The owner's record the usage belongs to: an order or a subscription.
    reference: String,
    period_key: String,
    unit: Option<String>,
    consumed: i64,
    /// What each unit counted, as `{unit, units}`, for a period with several meters.
    meters: Value,
    included: Option<i64>,
    total_minor: Option<i64>,
    currency: Option<String>,
    currency_scale: Option<u8>,
}

/// A rented thing: when it is due back and what of its deposit the shop kept.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rental {
    id: String,
    order_id: String,
    resource_key: String,
    /// The rented thing as the shop calls it in the reader's language.
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    state: String,
    starts_at: Option<i64>,
    due_at: Option<i64>,
    deposit_minor: i64,
    deposit_captured_minor: i64,
    currency: Option<String>,
    currency_scale: Option<u8>,
    model: Option<ModelName>,
}

/// A booked time that belongs to no rental.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Booked {
    id: String,
    order_id: String,
    resource_key: String,
    /// What was booked as the shop calls it in the reader's language.
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    starts_at: i64,
    ends_at: i64,
    quantity: i32,
    state: String,
    model: Option<ModelName>,
}

/// The contract of an order with the version of the business model it was made with.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Contract {
    id: String,
    order_id: String,
    status: String,
    open_obligations: i64,
    created_at: i64,
    model: Option<ModelName>,
}

/// What the shop owes or paid a company as its partner in one order.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PartnerShare {
    order_number: String,
    ordered_at: i64,
    /// The billed period of metered use the share is of; none for a share of the price.
    #[serde(skip_serializing_if = "Option::is_none")]
    period_key: Option<String>,
    order_state: Option<String>,
    role: String,
    share_minor: i64,
    /// What refunds took back from this share; a payout is what is left.
    refunded_minor: i64,
    released: bool,
    /// Whether it waits, was paid out, was refunded before or has to be paid back after the payout.
    state: ShareState,
    #[serde(skip_serializing_if = "Option::is_none")]
    owed_back_minor: Option<i64>,
    /// What the partner paid back or was deducted from another payout.
    #[serde(skip_serializing_if = "Option::is_none")]
    repaid_minor: Option<i64>,
    /// What this payout was less because the partner owed it from other orders.
    #[serde(skip_serializing_if = "Option::is_none")]
    set_off_minor: Option<i64>,
    currency: String,
    currency_scale: i16,
    model: Option<ModelName>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct BuyerCommerce {
    entitlements: Vec<Granted<order_store::OwnedEntitlement>>,
    usage: Vec<Usage>,
    rentals: Vec<Rental>,
    reservations: Vec<Booked>,
    agreements: Vec<Contract>,
    /// Only with a company, and only for an employee who may see its payouts.
    #[serde(skip_serializing_if = "Option::is_none")]
    shares: Option<Vec<PartnerShare>>,
    /// The next times the company is needed at as a partner; there where its shares are.
    #[serde(skip_serializing_if = "Option::is_none")]
    appointments: Option<Vec<Appointment>>,
    /// The time of the shop in seconds; it decides what is overdue.
    now: i64,
    /// The number of each order the records name.
    order_numbers: HashMap<String, Option<String>>,
    /// What the shop calls the states of an order, by language.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    order_state_labels: BTreeMap<String, HashMap<String, String>>,
    more: Vec<&'static str>,
}

/// Whose records are read: the orders, and the customer whose rights and subscriptions belong to them without an order.
struct Owner {
    orders: Vec<String>,
    customer: Option<String>,
    partner: Option<String>,
}

fn scale(currency: Option<&str>) -> Option<u8> {
    currency.and_then(veyndo_pricing::types::currency::scale)
}

async fn owner(
    a: &App,
    conn: &mut PgConnection,
    tenant: &str,
    customer: String,
    company: Option<&str>,
) -> Result<Owner> {
    let Some(company) = company else {
        return Ok(Owner {
            orders: order_store::order_ids_for_customer(conn, tenant, &customer).await?,
            customer: Some(customer),
            partner: None,
        });
    };
    let seats = Seats::load(a, tenant, &customer).await?;
    if !seats.of(company) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "You do not belong to this company".into(),
        ));
    }
    let units = seats.order_units(company);
    Ok(Owner {
        orders: unit_orders::ids_of_company(conn, tenant, company, &units, &customer).await?,
        customer: None,
        partner: seats.reads_payouts(company).then(|| company.to_owned()),
    })
}

/// The usage of the orders and of the customer's own subscriptions; a meter is named after either.
async fn usage(conn: &mut PgConnection, tenant: &str, owner: &Owner) -> Result<Vec<Usage>> {
    let mut owned = BTreeMap::new();
    for order in &owner.orders {
        owned.insert(format!("checkout:order:{order}"), order.clone());
        owned.insert(order.clone(), order.clone());
    }
    if let Some(customer) = &owner.customer {
        let own = veyndo_payments::store::subscriptions::list(&mut *conn, tenant, Some(customer));
        for subscription in own.await? {
            owned.insert(subscription.id.clone(), subscription.id);
        }
    }
    let meters: Vec<String> = owned.keys().cloned().collect();
    let rows = metering::list_usage(conn, tenant, &meters).await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            Some(Usage {
                reference: owned.get(&row.subscription_id)?.clone(),
                period_key: row.period_key,
                unit: row.meter_unit,
                consumed: row.total_units,
                meters: row.meters,
                included: row.included_units,
                total_minor: row.total_minor,
                currency_scale: scale(row.currency.as_deref()),
                currency: row.currency,
            })
        })
        .collect())
}

async fn rights(
    conn: &mut PgConnection,
    tenant: &str,
    owner: &Owner,
    filter: &RecordFilter,
) -> Result<Vec<order_store::OwnedEntitlement>> {
    if let Some(customer) = &owner.customer {
        return order_store::list_entitlements_for_customer(conn, tenant, customer).await;
    }
    let page = record_lists::entitlements(conn, tenant, filter).await?;
    Ok(page
        .elements
        .into_iter()
        .map(|row| order_store::OwnedEntitlement {
            id: row.id,
            order_id: row.order_id,
            subject_id: row.subject_id,
            state: row.state,
            valid_from: row.valid_from,
            valid_until: row.valid_until,
            max_uses: row.max_uses,
            used_count: row.used_count,
        })
        .collect())
}

/// The shares of one partner with the orders it gets something of. A split holds those of others as well, so only the
/// matching ones leave this function.
async fn shares(
    conn: &mut PgConnection,
    tenant: &str,
    partner: &str,
    active: &ActiveModels,
    reader: Reader<'_>,
) -> Result<(RecordPage<PartnerShare>, Vec<String>)> {
    let filter = RecordFilter {
        party: Some(partner.to_owned()),
        limit: NEWEST,
        ..RecordFilter::default()
    };
    let page = split_list::splits(&mut *conn, tenant, &filter).await?;
    let partners = Partners::known(&mut *conn, tenant, &page.elements).await?;
    let of = |row: &split_list::SplitRecord| order_of_split(&row.order_id).0.to_owned();
    let orders: Vec<String> = page.elements.iter().map(of).collect();
    let heads: HashMap<String, OrderHead> = order_heads(&mut *conn, tenant, &orders)
        .await?
        .into_iter()
        .map(|head| (head.id.clone(), head))
        .collect();
    let names = SoldNames::of_orders(&mut *conn, tenant, &orders, reader).await?;
    let (mut elements, mut theirs) = (Vec::new(), Vec::new());
    for row in &page.elements {
        let model = active.model_name(row.model_lock.as_deref());
        let (order, period) = order_of_split(&row.order_id);
        let model = names.titled(order, model);
        let head = heads.get(order);
        let mut own = offers::shares(&|_| false, row, &partners)?;
        own.retain(|share| share.party_id == partner);
        if own.iter().any(|share| share.state != ShareState::Own) {
            theirs.push(order.to_owned());
        }
        elements.extend(own.into_iter().map(|share| PartnerShare {
            order_number: head.and_then(|h| h.number.clone()).unwrap_or_default(),
            ordered_at: head.map_or(row.created_at, |h| h.created_at),
            period_key: period.map(str::to_owned),
            order_state: head.and_then(|h| h.state.clone()),
            role: share.role,
            share_minor: share.share_minor,
            refunded_minor: share.refunded_minor,
            released: share.released,
            state: share.state,
            owed_back_minor: share.owed_back_minor,
            repaid_minor: share.repaid_minor,
            set_off_minor: share.set_off_minor,
            currency: row.currency.clone(),
            currency_scale: row.currency_scale,
            model: model.clone(),
        }));
    }
    let page = RecordPage {
        elements,
        total: page.total,
        next_cursor: page.next_cursor,
    };
    Ok((page, theirs))
}

/// What the rentals and booked times are about, by their records.
struct Titles(HashMap<String, String>);

impl Titles {
    async fn read(
        conn: &mut PgConnection,
        tenant: &str,
        (rentals, windows): (&[RentalRecord], &[ReservationRecord]),
        reader: Reader<'_>,
    ) -> Result<Self> {
        let rented = rentals.iter().map(|row| &row.order_id);
        let booked = windows.iter().filter_map(|row| row.order_id.as_ref());
        let orders: BTreeSet<&String> = rented.chain(booked).collect();
        let orders: Vec<String> = orders.into_iter().cloned().collect();
        let steps = steps_of_orders(&mut *conn, tenant, &orders).await?;
        let names = LineNames::of_orders(conn, tenant, &orders, reader).await?;
        let mut of_record: BTreeMap<&str, Vec<&OrderStep>> = BTreeMap::new();
        for step in &steps {
            if let Some(record) = &step.record {
                of_record.entry(window_of(record)).or_default().push(step);
            }
        }
        let titles = of_record.into_iter().filter_map(|(record, steps)| {
            let told = names.of_steps(steps.into_iter()).join(", ");
            (!told.is_empty()).then(|| (record.to_owned(), told))
        });
        Ok(Self(titles.collect()))
    }

    fn of(&self, record: &str) -> Option<String> {
        self.0.get(record).cloned()
    }
}

async fn read(
    a: &App,
    tenant: &str,
    customer: String,
    company: Option<&str>,
    locale: &str,
) -> Result<BuyerCommerce> {
    let (settings, _) = super::shop_settings(&a.core, tenant).await?;
    let reader = Reader {
        locale,
        main: &settings.main_locale,
    };
    let mut tx = a.core.db.begin_read_snapshot().await?;
    let active = ActiveModels::read(&mut tx, tenant, &settings.active_business_models).await?;
    let owner = owner(a, &mut tx, tenant, customer, company).await?;
    let filter = RecordFilter {
        orders: Some(owner.orders.clone()),
        limit: NEWEST,
        ..RecordFilter::default()
    };
    let entitlements = rights(&mut tx, tenant, &owner, &filter).await?;
    let entitlements = granted(&mut tx, tenant, entitlements, |right| {
        [&right.order_id, &right.id, &right.state]
    })
    .await?;
    let usage = usage(&mut tx, tenant, &owner).await?;
    let rentals = record_lists::rentals(&mut tx, tenant, &filter).await?;
    let reservations = windows::reservations(&mut tx, tenant, &filter).await?;
    let agreements = record_lists::agreements(&mut tx, tenant, &filter).await?;
    let now = economic_time::seconds(&mut *tx, tenant).await?;
    let (mut shares, mut needed) = (None, None);
    if let Some(partner) = &owner.partner {
        let (page, orders) = self::shares(&mut tx, tenant, partner, &active, reader).await?;
        shares = Some(page);
        needed = Some(appointments(&mut tx, tenant, (partner, &orders), now, reader).await?);
    }
    let mut order_state_labels = BTreeMap::new();
    if shares
        .as_ref()
        .is_some_and(|page| !page.elements.is_empty())
    {
        let (machine, _) = machine::machine_conn(&mut tx, tenant).await?;
        order_state_labels.extend(machine.states.into_iter().map(|s| (s.id, s.label)));
    }
    let more = [
        ("rentals", rentals.next_cursor.is_some()),
        ("reservations", reservations.next_cursor.is_some()),
        ("agreements", agreements.next_cursor.is_some()),
        (
            "shares",
            shares
                .as_ref()
                .is_some_and(|page| page.next_cursor.is_some()),
        ),
    ];
    let names = SoldNames::of_orders(&mut tx, tenant, &owner.orders, reader).await?;
    let titles = Titles::read(
        &mut tx,
        tenant,
        (&rentals.elements, &reservations.elements),
        reader,
    )
    .await?;
    let model = |order: &str, lock: &Option<String>| {
        names.titled(order, active.model_name(lock.as_deref()))
    };
    // A rental books its time itself, so that time is no booking of its own as long as it is rented.
    let rented: BTreeSet<String> = (rentals.elements.iter())
        .filter(|rental| !rental.withdrawn)
        .filter_map(|rental| rental.allocation_id.clone())
        .collect();
    let answer = BuyerCommerce {
        now,
        entitlements,
        usage,
        rentals: rentals
            .elements
            .into_iter()
            .map(|row| Rental {
                model: model(&row.order_id, &row.model_lock),
                title: titles.of(&row.id),
                id: row.id,
                order_id: row.order_id,
                resource_key: row.resource_key,
                state: if row.withdrawn {
                    "cancelled".into()
                } else {
                    row.state
                },
                starts_at: row.starts_at,
                due_at: row.due_at,
                deposit_minor: row.deposit_minor,
                deposit_captured_minor: row.deposit_captured_minor,
                currency_scale: scale(row.currency.as_deref()),
                currency: row.currency,
            })
            .collect(),
        reservations: reservations
            .elements
            .into_iter()
            .filter(|row| !rented.contains(&row.id))
            .filter_map(|row| {
                let order_id = row.order_id?;
                Some(Booked {
                    model: model(&order_id, &row.model_lock),
                    title: titles.of(&row.id),
                    id: row.id,
                    order_id,
                    resource_key: row.resource_key,
                    starts_at: row.starts_at,
                    ends_at: row.ends_at,
                    quantity: row.quantity,
                    state: row.state,
                })
            })
            .collect(),
        agreements: agreements
            .elements
            .into_iter()
            .filter_map(|row| {
                let order_id = row.order_id?;
                let model = active.named(&row.model_id, &row.model_version);
                Some(Contract {
                    model: names.titled(&order_id, model),
                    id: row.agreement_id,
                    order_id,
                    status: row.status,
                    open_obligations: row.open_obligations,
                    created_at: row.created_at,
                })
            })
            .collect(),
        shares: shares.map(|page| page.elements),
        appointments: needed,
        order_numbers: order_numbers(&mut *tx, tenant, &owner.orders).await?,
        order_state_labels,
        more: more
            .into_iter()
            .filter_map(|(kind, more)| more.then_some(kind))
            .collect(),
    };
    tx.commit().await?;
    Ok(answer)
}

/// `GET /store-api/account/commerce`
pub(super) async fn buyer_commerce_http(
    State(a): State<App>,
    h: RequestContext,
    Query(query): Query<BuyerQuery>,
) -> Result<Json<Value>> {
    let (tenant, email) = crate::accounts::identity(&a, &h).await?;
    let customer = veyndo_customers::store::customers::active_id(&a, &tenant, &email).await?;
    let locale = header(&h, "x-commerce-locale").unwrap_or_default();
    let answer = read(&a, &tenant, customer, query.company.as_deref(), locale).await?;
    Ok(Json(serde_json::to_value(answer).map_err(super::internal)?))
}
