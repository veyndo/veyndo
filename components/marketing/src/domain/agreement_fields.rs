//! What a rule can ask about the agreement behind an order: its obligations, model, rentals and metered usage. Without an agreement every question but `agreement.exists` has no answer, and the rule says so instead of matching or not.
use crate::ports::AgreementFacts;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::{Result, bad};

/// What kind of answer a field has, which decides the operators and the values it accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FieldKind {
    YesNo,
    Number,
    Text,
    /// A list of obligation types.
    Steps,
    /// A list of rental states.
    RentalStates,
}

pub const FIELDS: &[(&str, FieldKind)] = &[
    ("agreement.exists", FieldKind::YesNo),
    ("agreement.status", FieldKind::Text),
    ("model.id", FieldKind::Text),
    ("model.version", FieldKind::Text),
    ("obligation.openCount", FieldKind::Number),
    ("obligation.openSteps", FieldKind::Steps),
    ("obligation.overdueCount", FieldKind::Number),
    ("obligation.overdueSteps", FieldKind::Steps),
    ("rental.openCount", FieldKind::Number),
    ("rental.states", FieldKind::RentalStates),
    ("meter.openUnits", FieldKind::Number),
    ("meter.closedPeriods", FieldKind::Number),
];

/// The refusal of a rule that decides something in a cart, before there is an agreement.
pub const ONLY_AFTER_ORDER: &str = "Obligations, agreements, rentals, meters and models are known after an order only; use this rule in a flow";

impl FieldKind {
    pub const fn operators(self) -> &'static [&'static str] {
        match self {
            Self::YesNo => &["=", "!="],
            Self::Number => &["=", "!=", ">", ">=", "<", "<="],
            Self::Text => &["=", "!=", "contains"],
            Self::Steps | Self::RentalStates => &["contains", "empty"],
        }
    }
}

pub fn kind_of(field: &str) -> Option<FieldKind> {
    FIELDS
        .iter()
        .find(|(name, _)| *name == field)
        .map(|(_, kind)| *kind)
}

/// The fields with their kind and operators, for the editor.
pub fn described() -> Value {
    FIELDS
        .iter()
        .map(|(name, kind)| {
            (
                (*name).to_string(),
                json!({"kind": kind, "operators": kind.operators()}),
            )
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}

pub fn validate(kind: FieldKind, operator: &str, value: &Value) -> Result<()> {
    let fits = match kind {
        FieldKind::YesNo => value.is_boolean(),
        FieldKind::Number => value.is_number(),
        FieldKind::Text | FieldKind::Steps | FieldKind::RentalStates => {
            value.as_str().is_some_and(|text| text.len() <= 200)
        }
    };
    if !fits || !kind.operators().contains(&operator) {
        return Err(bad("Operator or value does not fit this field"));
    }
    Ok(())
}

/// The facts about the agreement in the context a rule is evaluated in.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Frozen {
    #[serde(deserialize_with = "lenient")]
    rule_facts: FrozenFacts,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct FrozenFacts {
    #[serde(deserialize_with = "lenient")]
    agreement: Option<AgreementFacts>,
}

/// Compare one field with the frozen facts of the agreement.
///
/// # Errors
/// There is no agreement and the field needs one.
pub fn matches(context: &Value, field: &str, operator: &str, value: &Value) -> Result<bool> {
    let known = view::<Frozen>(context).rule_facts.agreement;
    if field == "agreement.exists" {
        return Ok(super::rule_fields::compare(
            &json!(known.is_some()),
            operator,
            value,
        ));
    }
    let Some(facts) = known else {
        return Err(bad(format!("Missing fact {field}: there is no agreement")));
    };
    let count = |list: &[String]| json!(list.len());
    let actual = match field {
        "agreement.status" => json!(facts.status),
        "model.id" => json!(facts.model_id),
        "model.version" => json!(facts.model_version),
        "obligation.openCount" => count(&facts.open_steps),
        "obligation.overdueCount" => count(&facts.overdue_steps),
        "obligation.openSteps" => return Ok(listed(&facts.open_steps, operator, value)),
        "obligation.overdueSteps" => return Ok(listed(&facts.overdue_steps, operator, value)),
        "rental.openCount" => json!(
            facts
                .rental_states
                .iter()
                .filter(|s| *s != "closed")
                .count()
        ),
        "rental.states" => return Ok(listed(&facts.rental_states, operator, value)),
        "meter.openUnits" => json!(facts.open_units),
        "meter.closedPeriods" => json!(facts.closed_periods),
        _ => return Err(bad("Unsupported rule field")),
    };
    Ok(super::rule_fields::compare(&actual, operator, value))
}

fn listed(list: &[String], operator: &str, value: &Value) -> bool {
    match operator {
        "empty" => list.is_empty(),
        _ => list
            .iter()
            .any(|item| Some(item.as_str()) == value.as_str()),
    }
}

/// Whether a condition, or anything inside it, asks about an agreement.
pub fn asked_in(condition: &Value) -> bool {
    match condition {
        Value::Object(fields) => {
            fields.get("type").and_then(Value::as_str) == Some("contextField")
                && fields
                    .get("field")
                    .and_then(Value::as_str)
                    .is_some_and(|field| kind_of(field).is_some())
                || fields.values().any(asked_in)
        }
        Value::Array(items) => items.iter().any(asked_in),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::rules::Condition;
    use veyndo_shop::types::cart::StoredCart;

    fn cart() -> StoredCart {
        StoredCart {
            id: String::new(),
            tenant: "shop".into(),
            token: String::new(),
            data: serde_json::from_value(json!({"items":[],"group":"consumer","session":"s","email":null,"company":null,"buyer":null,"order":null})).unwrap(),
            revision: 0,
            status: "event".into(),
        }
    }

    fn asked(field: &str, operator: &str, value: Value) -> Value {
        json!({"type":"contextField","field":field,"operator":operator,"value":value})
    }

    fn answer(condition: Value, facts: &Value) -> Result<bool> {
        let condition: Condition = serde_json::from_value(condition).unwrap();
        condition.validate(0)?;
        condition.checked_matches(&cart(), &json!({ "ruleFacts": facts }))
    }

    #[test]
    fn a_rule_reads_what_the_agreement_owes() {
        let facts = json!({"agreement":{"status":"active","modelId":"bike-hire","modelVersion":"2.0.0",
            "openSteps":["veyndo:rental:return","veyndo:obligation:shipment"],"overdueSteps":["veyndo:rental:return"],
            "rentalStates":["closed","handed_over"],"openUnits":12,"closedPeriods":2}});
        for (field, operator, value, expected) in [
            ("agreement.exists", "=", json!(true), true),
            ("agreement.status", "=", json!("active"), true),
            ("model.id", "=", json!("bike-hire"), true),
            ("model.version", "!=", json!("1.0.0"), true),
            ("obligation.openCount", "=", json!(2), true),
            ("obligation.openCount", ">", json!(2), false),
            (
                "obligation.openSteps",
                "contains",
                json!("veyndo:obligation:shipment"),
                true,
            ),
            (
                "obligation.openSteps",
                "contains",
                json!("veyndo:obligation"),
                false,
            ),
            ("obligation.overdueCount", ">=", json!(1), true),
            (
                "obligation.overdueSteps",
                "contains",
                json!("veyndo:obligation:shipment"),
                false,
            ),
            ("obligation.overdueSteps", "empty", json!(""), false),
            ("rental.openCount", "=", json!(1), true),
            ("rental.states", "contains", json!("handed_over"), true),
            ("meter.openUnits", ">=", json!(12), true),
            ("meter.closedPeriods", "=", json!(2), true),
        ] {
            assert_eq!(
                answer(asked(field, operator, value), &facts).unwrap(),
                expected,
                "{field} {operator}"
            );
        }
    }

    #[test]
    fn a_missing_agreement_is_a_missing_fact_even_under_not() {
        for facts in [json!({}), json!({ "agreement": null })] {
            for (field, kind) in FIELDS {
                let value = match kind {
                    FieldKind::YesNo => json!(true),
                    FieldKind::Number => json!(1),
                    _ => json!("x"),
                };
                let question = asked(field, kind.operators()[0], value);
                let negated = json!({"type":"notContainer","child":question});
                let either =
                    json!({"type":"orContainer","children":[{"type":"alwaysValid"},question]});
                if *field == "agreement.exists" {
                    assert!(!answer(question, &facts).unwrap());
                    assert!(answer(negated, &facts).unwrap());
                    continue;
                }
                for condition in [question, negated, either] {
                    let error = answer(condition, &facts).unwrap_err();
                    assert_eq!(
                        error.1,
                        format!("Missing fact {field}: there is no agreement")
                    );
                }
            }
        }
    }

    #[test]
    fn a_field_takes_only_operators_and_values_of_its_kind() {
        for (field, operator, value) in [
            ("obligation.openCount", "contains", json!(1)),
            ("obligation.openCount", ">", json!("1")),
            ("obligation.openSteps", "=", json!("veyndo:usage:bill")),
            ("agreement.exists", ">", json!(true)),
            ("model.id", ">", json!("a")),
            ("model.id", "=", json!(1)),
        ] {
            assert!(
                answer(asked(field, operator, value), &json!({})).is_err(),
                "{field}"
            );
        }
    }

    #[test]
    fn a_question_is_found_inside_groups_and_not_in_other_fields() {
        let nested = json!({"type":"andContainer","children":[{"type":"notContainer","child":asked("model.id","=",json!("a"))}]});
        assert!(asked_in(&nested));
        assert!(!asked_in(&asked("order.state", "=", json!("model.id"))));
    }
}
