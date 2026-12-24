//! What the record of a move says about it, and how the owner and the operator see it.
use super::leave;
use crate::store::move_rows::{Access, Owed};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use veyndo_core::document::view;
use veyndo_core::store::shop_moves::Move;
use veyndo_core::{Result, bad};

/// Rows of one table and the digest over them.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Kept {
    pub rows: u64,
    pub digest: String,
}

/// The proof that the last copy is gone.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Deletion {
    /// The shop and its test environments.
    pub shops: Vec<String>,
    /// How many rows each table held.
    pub tables: BTreeMap<String, i64>,
    /// Rows found afterwards in all of these tables.
    pub rows_left: i64,
    /// Files removed from the object store.
    pub object_copies: usize,
}

/// The report in the record of a move. Each step adds its part.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Report {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Accounts, secrets, keys and people that stay behind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access: Option<Vec<Access>>,
    /// How many items each part of the statement has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owed: Option<BTreeMap<String, usize>>,
    /// What the history of the kernel rebuilds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replay: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tables: Option<BTreeMap<String, Kept>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deletion: Option<Deletion>,
    /// At the target: what it answers the source with, and the hash of what the source then opens it with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arrival_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_digest: Option<String>,
}

impl Report {
    pub(super) fn of(m: &Move) -> Self {
        view(&m.report)
    }
    pub(super) fn value(&self) -> Result<Value> {
        serde_json::to_value(self).map_err(|e| bad(e.to_string()))
    }
    /// The test environments of the shop. They stay, and close and go with it.
    pub(super) fn sandboxes(&self) -> Vec<String> {
        self.access
            .iter()
            .flatten()
            .filter(|a| a.kind == "sandbox")
            .map(|a| a.reference.clone())
            .collect()
    }
}

/// How many items each part of a statement has.
pub(super) fn counted(statement: &[Owed]) -> BTreeMap<String, usize> {
    let mut sections = BTreeMap::new();
    for owed in statement {
        *sections.entry(owed.section.clone()).or_default() += 1;
    }
    sections
}

/// A move as a person sees it. The owner alone sees the code that opens the shop at the target, the operator of the target alone the one that answers the source.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Shown {
    pub shop: String,
    pub id: String,
    pub direction: String,
    pub state: String,
    pub target_key: String,
    /// The fingerprint of the whole archive.
    pub digest: Option<String>,
    pub size: i64,
    pub piece_size: usize,
    /// Pieces that are here, while an archive is received.
    pub pieces: Option<i64>,
    pub retention_days: i32,
    pub error: Option<String>,
    pub created_at: String,
    pub confirmed_at: Option<String>,
    pub opened_at: Option<String>,
    pub delete_after: Option<String>,
    pub deleted_at: Option<String>,
    pub opening_code: Option<String>,
    pub name: Option<String>,
    pub access: Option<Vec<Access>>,
    pub owed: Option<BTreeMap<String, usize>>,
    pub tables: Option<BTreeMap<String, Kept>>,
    pub deletion: Option<Deletion>,
    pub arrival_code: Option<String>,
}

pub(super) fn shown(m: &Move) -> Shown {
    let report = Report::of(m);
    Shown {
        shop: m.tenant.clone(),
        id: m.id.clone(),
        direction: m.direction.clone(),
        state: m.state.clone(),
        target_key: m.target_key.clone(),
        digest: m.digest.clone(),
        size: m.size,
        piece_size: leave::PART,
        pieces: None,
        retention_days: m.retention_days,
        error: m.error.clone(),
        created_at: m.created_at.clone(),
        confirmed_at: m.confirmed_at.clone(),
        opened_at: m.opened_at.clone(),
        delete_after: m.delete_after.clone(),
        deleted_at: m.deleted_at.clone(),
        opening_code: None,
        name: report.name,
        access: report.access,
        owed: report.owed,
        tables: report.tables,
        deletion: report.deletion,
        arrival_code: report.arrival_code,
    }
}
