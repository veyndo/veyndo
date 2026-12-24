//! The figures of the active business models on a dashboard: what comes back, what is still counted, who has access, what has to be paid out and what partners owe back.
use serde::Serialize;

/// Rented things that are with customers.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnsDue {
    /// Due back before `due_before`, the overdue ones included.
    pub due: i64,
    pub overdue: i64,
    pub out: i64,
    /// Seconds since 1970.
    pub due_before: i64,
    /// Rentals still out whose model is no longer active.
    pub elsewhere: i64,
}

/// What the meters of one unit counted in open periods.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Units {
    pub meter_unit: String,
    pub units: i64,
}

/// Metered periods that are not billed yet.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenUsage {
    pub periods: i64,
    pub units: Vec<Units>,
    /// Whether the periods count more units than named here; `usage/units` lists the rest.
    pub more_units: bool,
    pub elsewhere: i64,
}

/// Access rights customers can use now.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveAccess {
    pub count: i64,
    pub elsewhere: i64,
}

/// Shares that wait to be paid out, or that partners owe back, in one currency.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Due {
    pub currency: String,
    pub currency_scale: i16,
    pub shares: i64,
    pub amount_minor: i64,
}

/// What partners still have to get.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuePayouts {
    pub shares: i64,
    pub amounts: Vec<Due>,
    /// Whether a connected provider can pay them out.
    pub payout_provider: bool,
    pub elsewhere: i64,
}

/// What partners owe the shop because a refund came after their payout, less what they paid back.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwedBack {
    pub shares: i64,
    pub amounts: Vec<Due>,
    pub elsewhere: i64,
}

/// A figure is there when an active model promises what it counts and the member may read the records behind it.
/// `withheld` names the ones only the rights leave out.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BusinessFigures {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub returns_due: Option<ReturnsDue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open_usage: Option<OpenUsage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_access: Option<ActiveAccess>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due_payouts: Option<DuePayouts>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owed_back: Option<OwedBack>,
    pub withheld: Vec<&'static str>,
}
