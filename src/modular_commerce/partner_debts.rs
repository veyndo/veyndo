//! Money a partner owes back because a refund came after the payout: recorded when the partner pays it, or set off against the next payout. The split says what is still owed; every amount is booked against the ledger accounts of the partner.
use super::partner_accounts::{PAYABLE, SETTLED};
use super::{agreement_for, attest_settlement, describe_posting, map_kernel_err};
use super::{post_accounts_and_tx_in_conn, split_store};
use crate::eis_access;
use crate::foundation::{App, merchant};
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::request_context::RequestContext;
use veyndo_core::store::previews::is_private_sandbox;
use veyndo_core::{Result, bad, conflict, uid};
use veyndo_kernel::binding::Agreement;
use veyndo_kernel::effects::AttestationMode;
use veyndo_kernel::ledger::{LedgerAccount, LedgerEntry, LedgerTransaction};
use veyndo_kernel::store::PgKernelStore;
use veyndo_orders::domain::kernel_steps::PAY_OUT_SHARES;
use veyndo_orders::ports::{kernel, order_of};
use veyndo_orders::store::order_mutation::add_activity;
use veyndo_orders::store::payment_ledger::order_numbers;
use veyndo_payments::domain::disputes::opaque;
use veyndo_payments::domain::payouts::{order_of_split, use_reference};
use veyndo_payments::service::payout_provider;
use veyndo_payments::store::partner_repayments::{self as repayments, CameBack, Debt, Repayment};
use veyndo_payments::store::split_list::SplitRecord;

/// The longest reference a repayment keeps.
const REFERENCE: usize = 200;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RecoverReq {
    /// The name of this request. The same one again counts once.
    id: String,
    order_id: String,
    party_id: String,
    amount_minor: i64,
    revision: i64,
    #[serde(default)]
    reference: Option<String>,
}

/// What the tool takes.
pub(super) fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": {"type": "string", "minLength": 1, "maxLength": 200, "pattern": "^[A-Za-z0-9_.:-]+$", "description": "A name for this request. The same request again is recorded once."},
            "orderId": {"type": "string", "minLength": 1, "description": "The reference of the split."},
            "partyId": {"type": "string", "minLength": 1, "description": "The partner who paid money back."},
            "amountMinor": {"type": "integer", "minimum": 1, "description": "In minor units of the currency of the split, at most what the partner still owes."},
            "revision": {"type": "integer", "minimum": 1},
            "reference": {"type": "string", "maxLength": REFERENCE, "description": "Where the money is found, such as the number of a bank statement."}
        },
        "required": ["id", "orderId", "partyId", "amountMinor", "revision"],
        "additionalProperties": false
    })
}

/// A reference as it is kept: its words with one space between them. Copied text can hold line breaks and control characters,
/// and the database takes no text with a zero character.
fn one_line(text: &str) -> String {
    let words = text.split(|c: char| c.is_whitespace() || c.is_control());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

/// A private sandbox records payouts nobody received, so nothing can come back.
async fn refuse_in_sandbox(conn: &mut PgConnection, tenant: &str) -> Result<()> {
    if is_private_sandbox(conn, tenant).await? {
        return Err(conflict(
            "A private sandbox moves no money, so no partner pays anything back here",
        ));
    }
    Ok(())
}

/// How the split behind a reference is stored: by its order, and by the period it divides the bill of.
fn split_name(agreement: Option<&Agreement>, reference: &str) -> String {
    let (order, period) = order_of_split(reference);
    let order = agreement.map_or(order, order_of);
    period.map_or_else(|| order.to_owned(), |period| use_reference(order, period))
}

/// The agreement and the name of the split behind a reference. Order, agreement and split are held in this order, as
/// every change of them does.
pub(super) async fn hold(
    conn: &mut PgConnection,
    tenant: &str,
    reference: &str,
) -> Result<(Option<Agreement>, String)> {
    let agreement = agreement_for(&mut *conn, tenant, reference).await?;
    if let Some(agreement) = &agreement {
        PgKernelStore::lock_agreement_in_conn(&mut *conn, tenant, &agreement.id)
            .await
            .map_err(map_kernel_err)?;
    }
    let split = split_name(agreement.as_ref(), reference);
    split_store::hold_split(conn, tenant, &split).await?;
    Ok((agreement, split))
}

/// What a payout deducts, held together with the split it pays. Two payouts that set off each other's orders hold them in
/// the same order, so neither waits for the other for good.
pub(super) async fn hold_debts(
    conn: &mut PgConnection,
    tenant: &str,
    (reference, party): (&str, &str),
    set_off_minor: i64,
) -> Result<Vec<Debt>> {
    if set_off_minor == 0 {
        return Ok(Vec::new());
    }
    refuse_in_sandbox(&mut *conn, tenant).await?;
    let (order, _) = order_of_split(reference);
    let agreement = kernel()?.find_agreement(&mut *conn, tenant, order).await?;
    let paid = split_name(agreement.as_ref(), reference);
    let currency = split_store::currency_of(&mut *conn, tenant, &paid).await?;
    let found = repayments::debts(&mut *conn, tenant, party, &currency).await?;
    let mut names: BTreeSet<String> = found.into_iter().map(|debt| debt.order_id).collect();
    names.insert(paid);
    for name in &names {
        hold(&mut *conn, tenant, name).await?;
    }
    // What is held cannot change any more; what came up in between waits for the next payout.
    let mut debts = repayments::debts(conn, tenant, party, &currency).await?;
    debts.retain(|debt| names.contains(&debt.order_id));
    let mut left = set_off_minor;
    for debt in &mut debts {
        debt.owed_minor = debt.owed_minor.min(left);
        left -= debt.owed_minor;
    }
    if left != 0 {
        return Err(conflict(
            "This is more than the partner owes from other orders",
        ));
    }
    debts.retain(|debt| debt.owed_minor > 0);
    Ok(debts)
}

/// The payout the other way round: the partner's account is owed less, and less was paid to the partner.
fn build_recovery_ledger_tx(
    tenant: &str,
    agreement: &str,
    one: &Repayment,
) -> Result<(Vec<LedgerAccount>, LedgerTransaction)> {
    let (party, currency) = (&one.party_id, &one.currency);
    let account = |kind: &str, name: &str| LedgerAccount {
        tenant: tenant.into(),
        id: format!("acct:{name}:{party}:{currency}"),
        agreement_id: Some(agreement.into()),
        holder_ref: party.clone(),
        account_kind: kind.into(),
        unit: currency.clone(),
        balance_minor: 0,
        revision: 1,
    };
    let (settled, payable) = (account(SETTLED, "settled"), account(PAYABLE, "party"));
    let key = format!("recovery:{agreement}:{}:{}", one.order_id, one.id);
    let posting = LedgerTransaction {
        tenant: tenant.into(),
        id: format!("ltx:{key}"),
        agreement_id: Some(agreement.into()),
        idempotency_key: key,
        description: match &one.set_off_against {
            Some(against) => format!("Set off against the payout for {against}"),
            None => format!("Repayment of {party}"),
        },
        reversals_tx_id: None,
        entries: vec![
            LedgerEntry::debit(&settled.id, currency, one.amount_minor),
            LedgerEntry::credit(&payable.id, currency, one.amount_minor),
        ],
    };
    posting.verify_conservation().map_err(map_kernel_err)?;
    Ok((vec![settled, payable], posting))
}

/// Who brings money back, for which split, and who recorded it.
struct Back<'a> {
    id: String,
    order_id: &'a str,
    party_id: &'a str,
    amount_minor: i64,
    reference: Option<String>,
    set_off_against: Option<&'a str>,
    recorded_by: &'a str,
}

/// Take money that came back off the debt, write down who recorded it and book it. The split is held.
async fn came_back(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: Option<&Agreement>,
    back: Back<'_>,
    revision: Option<i64>,
) -> Result<(i64, String, Option<String>)> {
    let left = split_store::recover(
        &mut *conn,
        tenant,
        split_store::Recovery {
            order_id: back.order_id,
            party_id: back.party_id,
            amount_minor: back.amount_minor,
            set_off_against: back.set_off_against,
        },
        revision,
    )
    .await?;
    let one = Repayment {
        id: back.id,
        order_id: back.order_id.into(),
        party_id: back.party_id.into(),
        currency: left.currency,
        currency_scale: left.currency_scale,
        amount_minor: back.amount_minor,
        reference: back.reference,
        set_off_against: back.set_off_against.map(str::to_owned),
        recorded_by: back.recorded_by.into(),
    };
    repayments::add(&mut *conn, tenant, &one).await?;
    let mut posted = None;
    if let Some(agreement) = agreement {
        let bundle = build_recovery_ledger_tx(tenant, &agreement.id, &one)?;
        posted = post_accounts_and_tx_in_conn(&mut *conn, Some(bundle)).await?;
        // The words of the merchant stay with the repayment; what the agreement keeps for good names only references.
        let evidence = json!({
            "partyId": one.party_id, "amountMinor": one.amount_minor, "currency": one.currency,
            "owedMinor": left.owed_minor, "repaymentId": one.id, "recordedBy": one.recorded_by,
            "setOffAgainst": one.set_off_against, "ledgerTransactionId": posted,
        });
        attest_settlement(
            &mut *conn,
            tenant,
            agreement,
            (PAY_OUT_SHARES, AttestationMode::Evidence),
            ("settlement.recovered", evidence),
            &format!("settlement:recovered:{}", one.id),
        )
        .await?;
    }
    // Amounts and partners are for members who may read payments; the history of an order is for everybody who may read it.
    let (order, _) = order_of_split(&one.order_id);
    let kind = match one.set_off_against {
        Some(_) => "partner.set_off",
        None => "partner.paid_back",
    };
    add_activity(conn, tenant, order, &one.recorded_by, kind, &json!({})).await?;
    Ok((left.owed_minor, one.currency, posted))
}

/// Deduct what the partner owes from other splits, each on its own agreement. `against` is the split that is paid out.
pub(super) async fn set_off(
    conn: &mut PgConnection,
    tenant: &str,
    (against, party): (&str, &str),
    by: &str,
    debts: &[Debt],
) -> Result<Vec<Value>> {
    let orders = debts.iter().map(|debt| order_of_split(&debt.order_id).0);
    let orders: Vec<String> = orders.map(str::to_owned).collect();
    let numbers = order_numbers(&mut *conn, tenant, &orders).await?;
    let mut parts = Vec::with_capacity(debts.len());
    for debt in debts {
        let (order, _) = order_of_split(&debt.order_id);
        let agreement = kernel()?.find_agreement(&mut *conn, tenant, order).await?;
        let back = Back {
            id: uid(),
            order_id: &debt.order_id,
            party_id: party,
            amount_minor: debt.owed_minor,
            reference: None,
            set_off_against: Some(against),
            recorded_by: by,
        };
        let (owed_minor, _, _) =
            came_back(&mut *conn, tenant, agreement.as_ref(), back, None).await?;
        parts.push(json!({
            "orderId": debt.order_id, "orderNumber": numbers.get(order), "amountMinor": debt.owed_minor, "owedMinor": owed_minor,
        }));
    }
    Ok(parts)
}

pub(super) async fn exec_recover(a: &App, t: &str, by: &str, mut req: RecoverReq) -> Result<Value> {
    if !opaque(&req.id) {
        return Err(bad(
            "The name of a request has 1 to 200 letters, digits or signs of _ - : .",
        ));
    }
    let reference = req.reference.take().map(|text| one_line(&text));
    let reference = reference.filter(|text| !text.is_empty());
    if reference
        .as_ref()
        .is_some_and(|text| text.chars().count() > REFERENCE)
    {
        return Err(bad("A reference has at most 200 characters"));
    }
    let mut tx = a.core.db.begin().await?;
    refuse_in_sandbox(&mut tx, t).await?;
    let (agreement, split) = hold(&mut tx, t, &req.order_id).await?;
    let before = repayments::find(&mut tx, t, &req.id).await?;
    let recorded = before.is_none();
    let (owed_minor, currency, posted) = if let Some(known) = before {
        let same = known.order_id == split
            && known.party_id == req.party_id
            && known.amount_minor == req.amount_minor
            && known.reference == reference
            && known.set_off_against.is_none();
        if !same {
            return Err(conflict(
                "This request was already recorded with other values",
            ));
        }
        let owed = split_store::owed_for(&mut tx, t, &split, &req.party_id).await?;
        (owed, known.currency, None)
    } else {
        let back = Back {
            id: req.id.clone(),
            order_id: &split,
            party_id: &req.party_id,
            amount_minor: req.amount_minor,
            reference,
            set_off_against: None,
            recorded_by: by,
        };
        came_back(&mut tx, t, agreement.as_ref(), back, Some(req.revision)).await?
    };
    tx.commit().await?;
    let mut out = json!({
        "id": req.id,
        "orderId": split,
        "partyId": req.party_id,
        "amountMinor": req.amount_minor,
        "currency": currency,
        "owedMinor": owed_minor,
        "recorded": recorded,
    });
    if recorded {
        describe_posting(&mut out, agreement.as_ref(), posted);
    }
    Ok(out)
}

pub(super) async fn recover_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<Value>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let req = serde_json::from_value(req).map_err(|error| bad(error.to_string()))?;
    Ok(Json(exec_recover(&a, &t, eis_access::own(&h), req).await?))
}

/// By split and partner, or by partner and currency.
type Named<T> = BTreeMap<(String, String), T>;

/// What the shop knows about the partners of a page of splits beyond the splits themselves.
#[derive(Default)]
pub(super) struct Partners {
    /// Whether a verified payout provider is connected.
    pub(super) provider: bool,
    /// Whether money can come back at all.
    pub(super) recovers: bool,
    owed: Named<i64>,
    back: Named<CameBack>,
    deducted: Named<i64>,
}

impl Partners {
    /// For the merchant, with what a payout can deduct.
    pub(super) async fn read(
        conn: &mut PgConnection,
        tenant: &str,
        rows: &[SplitRecord],
    ) -> Result<Self> {
        let mut parties = BTreeSet::new();
        for row in rows.iter().filter(|row| row.state == "open") {
            let (split, _) = row.settled()?;
            parties.extend(split.shares.into_iter().map(|share| share.party_id));
        }
        let parties: Vec<String> = parties.into_iter().collect();
        let mut partners = Self::known(&mut *conn, tenant, rows).await?;
        partners.provider = payout_provider::connected(&mut *conn, tenant).await?;
        partners.recovers = !is_private_sandbox(&mut *conn, tenant).await?;
        if partners.recovers && !parties.is_empty() {
            partners.owed = repayments::owed_by(&mut *conn, tenant, &parties).await?;
        }
        let mut latest: Vec<_> = (partners.back.values_mut())
            .flat_map(|back| &mut back.latest)
            .collect();
        let orders: BTreeSet<String> = (latest.iter())
            .filter_map(|one| one.set_off_against.as_deref())
            .map(|split| order_of_split(split).0.to_owned())
            .collect();
        let orders: Vec<String> = orders.into_iter().collect();
        let numbers = order_numbers(conn, tenant, &orders).await?;
        for one in &mut latest {
            let order = one.set_off_against.as_deref();
            let order = order.map(|split| order_of_split(split).0);
            one.set_off_number = order.and_then(|order| numbers.get(order).cloned().flatten());
        }
        Ok(partners)
    }

    /// For somebody who takes no step: only what came back and what was deducted.
    pub(super) async fn known(
        conn: &mut PgConnection,
        tenant: &str,
        rows: &[SplitRecord],
    ) -> Result<Self> {
        if rows.is_empty() {
            return Ok(Self::default());
        }
        let splits: Vec<String> = rows.iter().map(|row| row.order_id.clone()).collect();
        Ok(Self {
            back: repayments::of_splits(&mut *conn, tenant, &splits).await?,
            deducted: repayments::deducted(conn, tenant, &splits).await?,
            ..Self::default()
        })
    }

    /// What a payout of `waits_minor` can deduct for a partner.
    pub(super) fn set_off(&self, party: &str, currency: &str, waits_minor: i64) -> i64 {
        let owed = self.owed.get(&(party.to_owned(), currency.to_owned()));
        owed.copied().unwrap_or(0).min(waits_minor)
    }

    /// What came back from a partner of a split, and what was deducted from its payout.
    pub(super) fn account(&self, split: &str, party: &str) -> (CameBack, i64) {
        let name = (split.to_owned(), party.to_owned());
        (
            self.back.get(&name).cloned().unwrap_or_default(),
            self.deducted.get(&name).copied().unwrap_or(0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use veyndo_kernel::ledger::EntrySide;

    #[test]
    fn money_that_comes_back_reverses_a_payout() {
        let one = Repayment {
            id: "r-1".into(),
            order_id: "o-1".into(),
            party_id: "north".into(),
            currency: "EUR".into(),
            currency_scale: 2,
            amount_minor: 700,
            reference: Some("Bank 12".into()),
            set_off_against: None,
            recorded_by: "u-1".into(),
        };
        let (accounts, posting) = build_recovery_ledger_tx("shop", "agr-1", &one).unwrap();
        let kinds: Vec<_> = accounts
            .iter()
            .map(|one| one.account_kind.as_str())
            .collect();
        assert_eq!(kinds, [SETTLED, PAYABLE]);
        let sides: Vec<_> = (posting.entries.iter())
            .map(|entry| (entry.account_id.as_str(), entry.side, entry.amount_minor))
            .collect();
        assert_eq!(
            sides,
            [
                ("acct:settled:north:EUR", EntrySide::Debit, 700),
                ("acct:party:north:EUR", EntrySide::Credit, 700)
            ]
        );
        // What the merchant wrote stays out of the ledger.
        assert!(!format!("{posting:?}").contains("Bank 12"));
        assert_eq!(posting.idempotency_key, "recovery:agr-1:o-1:r-1");
    }

    #[test]
    fn a_reference_is_kept_as_one_line() {
        assert_eq!(one_line(" Bank\t12\r\nline\u{0}3 "), "Bank 12 line 3");
        assert_eq!(one_line(" \u{0}\n"), "");
    }

    #[test]
    fn a_split_is_named_by_its_order_and_period() {
        assert_eq!(split_name(None, "o-1"), "o-1");
        assert_eq!(split_name(None, "o-1:usage:2026-12"), "o-1:usage:2026-12");
    }
}
