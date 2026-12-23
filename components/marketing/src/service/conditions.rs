//! Shared rule admission and authoritative context for tax and other native consumers.
use crate::domain::agreement_fields::{ONLY_AFTER_ORDER, asked_in};
use crate::domain::{inputs, rules};
use crate::store::{facts, rule_snapshot};
use serde_json::{Value, json};
use veyndo_core::document::merge;
use veyndo_core::{Result, bad};
use veyndo_shop::types::cart::StoredCart;
/// Checks a condition that decides something in a cart, such as a tax rule.
pub fn validate_condition(v: &Value) -> Result<()> {
    let c: rules::Condition =
        serde_json::from_value(v.clone()).map_err(|_| bad("Unsupported condition"))?;
    c.validate(0)?;
    if asked_in(v) {
        return Err(bad(ONLY_AFTER_ORDER));
    }
    if !inputs::named(v)?.is_empty() {
        return Err(bad(inputs::ONLY_IN_RULES));
    }
    Ok(())
}
pub async fn condition_context(
    conn: &mut sqlx::PgConnection,
    c: &StoredCart,
    q: &Value,
    definitions: &Value,
) -> Result<Value> {
    let mut result = q.clone();
    let mut rule_facts = facts::rule_facts(conn, c, q).await?;
    rule_snapshot::attach(conn, &c.tenant, definitions, &mut rule_facts).await?;
    merge(&mut result, json!({ "ruleFacts": rule_facts }))?;
    Ok(result)
}
pub fn match_condition(v: &Value, c: &StoredCart, q: &Value) -> Result<bool> {
    let rule: rules::Condition =
        serde_json::from_value(v.clone()).map_err(|_| bad("Unsupported condition"))?;
    rule.validate(0)?;
    rule.checked_matches(c, q)
}
