//! Register the standalone pricing.allocate operation with the project host.
use super::{Catalog, Check, Registry, SOURCE, record, unsigned};
use serde::{Deserialize, Serialize};
use serde_json::json;
use veyndo_host::local::Contract;
use veyndo_pricing::discount::allocate;
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Allocation {
    totals_minor: Vec<i64>,
    discount_minor: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Discounted {
    totals_minor: Vec<i64>,
}

fn discount(request: Allocation) -> Check<Discounted> {
    if !(1..=4096).contains(&request.totals_minor.len())
        || request.discount_minor < 0
        || request.totals_minor.iter().any(|v| *v < 0)
    {
        return Err("expected 1..4096 nonnegative line totals and a nonnegative discount".into());
    }
    Ok(Discounted {
        totals_minor: allocate(&request.totals_minor, request.discount_minor),
    })
}

pub(super) fn register(catalog: &mut Catalog, registry: &mut Registry) -> Check<()> {
    let money = unsigned(i64::MAX as u64);
    let totals = json!({"type":"array","minItems":1,"maxItems":4096,"items":money});
    let contract = Contract {
        name: "pricing.allocate",
        version: "1.0.0",
        description: "Allocate a discount proportionally across ordered gross line totals of the same currency and scale. Return the discounted totals in the same order.",
        input_schema: record(json!({"totalsMinor":totals,"discountMinor":money})),
        output_schema: record(json!({"totalsMinor":totals})),
    };
    registry.register(catalog, contract, SOURCE.trim(), discount)
}
