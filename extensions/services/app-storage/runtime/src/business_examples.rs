//! Frozen commerce decisions execute the real bounded guest; no model predictions or second pricing engine.
use crate::{component_runtime as wit, sandbox::Sandbox};
use veyndo_app_model::{
    Error, Result,
    business_capability::{Contract, Example, Expected},
    business_snapshot::Amount,
};
/// What the component answered for one frozen case, next to what its author expects.
pub struct Observation {
    pub id: String,
    /// Place of the case in the definition.
    pub pointer: String,
    pub expected: Expected,
    pub observed: Option<Expected>,
    /// Why there is no answer.
    pub error: Option<String>,
    pub passed: bool,
}
/// Runs one case; a trap or an exhausted budget is an observation, not a failure of the run.
fn observe(index: usize, example: &Example, guest: &Sandbox) -> Observation {
    let kind = match example.hook.as_str() {
        "price" => wit::Kind::Price,
        "shipping" => wit::Kind::Shipping,
        "discount" => wit::Kind::Discount,
        _ => wit::Kind::Validation,
    };
    let answer = guest
        .evaluate(
            crate::business_snapshot::snapshot(&example.snapshot),
            kind,
            &example.context.to_string(),
        )
        .map(|out| Expected {
            adjustment: Amount {
                minor: out.adjustment.minor,
                currency: out.adjustment.currency,
                scale: out.adjustment.scale,
            },
            accepted: out.accepted,
            reason_code: out.reason_code,
        });
    let (observed, error) = match answer {
        Ok(value) => (Some(value), None),
        Err(reason) => (None, Some(reason.chars().take(500).collect())),
    };
    Observation {
        id: example.id.clone(),
        pointer: format!("/capability/examples/{index}"),
        passed: observed.as_ref() == Some(&example.expected),
        expected: example.expected.clone(),
        observed,
        error,
    }
}
fn observations<'a>(
    contract: Option<&'a Contract>,
    guest: &'a Sandbox,
) -> impl Iterator<Item = Observation> + 'a {
    contract
        .into_iter()
        .flat_map(|c| &c.examples)
        .enumerate()
        .map(move |(index, example)| observe(index, example, guest))
}
/// Runs every case for its author; nothing is stored and a wrong expectation is only reported.
pub fn run(contract: Option<&Contract>, guest: &Sandbox) -> Vec<Observation> {
    observations(contract, guest).collect()
}
/// The gate before a package is stored or installed: the first case without its expected decision refuses it.
pub fn verify(contract: Option<&Contract>, guest: &Sandbox) -> Result<()> {
    let Some(wrong) = observations(contract, guest).find(|case| !case.passed) else {
        return Ok(());
    };
    let message = if wrong.observed.is_none() {
        format!(
            "Business example {} could not execute within the component contract",
            wrong.id
        )
    } else {
        format!(
            "Business example {} does not match its expected decision; review the example or component",
            wrong.id
        )
    };
    Err(Error::validation(
        &format!("{}/expected", wrong.pointer),
        message,
    ))
}
