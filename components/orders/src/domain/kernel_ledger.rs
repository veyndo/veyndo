//! What a money event of an order posts in the kernel ledger: balanced entries between the order's own accounts.
use veyndo_core::{Result, bad};
use veyndo_kernel::ledger::EntrySide;

/// A money event of one order. Amounts are positive minor units of the currency the event happened in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderLedgerEvent<'a> {
    /// The buyer owes the price of the order. Opening the agreement posts this.
    Placed { amount_minor: i64 },
    /// The price of an order that was settled before the shop kept these books. Opening the agreement posts this.
    BroughtForward { amount_minor: i64 },
    /// Money arrived: cash up, open receivable down.
    Captured { amount_minor: i64 },
    /// A recorded capture did not happen after all: the receivable is open again.
    Voided { amount_minor: i64 },
    /// Money went back. It first uses up what the buyer paid beyond the receivable, then reduces the proceeds.
    Refunded { amount_minor: i64 },
    /// The provider withdrew a disputed amount.
    DisputeOpened { amount_minor: i64 },
    /// The disputed amount came back.
    DisputeWon { amount_minor: i64 },
    /// The disputed amount is lost.
    DisputeLost { amount_minor: i64 },
    /// A lost dispute paid the buyer what a withdrawal owed anyway: a refund and no loss.
    LossRefunded { amount_minor: i64 },
    /// A withdrawal waives a part of the price the buyer had not paid yet.
    Credited { amount_minor: i64 },
    /// The order ended: the part of the receivable that is still open is reversed against the revenue.
    Cancelled,
    /// A security deposit in its own unit, apart from the price of the order.
    DepositHeld { rental: &'a str, amount_minor: i64 },
    /// A part of the deposit covers damage.
    DepositClaimed { rental: &'a str, amount_minor: i64 },
    /// The rest of the deposit goes back.
    DepositReleased { rental: &'a str, amount_minor: i64 },
}

/// One leg of a posting with the account it opens when that is missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderLeg {
    pub account: String,
    pub kind: &'static str,
    pub unit: String,
    pub side: EntrySide,
    pub amount_minor: i64,
}

/// The account that holds what the buyer still owes for an order.
pub fn receivable_account(order: &str, currency: &str) -> String {
    format!("acct:receivable:{order}:{currency}")
}

/// The account that holds the money of an order.
pub fn cash_account(order: &str, currency: &str) -> String {
    format!("acct:cash:{order}:{currency}")
}

/// The account that holds money of an order while a dispute about it is open.
pub fn disputed_account(order: &str, currency: &str) -> String {
    format!("acct:disputed:{order}:{currency}")
}

/// What was really paid for an order: its money, with what an open dispute holds, without what the buyer paid too much.
pub fn paid_minor(cash_minor: i64, disputed_minor: i64, open_minor: i64) -> i64 {
    cash_minor + disputed_minor - open_minor.min(0).saturating_neg()
}

/// The account that holds the proceeds of an order.
pub fn revenue_account(order: &str, currency: &str) -> String {
    format!("acct:revenue:{order}:{currency}")
}

impl OrderLedgerEvent<'_> {
    /// Stable name of the event in transaction ids and keys.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Placed { .. } => "checkout",
            Self::BroughtForward { .. } => "opening",
            Self::Captured { .. } => "capture",
            Self::Voided { .. } => "void",
            Self::Refunded { .. } => "refund",
            Self::DisputeOpened { .. } => "dispute_opened",
            Self::DisputeWon { .. } => "dispute_won",
            Self::DisputeLost { .. } => "dispute_lost",
            Self::LossRefunded { .. } => "dispute_refund",
            Self::Credited { .. } => "credit",
            Self::Cancelled => "cancel",
            Self::DepositHeld { .. } => "deposit_held",
            Self::DepositClaimed { .. } => "deposit_claimed",
            Self::DepositReleased { .. } => "deposit_released",
        }
    }

    /// The amount the event names; a cancellation takes whatever is still open.
    pub fn amount_minor(&self) -> Option<i64> {
        match *self {
            Self::Placed { amount_minor }
            | Self::BroughtForward { amount_minor }
            | Self::Captured { amount_minor }
            | Self::Voided { amount_minor }
            | Self::Refunded { amount_minor }
            | Self::DisputeOpened { amount_minor }
            | Self::DisputeWon { amount_minor }
            | Self::DisputeLost { amount_minor }
            | Self::LossRefunded { amount_minor }
            | Self::Credited { amount_minor }
            | Self::DepositHeld { amount_minor, .. }
            | Self::DepositClaimed { amount_minor, .. }
            | Self::DepositReleased { amount_minor, .. } => Some(amount_minor),
            Self::Cancelled => None,
        }
    }

    /// The unit the event is posted in. Deposits have their own, so that they never offset money.
    pub fn unit(&self, currency: &str) -> String {
        match self {
            Self::DepositHeld { .. }
            | Self::DepositClaimed { .. }
            | Self::DepositReleased { .. } => {
                format!("DEPOSIT_{currency}")
            }
            _ => currency.to_string(),
        }
    }

    /// The balanced legs of this event for an order whose buyer still owes `open_minor` (negative: paid too much).
    /// Empty when the event moves nothing.
    pub fn legs(&self, order: &str, currency: &str, open_minor: i64) -> Result<Vec<OrderLeg>> {
        if self.amount_minor().is_some_and(|amount| amount < 0) {
            return Err(bad("Ledger event amount must not be negative"));
        }
        let receivable = (receivable_account(order, currency), "receivable");
        let revenue = (revenue_account(order, currency), "revenue");
        let own = |name: &str| format!("acct:{name}:{order}:{currency}");
        let cash = (cash_account(order, currency), "cash");
        let refunds = (own("refunds"), "refunds");
        let disputed = (disputed_account(order, currency), "disputed");
        let losses = (own("dispute_losses"), "dispute_losses");
        let deposit = |name: &str, rental: &str| format!("acct:deposit_{name}:{order}:{rental}");
        let unit = self.unit(currency);
        // `(debit, credit, amount)` moves.
        let moves = match *self {
            Self::Placed { amount_minor } => vec![(receivable, revenue, amount_minor)],
            Self::BroughtForward { amount_minor } => {
                vec![((own("opening"), "opening"), revenue, amount_minor)]
            }
            Self::Captured { amount_minor } => vec![(cash, receivable, amount_minor)],
            Self::Voided { amount_minor } => vec![(receivable, cash, amount_minor)],
            Self::Refunded { amount_minor } => {
                let credit = open_minor.min(0).saturating_neg().min(amount_minor);
                vec![
                    (receivable, cash.clone(), credit),
                    (refunds, cash, amount_minor - credit),
                ]
            }
            Self::DisputeOpened { amount_minor } => vec![(disputed, cash, amount_minor)],
            Self::DisputeWon { amount_minor } => vec![(cash, disputed, amount_minor)],
            Self::DisputeLost { amount_minor } => vec![(losses, disputed, amount_minor)],
            Self::LossRefunded { amount_minor } => vec![(refunds, losses, amount_minor)],
            Self::Credited { amount_minor } => vec![(revenue, receivable, amount_minor)],
            Self::Cancelled => vec![(revenue, receivable, open_minor.max(0))],
            Self::DepositHeld {
                rental,
                amount_minor,
            }
            | Self::DepositClaimed {
                rental,
                amount_minor,
            }
            | Self::DepositReleased {
                rental,
                amount_minor,
            } => {
                let held = (deposit("held", rental), "deposit_held");
                let owed = (deposit("owed", rental), "deposit_owed");
                let claimed = (deposit("claimed", rental), "deposit_claimed");
                match self {
                    Self::DepositHeld { .. } => vec![(held, owed, amount_minor)],
                    Self::DepositClaimed { .. } => vec![(owed, claimed, amount_minor)],
                    _ => vec![(owed, held, amount_minor)],
                }
            }
        };
        Ok(moves
            .into_iter()
            .filter(|(_, _, amount)| *amount > 0)
            .flat_map(|(debit, credit, amount_minor)| {
                [(debit, EntrySide::Debit), (credit, EntrySide::Credit)].map(
                    |((account, kind), side)| OrderLeg {
                        account,
                        kind,
                        unit: unit.clone(),
                        side,
                        amount_minor,
                    },
                )
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// Book events one after the other and return the balance of every account by its short name.
    fn book(total: i64, events: &[OrderLedgerEvent<'_>]) -> BTreeMap<String, i64> {
        let mut balances = BTreeMap::from([
            (receivable_account("o", "EUR"), total),
            (revenue_account("o", "EUR"), -total),
        ]);
        for event in events {
            let open = balances[&receivable_account("o", "EUR")];
            for leg in event.legs("o", "EUR", open).unwrap() {
                let signed = match leg.side {
                    EntrySide::Debit => leg.amount_minor,
                    EntrySide::Credit => -leg.amount_minor,
                };
                *balances.entry(leg.account).or_default() += signed;
            }
            assert_eq!(balances.values().sum::<i64>(), 0, "{event:?} is unbalanced");
        }
        balances
            .into_iter()
            .filter(|(_, balance)| *balance != 0)
            .map(|(account, balance)| (account.split(':').nth(1).unwrap().to_string(), balance))
            .collect()
    }

    fn expect<const N: usize>(rows: [(&str, i64); N]) -> BTreeMap<String, i64> {
        rows.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
    }

    #[test]
    fn payment_events_move_exactly_their_accounts() {
        use OrderLedgerEvent::{
            Cancelled, Captured, DisputeLost, DisputeOpened, DisputeWon, Refunded, Voided,
        };
        let paid = Captured { amount_minor: 1000 };
        assert_eq!(
            book(1000, &[paid]),
            expect([("cash", 1000), ("revenue", -1000)])
        );
        assert_eq!(
            book(1000, &[paid, Voided { amount_minor: 1000 }]),
            expect([("receivable", 1000), ("revenue", -1000)])
        );
        assert_eq!(
            book(1000, &[paid, Refunded { amount_minor: 300 }]),
            expect([("cash", 700), ("refunds", 300), ("revenue", -1000)])
        );
        let opened = DisputeOpened { amount_minor: 400 };
        assert_eq!(
            book(1000, &[paid, opened, DisputeWon { amount_minor: 400 }]),
            expect([("cash", 1000), ("revenue", -1000)])
        );
        assert_eq!(
            book(1000, &[paid, opened, DisputeLost { amount_minor: 400 }]),
            expect([("cash", 600), ("dispute_losses", 400), ("revenue", -1000)])
        );
        // A cancelled order owes nothing, however often the event arrives.
        assert_eq!(book(1000, &[Cancelled, Cancelled]), expect([]));
        // The payment of a cancelled order is the buyer's money; its refund leaves nothing behind.
        assert_eq!(
            book(1000, &[Cancelled, paid, Refunded { amount_minor: 1000 }]),
            expect([])
        );
        // Cancelling after a part payment keeps the paid part until it is refunded.
        assert_eq!(
            book(1000, &[Captured { amount_minor: 250 }, Cancelled]),
            expect([("cash", 250), ("revenue", -250)])
        );
    }

    #[test]
    fn what_was_paid_follows_every_kind_of_money_event() {
        use OrderLedgerEvent::{
            Cancelled, Captured, DisputeLost, DisputeOpened, DisputeWon, LossRefunded, Refunded,
            Voided,
        };
        let paid = |events: &[OrderLedgerEvent<'_>]| {
            let books = book(1000, events);
            let of = |name: &str| books.get(name).copied().unwrap_or_default();
            paid_minor(of("cash"), of("disputed"), of("receivable"))
        };
        let captured = |amount_minor| Captured { amount_minor };
        let opened = DisputeOpened { amount_minor: 400 };
        let lost = DisputeLost { amount_minor: 400 };
        assert_eq!(paid(&[captured(1000)]), 1000);
        assert_eq!(paid(&[captured(250)]), 250);
        assert_eq!(paid(&[captured(1200)]), 1000);
        let refund = |amount_minor| Refunded { amount_minor };
        assert_eq!(paid(&[captured(1200), refund(300)]), 900);
        assert_eq!(paid(&[captured(1000), refund(300)]), 700);
        let void = Voided { amount_minor: 1000 };
        assert_eq!(paid(&[captured(1000), void]), 0);
        assert_eq!(paid(&[captured(1000), void, captured(1000)]), 1000);
        assert_eq!(paid(&[captured(1000), opened]), 1000);
        let won = DisputeWon { amount_minor: 400 };
        assert_eq!(paid(&[captured(1000), opened, won]), 1000);
        assert_eq!(paid(&[captured(1000), opened, lost]), 600);
        let covered = LossRefunded { amount_minor: 400 };
        assert_eq!(paid(&[captured(1000), opened, lost, covered]), 600);
        assert_eq!(paid(&[Cancelled, captured(1000)]), 0);
    }

    #[test]
    fn a_withdrawal_leaves_the_same_books_however_the_buyer_gets_the_money() {
        use OrderLedgerEvent::{
            Cancelled, Captured, Credited, DisputeLost, DisputeOpened, LossRefunded, Refunded,
        };
        let paid = Captured { amount_minor: 1000 };
        let refund = |amount_minor| Refunded { amount_minor };
        let wanted = expect([("refunds", 1000), ("revenue", -1000)]);
        assert_eq!(book(1000, &[paid, refund(1000)]), wanted);
        assert_eq!(book(1000, &[paid, refund(300), refund(700)]), wanted);
        let lost = [
            paid,
            DisputeOpened { amount_minor: 1000 },
            DisputeLost { amount_minor: 1000 },
            LossRefunded { amount_minor: 1000 },
        ];
        assert_eq!(book(1000, &lost), wanted);

        // The unpaid part of withdrawn goods is waived, and the rest is paid as usual.
        let waived = Credited { amount_minor: 400 };
        assert_eq!(
            book(1000, &[waived, Captured { amount_minor: 600 }]),
            expect([("cash", 600), ("revenue", -600)])
        );
        assert_eq!(book(1000, &[waived, Cancelled]), expect([]));
    }

    #[test]
    fn a_deposit_has_its_own_unit_and_ends_empty_or_claimed() {
        use OrderLedgerEvent::{DepositClaimed, DepositHeld, DepositReleased};
        let deposit = |amount_minor| DepositHeld {
            rental: "r",
            amount_minor,
        };
        let claim = DepositClaimed {
            rental: "r",
            amount_minor: 1200,
        };
        let release = |amount_minor| DepositReleased {
            rental: "r",
            amount_minor,
        };
        let units: Vec<String> = deposit(5000)
            .legs("o", "EUR", 0)
            .unwrap()
            .into_iter()
            .map(|leg| leg.unit)
            .collect();
        assert_eq!(units, ["DEPOSIT_EUR", "DEPOSIT_EUR"]);
        assert_eq!(book(0, &[deposit(5000), release(5000)]), expect([]));
        assert_eq!(
            book(0, &[deposit(5000), claim, release(3800)]),
            expect([("deposit_held", 1200), ("deposit_claimed", -1200)])
        );
        assert!(deposit(0).legs("o", "EUR", 0).unwrap().is_empty());
        assert!(deposit(-1).legs("o", "EUR", 0).is_err());
    }
}
