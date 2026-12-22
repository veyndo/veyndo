//! Which captures and refunds an attempt shows that it did not show before, each named by its provider receipt.
use crate::domain::attempt::Attempt;
use crate::domain::settlements::captured;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use veyndo_core::document::{lenient, view};

/// Amounts by receipt.
pub type Receipts = BTreeMap<String, i64>;

/// The money one update of an attempt moved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    pub captures: Receipts,
    pub refunds: Receipts,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Receipt {
    #[serde(deserialize_with = "lenient")]
    amount_minor: i64,
}

fn receipts(stored: &Value) -> Receipts {
    let rows = stored.as_object().into_iter().flatten();
    rows.map(|(id, row)| (id.clone(), view::<Receipt>(row).amount_minor))
        .collect()
}

/// The captures of an attempt. One that keeps no receipts has a single capture over its settled amount.
fn captures(p: &Attempt) -> Receipts {
    let mut known = receipts(&p.ctx().capture_receipts);
    if known.is_empty()
        && let Some(id) = &p.capture
    {
        known.insert(id.clone(), captured(p));
    }
    known
}

fn added(before: &Receipts, mut after: Receipts) -> Receipts {
    after.retain(|id, _| !before.contains_key(id));
    after
}

/// The receipts `after` has and `before` lacks.
pub fn moved(before: &Attempt, after: &Attempt) -> Moved {
    Moved {
        captures: added(&captures(before), captures(after)),
        refunds: added(
            &receipts(&before.ctx().provider_refunds),
            receipts(&after.ctx().provider_refunds),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::{Moved, moved};
    use crate::domain::attempt::{Attempt, sample};
    use serde_json::{Value, json};

    fn attempt(capture: Option<&str>, context: Value) -> Attempt {
        Attempt {
            capture: capture.map(str::to_string),
            context,
            ..sample()
        }
    }

    #[test]
    fn only_new_receipts_move_money() {
        let open = attempt(None, json!({}));
        // PayPal keeps the capture ID alone.
        let single = attempt(Some("cap-1"), json!({}));
        assert_eq!(
            moved(&open, &single),
            Moved {
                captures: [("cap-1".into(), 1000)].into(),
                ..Moved::default()
            }
        );
        assert_eq!(moved(&single, &single), Moved::default());

        // An attempt from before the receipts keeps its first capture when the second one adds them.
        let first = attempt(Some("cap-1"), json!({"capturedAmountMinor": 400}));
        let second = attempt(
            Some("cap-1"),
            json!({"capturedAmountMinor": 1000, "captureReceipts": {
                "cap-1": {"amountMinor": 400}, "cap-2": {"amountMinor": 600}}}),
        );
        assert_eq!(
            moved(&first, &second).captures,
            [("cap-2".into(), 600)].into()
        );

        let refund = |rows: Value| attempt(Some("cap-1"), json!({ "providerRefunds": rows }));
        let once = refund(json!({"r1": {"amountMinor": 250}}));
        let twice = refund(json!({"r1": {"amountMinor": 250}, "r2": {"amountMinor": 100}}));
        assert_eq!(moved(&single, &once).refunds, [("r1".into(), 250)].into());
        assert_eq!(moved(&once, &twice).refunds, [("r2".into(), 100)].into());
    }
}
