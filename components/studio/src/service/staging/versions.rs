//! One deterministic review for the diff and the locked publisher. Clone sanitization
//! and prior merges can leave different ancestors on the two sides of a fork.
use super::{Baseline, Value, hash, json};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::{Result, bad, conflict};

type Parts = BTreeMap<String, Value>;

/// Group coupled settings and all monetary fields. Locale rows have identities,
/// not array positions. Ordered actions, policies and arbitrary app data stay atomic.
fn split(key: &str, value: &Value) -> Option<Parts> {
    let mut fields = value.as_object()?.clone();
    let mut parts = Parts::new();
    if key.starts_with("product:") {
        for name in ["name", "description"] {
            if let Some(v) = fields.remove(name) {
                parts.insert(name.into(), v);
            }
        }
        let rows = fields.remove("translations")?;
        for row in rows.as_array()? {
            let language = row.get("language_id")?.as_str()?;
            if parts
                .insert(format!("translations/{language}"), row.clone())
                .is_some()
            {
                return None;
            }
        }
    } else if key == "experience" {
        let mut group = serde_json::Map::new();
        for name in ["headline", "headlineLocale"] {
            if let Some(v) = fields.remove(name) {
                group.insert(name.into(), v);
            }
        }
        parts.insert("headline".into(), Value::Object(group));
    } else if key.starts_with("rule:") || key.starts_with("flow:") {
        // The native publisher sets the flow actor from the approving session.
        if key.starts_with("flow:")
            && let Some(actor) = fields.remove("actor")
        {
            parts.insert("actor".into(), actor);
        }
        if let Some(v) = fields.remove("name") {
            parts.insert("name".into(), v);
        }
    } else {
        return None;
    }
    parts.insert("definition".into(), Value::Object(fields));
    Some(parts)
}

fn join(key: &str, mut parts: Parts) -> Option<Value> {
    let mut result = parts.remove("definition")?;
    let fields = result.as_object_mut()?;
    if key.starts_with("product:") {
        let rows = parts
            .extract_if(.., |name, _| name.starts_with("translations/"))
            .map(|(_, value)| value)
            .collect();
        fields.insert("translations".into(), Value::Array(rows));
    } else if key == "experience" {
        fields.extend(parts.remove("headline")?.as_object()?.clone());
    }
    fields.extend(parts);
    Some(result)
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Delta {
    staged_parts: Vec<String>,
    live_parts: Vec<String>,
    conflicts: Vec<String>,
}

fn reconcile(key: &str, values: [&Value; 4]) -> Option<(Value, Delta)> {
    let [Some(a), Some(b), Some(stage), Some(live)] = values.map(|v| split(key, v)) else {
        return None;
    };
    let mut delta = Delta::default();
    let mut output = live.clone();
    for name in a
        .keys()
        .chain(b.keys())
        .chain(stage.keys())
        .chain(live.keys())
        .collect::<BTreeSet<_>>()
    {
        let local = stage.get(name);
        let remote = live.get(name);
        let changed = local != a.get(name);
        let concurrent = remote != b.get(name);
        if concurrent {
            delta.live_parts.push(name.clone());
        }
        if !changed {
            continue;
        }
        delta.staged_parts.push(name.clone());
        // The native translation writer upserts but cannot delete rows.
        // Never restore a stale commercial block as part of another edit.
        if (name.starts_with("translations/") && local.is_none())
            || (local != remote
                && (concurrent || (name == "definition" && a.get(name) != b.get(name))))
        {
            delta.conflicts.push(name.clone());
        } else if let Some(value) = local {
            output.insert(name.clone(), value.clone());
        } else {
            output.remove(name);
        }
    }
    Some((join(key, output)?, delta))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Review {
    key: String,
    pub(super) digest: String,
    conflict: bool,
    strategy: &'static str,
    after: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    staged: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    live: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    revert_id: Option<String>,
    #[serde(flatten)]
    delta: Delta,
}
impl Review {
    pub(super) fn admit(self, digest: &str) -> Result<Value> {
        if self.conflict || digest != self.digest {
            return Err(conflict(
                "Release review is stale or conflicted. Review the current diff",
            ));
        }
        Ok(self.after)
    }
}

/// A single reversible presentation revision per unit. No inventory, receipts,
/// app records or financial fields are stored here.
#[derive(Serialize, Deserialize)]
struct Undo {
    release: String,
    before: Parts,
    published: Parts,
}
fn presentation(key: &str, value: &Value) -> Option<Parts> {
    if key != "experience" && !key.starts_with("product:") {
        return None;
    }
    let mut parts = split(key, value)?;
    if key != "experience" {
        parts.remove("definition");
    }
    Some(parts)
}
impl Baseline {
    pub(super) fn remember(
        &mut self,
        release: &str,
        key: &str,
        previous: Option<&Value>,
    ) -> Result<()> {
        let revisions = self
            .rest
            .entry("revisions")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(bad("Invalid revision index"))?;
        revisions.insert(key.into(), json!(release));
        let history = self
            .rest
            .entry("presentation")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(bad("Invalid presentation index"))?;
        history.remove(key);
        if let (Some(before), Some(published)) = (
            previous.and_then(|v| presentation(key, v)),
            self.live.get(key).and_then(|v| presentation(key, v)),
        ) && before != published
            && before.keys().eq(published.keys())
        {
            history.insert(
                key.into(),
                json!(Undo {
                    release: release.into(),
                    before,
                    published
                }),
            );
        }
        Ok(())
    }
}

pub(super) struct Fork<'a> {
    pub live_id: &'a str,
    pub stage_id: &'a str,
    pub base: &'a Baseline,
    pub actual: &'a Value,
}
impl Fork<'_> {
    fn digest(&self, key: &str, stage: &Value, after: &Value, undo: Option<&str>) -> String {
        hash(
            &json!([
                "shop.review.v1",
                self.live_id,
                self.stage_id,
                key,
                self.base.rest.get("revisions").and_then(|v| v.get(key)),
                self.base.stage.get(key),
                self.base.live.get(key),
                stage,
                self.actual.get(key),
                after,
                undo
            ])
            .to_string(),
        )
    }
    pub(super) fn change(&self, key: &str, stage: &Value) -> Option<Review> {
        let a = self.base.stage.get(key);
        if a == Some(stage) {
            return None;
        }
        let b = self.base.live.get(key);
        let live = self.actual.get(key);
        let merged = match (a, b, live) {
            (Some(a), Some(b), Some(live)) => reconcile(key, [a, b, stage, live]),
            _ => None,
        };
        let details = merged.is_some();
        let (after, delta) = merged.unwrap_or_else(|| {
            let other: Vec<String> = if live != b {
                vec!["unit".into()]
            } else {
                vec![]
            };
            (
                stage.clone(),
                Delta {
                    staged_parts: vec!["unit".into()],
                    live_parts: other.clone(),
                    conflicts: other,
                },
            )
        });
        let conflict = !delta.conflicts.is_empty();
        let strategy = if conflict {
            "conflict"
        } else if after != *stage || live != b {
            "merge"
        } else {
            "publish"
        };
        Some(Review {
            key: key.into(),
            digest: if conflict {
                String::new()
            } else {
                self.digest(key, stage, &after, None)
            },
            conflict,
            strategy,
            staged: (details && strategy != "publish").then(|| stage.clone()),
            live: live.filter(|_| details && strategy != "publish").cloned(),
            after,
            delta,
            revert_id: None,
        })
    }
    pub(super) fn revert(&self, key: &str, stage: &Value) -> Option<Review> {
        let undo: Undo =
            serde_json::from_value(self.base.rest.get("presentation")?.get(key)?.clone()).ok()?;
        let live = self.actual.get(key)?;
        let current = presentation(key, live)?;
        let mut parts = split(key, live)?;
        let mut delta = Delta::default();
        for (name, value) in undo.before {
            if Some(&value) == undo.published.get(&name) {
                continue;
            }
            if current.get(&name) != undo.published.get(&name) {
                delta.conflicts.push(name.clone());
            }
            delta.staged_parts.push(name.clone());
            parts.insert(name, value);
        }
        let after = join(key, parts)?;
        Some(Review {
            key: key.into(),
            digest: self.digest(key, stage, &after, Some(&undo.release)),
            conflict: !delta.conflicts.is_empty(),
            strategy: "revert",
            after,
            staged: None,
            live: Some(live.clone()),
            revert_id: Some(undo.release),
            delta,
        })
    }
    pub(super) fn selected(
        &self,
        key: &str,
        stage: &Value,
        undo: Option<&str>,
        digest: &str,
    ) -> Result<Value> {
        match undo {
            Some(id) => self
                .revert(key, stage)
                .filter(|r| r.revert_id.as_deref() == Some(id)),
            None => self.change(key, stage),
        }
        .ok_or(conflict("Unknown or already published revision"))?
        .admit(digest)
    }
}

/// Only fingerprint units the caller may inspect. App record fields can be
/// redacted across schema changes and are never exported into the lock.
pub(super) fn version(key: &str, value: &Value) -> Value {
    let digest = hash(&value.to_string());
    if key.starts_with("app:") {
        let manifest = value.get("manifest");
        json!({"digest":digest,"version":manifest.and_then(|m|m.get("version")),
            "schema":manifest.and_then(|m|m.get("entities")).map(|v|hash(&v.to_string())),
            "permissions":manifest.and_then(|m|m.get("permissions")).map(|v|hash(&v.to_string()))})
    } else {
        json!(digest)
    }
}

#[cfg(test)]
mod review_tests;
