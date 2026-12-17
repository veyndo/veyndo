//! Register the standalone pricing.quantity operation with the project host.
use super::{Catalog, Check, Registry, SOURCE, record, unsigned};
use serde::{Deserialize, Serialize};
use serde_json::json;
use veyndo_host::local::Contract;
use veyndo_pricing::{
    decimal::Decimal,
    money::Minor,
    pricing::{PriceInput, calculate},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Quantity {
    unit_minor: i64,
    quantity: u32,
    scale: u8,
    tax_bps: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Quote {
    total_minor: i64,
    tax_minor: i64,
    scale: u8,
}

fn quantity(q: Quantity) -> Check<Quote> {
    if q.scale > 6 || q.quantity == 0 || q.unit_minor < 0 {
        return Err("expected positive quantity, nonnegative gross price and scale 0..6".into());
    }
    let price = calculate(&PriceInput {
        price: Minor::new(q.unit_minor, q.scale).ratio(),
        quantity: q.quantity,
        tax_rate: Decimal::new(q.tax_bps.into(), 2)?,
        decimals: q.scale.into(),
        interval: Decimal::new(1, q.scale.into())?,
        ..PriceInput::default()
    })?;
    Ok(Quote {
        total_minor: price.total_price.minor(),
        tax_minor: price.tax.minor(),
        scale: q.scale,
    })
}

pub(super) fn register(catalog: &mut Catalog, registry: &mut Registry) -> Check<()> {
    let money = unsigned(i64::MAX as u64);
    let scale = unsigned(6);
    let contract = Contract {
        name: "pricing.quantity",
        version: "1.0.0",
        description: "Calculate a gross line total and included tax in minor units. Supply the currency scale and tax rate in basis points.",
        input_schema: record(
            json!({"unitMinor":money,"quantity":{"type":"integer","minimum":1,"maximum":u32::MAX},"scale":scale,"taxBps":unsigned(u32::MAX.into())}),
        ),
        output_schema: record(json!({"totalMinor":money,"taxMinor":money,"scale":scale})),
    };
    registry.register(catalog, contract, SOURCE.trim(), quantity)
}
