//! Money the shop owes its partners: the ledger accounts that name a partner or hold their shares, and what the views of an agreement leave out for a member without the right to read payments.
use crate::auth::allowed;
use veyndo_core::request_context::RequestContext;
use veyndo_kernel::replay::EntityKind;
use veyndo_kernel::store::AgreementProjection;

/// What a split sets aside from the agreement.
pub(super) const ESCROW: &str = "escrow";
/// What the shop owes a partner.
pub(super) const PAYABLE: &str = "payable";
/// What a partner was paid.
pub(super) const SETTLED: &str = "settled";
const KINDS: [&str; 3] = [ESCROW, PAYABLE, SETTLED];

/// How the evidence of a split, of a payout and of a refunded share is named.
const SETTLEMENT: &str = "settlement.";

/// The account kinds a member may not see: none with the right to read payments.
pub(super) fn withheld(h: &RequestContext) -> &'static [&'static str] {
    if allowed(h, "payments.read") {
        &[]
    } else {
        &KINDS
    }
}

/// Leaves out the partner accounts of an agreement, the amounts in the evidence of its settlement and the ledger rows a
/// replay finds different. The steps themselves stay visible: they belong to the order.
pub(super) fn leave_out(withheld: &[&str], projection: &mut AgreementProjection) {
    if withheld.is_empty() {
        return;
    }
    projection
        .ledger_accounts
        .retain(|account| !withheld.contains(&account.account_kind.as_str()));
    for recorded in &mut projection.attestations {
        if recorded
            .attestation
            .attestation_type
            .starts_with(SETTLEMENT)
        {
            recorded.attestation.evidence = serde_json::Value::Null;
        }
    }
}

/// Whether a replay may name this kind of row to a member these accounts are withheld from.
pub(super) fn names(withheld: &[&str], kind: EntityKind) -> bool {
    withheld.is_empty() || kind != EntityKind::LedgerAccount
}
