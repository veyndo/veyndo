//! Inventory component: stock writes, the allocation ledger of orders, test stock and supplier links.
pub mod domain;
#[cfg(feature = "service")]
pub mod ports;
#[cfg(feature = "service")]
pub mod service;
#[cfg(feature = "service")]
pub mod store;
#[cfg(feature = "service")]
pub mod types;
pub use domain::lines::InventoryLines;
