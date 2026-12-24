//! Rentals, contracts and payouts of a record list as the `record-list` part shows them, each with its state, time and amounts.
use super::business_parts::{Kept, Record, RecordAmount};
use super::business_views::{amount, text};
use serde::Deserialize;
use std::collections::BTreeMap;
use veyndo_core::document::{lenient, lenient_list};

/// The most records the part accepts.
const RECORDS: usize = 100;
/// The number of each order the records name.
type Numbers = BTreeMap<String, Option<String>>;

/// A rental, contract or divided payment as a record list answers it.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct KeptRow {
    #[serde(deserialize_with = "lenient")]
    id: String,
    #[serde(deserialize_with = "lenient")]
    agreement_id: String,
    #[serde(deserialize_with = "lenient")]
    order_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    resource_key: String,
    #[serde(deserialize_with = "lenient")]
    state: String,
    #[serde(deserialize_with = "lenient")]
    status: String,
    #[serde(deserialize_with = "lenient")]
    starts_at: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    due_at: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    created_at: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    open_obligations: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    deposit_minor: i64,
    #[serde(deserialize_with = "lenient")]
    deposit_captured_minor: i64,
    #[serde(deserialize_with = "lenient")]
    currency: String,
    #[serde(deserialize_with = "lenient")]
    currency_scale: Option<u8>,
    #[serde(deserialize_with = "lenient")]
    model: Option<KeptModel>,
    #[serde(deserialize_with = "lenient_list")]
    shares: Vec<KeptShare>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct KeptModel {
    id: String,
    version: String,
    #[serde(deserialize_with = "lenient")]
    title: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct KeptShare {
    party_id: String,
    role: String,
    share_minor: i64,
    refunded_minor: i64,
    #[serde(deserialize_with = "lenient")]
    owed_back_minor: i64,
    #[serde(deserialize_with = "lenient")]
    repaid_minor: i64,
    #[serde(deserialize_with = "lenient")]
    set_off_minor: i64,
    state: String,
}

/// The states the part names; a record in another one is left to the text of the answer.
const RENTED: [&str; 5] = ["reserved", "handed_over", "returned", "damaged", "closed"];
const AGREED: [&str; 3] = ["open", "settled", "cancelled"];
/// The shop's own share is in none of them: it is not paid out to anybody.
const SHARED: [&str; 4] = ["open", "released", "refunded", "to_recover"];

impl KeptRow {
    fn amount(&self, kind: &'static str, minor: i64) -> Option<RecordAmount> {
        (minor > 0).then_some(())?;
        Some(RecordAmount {
            kind,
            amount: amount(minor, &self.currency, self.currency_scale)?,
            currency: self.currency.clone(),
        })
    }

    /// What every record of an order says about it.
    fn record(&self, numbers: &Numbers) -> Record {
        let number = self.order_id.as_ref().and_then(|id| numbers.get(id));
        Record {
            order_number: number.cloned().flatten(),
            model: (self.model.as_ref()).map(|m| {
                let name = m.title.as_ref().unwrap_or(&m.id);
                text(&format!("{name} {}", m.version), 300)
            }),
            ..Record::default()
        }
    }

    fn rental(&self, numbers: &Numbers) -> Option<Record> {
        let named = !self.id.is_empty() && !self.resource_key.is_empty();
        (named && RENTED.contains(&self.state.as_str())).then(|| Record {
            id: text(&self.id, 200),
            title: text(&self.resource_key, 300),
            state: self.state.clone(),
            starts_at: self.starts_at,
            ends_at: self.due_at,
            amounts: [
                self.amount("deposit", self.deposit_minor),
                self.amount("kept", self.deposit_captured_minor),
            ]
            .into_iter()
            .flatten()
            .collect(),
            ..self.record(numbers)
        })
    }

    fn agreement(&self, numbers: &Numbers) -> Option<Record> {
        let named = !self.agreement_id.is_empty();
        (named && AGREED.contains(&self.status.as_str())).then(|| {
            let about = self.record(numbers);
            Record {
                id: text(&self.agreement_id, 200),
                title: (about.model.clone()).unwrap_or_else(|| text(&self.agreement_id, 300)),
                state: self.status.clone(),
                since: self.created_at,
                open: self.open_obligations,
                model: None,
                ..about
            }
        })
    }

    /// One record for each share of somebody else, in the state the list gives it.
    fn payouts(&self, numbers: &Numbers) -> Vec<Record> {
        let order = self.order_id.as_deref().unwrap_or_default();
        self.shares
            .iter()
            .enumerate()
            .filter(|(_, share)| {
                !share.party_id.is_empty() && SHARED.contains(&share.state.as_str())
            })
            .map(|(index, share)| Record {
                id: text(&format!("{index}:{}:{order}", share.party_id), 200),
                title: text(&share.party_id, 300),
                state: share.state.clone(),
                since: self.created_at,
                role: (!share.role.is_empty()).then(|| text(&share.role, 60)),
                amounts: [
                    self.amount("share", share.share_minor),
                    self.amount("refunded", share.refunded_minor),
                    self.amount("owed_back", share.owed_back_minor),
                    self.amount("paid_back", share.repaid_minor),
                    self.amount("set_off", share.set_off_minor),
                ]
                .into_iter()
                .flatten()
                .collect(),
                ..self.record(numbers)
            })
            .collect()
    }
}

/// The rows of a list as one part; none for a kind that has a part of its own, and none without a record to show.
pub(super) fn kept(kind: &str, rows: &[KeptRow], numbers: &Numbers, older: bool) -> Option<Kept> {
    let rows = rows.iter();
    let (kind, mut records): (_, Vec<Record>) = match kind {
        "rentals" => (
            "rentals",
            rows.filter_map(|row| row.rental(numbers)).collect(),
        ),
        "agreements" => (
            "agreements",
            rows.filter_map(|row| row.agreement(numbers)).collect(),
        ),
        "splits" => (
            "payouts",
            rows.flat_map(|row| row.payouts(numbers)).collect(),
        ),
        _ => return None,
    };
    let more = older || records.len() > RECORDS;
    records.truncate(RECORDS);
    (!records.is_empty()).then_some(Kept {
        kind,
        records,
        more,
    })
}
