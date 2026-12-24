//! The test bench of an app author: runs the frozen examples of a draft in the real bounded guests and reports
//! what each one answered. It uses the same runs as the gate before saving and installing, and stores nothing.
use crate::domain::app_generation::default_actions;
use crate::domain::build_admission;
use crate::service::configuration_examples;
use crate::service::configuration_runtime::prepare_source;
use crate::service::price_rules;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;
use veyndo_app_model::business_capability::Expected;
use veyndo_app_model::manifest::Manifest;
use veyndo_app_model::price_rules::PriceDecision;
use veyndo_apps::business_examples;
use veyndo_apps::sandbox::Sandbox;
use veyndo_core::document::view;
use veyndo_core::{Error, Result, StatusCode, bad, process_config};

/// A bench request: the draft exactly as the editor holds it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Bench {
    manifest: Value,
}

/// The decision a commerce hook or price rule gave, or the fee a configuration gave; a refused configuration has none.
#[derive(Serialize)]
#[serde(untagged)]
enum Answer {
    Decision(Expected),
    Price(PriceDecision),
    Fee(Option<i64>),
}

/// One example with what its author expects and what the component answered.
#[derive(Serialize)]
pub struct Case {
    kind: &'static str,
    pub id: String,
    pointer: String,
    expected: Answer,
    observed: Option<Answer>,
    pub error: Option<String>,
    pub passed: bool,
}

/// All examples of a draft.
#[derive(Serialize)]
pub struct Report {
    pub examples: Vec<Case>,
    pub passed: bool,
}
impl Report {
    /// What an author learns from a failed run: every wrong example with both decisions.
    pub fn failures(&self) -> Vec<Value> {
        self.examples
            .iter()
            .filter(|case| !case.passed)
            .map(|case| {
                json!({"example":case.id,"expected":case.expected,"observed":case.observed,"error":case.error})
            })
            .collect()
    }
}

/// Names the source that does not compile instead of the first example that needs it.
fn at(pointer: &'static str) -> impl Fn(Error) -> Error {
    move |error| {
        if error.0 == StatusCode::BAD_REQUEST {
            Error::validation(pointer, error.1)
        } else {
            error
        }
    }
}

/// The compiled commerce hook component of a draft. It is compiled before the admission of the whole draft, so a
/// mistake in the source is reported with its line instead of as an invalid contract.
async fn hook_component(source: String) -> Result<Arc<Sandbox>> {
    let guest = prepare_source(source).await?;
    tokio::task::spawn_blocking(move || guest.validate_component_abi().map(|()| guest))
        .await
        .map_err(|_| bad("Component verification worker failed"))?
        .map_err(bad)
}

/// Runs every example of the draft. The draft passes the same admission as a saved version first.
pub async fn run(request: &Value) -> Result<Report> {
    let mut manifest = view::<Bench>(request).manifest;
    if manifest.to_string().len() > 65536 {
        return Err(bad("App exceeds 64 KiB"));
    }
    default_actions(&mut manifest, &[])?;
    let m: Manifest = serde_json::from_value(manifest).map_err(|e| bad(e.to_string()))?;
    let hooks = match &m.commerce_hooks {
        Some(hooks) => Some(
            hook_component(hooks.source.clone())
                .await
                .map_err(at("/commerceHooks/source"))?,
        ),
        None => None,
    };
    build_admission::validate(&m, &process_config::get().publishers)?;
    let mut examples = vec![];
    if let Some(guest) = hooks {
        let capability = m.capability.clone();
        let cases = tokio::task::spawn_blocking(move || {
            business_examples::run(capability.as_ref(), &guest)
        })
        .await
        .map_err(|_| bad("Component verification worker failed"))?;
        examples.extend(cases.into_iter().map(|case| Case {
            kind: "commerce",
            id: case.id,
            pointer: case.pointer,
            expected: Answer::Decision(case.expected),
            observed: case.observed.map(Answer::Decision),
            error: case.error,
            passed: case.passed,
        }));
    }
    if let Some(configuration) = &m.configuration {
        let cases = configuration_examples::run(configuration)
            .await
            .map_err(at("/configuration/wasmSource"))?;
        examples.extend(cases.into_iter().map(|case| Case {
            kind: "configuration",
            passed: case.passed(),
            id: case.id,
            pointer: case.pointer,
            expected: Answer::Fee(case.expected),
            observed: Some(Answer::Fee(case.observed)),
            error: case.error,
        }));
    }
    examples.extend(price_rules::run(&m).await?.into_iter().map(|case| Case {
        kind: "price",
        passed: case.passed(),
        id: format!("{}.{}", case.rule, case.id),
        pointer: case.pointer,
        expected: Answer::Price(case.expected),
        observed: case.observed.map(Answer::Price),
        error: case.error,
    }));
    let passed = examples.iter().all(|case| case.passed);
    Ok(Report { examples, passed })
}
