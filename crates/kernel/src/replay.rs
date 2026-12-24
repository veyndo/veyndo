//! Comparing the kernel state with its history: which rows exist, what the events and the evidence make of them, and where both differ.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// A kernel table with mutable rows, whose state replay rebuilds from `kernel_state_events`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityKind {
    Principal,
    Mandate,
    MandateSpend,
    MandateApproval,
    ResourcePool,
    Allocation,
    Evaluator,
    ModelLock,
    Offer,
    Quote,
    Agreement,
    Amendment,
    AgreementTerms,
    Obligation,
    LedgerAccount,
    Effect,
    MeterPeriod,
}

impl EntityKind {
    /// Every recorded kind, in the order replay reports them.
    pub const ALL: [Self; 17] = [
        Self::Principal,
        Self::Mandate,
        Self::MandateSpend,
        Self::MandateApproval,
        Self::ResourcePool,
        Self::Allocation,
        Self::Evaluator,
        Self::ModelLock,
        Self::Offer,
        Self::Quote,
        Self::Agreement,
        Self::Amendment,
        Self::AgreementTerms,
        Self::Obligation,
        Self::LedgerAccount,
        Self::Effect,
        Self::MeterPeriod,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Principal => "principal",
            Self::Mandate => "mandate",
            Self::MandateSpend => "mandate_spend",
            Self::MandateApproval => "mandate_approval",
            Self::ResourcePool => "resource_pool",
            Self::Allocation => "allocation",
            Self::Evaluator => "evaluator",
            Self::ModelLock => "model_lock",
            Self::Offer => "offer",
            Self::Quote => "quote",
            Self::Agreement => "agreement",
            Self::Amendment => "amendment",
            Self::AgreementTerms => "agreement_terms",
            Self::Obligation => "obligation",
            Self::LedgerAccount => "ledger_account",
            Self::Effect => "effect",
            Self::MeterPeriod => "meter_period",
        }
    }
}

/// How many rows of one table exist, how many the history rebuilds, and how many are equal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayTable {
    pub stored: u64,
    pub rebuilt: u64,
    pub equal: u64,
}

/// One stored row, or one of its fields, that the history does not explain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayDifference {
    pub entity_kind: EntityKind,
    pub entity_id: String,
    /// `changed`, `missing_row` (the history has a row the table lacks) or `missing_history`.
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    pub replayed: Value,
    pub stored: Value,
}

/// The result of a replay over a tenant or over everything one agreement rests on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayReport {
    pub matches: bool,
    pub events: i64,
    pub tables: BTreeMap<EntityKind, ReplayTable>,
    pub differences: Vec<ReplayDifference>,
    pub difference_count: u64,
}

#[cfg(any(test, feature = "postgres"))]
mod compare {
    //! The comparison itself; only a store that can read both sides needs it.
    use super::{EntityKind, ReplayDifference, ReplayReport};
    use serde_json::{Map, Value};
    use std::collections::BTreeSet;

    /// Differences listed in a report. The counts always cover every row.
    const LISTED: usize = 100;

    /// A row as stored and as the history rebuilds it.
    pub(crate) struct Pair {
        pub id: String,
        pub stored: Option<Value>,
        pub replayed: Option<Value>,
        /// Whether an attestation settles the row, for obligations.
        pub settled: bool,
        pub events: i64,
    }

    /// The obligation state that follows from the evidence: only a settling attestation satisfies an open obligation,
    /// and a satisfied one without such an attestation is not satisfied.
    pub(super) fn obligation_state(recorded: &str, settled: bool) -> &str {
        match (recorded, settled) {
            ("ready" | "satisfied", true) => "satisfied",
            ("satisfied", false) => "ready",
            (other, _) => other,
        }
    }

    impl ReplayReport {
        fn list(
            &mut self,
            kind: EntityKind,
            id: &str,
            reason: &str,
            field: Option<String>,
            values: (Value, Value),
        ) {
            self.difference_count += 1;
            if self.differences.len() < LISTED {
                self.differences.push(ReplayDifference {
                    entity_kind: kind,
                    entity_id: id.to_string(),
                    reason: reason.into(),
                    field,
                    replayed: values.0,
                    stored: values.1,
                });
            }
        }

        pub(crate) fn compare(&mut self, kind: EntityKind, pair: Pair) {
            self.events += pair.events;
            let table = self.tables.entry(kind).or_default();
            table.stored += u64::from(pair.stored.is_some());
            table.rebuilt += u64::from(pair.replayed.is_some());
            match (pair.stored, pair.replayed) {
                (Some(stored), Some(mut replayed)) => {
                    if kind == EntityKind::Obligation
                        && let Some(state) = replayed.get_mut("state")
                    {
                        *state = obligation_state(state.as_str().unwrap_or_default(), pair.settled)
                            .to_string()
                            .into();
                    }
                    if stored == replayed {
                        table.equal += 1;
                        return;
                    }
                    let empty = Map::new();
                    let (was, is) = (
                        replayed.as_object().unwrap_or(&empty),
                        stored.as_object().unwrap_or(&empty),
                    );
                    let fields: BTreeSet<&String> = was.keys().chain(is.keys()).collect();
                    for field in fields {
                        let (a, b) = (was.get(field), is.get(field));
                        if a != b {
                            self.list(
                                kind,
                                &pair.id,
                                "changed",
                                Some(field.clone()),
                                (
                                    a.cloned().unwrap_or_default(),
                                    b.cloned().unwrap_or_default(),
                                ),
                            );
                        }
                    }
                }
                (None, Some(replayed)) => {
                    self.list(kind, &pair.id, "missing_row", None, (replayed, Value::Null));
                }
                (Some(stored), None) => {
                    self.list(
                        kind,
                        &pair.id,
                        "missing_history",
                        None,
                        (Value::Null, stored),
                    );
                }
                (None, None) => {}
            }
        }
    }
}
#[cfg(any(test, feature = "postgres"))]
pub(crate) use compare::Pair;

#[cfg(test)]
mod tests {
    use super::compare::obligation_state;
    use super::*;
    use serde_json::json;

    fn pair(stored: Value, replayed: Value, settled: bool) -> Pair {
        let row = |v: Value| if v.is_null() { None } else { Some(v) };
        Pair {
            id: "row".into(),
            stored: row(stored),
            replayed: row(replayed),
            settled,
            events: 1,
        }
    }

    #[test]
    fn obligation_state_needs_a_settling_attestation() {
        assert_eq!(obligation_state("satisfied", false), "ready");
        assert_eq!(obligation_state("ready", true), "satisfied");
        // Evidence that arrived early settles nothing while a precondition is open.
        assert_eq!(obligation_state("pending", true), "pending");
        assert_eq!(obligation_state("cancelled", true), "cancelled");
        let mut report = ReplayReport::default();
        let row = json!({"id": "row", "state": "satisfied"});
        report.compare(EntityKind::Obligation, pair(row.clone(), row.clone(), true));
        assert_eq!(report.difference_count, 0);
        report.compare(EntityKind::Obligation, pair(row.clone(), row, false));
        assert_eq!(report.differences[0].field.as_deref(), Some("state"));
    }

    #[test]
    fn every_unexplained_row_is_a_difference() {
        let mut report = ReplayReport::default();
        report.compare(
            EntityKind::Agreement,
            pair(
                json!({"id": "row", "revision": 2}),
                json!({"id": "row", "revision": 1}),
                false,
            ),
        );
        report.compare(
            EntityKind::Agreement,
            pair(json!({"id": "row"}), Value::Null, false),
        );
        report.compare(
            EntityKind::Agreement,
            pair(Value::Null, json!({"id": "row"}), false),
        );
        let reasons: Vec<&str> = report
            .differences
            .iter()
            .map(|d| d.reason.as_str())
            .collect();
        assert_eq!(reasons, ["changed", "missing_history", "missing_row"]);
        assert_eq!(report.tables[&EntityKind::Agreement].equal, 0);
    }
}
