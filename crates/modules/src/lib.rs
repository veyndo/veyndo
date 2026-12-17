//! Public, stateless entry points into the same calculation functions used by checkout and promotions.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_host::{
    Catalog, Check,
    local::{Contract, Registry},
};
use veyndo_pricing::{
    decimal::Decimal,
    discount::allocate,
    money::Minor,
    pricing::{PriceInput, calculate},
};

const SOURCE: &str = include_str!("pricing.sha256");

fn record(fields: Value) -> Value {
    let required = fields
        .as_object()
        .expect("contract fields")
        .keys()
        .collect::<Vec<_>>();
    json!({"type":"object","properties":fields,"required":required,"additionalProperties":false})
}
fn unsigned(max: u64) -> Value {
    json!({"type":"integer","minimum":0,"maximum":max})
}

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

/// Rust consumers use Registry::install with their own frozen project, exactly like the local command.
pub fn register(catalog: &mut Catalog) -> Check<Registry> {
    let mut registry = Registry::default();
    let money = unsigned(i64::MAX as u64);
    let scale = unsigned(6);
    let totals = json!({"type":"array","minItems":1,"maxItems":4096,"items":money});
    registry.register(catalog,Contract{
        name:"pricing.quantity", version:"1.0.0",
        description:"Calculate a gross line total and included tax in minor units. Supply the currency scale and tax rate in basis points.",
        input_schema:record(json!({"unitMinor":money,"quantity":{"type":"integer","minimum":1,"maximum":u32::MAX},"scale":scale,"taxBps":unsigned(u32::MAX.into())})),
        output_schema:record(json!({"totalMinor":money,"taxMinor":money,"scale":scale})),
    },SOURCE.trim(),quantity)?;
    registry.register(catalog,Contract{
        name:"pricing.allocate", version:"1.0.0",
        description:"Allocate a discount proportionally across ordered gross line totals of the same currency and scale. Return the discounted totals in the same order.",
        input_schema:record(json!({"totalsMinor":totals,"discountMinor":money})),
        output_schema:record(json!({"totalsMinor":totals})),
    },SOURCE.trim(),discount)?;
    Ok(registry)
}
