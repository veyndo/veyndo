//! Shared compiler boundary. A compiled document carries no permission or transport authority.
pub mod capability;
pub mod program;
pub use veyndo_app_model::manifest::value_digest as digest;
pub mod business;
pub mod examples;
pub mod synthesis;
pub mod trials;
mod workspace;
