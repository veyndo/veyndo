//! Provider-neutral payouts, balances and fee breakdowns: the typed observations a provider account answers with, their money checks, and the reconciliation CSV for accounting.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::{Result, bad, conflict};

/// What stands between an order and the period in the name of a split of the money for metered use.
const USE: &str = ":usage:";

/// The name of the split of what was paid for one billed period of an order.
pub fn use_reference(order: &str, period: &str) -> String {
    format!("{order}{USE}{period}")
}

/// The order a split belongs to, and the billed period when it divides the money of one.
pub fn order_of_split(reference: &str) -> (&str, Option<&str>) {
    match reference.split_once(USE) {
        Some((order, period)) => (order, Some(period)),
        None => (reference, None),
    }
}

/// The balance of one currency at the provider account.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Balance {
    pub currency: String,
    pub currency_scale: i16,
    pub available_minor: i64,
    pub pending_minor: i64,
    #[serde(default)]
    pub reserved_minor: i64,
}

/// One payout to the merchant's bank account (or a debit from it when negative).
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Payout {
    pub id: String,
    pub amount_minor: i64,
    pub currency: String,
    pub currency_scale: i16,
    pub status: String,
    pub created_at: String,
    pub arrival_date: String,
    #[serde(default = "standard")]
    pub method: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_code: Option<String>,
    #[serde(default)]
    pub automatic: bool,
}

fn standard() -> String {
    "standard".into()
}

/// One fee within a transaction.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fee {
    pub category: String,
    pub amount_minor: i64,
    pub currency: String,
}

/// One balance transaction a payout contains.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Transaction {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub amount_minor: i64,
    pub fee_minor: i64,
    pub net_minor: i64,
    pub currency: String,
    pub created_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_ref: Option<String>,
    #[serde(default)]
    pub fees: Vec<Fee>,
}

pub const PAYOUT_STATES: [&str; 5] = ["pending", "in_transit", "paid", "failed", "cancelled"];
pub const TRANSACTION_KINDS: [&str; 8] = [
    "charge",
    "refund",
    "dispute",
    "dispute_reversal",
    "fee",
    "adjustment",
    "payout",
    "other",
];

/// A currency code and the scale every amount of it uses.
fn currency(code: &str, scale: i16) -> bool {
    code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase()) && (0..=4).contains(&scale)
}

fn time(value: &str) -> bool {
    chrono::DateTime::parse_from_rfc3339(value).is_ok()
}

impl Balance {
    pub fn validate(&self) -> Result<()> {
        if !currency(&self.currency, self.currency_scale)
            || self.pending_minor < 0
            || self.reserved_minor < 0
        {
            return Err(bad("Invalid provider balance"));
        }
        Ok(())
    }
}

impl Payout {
    pub fn validate(&self) -> Result<()> {
        if !crate::domain::disputes::opaque(&self.id)
            || !currency(&self.currency, self.currency_scale)
            || !PAYOUT_STATES.contains(&self.status.as_str())
            || !time(&self.created_at)
            || chrono::NaiveDate::parse_from_str(&self.arrival_date, "%Y-%m-%d").is_err()
            || !["standard", "instant"].contains(&self.method.as_str())
            || self
                .failure_code
                .as_ref()
                .is_some_and(|c| c.is_empty() || c.len() > 64)
            || (self.status == "failed") != self.failure_code.is_some()
        {
            return Err(bad("Invalid provider payout"));
        }
        Ok(())
    }
}

impl Transaction {
    /// Checks the fee breakdown and the net amount exactly, in the payout's currency.
    pub fn validate(&self, payout: &Payout) -> Result<()> {
        let fees: Option<i64> = self
            .fees
            .iter()
            .try_fold(0i64, |sum, f| sum.checked_add(f.amount_minor));
        if !crate::domain::disputes::opaque(&self.id)
            || !TRANSACTION_KINDS.contains(&self.kind.as_str())
            || self.currency != payout.currency
            || self.fee_minor < 0
            || self.amount_minor.checked_sub(self.fee_minor) != Some(self.net_minor)
            || fees != Some(self.fee_minor)
            || self.fees.len() > 8
            || self.fees.iter().any(|f| {
                !["provider", "platform", "tax"].contains(&f.category.as_str())
                    || f.amount_minor < 0
                    || f.currency != payout.currency
            })
            || !time(&self.created_at)
            || self
                .attempt_id
                .as_ref()
                .is_some_and(|v| !crate::domain::disputes::opaque(v))
            || self
                .source_ref
                .as_ref()
                .is_some_and(|v| !crate::domain::disputes::opaque(v))
        {
            return Err(bad("Invalid provider payout transaction"));
        }
        Ok(())
    }
}

/// The totals of a set of transactions: gross, fees and net, with the fee split by category.
#[derive(Serialize, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub gross_minor: i64,
    pub fee_minor: i64,
    pub net_minor: i64,
    pub provider_fee_minor: i64,
    pub platform_fee_minor: i64,
    pub tax_fee_minor: i64,
    pub count: usize,
}

pub fn totals(rows: &[Transaction]) -> Totals {
    let mut t = Totals::default();
    for r in rows {
        t.gross_minor = t.gross_minor.saturating_add(r.amount_minor);
        t.fee_minor = t.fee_minor.saturating_add(r.fee_minor);
        t.net_minor = t.net_minor.saturating_add(r.net_minor);
        for f in &r.fees {
            let slot = match f.category.as_str() {
                "provider" => &mut t.provider_fee_minor,
                "platform" => &mut t.platform_fee_minor,
                _ => &mut t.tax_fee_minor,
            };
            *slot = slot.saturating_add(f.amount_minor);
        }
        t.count += 1;
    }
    t
}

/// An exact minor amount as a decimal string with the currency's scale (`-1234`, 2 → `-12.34`).
pub fn decimal(minor: i64, scale: i16) -> String {
    let scale = scale.clamp(0, 4) as u32;
    if scale == 0 {
        return minor.to_string();
    }
    let unit = 10u64.pow(scale);
    let magnitude = minor.unsigned_abs();
    format!(
        "{}{}.{:0width$}",
        if minor < 0 { "-" } else { "" },
        magnitude / unit,
        magnitude % unit,
        width = scale as usize
    )
}

/// One CSV field: quoted when needed, and a leading formula character is neutralized for spreadsheets.
fn field(value: &str) -> String {
    let safe =
        if value.starts_with(['=', '+', '-', '@', '\t', '\r']) && value.parse::<f64>().is_err() {
            format!("'{value}")
        } else {
            value.to_owned()
        };
    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

/// The header of the reconciliation export.
pub const CSV_HEADER: &str = "payout_id,payout_status,payout_arrival_date,transaction_id,type,created_at,currency,gross,fee,net,provider_fee,platform_fee,tax_fee,order_number,attempt_id,source_ref";

/// The reconciliation CSV of one payout; `order` names the order number of a known attempt.
pub fn csv(
    payout: &Payout,
    rows: &[Transaction],
    order: &dyn Fn(&str) -> Option<String>,
) -> String {
    let mut out = String::from(CSV_HEADER);
    out.push('\n');
    let s = payout.currency_scale;
    for r in rows {
        let part = |category: &str| {
            r.fees
                .iter()
                .filter(|f| f.category == category)
                .map(|f| f.amount_minor)
                .sum::<i64>()
        };
        let number = r.attempt_id.as_deref().and_then(order).unwrap_or_default();
        let cells = [
            payout.id.clone(),
            payout.status.clone(),
            payout.arrival_date.clone(),
            r.id.clone(),
            r.kind.clone(),
            r.created_at.clone(),
            r.currency.clone(),
            decimal(r.amount_minor, s),
            decimal(r.fee_minor, s),
            decimal(r.net_minor, s),
            decimal(part("provider"), s),
            decimal(part("platform"), s),
            decimal(part("tax"), s),
            number,
            r.attempt_id.clone().unwrap_or_default(),
            r.source_ref.clone().unwrap_or_default(),
        ];
        out.push_str(&cells.iter().map(|c| field(c)).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    out
}

/// One beneficiary share inside a multi-provider commercial transaction (C08/C09).
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BeneficiaryShare {
    pub party_id: String,
    pub role: String,
    pub obligation_id: String,
    pub share_minor: i64,
    /// Written by the server when it stores the split. What a caller sends here has no effect.
    #[serde(default)]
    pub provider_verified: bool,
}

impl BeneficiaryShare {
    /// Whether the share is money for somebody else. The marketplace's part (`platform`) is the shop's own and stays where it
    /// is, whatever it is called in the split, and nobody is paid nothing. Every payout, figure and list asks this rule; the
    /// queries ask its twin in the database, `settlement_paid_parties`.
    pub fn is_paid_out(&self) -> bool {
        self.share_minor > 0 && !self.is_of_the_shop()
    }

    /// The marketplace's own part of the split.
    fn is_of_the_shop(&self) -> bool {
        self.role == "platform"
    }
}

/// Where a share stands.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ShareState {
    /// It stays with the shop.
    Own,
    /// It waits to be paid out.
    Open,
    /// Refunds took it back, and nobody holds any of it: the partner was not paid or paid everything back.
    Refunded,
    /// It was paid out.
    Released,
    /// It was paid out, refunds took from it afterwards, and the partner has not paid all of that back.
    ToRecover,
}

/// What became of a share: its state, what refunds took back from it, what its partner gets now and what the partner owes back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    pub state: ShareState,
    pub refunded_minor: i64,
    /// What a payout pays the partner now, for every share of the split. Named once, at the first of them that waits.
    pub waits_minor: Option<i64>,
    /// Named once for a partner with several shares, at the first of them. None where the shop has not written it down.
    pub owed_back_minor: Option<i64>,
    /// Whether the partner was paid before and gets money of the split again.
    pub again: bool,
}

/// What happened to a split since it was recorded.
#[derive(Clone, Copy, Debug)]
pub struct Course<'a> {
    pub refunded_minor: i64,
    /// The parties whose shares were paid out.
    pub released: &'a [String],
    /// What refunds took from a partner after the payout, less what the partner paid back. 0 is a debt that is settled; below 0
    /// the shop owes the partner, because the buyer's money came again after the partner had paid it back.
    pub owed_back: &'a BTreeMap<String, i64>,
}

impl Course<'_> {
    /// What a partner who was paid already gets again.
    fn owed_to(&self, party: &str) -> Option<i64> {
        let owed = self.owed_back.get(party).copied()?;
        (owed < 0 && self.is_released(party)).then(|| -owed)
    }

    fn is_released(&self, party: &str) -> bool {
        self.released.iter().any(|released| released == party)
    }
}

/// What a refund that was not paid yet will change for one partner.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PartnerChange {
    pub party_id: String,
    /// How much less the partner has of the order.
    pub less_minor: i64,
    /// How much of it was paid out already and has to come back from the partner.
    pub owes_minor: i64,
}

/// Currency-scoped split of a transaction across multiple executing/beneficiary providers (C08/C09).
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettlementSplit {
    pub currency: String,
    pub currency_scale: i16,
    pub gross_minor: i64,
    pub shares: Vec<BeneficiaryShare>,
}

impl SettlementSplit {
    /// Divides money among partners by shares in 1/10000, each rounded down. The shop is `merchant` and keeps the rest.
    pub fn by_bps(
        (currency, currency_scale): (&str, i16),
        gross_minor: i64,
        group: &str,
        partners: &[(String, String, u32)],
    ) -> Result<Self> {
        let share = |party: &str, role: &str, share_minor| BeneficiaryShare {
            party_id: party.into(),
            role: role.into(),
            obligation_id: group.into(),
            share_minor,
            provider_verified: false,
        };
        let mut shares = Vec::with_capacity(partners.len() + 1);
        let mut left = gross_minor;
        for (party, role, bps) in partners {
            let part = i64::try_from(i128::from(gross_minor) * i128::from(*bps) / 10_000)
                .map_err(|_| bad("Settlement split overflow"))?;
            left -= part;
            shares.push(share(party, role, part));
        }
        shares.push(share("merchant", "platform", left));
        let split = Self {
            currency: currency.into(),
            currency_scale,
            gross_minor,
            shares,
        };
        split.validate()?;
        Ok(split)
    }

    /// Validates currency bounds, non-negative shares and exact conservation of every minor unit.
    pub fn validate(&self) -> Result<()> {
        if !currency(&self.currency, self.currency_scale)
            || self.gross_minor < 0
            || self.shares.is_empty()
        {
            return Err(bad("Invalid settlement split"));
        }
        let mut sum: i64 = 0;
        for share in &self.shares {
            if share.party_id.trim().is_empty() || share.share_minor < 0 {
                return Err(bad("Invalid beneficiary share"));
            }
            sum = sum
                .checked_add(share.share_minor)
                .ok_or_else(|| bad("Settlement split overflow"))?;
        }
        if sum != self.gross_minor {
            return Err(bad(
                "Beneficiary shares do not sum to gross transaction amount",
            ));
        }
        Ok(())
    }

    /// Every real payout requires an approved/verified provider account (C09); `provider_verified` is what the server
    /// found at this moment, not what the split was stored with. The party gets every share it has in the split, less
    /// what refunds have taken back from them. The shop's own share is not paid out to anybody.
    pub fn release_payout(
        &self,
        party_id: &str,
        refunded_minor: i64,
        provider_verified: bool,
    ) -> Result<i64> {
        let refunded = self.refunded_parts(refunded_minor)?;
        let shares = self.shares.iter().zip(refunded);
        let theirs: Vec<(&BeneficiaryShare, i64)> = shares
            .filter(|(share, _)| share.party_id == party_id)
            .collect();
        if theirs.is_empty() {
            return Err(bad("Unknown beneficiary party"));
        }
        if !theirs.iter().any(|(share, _)| share.is_paid_out()) {
            let of_the_shop = theirs.iter().any(|(share, _)| share.is_of_the_shop());
            return Err(conflict(if of_the_shop {
                "This share stays with the shop; there is nothing to pay out"
            } else {
                "The share of this partner is zero; there is nothing to pay out"
            }));
        }
        if !provider_verified {
            return Err(conflict(
                "Payout refused: no verified payout provider is connected",
            ));
        }
        Ok(theirs
            .iter()
            .filter(|(share, _)| share.is_paid_out())
            .map(|(share, back)| share.share_minor - back)
            .sum())
    }

    /// What a payout pays the party now: what refunds left of its shares, or what a partner who was paid already gets again.
    pub fn payout(
        &self,
        party_id: &str,
        course: Course<'_>,
        provider_verified: bool,
    ) -> Result<i64> {
        let first = self.release_payout(party_id, course.refunded_minor, provider_verified)?;
        if course.is_released(party_id) {
            return course
                .owed_to(party_id)
                .ok_or_else(|| conflict("Beneficiary payout already released"));
        }
        if course.refunded_minor > 0 && course.refunded_minor >= self.gross_minor {
            return Err(conflict("Refunds took back the whole amount"));
        }
        Ok(first)
    }

    /// Whether nobody waits for money of the split any more.
    pub fn is_paid(&self, course: Course<'_>) -> bool {
        self.shares.iter().all(|share| {
            !share.is_paid_out()
                || (course.is_released(&share.party_id)
                    && course.owed_to(&share.party_id).is_none())
        })
    }

    /// Where each share stands, in the order of the shares. `settlement_split_state` says the same of the whole split.
    pub fn standings(&self, course: Course<'_>) -> Result<Vec<Standing>> {
        let refunded = self.refunded_parts(course.refunded_minor)?;
        let in_full = course.refunded_minor >= self.gross_minor;
        let mut named = BTreeSet::new();
        let mut standings = Vec::with_capacity(self.shares.len());
        for (share, refunded_minor) in self.shares.iter().zip(&refunded) {
            let party = &share.party_id;
            let owed = course.owed_back.get(party).copied();
            let state = if !share.is_paid_out() {
                ShareState::Own
            } else if !course.is_released(party) {
                if in_full {
                    ShareState::Refunded
                } else {
                    ShareState::Open
                }
            } else {
                match owed {
                    Some(owed) if owed > 0 => ShareState::ToRecover,
                    Some(owed) if owed < 0 && !in_full => ShareState::Open,
                    None if in_full => ShareState::ToRecover,
                    Some(_) if in_full => ShareState::Refunded,
                    _ => ShareState::Released,
                }
            };
            let first =
                matches!(state, ShareState::ToRecover | ShareState::Open) && named.insert(party);
            let waits = || {
                course.owed_to(party).unwrap_or_else(|| {
                    let theirs = self.shares.iter().zip(&refunded);
                    theirs
                        .filter(|(one, _)| one.is_paid_out() && one.party_id == *party)
                        .map(|(one, back)| one.share_minor - back)
                        .sum()
                })
            };
            standings.push(Standing {
                state,
                refunded_minor: *refunded_minor,
                waits_minor: (first && state == ShareState::Open).then(waits),
                owed_back_minor: owed.filter(|_| first && state == ShareState::ToRecover),
                again: state == ShareState::Open && course.is_released(party),
            });
        }
        Ok(standings)
    }

    /// What every partner owes back once `party_id` paid back `amount_minor`: at most what this partner still owes.
    pub fn after_repayment(
        &self,
        party_id: &str,
        course: Course<'_>,
        amount_minor: i64,
    ) -> Result<BTreeMap<String, i64>> {
        if amount_minor <= 0 {
            return Err(bad("The amount must be more than zero"));
        }
        let theirs: Vec<&BeneficiaryShare> = (self.shares.iter())
            .filter(|share| share.party_id == party_id)
            .collect();
        if theirs.is_empty() {
            return Err(bad("Unknown beneficiary party"));
        }
        if theirs.iter().all(|share| share.is_of_the_shop()) {
            return Err(conflict(
                "This share stays with the shop; nobody owes it back",
            ));
        }
        let released = course.is_released(party_id);
        let owed = match course.owed_back.get(party_id) {
            Some(owed) if released && *owed > 0 => *owed,
            None if released && course.refunded_minor >= self.gross_minor => {
                return Err(conflict(
                    "The shop has not written down how much this partner owes back",
                ));
            }
            _ => return Err(conflict("This partner owes nothing back")),
        };
        if amount_minor > owed {
            return Err(conflict("This is more than the partner still owes"));
        }
        let mut left = course.owed_back.clone();
        left.insert(party_id.to_owned(), owed - amount_minor);
        Ok(left)
    }

    /// What each partner owes back once `taken` was taken from the shares, in their order; negative parts give back. A
    /// partner who was not paid owes nothing: the payout is smaller by what was taken. A debt that is settled stays as 0.
    pub fn owed_back_after(
        &self,
        course: Course<'_>,
        taken: &[(String, i64)],
    ) -> Result<BTreeMap<String, i64>> {
        let mut owed = course.owed_back.clone();
        for (share, (party, part)) in self.shares.iter().zip(taken) {
            if share.is_paid_out() && course.is_released(party) {
                let sum = owed.entry(party.clone()).or_default();
                *sum = (sum.checked_add(*part)).ok_or_else(|| bad("Refund overflow"))?;
            }
        }
        Ok(owed)
    }

    /// What one more refund of `refund_minor` changes for each partner it takes something from: how much less the partner has
    /// then, and how much of that was paid out already and has to come back.
    pub fn after_refund(
        &self,
        course: Course<'_>,
        refund_minor: i64,
    ) -> Result<Vec<PartnerChange>> {
        let total = (course.refunded_minor.checked_add(refund_minor))
            .ok_or_else(|| bad("Refund overflow"))?
            .min(self.gross_minor);
        let before = self.refunded_parts(course.refunded_minor)?;
        let after = self.refunded_parts(total)?;
        let mut changes: Vec<PartnerChange> = Vec::new();
        for (share, (before, after)) in self.shares.iter().zip(before.into_iter().zip(after)) {
            let less_minor = after - before;
            if !share.is_paid_out() || less_minor == 0 {
                continue;
            }
            match (changes.iter_mut()).find(|one| one.party_id == share.party_id) {
                Some(one) => one.less_minor += less_minor,
                None => changes.push(PartnerChange {
                    party_id: share.party_id.clone(),
                    less_minor,
                    owes_minor: 0,
                }),
            }
        }
        for one in &mut changes {
            if course.is_released(&one.party_id) {
                // What the shop owed the partner is taken off first.
                let owed = course.owed_back.get(&one.party_id).copied().unwrap_or(0);
                one.owes_minor = (owed + one.less_minor).max(0) - owed.max(0);
            }
        }
        Ok(changes)
    }

    /// What refunds of `refunded_minor` in total take back from each share, in the order of the shares. The parts add
    /// up exactly and no share gives more than it has. A larger total never takes less from any share, so the order
    /// and the number of the refunds change nothing.
    pub fn refunded_parts(&self, refunded_minor: i64) -> Result<Vec<i64>> {
        self.validate()?;
        if refunded_minor < 0 || refunded_minor > self.gross_minor {
            return Err(bad("Refund exceeds gross settlement amount"));
        }
        if self.gross_minor == 0 {
            return Ok(vec![0; self.shares.len()]);
        }
        let mut parts: Vec<i64> = self
            .shares
            .iter()
            .map(|share| {
                (i128::from(refunded_minor) * i128::from(share.share_minor)
                    / i128::from(self.gross_minor)) as i64
            })
            .collect();
        // Each minor unit left over by rounding down comes from the share that has given least for its size.
        let left = refunded_minor - parts.iter().sum::<i64>();
        let size = |at: usize| i128::from(self.shares[at].share_minor);
        for _ in 0..left {
            let next = (0..parts.len())
                .filter(|at| parts[*at] < self.shares[*at].share_minor)
                .reduce(|best, at| {
                    if size(at) * i128::from(parts[best] + 1)
                        > size(best) * i128::from(parts[at] + 1)
                    {
                        at
                    } else {
                        best
                    }
                });
            if let Some(at) = next {
                parts[at] += 1;
            }
        }
        Ok(parts)
    }

    /// What one more refund takes from each party when `already_minor` was refunded before.
    pub fn split_refund(
        &self,
        already_minor: i64,
        refund_minor: i64,
    ) -> Result<Vec<(String, i64)>> {
        let total = already_minor
            .checked_add(refund_minor)
            .ok_or_else(|| bad("Refund overflow"))?;
        let before = self.refunded_parts(already_minor)?;
        let after = self.refunded_parts(total)?;
        Ok(self
            .shares
            .iter()
            .zip(before.iter().zip(after))
            .map(|(share, (before, after))| (share.party_id.clone(), after - before))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn payout() -> Payout {
        serde_json::from_value(json!({"id":"po_1","amountMinor":9420,"currency":"EUR","currencyScale":2,"status":"paid","createdAt":"2026-11-28T00:00:00Z","arrivalDate":"2026-11-30"})).unwrap()
    }

    fn charge(amount: i64, fee: i64) -> Transaction {
        serde_json::from_value(json!({"id":"txn_1","type":"charge","amountMinor":amount,"feeMinor":fee,"netMinor":amount-fee,"currency":"EUR","createdAt":"2026-11-27T10:00:00Z","attemptId":"att-1","fees":[{"category":"provider","amountMinor":fee,"currency":"EUR"}]})).unwrap()
    }

    #[test]
    fn fees_and_net_amounts_are_exact() {
        let p = payout();
        p.validate().unwrap();
        charge(10000, 290).validate(&p).unwrap();
        let mut wrong = charge(10000, 290);
        wrong.net_minor += 1;
        assert!(wrong.validate(&p).is_err());
        let mut split = charge(10000, 290);
        split.fees[0].amount_minor = 200;
        assert!(split.validate(&p).is_err());
        let mut foreign = charge(10000, 290);
        foreign.currency = "USD".into();
        assert!(foreign.validate(&p).is_err());
        let mut failed = p.clone();
        failed.status = "failed".into();
        assert!(failed.validate().is_err());
        failed.failure_code = Some("account_closed".into());
        failed.validate().unwrap();
        assert!(serde_json::from_value::<Payout>(json!({"id":"po","amountMinor":1,"currency":"EUR","currencyScale":2,"status":"paid","createdAt":"2026-11-28T00:00:00Z","arrivalDate":"2026-11-30","iban":"DE00"})).is_err());
    }

    #[test]
    fn partners_get_their_part_of_what_is_left_of_the_money() {
        let partners = [("service-partner".to_owned(), "service".to_owned(), 1500)];
        let split = SettlementSplit::by_bps(("EUR", 2), 20_000, "bill", &partners).unwrap();
        let of = |refunded: i64| -> Vec<i64> {
            let back = split.refunded_parts(refunded).unwrap();
            (split.shares.iter().zip(back))
                .map(|(share, back)| share.share_minor - back)
                .collect()
        };
        assert_eq!(of(0), [3000, 17_000]);
        assert_eq!(of(3333), [2500, 14_167]);
        assert_eq!(of(16_500), [525, 2975]);
        assert_eq!(of(20_000), [0, 0]);
        // A cent nobody can share stays with the shop.
        let odd = SettlementSplit::by_bps(("EUR", 2), 101, "bill", &partners).unwrap();
        assert_eq!(odd.shares[0].share_minor, 15);
        assert_eq!(odd.shares[1].share_minor, 86);
    }

    #[test]
    fn only_a_share_of_somebody_else_is_paid_out() {
        let partners = [
            ("installer".to_owned(), "service".to_owned(), 1500),
            ("idle".to_owned(), "service".to_owned(), 0),
        ];
        let split = SettlementSplit::by_bps(("EUR", 2), 20_000, "bill", &partners).unwrap();
        let refused = |party: &str, connected: bool| {
            let error = split.release_payout(party, 0, connected).unwrap_err();
            (error.0.as_u16(), error.1)
        };
        for connected in [false, true] {
            for (party, whose) in [
                ("merchant", "This share stays with the shop"),
                ("idle", "The share of this partner is zero"),
            ] {
                let sentence = format!("{whose}; there is nothing to pay out");
                assert_eq!(refused(party, connected), (409, sentence));
            }
        }
        assert_eq!(refused("stranger", true).0, 400);
        assert_eq!(split.release_payout("installer", 3333, true).unwrap(), 2500);
        let paid = |party: &str| {
            split.is_paid(Course {
                refunded_minor: 0,
                released: &[party.into()],
                owed_back: &BTreeMap::new(),
            })
        };
        assert!(!paid("merchant") && paid("installer"));
    }

    #[test]
    fn a_refund_says_beforehand_what_it_takes_from_each_partner() {
        let partners = [
            ("north".to_owned(), "service".to_owned(), 5000),
            ("south".to_owned(), "service".to_owned(), 1000),
            ("north".to_owned(), "executor".to_owned(), 1000),
            ("idle".to_owned(), "service".to_owned(), 0),
        ];
        let split = SettlementSplit::by_bps(("EUR", 2), 9_999, "bill", &partners).unwrap();
        let none = BTreeMap::new();
        for refunded_minor in [0, 1, 777, 5_000, 9_998] {
            let left = split.gross_minor - refunded_minor;
            for refund in [1, 333, left / 2, left, left + 1] {
                for released in [vec![], vec!["north".to_owned()]] {
                    let course = Course {
                        refunded_minor,
                        released: &released,
                        owed_back: &none,
                    };
                    let said = split.after_refund(course, refund).unwrap();
                    let taken = split
                        .split_refund(refunded_minor, refund.min(left))
                        .unwrap();
                    let owed = split.owed_back_after(course, &taken).unwrap();
                    for party in ["north", "south", "idle", "merchant"] {
                        let own = taken.iter().filter(|(name, _)| name == party);
                        let less: i64 = own.map(|(_, part)| part).sum();
                        let one = said.iter().find(|one| one.party_id == party);
                        let expected = if party == "merchant" { 0 } else { less };
                        assert_eq!(one.map_or(0, |one| one.less_minor), expected);
                        let owes = one.map_or(0, |one| one.owes_minor);
                        assert_eq!(owes, owed.get(party).copied().unwrap_or(0));
                    }
                }
            }
        }
    }

    #[test]
    fn a_refund_after_the_payout_is_owed_back() {
        let partners = [
            ("north".to_owned(), "service".to_owned(), 5000),
            ("south".to_owned(), "service".to_owned(), 1000),
            ("north".to_owned(), "executor".to_owned(), 1000),
        ];
        let split = SettlementSplit::by_bps(("EUR", 2), 10_000, "bill", &partners).unwrap();
        let (mut refunded, mut owed) = (0, BTreeMap::new());
        let paid = ["north".to_owned()];
        let mut refund = |minor: i64, released: &[String]| {
            let course = Course {
                refunded_minor: refunded,
                released,
                owed_back: &owed,
            };
            let taken = split.split_refund(refunded, minor).unwrap();
            owed = split.owed_back_after(course, &taken).unwrap();
            refunded += minor;
            let course = Course {
                refunded_minor: refunded,
                released,
                owed_back: &owed,
            };
            let standings = split.standings(course).unwrap();
            let states: Vec<_> = standings.iter().map(|one| one.state).collect();
            let back: Vec<_> = standings.iter().map(|one| one.owed_back_minor).collect();
            (states, back)
        };
        use ShareState::{Open, Own, Refunded, Released, ToRecover};
        assert_eq!(
            refund(1000, &[]),
            (vec![Open, Open, Open, Own], vec![None; 4])
        );
        assert_eq!(
            refund(0, &paid),
            (vec![Released, Open, Released, Own], vec![None; 4])
        );
        let part = (
            vec![ToRecover, Open, ToRecover, Own],
            vec![Some(600), None, None, None],
        );
        assert_eq!(refund(1000, &paid), part);
        let rest = (
            vec![ToRecover, Refunded, ToRecover, Own],
            vec![Some(5400), None, None, None],
        );
        assert_eq!(refund(8000, &paid), rest);
        // Paid again after a void, the partner has what the payout was.
        assert_eq!(refund(-9000, &paid).0, [Released, Open, Released, Own]);
        // Where nobody wrote the amount down, a refund in full still has to come back, and no amount of it can be recorded.
        let course = Course {
            refunded_minor: 10_000,
            released: &paid,
            owed_back: &BTreeMap::new(),
        };
        let all = split.standings(course).unwrap();
        assert_eq!((all[0].state, all[0].owed_back_minor), (ToRecover, None));
        let refused = split.after_repayment("north", course, 1).unwrap_err();
        assert_eq!(
            refused.1,
            "The shop has not written down how much this partner owes back"
        );
    }

    #[test]
    fn a_partner_pays_back_no_more_than_is_owed() {
        let partners = [
            ("north".to_owned(), "service".to_owned(), 5000),
            ("south".to_owned(), "service".to_owned(), 1000),
        ];
        let split = SettlementSplit::by_bps(("EUR", 2), 10_000, "bill", &partners).unwrap();
        let paid = ["north".to_owned()];
        fn course<'a>(
            refunded_minor: i64,
            released: &'a [String],
            owed_back: &'a BTreeMap<String, i64>,
        ) -> Course<'a> {
            Course {
                refunded_minor,
                released,
                owed_back,
            }
        }
        let refund = |from: i64, minor: i64, owed: &BTreeMap<String, i64>| {
            let taken = split.split_refund(from, minor).unwrap();
            let after = split.owed_back_after(course(from, &paid, owed), &taken);
            after.unwrap()
        };
        let state = |refunded: i64, owed: &BTreeMap<String, i64>| {
            let north = &split.standings(course(refunded, &paid, owed)).unwrap()[0];
            (north.state, north.owed_back_minor, north.waits_minor)
        };
        use ShareState::{Open, Refunded, Released, ToRecover};
        let owed = refund(0, 2000, &BTreeMap::new());
        assert_eq!(state(2000, &owed), (ToRecover, Some(1000), None));
        let pay = |party: &str, minor: i64, owed: &BTreeMap<String, i64>| {
            let back = split.after_repayment(party, course(2000, &paid, owed), minor);
            back.map_err(|refused| refused.1)
        };
        for (party, minor, sentence) in [
            ("north", 0, "The amount must be more than zero"),
            ("north", 1001, "This is more than the partner still owes"),
            ("south", 1, "This partner owes nothing back"),
            (
                "merchant",
                1,
                "This share stays with the shop; nobody owes it back",
            ),
            ("nobody", 1, "Unknown beneficiary party"),
        ] {
            assert_eq!(pay(party, minor, &owed).unwrap_err(), sentence, "{party}");
        }
        let part = pay("north", 400, &owed).unwrap();
        assert_eq!(state(2000, &part), (ToRecover, Some(600), None));
        assert!(pay("north", 601, &part).is_err());
        let settled = pay("north", 600, &part).unwrap();
        assert_eq!(state(2000, &settled), (Released, None, None));
        assert!(pay("north", 1, &settled).is_err());
        // Refunds go on after it: only what they take from now on is owed, and a refund in full is over once it came back.
        let rest = refund(2000, 8000, &settled);
        assert_eq!(state(10_000, &rest), (ToRecover, Some(4000), None));
        let nothing = split
            .after_repayment("north", course(10_000, &paid, &rest), 4000)
            .unwrap();
        assert_eq!(state(10_000, &nothing), (Refunded, None, None));
        // The buyer's money comes again: the partner gets the share again, once.
        let again = refund(10_000, -10_000, &nothing);
        let known = course(0, &paid, &again);
        assert_eq!(state(0, &again), (Open, None, Some(5000)));
        assert!(!split.is_paid(known));
        assert_eq!(split.payout("north", known, true).unwrap(), 5000);
        let done = BTreeMap::from([("north".to_owned(), 0)]);
        let refused = split.payout("north", course(0, &paid, &done), true);
        assert_eq!(
            refused.unwrap_err().1,
            "Beneficiary payout already released"
        );
        // What the shop owed the partner is taken off before a refund makes the partner owe anything.
        let said = split.after_refund(known, 10_000).unwrap();
        assert_eq!((said[0].less_minor, said[0].owes_minor), (5000, 0));
    }

    #[test]
    fn a_payout_pays_what_refunds_left_of_every_share_of_its_partner() {
        let partners = [
            ("north".to_owned(), "service".to_owned(), 5000),
            ("north".to_owned(), "executor".to_owned(), 1000),
        ];
        let split = SettlementSplit::by_bps(("EUR", 2), 10_000, "bill", &partners).unwrap();
        let course = Course {
            refunded_minor: 1000,
            released: &[],
            owed_back: &BTreeMap::new(),
        };
        let waits: Vec<_> = (split.standings(course).unwrap().iter())
            .map(|one| one.waits_minor)
            .collect();
        assert_eq!(waits, [Some(5400), None, None]);
        assert_eq!(split.payout("north", course, true).unwrap(), 5400);
        let all = Course {
            refunded_minor: 10_000,
            ..course
        };
        let refused = split.payout("north", all, true).unwrap_err();
        assert_eq!(refused.1, "Refunds took back the whole amount");
    }

    #[test]
    fn decimals_follow_the_currency_scale() {
        assert_eq!(decimal(-1234, 2), "-12.34");
        assert_eq!(decimal(7123, 3), "7.123");
        assert_eq!(decimal(7123, 0), "7123");
        assert_eq!(decimal(5, 2), "0.05");
        assert_eq!(decimal(i64::MIN, 2), "-92233720368547758.08");
    }

    #[test]
    fn the_export_is_safe_for_spreadsheets_and_names_orders() {
        let p = payout();
        let mut c = charge(10000, 290);
        c.source_ref = Some("ch_1".into());
        let mut adjustment = charge(-80, 0);
        adjustment.id = "txn_2".into();
        adjustment.kind = "adjustment".into();
        adjustment.attempt_id = None;
        adjustment.fees.clear();
        let text = csv(&p, &[c.clone(), adjustment.clone()], &|id| {
            (id == "att-1").then(|| "=HYPERLINK(1)".into())
        });
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines[0], CSV_HEADER);
        assert!(lines[1].contains(",100.00,2.90,97.10,2.90,0.00,0.00,'=HYPERLINK(1),att-1,ch_1"));
        assert!(lines[2].contains(",-0.80,0.00,-0.80,"));
        let t = totals(&[c, adjustment]);
        assert_eq!(
            (t.gross_minor, t.fee_minor, t.net_minor, t.count),
            (9920, 290, 9630, 2)
        );
    }

    #[test]
    fn multi_provider_split_conserves_cents_gates_unverified_payouts_and_splits_refunds() {
        let split = SettlementSplit {
            currency: "EUR".into(),
            currency_scale: 2,
            gross_minor: 10000,
            shares: vec![
                BeneficiaryShare {
                    party_id: "seller-a".into(),
                    role: "executor".into(),
                    obligation_id: "ob-1".into(),
                    share_minor: 7500,
                    provider_verified: true,
                },
                BeneficiaryShare {
                    party_id: "platform".into(),
                    role: "commission".into(),
                    obligation_id: "ob-fee".into(),
                    share_minor: 1500,
                    provider_verified: true,
                },
                BeneficiaryShare {
                    party_id: "installer-b".into(),
                    role: "service".into(),
                    obligation_id: "ob-2".into(),
                    share_minor: 1000,
                    provider_verified: false,
                },
            ],
        };
        // Only what the server found decides: the stored flags of the shares say the opposite here.
        assert_eq!(split.release_payout("installer-b", 0, true).unwrap(), 1000);
        assert!(split.release_payout("seller-a", 0, false).is_err());
        assert!(split.release_payout("nobody", 0, true).is_err());
        let refund = split.split_refund(0, 3333).unwrap();
        let sum: i64 = refund.iter().map(|(_, a)| *a).sum();
        assert_eq!(sum, 3333);
    }

    fn split(shares: &[(&str, i64)]) -> SettlementSplit {
        SettlementSplit {
            currency: "EUR".into(),
            currency_scale: 2,
            gross_minor: shares.iter().map(|(_, minor)| minor).sum(),
            shares: shares
                .iter()
                .map(|(party, minor)| BeneficiaryShare {
                    party_id: (*party).into(),
                    role: "executor".into(),
                    obligation_id: format!("{party}-{minor}"),
                    share_minor: *minor,
                    provider_verified: false,
                })
                .collect(),
        }
    }

    #[test]
    fn refunds_take_from_every_share_exactly_and_never_more_than_it_has() {
        for shares in [
            vec![("a", 1), ("b", 1), ("c", 1)],
            vec![("a", 7), ("b", 2), ("c", 1), ("d", 0)],
            vec![("a", 1), ("b", 97), ("c", 2), ("d", 33)],
        ] {
            let split = split(&shares);
            let mut before = vec![0; shares.len()];
            for refunded in 0..=split.gross_minor {
                let parts = split.refunded_parts(refunded).unwrap();
                assert_eq!(parts.iter().sum::<i64>(), refunded);
                for (at, part) in parts.iter().enumerate() {
                    assert!((before[at]..=shares[at].1).contains(part), "{parts:?}");
                }
                before = parts;
            }
        }
        let split = split(&[("a", i64::MAX - 2), ("b", 2)]);
        assert_eq!(
            split.refunded_parts(i64::MAX).unwrap(),
            [i64::MAX - 2, 2],
            "the largest amounts stay exact"
        );
        assert!(split.refunded_parts(-1).is_err());
    }

    #[test]
    fn a_payout_is_what_refunds_left_of_every_share_of_the_party() {
        let split = split(&[("anna", 6000), ("platform", 3000), ("anna", 1000)]);
        assert_eq!(split.release_payout("anna", 0, true).unwrap(), 7000);
        assert_eq!(split.release_payout("anna", 5000, true).unwrap(), 3500);
        assert_eq!(split.release_payout("anna", 10_000, true).unwrap(), 0);
        let parts = split.split_refund(5000, 5000).unwrap();
        assert_eq!(parts.iter().map(|(_, part)| part).sum::<i64>(), 5000);
    }
}
