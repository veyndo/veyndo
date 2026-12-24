//! The tenant lock of marketing configuration, the revision of one definition and the admission of rule references.
use super::{dependencies, inputs, rule_snapshot};
use crate::domain::agreement_fields::{ONLY_AFTER_ORDER, asked_in};
use crate::domain::inputs::{Input, without_value};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, Postgres, Transaction};
use veyndo_core::document::view;
use veyndo_core::{Error, Result, StatusCode, bad};

/// Serializes every change to the marketing configuration of a shop.
pub async fn lock(tx: &mut Transaction<'_, Postgres>, t: &str) -> Result<()> {
    super::configuration_writes::advisory_lock(tx, &format!("{t}:automation")).await
}
/// The current revision of one definition, optionally locked for a change.
pub async fn revision(
    conn: &mut PgConnection,
    t: &str,
    kind: &str,
    id: &str,
    locked: bool,
) -> Result<i64> {
    super::configuration_writes::revision(conn, t, kind, id, locked)
        .await?
        .ok_or(Error(
            StatusCode::NOT_FOUND,
            "Configuration not found".into(),
        ))
}
/// Refuses a definition that decides something in a cart when it, or a rule it names, asks about an agreement, as there
/// is none before the order, or when an input of it has no value: a cart cannot wait for one.
pub async fn answers_in_cart(conn: &mut PgConnection, t: &str, data: &Value) -> Result<()> {
    let mut named = json!({});
    let mut missing = rule_snapshot::attach(conn, t, data, &mut named).await?;
    if asked_in(data) || asked_in(&named) {
        return Err(bad(ONLY_AFTER_ORDER));
    }
    missing.extend(inputs::resolve(conn, t, &mut data.clone()).await?);
    if missing.is_empty() {
        return Ok(());
    }
    Err(bad(without_value(&missing)))
}

/// Refuses to empty an input that something deciding in a cart asks for.
async fn stays_filled(conn: &mut PgConnection, t: &str, id: &str, data: &Value) -> Result<()> {
    if Input::read(data)?.value.is_some() {
        return Ok(());
    }
    let used: Uses = view(&dependencies::inspect(&mut *conn, t, "inputs", id).await?);
    for one in used.dependencies {
        if one.kind == "rules" && decides_in_cart(&mut *conn, t, &one.id).await? {
            return Err(bad(
                "A promotion or a setting needs this input; it keeps a value",
            ));
        }
    }
    Ok(())
}

/// Whether a promotion or a setting uses the rule, directly or through another rule.
async fn decides_in_cart(conn: &mut PgConnection, t: &str, id: &str) -> Result<bool> {
    let mut pending = vec![id.to_string()];
    let mut seen = std::collections::HashSet::new();
    while let Some(rule) = pending.pop() {
        if !seen.insert(rule.clone()) {
            continue;
        }
        let used: Uses = view(&dependencies::inspect(&mut *conn, t, "rules", &rule).await?);
        for one in used.dependencies {
            match one.kind.as_str() {
                "rules" => pending.push(one.id),
                "flows" => {}
                _ => return Ok(true),
            }
        }
    }
    Ok(false)
}

/// Where a rule is used, as the dependency inspection lists it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Uses {
    dependencies: Vec<Use>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Use {
    kind: String,
    id: String,
}

/// Every referenced rule must exist in this shop, without cycles and within bounded depth. What decides in a cart must
/// not ask about an agreement.
pub async fn validate_references(
    tx: &mut Transaction<'_, Postgres>,
    t: &str,
    kind: &str,
    id: &str,
    data: &Value,
) -> Result<()> {
    fn collect(v: &Value, ids: &mut std::collections::HashSet<String>) {
        match v {
            Value::Object(o) => {
                if o.get("type").and_then(Value::as_str) == Some("ruleReference")
                    && let Some(id) = o.get("ruleId").and_then(Value::as_str)
                {
                    ids.insert(id.into());
                }
                for v in o.values() {
                    collect(v, ids);
                }
            }
            Value::Array(a) => {
                for v in a {
                    collect(v, ids);
                }
            }
            _ => (),
        }
    }
    if ["input", "inputs"].contains(&kind) {
        return stays_filled(tx, t, id, data).await;
    }
    let mut pending = std::collections::HashSet::new();
    collect(data, &mut pending);
    let mut seen = std::collections::HashSet::new();
    for _ in 0..=8 {
        let ids = pending
            .drain()
            .filter(|id| !seen.contains(id))
            .collect::<Vec<_>>();
        if ids.is_empty() {
            let in_cart = match kind {
                "promotion" | "promotions" => true,
                "rules" => decides_in_cart(tx, t, id).await?,
                _ => false,
            };
            return if in_cart {
                answers_in_cart(tx, t, data).await
            } else {
                Ok(())
            };
        }
        if seen.len() + ids.len() > 100 || (kind == "rules" && ids.iter().any(|i| i == id)) {
            return Err(bad("Cyclic or excessive rule references"));
        }
        let rows = sqlx::query!(
            "SELECT id,condition FROM commerce_rules WHERE tenant=$1 AND id=ANY($2)",
            t,
            &ids
        )
        .fetch_all(&mut **tx)
        .await?;
        if rows.len() != ids.len() {
            return Err(bad("Referenced rule not found in this shop"));
        }
        seen.extend(ids);
        for row in rows {
            collect(&row.condition, &mut pending);
        }
    }
    Err(bad("Rule reference depth exceeded"))
}
