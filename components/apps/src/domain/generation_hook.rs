//! Compiles the two model answers behind an AI-written commerce hook into a package. One run writes the contract
//! (what the rule means and examples with their expected decisions), another writes the program against it. The
//! answer of the program run has no place for an example, so the author of the code cannot change what it has to meet.
use crate::domain::app_generation;
use crate::domain::draft_document::schema_node;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashMap};
use veyndo_app_model::Entity;
use veyndo_app_model::business_capability::{Contract, Example, Expected};
use veyndo_app_model::business_snapshot::{Amount, Frozen, Item, Product, Record};
use veyndo_app_model::commerce_hooks::{Contract as Hooks, PROGRAM_LANGUAGE, Program};
use veyndo_app_model::manifest::Manifest;
use veyndo_core::document::view;
use veyndo_core::{Result, bad};

type Text = HashMap<String, String>;

const HOOKS: [&str; 4] = ["price", "discount", "shipping", "validation"];
/// What decides a condition of the request. A rule at checkout knows these facts and no others.
const FACTS: [&str; 10] = [
    "goods_value",
    "quantity",
    "product_id",
    "unit_price",
    "currency",
    "stock",
    "tax_status",
    "sales_channel",
    "customer_group",
    "delivery_cost",
];
const RECORD: &str = "app_record";
/// The rule applies to everyone and everything; the request restricts nothing here.
const ALWAYS: &str = "no_restriction";
const UNKNOWN: &str = "unknown_at_checkout";
/// Every field kind a program can read from a record.
const READABLE: [&str; 4] = ["string", "integer", "boolean", "date"];

/// The members of a draft a hook builds on.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Draft {
    pub entities: Vec<Entity>,
    pub commerce_hooks: Option<Hooks>,
    pub capability: Option<Contract>,
}

/// The answer of the contract run. Its members are named so that a model that writes them in alphabetical order
/// reads the cart before it derives the decision.
pub fn contract_schema(locales: &[String], draft: &Draft) -> Value {
    let base = app_generation::schema_for(locales);
    let text = schema_node(&base, &["properties", "manifest", "properties", "name"]);
    let summary = schema_node(&base, &["properties", "summary"]);
    let whole =
        |minimum: i64, maximum: i64| json!({"type":"integer","minimum":minimum,"maximum":maximum});
    let object = |members: Value| {
        let required: Vec<_> = members
            .as_object()
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default();
        json!({"type":"object","additionalProperties":false,"required":required,"properties":members})
    };
    let records: Vec<_> = draft.entities.iter().map(|e| e.name.clone()).collect();
    let mut facts = FACTS.to_vec();
    if !records.is_empty() {
        facts.push(RECORD);
    }
    facts.extend([ALWAYS, UNKNOWN]);
    let mut cart = json!({
        "customerGroup":{"type":"string","maxLength":80},
        "deliveryCostMinor":whole(0, 10_000_000),
        "lines":{"type":"array","maxItems":8,"items":object(json!({
            "id":{"type":"string","maxLength":80},"quantity":whole(1, 100_000),
            "stock":whole(0, 1_000_000),"unitPriceMinor":whole(0, 1_000_000_000)}))},
        "salesChannel":{"type":"string","maxLength":80},
        "taxStatus":{"type":"string","enum":["gross","net"]},
    });
    if !records.is_empty()
        && let Some(cart) = cart.as_object_mut()
    {
        cart.insert(
            "records".into(),
            json!({"type":"array","maxItems":4,"items":object(json!({
                "entity":{"type":"string","enum":records},"fieldsJson":{"type":"string","maxLength":4000},
                "id":{"type":"string","maxLength":100}}))}),
        );
    }
    object(json!({
        "asked":{"type":"array","maxItems":12,"items":object(json!({
            "condition":{"type":"string","maxLength":200},"data":{"type":"string","maxLength":200},"decidedBy":{"type":"string","enum":facts}}))},
        "assumptions":{"type":"array","maxItems":6,"items":text},
        "examples":{"type":"array","minItems":3,"maxItems":8,"items":object(json!({
            "at":{"type":"string","enum":HOOKS},
            "cart":object(cart),
            "derivation":{"type":"string","maxLength":600},
            "expected":object(json!({"accepted":{"type":"boolean"},"adjustmentMinor":whole(-100_000_000, 100_000_000),
                "reasonCode":{"type":"string","maxLength":60}})),
            "id":{"type":"string","maxLength":40},
            "label":text}))},
        "intent":text,"name":text,"summary":summary}))
}

/// The answer of the program run.
pub fn program_schema() -> Value {
    json!({"type":"object","additionalProperties":false,"required":["approach","program"],"properties":{
        "approach":{"type":"string","maxLength":800},"program":{"type":"string","maxLength":12000}}})
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Answer {
    asked: Vec<Condition>,
    assumptions: Vec<Text>,
    examples: Vec<Drafted>,
    intent: Text,
    name: Text,
    summary: Text,
}
/// One condition of the request, the data the author found for it and the fact that decides it.
#[derive(Clone, Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Condition {
    pub condition: String,
    pub data: String,
    pub decided_by: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Drafted {
    at: String,
    cart: Cart,
    #[serde(rename = "derivation")]
    _derivation: String,
    expected: Decision,
    id: String,
    label: Text,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Cart {
    customer_group: String,
    delivery_cost_minor: i64,
    lines: Vec<Line>,
    #[serde(default)]
    records: Vec<Row>,
    sales_channel: String,
    tax_status: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Line {
    id: String,
    quantity: u32,
    stock: u32,
    unit_price_minor: i64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Row {
    entity: String,
    fields_json: String,
    id: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Decision {
    accepted: bool,
    adjustment_minor: i64,
    reason_code: String,
}

/// The contract a program is written against.
#[derive(Clone)]
pub struct Agreed {
    /// What the request restricts, with the fact that decides each restriction; empty when the examples were kept.
    pub asked: Vec<Condition>,
    pub name: Text,
    pub summary: Value,
    pub capability: Contract,
    pub hooks: Hooks,
}

/// Units of a currency as a decimal the native cart carries.
pub(crate) fn major(minor: i64, scale: u8) -> Value {
    let factor = 10_i64.pow(u32::from(scale));
    let text = if scale == 0 {
        minor.to_string()
    } else {
        format!(
            "{}.{:0width$}",
            minor / factor,
            minor % factor,
            width = usize::from(scale)
        )
    };
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

fn example(case: Drafted, currency: &str, scale: u8) -> Result<Example> {
    let amount = |minor: i64| Amount {
        minor,
        currency: currency.into(),
        scale,
    };
    let total = case.cart.lines.iter().try_fold(0_i64, |sum, line| {
        line.unit_price_minor
            .checked_mul(i64::from(line.quantity))
            .and_then(|value| sum.checked_add(value))
    });
    let total = total.ok_or(bad("An example cart is worth too much"))?;
    let refuse = |reason: String| Err(bad(format!("Example {}: {reason}", case.id)));
    let Decision {
        accepted,
        adjustment_minor,
        ref reason_code,
    } = case.expected;
    match case.at.as_str() {
        "price" | "discount" if !(0..=total).contains(&adjustment_minor) => {
            return refuse(format!(
                "at {} is a positive amount of at most the goods value {total}, not {adjustment_minor}; to lower the goods value use at discount with a positive amount, to lower the delivery cost use at shipping",
                case.at
            ));
        }
        "shipping" if case.cart.delivery_cost_minor + adjustment_minor < 0 => {
            return refuse("the delivery cost may not become negative".into());
        }
        "validation" if adjustment_minor != 0 => {
            return refuse("a validation changes no amount".into());
        }
        _ if !accepted && adjustment_minor != 0 => {
            return refuse("a refused cart has the adjustment 0".into());
        }
        _ => {}
    }
    Ok(Example {
        id: case.id,
        label: case.label,
        hook: case.at,
        snapshot: Frozen {
            subtotal: amount(total),
            items: case
                .cart
                .lines
                .iter()
                .map(|line| Item {
                    id: line.id.clone(),
                    quantity: line.quantity,
                    price: amount(line.unit_price_minor),
                })
                .collect(),
            products: case
                .cart
                .lines
                .iter()
                .map(|line| Product {
                    id: line.id.clone(),
                    stock: line.stock,
                    price: amount(line.unit_price_minor),
                })
                .collect(),
            records: case
                .cart
                .records
                .iter()
                .map(|row| {
                    Ok(Record {
                        entity: row.entity.clone(),
                        id: row.id.clone(),
                        revision: 1,
                        fields: serde_json::from_str::<Map<String, Value>>(&row.fields_json)
                            .map(Value::Object)
                            .map_err(|_| {
                                bad("The fields of an example record are one JSON object")
                            })?,
                    })
                })
                .collect::<Result<_>>()?,
        },
        context: json!({"taxStatus":case.cart.tax_status,"salesChannel":case.cart.sales_channel,
            "customerGroup":case.cart.customer_group,
            "shippingCosts":{"totalPrice":major(case.cart.delivery_cost_minor, scale)}}),
        expected: Expected {
            adjustment: amount(adjustment_minor),
            accepted,
            reason_code: reason_code.clone(),
        },
    })
}

/// A rule shown with one amount only could be a fixed number, and one shown with a single article could forget the
/// others. Wherever it changes an amount, two examples have to differ in what the amount depends on, and one cart
/// with a changed goods value holds several articles.
fn varied(examples: &[Example]) -> Result<()> {
    for (hook, what, change) in [
        ("price", "goods values", "quantity or unitPriceMinor"),
        ("discount", "goods values", "quantity or unitPriceMinor"),
        ("shipping", "delivery costs", "deliveryCostMinor"),
    ] {
        let applied: Vec<_> = examples
            .iter()
            .filter(|e| e.hook == hook && e.expected.adjustment.minor != 0)
            .collect();
        let bases: BTreeSet<_> = applied
            .iter()
            .map(|e| {
                if hook == "shipping" {
                    e.context
                        .pointer("/shippingCosts/totalPrice")
                        .map(Value::to_string)
                } else {
                    Some(e.snapshot.subtotal.minor.to_string())
                }
            })
            .collect();
        if bases.len() == 1 {
            let named: Vec<_> = applied.iter().map(|e| e.id.as_str()).collect();
            return Err(bad(format!(
                "Two examples the rule applies to at {hook} need different {what}, so that the amount cannot be a fixed number by mistake. All of these have the same: {}. Give one of them, or a new example, another {change} and work out its expected value again",
                named.join(", ")
            )));
        }
        if hook != "shipping"
            && !applied.is_empty()
            && applied.iter().all(|e| e.snapshot.items.len() < 2)
        {
            return Err(bad(format!(
                "Every cart the rule applies to at {hook} holds one article only. Give one example with two or more articles that all meet the rule, and work out its expected value over all of them"
            )));
        }
    }
    Ok(())
}

/// Conditions of the request no fact of the checkout decides. A rule that left one out would do something else than
/// the merchant asked for.
pub fn undecidable(answer: &Value) -> Vec<String> {
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Asked {
        asked: Vec<Condition>,
    }
    view::<Asked>(answer)
        .asked
        .into_iter()
        .filter(|c| c.decided_by == UNKNOWN && !c.condition.trim().is_empty())
        .map(|c| c.condition.trim().to_owned())
        .collect()
}

/// Turns the answer of the contract run into the frozen contract of the package.
pub fn agreed(answer: &Value, currency: &str, scale: u8) -> Result<Agreed> {
    let answer: Answer = serde_json::from_value(answer.clone())
        .map_err(|e| bad(format!("Invalid rule contract: {e}")))?;
    let examples = answer
        .examples
        .into_iter()
        .map(|case| example(case, currency, scale))
        .collect::<Result<Vec<_>>>()?;
    let decided: BTreeSet<_> = examples
        .iter()
        .map(|e| (e.expected.adjustment.minor, e.expected.accepted))
        .collect();
    if decided.len() < 2 {
        return Err(bad(
            "The examples need a cart the rule applies to and one it leaves alone",
        ));
    }
    varied(&examples)?;
    let used: BTreeSet<_> = examples.iter().map(|e| e.hook.clone()).collect();
    let records: BTreeSet<_> = examples
        .iter()
        .flat_map(|e| &e.snapshot.records)
        .map(|r| (r.entity.clone(), r.id.clone()))
        .collect();
    Ok(Agreed {
        asked: answer.asked,
        name: answer.name,
        summary: json!(answer.summary),
        hooks: Hooks {
            source: String::new(),
            hooks: HOOKS
                .iter()
                .filter(|h| used.contains(**h))
                .map(|h| (*h).to_owned())
                .collect(),
            records: records
                .into_iter()
                .map(|(entity, id)| veyndo_app_model::commerce_hooks::Record { entity, id })
                .collect(),
            program: None,
        },
        capability: Contract {
            version: 1,
            intent: answer.intent,
            assumptions: answer.assumptions,
            examples,
        },
    })
}

/// The contract a draft already has; a revision of the program alone keeps it word for word.
pub fn kept(draft: &Draft, name: Text, summary: Value) -> Result<Agreed> {
    match (&draft.commerce_hooks, &draft.capability) {
        (Some(hooks), Some(capability)) if !capability.examples.is_empty() => Ok(Agreed {
            asked: vec![],
            name,
            summary,
            capability: capability.clone(),
            hooks: hooks.clone(),
        }),
        _ => Err(bad(
            "This app has no examples yet; let the rule and its examples be written first",
        )),
    }
}

/// The package with the contract and the built program. Nothing else of the draft changes.
pub fn package(draft: &Value, agreed: &Agreed, program: &str, component: &str) -> Result<Value> {
    let mut next = draft.clone();
    let hooks = Hooks {
        source: component.into(),
        program: Some(Program {
            language: PROGRAM_LANGUAGE.into(),
            source: program.into(),
        }),
        ..agreed.hooks.clone()
    };
    let mut permissions: Vec<String> = view::<Permissions>(draft).permissions;
    let mut needed = vec!["commerce.hooks"];
    if !hooks.records.is_empty() {
        needed.push("data.read");
    }
    for permission in needed {
        if !permissions.iter().any(|p| p == permission) {
            permissions.push(permission.into());
        }
    }
    let members = next
        .as_object_mut()
        .ok_or(bad("Current app definition required"))?;
    members.insert("commerceHooks".into(), json!(hooks));
    members.insert("capability".into(), json!(agreed.capability));
    members.insert("permissions".into(), json!(permissions));
    let given = members.get("name").cloned().unwrap_or_default();
    members.insert("name".into(), named(&given, &agreed.name));
    Ok(next)
}

/// Every name the merchant wrote stays. A language without one takes the name of the rule, so a shop with another main
/// language than the interface gets a complete proposal.
fn named(given: &Value, rule: &Text) -> Value {
    let written = |language: &str| {
        given[language]
            .as_str()
            .is_some_and(|name| !name.trim().is_empty())
    };
    let base = |language: &str| language.split('-').next().unwrap_or_default().to_owned();
    let mut names: Map<String, Value> = given
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(language, _)| written(language))
        .map(|(language, name)| (language.clone(), name.clone()))
        .collect();
    for (language, name) in rule {
        if !written(language) && !written(&base(language)) {
            names.insert(language.clone(), json!(name));
        }
    }
    Value::Object(names)
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Permissions {
    permissions: Vec<String>,
}

/// The examples as the author of the program reads them: carts and decisions without translations.
pub fn readable(agreed: &Agreed) -> Value {
    json!(agreed.capability.examples.iter().map(|e| json!({
        "id":e.id,"kind":e.hook,
        "cart":{"subtotal":e.snapshot.subtotal,
            "items":e.snapshot.items.iter().map(|i|json!({"id":i.id,"quantity":i.quantity,"priceMinor":i.price.minor})).collect::<Vec<_>>()},
        "stock":e.snapshot.products.iter().map(|p|(p.id.clone(),json!(p.stock))).collect::<Map<_,_>>(),
        "records":e.snapshot.records.iter().map(|r|json!({"entity":r.entity,"id":r.id,"fields":r.fields})).collect::<Vec<_>>(),
        "input":e.context,
        "expected":{"adjustment":e.expected.adjustment.minor,"accepted":e.expected.accepted,"reasonCode":e.expected.reason_code}
    })).collect::<Vec<_>>())
}

/// Record fields a program of this draft can read, by entity.
pub fn records(draft: &Draft) -> Value {
    json!(
        draft
            .entities
            .iter()
            .map(|e| json!({"entity":e.name,"fields":e.fields.iter()
        .filter(|f| READABLE.contains(&f.kind.as_str()) && !f.translatable)
        .map(|f| json!({"name":f.name,"kind":f.kind,"required":f.required})).collect::<Vec<_>>()}))
            .collect::<Vec<_>>()
    )
}

/// The definition with every omitted default spelled out, as a stored version carries it.
fn stated(definition: &Value) -> Judged {
    match serde_json::from_value::<Manifest>(definition.clone()) {
        Ok(manifest) => view(&json!(manifest)),
        Err(_) => view(definition),
    }
}

/// What an example decides, as one comparable text. A label may be translated without changing it, and an editor writes
/// the number 5.0 as 5.
pub fn decided(example: &Value) -> String {
    fn plain(value: &Value) -> Value {
        match value {
            Value::Object(members) => members
                .iter()
                .map(|(name, member)| (name.clone(), plain(member)))
                .collect(),
            Value::Array(members) => members.iter().map(plain).collect(),
            Value::Number(number) => number
                .as_f64()
                .filter(|n| {
                    number.is_f64() && n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0
                })
                .map_or_else(|| value.clone(), |n| json!(n as i64)),
            _ => value.clone(),
        }
    }
    let mut plain = plain(example);
    if let Some(members) = plain.as_object_mut() {
        members.remove("label");
    }
    plain.to_string()
}

/// Whether a version changes code and an example its parent froze. New examples may come with the code.
pub fn rewrites_examples(before: &Value, after: &Value) -> bool {
    let (before, after) = (stated(before), stated(after));
    let code = |m: &Judged| {
        json!([
            m.commerce_hooks.get("source"),
            m.commerce_hooks.get("program"),
            m.configuration.get("wasmSource"),
            m.price_rules
                .iter()
                .map(|r| r.get("source"))
                .collect::<Vec<_>>(),
        ])
    };
    let examples = |m: &Judged| -> BTreeSet<String> {
        [
            m.capability.get("examples"),
            m.configuration
                .get("inputs")
                .and_then(|v| v.get("examples")),
        ]
        .into_iter()
        .chain(m.price_rules.iter().map(|r| r.get("examples")))
        .flatten()
        .filter_map(Value::as_array)
        .flatten()
        .map(decided)
        .collect()
    };
    code(&before) != code(&after) && !examples(&before).is_subset(&examples(&after))
}
/// The members of a definition an author of code is judged by.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Judged {
    commerce_hooks: Map<String, Value>,
    configuration: Map<String, Value>,
    capability: Map<String, Value>,
    price_rules: Vec<Map<String, Value>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(id: &str, at: &str, minor: i64, accepted: bool, adjustment: i64) -> Value {
        json!({"at":at,"cart":{"customerGroup":"","deliveryCostMinor":490,"salesChannel":"default","taxStatus":"gross",
                "lines":[{"id":"mug","quantity":2,"stock":9,"unitPriceMinor":minor}]},
            "derivation":"2 x","expected":{"accepted":accepted,"adjustmentMinor":adjustment,"reasonCode":"tier"},
            "id":id,"label":{"en-GB":id}})
    }
    /// The same goods value spread over two articles.
    fn split(mut case: Value) -> Value {
        let line = case["cart"]["lines"][0].clone();
        case["cart"]["lines"] = json!([
            {"id":"mug","quantity":1,"stock":9,"unitPriceMinor":line["unitPriceMinor"]},
            {"id":"plate","quantity":1,"stock":9,"unitPriceMinor":line["unitPriceMinor"]}]);
        case
    }
    /// The same case with another delivery cost.
    fn delivered(mut case: Value, minor: i64) -> Value {
        case["cart"]["deliveryCostMinor"] = json!(minor);
        case
    }
    fn answer(cases: Vec<Value>) -> Value {
        json!({"asked":[{"condition":"from 100 EUR","decidedBy":"goods_value"}],"assumptions":[],"examples":cases,"intent":{"en-GB":"Ten percent"},"name":{"en-GB":"Tier"},"summary":{"en-GB":"Tier"}})
    }

    #[test]
    fn a_contract_answer_becomes_frozen_examples_with_derived_totals() {
        let found = agreed(
            &answer(vec![
                case("applies", "discount", 6000, true, 1200),
                split(case("larger", "discount", 7000, true, 1400)),
                case("too_small", "discount", 1000, true, 0),
                case("free", "shipping", 6000, true, -490),
                delivered(case("free_express", "shipping", 6000, true, -1290), 1290),
            ]),
            "EUR",
            2,
        )
        .unwrap();
        assert_eq!(found.hooks.hooks, ["discount", "shipping"]);
        let first = &found.capability.examples[0];
        assert_eq!(first.snapshot.subtotal.minor, 12_000);
        assert_eq!(first.context["shippingCosts"]["totalPrice"], json!(4.9));
        assert_eq!(first.expected.adjustment.minor, 1200);
        assert_eq!(major(1900, 0), json!(1900));
    }

    #[test]
    fn a_condition_without_a_fact_is_named() {
        let mut wanted = answer(vec![]);
        assert!(undecidable(&wanted).is_empty());
        wanted["asked"] = json!([{"condition":"from 100 EUR","decidedBy":"goods_value"},
            {"condition":"only on Mondays","decidedBy":"unknown_at_checkout"},{"condition":"for everyone","decidedBy":"no_restriction"}]);
        assert_eq!(undecidable(&wanted), ["only on Mondays"]);
        let schema = contract_schema(&["en-GB".into()], &Draft::default());
        let facts = schema
            .pointer("/properties/asked/items/properties/decidedBy/enum")
            .unwrap();
        assert!(!facts.as_array().unwrap().contains(&json!(RECORD)));
    }

    #[test]
    fn a_contract_never_expects_what_checkout_refuses() {
        for (cases, reason) in [
            (
                vec![
                    case("a", "discount", 100, true, -10),
                    case("b", "discount", 100, true, 0),
                ],
                "positive amount",
            ),
            (
                vec![
                    case("a", "discount", 100, true, 201),
                    case("b", "discount", 100, true, 0),
                ],
                "goods value 200",
            ),
            (
                vec![
                    case("a", "shipping", 100, true, -491),
                    case("b", "shipping", 100, true, 0),
                ],
                "negative",
            ),
            (
                vec![
                    case("a", "validation", 100, true, 5),
                    case("b", "validation", 100, true, 0),
                ],
                "no amount",
            ),
            (
                vec![
                    case("a", "price", 100, false, 5),
                    case("b", "price", 100, true, 0),
                ],
                "refused cart",
            ),
            (
                vec![
                    case("a", "price", 100, true, 5),
                    case("b", "price", 100, true, 5),
                ],
                "leaves alone",
            ),
            (
                vec![
                    case("a", "discount", 100, true, 5),
                    case("b", "discount", 90, true, 0),
                ],
                "different goods values",
            ),
            (
                vec![
                    case("a", "discount", 100, true, 5),
                    case("b", "discount", 200, true, 10),
                    case("c", "discount", 90, true, 0),
                ],
                "one article only",
            ),
            (
                vec![
                    case("a", "shipping", 100, true, -490),
                    case("b", "shipping", 900, true, -490),
                    case("c", "shipping", 90, true, 0),
                ],
                "different delivery costs",
            ),
        ] {
            let Err(error) = agreed(&answer(cases), "EUR", 2) else {
                panic!("{reason} was accepted")
            };
            assert!(error.1.contains(reason), "{}", error.1);
        }
    }

    #[test]
    fn a_package_gains_the_rule_and_keeps_everything_else() {
        let found = agreed(
            &answer(vec![
                case("applies", "discount", 6000, true, 1200),
                split(case("larger", "discount", 7000, true, 1400)),
                case("too_small", "discount", 1000, true, 0),
            ]),
            "EUR",
            2,
        )
        .unwrap();
        let draft =
            json!({"id":"shop","name":{"en-GB":"Mine"},"permissions":["data.read"],"entities":[]});
        let next = package(&draft, &found, "program", "(component)").unwrap();
        assert_eq!(next["name"], draft["name"]);
        assert_eq!(next["permissions"], json!(["data.read", "commerce.hooks"]));
        assert_eq!(next["commerceHooks"]["program"]["source"], "program");
        assert_eq!(next["commerceHooks"]["source"], "(component)");
        let unnamed = package(&json!({"name":{"en-GB":" "}}), &found, "p", "c").unwrap();
        assert_eq!(unnamed["name"]["en-GB"], "Tier");
        // A name in one language stays; the main language of the shop gets the name of the rule.
        let german = package(&json!({"name":{"de":"Staffel"}}), &found, "p", "c").unwrap();
        assert_eq!(german["name"], json!({"de":"Staffel","en-GB":"Tier"}));
        let again: Draft = view(&next);
        let kept = kept(&again, Text::new(), Value::Null).unwrap();
        assert_eq!(json!(kept.capability), next["capability"]);
        assert!(super::kept(&Draft::default(), Text::new(), Value::Null).is_err());
    }

    #[test]
    fn code_and_a_frozen_example_never_change_together() {
        assert_eq!(
            decided(&json!({"id":"a","label":{"en":"A"},"cost":[5.0,1.5]})),
            decided(&json!({"id":"a","label":{"en":"B"},"cost":[5,1.5]}))
        );
        assert_ne!(decided(&json!({"cost":5.0})), decided(&json!({"cost":6})));
        let version = |source: &str, expected: i64, more: bool| {
            let mut examples = vec![json!({"id":"a","label":{"en":"A"},"expected":expected})];
            if more {
                examples.push(json!({"id":"b","expected":1}));
            }
            json!({"commerceHooks":{"source":source},"capability":{"examples":examples}})
        };
        assert!(rewrites_examples(
            &version("x", 1, false),
            &version("y", 2, false)
        ));
        assert!(!rewrites_examples(
            &version("x", 1, false),
            &version("x", 2, false)
        ));
        assert!(!rewrites_examples(
            &version("x", 1, false),
            &version("y", 1, true)
        ));
        assert!(rewrites_examples(
            &version("x", 1, true),
            &version("y", 1, false)
        ));
        let mut labelled = version("y", 1, false);
        labelled["capability"]["examples"][0]["label"] = json!({"en":"A","de":"A"});
        assert!(!rewrites_examples(&version("x", 1, false), &labelled));
        assert!(!rewrites_examples(&json!({}), &version("y", 1, false)));
        let rule = |source: &str, expected: i64| json!({"priceRules":[{"source":source,"examples":[{"id":"a","expected":expected}]}]});
        assert!(rewrites_examples(&rule("x", 1), &rule("y", 2)));
        let form = |source: &str, fee: i64| json!({"configuration":{"wasmSource":source,"inputs":{"examples":[{"id":"a","expectedFeeMinor":fee}]}}});
        assert!(rewrites_examples(&form("x", 1), &form("y", 2)));
        assert!(!rewrites_examples(&form("x", 1), &form("y", 1)));
    }

    #[test]
    fn a_default_that_is_spelled_out_changes_no_example() {
        let package = |source: &str, input: Value| {
            json!({"id":"tiers","version":"1.0.0","coreApi":"1","runtime":"declarative","name":{"en":"Tiers"},
                "permissions":["commerce.prices"],"priceRules":[{"name":"linear","version":"1.0.0","label":{"en":"Linear"},
                    "source":source,"examples":[{"id":"ten","label":{"en":"Ten"},"input":input,
                        "expected":{"accepted":true,"totalMinor":1000,"taxMinor":0,"reasonCode":"ok"}}]}]})
        };
        let short = json!({"selectionKey":"seat","unitMinor":100,"quantity":10,"currency":"EUR"});
        let mut full = short.clone();
        full["usageUnits"] = json!(0);
        full["taxBps"] = json!(0);
        assert!(!rewrites_examples(
            &package("x", full.clone()),
            &package("y", short.clone())
        ));
        full["taxBps"] = json!(700);
        assert!(rewrites_examples(&package("x", full), &package("y", short)));
    }

    #[test]
    fn the_program_run_has_no_place_for_an_example() {
        let schema = program_schema();
        assert_eq!(schema["required"], json!(["approach", "program"]));
        assert_eq!(schema["additionalProperties"], false);
        let contract = contract_schema(&["en-GB".into()], &Draft::default());
        assert!(
            contract
                .pointer("/properties/examples/items/properties/cart/properties/records")
                .is_none()
        );
        assert!(!contract.to_string().contains("program"));
    }
}
