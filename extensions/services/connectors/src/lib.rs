//! Language-neutral app HTTP contract backed by a Rust-only standard connector runtime: the server, the worker, the app action and event dispatch, the shopping-surface feed apps and the app registries over the provider crates.
mod actions;
mod events;
mod feeds;
mod integrations;
mod providers;
mod server;
#[cfg(test)]
mod tests;
mod worker;
use serde_json::{Value, json};
pub use server::{run, serving};
use std::{env, time::Duration};
pub use veyndo_connector_runtime::Error as StartError;
use veyndo_connector_runtime::{
    Call, Error, OAuth, Result, Settings, Store, checked, crypto, identifier, network, oauth,
    queue, secret, text,
};
use veyndo_provider_email::{config, email};
/// Every app this service hosts; commerce offers exactly these when `CONNECTOR_SERVICE_URL` names the service.
pub const APPS: [&str; 13] = [
    "email",
    "webhooks",
    "gmail",
    "google_analytics",
    "slack",
    "vercel",
    "klaviyo",
    "hubspot",
    "contentful",
    "algolia",
    "google_merchant",
    "meta_catalog",
    "openai_feed",
];

#[cfg(test)]
mod integration_contracts;
