//! Props of the kit parts that show business models: offers, windows, rights, usage and the steps of an offer.
//!
//! The Zod contracts in `frontend/src/kit/storefront` are the source of truth. A value the source does not state is
//! left out, never replaced by zero or a default.
use serde::Serialize;
use std::collections::BTreeMap;

/// What a part shows; the untagged form is exactly the props of that part.
#[derive(Serialize)]
#[serde(untagged)]
pub(super) enum Part {
    Offer(Offer),
    Slots(Slots),
    Rights(Rights),
    Meter(Meter),
    Kept(Kept),
    Flow(Flow),
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Stage {
    Quote,
    Agreement,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Offer {
    pub bundle_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub lines: Vec<OfferLine>,
    /// Left out while the lines are only offered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<Stage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<i64>,
    #[serde(flatten)]
    pub total: Option<Total>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Total {
    pub total_price: f64,
    pub currency: String,
}
#[derive(Serialize)]
pub(super) struct OfferLine {
    pub id: String,
    pub label: String,
    #[serde(flatten)]
    pub promise: Option<Promise>,
    #[serde(flatten)]
    pub price: Option<Price>,
}
/// What a line of a model promises and how it is charged.
#[derive(Serialize)]
pub(super) struct Promise {
    pub commitment: String,
    pub charge: String,
}
#[derive(Serialize)]
pub(super) struct Price {
    pub price: f64,
    pub currency: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Slots {
    pub resource_key: String,
    pub title: String,
    pub slots: Vec<Slot>,
}
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Slot {
    pub id: String,
    #[serde(flatten)]
    pub window: Option<Window>,
    #[serde(flatten)]
    pub free: Option<Free>,
    pub selected: bool,
}
/// A booked window and how much of the resource it takes.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Window {
    pub starts_at: i64,
    pub ends_at: i64,
    pub held: i64,
}
#[derive(Clone, Serialize)]
pub(super) struct Free {
    pub remaining: i64,
    pub total: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Rights {
    pub holder_label: String,
    pub entitlements: Vec<Right>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Right {
    pub id: String,
    pub subject_label: String,
    pub state: String,
    pub used_count: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_uses: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Meter {
    pub title: String,
    pub period_key: String,
    pub unit: String,
    pub consumed: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub included: Option<i64>,
    /// What the period costs, once the server has rated it.
    #[serde(flatten)]
    pub charge: Option<Charge>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Charge {
    pub rated_charge: f64,
    pub currency: String,
}

/// Rentals, contracts or payouts with their state.
#[derive(Serialize)]
pub(super) struct Kept {
    pub kind: &'static str,
    pub records: Vec<Record>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub more: bool,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Record {
    pub id: String,
    pub title: String,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starts_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends_at: Option<i64>,
    /// When a contract or share began.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    /// Promises that are not kept yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order_number: Option<String>,
    /// The version of the business model the record was made with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub amounts: Vec<RecordAmount>,
}
#[derive(Serialize)]
pub(super) struct RecordAmount {
    pub kind: &'static str,
    pub amount: f64,
    pub currency: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Flow {
    pub profile_id: String,
    pub tasks: Vec<Step>,
}
#[derive(Serialize)]
pub(super) struct Step {
    pub id: String,
    /// The pattern of the step, which names it when no goal does.
    pub capability: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    pub actions: Vec<Action>,
}
#[derive(Serialize)]
pub(super) struct Action {
    pub id: String,
    pub operation: String,
}

/// A part with its data, as the view reads it from the result's `_meta`.
#[derive(Serialize)]
pub(super) struct Payload {
    pub part: &'static str,
    /// Without a language of the request the view speaks the host's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    /// The shop's own page for the ID of an item or a line.
    pub links: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub props: Option<Part>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Part>,
}
