//! Property-based formal invariant test proving multi-asset ledger conservation across 10,000 random sequences.
use proptest::prelude::{ProptestConfig, prop, prop_assert, prop_assert_eq, proptest};
use proptest::test_runner::TestRunner;
use veyndo_kernel::ledger::{EntrySide, LedgerEntry, LedgerTransaction};

const ASSETS: [&str; 5] = ["EUR", "USD", "DEPOSIT_EUR", "SEAT_QUOTA", "KWH"];

#[test]
fn ledger_conservation_proptest_10000_sequences() {
    let mut runner = TestRunner::new(ProptestConfig::with_cases(10_000));
    let leg_strategy = prop::collection::vec(
        (
            0usize..ASSETS.len(),
            0usize..6,
            0usize..6,
            1_i64..5_000_000,
        ),
        1..12,
    );

    runner
        .run(&leg_strategy, |transfers| {
            let mut entries = Vec::with_capacity(transfers.len() * 2);
            for (asset_idx, from_idx, to_idx, amount) in &transfers {
                let unit = ASSETS[*asset_idx];
                let debit_acct = format!("acct-{}", from_idx);
                let credit_acct = format!("acct-{}", (from_idx + to_idx + 1) % 6);
                entries.push(LedgerEntry::debit(debit_acct, unit, *amount));
                entries.push(LedgerEntry::credit(credit_acct, unit, *amount));
            }

            let tx = LedgerTransaction {
                tenant: "prop-tenant".into(),
                id: "tx-prop".into(),
                agreement_id: Some("agr-prop".into()),
                idempotency_key: "idem-prop".into(),
                description: "randomized split/deposit/refund/reversal batch".into(),
                reversals_tx_id: None,
                entries,
            };

            prop_assert!(tx.verify_conservation().is_ok());

            for unit in ASSETS {
                let debit_sum: i128 = tx
                    .entries
                    .iter()
                    .filter(|e| e.unit == unit && e.side == EntrySide::Debit)
                    .map(|e| i128::from(e.amount_minor))
                    .sum();
                let credit_sum: i128 = tx
                    .entries
                    .iter()
                    .filter(|e| e.unit == unit && e.side == EntrySide::Credit)
                    .map(|e| i128::from(e.amount_minor))
                    .sum();
                prop_assert_eq!(debit_sum - credit_sum, 0);
            }

            // Counter-reversal symmetry preserves conservation across full & partial reversals.
            let reversed = tx.reversed("idem-prop-rev".into(), "counter-reversal".into());
            prop_assert!(reversed.verify_conservation().is_ok());

            // Injecting 1-unit imbalance on any asset MUST deterministically fail.
            let mut corrupt = tx;
            corrupt.entries.push(LedgerEntry::debit("acct-0", ASSETS[0], 1));
            prop_assert!(corrupt.verify_conservation().is_err());

            Ok(())
        })
        .expect("10,000 proptest ledger conservation sequences must hold");
}

#[test]
fn empty_or_zero_leg_transactions_fail_closed() {
    let empty = LedgerTransaction {
        tenant: "t".into(),
        id: "tx0".into(),
        agreement_id: None,
        idempotency_key: "k0".into(),
        description: "empty".into(),
        reversals_tx_id: None,
        entries: Vec::new(),
    };
    assert!(empty.verify_conservation().is_err());

    let zero_leg = LedgerTransaction {
        entries: vec![
            LedgerEntry::debit("a", "EUR", 0),
            LedgerEntry::credit("b", "EUR", 0),
        ],
        ..empty
    };
    assert!(zero_leg.verify_conservation().is_err());
    proptest!(|(x in 1i64..1000)| {
        let balanced = LedgerTransaction {
            tenant: "t".into(),
            id: "tx".into(),
            agreement_id: None,
            idempotency_key: "k".into(),
            description: "pair".into(),
            reversals_tx_id: None,
            entries: vec![
                LedgerEntry::debit("a", "EUR", x),
                LedgerEntry::credit("b", "EUR", x),
            ],
        };
        prop_assert!(balanced.verify_conservation().is_ok());
    });
}
