//! Runs the price rules a package brings: the same bounded kernel component that later prices a line answers every
//! frozen example first. Registration for a shop is the host's part, see `CommerceInstall::settle`.
use serde_json::json;
use veyndo_app_model::manifest::Manifest;
use veyndo_app_model::price_rules::{PriceDecision, PriceInput, PriceRule};
use veyndo_core::{Error, Result, bad};
use veyndo_kernel::traits::{PolicyError, ValuationPort};
use veyndo_kernel::valuation::ValuationInput;
use veyndo_kernel::wasm::{WasmResourceBudget, WasmValuationPort};

/// Prefix of every rule name an app registers; no other rule of a shop uses it.
pub const PREFIX: &str = "app.";
/// What the kernel puts in front of the reason a rule refused with.
const REFUSED: &str = "wasm policy rejected: ";

/// The name a rule is registered under. It carries the app, so two apps never share one.
pub fn registered_name(app: &str, rule: &PriceRule) -> String {
    format!("{PREFIX}{app}.{}", rule.name)
}

/// One example of a rule with the observed answer.
pub struct Case {
    pub rule: String,
    pub id: String,
    pub pointer: String,
    pub expected: PriceDecision,
    pub observed: Option<PriceDecision>,
    pub error: Option<String>,
}
impl Case {
    pub fn passed(&self) -> bool {
        self.observed.as_ref() == Some(&self.expected)
    }
}

/// A compiled rule that answers inputs like the kernel does.
pub struct Compiled(WasmValuationPort);
impl Compiled {
    pub fn new(app: &str, rule: &PriceRule) -> Result<Self> {
        WasmValuationPort::from_wat(
            &registered_name(app, rule),
            &rule.version,
            &rule.source,
            WasmResourceBudget::default(),
        )
        .map(Compiled)
        .map_err(|PolicyError(reason)| bad(reason))
    }

    /// The digest the kernel registers this component under.
    pub fn digest(&self) -> &str {
        &self.0.port_id().digest
    }

    /// The decision for one input, or why the component gave none.
    pub fn decide(&self, input: &PriceInput) -> std::result::Result<PriceDecision, String> {
        let input: ValuationInput = serde_json::from_value(json!({
            "selectionKey": input.selection_key, "unitMinor": input.unit_minor, "quantity": input.quantity,
            "usageUnits": input.usage_units, "taxBps": input.tax_bps, "currency": input.currency,
        }))
        .map_err(|e| e.to_string())?;
        match self.0.evaluate(input) {
            Ok(output) => Ok(PriceDecision {
                accepted: true,
                total_minor: output.total_minor,
                tax_minor: output.tax_minor,
                reason_code: output.reason_code,
            }),
            Err(PolicyError(reason)) => match reason.strip_prefix(REFUSED) {
                Some(code) => Ok(PriceDecision {
                    accepted: false,
                    total_minor: 0,
                    tax_minor: 0,
                    reason_code: code.to_owned(),
                }),
                None => Err(reason),
            },
        }
    }
}

fn observe(m: &Manifest) -> Result<Vec<Case>> {
    let mut cases = vec![];
    for (index, rule) in m.price_rules.iter().enumerate() {
        let compiled = Compiled::new(&m.id, rule)
            .map_err(|e| Error::validation(&format!("/priceRules/{index}/source"), e.1))?;
        for (at, example) in rule.examples.iter().enumerate() {
            let answer = compiled.decide(&example.input);
            cases.push(Case {
                rule: rule.name.clone(),
                id: example.id.clone(),
                pointer: format!("/priceRules/{index}/examples/{at}"),
                expected: example.expected.clone(),
                error: answer.as_ref().err().cloned(),
                observed: answer.ok(),
            });
        }
    }
    Ok(cases)
}

/// Runs every example of every rule of a package.
pub async fn run(m: &Manifest) -> Result<Vec<Case>> {
    if m.price_rules.is_empty() {
        return Ok(vec![]);
    }
    let m = m.clone();
    tokio::task::spawn_blocking(move || observe(&m))
        .await
        .map_err(|_| bad("Price rule verification worker failed"))?
}

/// The gate before a package is stored or installed: every example has to give its expected decision.
pub async fn verify(m: &Manifest) -> Result<()> {
    let Some(wrong) = run(m).await?.into_iter().find(|case| !case.passed()) else {
        return Ok(());
    };
    Err(Error::validation(
        &format!("{}/expected", wrong.pointer),
        match wrong.error {
            Some(error) => format!("Price example {} got no decision: {error}", wrong.id),
            None => format!(
                "Price example {} does not match its expected total; review the example or the rule",
                wrong.id
            ),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::{registered_name, run, verify};
    use serde_json::{Value, json};
    use veyndo_app_model::manifest::Manifest;
    use veyndo_kernel::wasm::LINEAR_EVALUATOR_WAT;

    fn package(change: impl FnOnce(&mut Value)) -> Manifest {
        let mut raw = json!({"id":"tiers","version":"1.0.0","coreApi":"1","runtime":"declarative","name":{"en":"Tiers"},
            "permissions":["commerce.prices"],"priceRules":[{"name":"linear","version":"1.0.0","label":{"en":"Linear"},
                "source":LINEAR_EVALUATOR_WAT,"examples":[{"id":"ten","label":{"en":"Ten"},
                    "input":{"selectionKey":"seat","unitMinor":100,"quantity":10,"taxBps":1900,"currency":"EUR"},
                    "expected":{"accepted":true,"totalMinor":1190,"taxMinor":190,"reasonCode":"ok"}}]}]});
        change(&mut raw);
        serde_json::from_value(raw).unwrap()
    }

    #[tokio::test]
    async fn a_rule_is_measured_with_the_component_that_prices_later() {
        let sound = package(|_| ());
        assert_eq!(
            registered_name(&sound.id, &sound.price_rules[0]),
            "app.tiers.linear"
        );
        verify(&sound).await.unwrap();
        let wrong = package(|m| {
            m["priceRules"][0]["examples"][0]["expected"]["totalMinor"] = json!(1191);
        });
        let observed = run(&wrong).await.unwrap();
        assert_eq!(observed[0].observed.as_ref().unwrap().total_minor, 1190);
        let error = verify(&wrong).await.unwrap_err();
        assert_eq!(
            error.problem()["pointer"],
            "/priceRules/0/examples/0/expected"
        );
        let broken = package(|m| m["priceRules"][0]["source"] = json!("(component"));
        assert_eq!(
            verify(&broken).await.unwrap_err().problem()["pointer"],
            "/priceRules/0/source"
        );
    }
}
