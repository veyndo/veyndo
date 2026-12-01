//! The Google Merchant Center app: service-account authorization, the mapping of neutral feed items to Merchant API product inputs and TSV feed rows, and item-level diagnostics.
use serde_json::{Value, json};
use veyndo_connector_runtime::feed::{self, Item};
use veyndo_connector_runtime::{Call, Error, Result, checked, identifier};
pub mod auth;
pub mod provider;
