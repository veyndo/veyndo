//! Resolve only referenced tenant rule IDs with indexed batched reads; freeze active definitions, with the values the shop gives their named inputs, and revisions into the event snapshot.
use super::inputs;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use veyndo_core::document::merge;
use veyndo_core::{Result, bad};
/// Adds the rules the definitions refer to, directly or through other rules, to the facts and returns the inputs of
/// those rules that have no value in this shop.
pub async fn attach(
    conn: &mut sqlx::PgConnection,
    t: &str,
    definitions: &Value,
    facts: &mut Value,
) -> Result<BTreeSet<String>> {
    fn refs(v: &Value, ids: &mut std::collections::HashSet<String>) {
        match v {
            Value::Object(o) => {
                if o.get("type").and_then(Value::as_str) == Some("ruleReference")
                    && let Some(id) = o.get("ruleId").and_then(Value::as_str)
                {
                    ids.insert(id.into());
                }
                for child in o.values() {
                    refs(child, ids)
                }
            }
            Value::Array(a) => {
                for child in a {
                    refs(child, ids)
                }
            }
            _ => {}
        }
    }
    let mut pending = std::collections::HashSet::new();
    refs(definitions, &mut pending);
    let mut seen = std::collections::HashSet::new();
    let mut snapshot = json!({});
    let mut open = BTreeSet::new();
    for _ in 0..=8 {
        let ids = pending
            .drain()
            .filter(|id| !seen.contains(id))
            .collect::<Vec<_>>();
        if ids.is_empty() {
            break;
        }
        if seen.len() + ids.len() > 100 {
            return Err(bad("Maximum 100 referenced rules"));
        }
        let rows=sqlx::query!("SELECT id,condition,active,revision FROM commerce_rules WHERE tenant=$1 AND id=ANY($2)", t, &ids).fetch_all(&mut *conn).await?;
        seen.extend(ids);
        for row in rows {
            let mut condition: Value = row.condition;
            let missing = inputs::resolve(&mut *conn, t, &mut condition).await?;
            refs(&condition, &mut pending);
            snapshot[&row.id] = json!({"condition":condition,"active":row.active,"revision":row.revision,"missingInputs":missing});
            open.extend(missing);
        }
    }
    merge(facts, json!({ "rules": snapshot }))?;
    Ok(open)
}
