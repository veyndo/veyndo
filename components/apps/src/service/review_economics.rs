//! The economics review: runs the price logic of a build with carts the author did not choose, derived from its own
//! examples, and checks every decision against what checkout, tax and currency allow.
use crate::domain::generation_hook::major;
use crate::domain::release_review::{Conclusion, Finding, Role};
use crate::domain::review_rules::{price_problem, refused_decision};
use crate::service::configuration_runtime::prepare_source;
use crate::service::{configuration_examples, price_rules};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_app_model::business_capability::{Contract, Example, Expected};
use veyndo_app_model::business_snapshot::{Amount, Frozen, Item};
use veyndo_app_model::manifest::Manifest;
use veyndo_app_model::price_rules::{PriceInput, PriceRule};
use veyndo_apps::business_examples;
use veyndo_apps::sandbox::Sandbox;
use veyndo_core::document::{lenient, view};
use veyndo_core::{Result, bad};
use veyndo_pricing::decimal::Decimal;

/// Examples of one hook that carts are derived from.
const BASES: usize = 3;
/// Decisions kept as evidence.
const SHOWN: usize = 40;

/// The delivery cost a context names, in major units.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Context {
    #[serde(deserialize_with = "lenient")]
    shipping_costs: Shipping,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Shipping {
    #[serde(deserialize_with = "lenient")]
    total_price: Option<Decimal>,
}

fn delivery_minor(context: &Value, scale: u8) -> i64 {
    view::<Context>(context)
        .shipping_costs
        .total_price
        .and_then(|cost| cost.ratio().rounded(scale).ok())
        .map_or(0, |cost| cost.minor())
}

/// One derived cart with what it tests.
struct Probe {
    name: String,
    cart: Frozen,
    context: Value,
}

/// The same cart in another currency; the numbers stay, their meaning changes.
fn in_currency(cart: &Frozen, currency: &str, scale: u8) -> Frozen {
    let amount = |a: &Amount| Amount {
        minor: a.minor,
        currency: currency.into(),
        scale,
    };
    let mut cart = cart.clone();
    cart.subtotal = amount(&cart.subtotal);
    for item in &mut cart.items {
        item.price = amount(&item.price);
    }
    for product in &mut cart.products {
        product.price = amount(&product.price);
    }
    cart
}
/// The cart with these items and the subtotal they add up to.
fn with_items(cart: &Frozen, items: Vec<Item>) -> Frozen {
    let total = items
        .iter()
        .map(|i| i.price.minor.saturating_mul(i64::from(i.quantity)))
        .fold(0, i64::saturating_add);
    Frozen {
        subtotal: Amount {
            minor: total,
            ..cart.subtotal.clone()
        },
        items,
        ..cart.clone()
    }
}

/// Carts of the shapes a shop really sees, from one example of the author.
fn probes(example: &Example) -> Vec<Probe> {
    let base = &example.snapshot;
    let first = base.items.first().cloned().unwrap_or(Item {
        id: "review-item".into(),
        quantity: 1,
        price: Amount {
            minor: 1999,
            ..base.subtotal.clone()
        },
    });
    let many = (0..40)
        .map(|n| Item {
            id: format!("review-item-{n}"),
            quantity: n % 7 + 1,
            price: Amount {
                minor: 100 + i64::from(n) * 37,
                ..base.subtotal.clone()
            },
        })
        .collect();
    let single = |minor: i64, quantity: u32| {
        with_items(
            base,
            vec![Item {
                quantity,
                price: Amount {
                    minor,
                    ..base.subtotal.clone()
                },
                ..first.clone()
            }],
        )
    };
    let context = |change: &dyn Fn(&mut serde_json::Map<String, Value>)| {
        let mut context = example.context.clone();
        if let Some(fields) = context.as_object_mut() {
            change(fields);
        }
        context
    };
    // The delivery cost keeps its number of minor units, like every price of the cart.
    let charged = delivery_minor(&example.context, base.subtotal.scale);
    let delivery = |scale: u8| {
        move |c: &mut serde_json::Map<String, Value>| {
            c.insert(
                "shippingCosts".into(),
                json!({"totalPrice": major(charged, scale)}),
            );
        }
    };
    let same = &|_: &mut serde_json::Map<String, Value>| ();
    let probe = |name: &str, cart: Frozen, context: Value| Probe {
        name: format!("{}:{name}", example.id),
        cart,
        context,
    };
    vec![
        probe("empty_cart", with_items(base, vec![]), context(same)),
        probe("one_minor_unit", single(1, 1), context(same)),
        probe("three_minor_units", single(1, 3), context(same)),
        probe("large_quantity", single(1999, 5_000), context(same)),
        probe("large_value", single(900_000_000, 1), context(same)),
        probe("many_items", with_items(base, many), context(same)),
        probe(
            "no_decimals",
            in_currency(base, "JPY", 0),
            context(&delivery(0)),
        ),
        probe(
            "three_decimals",
            in_currency(base, "KWD", 3),
            context(&delivery(3)),
        ),
        probe(
            "net_prices",
            base.clone(),
            context(&|c| {
                c.insert("taxStatus".into(), json!("net"));
            }),
        ),
        probe(
            "free_delivery",
            base.clone(),
            context(&|c| {
                c.insert("shippingCosts".into(), json!({"totalPrice": 0}));
            }),
        ),
    ]
}

/// Runs the derived carts through the component and names what checkout would refuse.
fn hooks(contract: &Contract, guest: &Sandbox) -> (Vec<Finding>, Vec<Value>, usize) {
    let mut findings = vec![];
    let mut shown = vec![];
    let mut taken = BTreeMap::<&str, usize>::new();
    let mut total = 0;
    for example in &contract.examples {
        let used = taken.entry(example.hook.as_str()).or_default();
        *used += 1;
        if *used > BASES {
            continue;
        }
        for probe in probes(example) {
            total += 1;
            let neutral = Expected {
                adjustment: probe.cart.subtotal.clone(),
                accepted: true,
                reason_code: String::new(),
            };
            let run = Contract {
                examples: vec![Example {
                    snapshot: probe.cart.clone(),
                    context: probe.context.clone(),
                    expected: neutral,
                    ..example.clone()
                }],
                ..contract.clone()
            };
            let Some(case) = business_examples::run(Some(&run), guest).pop() else {
                continue;
            };
            let scale = probe.cart.subtotal.scale;
            let problem = match &case.observed {
                None => Some(("decision_missing", case.error.clone().unwrap_or_default())),
                Some(got) => refused_decision(
                    &example.hook,
                    &probe.cart,
                    delivery_minor(&probe.context, scale),
                    got,
                )
                .map(|why| ("decision_refused", why.to_owned())),
            };
            if shown.len() < SHOWN || problem.is_some() {
                shown.push(json!({"hook": example.hook, "cart": probe.name, "goodsMinor": probe.cart.subtotal.minor,
                    "currency": probe.cart.subtotal.currency, "decision": case.observed, "error": case.error}));
            }
            if let Some((rule, detail)) = problem {
                findings.push(Finding::blocking(
                    rule,
                    format!("{} {}", example.hook, probe.name),
                    detail,
                ));
            }
        }
    }
    (findings, shown, total)
}

/// Runs a price rule over units, quantities, tax rates and currencies.
fn rule(app: &str, rule: &PriceRule) -> Result<(Vec<Finding>, Vec<Value>, usize)> {
    let compiled = price_rules::Compiled::new(app, rule)?;
    let key = rule
        .examples
        .first()
        .map_or("review", |e| e.input.selection_key.as_str());
    let (mut findings, mut shown, mut total) = (vec![], vec![], 0);
    for currency in ["EUR", "JPY", "KWD"] {
        for unit_minor in [0, 1, 1999, 100_000, 9_000_000_000_000_000] {
            for quantity in [1, 10, 999] {
                for tax_bps in [0, 700, 1900] {
                    total += 1;
                    let input = PriceInput {
                        selection_key: key.into(),
                        unit_minor,
                        quantity,
                        usage_units: 0,
                        tax_bps,
                        currency: currency.into(),
                    };
                    let answer = compiled.decide(&input);
                    let problem = match &answer {
                        // Refusing an amount beyond every limit is right; trapping at a normal one is not.
                        Err(error) if unit_minor < 1_000_000_000 => {
                            Some(("decision_missing", error.clone()))
                        }
                        Err(_) => None,
                        Ok(got) => price_problem(&input, got)
                            .map(|why| ("decision_refused", why.to_owned())),
                    };
                    let subject = format!(
                        "{} {quantity} x {unit_minor} {currency} {tax_bps}",
                        rule.name
                    );
                    if shown.len() < SHOWN || problem.is_some() {
                        shown.push(json!({"rule": rule.name, "input": input, "decision": answer.as_ref().ok(), "error": answer.as_ref().err()}));
                    }
                    if let Some((name, detail)) = problem {
                        findings.push(Finding::blocking(name, subject, detail));
                    }
                }
            }
        }
    }
    Ok((findings, shown, total))
}

/// Judges the money logic of a build; a build without any is out of scope and says what was looked for.
pub async fn run(m: &Manifest) -> Result<Conclusion> {
    let looked = json!({"commerceHooks": m.commerce_hooks.is_some(), "priceRules": m.price_rules.len(),
        "configuration": m.configuration.is_some(), "paymentProvider": m.payment_provider.is_some()});
    if m.commerce_hooks.is_none()
        && m.price_rules.is_empty()
        && m.configuration.is_none()
        && m.payment_provider.is_none()
    {
        return Ok(Conclusion::not_applicable(
            Role::Economics,
            json!({"lookedFor": looked}),
        ));
    }
    let (mut findings, mut shown, mut total) = (vec![], vec![], 0);
    if let (Some(contract), Some(capability)) = (&m.commerce_hooks, &m.capability) {
        let guest = prepare_source(contract.source.clone()).await?;
        let capability = capability.clone();
        let (found, seen, count) = tokio::task::spawn_blocking(move || hooks(&capability, &guest))
            .await
            .map_err(|_| bad("Economics review worker failed"))?;
        findings.extend(found);
        shown.extend(seen);
        total += count;
    }
    for one in &m.price_rules {
        let (app, one) = (m.id.clone(), one.clone());
        let (found, seen, count) = tokio::task::spawn_blocking(move || rule(&app, &one))
            .await
            .map_err(|_| bad("Economics review worker failed"))??;
        findings.extend(found);
        shown.extend(seen);
        total += count;
    }
    if let Some(configuration) = &m.configuration {
        for case in configuration_examples::run(configuration).await? {
            total += 1;
            if case.observed.is_some_and(|fee| fee < 0) {
                findings.push(Finding::blocking("decision_refused", case.id, "negative"));
            }
        }
    }
    if let Some(provider) = &m.payment_provider {
        // Capture, refund and settlement run through the payment ledger of the platform; the provider only acts.
        findings.push(Finding::note(
            "payment_through_ledger",
            m.id.clone(),
            provider
                .methods
                .iter()
                .map(|method| method.id.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        ));
    }
    Ok(Conclusion::rules(
        Role::Economics,
        findings,
        json!({"lookedFor": looked, "decisions": total, "shown": shown}),
    ))
}

#[cfg(test)]
mod tests {
    use super::{probes, run};
    use serde_json::{Value, json};
    use veyndo_app_model::manifest::Manifest;

    fn package() -> Value {
        serde_json::from_str(include_str!(
            "../../../../extensions/apps/snapshot-pricing/manifest.json"
        ))
        .unwrap()
    }

    #[tokio::test]
    async fn derived_carts_find_what_the_examples_of_the_author_miss() {
        let sound: Manifest = serde_json::from_value(package()).unwrap();
        let passed = run(&sound).await.unwrap();
        assert_eq!(passed.outcome(), "passed", "{:?}", passed.findings);
        assert!(passed.evidence["decisions"].as_i64().unwrap() >= 40);
        // One percent becomes two hundred percent: a discount above the goods value.
        let source = package()["commerceHooks"]["source"]
            .as_str()
            .unwrap()
            .replace("i64.const 100 i64.div_s", "i64.const 2 i64.mul");
        let mut wrong = package();
        wrong["commerceHooks"]["source"] = json!(source);
        let failed = run(&serde_json::from_value(wrong).unwrap()).await.unwrap();
        assert_eq!(failed.outcome(), "failed");
        assert!(failed.findings.iter().any(|f| f.detail == "above_goods"));
    }

    #[test]
    fn a_cart_in_another_currency_has_a_delivery_cost_of_that_currency() {
        let package: Manifest = serde_json::from_value(package()).unwrap();
        let mut example = package.capability.unwrap().examples.remove(0);
        example.context["shippingCosts"] = json!({"totalPrice": 4.9});
        let seen: Vec<_> = probes(&example)
            .into_iter()
            .filter(|p| p.name.ends_with("decimals"))
            .map(|p| p.context["shippingCosts"]["totalPrice"].clone())
            .collect();
        assert_eq!(seen, [json!(490), json!(0.49)]);
    }

    #[tokio::test]
    async fn an_app_without_money_logic_is_out_of_scope() {
        let plain: Manifest =
            serde_json::from_value(json!({"id":"notes","version":"1.0.0","coreApi":"1",
            "runtime":"declarative","name":{"en":"Notes"},"permissions":[]}))
            .unwrap();
        let seen = run(&plain).await.unwrap();
        assert_eq!(seen.outcome(), "not_applicable");
        assert_eq!(seen.evidence["lookedFor"]["commerceHooks"], false);
    }
}
