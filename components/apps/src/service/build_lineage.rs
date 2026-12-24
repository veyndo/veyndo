//! Where an App Studio version comes from: finds the last machine-written base of an app and merges a
//! model's answer with the work of a person before the build is saved.
use crate::domain::app_generation::default_actions;
use crate::domain::generation_bindings;
use crate::domain::generation_hook::loses_examples;
use crate::domain::generation_merge::{Merged, Proposal, person_changes};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::postgres::PgRow;
use sqlx::{PgConnection, Row};
use std::collections::BTreeSet;
use veyndo_app_model::manifest::Manifest;
use veyndo_app_storage::{Scope, build_versions as shared};
use veyndo_core::document::{lenient, view};
use veyndo_core::{Error, Result, State, bad, conflict};

/// Most member names a model reads about a person's work; the definition itself carries all of it.
const NAMED_CHANGES: usize = 48;

/// Who wrote a build.
#[derive(Clone, Copy, PartialEq)]
pub enum Author {
    Person,
    Model,
    Agent,
    /// Another shop of this installation, which offered this version.
    Shared,
}
impl Author {
    pub fn name(self) -> &'static str {
        match self {
            Author::Person => "person",
            Author::Model => "model",
            Author::Agent => "agent",
            Author::Shared => "shared",
        }
    }
}

/// What the editor knows about the origin of its draft.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Started {
    /// Digest of the version the draft descends from.
    #[serde(deserialize_with = "lenient")]
    pub parent: Option<String>,
    /// The pattern or template the draft began with, when no version exists yet.
    pub start: Value,
}
impl Started {
    /// Whether the editor said where its draft comes from.
    pub fn named(&self) -> bool {
        self.parent.is_some() || self.start.is_object()
    }
}

/// The resolved origin of a draft.
#[derive(Default)]
pub struct Ancestor {
    pub parent: Option<String>,
    /// The machine-written base; `None` when nothing says a machine wrote any of it.
    pub base: Option<Value>,
    /// The definition of the parent version.
    pub manifest: Option<Value>,
}

/// The stored merge documents: `{base}` for a person's version, all three for a proposal.
#[derive(Deserialize, Serialize, Default, Clone)]
#[serde(default)]
pub struct Lineage {
    pub base: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<Value>,
    /// The contract another shop offered this version with. The person who installs the version approves it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract: Option<Value>,
}
impl Lineage {
    pub fn proposal(&self) -> Option<Proposal> {
        Some(Proposal {
            base: self.base.clone(),
            input: self.input.clone()?,
            output: self.output.clone()?,
        })
    }
    fn next_base(self) -> Option<Value> {
        match self.proposal() {
            Some(proposal) => proposal.next_base(),
            None => self.base,
        }
    }
}
impl From<Proposal> for Lineage {
    fn from(p: Proposal) -> Self {
        Lineage {
            base: p.base,
            input: Some(p.input),
            output: Some(p.output),
            contract: None,
        }
    }
}

/// The definition as a saved build would carry it, so that omitted defaults never count as a change.
pub fn prepared(value: &Value, payment: &[Value]) -> Result<Value> {
    let mut value = value.clone();
    default_actions(&mut value, payment)?;
    generation_bindings::complete(&mut value)?;
    Ok(value)
}

/// A draft may still be incomplete; it is then compared as the editor sent it.
fn draft(value: &Value, payment: &[Value]) -> Value {
    prepared(value, payment).unwrap_or_else(|_| value.clone())
}

/// The base a stored version hands to the next proposal. Rows from before the lineage columns only name their
/// provider: a model's version is its own base, an import is compared with the last model version before it.
async fn base_of(tx: &mut PgConnection, scope: Scope<'_>, row: &PgRow) -> Result<Option<Value>> {
    let stored = |row: &PgRow| {
        row.get::<Option<Value>, _>("lineage")
            .map(|lineage| view::<Lineage>(&lineage).next_base())
    };
    if let Some(base) = stored(row) {
        return Ok(base);
    }
    let imported = match row.get::<Option<String>, _>("origin") {
        Some(origin) => origin != Author::Model.name(),
        None => row.get::<String, _>("provider") == "external-agent",
    };
    if !imported {
        return Ok(Some(row.get("manifest")));
    }
    let model = shared::model_before(tx, scope, &row.get::<String, _>("id")).await?;
    Ok(model.and_then(|row| stored(&row).unwrap_or_else(|| Some(row.get("manifest")))))
}

/// Resolves what a draft of `app` descends from: the named version, else the pattern it began with, else the
/// newest version of the app. An unknown digest is refused: guessing could hand a person's work to the model.
pub async fn ancestor(
    a: &State,
    t: &str,
    app: &str,
    started: &Started,
    payment: &[Value],
) -> Result<Ancestor> {
    if started.parent.is_none() && started.start.is_object() {
        return Ok(Ancestor {
            base: Some(draft(&started.start, payment)),
            ..Ancestor::default()
        });
    }
    let scope = Scope { tenant: t, app };
    let mut tx = a.db.begin().await?;
    let row = shared::ancestor(&mut tx, scope, started.parent.as_deref()).await?;
    let found = match row {
        Some(row) => Ancestor {
            parent: Some(row.get("digest")),
            base: base_of(&mut tx, scope, &row).await?,
            manifest: Some(row.get("manifest")),
        },
        None if started.parent.is_some() => {
            return Err(conflict("The version this draft started from is unknown"));
        }
        None => Ancestor::default(),
    };
    tx.commit().await?;
    Ok(found)
}

/// Requires every example of the newest version of an app, whatever version the author says it started from. Only a
/// person or the contract run of a new description may leave an example out, never whoever hands in code.
pub async fn keeps_examples(
    conn: &mut PgConnection,
    scope: Scope<'_>,
    manifest: &Value,
) -> Result<()> {
    let newest = shared::ancestor(conn, scope, None).await?;
    if newest.is_some_and(|row| loses_examples(&row.get("manifest"), manifest)) {
        return Err(Error::conflict_at(
            "/capability/examples",
            "The examples are frozen for the author of the code. Keep every example of the newest version and add new ones, or let a person change them in App Studio".into(),
        ));
    }
    Ok(())
}

/// Joins what the model read and answered with the base of the draft. The answer has to be a complete app.
pub fn proposal(
    ancestor: &Ancestor,
    input: &Value,
    output: &Value,
    payment: &[Value],
) -> Result<Proposal> {
    Ok(Proposal {
        base: ancestor.base.clone(),
        input: draft(input, payment),
        output: prepared(output, payment)?,
    })
}

/// The merged definitions to try, best first: the model's removals as proposed, then every removal kept for
/// review, because a person's part may still need something the model wrote and now left out.
pub fn candidates(
    proposal: &Proposal,
    human: &Value,
    accept: &BTreeSet<String>,
    version: &str,
    payment: &[Value],
) -> Vec<Merged> {
    let human = draft(human, payment);
    let mut out: Vec<Merged> = Vec::with_capacity(2);
    for keep_removed in [false, true] {
        let mut merged = proposal.merge(&human, accept, keep_removed);
        if let Some(fields) = merged.manifest.as_object_mut() {
            fields.insert("version".into(), json!(version));
        }
        // The number belongs to the build, never to one side.
        merged.conflicts.retain(|c| c.pointer != "/version");
        if out
            .iter()
            .all(|earlier| earlier.manifest != merged.manifest)
        {
            out.push(merged);
        }
    }
    out
}

/// What the model is told about a person's work, or nothing when there is none or no base to compare with.
pub fn guidance(ancestor: &Ancestor, human: &Value, payment: &[Value]) -> String {
    let Some(base) = &ancestor.base else {
        return String::new();
    };
    let mut names = person_changes(base, &draft(human, payment));
    names.retain(|name| name != "/version");
    if names.is_empty() {
        return String::new();
    }
    let more = names.len().saturating_sub(NAMED_CHANGES);
    names.truncate(NAMED_CHANGES);
    format!(
        "\nA person edited these members by hand since the last proposal: {}{}. Keep them unless the task names them; the host keeps the person's value on any conflict.",
        json!(names),
        if more > 0 {
            format!(" and {more} more")
        } else {
            String::new()
        }
    )
}

/// The first patch version after both numbers that the app has not used yet.
pub async fn next_version(a: &State, t: &str, app: &str, from: [&str; 2]) -> Result<String> {
    let mut tx = a.db.begin().await?;
    let used = shared::versions(&mut tx, Scope { tenant: t, app }).await?;
    tx.commit().await?;
    let mut version = from
        .iter()
        .filter_map(|v| semver::Version::parse(v).ok())
        .max()
        .ok_or(bad("Current app requires a semantic version"))?;
    version.pre = semver::Prerelease::EMPTY;
    version.build = semver::BuildMetadata::EMPTY;
    loop {
        version.patch = version
            .patch
            .checked_add(1)
            .ok_or(bad("App version overflow"))?;
        if !used.contains(&version.to_string()) {
            return Ok(version.to_string());
        }
    }
}

/// The identity a merge needs from a typed definition.
pub fn identity(manifest: &Value) -> Result<(String, String)> {
    let m: Manifest = serde_json::from_value(manifest.clone()).map_err(|e| bad(e.to_string()))?;
    Ok((m.id, m.version))
}

#[cfg(test)]
mod tests {
    use super::{Ancestor, candidates, guidance, prepared, proposal};
    use serde_json::{Value, json};
    use std::collections::BTreeSet;

    fn advisor() -> Value {
        prepared(
            &serde_json::from_str(include_str!(
                "../../../../extensions/apps/product-advisor/manifest.json"
            ))
            .unwrap(),
            &[],
        )
        .unwrap()
    }

    #[test]
    fn omitted_defaults_are_not_a_change() {
        let base = advisor();
        let mut sent = base.clone();
        // The editor leaves out what the native decoder fills in.
        for field in sent["entities"][0]["fields"].as_array_mut().unwrap() {
            field.as_object_mut().unwrap().remove("references");
        }
        let origin = Ancestor {
            base: Some(base.clone()),
            ..Ancestor::default()
        };
        assert_eq!(guidance(&origin, &sent, &[]), "");
        let change = proposal(&origin, &sent, &sent, &[]).unwrap();
        let merged = candidates(&change, &sent, &BTreeSet::new(), "9.0.0", &[]);
        assert_eq!(merged.len(), 1);
        assert!(merged[0].conflicts.is_empty());
        assert_eq!(merged[0].manifest["version"], "9.0.0");
        assert_eq!(merged[0].manifest["entities"], base["entities"]);
    }

    #[test]
    fn a_removal_that_strands_a_persons_part_has_a_cautious_second_candidate() {
        let base = advisor();
        let mut human = base.clone();
        let mut surface = human["surfaces"][0].clone();
        surface["id"] = json!("by_hand");
        human["surfaces"].as_array_mut().unwrap().push(surface);
        let mut output = base.clone();
        output["views"].as_array_mut().unwrap().remove(0);
        output["surfaces"].as_array_mut().unwrap().remove(0);
        let origin = Ancestor {
            base: Some(base.clone()),
            ..Ancestor::default()
        };
        assert!(guidance(&origin, &human, &[]).contains("/surfaces/by_hand"));
        let change = proposal(&origin, &human, &output, &[]).unwrap();
        let merged = candidates(&change, &human, &BTreeSet::new(), "9.0.0", &[]);
        assert_eq!(merged.len(), 2);
        let views = |n: usize| merged[n].manifest["views"].as_array().unwrap().len();
        assert_eq!(views(0) + 1, views(1));
        assert!(merged[1].conflicts.len() > merged[0].conflicts.len());
    }
}
