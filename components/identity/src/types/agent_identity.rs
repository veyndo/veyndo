//! A registered public key of a shopping agent as the identity store returns it.
use serde::Serialize;
use serde_json::Value;

/// One recognised agent key of a shop.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AgentKey {
    pub scheme: String,
    pub key_id: String,
    pub name: String,
    pub jwk: Value,
    pub active: bool,
    pub revision: i64,
    /// Unix seconds.
    pub updated_at: i64,
}
