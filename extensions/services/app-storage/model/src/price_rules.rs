//! Price rules an app brings along: a pure component of the kernel valuation contract with its frozen examples.
//! The declaration prices nothing; the host verifies the examples and registers the rule for one shop.
use crate::{Error, Result, bad, business_capability::localized, declarations::identifier};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

/// The scope a package needs to bring price rules.
pub const PERMISSION: &str = "commerce.prices";
/// Largest rule component in bytes.
const SOURCE_LIMIT: usize = 24 * 1024;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PriceRule {
    /// Unique within the package; the host adds the app to the name it registers.
    pub name: String,
    pub version: String,
    pub label: HashMap<String, String>,
    /// Component text of `veyndo:kernel/evaluator@1.0.0`.
    pub source: String,
    /// Units the rule understands, as the kernel shows them to a planner.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub unit_schema: Value,
    pub examples: Vec<PriceExample>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PriceExample {
    pub id: String,
    pub label: HashMap<String, String>,
    pub input: PriceInput,
    pub expected: PriceDecision,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PriceInput {
    pub selection_key: String,
    pub unit_minor: i64,
    pub quantity: u64,
    #[serde(default)]
    pub usage_units: u64,
    #[serde(default)]
    pub tax_bps: u32,
    pub currency: String,
}
/// What the rule has to answer; amounts are gross total and tax in minor units, both 0 when it refuses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PriceDecision {
    pub accepted: bool,
    pub total_minor: i64,
    pub tax_minor: i64,
    pub reason_code: String,
}

fn example_valid(example: &PriceExample) -> bool {
    let (input, expected) = (&example.input, &example.expected);
    let money = |minor: i64| (0..=9_007_199_254_740_991).contains(&minor);
    identifier(&example.id)
        && localized(&example.label)
        && !input.selection_key.trim().is_empty()
        && input.selection_key.len() <= 100
        && money(input.unit_minor)
        && (1..=1_000_000).contains(&input.quantity)
        && input.usage_units <= 1_000_000_000
        && input.tax_bps <= 10_000
        && input.currency.len() == 3
        && input.currency.bytes().all(|b| b.is_ascii_uppercase())
        && money(expected.total_minor)
        && money(expected.tax_minor)
        && expected.tax_minor <= expected.total_minor
        && (expected.accepted || expected.total_minor == 0)
        && expected.reason_code.len() <= 100
        && expected
            .reason_code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Checks the declarations; whether a rule answers its examples is the host's question to the component.
pub fn validate(
    rules: &[PriceRule],
    permissions: &[String],
    component_source: impl Fn(&str) -> bool,
) -> Result<()> {
    let permitted = permissions.iter().any(|p| p == PERMISSION);
    if rules.is_empty() {
        return if permitted {
            Err(bad("The price rule permission needs a declared price rule"))
        } else {
            Ok(())
        };
    }
    if !permitted || rules.len() > 2 {
        return Err(bad(
            "An app may bring two price rules and needs the permission commerce.prices for them",
        ));
    }
    let mut names = HashSet::new();
    for (index, rule) in rules.iter().enumerate() {
        let at = |member: &str, message: &'static str| {
            Err(Error::validation(
                &format!("/priceRules/{index}{member}"),
                message,
            ))
        };
        if !identifier(&rule.name)
            || !names.insert(&rule.name)
            || semver::Version::parse(&rule.version).is_err()
            || !localized(&rule.label)
        {
            return at("", "Invalid price rule name, version or label");
        }
        if rule.source.len() > SOURCE_LIMIT || !component_source(&rule.source) {
            return at(
                "/source",
                "A price rule is component text of at most 24 KiB",
            );
        }
        if !(rule.unit_schema.is_null() || rule.unit_schema.is_object())
            || rule.unit_schema.to_string().len() > 2048
        {
            return at(
                "/unitSchema",
                "The unit schema is an object of at most 2 KiB",
            );
        }
        let mut ids = HashSet::new();
        if rule.examples.is_empty()
            || rule.examples.len() > 12
            || json!(rule.examples).to_string().len() > 16384
            || !rule
                .examples
                .iter()
                .all(|e| example_valid(e) && ids.insert(&e.id))
        {
            return at(
                "/examples",
                "A price rule needs one to twelve valid examples with their expected totals",
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{PriceRule, validate};
    use serde_json::{Value, json};

    fn rule(change: impl FnOnce(&mut Value)) -> Vec<PriceRule> {
        let mut raw = json!({"name":"tiered","version":"1.0.0","label":{"en":"Tiered"},"source":"(component)",
            "examples":[{"id":"ten","label":{"en":"Ten"},
                "input":{"selectionKey":"seat","unitMinor":100,"quantity":10,"taxBps":1900,"currency":"EUR"},
                "expected":{"accepted":true,"totalMinor":1190,"taxMinor":190,"reasonCode":"ok"}}]});
        change(&mut raw);
        vec![serde_json::from_value(raw).unwrap()]
    }

    #[test]
    fn a_rule_needs_its_permission_and_examples_that_can_be_checked() {
        let permission = ["commerce.prices".to_string()];
        let component = |source: &str| source.starts_with("(component");
        assert!(validate(&rule(|_| ()), &permission, component).is_ok());
        assert!(validate(&rule(|_| ()), &[], component).is_err());
        assert!(validate(&[], &permission, component).is_err());
        assert!(validate(&[], &[], component).is_ok());
        for change in [
            |r: &mut Value| r["version"] = json!("one"),
            |r: &mut Value| r["name"] = json!("Not a name"),
            |r: &mut Value| r["source"] = json!("(module)"),
            |r: &mut Value| r["examples"] = json!([]),
            |r: &mut Value| r["examples"][0]["input"]["currency"] = json!("eur"),
            |r: &mut Value| r["examples"][0]["expected"]["taxMinor"] = json!(5000),
            |r: &mut Value| r["examples"][0]["expected"]["accepted"] = json!(false),
            |r: &mut Value| r["unitSchema"] = json!([1]),
        ] {
            assert!(validate(&rule(change), &permission, component).is_err());
        }
    }
}
