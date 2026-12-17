//! Stateless versions of the same operations used by checkout, promotions and address entry.
use veyndo_host::{Catalog, Check, local::Registry};
#[cfg(feature = "pricing.allocate")]
mod allocate;
#[cfg(feature = "pricing.quantity")]
mod quantity;
#[cfg(feature = "geography.validate_region")]
mod region;

#[cfg(any(
    feature = "pricing.quantity",
    feature = "pricing.allocate",
    feature = "geography.validate_region"
))]
use serde_json::{Value, json};
#[cfg(any(feature = "pricing.quantity", feature = "pricing.allocate"))]
const SOURCE: &str = include_str!("pricing.sha256");

#[cfg(any(
    feature = "pricing.quantity",
    feature = "pricing.allocate",
    feature = "geography.validate_region"
))]
fn record(fields: Value) -> Value {
    let required = fields
        .as_object()
        .expect("contract fields")
        .keys()
        .collect::<Vec<_>>();
    json!({"type":"object","properties":fields,"required":required,"additionalProperties":false})
}
#[cfg(any(feature = "pricing.quantity", feature = "pricing.allocate"))]
fn unsigned(max: u64) -> Value {
    json!({"type":"integer","minimum":0,"maximum":max})
}

/// Rust consumers use Registry::install with their own frozen project, exactly like the local command.
pub fn register(catalog: &mut Catalog) -> Check<Registry> {
    let mut registry = Registry::default();
    type Register = fn(&mut Catalog, &mut Registry) -> Check<()>;
    let providers: &[Register] = &[
        #[cfg(feature = "pricing.quantity")]
        quantity::register,
        #[cfg(feature = "geography.validate_region")]
        region::register,
        #[cfg(feature = "pricing.allocate")]
        allocate::register,
    ];
    for register in providers {
        register(catalog, &mut registry)?;
    }
    Ok(registry)
}
