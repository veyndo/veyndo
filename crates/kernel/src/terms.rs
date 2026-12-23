//! The terms an agreement carries: model, price rule, positions, currency, tax basis and due rule. They are fixed when it
//! is committed; only an accepted amendment replaces them, for periods that begin afterwards.
use crate::billing::{BillingTerms, published_interval};
use crate::binding::ModelLock;
use crate::obligation_dag::ObligationNode;
use crate::traits::{KernelError, ValuationPort, VersionedPortId};
use crate::valuation::{PricedLine, SettledTaxValuation, TaxBasis, TaxBreakdown, ValuationInput};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Key of the usage position a model has that publishes a price per unit and no tariff.
pub const UNIT_PRICE_POSITION: &str = "usage";

/// The model an agreement was committed on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TermsModel {
    pub id: String,
    pub version: String,
    pub digest: String,
}

/// The currency of every amount in the terms.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TermsCurrency {
    pub code: String,
    pub minor_digits: u8,
}

/// A price agreed once, in the tax basis of the terms.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PositionAmount {
    pub unit_minor: i64,
    pub quantity: u64,
    pub total_minor: i64,
    #[serde(default)]
    pub tax_minor: i64,
}

/// What metered usage of one unit costs per period: a base fee with included units, a price for every further unit, and an optional cap.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageTariff {
    /// The metered unit. A tariff without one prices the only unit its agreement measures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The currency a model publishes the tariff in. The terms name it once for all positions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Whether these amounts include tax, when that differs from the other prices of the agreement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_basis: Option<TaxBasis>,
    #[serde(default)]
    pub base_minor: i64,
    #[serde(default)]
    pub included_units: u64,
    pub minor_per_unit: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap_minor: Option<i64>,
}

/// A position costs an amount agreed at commit or a tariff applied to each period.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PositionPrice {
    Amount(PositionAmount),
    Tariff(UsageTariff),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TermsPosition {
    pub key: String,
    #[serde(default)]
    pub tax_bps: u32,
    #[serde(flatten)]
    pub price: PositionPrice,
}

/// Longest span after the commit an obligation can be due: 100 years.
const MAX_DUE_SECS: i64 = 100 * 366 * 86_400;

/// When an obligation is due: a span after the commit, or a moment both sides agreed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DueRule {
    AfterSecs(i64),
    At(i64),
}

impl DueRule {
    /// The due moment of an obligation whose agreement is committed at `committed_at`.
    pub fn due_at(self, committed_at: i64) -> i64 {
        match self {
            Self::AfterSecs(secs) => committed_at.saturating_add(secs),
            Self::At(moment) => moment,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgreementTerms {
    pub model: TermsModel,
    pub price_rule: VersionedPortId,
    pub currency: TermsCurrency,
    pub tax_basis: TaxBasis,
    pub positions: Vec<TermsPosition>,
    /// Due rule by obligation key. An obligation without one has no agreed due date.
    #[serde(default)]
    pub due: BTreeMap<String, DueRule>,
    /// When metered usage is billed. Without it the merchant closes each period.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billing: Option<BillingTerms>,
}

/// What the caller of a commit knows beyond model and quote. Everything left out follows from those two, and a due rule
/// the model publishes stays.
#[derive(Clone, Debug, Default)]
pub struct StatedTerms {
    pub positions: Vec<TermsPosition>,
    pub tax_basis: Option<TaxBasis>,
    pub minor_digits: Option<u8>,
    pub due: BTreeMap<String, DueRule>,
}

/// The part of a stored quote its agreement takes over.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QuotedPrice {
    #[serde(default)]
    price_rule: Option<VersionedPortId>,
    #[serde(default)]
    tax_basis: TaxBasis,
    currency: String,
    lines: Vec<PricedLine>,
}

/// New terms for an agreement. Fields left out keep what is agreed; model and currency never change.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct TermsChange {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub positions: Option<Vec<TermsPosition>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_rule: Option<VersionedPortId>,
    /// Only for an agreement that has no terms yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<TermsCurrency>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tax_basis: Option<TaxBasis>,
    /// The billing interval of an agreement that has none yet, or how long its later periods stay open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub billing: Option<BillingTerms>,
}

/// Terms in force for a period: `seq` 0 are the terms of the commit, later ones came from that amendment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TermsInForce {
    pub seq: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amendment_id: Option<String>,
    /// First moment (epoch seconds) a period may begin to use these terms; nothing for the terms of the commit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_from: Option<i64>,
    pub terms: AgreementTerms,
    /// `effective_from` in microseconds, so that two events of one second keep their order.
    #[serde(skip)]
    pub(crate) from_micros: Option<i64>,
}

#[cfg(feature = "postgres")]
impl TermsInForce {
    pub(crate) fn amended(
        seq: i32,
        amendment_id: String,
        from_micros: i64,
        terms: AgreementTerms,
    ) -> Self {
        Self {
            seq,
            amendment_id: Some(amendment_id),
            effective_from: Some(from_micros.div_euclid(1_000_000)),
            terms,
            from_micros: Some(from_micros),
        }
    }
}

/// What an agreement says about its terms, oldest first, and when its obligations are due.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AgreedTerms {
    /// Empty for an agreement from before agreements carried terms.
    pub terms: Vec<TermsInForce>,
    /// Due moment (epoch seconds) by obligation key.
    pub due_dates: BTreeMap<String, i64>,
}

/// Usage of one unit and meter in a period.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeteredUsage {
    pub unit: String,
    pub meter_key: String,
    pub quantity: i64,
}

/// What one tariff gave for a period. Base fee and usage are in the tariff's tax basis, the total is what the buyer owes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RatedPosition {
    pub key: String,
    #[serde(default)]
    pub unit: Option<String>,
    pub units: u64,
    pub base_minor: i64,
    pub included_units: u64,
    pub billable_units: u64,
    pub overage_minor: i64,
    pub tax_minor: i64,
    pub total_minor: i64,
}

/// What was billed for a period, as its history keeps it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PeriodBill {
    pub total_minor: i64,
    pub currency: String,
    /// The version of the terms that were in force: 0 for those of the commit, then one per amendment.
    pub terms_seq: i32,
    pub price_rule: Option<VersionedPortId>,
    /// Empty for a period that closed before agreements carried terms.
    pub rated: Vec<RatedPosition>,
}

/// Decimal places of a currency's minor unit: ISO 4217, except that krónur keep the two decimals shops and payment providers count.
pub fn minor_digits(currency: &str) -> u8 {
    match currency {
        "BIF" | "CLP" | "DJF" | "GNF" | "JPY" | "KMF" | "KRW" | "PYG" | "RWF" | "UGX" | "UYI"
        | "VND" | "VUV" | "XAF" | "XOF" | "XPF" => 0,
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        "CLF" | "UYW" => 4,
        _ => 2,
    }
}

impl UsageTariff {
    fn validate(&self) -> Result<(), KernelError> {
        if self.base_minor < 0
            || self.minor_per_unit < 0
            || self.cap_minor.is_some_and(|cap| cap < 0)
        {
            return Err(KernelError::validation(
                "tariff amounts must be non-negative",
            ));
        }
        if self
            .unit
            .as_ref()
            .is_some_and(|unit| unit.trim().is_empty())
        {
            return Err(KernelError::validation("a tariff's unit must not be empty"));
        }
        Ok(())
    }
}

/// The tariff an obligation of a model publishes in its payload.
fn published_tariff(node: &ObligationNode) -> Result<Option<UsageTariff>, KernelError> {
    let Some(raw) = node.payload.get("tariff").filter(|raw| !raw.is_null()) else {
        return Ok(None);
    };
    let tariff: UsageTariff = serde_json::from_value(raw.clone()).map_err(|e| {
        KernelError::validation(format!(
            "obligation '{}' publishes an unreadable tariff: {e}",
            node.node_key
        ))
    })?;
    tariff.validate()?;
    Ok(Some(tariff))
}

/// Whether a model publishes a tariff whose amounts include tax.
pub fn publishes_gross_tariff(nodes: &[ObligationNode]) -> bool {
    nodes.iter().any(|node| {
        published_tariff(node)
            .ok()
            .flatten()
            .is_some_and(|tariff| tariff.tax_basis == Some(TaxBasis::Gross))
    })
}

/// The due rule an obligation of a model publishes in its payload as `dueAfterSecs`.
pub fn published_due(node: &ObligationNode) -> Result<Option<DueRule>, KernelError> {
    match node.payload.get("dueAfterSecs") {
        None | Some(Value::Null) => Ok(None),
        Some(raw) => match raw
            .as_i64()
            .filter(|secs| (0..=MAX_DUE_SECS).contains(secs))
        {
            Some(secs) => Ok(Some(DueRule::AfterSecs(secs))),
            None => Err(KernelError::validation(format!(
                "obligation '{}' needs dueAfterSecs as a whole number of seconds up to {MAX_DUE_SECS}",
                node.node_key
            ))),
        },
    }
}

/// Refuse a model whose obligations publish a tariff or due rule nobody could agree on.
pub fn check_published(nodes: &[ObligationNode]) -> Result<(), KernelError> {
    let mut interval = None;
    for node in nodes {
        published_tariff(node)?;
        published_due(node)?;
        if let Some(stated) = published_interval(node, true)?
            && *interval.get_or_insert(stated) != stated
        {
            return Err(KernelError::validation(
                "the metered lines of a model are billed in one interval",
            ));
        }
    }
    Ok(())
}

/// The price per unit a parameter set publishes.
fn published_unit_price(parameters: &BTreeMap<String, Value>) -> Option<i64> {
    let raw = parameters.get("unitMinor")?;
    raw.as_i64()
        .or_else(|| raw.get("amountMinor").and_then(Value::as_i64))
}

/// The currency a parameter set publishes its prices in: `currency`, else the one an amount names.
pub fn published_currency(parameters: &BTreeMap<String, Value>) -> Option<String> {
    parameters
        .get("currency")
        .and_then(Value::as_str)
        .or_else(|| {
            parameters
                .values()
                .find_map(|raw| raw.get("currency").and_then(Value::as_str))
        })
        .map(str::to_string)
}

/// The prices a model publishes for whoever agrees on it without a selection of its own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PublishedPrice {
    /// The price of one unit, 0 for a model that publishes tariffs or no price at all.
    pub unit_minor: i64,
    pub tax_bps: u32,
    pub currency: Option<String>,
}

impl PublishedPrice {
    pub fn of(lock: &ModelLock) -> Result<Self, KernelError> {
        let parameters = &lock.definition.parameters;
        let mut currency = None;
        for node in &lock.definition.obligations {
            currency = currency.or(published_tariff(node)?.and_then(|tariff| tariff.currency));
        }
        Ok(Self {
            unit_minor: published_unit_price(parameters).unwrap_or_default(),
            tax_bps: parameters
                .get("taxBps")
                .and_then(Value::as_u64)
                .and_then(|bps| u32::try_from(bps).ok())
                .unwrap_or_default(),
            currency: currency.or_else(|| published_currency(parameters)),
        })
    }
}

/// A tariff line with the unit and the quantity of its readings.
type MeasuredLine<'a> = (&'a TermsPosition, &'a UsageTariff, Option<&'a str>, i64);

impl AgreementTerms {
    /// The terms of an agreement committed on `lock` and `valuation`, the stored output of its quote.
    pub fn at_commit(
        lock: &ModelLock,
        offer: &BTreeMap<String, Value>,
        valuation: &Value,
        stated: StatedTerms,
    ) -> Result<Self, KernelError> {
        let quote: QuotedPrice = serde_json::from_value(valuation.clone())
            .map_err(|e| KernelError::internal(format!("decode quote valuation failed: {e}")))?;
        let price_rule = quote.price_rule.ok_or_else(|| {
            KernelError::conflict("the quote does not name its price rule; request a new quote")
        })?;
        let line_tax = quote.lines.first().map_or(0, |line| line.tax_bps);
        let mut positions = if stated.positions.is_empty() {
            quote
                .lines
                .iter()
                .map(|line| TermsPosition {
                    key: line.line_id.clone(),
                    tax_bps: line.tax_bps,
                    price: PositionPrice::Amount(PositionAmount {
                        unit_minor: line.unit_minor,
                        quantity: line.quantity,
                        total_minor: line.total_minor,
                        tax_minor: line.tax_minor,
                    }),
                })
                .collect()
        } else {
            stated.positions
        };
        let mut due = BTreeMap::new();
        let mut metered = false;
        let mut billing = None;
        for node in &lock.definition.obligations {
            if let Some(rule) = published_due(node)? {
                due.insert(node.node_key.clone(), rule);
            }
            let Some(mut tariff) = published_tariff(node)? else {
                continue;
            };
            if tariff
                .currency
                .take()
                .is_some_and(|currency| currency != quote.currency)
            {
                return Err(KernelError::conflict(format!(
                    "the tariff of '{}' is published in another currency than the quote",
                    node.node_key
                )));
            }
            metered = true;
            billing = billing.or(published_interval(node, false)?.map(BillingTerms::every));
            // A line that costs an amount today and a tariff per period is taxed alike in both.
            let tax_bps = positions
                .iter()
                .find(|position| position.key == node.node_key)
                .map_or(line_tax, |position| position.tax_bps);
            positions.push(TermsPosition {
                key: node.node_key.clone(),
                tax_bps,
                price: PositionPrice::Tariff(tariff),
            });
        }
        // A model that publishes a price per unit and no tariff bills each metered unit at the price just agreed.
        let per_unit =
            published_unit_price(offer).or(published_unit_price(&lock.definition.parameters));
        if let ([line], false, Some(_)) = (quote.lines.as_slice(), metered, per_unit) {
            positions.push(TermsPosition {
                key: UNIT_PRICE_POSITION.into(),
                tax_bps: line.tax_bps,
                price: PositionPrice::Tariff(UsageTariff {
                    unit: None,
                    currency: None,
                    tax_basis: None,
                    base_minor: 0,
                    included_units: 0,
                    minor_per_unit: line.unit_minor,
                    cap_minor: None,
                }),
            });
        }
        for (key, rule) in stated.due {
            due.entry(key).or_insert(rule);
        }
        let terms = Self {
            model: TermsModel {
                id: lock.model_id.clone(),
                version: lock.version.clone(),
                digest: lock.digest.clone(),
            },
            price_rule,
            currency: TermsCurrency {
                minor_digits: stated
                    .minor_digits
                    .unwrap_or_else(|| minor_digits(&quote.currency)),
                code: quote.currency,
            },
            tax_basis: stated.tax_basis.unwrap_or(quote.tax_basis),
            positions,
            due,
            billing,
        };
        terms.validate()?;
        Ok(terms)
    }

    /// The terms after `change`, for an agreement whose terms in force are `current`.
    pub fn changed(
        current: Option<&Self>,
        model: TermsModel,
        price_rule: Option<VersionedPortId>,
        change: &TermsChange,
    ) -> Result<Self, KernelError> {
        let missing = |what: &str| {
            KernelError::validation(format!("the change must state {what}: none is agreed yet"))
        };
        let currency = match (current, &change.currency) {
            (Some(terms), None) => terms.currency.clone(),
            (Some(terms), Some(stated)) if *stated == terms.currency => stated.clone(),
            (Some(_), Some(_)) => {
                return Err(KernelError::validation("an agreement keeps its currency"));
            }
            (None, Some(stated)) => stated.clone(),
            (None, None) => return Err(missing("the currency")),
        };
        let agreed = current.and_then(|terms| terms.billing);
        if let (Some(agreed), Some(stated)) = (agreed, change.billing)
            && agreed.interval != stated.interval
        {
            // Prices are per period, so another interval would bill a running period at the price of a longer one.
            return Err(KernelError::validation(
                "an agreement keeps its billing interval; agree on a new one instead",
            ));
        }
        let mut terms = Self {
            model,
            price_rule: price_rule.ok_or_else(|| missing("the price rule"))?,
            currency,
            tax_basis: change
                .tax_basis
                .or(current.map(|terms| terms.tax_basis))
                .unwrap_or_default(),
            positions: change
                .positions
                .clone()
                .or_else(|| current.map(|terms| terms.positions.clone()))
                .ok_or_else(|| missing("its positions"))?,
            // Existing obligations keep the due date they were opened with.
            due: current.map(|terms| terms.due.clone()).unwrap_or_default(),
            billing: change.billing.or(agreed),
        };
        if change.billing.is_none() && !terms.has_tariff() {
            terms.billing = None;
        }
        terms.validate()?;
        Ok(terms)
    }

    pub fn validate(&self) -> Result<(), KernelError> {
        let refuse = |why: String| Err(KernelError::validation(why));
        if self.currency.code.len() != 3
            || !self.currency.code.bytes().all(|b| b.is_ascii_uppercase())
            || self.currency.minor_digits > 6
        {
            return refuse(format!("invalid currency '{}'", self.currency.code));
        }
        if self.price_rule.digest.len() != 64
            || !self
                .price_rule
                .digest
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
        {
            return refuse("the price rule needs its digest".into());
        }
        if self.positions.is_empty() {
            return refuse("terms need at least one position".into());
        }
        // A line can cost an amount today and a tariff per period: a key is unique among each of the two.
        let mut keys = BTreeSet::new();
        for position in &self.positions {
            let metered = matches!(position.price, PositionPrice::Tariff(_));
            if position.key.trim().is_empty() || !keys.insert((metered, position.key.as_str())) {
                return refuse(format!("position '{}' is empty or repeated", position.key));
            }
            if position.tax_bps > 10_000 {
                return refuse(format!(
                    "position '{}' has an invalid tax rate",
                    position.key
                ));
            }
            match &position.price {
                PositionPrice::Tariff(tariff) => {
                    tariff.validate()?;
                    if tariff.currency.is_some() {
                        return refuse("the terms name the currency once for all positions".into());
                    }
                    let basis = tariff.tax_basis.unwrap_or(self.tax_basis);
                    if position.tax_bps > 0
                        && basis == TaxBasis::Gross
                        && self.price_rule.port_id != SettledTaxValuation::NAME
                    {
                        return refuse(format!(
                            "the tariff of '{}' includes tax, which only the price rule '{}' takes out",
                            position.key,
                            SettledTaxValuation::NAME
                        ));
                    }
                }
                PositionPrice::Amount(amount) if amount.quantity == 0 => {
                    return refuse(format!("position '{}' has no quantity", position.key));
                }
                PositionPrice::Amount(_) => {}
            }
        }
        if let Some(billing) = &self.billing {
            billing.validate()?;
            if !self.has_tariff() {
                return refuse("a billing interval needs a tariff it bills".into());
            }
        }
        if let Some((key, _)) = self
            .due
            .iter()
            .find(|(_, rule)| {
                matches!(rule, DueRule::AfterSecs(secs) if !(0..=MAX_DUE_SECS).contains(secs))
            })
        {
            return refuse(format!(
                "obligation '{key}' is due before the agreement or later than 100 years after it"
            ));
        }
        Ok(())
    }

    fn tariffs(&self) -> impl Iterator<Item = (&TermsPosition, &UsageTariff)> {
        self.positions
            .iter()
            .filter_map(|position| match &position.price {
                PositionPrice::Tariff(tariff) => Some((position, tariff)),
                PositionPrice::Amount(_) => None,
            })
    }

    /// Whether these terms price metered usage at all.
    pub fn has_tariff(&self) -> bool {
        self.tariffs().next().is_some()
    }

    /// The one tariff that prices a reading: the only one for its unit, else the position named like its meter.
    fn tariff_for(
        &self,
        used: Option<&MeteredUsage>,
    ) -> Result<(&TermsPosition, &UsageTariff), KernelError> {
        let fitting: Vec<_> = self
            .tariffs()
            .filter(|(_, tariff)| {
                used.is_none_or(|used| tariff.unit.as_ref().is_none_or(|unit| *unit == used.unit))
            })
            .collect();
        let named = used.and_then(|used| {
            fitting
                .iter()
                .find(|(position, _)| position.key == used.meter_key)
        });
        match (fitting.as_slice(), named, used) {
            ([only], _, _) => Ok(*only),
            (_, Some(named), _) => Ok(*named),
            ([], _, Some(used)) => Err(KernelError::conflict(format!(
                "the agreement has no tariff for the unit '{}'",
                used.unit
            ))),
            ([], _, None) => Err(KernelError::conflict(NO_TARIFF)),
            (_, _, Some(used)) => Err(KernelError::conflict(format!(
                "several tariffs of the agreement price the unit '{}'; name the position as the meter of its readings, not '{}'",
                used.unit, used.meter_key
            ))),
            (_, _, None) => Err(KernelError::conflict(
                "the agreement has several tariffs; record a reading of zero for the one this period bills",
            )),
        }
    }

    /// What each tariff line measured, in the order of the readings. A reading belongs to exactly one line; one that fits
    /// none, or several, is refused with the reason.
    fn measured<'a>(
        &'a self,
        usage: &'a [MeteredUsage],
    ) -> Result<Vec<MeasuredLine<'a>>, KernelError> {
        let mut measured: Vec<MeasuredLine<'a>> = Vec::new();
        if usage.is_empty() {
            let (position, tariff) = self.tariff_for(None)?;
            measured.push((position, tariff, None, 0));
        }
        for used in usage {
            let (position, tariff) = self.tariff_for(Some(used))?;
            let unit = Some(used.unit.as_str());
            let Some(known) = measured
                .iter_mut()
                .find(|(known, ..)| known.key == position.key)
            else {
                measured.push((position, tariff, unit, used.quantity));
                continue;
            };
            if known.2 != unit {
                return Err(KernelError::conflict(
                    "the agreed tariff names no unit, but the period measures several",
                ));
            }
            known.3 = known
                .3
                .checked_add(used.quantity)
                .ok_or_else(|| KernelError::validation(UNBILLABLE_USAGE))?;
        }
        Ok(measured)
    }

    /// Whether every reading has the one tariff line that prices it, as [`Self::rate`] will ask when the period closes.
    /// Terms without a tariff price nothing, so there is nothing to refuse.
    pub fn check_usage(&self, usage: &[MeteredUsage]) -> Result<(), KernelError> {
        if !self.has_tariff() || usage.is_empty() {
            return Ok(());
        }
        self.measured(usage).map(|_| ())
    }

    /// Price the usage of a period with the agreed tariffs. `rule` must be the agreed price rule, `now` the server's time.
    pub fn rate(
        &self,
        period_key: &str,
        usage: &[MeteredUsage],
        rule: &dyn ValuationPort,
        now: i64,
    ) -> Result<Vec<RatedPosition>, KernelError> {
        if rule.port_id().digest != self.price_rule.digest {
            return Err(KernelError::conflict(format!(
                "price rule '{}@{}' has another digest than the agreement",
                self.price_rule.port_id, self.price_rule.version
            )));
        }
        if !self.has_tariff() {
            return Err(KernelError::conflict(NO_TARIFF));
        }
        self.measured(usage)?
            .into_iter()
            .map(|(position, tariff, unit, quantity)| {
                let units = u64::try_from(quantity)
                    .map_err(|_| KernelError::validation(UNBILLABLE_USAGE))?;
                self.rate_position(period_key, position, tariff, unit, units, rule, now)
            })
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn rate_position(
        &self,
        period_key: &str,
        position: &TermsPosition,
        tariff: &UsageTariff,
        unit: Option<&str>,
        units: u64,
        rule: &dyn ValuationPort,
        now: i64,
    ) -> Result<RatedPosition, KernelError> {
        let basis = tariff.tax_basis.unwrap_or(self.tax_basis);
        // Every amount goes through the agreed rule: price, tax and rounding are its decision.
        type Charged = (i64, i64, i64);
        let charge =
            |unit_minor: i64, quantity: u64, usage_units: u64| -> Result<Charged, KernelError> {
                if unit_minor == 0 || (quantity == 0 && usage_units == 0) {
                    return Ok((0, 0, 0));
                }
                let input = ValuationInput {
                    selection_key: format!("period:{period_key}:{}", position.key),
                    unit_minor,
                    quantity,
                    usage_units,
                    tax_bps: position.tax_bps,
                    currency: self.currency.code.clone(),
                    time_epoch_secs: now,
                    context: BTreeMap::from([(
                        SettledTaxValuation::BASIS.to_string(),
                        basis.as_str().to_string(),
                    )]),
                };
                if position.tax_bps > 0 && rule.tax_basis(&input) != basis {
                    return Err(KernelError::conflict(format!(
                        "price rule '{}' cannot price {} amounts",
                        self.price_rule.port_id,
                        basis.as_str()
                    )));
                }
                let priced = rule.evaluate(input).map_err(|e| {
                    KernelError::validation(format!("period valuation failed: {e}"))
                })?;
                if priced.currency != self.currency.code || priced.total_minor < 0 {
                    return Err(KernelError::validation(
                        "the price rule returned another currency or a negative amount",
                    ));
                }
                let stated = match basis {
                    TaxBasis::Net => priced.total_minor - priced.tax_minor,
                    TaxBasis::Gross => priced.total_minor,
                };
                Ok((stated, priced.tax_minor, priced.total_minor))
            };
        let overflow = || KernelError::validation("the period amount is too large");
        let billable_units = units.saturating_sub(tariff.included_units);
        let (base, base_tax, base_total) = charge(tariff.base_minor, 1, 0)?;
        let (overage, overage_tax, overage_total) =
            charge(tariff.minor_per_unit, 0, billable_units)?;
        let stated = base.checked_add(overage).ok_or_else(overflow)?;
        let (tax_minor, total_minor) = match tariff.cap_minor {
            Some(cap) if stated > cap => {
                let (priced, tax, _) = charge(cap, 1, 0)?;
                at_cap(cap, basis, priced, tax).ok_or_else(overflow)?
            }
            _ => (
                base_tax.checked_add(overage_tax).ok_or_else(overflow)?,
                base_total.checked_add(overage_total).ok_or_else(overflow)?,
            ),
        };
        Ok(RatedPosition {
            key: position.key.clone(),
            unit: tariff.unit.clone().or_else(|| unit.map(str::to_string)),
            units,
            base_minor: base,
            included_units: tariff.included_units,
            billable_units,
            overage_minor: overage,
            tax_minor,
            total_minor,
        })
    }
}

/// Tax and total of a period that reached its cap, given what the rule made of the cap. The buyer owes the cap itself,
/// also with a rule that adds to an amount or takes something off; the tax keeps its share.
fn at_cap(cap: i64, basis: TaxBasis, priced: i64, tax: i64) -> Option<(i64, i64)> {
    let tax = if priced == cap {
        tax
    } else if priced <= 0 {
        0
    } else {
        let doubled = i128::from(tax) * i128::from(cap) * 2 + i128::from(priced);
        i64::try_from(doubled.div_euclid(i128::from(priced) * 2)).ok()?
    };
    let total = match basis {
        TaxBasis::Net => cap.checked_add(tax)?,
        TaxBasis::Gross => cap,
    };
    Some((tax, total))
}

const UNBILLABLE_USAGE: &str = "the metered usage cannot be billed";

pub(crate) const NO_TARIFF: &str =
    "the agreement states no tariff; publish it in the model or agree on it with an amendment";

/// Refusal for an agreement that was committed before agreements carried terms.
#[cfg(feature = "postgres")]
pub(crate) fn without_terms(agreement_id: &str) -> KernelError {
    KernelError::conflict(format!(
        "agreement '{agreement_id}' has no agreed terms; an accepted amendment must fix its tariff before a period closes"
    ))
}

impl TermsChange {
    /// Read a change someone proposes. An unknown field or a position with two prices is refused, not ignored.
    pub fn parse(raw: &Value) -> Result<Self, KernelError> {
        let change: Self = serde_json::from_value(raw.clone())
            .map_err(|e| KernelError::validation(format!("unreadable terms: {e}")))?;
        for position in raw
            .get("positions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let unknown = position
                .as_object()
                .into_iter()
                .flat_map(|fields| fields.keys())
                .find(|field| !["key", "taxBps", "amount", "tariff"].contains(&field.as_str()));
            if let Some(field) = unknown {
                return Err(KernelError::validation(format!(
                    "unknown field '{field}' in a position"
                )));
            }
            if position.get("amount").is_some() && position.get("tariff").is_some() {
                return Err(KernelError::validation(
                    "a position has an amount or a tariff, not both",
                ));
            }
        }
        if change == Self::default() {
            return Err(KernelError::validation("the change states no new terms"));
        }
        Ok(change)
    }
}

/// Days from 1970-01-01 to a date of the proleptic Gregorian calendar.
pub(crate) fn days_from_epoch(year: i64, month: i64, day: i64) -> i64 {
    let shifted = if month <= 2 { year - 1 } else { year };
    let era = shifted.div_euclid(400);
    let year_of_era = shifted.rem_euclid(400);
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year - 719_468
}

/// The moment a calendar period begins (UTC): `2027`, `2027-Q1`, `2027-W05`, `2027-01` or `2027-01-15`, also behind a
/// `prefix:`. Another key says nothing about time.
pub fn period_begin(period_key: &str) -> Option<i64> {
    let key = period_key.rsplit(':').next()?;
    let number = |raw: &str, width: usize, range: std::ops::RangeInclusive<i64>| {
        (raw.len() == width && raw.bytes().all(|b| b.is_ascii_digit()))
            .then(|| raw.parse::<i64>().ok())?
            .filter(|value| range.contains(value))
    };
    let mut parts = key.split('-');
    let year = number(parts.next()?, 4, 1970..=9999)?;
    let days = match (parts.next(), parts.next(), parts.next()) {
        (None, None, None) => days_from_epoch(year, 1, 1),
        (Some(part), None, None) if part.starts_with('Q') => {
            let quarter = number(&part[1..], 1, 1..=4)?;
            days_from_epoch(year, quarter * 3 - 2, 1)
        }
        (Some(part), None, None) if part.starts_with('W') => {
            let week = number(&part[1..], 2, 1..=53)?;
            // ISO 8601: week 1 contains 4 January and starts on a Monday; 1970-01-01 was a Thursday.
            let fourth = days_from_epoch(year, 1, 4);
            fourth - (fourth + 3).rem_euclid(7) + (week - 1) * 7
        }
        (Some(month), None, None) => days_from_epoch(year, number(month, 2, 1..=12)?, 1),
        (Some(month), Some(day), None) => {
            let month = number(month, 2, 1..=12)?;
            days_from_epoch(year, month, number(day, 2, 1..=31)?)
        }
        _ => return None,
    };
    Some(days * 86_400)
}

/// The tax split of a shop's calculation as the context of a [`SettledTaxValuation`].
pub fn settled_taxes(taxes: &[TaxBreakdown]) -> (String, String) {
    (
        SettledTaxValuation::TAXES.to_string(),
        json!(taxes).to_string(),
    )
}

#[cfg(test)]
#[path = "terms_tests.rs"]
mod tests;
