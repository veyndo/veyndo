//! Rules on shop settings, free of I/O.
pub mod buyer_consent;
pub mod cart_admission;
pub mod cart_lines;
pub mod checkout_selection;
pub mod configuration_selection;
pub mod customer_groups;
pub mod defaults;
pub use veyndo_geography::service as geography;
pub mod language_selection;
pub mod legal_product;
pub mod method_text;
pub mod patch;
pub mod shop_health;
pub mod tax_rules;
pub mod validation;
