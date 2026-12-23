//! Pure extracted admission policies plus the 7-atom economic microkernel and Ring-0 runtime.
pub mod algebra;
pub mod allocation;
pub mod billing;
pub mod binding;
pub mod bound_amount;
pub mod effects;
pub mod eis;
pub mod ledger;
pub mod obligation_dag;
pub mod principal;
pub mod references;
pub mod replay;
pub mod terms;
pub mod traits;
pub mod validity;
pub mod valuation;
pub mod verified_kernel;

#[cfg(feature = "wasm")]
pub mod wasm;

#[cfg(feature = "postgres")]
pub mod store;

#[cfg(feature = "server")]
pub mod server;

#[cfg(feature = "async-runtime")]
pub use async_trait;

#[cfg(test)]
mod contract_tests;
