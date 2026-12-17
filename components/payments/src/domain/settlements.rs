//! Immutable capture receipts and exact cumulative settlement for native partial/multiple captures.
use crate::domain::attempt::Attempt;
use crate::domain::refunds;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::document::view;

/// Independent monetary movement kinds tracked per obligation/agreement regardless of fulfilment type (B07).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MovementKind {
    Receivable,
    Authorization,
    Capture,
    Release,
    Refund,
    Payout,
    Adjustment,
}

/// One auditable monetary entry bound to an obligation, currency and optional provider reference.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MoneyMovement {
    pub id: String,
    pub obligation_id: String,
    pub kind: MovementKind,
    pub amount_minor: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_ref: Option<String>,
}

/// Fulfilment-independent settlement ledger for one obligation or agreement (B07).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObligationLedger {
    pub obligation_id: String,
    pub currency: String,
    pub scale: u8,
    pub movements: Vec<MoneyMovement>,
}

impl ObligationLedger {
    /// Project an existing payment attempt into the obligation-scoped settlement ledger.
    pub fn from_attempt(attempt: &Attempt, obligation_id: impl Into<String>) -> Self {
        let obligation_id = obligation_id.into();
        let mut movements = vec![MoneyMovement {
            id: format!("{}:receivable", attempt.id),
            obligation_id: obligation_id.clone(),
            kind: MovementKind::Receivable,
            amount_minor: attempt.amount,
            provider_ref: attempt.provider_order.clone(),
        }];
        let settled = captured(attempt);
        if settled > 0 {
            movements.push(MoneyMovement {
                id: format!("{}:capture", attempt.id),
                obligation_id: obligation_id.clone(),
                kind: MovementKind::Capture,
                amount_minor: settled,
                provider_ref: attempt.capture.clone(),
            });
        } else if attempt.state == "authorized" {
            movements.push(MoneyMovement {
                id: format!("{}:auth", attempt.id),
                obligation_id: obligation_id.clone(),
                kind: MovementKind::Authorization,
                amount_minor: attempt.amount,
                provider_ref: attempt.provider_order.clone(),
            });
        }
        if attempt.refunded > 0 {
            movements.push(MoneyMovement {
                id: format!("{}:refund", attempt.id),
                obligation_id: obligation_id.clone(),
                kind: MovementKind::Refund,
                amount_minor: attempt.refunded,
                provider_ref: None,
            });
        }
        Self {
            obligation_id,
            currency: attempt.currency.clone(),
            scale: attempt.currency_scale as u8,
            movements,
        }
    }

    /// Remaining unpaid receivable: receivables + adjustments - captures + refunds (floored at 0 when settled).
    pub fn open_balance_minor(&self) -> i64 {
        let mut due = 0i64;
        let mut settled = 0i64;
        for m in &self.movements {
            match m.kind {
                MovementKind::Receivable | MovementKind::Adjustment => due += m.amount_minor,
                MovementKind::Capture => settled += m.amount_minor,
                MovementKind::Refund => settled -= m.amount_minor,
                MovementKind::Authorization | MovementKind::Release | MovementKind::Payout => {}
            }
        }
        due - settled
    }

    /// Currently held authorization (e.g. rental security deposit) minus captures and explicit releases.
    pub fn authorized_hold_minor(&self) -> i64 {
        let mut held = 0i64;
        for m in &self.movements {
            match m.kind {
                MovementKind::Authorization => held += m.amount_minor,
                MovementKind::Capture | MovementKind::Release => {
                    held = (held - m.amount_minor).max(0);
                }
                _ => {}
            }
        }
        held
    }
}

/// The amount of one stored capture receipt.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CaptureReceipt {
    amount_minor: Value,
}

pub fn captured(p: &Attempt) -> i64 {
    p.ctx()
        .captured_amount_minor
        .as_i64()
        .unwrap_or_else(|| if p.capture.is_some() { p.amount } else { 0 })
}
pub fn closed(p: &Attempt) -> bool {
    p.ctx()
        .capture_closed
        .as_bool()
        .unwrap_or_else(|| captured(p) == p.amount)
}
pub fn multi(p: &Attempt) -> bool {
    let ctx = p.ctx();
    p.provider != "paypal" && ctx.intent == "authorize" && ctx.can("multi_capture")
}
pub fn summary(p: &Attempt) -> Value {
    let captured = captured(p);
    let closed = closed(p);
    let ctx = p.ctx();
    let mut receipts = ctx
        .capture_receipts
        .as_object()
        .cloned()
        .unwrap_or_default();
    if receipts.is_empty()
        && let Some(id) = &p.capture
    {
        receipts.insert(
            id.clone(),
            json!({"amountMinor":captured,"currency":p.currency}),
        );
    }
    let captures: Vec<Value> = receipts.iter().map(|(id, value)| json!({"id":id,"amountMinor":view::<CaptureReceipt>(value).amount_minor,"currency":p.currency,"refundedMinor":refunds::used(p,&p.context,id)})).collect();
    let ledger = ObligationLedger::from_attempt(p, &p.order);
    json!({"capturedMinor":captured,"refundedMinor":p.refunded,"captureClosed":closed,
        "remainingAuthorizationMinor":if closed {0}else{p.amount.saturating_sub(captured)},
        "openBalanceMinor":ledger.open_balance_minor(),
        "authorizedHoldMinor":ledger.authorized_hold_minor(),
        "multipleCapture":multi(p),"canCaptureMore":!closed && ["authorized","partially_captured","partially_refunded"].contains(&p.state.as_str()) && (ctx.authorization_id.is_string() || p.state == "authorized")
            && (captured==0 || multi(p)),"captures":captures})
}
pub fn state(p: &Attempt, settled: i64, refunded: i64, closed: bool) -> &'static str {
    if refunded > 0 {
        if refunded == settled && closed {
            "refunded"
        } else {
            "partially_refunded"
        }
    } else if ["cancelled", "expired", "captured_late"].contains(&p.state.as_str()) {
        "captured_late"
    } else if settled == p.amount {
        "captured"
    } else {
        "partially_captured"
    }
}

#[cfg(test)]
mod tests {
    use super::{captured, closed, multi, state, summary};
    use crate::domain::attempt::{Attempt, sample};
    use serde_json::json;
    #[test]
    fn partial_funds_are_not_full_payment_or_a_released_reservation() {
        let p = Attempt {
            id: "a".into(),
            provider: "example".into(),
            context: json!({}),
            tenant: "t".into(),
            order: "o".into(),
            amount: 1000,
            currency: "EUR".into(),
            currency_scale: 2,
            state: "authorized".into(),
            provider_order: None,
            capture: None,
            refunded: 0,
            adapter_version: "1.3.0".into(),
            environment: "simulation".into(),
            bn_code: "".into(),
        };
        assert_eq!(state(&p, 200, 0, false), "partially_captured");
        assert_eq!(state(&p, 200, 200, false), "partially_refunded");
        assert_eq!(state(&p, 200, 200, true), "refunded");
        assert_eq!(state(&p, 1000, 0, true), "captured");
    }
    #[test]
    fn captured_and_closed_follow_the_recorded_receipts_or_the_single_capture() {
        let mut p = sample();
        assert_eq!((captured(&p), closed(&p)), (0, false));
        p.capture = Some("cap-1".into());
        assert_eq!((captured(&p), closed(&p)), (1000, true));
        p.context = json!({"capturedAmountMinor":400});
        assert_eq!((captured(&p), closed(&p)), (400, false));
        p.context = json!({"capturedAmountMinor":400,"captureClosed":true});
        assert!(closed(&p));
    }

    #[test]
    fn multiple_capture_needs_an_authorization_and_the_declared_capability() {
        let mut p = sample();
        p.context = json!({"intent":"authorize","capabilities":["multi_capture"]});
        assert!(multi(&p));
        p.provider = "paypal".into();
        assert!(!multi(&p));
        p.provider = "example".into();
        p.context = json!({"intent":"capture","capabilities":["multi_capture"]});
        assert!(!multi(&p));
        p.context = json!({"intent":"authorize","capabilities":["refund"]});
        assert!(!multi(&p));
    }

    #[test]
    fn the_summary_reports_captures_refunds_and_the_remaining_authorization() {
        let mut p = sample();
        p.context = json!({"capturedAmountMinor":400,"captureReceipts":{"cap-1":{"amountMinor":400}},
            "providerRefunds":{"r1":{"captureId":"cap-1","amountMinor":150}}});
        p.refunded = 150;
        let s = summary(&p);
        assert_eq!(s["capturedMinor"], 400);
        assert_eq!(s["refundedMinor"], 150);
        assert_eq!(s["captureClosed"], false);
        assert_eq!(s["remainingAuthorizationMinor"], 600);
        assert_eq!(s["multipleCapture"], false);
        assert_eq!(
            s["captures"],
            json!([{"id":"cap-1","amountMinor":400,"currency":"EUR","refundedMinor":150}])
        );
        let mut single = sample();
        single.capture = Some("cap-9".into());
        let s = summary(&single);
        assert_eq!(s["remainingAuthorizationMinor"], 0);
        assert_eq!(s["captures"][0]["id"], "cap-9");
        assert_eq!(s["captures"][0]["amountMinor"], 1000);
    }

    #[test]
    fn obligation_ledger_tracks_physical_rental_deposit_and_metered_balances() {
        use super::{MoneyMovement, MovementKind, ObligationLedger};
        // Physical goods projected from existing payment attempt: capture + partial refund.
        let mut p = sample();
        p.capture = Some("cap-1".into());
        p.refunded = 250;
        let ledger = ObligationLedger::from_attempt(&p, "ord-1:device");
        assert_eq!(ledger.open_balance_minor(), 250);
        assert_eq!(ledger.authorized_hold_minor(), 0);

        // Rental: 50 EUR fee captured + 200 EUR deposit authorized then released on return.
        let mut rental = ObligationLedger {
            obligation_id: "ord-2:rental".into(),
            currency: "EUR".into(),
            scale: 2,
            movements: vec![
                MoneyMovement {
                    id: "m1".into(),
                    obligation_id: "ord-2:rental".into(),
                    kind: MovementKind::Receivable,
                    amount_minor: 5_000,
                    provider_ref: None,
                },
                MoneyMovement {
                    id: "m2".into(),
                    obligation_id: "ord-2:rental".into(),
                    kind: MovementKind::Capture,
                    amount_minor: 5_000,
                    provider_ref: Some("ch_1".into()),
                },
                MoneyMovement {
                    id: "m3".into(),
                    obligation_id: "ord-2:rental".into(),
                    kind: MovementKind::Authorization,
                    amount_minor: 20_000,
                    provider_ref: Some("auth_dep".into()),
                },
            ],
        };
        assert_eq!(rental.open_balance_minor(), 0);
        assert_eq!(rental.authorized_hold_minor(), 20_000);
        rental.movements.push(MoneyMovement {
            id: "m4".into(),
            obligation_id: "ord-2:rental".into(),
            kind: MovementKind::Release,
            amount_minor: 20_000,
            provider_ref: Some("rel_dep".into()),
        });
        assert_eq!(rental.authorized_hold_minor(), 0);
        assert_eq!(rental.open_balance_minor(), 0);
    }
}
