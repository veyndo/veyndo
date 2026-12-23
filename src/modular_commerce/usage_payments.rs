//! Money that arrived for a bill of metered use, or went back: booked once per receipt against the bill of its period, and shared with the partners the model of the order names.
//!
//! The shop collects nothing here. A period is billed on the account of the buyer in the agreement; what the merchant
//! records takes it off again, never more than the bill, against a cash account of that period alone.
use super::metering::kernel_period;
use super::{map_kernel_err, post_accounts_and_tx_in_conn};
use crate::foundation::{App, merchant};
use crate::ports::orders_kernel::shares;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::document::view;
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Result, bad, conflict};
use veyndo_kernel::binding::Agreement;
use veyndo_kernel::effects::AttestationMode;
use veyndo_kernel::ledger::{EntrySide, LedgerAccount, LedgerEntry, LedgerTransaction};
use veyndo_kernel::store::PgKernelStore;
use veyndo_orders::domain::kernel_steps::{BILL_USAGE, USAGE_BILLED, USAGE_PAID, USAGE_REFUNDED};
use veyndo_orders::ports::{OrderFact, OrderRecord, kernel, order_of};
use veyndo_orders::store::order_mutation::lock_data;
use veyndo_payments::domain::payouts::use_reference;

/// Whether the buyer paid or got money back.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Direction {
    Paid,
    Refunded,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct UsagePaymentReq {
    /// The order, or the subscription, the period was billed for.
    order_id: String,
    period_key: String,
    amount_minor: i64,
    receipt: String,
    kind: Direction,
}

/// What the tool takes.
pub(super) fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "orderId": {"type": "string", "minLength": 1, "description": "The order, or the subscription, whose use was billed."},
            "periodKey": {"type": "string", "minLength": 1, "description": "The billed period, such as 2026-12 or 2026-12-24."},
            "amountMinor": {"type": "integer", "minimum": 1, "description": "In minor units of the currency of the bill."},
            "receipt": {"type": "string", "minLength": 1, "maxLength": 120, "description": "The name of the payment at the bank or provider. The same receipt counts once."},
            "kind": {"type": "string", "enum": ["paid", "refunded"]}
        },
        "required": ["orderId", "periodKey", "amountMinor", "receipt", "kind"],
        "additionalProperties": false
    })
}

/// The bill of one period as the metered line of the agreement recorded it.
#[derive(Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Bill {
    subscription_id: String,
    period_key: String,
    total_minor: i64,
    currency: String,
}

async fn bill_of(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    req: &UsagePaymentReq,
) -> Result<Bill> {
    let facts = PgKernelStore::list_attestations_in_conn(conn, tenant, &agreement.id)
        .await
        .map_err(map_kernel_err)?;
    (facts.iter().map(|stored| &stored.attestation))
        .filter(|fact| fact.attestation_type == USAGE_BILLED)
        .map(|fact| view::<Bill>(&fact.evidence))
        .find(|bill| bill.subscription_id == req.order_id && bill.period_key == req.period_key)
        .ok_or_else(|| conflict("This period has no bill yet"))
}

/// The account that holds what was paid for one bill.
fn cash_account(agreement: &str, period: &str, currency: &str) -> String {
    format!("acct:usage_cash:{agreement}:{period}:{currency}")
}

/// Book the money once per receipt; whether this call did it.
async fn book(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    (req, bill, period): (&UsagePaymentReq, &Bill, &str),
    cash_minor: i64,
) -> Result<Option<String>> {
    let currency = bill.currency.as_str();
    let event = match req.kind {
        Direction::Paid => "paid",
        Direction::Refunded => "refunded",
    };
    let key = format!("usage:{}:{period}:{event}:{}", agreement.id, req.receipt);
    let before = PgKernelStore::find_ledger_transaction_in_conn(&mut *conn, tenant, &key)
        .await
        .map_err(map_kernel_err)?;
    if let Some(id) = before {
        let stored = PgKernelStore::ledger_transaction_in_conn(conn, tenant, &id)
            .await
            .map_err(map_kernel_err)?;
        let debits = stored
            .entries
            .iter()
            .filter(|one| one.side == EntrySide::Debit);
        if debits.map(|one| one.amount_minor).sum::<i64>() != req.amount_minor {
            return Err(conflict(
                "This receipt was already recorded with another amount",
            ));
        }
        return Ok(None);
    }
    let left = match req.kind {
        Direction::Paid => bill.total_minor - cash_minor,
        Direction::Refunded => cash_minor,
    };
    if req.amount_minor > left {
        return Err(conflict(match req.kind {
            Direction::Paid => "The payments of this period would exceed its bill",
            Direction::Refunded => "This period has not been paid that much",
        }));
    }
    let account = |id: String, holder: &str, kind: &str| LedgerAccount {
        tenant: tenant.into(),
        id,
        agreement_id: Some(agreement.id.clone()),
        holder_ref: holder.into(),
        account_kind: kind.into(),
        unit: currency.into(),
        balance_minor: 0,
        revision: 1,
    };
    let cash = account(
        cash_account(&agreement.id, period, currency),
        "merchant",
        "cash",
    );
    let buyer = account(
        format!("acct:buyer:{}:{currency}", agreement.id),
        "buyer",
        "receivable",
    );
    let (up, down) = match req.kind {
        Direction::Paid => (&cash.id, &buyer.id),
        Direction::Refunded => (&buyer.id, &cash.id),
    };
    let posting = LedgerTransaction {
        tenant: tenant.into(),
        id: format!("ltx:{key}"),
        agreement_id: Some(agreement.id.clone()),
        idempotency_key: key,
        description: format!("Bill of period {period} {event}"),
        reversals_tx_id: None,
        entries: vec![
            LedgerEntry::debit(up, currency, req.amount_minor),
            LedgerEntry::credit(down, currency, req.amount_minor),
        ],
    };
    post_accounts_and_tx_in_conn(conn, Some((vec![cash, buyer], posting))).await
}

pub(super) async fn exec_record_payment(
    a: &App,
    t: &str,
    mut req: UsagePaymentReq,
) -> Result<Value> {
    if req.amount_minor <= 0 {
        return Err(bad("The amount must be more than zero"));
    }
    // Blanks around the number do not make another receipt of it.
    req.receipt = req.receipt.trim().to_owned();
    if req.receipt.is_empty() || req.receipt.len() > 120 {
        return Err(bad("Name the receipt with up to 120 characters"));
    }
    let mut tx = a.core.db.begin().await?;
    let agreement = kernel()?
        .find_subscription_agreement(&mut tx, t, &req.order_id)
        .await?
        .ok_or_else(|| conflict("No agreement bills this use"))?;
    let order = order_of(&agreement);
    lock_data(&mut tx, t, order).await?;
    PgKernelStore::lock_agreement_in_conn(&mut tx, t, &agreement.id)
        .await
        .map_err(map_kernel_err)?;
    let bill = bill_of(&mut tx, t, &agreement, &req).await?;
    let period = kernel_period(&agreement, &req.order_id, &req.period_key);
    let cash = cash_account(&agreement.id, &period, &bill.currency);
    let paid_before = PgKernelStore::lock_ledger_balance_in_conn(&mut tx, t, &cash)
        .await
        .map_err(map_kernel_err)?
        .unwrap_or(0);
    let posted = book(&mut tx, t, &agreement, (&req, &bill, &period), paid_before).await?;
    let created = posted.is_some();
    let change = match req.kind {
        _ if !created => 0,
        Direction::Paid => req.amount_minor,
        Direction::Refunded => -req.amount_minor,
    };
    let paid_minor = paid_before + change;
    let reference = use_reference(order, &period);
    if let Some(posted) = &posted {
        let (event, way) = match req.kind {
            Direction::Paid => (USAGE_PAID, "paid"),
            Direction::Refunded => (USAGE_REFUNDED, "refunded"),
        };
        kernel()?
            .attest(
                &mut tx,
                t,
                order,
                OrderFact {
                    obligation: BILL_USAGE,
                    record: Some(OrderRecord {
                        id: &req.order_id,
                        line: None,
                        may_add: false,
                    }),
                    mode: AttestationMode::Evidence,
                    event,
                    evidence: json!({
                        "reference": reference,
                        "periodKey": req.period_key,
                        "amountMinor": req.amount_minor,
                        "currency": bill.currency,
                        "receipt": req.receipt,
                        "ledgerTransactionId": posted,
                    }),
                    key: &format!("usage:{period}:{way}:{}", req.receipt),
                },
            )
            .await?;
        shares::follow_use(
            &mut tx,
            t,
            &agreement,
            (&reference, &bill.currency),
            (paid_minor, bill.total_minor),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(json!({
        "orderId": req.order_id,
        "periodKey": req.period_key,
        "reference": reference,
        "currency": bill.currency,
        "billedMinor": bill.total_minor,
        "paidMinor": paid_minor,
        "recorded": created,
        "kernelAgreementId": agreement.id,
        "kernelLedgerTxId": posted,
    }))
}

pub(super) async fn record_payment_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<Value>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let req = serde_json::from_value(req).map_err(|error| bad(error.to_string()))?;
    Ok(Json(exec_record_payment(&a, &t, req).await?))
}
