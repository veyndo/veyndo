//! Atom 3 (Valuation & Policy): Deterministic side-effect-free input/output schemas and native Rust reference evaluator.
use crate::traits::{
    PolicyError, PortRuntimeKind, ValuationPort, VersionedPortId, canonical_sha256,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Side-effect-free input passed identically to both native Rust and isolated Wasm ValuationPorts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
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
