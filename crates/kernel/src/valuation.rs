//! Atom 3 (Valuation & Policy): Deterministic side-effect-free input/output schemas and native Rust reference evaluator.
use crate::traits::{
    PolicyError, PortRuntimeKind, ValuationPort, VersionedPortId, canonical_sha256,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Whether stated prices include tax. A net price has the tax added on top, a gross price contains it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TaxBasis {
    #[default]
    Net,
    Gross,
}

impl TaxBasis {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Net => "net",
            Self::Gross => "gross",
        }
    }
}

/// Side-effect-free input passed identically to both native Rust and isolated Wasm ValuationPorts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ValuationInput {
    pub selection_key: String,
    pub unit_minor: i64,
    pub quantity: u64,
    #[serde(default)]
    pub usage_units: u64,
    #[serde(default)]
    pub tax_bps: u32,
    pub currency: String,
    #[serde(default)]
    pub time_epoch_secs: i64,
    #[serde(default)]
    pub context: BTreeMap<String, String>,
}

/// Deterministic priced line output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PricedLine {
    pub line_id: String,
    pub unit: String,
    pub unit_minor: i64,
    pub quantity: u64,
    pub total_minor: i64,
    pub tax_bps: u32,
    pub tax_minor: i64,
}

/// Tax component breakdown per jurisdiction/rate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxBreakdown {
    pub tax_bps: u32,
    pub base_minor: i64,
    pub tax_minor: i64,
    pub currency: String,
}

/// Policy constraint emitted by an evaluator (e.g. approval threshold or deposit mandate).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PolicyConstraint {
    pub kind: String,
    pub detail: String,
}

/// Exact deterministic ValuationPort output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValuationOutput {
    pub accepted: bool,
    pub reason_code: String,
    pub port_digest: String,
    pub input_digest: String,
    pub lines: Vec<PricedLine>,
    pub tax_breakdown: Vec<TaxBreakdown>,
    pub constraints: Vec<PolicyConstraint>,
    pub currency: String,
    pub total_minor: i64,
    pub tax_minor: i64,
}

/// Pure deterministic linear + usage + exact minor-unit VAT/tax evaluator (reference native port).
pub struct ReferenceLinearValuation {
    port_id: VersionedPortId,
}

impl ReferenceLinearValuation {
    pub fn new(port_name: &str, version: &str) -> Self {
        let digest = canonical_sha256(&(port_name, version, "reference-linear-v1"))
            .unwrap_or_else(|_| "0".repeat(64));
        Self {
            port_id: VersionedPortId {
                port_id: port_name.into(),
                version: version.into(),
                runtime_kind: PortRuntimeKind::NativeRust,
                digest,
            },
        }
    }

    /// Compute canonical tax & total formula shared identically by native Rust and WIT/Wasm components.
    pub fn compute_line(
        selection_key: &str,
        unit_minor: i64,
        quantity: u64,
        usage_units: u64,
        tax_bps: u32,
        currency: &str,
    ) -> Result<(PricedLine, TaxBreakdown), PolicyError> {
        if selection_key.trim().is_empty() {
            return Err(PolicyError("selection_key must not be empty".into()));
        }
        if unit_minor < 0 {
            return Err(PolicyError("unit_minor must be non-negative".into()));
        }
        if currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(PolicyError(format!(
                "invalid ISO currency code '{currency}'"
            )));
        }
        let qty_i128 = i128::from(quantity);
        let usage_i128 = i128::from(usage_units);
        let billable_units = qty_i128
            .checked_add(usage_i128)
            .ok_or_else(|| PolicyError("units overflow".into()))?;
        if billable_units <= 0 {
            return Err(PolicyError(
                "quantity + usage_units must be positive".into(),
            ));
        }
        let gross_or_net = i128::from(unit_minor)
            .checked_mul(billable_units)
            .ok_or_else(|| PolicyError("line total overflow".into()))?;
        let tax_128 = gross_or_net
            .checked_mul(i128::from(tax_bps))
            .map(|x| x / 10_000)
            .ok_or_else(|| PolicyError("tax overflow".into()))?;
        let total_minor = i64::try_from(gross_or_net + tax_128)
            .map_err(|_| PolicyError("total_minor out of i64 range".into()))?;
        let tax_minor =
            i64::try_from(tax_128).map_err(|_| PolicyError("tax_minor out of i64 range".into()))?;
        let line = PricedLine {
            line_id: selection_key.to_string(),
            unit: currency.to_string(),
            unit_minor,
            quantity: billable_units as u64,
            total_minor,
            tax_bps,
            tax_minor,
        };
        let tax = TaxBreakdown {
            tax_bps,
            base_minor: i64::try_from(gross_or_net)
                .map_err(|_| PolicyError("base overflow".into()))?,
            tax_minor,
            currency: currency.to_string(),
        };
        Ok((line, tax))
    }
}

impl ValuationPort for ReferenceLinearValuation {
    fn port_id(&self) -> &VersionedPortId {
        &self.port_id
    }

    fn evaluate(&self, input: ValuationInput) -> Result<ValuationOutput, PolicyError> {
        let input_digest = canonical_sha256(&input).map_err(PolicyError)?;
        let (line, tax) = Self::compute_line(
            &input.selection_key,
            input.unit_minor,
            input.quantity,
            input.usage_units,
            input.tax_bps,
            &input.currency,
        )?;
        Ok(ValuationOutput {
            accepted: true,
            reason_code: "ok".into(),
            port_digest: self.port_id.digest.clone(),
            input_digest,
            currency: input.currency,
            total_minor: line.total_minor,
            tax_minor: line.tax_minor,
            lines: vec![line],
            tax_breakdown: vec![tax],
            constraints: Vec::new(),
        })
    }
}

/// Prices of a shop's own calculation: the amount includes or excludes tax as `taxBasis` in the context says, and a tax
/// split the shop settled line by line (`taxes`) is kept as it is instead of being computed again with other rounding.
pub struct SettledTaxValuation {
    port_id: VersionedPortId,
}

impl Default for SettledTaxValuation {
    fn default() -> Self {
        Self::new()
    }
}

impl SettledTaxValuation {
    pub const NAME: &'static str = "veyndo.order.valuation";
    pub const VERSION: &'static str = "1.0.0";
    /// Context keys of the tax basis and the settled tax split.
    pub const BASIS: &'static str = "taxBasis";
    pub const TAXES: &'static str = "taxes";

    pub fn new() -> Self {
        let digest = canonical_sha256(&(Self::NAME, Self::VERSION, "settled-tax-v1"))
            .unwrap_or_else(|_| "0".repeat(64));
        Self {
            port_id: VersionedPortId {
                port_id: Self::NAME.into(),
                version: Self::VERSION.into(),
                runtime_kind: PortRuntimeKind::NativeRust,
                digest,
            },
        }
    }

    fn basis(input: &ValuationInput) -> Result<TaxBasis, PolicyError> {
        match input.context.get(Self::BASIS).map(String::as_str) {
            None | Some("gross") => Ok(TaxBasis::Gross),
            Some("net") => Ok(TaxBasis::Net),
            Some(other) => Err(PolicyError(format!("unknown tax basis '{other}'"))),
        }
    }
}

/// `amount * numerator / denominator`, rounded half up.
fn share(amount: i64, numerator: u32, denominator: u32) -> Result<i64, PolicyError> {
    let scaled = i128::from(amount) * i128::from(numerator) * 2 + i128::from(denominator);
    i64::try_from(scaled.div_euclid(i128::from(denominator) * 2))
        .map_err(|_| PolicyError("tax overflow".into()))
}

impl ValuationPort for SettledTaxValuation {
    fn port_id(&self) -> &VersionedPortId {
        &self.port_id
    }

    fn tax_basis(&self, input: &ValuationInput) -> TaxBasis {
        Self::basis(input).unwrap_or_default()
    }

    fn evaluate(&self, input: ValuationInput) -> Result<ValuationOutput, PolicyError> {
        let input_digest = canonical_sha256(&input).map_err(PolicyError)?;
        let basis = Self::basis(&input)?;
        // The untaxed line carries every rule about keys, currency and overflow both native rules share.
        let (mut line, untaxed) = ReferenceLinearValuation::compute_line(
            &input.selection_key,
            input.unit_minor,
            input.quantity,
            input.usage_units,
            0,
            &input.currency,
        )?;
        let amount = untaxed.base_minor;
        let breakdown = match input.context.get(Self::TAXES) {
            Some(settled) => serde_json::from_str::<Vec<TaxBreakdown>>(settled)
                .map_err(|e| PolicyError(format!("settled taxes are unreadable: {e}")))?,
            None => {
                let tax = match basis {
                    TaxBasis::Net => share(amount, input.tax_bps, 10_000)?,
                    TaxBasis::Gross => share(
                        amount,
                        input.tax_bps,
                        input
                            .tax_bps
                            .checked_add(10_000)
                            .ok_or_else(|| PolicyError("tax rate overflow".into()))?,
                    )?,
                };
                vec![TaxBreakdown {
                    tax_bps: input.tax_bps,
                    base_minor: match basis {
                        TaxBasis::Net => amount,
                        TaxBasis::Gross => amount - tax,
                    },
                    tax_minor: tax,
                    currency: input.currency.clone(),
                }]
            }
        };
        if breakdown.iter().any(|tax| tax.currency != input.currency) {
            return Err(PolicyError("settled taxes use another currency".into()));
        }
        let tax_minor = breakdown
            .iter()
            .try_fold(0_i64, |sum, tax| sum.checked_add(tax.tax_minor))
            .ok_or_else(|| PolicyError("tax overflow".into()))?;
        let total_minor = match basis {
            TaxBasis::Net => amount
                .checked_add(tax_minor)
                .ok_or_else(|| PolicyError("line total overflow".into()))?,
            TaxBasis::Gross => amount,
        };
        if !(0..=total_minor).contains(&tax_minor) {
            return Err(PolicyError("tax exceeds the amount it belongs to".into()));
        }
        line.total_minor = total_minor;
        line.tax_minor = tax_minor;
        line.tax_bps = match breakdown.as_slice() {
            [only] => only.tax_bps,
            _ => input.tax_bps,
        };
        Ok(ValuationOutput {
            accepted: true,
            reason_code: "ok".into(),
            port_digest: self.port_id.digest.clone(),
            input_digest,
            currency: input.currency,
            total_minor,
            tax_minor,
            lines: vec![line],
            tax_breakdown: breakdown,
            constraints: Vec::new(),
        })
    }
}

/// The rule that prices a model which pins none.
pub const DEFAULT_RULE: (&str, &str) = ("eval.linear", "1.0.0");

/// The price rules every host ships. They serve all shops, and no shop can take one of their names.
pub fn bundled_rules() -> Vec<Arc<dyn ValuationPort>> {
    vec![
        Arc::new(ReferenceLinearValuation::new(
            DEFAULT_RULE.0,
            DEFAULT_RULE.1,
        )),
        Arc::new(ReferenceLinearValuation::new(
            "veyndo.linear.valuation",
            "1.0.0",
        )),
        Arc::new(SettledTaxValuation::new()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(unit_minor: i64, tax_bps: u32, context: &[(&str, &str)]) -> ValuationInput {
        ValuationInput {
            selection_key: "order:1".into(),
            unit_minor,
            quantity: 1,
            usage_units: 0,
            tax_bps,
            currency: "EUR".into(),
            time_epoch_secs: 1,
            context: context
                .iter()
                .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
                .collect(),
        }
    }

    #[test]
    fn a_gross_amount_contains_its_tax_and_a_net_amount_gets_it_added() {
        let rule = SettledTaxValuation::new();
        let gross = rule.evaluate(input(11_900, 1_900, &[])).unwrap();
        assert_eq!((gross.total_minor, gross.tax_minor), (11_900, 1_900));
        assert_eq!(gross.tax_breakdown[0].base_minor, 10_000);
        let net = rule
            .evaluate(input(10_000, 1_900, &[("taxBasis", "net")]))
            .unwrap();
        assert_eq!((net.total_minor, net.tax_minor), (11_900, 1_900));
        // 5 cents at 7 % contain 0.327 cents, 10 cents 0.654: half up.
        let small = |amount| rule.evaluate(input(amount, 700, &[])).unwrap().tax_minor;
        assert_eq!((small(5), small(10)), (0, 1));
        assert!(rule.evaluate(input(1, 0, &[("taxBasis", "both")])).is_err());
    }

    #[test]
    fn a_settled_split_of_several_rates_is_kept_and_cannot_exceed_the_amount() {
        let rule = SettledTaxValuation::new();
        let taxes = r#"[{"taxBps":700,"baseMinor":935,"taxMinor":65,"currency":"EUR"},{"taxBps":1900,"baseMinor":840,"taxMinor":160,"currency":"EUR"}]"#;
        let priced = rule.evaluate(input(2_000, 0, &[("taxes", taxes)])).unwrap();
        assert_eq!((priced.total_minor, priced.tax_minor), (2_000, 225));
        assert_eq!(priced.tax_breakdown.len(), 2);
        assert!(rule.evaluate(input(200, 0, &[("taxes", taxes)])).is_err());
        assert!(rule.evaluate(input(2_000, 0, &[("taxes", "{}")])).is_err());
    }
}
