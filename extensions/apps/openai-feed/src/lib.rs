//! The OpenAI Agentic Commerce app: the mapping of neutral feed items to rows of the JSONL product feed that OpenAI pulls from the shop's signed feed URL.
use serde_json::{Map, Value, json};
use veyndo_connector_runtime::Result;
use veyndo_connector_runtime::feed::{self, Item};
pub mod provider;
