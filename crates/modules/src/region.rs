//! Validate a country and subdivision against the bundled catalogue without any tenant data.
use super::{Catalog, Check, Registry, record};
use serde::{Deserialize, Serialize};
use serde_json::json;
use veyndo_host::local::Contract;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Region {
    country: String,
    region: String,
}

#[derive(Serialize)]
struct Admission {
    valid: bool,
}

fn validate(input: Region) -> Check<Admission> {
    Ok(Admission {
        valid: veyndo_geography::validate_address(&input.country, &input.region, &[]).is_ok(),
    })
}

pub(super) fn register(catalog: &mut Catalog, registry: &mut Registry) -> Check<()> {
    let contract = Contract {
        name: "geography.validate_region",
        version: "1.0.0",
        description: "Check a country code and its subdivision code against the bundled catalogue. Use an empty region for countries without subdivisions. This does not check postal addresses or delivery availability.",
        input_schema: record(json!({"country":{"type":"string"},"region":{"type":"string"}})),
        output_schema: record(json!({"valid":{"type":"boolean"}})),
    };
    registry.register(
        catalog,
        contract,
        include_str!("geography.sha256").trim(),
        validate,
    )
}
