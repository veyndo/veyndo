//! Explainable pricing provenance: every base price, discount, tax, shipping or metered contribution with exact total invariant (B04).
use crate::ValidationError;
use serde::{Deserialize, Serialize};

/// Category of a single monetary contribution in a quote or agreement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContributionKind {
    Base,
    Discount,
    Tax,
    Shipping,
    Fee,
    MeteredEstimate,
}

/// One auditable contribution to a line or order total, naming its producing module and rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PriceContribution {
    pub line_id: String,
    pub offer_version: u32,
    pub source_module: String,
    pub rule_id: String,
    pub kind: ContributionKind,
    /// Signed minor units (discounts are negative).
    pub minor: i64,
}

/// Complete, immutable price explanation referenced by both quote preview and final order commit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PriceExplanation {
    pub currency: String,
    pub scale: u8,
    pub total_minor: i64,
    pub contributions: Vec<PriceContribution>,
}

impl PriceExplanation {
    /// Verify currency format, scale bounds and that the sum of non-estimated contributions equals `total_minor`.
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.currency.len() != 3 || !self.currency.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(ValidationError::new("currency must be a 3-letter ISO code"));
        }
        if self.scale > 6 {
            return Err(ValidationError::new("currency scale must be 0..=6"));
        }
        let mut sum: i64 = 0;
        for c in &self.contributions {
            if c.line_id.trim().is_empty()
                || c.source_module.trim().is_empty()
                || c.rule_id.trim().is_empty()
                || c.offer_version == 0
            {
                return Err(ValidationError::new(
                    "price contribution requires lineId, sourceModule, ruleId and offerVersion >= 1",
                ));
            }
            if c.kind != ContributionKind::MeteredEstimate {
                sum = sum
                    .checked_add(c.minor)
                    .ok_or_else(|| ValidationError::new("price contribution sum overflow"))?;
            }
        }
        if sum != self.total_minor {
            return Err(ValidationError::new(
                "price explanation contributions do not sum to totalMinor",
            ));
        }
        Ok(())
    }

    /// Separate sum of variable metered estimates (excluded from immediate binding `total_minor`).
    pub fn metered_estimate_minor(&self) -> i64 {
        self.contributions
            .iter()
            .filter(|c| c.kind == ContributionKind::MeteredEstimate)
            .map(|c| c.minor)
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combined_quote_separates_immediate_total_from_metered_estimate() {
        let explanation = PriceExplanation {
            currency: "EUR".into(),
            scale: 2,
            total_minor: 14_800,
            contributions: vec![
                PriceContribution {
                    line_id: "device".into(),
                    offer_version: 3,
                    source_module: "pricing".into(),
                    rule_id: "base-price".into(),
                    kind: ContributionKind::Base,
                    minor: 12_900,
                },
                PriceContribution {
                    line_id: "access".into(),
                    offer_version: 3,
                    source_module: "pricing".into(),
                    rule_id: "monthly-advance".into(),
                    kind: ContributionKind::Base,
                    minor: 2_900,
                },
                PriceContribution {
                    line_id: "device".into(),
                    offer_version: 3,
                    source_module: "marketing".into(),
                    rule_id: "bundle-promo".into(),
                    kind: ContributionKind::Discount,
                    minor: -1_000,
                },
                PriceContribution {
                    line_id: "data".into(),
                    offer_version: 3,
                    source_module: "pricing".into(),
                    rule_id: "overage-estimate".into(),
                    kind: ContributionKind::MeteredEstimate,
                    minor: 600,
                },
            ],
        };
        explanation.validate().unwrap();
        assert_eq!(explanation.metered_estimate_minor(), 600);

        let mut mismatch = explanation;
        mismatch.total_minor = 14_799;
        assert!(mismatch.validate().is_err());
    }
}
