//! Shared foundation of every component: the error contract, its conversions and basic identifiers. No business rules.
pub mod access;
pub mod admission;
pub mod agent_purchase;
pub mod cache;
pub mod channel_metrics;
mod conversions;
pub mod custom_fields;
pub mod decision;
pub mod document;
pub mod document_merge;
pub mod document_release;
pub mod document_slot;
pub mod events;
mod failure;
pub mod host_names;
pub mod http_limits;
pub mod localized;
pub mod model_contract;
pub mod observability;
pub mod operation_facts;
pub mod party;
pub mod process_config;
pub mod public_reads;
pub mod rate_limit;
pub mod record_page;
pub mod request_context;
pub mod shop_scope;
mod state;
pub mod store;
pub mod tool_contract;
pub mod value_traces;
pub mod work_signal;

pub use axum::http::StatusCode;
pub use failure::{Error, Failure};
pub use request_context::RequestContext;
use sha2::{Digest, Sha256};
pub use state::State;
pub use veyndo_runtime::economic_time;

/// The future a port method returns: ports are object-safe traits the server implements for a component.
pub type PortFuture<'a, T> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<T>> + Send + 'a>>;

pub type Result<T> = std::result::Result<T, Error>;

pub fn bad(s: impl Into<String>) -> Error {
    Error(StatusCode::BAD_REQUEST, s.into())
}
pub fn conflict(s: &str) -> Error {
    Error(StatusCode::CONFLICT, s.into())
}
/// The SQL sort direction of a list request: `asc`, `desc` or empty for the default.
pub fn sort_direction(value: &str, default: &'static str) -> Result<&'static str> {
    match value {
        "" => Ok(default),
        "asc" => Ok("ASC"),
        "desc" => Ok("DESC"),
        _ => Err(bad("Invalid sort direction")),
    }
}
pub fn uid() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}
pub fn hash(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
pub fn validate_tenant(t: &str) -> Result<()> {
    if !veyndo_kernel::verified_kernel::workspace_length_admissible(t.len() as u64)
        || !t
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        || t.starts_with('-')
        || t.ends_with('-')
    {
        return Err(bad(
            "Workspace ID must be 2..48 lowercase letters, numbers or hyphens",
        ));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn workspace_ids_are_short_lowercase_names_without_edge_hyphens() {
        for valid in ["ab", "shop-1", "a".repeat(48).as_str()] {
            assert!(validate_tenant(valid).is_ok(), "{valid}");
        }
        for invalid in [
            "a",
            "Shop",
            "-shop",
            "shop-",
            "sh op",
            "a".repeat(49).as_str(),
        ] {
            assert!(validate_tenant(invalid).is_err(), "{invalid}");
        }
        assert_eq!(uid().len(), 32);
        assert_eq!(hash("a").len(), 64);
    }
}
