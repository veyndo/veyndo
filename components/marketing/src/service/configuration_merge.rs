//! A proposed rule, flow, promotion or channel meets the definition as it is now: what a person changed since is
//! merged by the shared document merge, a place both sides changed waits for a person, and a changed definition
//! whose starting version is unknown is refused.
use crate::domain::configuration_kinds::document;
use crate::domain::inputs::{self, Inputs};
use crate::domain::rules::Condition;
use crate::store::configuration_writes::definition;
use crate::types::flow::Flow;
use crate::types::promotion::{Promotion, validate_promotion};
use chrono::DateTime;
use serde::Deserialize;
use serde_json::Value;
use veyndo_core::document_merge::{Decided, DocumentKind, Met, Started, meet};
use veyndo_core::{Error, Result, State};

/// A proposed save of one definition and the version it started from.
pub struct Proposed<'a> {
    pub kind: &'a str,
    pub id: &'a str,
    pub revision: i64,
    pub data: &'a Value,
    pub base: Option<&'a Value>,
}

/// The current version of a definition: its revision, 0 without one, and its document.
pub async fn current(a: &State, t: &str, kind: &str, id: &str) -> Result<(i64, Value)> {
    let mut tx = a.db.begin().await?;
    let row = definition(&mut tx, t, kind, id).await?;
    tx.commit().await?;
    Ok(row.map_or((0, Value::Null), |row| (row.revision, row.data)))
}

/// Merges a proposal into the definition as it is now, together with its current document. A definition nobody
/// changed since takes the proposal as it was reviewed.
pub async fn merge(
    a: &State,
    t: &str,
    key: &str,
    proposed: &Proposed<'_>,
    decided: Option<&Decided>,
) -> Result<(Met, Value)> {
    let (revision, now) = current(a, t, proposed.kind, proposed.id).await?;
    let kind = document(proposed.kind)?;
    let mut met = Met {
        key: key.into(),
        kind: kind.name(),
        id: proposed.id.into(),
        revision,
        started: proposed.revision,
        document: proposed.data.clone(),
        conflicts: vec![],
        protected: vec![],
        open: false,
    };
    if revision == proposed.revision {
        return Ok((met, now));
    }
    let Some(base) = proposed.base.filter(|_| revision > 0) else {
        return Err(Error::revision(
            revision,
            "Configuration changed since the proposal, and the version it started from is unknown; prepare it again",
        ));
    };
    let started = Started {
        base: &content(base),
        proposed: &content(proposed.data),
    };
    (met.document, met.conflicts, met.open) = meet(
        kind.shape(),
        started,
        &content(&now),
        revision,
        decided,
        |data| valid(kind, data),
    );
    if let (Some(merged), Some(saved)) = (met.document.as_object_mut(), now.as_object()) {
        // A member the definition carries empty stays empty instead of disappearing.
        for (name, _) in saved.iter().filter(|(_, value)| value.is_null()) {
            merged.entry(name).or_insert(Value::Null);
        }
    }
    Ok((met, now))
}

/// The document people and proposals edit. Who published a flow is set by every save and is no edit; an empty
/// optional member is an absent one.
fn content(data: &Value) -> Value {
    let mut data = data.clone();
    if let Some(members) = data.as_object_mut() {
        members.remove("actor");
        members.retain(|_, value| !value.is_null());
    }
    data
}

/// A saved rule as far as its parts have to fit together.
#[derive(Deserialize)]
struct Rule {
    condition: Condition,
}

/// Whether merged parts still form one working definition; everything else is checked by the save.
pub fn valid(kind: DocumentKind, data: &Value) -> bool {
    // A stored definition names the values of its shop; a stand-in takes their place for the check.
    let of = |data: &Value| inputs::filled(data, &Inputs::new());
    match kind {
        DocumentKind::Flow => {
            serde_json::from_value::<Flow>(of(data)).is_ok_and(|f| f.validate().is_ok())
        }
        DocumentKind::Rule => {
            serde_json::from_value::<Rule>(of(data)).is_ok_and(|r| r.condition.validate(0).is_ok())
        }
        DocumentKind::Promotion => serde_json::from_value::<Promotion>(of(data))
            .is_ok_and(|p| validate_promotion(&p).is_ok() && takes_place(&p)),
        _ => true,
    }
}

/// Whether a campaign ends after it starts. Times in another notation are left to the save, which reads them all.
fn takes_place(p: &Promotion) -> bool {
    let time = |at: &Option<String>| DateTime::parse_from_rfc3339(at.as_deref()?).ok();
    time(&p.start)
        .zip(time(&p.end))
        .is_none_or(|(start, end)| start <= end)
}

#[cfg(test)]
mod tests {
    use super::valid;
    use serde_json::json;
    use veyndo_core::document_merge::DocumentKind;

    #[test]
    fn a_merged_campaign_ends_after_it_starts() {
        let runs = |start: Option<&str>, end: Option<&str>| {
            let campaign = json!({"name":{"en-GB":"Spring"},"active":false,"code":null,"kind":"percentage","amount":10,
                "rule":{"type":"alwaysValid"},"exclusive":false,"priority":1,"maxUses":null,"start":start,"end":end});
            valid(DocumentKind::Promotion, &campaign)
        };
        let (march, april) = ("2027-03-31T23:30:00Z", "2027-04-01T01:00:00+02:00");
        assert!(runs(None, Some(march)) && runs(Some(march), None));
        // The later wall clock is the earlier moment here.
        assert!(runs(Some(april), Some(march)) && !runs(Some(march), Some(april)));
        assert!(runs(Some("2027-05-01"), Some("2027-04-01")));
    }
}
