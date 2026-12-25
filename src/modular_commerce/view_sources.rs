//! The lists of the business models as a saved Studio view can show them: their filters, columns, orders and steps, and one page of a resolved view.
use super::due_days::DueDay;
use super::listing::{ActiveModels, Kind, RecordQuery, list_records};
use super::permission;
use serde_json::Value;
use veyndo_core::record_page::RecordSort;
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Result, State, bad};
use veyndo_orders::domain::record_steps::{ACCESS_STEPS, RENTAL_STEPS};
use veyndo_studio::domain::saved_view::{
    Choice, Column, Definition, Entry, FilterField, Page, Reason, Source, Step,
};

/// The operation of every step a kind offers next to its records.
fn operations(kind: Kind) -> Vec<(&'static str, &'static str)> {
    let each =
        |steps: &[&'static str], operation| steps.iter().map(|id| (*id, operation)).collect();
    match kind {
        Kind::Rentals => each(&RENTAL_STEPS, "commerce.rentals.transition"),
        Kind::Entitlements => each(&ACCESS_STEPS, "commerce.entitlements.transition"),
        Kind::Reservations => vec![("free", "commerce.capacity.release")],
        Kind::Pools => vec![
            ("resize", "commerce.capacity.pool.save"),
            ("reserve", "commerce.capacity.reserve"),
        ],
        Kind::Usage => vec![
            ("read", "commerce.metering.record"),
            ("rate", "commerce.metering.rate"),
        ],
        Kind::Splits => vec![
            ("release", "commerce.splits.release"),
            ("setOff", "commerce.splits.release"),
            ("recover", "commerce.splits.recover"),
            ("refund", "commerce.splits.refund"),
        ],
        Kind::Agreements => vec![("settle", "commerce.agreements.settle")],
    }
}

fn columns(kind: Kind) -> Vec<Column> {
    let column = Column::new;
    let model = || column("model", &["model"]);
    let order = || column("order", &["orderId"]);
    match kind {
        Kind::Rentals => vec![
            column("machine", &["resourceKey"]),
            order(),
            column("state", &["state"]),
            column("from", &["startsAt"]),
            column("due", &["dueAt"]),
            column("risk", &["risk", "neededAt"]),
            column(
                "deposit",
                &["depositMinor", "depositCapturedMinor", "currency"],
            ),
            model(),
        ],
        Kind::Entitlements => vec![
            column("subject", &["title", "subjectId"]),
            column("holder", &["holderName", "holderId"]),
            order(),
            column("uses", &["usedCount", "maxUses"]),
            column("state", &["state"]),
            column("until", &["validUntil"]),
            model(),
        ],
        Kind::Reservations => vec![
            column("machine", &["resourceKey"]),
            column("from", &["startsAt"]),
            column("until", &["endsAt"]),
            column("quantity", &["quantity"]),
            order(),
            column("state", &["state", "heldUntil"]),
            model(),
        ],
        Kind::Pools => vec![
            column("machine", &["resourceKey"]),
            column("capacity", &["totalCapacity", "unit"]),
        ],
        Kind::Usage => vec![
            column("meter", &["subscriptionId"]),
            column("period", &["periodKey"]),
            column("consumption", &["totalUnits", "meterUnit", "meters"]),
            column(
                "amount",
                &["priced", "totalMinor", "currency", "positions", "state"],
            )
            .needing("payments.read"),
            column("state", &["state"]),
            model(),
        ],
        Kind::Splits => vec![
            order(),
            column("shares", &["shares", "currency", "state"]),
            column("total", &["grossMinor", "refundedMinor", "currency"]),
            model(),
        ],
        Kind::Agreements => vec![
            column("contract", &["agreementId"]),
            order(),
            model(),
            column("open", &["openObligations"]),
            column("state", &["status"]),
        ],
    }
}

/// The values that name a record in its list.
fn identity(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Rentals => &["id", "resourceKey", "orderId"],
        Kind::Entitlements => &["id", "subjectId", "holderId", "orderId"],
        Kind::Reservations => &["id", "resourceKey", "startsAt", "orderId"],
        Kind::Pools => &["resourceKey"],
        Kind::Usage => &["subscriptionId", "periodKey"],
        Kind::Splits => &["orderId"],
        Kind::Agreements => &["agreementId", "orderId"],
    }
}

fn filters(kind: Kind, active: &ActiveModels) -> Vec<FilterField> {
    let mut filters = Vec::new();
    if kind != Kind::Pools {
        filters.push(
            FilterField::new("model", Entry::Word)
                .of(Choice::all(&active.choices(kind)))
                .outliving(Reason::Model),
        );
    }
    let mut words = |name, values: &[&str], meaning| {
        if !values.is_empty() {
            let field = FilterField::new(name, Entry::Words).of(Choice::all(values));
            filters.push(field.meaning(meaning));
        }
    };
    words("state", kind.states(), "");
    words(
        "risk",
        kind.risks(),
        "overdue: handed over and past its agreed end, needed: handed over and the next booking cannot be served without it, not_collected: reserved and past its start",
    );
    if kind.is_due() {
        let days = DueDay::ALL.map(DueDay::name);
        let due = FilterField::new("due", Entry::Word).of(Choice::all(&days));
        filters
            .push(due.meaning("the day of the agreed end; week is today and the six days after"));
    }
    filters.push(FilterField::new("query", Entry::Text).meaning("part of a reference"));
    filters
}

fn about(kind: Kind) -> &'static str {
    match kind {
        Kind::Rentals => "things lent to customers with the agreed start and end",
        Kind::Entitlements => "access a customer bought, such as passes and subscriptions",
        Kind::Reservations => "time slots of a resource that are booked or held",
        Kind::Pools => "the resources with their capacity",
        Kind::Usage => "measured consumption by period, open until it is billed",
        Kind::Splits => "orders whose amount is shared out, with the payout of each party",
        Kind::Agreements => "contracts of orders with the steps still owed",
    }
}

fn source(kind: Kind, active: &ActiveModels) -> Source {
    Source {
        name: kind.name(),
        about: about(kind),
        rights: kind.rights(),
        filters: filters(kind, active),
        columns: columns(kind),
        orders: kind
            .sorts()
            .iter()
            .map(|sort| RecordSort::name(*sort))
            .collect(),
        actions: operations(kind)
            .into_iter()
            .filter_map(|(id, operation)| permission(operation).map(|right| Step { id, right }))
            .collect(),
        identity: identity(kind),
        resting: active.all_names(kind).is_none(),
    }
}

/// Every list of business records with the models the shop has active now.
pub(super) async fn sources(a: &State, tenant: &str) -> Result<Vec<Source>> {
    let (settings, _) = super::shop_settings(a, tenant).await?;
    let mut tx = a.db.begin_read_snapshot().await?;
    let active = ActiveModels::read(&mut tx, tenant, &settings.active_business_models).await?;
    tx.commit().await?;
    Ok(Kind::ALL.map(|kind| source(kind, &active)).into())
}

/// The question of the list a resolved view stands for.
fn query(view: &Definition, page: &Page) -> RecordQuery {
    let words = |name: &str| {
        view.filter.get(name).map(|value| match value {
            Value::Array(words) => words
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(","),
            value => value.as_str().unwrap_or_default().to_owned(),
        })
    };
    let named = |text: &str| (!text.is_empty()).then(|| text.to_owned());
    RecordQuery {
        model: words("model"),
        state: words("state"),
        risk: words("risk"),
        due: words("due"),
        query: words("query"),
        zone: named(&page.zone),
        sort: view.order.as_ref().map(|order| order.by.clone()),
        direction: view
            .order
            .as_ref()
            .map(|order| order.direction.name().to_owned()),
        after: named(&page.after),
        limit: page.limit,
        ..RecordQuery::default()
    }
}

/// One page of a resolved view: the same page, total and steps as the list itself.
pub(super) async fn page(
    a: &State,
    h: &RequestContext,
    tenant: &str,
    view: &Definition,
    page: &Page,
) -> Result<Value> {
    let listing = list_records(a, h, tenant, &view.source, &query(view, page)).await?;
    serde_json::to_value(listing).map_err(|e| bad(e.to_string()))
}

#[cfg(test)]
#[path = "view_sources_tests.rs"]
mod tests;
