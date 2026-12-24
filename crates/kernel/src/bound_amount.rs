//! What an action binds: one amount in one unit, read from the postings, obligations and effect payloads the action carries.
use crate::ledger::{EntrySide, LedgerTransaction};
use crate::obligation_dag::ObligationNode;
use crate::traits::KernelError;
use serde_json::Value;

/// An amount in minor units. The unit is open while a payload names none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoundAmount {
    pub minor: i64,
    pub unit: Option<String>,
}

/// Payment providers also write currency codes in lower case.
fn currency_unit(code: &str) -> String {
    code.trim().to_ascii_uppercase()
}

/// The one unit two amounts share. An action never binds two units, because one mandate sum could not count them.
fn shared(a: Option<String>, b: Option<String>) -> Result<Option<String>, KernelError> {
    match (a, b) {
        (Some(a), Some(b)) if a != b => Err(KernelError::validation(format!(
            "one action binds one unit, found '{a}' and '{b}'"
        ))),
        (a, b) => Ok(a.or(b)),
    }
}

impl BoundAmount {
    pub fn new(minor: i64, unit: &str) -> Self {
        Self {
            minor,
            unit: Some(unit.to_string()),
        }
    }

    fn plus(self, other: Self) -> Result<Self, KernelError> {
        Ok(Self {
            minor: self
                .minor
                .checked_add(other.minor)
                .ok_or_else(|| KernelError::validation("bound amount overflows"))?,
            unit: shared(self.unit, other.unit)?,
        })
    }

    /// Two accounts of the same money, such as an obligation and its posting: the larger one binds.
    pub fn or_larger(self, other: Self) -> Result<Self, KernelError> {
        Ok(Self {
            minor: self.minor.max(other.minor),
            unit: shared(self.unit, other.unit)?,
        })
    }

    /// The amount with a unit: its own, or `fallback` when it names none.
    pub fn in_unit(self, fallback: &str) -> (i64, String) {
        (
            self.minor,
            self.unit.unwrap_or_else(|| fallback.to_string()),
        )
    }

    /// The debits of a posting, which equal its credits.
    pub fn posted(posting: &LedgerTransaction) -> Result<Self, KernelError> {
        posting
            .entries
            .iter()
            .filter(|entry| entry.side == EntrySide::Debit)
            .try_fold(Self::default(), |sum, entry| {
                sum.plus(Self::new(entry.amount_minor, &entry.unit))
            })
    }

    /// The amounts new obligations state in their payloads.
    pub fn promised(nodes: &[ObligationNode]) -> Result<Self, KernelError> {
        nodes.iter().try_fold(Self::default(), |sum, node| {
            sum.plus(Self::stated(&node.payload)?.unwrap_or_default())
        })
    }

    /// The amount a payload states as `amountMinor` with `currency`, or `None` if it states none.
    ///
    /// A payload that lists amounts names their total at the top, or the list itself counts. An amount in another
    /// form is refused: whoever carries out the payload would read a sum this rule has not seen. So is money in
    /// another `…Minor` field, such as `depositMinor`, unless the stated amount covers it.
    pub fn stated(payload: &Value) -> Result<Option<Self>, KernelError> {
        let mut total = None;
        let mut listed = Vec::new();
        let mut other = 0;
        collect(payload, None, true, &mut total, &mut listed, &mut other)?;
        let parts = listed
            .into_iter()
            .try_fold(None::<Self>, |sum, part| match sum {
                Some(sum) => sum.plus(part).map(Some),
                None => Ok(Some(part)),
            })?;
        let stated = match (total, parts) {
            (Some(total), Some(parts)) => {
                if parts.minor > total.minor {
                    return Err(KernelError::validation(
                        "amountMinor must cover the amounts the payload lists",
                    ));
                }
                Some(total.or_larger(parts)?)
            }
            (total, parts) => total.or(parts),
        };
        if other > stated.as_ref().map_or(0, |stated| stated.minor) {
            return Err(KernelError::validation(
                "a payload that names money states all of it as amountMinor and currency",
            ));
        }
        Ok(stated)
    }
}

fn collect(
    value: &Value,
    currency: Option<&str>,
    top: bool,
    total: &mut Option<BoundAmount>,
    listed: &mut Vec<BoundAmount>,
    other: &mut i64,
) -> Result<(), KernelError> {
    match value {
        Value::Object(fields) => {
            let currency = fields
                .get("currency")
                .and_then(Value::as_str)
                .filter(|c| !c.trim().is_empty())
                .or(currency);
            for (name, value) in fields {
                let key: String = name
                    .chars()
                    .filter(char::is_ascii_alphanumeric)
                    .map(|c| c.to_ascii_lowercase())
                    .collect();
                if key == "amount" && (value.is_number() || value.is_string()) {
                    return Err(KernelError::validation(format!(
                        "'{name}' is not an exact amount; state amountMinor and currency"
                    )));
                }
                if !key.ends_with("amountminor") {
                    if key.ends_with("minor") && value.is_number() {
                        // A number that is no whole amount is larger than any amount that could cover it.
                        *other = (*other).max(value.as_i64().map_or(i64::MAX, i64::saturating_abs));
                    }
                    collect(value, currency, false, total, listed, other)?;
                    continue;
                }
                let minor = value.as_i64().filter(|minor| *minor >= 0).ok_or_else(|| {
                    KernelError::validation(format!(
                        "'{name}' must be a whole amount of at least 0"
                    ))
                })?;
                let amount = BoundAmount {
                    minor,
                    unit: currency.map(currency_unit),
                };
                if top && key == "amountminor" {
                    if total.replace(amount).is_some() {
                        return Err(KernelError::validation("amountMinor is stated twice"));
                    }
                } else {
                    listed.push(amount);
                }
            }
            Ok(())
        }
        Value::Array(items) => items
            .iter()
            .try_for_each(|item| collect(item, currency, false, total, listed, other)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::LedgerEntry;
    use serde_json::json;

    fn stated(payload: Value) -> Result<Option<(i64, String)>, KernelError> {
        BoundAmount::stated(&payload).map(|amount| amount.map(|a| a.in_unit("EUR")))
    }

    #[test]
    fn a_payload_states_its_amount_wherever_it_stands() {
        let eur = |minor| Ok(Some((minor, "EUR".to_string())));
        assert_eq!(stated(json!({"orderId": "o-1"})), Ok(None));
        assert_eq!(stated(json!({"amountMinor": 0})), eur(0));
        assert_eq!(
            stated(json!({"amount_minor": 7100, "currency": "eur"})),
            eur(7100)
        );
        assert_eq!(
            stated(json!({"capture": {"amountMinor": 5, "currency": "USD"}})),
            Ok(Some((5, "USD".into())))
        );
        assert_eq!(
            stated(json!({"splits": [{"amountMinor": 60}, {"payoutAmountMinor": 40}]})),
            eur(100)
        );
        assert_eq!(
            stated(
                json!({"amountMinor": 100, "splits": [{"amountMinor": 60}, {"amountMinor": 40}]})
            ),
            eur(100)
        );
    }

    #[test]
    fn a_stated_amount_covers_other_money_fields() {
        assert_eq!(
            stated(json!({"amountMinor": 100, "depositMinor": 60, "feeMinor": 0})),
            Ok(Some((100, "EUR".into())))
        );
        assert_eq!(stated(json!({"feeMinor": 0, "isMinor": true})), Ok(None));
    }

    #[test]
    fn an_amount_that_cannot_be_counted_is_refused() {
        for payload in [
            json!({"depositMinor": 60}),
            json!({"terms": [{"total_minor": 60}]}),
            json!({"amountMinor": 0, "totalMinor": 60}),
            json!({"totalMinor": 0.5}),
            json!({"totalMinor": -60}),
            json!({"amount": 71}),
            json!({"amount": "71.00", "amountMinor": 1}),
            json!({"amountMinor": "7100"}),
            json!({"amountMinor": 71.5}),
            json!({"amountMinor": -1}),
            json!({"amountMinor": 1, "amount_minor": 2}),
            json!({"amountMinor": 1, "splits": [{"amountMinor": 60}]}),
            json!({"amountMinor": 9, "currency": "EUR", "fee": {"amountMinor": 1, "currency": "USD"}}),
        ] {
            assert!(stated(payload.clone()).is_err(), "{payload}");
        }
    }

    #[test]
    fn a_posting_binds_its_debits_in_one_unit() {
        let posting = |entries| LedgerTransaction {
            tenant: "shop".into(),
            id: "tx".into(),
            agreement_id: None,
            idempotency_key: "tx".into(),
            description: String::new(),
            reversals_tx_id: None,
            entries,
        };
        let one = posting(vec![
            LedgerEntry::debit("a", "EUR", 60),
            LedgerEntry::debit("b", "EUR", 40),
            LedgerEntry::credit("c", "EUR", 100),
        ]);
        assert_eq!(
            BoundAmount::posted(&one).unwrap(),
            BoundAmount::new(100, "EUR")
        );
        let two = posting(vec![
            LedgerEntry::debit("a", "EUR", 60),
            LedgerEntry::debit("b", "USD", 40),
        ]);
        assert!(BoundAmount::posted(&two).is_err());
        assert!(
            BoundAmount::new(i64::MAX, "EUR")
                .plus(BoundAmount::new(1, "EUR"))
                .is_err()
        );
    }
}
