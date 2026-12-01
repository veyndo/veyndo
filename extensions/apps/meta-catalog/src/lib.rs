//! The Meta Commerce Manager app: the mapping of neutral feed items to Catalog Batch API requests and CSV feed rows, and batch-status diagnostics.
use serde_json::{Value, json};
use veyndo_connector_runtime::feed::{self, Item};
use veyndo_connector_runtime::{Call, Error, Result, checked, identifier, secret};
pub mod provider;
