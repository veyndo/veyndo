//! Operator-only per-shop daily interactive AI limits and request rate plans, optimistic revisions and durable audit.
pub(super) use veyndo_shop::http::operator_quotas::{get, save};
pub(super) use veyndo_shop::http::operator_rate_limits::{
    get as rate_limits, save as save_rate_limits,
};
