//! Published terms for external resources and exact rating via the native pricing domain.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use veyndo_core::{Result, bad};
use veyndo_pricing::{
    decimal::Decimal,
    money::{Currency, Minor},
    offer::{ChargeKind, ChargeTiming, CommitmentKind, OfferLineRef, SubjectRef, TermWindow},
    pricing::{PriceInput, calculate},
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OfferVersion {
    pub offer_id: String,
    pub offer_version: u32,
    pub model_id: String,
    pub model_version: String,
    pub compiled_digest: String,
    pub currency: String,
    pub ttl_seconds: i64,
    pub lines: Vec<OfferLine>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OfferLine {
    pub entry: String,
    pub subject: SubjectRef,
    pub commitment: CommitmentKind,
    pub charge: ChargeKind,
    pub term: Option<TermWindow>,
    pub gross_minor: i64,
    pub tax_rate_basis_points: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChargePlan {
    pub due_now_minor: i64,
    pub future_minor: i64,
    pub charges: Vec<Charge>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Charge {
    entry: String,
    timing: Timing,
    gross_minor: i64,
    tax_minor: i64,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Timing {
    Now,
    Future,
    UnitRate,
}

impl OfferVersion {
    pub fn reference(&self, line: &OfferLine) -> OfferLineRef {
        OfferLineRef {
            line_id: line.entry.clone(),
            offer_id: self.offer_id.clone(),
            offer_version: self.offer_version,
            subject: line.subject.clone(),
            commitment: line.commitment.clone(),
            charge: line.charge.clone(),
            term: line.term,
        }
    }

    /// The catalog port prices and reserves physical inventory. This contract only admits
    /// external lines, so caller-supplied catalog prices can never bypass that port.
    pub fn validate(&self, tenant: &str) -> Result<()> {
        if self.offer_id.len() > 128
            || !(1..=86400).contains(&self.ttl_seconds)
            || !(1..=64).contains(&self.lines.len())
        {
            return Err(bad("Invalid offer id, validity or lines"));
        }
        let mut keys = BTreeSet::new();
        for l in &self.lines {
            self.reference(l)
                .validate()
                .map_err(|e| bad(e.to_string()))?;
            if !keys.insert(&l.entry)
                || l.subject.tenant != tenant
                || !l.subject.is_external()
                || l.subject.id.starts_with("alloc:")
                || matches!(
                    l.commitment,
                    CommitmentKind::Deliver | CommitmentKind::Custom { .. }
                )
                || l.gross_minor < 0
                || l.tax_rate_basis_points > 10000
            {
                return Err(bad(
                    "Invalid external line, tenant, amount or duplicate binding",
                ));
            }
            if let ChargeKind::Recurring { period, .. } = &l.charge
                && !matches!(
                    period.as_str(),
                    "day" | "week" | "month" | "quarter" | "year"
                )
            {
                return Err(bad("Invalid billing period"));
            }
        }
        Ok(())
    }

    pub fn rate(&self, quantity: u32, scale: u8) -> Result<ChargePlan> {
        Currency::new(&self.currency, scale).map_err(bad)?;
        if !(1..=10000).contains(&quantity) {
            return Err(bad("Invalid offer quantity"));
        }
        let mut result = ChargePlan {
            due_now_minor: 0,
            future_minor: 0,
            charges: vec![],
        };
        for l in &self.lines {
            let timing = match l.charge {
                ChargeKind::Once
                | ChargeKind::Recurring {
                    timing: ChargeTiming::Advance,
                    ..
                } => Timing::Now,
                ChargeKind::Recurring {
                    timing: ChargeTiming::Arrears,
                    ..
                } => Timing::Future,
                ChargeKind::Metered { .. } => Timing::UnitRate,
            };
            let price = calculate(&PriceInput {
                quantity: if matches!(timing, Timing::UnitRate) {
                    1
                } else {
                    quantity
                },
                price: Minor::new(l.gross_minor, scale).ratio(),
                tax_rate: Decimal::new(l.tax_rate_basis_points.into(), 2).map_err(bad)?,
                decimals: scale.into(),
                ..Default::default()
            })
            .map_err(bad)?;
            let gross_minor = price.total_price.minor();
            if let Some(total) = match timing {
                Timing::Now => Some(&mut result.due_now_minor),
                Timing::Future => Some(&mut result.future_minor),
                Timing::UnitRate => None,
            } {
                *total = total
                    .checked_add(gross_minor)
                    .ok_or_else(|| bad("Offer total overflow"))?;
            }
            result.charges.push(Charge {
                entry: l.entry.clone(),
                timing,
                gross_minor,
                tax_minor: price.tax.minor(),
            });
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn exact_charges_separate_usage_and_tax_from_due_amount() {
        let line = json!({"entry":"license","subject":{"tenant":"a","source":"app","resourceType":"pass","id":"p","version":"2"},
            "commitment":{"kind":"grant_access"},"charge":{"kind":"once"},"grossMinor":119,"taxRateBasisPoints":1900});
        let mut usage = line.clone();
        usage["entry"] = json!("meter");
        usage["charge"] = json!({"kind":"metered","unit":"kwh","included":20,"timing":"arrears"});
        let offer:OfferVersion=serde_json::from_value(json!({"offerId":"o","offerVersion":1,"modelId":"m","modelVersion":"1.0.0","compiledDigest":"x",
            "currency":"EUR","ttlSeconds":60,"lines":[line,usage]})).unwrap();
        assert!(offer.validate("b").is_err());
        offer.validate("a").unwrap();
        let plan = offer.rate(2, 2).unwrap();
        assert_eq!(plan.due_now_minor, 238);
        assert_eq!(plan.charges[0].tax_minor, 38);
        assert_eq!(plan.charges[1].gross_minor, 119);
        assert_eq!(plan.future_minor, 0);
        assert!(offer.rate(0, 2).is_err());
    }
}
