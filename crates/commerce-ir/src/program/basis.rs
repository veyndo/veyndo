//! Scope and version commitments for the exact source passages a program relies on.
use crate::digest;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Basis {
    pub scope: String,
    pub operation: String,
    pub purpose: String,
    pub document_id: String,
    revision: i64,
    content_hash: String,
    locale: String,
    start: usize,
    length: usize,
    passage_digest: String,
}

impl Basis {
    /// Start and length count Unicode scalar values, not bytes or UTF-16 code units.
    /// The caller loads the original document using its authenticated tenant.
    pub fn matches(&self, scope: &str, document: &Value) -> bool {
        if self.scope != scope
            || document.get("id").and_then(Value::as_str) != Some(self.document_id.as_str())
            || document.get("revision").and_then(Value::as_i64) != Some(self.revision)
            || document.get("content_hash").and_then(Value::as_str)
                != Some(self.content_hash.as_str())
            || document.get("locale").and_then(Value::as_str) != Some(self.locale.as_str())
            || document.get("archived") != Some(&Value::Bool(false))
            || !(1..=1200).contains(&self.length)
        {
            return false;
        }
        let Some(text) = document.get("content").and_then(Value::as_str) else {
            return false;
        };
        let passage = text
            .chars()
            .skip(self.start)
            .take(self.length)
            .collect::<String>();
        passage.chars().count() == self.length
            && !passage.trim().is_empty()
            && digest(&json!(passage)) == self.passage_digest
    }
}

pub(super) fn validate(items: &[Basis], scope: &str) -> Result<(), String> {
    let mut keys = BTreeSet::new();
    if items.len() > 8 {
        return Err("At most eight source references".into());
    }
    for b in items {
        if b.scope != scope
            || b.operation.is_empty()
            || b.operation.len() > 120
            || b.document_id.trim().is_empty()
            || b.document_id.len() > 128
            || b.revision < 1
            || b.purpose.trim().is_empty()
            || b.purpose.len() > 160
            || b.locale.is_empty()
            || b.locale.len() > 32
            || b.content_hash.is_empty()
            || b.content_hash.len() > 128
            || !(1..=1200).contains(&b.length)
            || b.passage_digest.len() != 64
            || !b.passage_digest.bytes().all(|c| c.is_ascii_hexdigit())
            || !keys.insert((&b.operation, &b.document_id, b.start, b.length))
        {
            return Err("Invalid, duplicate or foreign source reference".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Basis, digest, json, validate};

    #[test]
    fn exact_passages_require_matching_scope_document_and_live_revision() {
        let mut doc = json!({"id":"ref","revision":2,"content":"🙂äπ text","content_hash":"abc","locale":"de-DE","archived":false});
        let item:Basis=serde_json::from_value(json!({"scope":"a","operation":"o","documentId":"ref",
            "purpose":"scope","revision":2,"locale":"de-DE","contentHash":"abc","start":1,"length":2,
            "passageDigest":digest(&json!("äπ"))})).unwrap();
        assert!(item.matches("a", &doc));
        assert!(!item.matches("b", &doc));
        assert!(validate(&[item.clone(), item.clone()], "a").is_err());
        for (field, new) in [
            ("archived", json!(true)),
            ("revision", json!(3)),
            ("locale", json!("en")),
            ("id", json!("other")),
            ("content_hash", json!("x")),
            ("content", json!("🙂ä")),
            ("content", json!("🙂äx text")),
        ] {
            let original = doc[field].take();
            doc[field] = new;
            assert!(!item.matches("a", &doc));
            doc[field] = original;
        }
    }
}
