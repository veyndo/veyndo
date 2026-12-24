//! What the signed-in member can do with a record right now: the operation, the arguments the record fixes and the values left to ask for.
//! An offer exists only when the record's state allows the step and the member holds the operation's right.
use super::partner_debts::Partners;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use veyndo_core::{Result, uid};
use veyndo_inventory::store::record_lists::{PoolRecord, ReservationRecord};
use veyndo_orders::domain::record_steps::{
    ACCESS_STEPS, RENTAL_STEPS, access_after, has_use_left, is_valid_at, rental_after,
};
use veyndo_orders::store::record_lists::{AgreementRecord, EntitlementRecord, RentalRecord};
use veyndo_payments::domain::payouts::ShareState;
use veyndo_payments::store::partner_repayments::{CameBack, Repaid};
use veyndo_payments::store::split_list::SplitRecord;
use veyndo_pricing::store::usage_periods::PeriodRecord;

/// The source of a reading a person entered.
const STUDIO: &str = "studio";

/// Whether the member may run an operation.
pub(super) type Member<'a> = &'a (dyn Fn(&str) -> bool + Sync);

/// How a value is entered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Entry {
    Count,
    Flag,
    Moment,
    Money,
    Shares,
    Text,
}

/// A value the member enters. `name` is its place in the arguments, with a dot between the levels.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Field {
    name: &'static str,
    entry: Entry,
    required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    min: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    currency: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<Value>,
}

impl Field {
    pub(super) fn new(name: &'static str, entry: Entry) -> Self {
        Self {
            name,
            entry,
            required: true,
            min: None,
            max: None,
            currency: None,
            value: None,
        }
    }

    pub(super) fn optional(mut self) -> Self {
        self.required = false;
        self
    }

    pub(super) fn from(mut self, min: i64) -> Self {
        self.min = Some(min);
        self
    }

    pub(super) fn to(mut self, max: i64) -> Self {
        self.max = Some(max);
        self
    }

    pub(super) fn of(mut self, currency: Option<&str>) -> Self {
        self.currency = currency.map(ToString::to_string);
        self
    }

    pub(super) fn preset(mut self, value: impl Into<Value>) -> Self {
        self.value = Some(value.into());
        self
    }
}

/// One step the member can take: the operation with the arguments the record fixes.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Offer {
    pub(super) id: &'static str,
    /// What the step is about when an order offers it for several parties or periods.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) subject: Option<String>,
    operation: &'static str,
    arguments: Map<String, Value>,
    fields: Vec<Field>,
}

/// The offers of one record, in the order the steps happen.
pub(super) struct Offers<'a> {
    member: Member<'a>,
    list: Vec<Offer>,
}

impl<'a> Offers<'a> {
    pub(super) fn new(member: Member<'a>) -> Self {
        Self {
            member,
            list: Vec::new(),
        }
    }

    /// Adds a step when the member may run its operation.
    pub(super) fn add(
        mut self,
        id: &'static str,
        operation: &'static str,
        arguments: &Value,
        fields: Vec<Field>,
    ) -> Self {
        if (self.member)(operation) {
            self.list.push(Offer {
                id,
                subject: None,
                operation,
                arguments: arguments.as_object().cloned().unwrap_or_default(),
                fields,
            });
        }
        self
    }

    /// Names what the step just added is about. Without the right for it there is no step to name.
    fn about(mut self, subject: Option<String>) -> Self {
        if let Some(last) = self.list.last_mut()
            && subject.is_some()
        {
            last.subject = subject;
        }
        self
    }

    pub(super) fn list(self) -> Vec<Offer> {
        self.list
    }
}

pub(super) fn rental(member: Member<'_>, row: &RentalRecord) -> Vec<Offer> {
    let mut offers = Offers::new(member);
    for step in RENTAL_STEPS {
        if rental_after(&row.state, step).is_none() || (step == "handover" && row.is_over()) {
            continue;
        }
        let fields = match step {
            // A deposit of zero leaves nothing to ask for; the damage is recorded all the same.
            "claim_damage" if row.deposit_minor > 0 => vec![
                Field::new("damageMinor", Entry::Money)
                    .from(1)
                    .to(row.deposit_minor)
                    .of(row.currency.as_deref()),
            ],
            _ => Vec::new(),
        };
        offers = offers.add(
            step,
            "commerce.rentals.transition",
            &json!({"id": row.id, "action": step, "revision": row.revision}),
            fields,
        );
    }
    offers.list()
}

/// `now` is the time of the shop: an access right that is over cannot be used.
pub(super) fn entitlement(member: Member<'_>, row: &EntitlementRecord, now: i64) -> Vec<Offer> {
    let mut offers = Offers::new(member);
    for step in ACCESS_STEPS {
        let usable = has_use_left(row.used_count, row.max_uses)
            && is_valid_at(row.valid_from, row.valid_until, now);
        let locked = matches!(step, "activate" | "renew") && !row.unlocked();
        let ended = matches!(step, "activate" | "redeem") && row.is_over();
        if access_after(&row.state, step).is_none()
            || locked
            || ended
            || (step == "redeem" && !usable)
        {
            continue;
        }
        let fields = if step == "renew" {
            vec![Field::new("newValidUntil", Entry::Moment)]
        } else {
            Vec::new()
        };
        offers = offers.add(
            step,
            "commerce.entitlements.transition",
            &json!({"id": row.id, "action": step, "revision": row.revision}),
            fields,
        );
    }
    offers.list()
}

/// The window of an order ends with the order's own steps; only one that no order holds is given back here.
pub(super) fn reservation(member: Member<'_>, row: &ReservationRecord) -> Vec<Offer> {
    let offers = Offers::new(member);
    if row.order_id.is_some() || row.state == "released" {
        return offers.list();
    }
    offers
        .add(
            "free",
            "commerce.capacity.release",
            &json!({"id": row.id}),
            Vec::new(),
        )
        .list()
}

fn window_fields(max: i32) -> Vec<Field> {
    vec![
        Field::new("startsAt", Entry::Moment),
        Field::new("endsAt", Entry::Moment),
        Field::new("quantity", Entry::Count)
            .from(1)
            .to(i64::from(max))
            .preset(1),
    ]
}

pub(super) fn pool(member: Member<'_>, row: &PoolRecord) -> Vec<Offer> {
    Offers::new(member)
        .add(
            "resize",
            "commerce.capacity.pool.save",
            &json!({"resourceKey": row.resource_key, "unit": row.unit}),
            vec![
                Field::new("totalCapacity", Entry::Count)
                    .from(1)
                    .preset(row.total_capacity),
            ],
        )
        .add(
            "reserve",
            "commerce.capacity.reserve",
            &json!({"id": uid(), "resourceKey": row.resource_key}),
            window_fields(row.total_capacity),
        )
        .list()
}

/// Offers next to a list rather than a record of it.
pub(super) fn new_pool(member: Member<'_>) -> Vec<Offer> {
    Offers::new(member)
        .add(
            "create",
            "commerce.capacity.pool.save",
            &json!({}),
            vec![
                Field::new("resourceKey", Entry::Text),
                Field::new("totalCapacity", Entry::Count).from(1),
                Field::new("unit", Entry::Text).preset("unit"),
            ],
        )
        .list()
}

/// The first reading of a period nothing was measured in yet.
pub(super) fn first_reading(member: Member<'_>, subscription: &str, event: &str) -> Vec<Offer> {
    Offers::new(member)
        .add(
            "read",
            "commerce.metering.record",
            &json!({"subscriptionId": subscription, "externalEventId": event, "source": STUDIO}),
            vec![
                Field::new("periodKey", Entry::Text),
                Field::new("meterUnit", Entry::Text),
                Field::new("quantity", Entry::Count).from(0),
            ],
        )
        .list()
}

/// Ending one part of an order. Whether more goes with it, and which money, the operation says before it acts.
pub(super) fn end_part(member: Member<'_>, order: &str, part: &str, revision: u64) -> Vec<Offer> {
    let arguments = json!({"orderId": order, "part": part, "revision": revision});
    Offers::new(member)
        .add("endPart", "commerce.parts.end", &arguments, Vec::new())
        .list()
}

/// The merchant states that something nothing else in the shop records was done.
pub(super) fn settle(
    member: Member<'_>,
    agreement: &str,
    revision: i64,
    obligation: Option<&str>,
) -> Vec<Offer> {
    let mut arguments = json!({"agreementId": agreement, "revision": revision});
    if let (Some(obligation), Some(fields)) = (obligation, arguments.as_object_mut()) {
        fields.insert("obligation".into(), json!(obligation));
    }
    Offers::new(member)
        .add(
            "settle",
            "commerce.agreements.settle",
            &arguments,
            Vec::new(),
        )
        .list()
}

/// What one source counted in one unit of a period.
#[derive(Deserialize)]
struct Meter {
    source: String,
    unit: String,
}

/// `event` names the reading of an offer, so sending it twice counts once. A period with several meters takes a reading
/// for each. The agreement states what a period costs, so closing one asks for nothing, and a period no agreement prices
/// only takes readings.
pub(super) fn period(member: Member<'_>, row: &PeriodRecord, event: &str) -> Vec<Offer> {
    let mut offers = Offers::new(member);
    if let Some(paid) = row.paid_minor {
        return bill_payments(offers, row, paid);
    }
    let meters: Vec<Meter> = serde_json::from_value(row.meters.clone()).unwrap_or_default();
    if row.state != "open" || meters.is_empty() {
        return offers.list();
    }
    let several = meters.len() > 1;
    for (number, meter) in meters.iter().enumerate() {
        let event = if several {
            format!("{event}-{number}")
        } else {
            event.to_string()
        };
        offers = offers
            .add(
                "read",
                "commerce.metering.record",
                &json!({"subscriptionId": row.subscription_id, "periodKey": row.period_key, "meterUnit": meter.unit, "externalEventId": event, "source": meter.source}),
                vec![Field::new("quantity", Entry::Count).from(0)],
            )
            .about(several.then(|| format!("{} · {}", meter.unit, meter.source)));
    }
    if !row.priced {
        return offers.list();
    }
    offers
        .add(
            "rate",
            "commerce.metering.rate",
            &json!({"subscriptionId": row.subscription_id, "periodKey": row.period_key}),
            Vec::new(),
        )
        .list()
}

/// What a buyer can still pay of a bill, and what the shop can still give back.
fn bill_payments(mut offers: Offers<'_>, row: &PeriodRecord, paid: i64) -> Vec<Offer> {
    let open = row.total_minor.unwrap_or(0) - paid;
    for (id, kind, left) in [("pay", "paid", open), ("payBack", "refunded", paid)] {
        if left <= 0 {
            continue;
        }
        let amount = Field::new("amountMinor", Entry::Money)
            .from(1)
            .to(left)
            .of(row.currency.as_deref())
            .preset(left);
        offers = offers.add(
            id,
            "commerce.usage.payment.record",
            &json!({"orderId": row.subscription_id, "periodKey": row.period_key, "kind": kind}),
            vec![amount, Field::new("receipt", Entry::Text)],
        );
    }
    offers.list()
}

/// A share with where it stands and what the member can do with it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Share {
    pub(super) party_id: String,
    pub(super) role: String,
    pub(super) share_minor: i64,
    /// What refunds took back from this share.
    pub(super) refunded_minor: i64,
    pub(super) released: bool,
    pub(super) state: ShareState,
    /// What a payout pays the partner now, for all its shares of the split; named at the first one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) waits_minor: Option<i64>,
    /// What the partner still owes back because a refund came after the payout; none where the amount is not known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) owed_back_minor: Option<i64>,
    /// What came back from the partner for this split, paid or set off; named at the partner's first share.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) repaid_minor: Option<i64>,
    /// What the payout of this split was less because the partner owed it from other orders; named at its first share.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) set_off_minor: Option<i64>,
    /// The latest amounts that came back, the newest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) repayments: Vec<Repaid>,
    /// The account of the partner goes on after the payout; said at its first share.
    #[serde(skip)]
    pub(super) after_payout: bool,
    pub(super) actions: Vec<Offer>,
}

/// The steps of one share. A payout pays every share of its partner, and what the partner owes is owed for all of them, so
/// they stand at the first one that waits or owes.
fn share_steps(
    member: Member<'_>,
    row: &SplitRecord,
    party: &str,
    (waits_minor, owed_minor): (Option<i64>, Option<i64>),
    partners: &Partners,
) -> Vec<Offer> {
    let named = json!({"orderId": row.order_id, "partyId": party, "revision": row.revision});
    let with = |name: &str, value: Value| {
        let mut arguments = named.clone();
        arguments[name] = value;
        arguments
    };
    let mut offers = Offers::new(member);
    if let Some(waits) = waits_minor.filter(|_| partners.provider) {
        let release = "commerce.splits.release";
        offers = offers.add("release", release, &named, Vec::new());
        let set_off = partners.set_off(party, &row.currency, waits);
        if set_off > 0 {
            let arguments = with("setOffMinor", json!(set_off));
            offers = offers.add("setOff", release, &arguments, Vec::new());
        }
    }
    if let Some(owed) = owed_minor.filter(|owed| *owed > 0 && partners.recovers) {
        let amount = Field::new("amountMinor", Entry::Money)
            .from(1)
            .to(owed)
            .of(Some(&row.currency))
            .preset(owed);
        offers = offers.add(
            "recover",
            "commerce.splits.recover",
            &with("id", json!(uid())),
            vec![amount, Field::new("reference", Entry::Text).optional()],
        );
    }
    offers.list()
}

/// The shares of a split. One that waits is paid out only while a verified payout provider is connected.
pub(super) fn shares(
    member: Member<'_>,
    row: &SplitRecord,
    partners: &Partners,
) -> Result<Vec<Share>> {
    let (split, standings) = row.settled()?;
    let mut named = BTreeSet::new();
    let shares = split.shares.into_iter().zip(standings);
    Ok(shares
        .map(|(share, stands)| {
            let first = share.is_paid_out() && named.insert(share.party_id.clone());
            let (back, set_off_minor) = if first {
                partners.account(&row.order_id, &share.party_id)
            } else {
                (CameBack::default(), 0)
            };
            let steps = (stands.waits_minor, stands.owed_back_minor);
            Share {
                after_payout: first
                    && (stands.again
                        || stands.state == ShareState::ToRecover
                        || back.total_minor > 0
                        || set_off_minor > 0),
                set_off_minor: (set_off_minor > 0).then_some(set_off_minor),
                waits_minor: stands.waits_minor,
                repaid_minor: (back.total_minor > 0).then_some(back.total_minor),
                repayments: back.latest,
                actions: share_steps(member, row, &share.party_id, steps, partners),
                party_id: share.party_id,
                role: share.role,
                share_minor: share.share_minor,
                refunded_minor: stands.refunded_minor,
                released: matches!(stands.state, ShareState::Released | ShareState::ToRecover),
                state: stands.state,
                owed_back_minor: stands.owed_back_minor,
            }
        })
        .collect())
}

pub(super) fn split(member: Member<'_>, row: &SplitRecord) -> Vec<Offer> {
    let left = row.gross_minor - row.refunded_minor;
    let offers = Offers::new(member);
    if left <= 0 {
        return offers.list();
    }
    offers
        .add(
            "refund",
            "commerce.splits.refund",
            &json!({"orderId": row.order_id, "revision": row.revision}),
            vec![
                Field::new("refundMinor", Entry::Money)
                    .from(1)
                    .to(left)
                    .of(Some(&row.currency)),
            ],
        )
        .list()
}

/// The obligations of an order move with what happens to it; an agreement the merchant bound is settled here.
pub(super) fn agreement(member: Member<'_>, row: &AgreementRecord) -> Vec<Offer> {
    if row.order_id.is_some() || row.open_obligations <= 0 {
        return Vec::new();
    }
    let next = row.ready.first().map(String::as_str);
    settle(member, &row.agreement_id, row.revision, next)
}

/// What an order without the record can get: a rental, access or a split of its amount. The offer names the new
/// record, so sending it twice creates it once.
pub(super) struct NewRecord<'a> {
    pub(super) order: &'a str,
    pub(super) currency: &'a str,
    pub(super) currency_scale: i16,
    pub(super) total_minor: i64,
}

impl NewRecord<'_> {
    pub(super) fn rental(&self, offers: Offers<'_>) -> Vec<Offer> {
        offers
            .add(
                "createRental",
                "commerce.rentals.create",
                &json!({"id": uid(), "orderId": self.order}),
                vec![
                    Field::new("resourceKey", Entry::Text),
                    Field::new("depositMinor", Entry::Money)
                        .from(0)
                        .of(Some(self.currency)),
                    Field::new("startsAt", Entry::Moment).optional(),
                    Field::new("endsAt", Entry::Moment).optional(),
                ],
            )
            .list()
    }

    pub(super) fn access(&self, offers: Offers<'_>) -> Vec<Offer> {
        offers
            .add(
                "grant",
                "commerce.entitlements.grant",
                &json!({"id": uid(), "orderId": self.order}),
                vec![
                    Field::new("subjectId", Entry::Text),
                    Field::new("holderId", Entry::Text),
                    Field::new("maxUses", Entry::Count).from(1).optional(),
                    Field::new("paid", Entry::Flag).preset(false),
                ],
            )
            .list()
    }

    pub(super) fn window(&self, offers: Offers<'_>) -> Vec<Offer> {
        let mut fields = vec![Field::new("resourceKey", Entry::Text)];
        fields.extend(window_fields(i32::MAX));
        offers
            .add(
                "reserve",
                "commerce.capacity.reserve",
                &json!({"id": uid(), "orderId": self.order}),
                fields,
            )
            .list()
    }

    pub(super) fn split(&self, offers: Offers<'_>) -> Vec<Offer> {
        offers
            .add(
                "split",
                "commerce.splits.record",
                &json!({"orderId": self.order, "split": {
                    "currency": self.currency,
                    "currencyScale": self.currency_scale,
                    "grossMinor": self.total_minor,
                }}),
                vec![
                    Field::new("split.shares", Entry::Shares)
                        .to(self.total_minor)
                        .of(Some(self.currency)),
                ],
            )
            .list()
    }
}
