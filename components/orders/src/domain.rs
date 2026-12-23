//! Rules of orders, free of I/O.
pub mod access_unlock;
pub mod company_model;
pub mod creation_schema;
pub mod entitlements;
pub mod import_product;
pub mod import_relations;
pub mod kernel_ledger;
pub mod kernel_steps;
pub mod logo_image;
pub mod obligations;
pub mod open_obligations;
pub mod order_fields;
pub mod order_machine;
pub mod order_patches;
pub mod order_transitions;
pub mod order_workflow;
pub mod receipt_instructions;
pub mod receipt_pdf;
pub mod receipt_terms;
pub mod receipt_text;
pub mod reconciliation;
pub mod record_steps;
pub mod refund_shares;
pub mod rentals;
pub mod returns;
#[cfg(test)]
mod returns_tests;
pub mod shown_facts;
