//! The component catalog contract on the server: the generated catalog document, the reader and validator of
//! catalog UI documents, and builders for the documents the server emits.
//!
//! `catalog.json` is a byte-identical copy of `frontend/src/kit/catalog/catalog.json`, generated from the one
//! TypeScript source by `WRITE_COMPONENT_CATALOG=1 npm test -- component-catalog`; both that test and this
//! crate's tests fail when the copies drift. Every document the server emits passes [`validate`] first; app and
//! model documents are untrusted and the frontend renderer validates them again.
mod build;
mod catalog;
mod document;
mod schema;
mod validate;

pub use build::{Node, a2ui, tree};
pub use catalog::{CATALOG_ID, Catalog, Entry, Limits, SlotRule, Surface, catalog};
pub use document::Format;
pub use validate::{Admission, Code, Data, HostComponent, Problem, Report, pointer, validate};

/// Where a tool result carries a catalog document for MCP App views (`_meta`, which hosts keep from the model).
pub const MCP_META_KEY: &str = "ai.veyndo/ui";

#[cfg(test)]
#[path = "catalog_tests.rs"]
mod tests;
