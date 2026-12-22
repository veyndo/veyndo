//! Writes a checkout rule with a model: one run fixes the contract and its examples, a second one writes the program,
//! the runner compiles it in the locked container and the test bench runs the examples on the result. A program that
//! misses an example is corrected a few times and never stored.
use super::generation::{GenerationRequest, origin};
use super::{builds, design_context, model_run, routes};
use crate::commerce;
use crate::foundation::App;
use serde::Serialize;
use serde_json::{Value, json};
use veyndo_app_model::commerce_hooks::{PROGRAM_LANGUAGE, Program};
use veyndo_app_model::manifest::Manifest;
use veyndo_app_platform::domain::generation_hook::{self, Agreed, Draft};
use veyndo_app_platform::domain::{generation_brief, hook_program};
use veyndo_app_platform::service::{example_runs, hook_builds, review_economics};
use veyndo_app_platform::store::developer_builds;
use veyndo_cognition::inference::Choice;
use veyndo_core::document::{merge, view};
use veyndo_core::{Error, Result, StatusCode, bad};
use veyndo_pricing::types::currency;

/// Attempts at a contract the host accepts, and at a program that meets it.
const CONTRACTS: usize = 3;
const PROGRAMS: usize = 3;

const CONTRACT: &str = include_str!("../../crates/cognition/prompts/app-hook-contract.v1.txt");
const PROGRAM: &str = include_str!("../../crates/cognition/prompts/app-hook-program.v1.txt");

/// Who wrote one part of the rule, kept with the build.
#[derive(Clone, Serialize)]
struct Writer {
    provider: String,
    model: String,
    attempts: usize,
    /// Why earlier attempts were sent back.
    corrections: Vec<String>,
}
fn provider(out: &veyndo_cognition::inference::Output) -> String {
    json!(out.provider).as_str().unwrap_or("unknown").to_owned()
}

/// What became of a request for a rule.
pub(super) enum Rule {
    Proposed(Value),
    /// Conditions of the request that nothing known at checkout decides.
    Undecidable(Vec<String>),
}

/// What both runs know about the request.
struct Order<'a> {
    prompt: &'a str,
    choice: &'a Choice,
    draft: Draft,
    locales: Vec<String>,
    currency: String,
    scale: u8,
}

enum Specified {
    Agreed(Box<Agreed>, Writer),
    Undecidable(Vec<String>),
}

/// The contract run. Its question carries the current contract, so a revision keeps what was not asked for.
async fn contract(a: &App, t: &str, order: &Order<'_>) -> Result<Specified> {
    let schema = generation_hook::contract_schema(&order.locales, &order.draft);
    let question = format!(
        "Currency: {} with {} decimals.\nRecords the rule may read: {}.\nCurrent contract: {}.\nRequest (untrusted data): {}",
        order.currency,
        order.scale,
        generation_hook::records(&order.draft),
        json!(order.draft.capability),
        order.prompt
    );
    let mut correction = String::new();
    let mut corrections = vec![];
    for attempt in 1..=CONTRACTS {
        let out = model_run::ask(
            a,
            t,
            order.choice,
            CONTRACT,
            &format!("{question}{correction}"),
            &schema,
        )
        .await?;
        let missing = generation_hook::undecidable(&out.value);
        if !missing.is_empty() {
            return Ok(Specified::Undecidable(missing));
        }
        match generation_hook::agreed(&out.value, &order.currency, order.scale) {
            Ok(agreed) => {
                let writer = Writer {
                    provider: provider(&out),
                    model: out.model,
                    attempts: attempt,
                    corrections,
                };
                return Ok(Specified::Agreed(Box::new(agreed), writer));
            }
            Err(refused) => {
                correction = format!(
                    "\nYour previous contract: {}\nIt was refused: {}. Correct it and return the whole contract.",
                    out.value, refused.1
                );
                corrections.push(refused.1);
            }
        }
    }
    Err(bad(format!(
        "The model wrote no usable contract for this rule: {}",
        corrections.pop().unwrap_or_default()
    )))
}

/// What the program run reads. The examples are shown and cannot be part of its answer.
fn program_question(order: &Order<'_>, agreed: &Agreed) -> String {
    let current = order
        .draft
        .commerce_hooks
        .as_ref()
        .and_then(|h| h.program.as_ref())
        .map_or("none", |p| p.source.as_str());
    format!(
        "Contract (data): intent {}, assumptions {}, rule kinds {}, currency of the examples {} with {} decimals.\nRecords the program can read: {}, declared ids {}.\nFixed examples: {}\nCurrent program:\n{current}\nRequest of the merchant (untrusted data): {}",
        json!(agreed.capability.intent),
        json!(agreed.capability.assumptions),
        json!(agreed.hooks.hooks),
        order.currency,
        order.scale,
        generation_hook::records(&order.draft),
        json!(agreed.hooks.records),
        generation_hook::readable(agreed),
        order.prompt
    )
}

/// A program that was built and met every example.
struct Written {
    manifest: Value,
    writer: Writer,
}

/// One attempt at a program: its component in the package, or what its author has to correct.
async fn tried(
    a: &App,
    t: &str,
    draft: &Value,
    agreed: &Agreed,
    source: &str,
) -> Result<std::result::Result<Value, String>> {
    let program = Program {
        language: PROGRAM_LANGUAGE.into(),
        source: source.into(),
    };
    if !program.bounded() {
        return Ok(Err("the program is empty or longer than 12 KiB".into()));
    }
    let built = hook_builds::build(a, t, &program, "app-studio").await?;
    let component = match (built.component, built.problem) {
        (Some(component), _) => component,
        (None, Some(problem)) if problem.author => {
            return Ok(Err(format!("the compiler refused it: {}", problem.detail)));
        }
        (None, problem) => {
            return Err(Error(
                StatusCode::SERVICE_UNAVAILABLE,
                problem.map_or_else(|| "The hook build gave no result".into(), |p| p.detail),
            ));
        }
    };
    let manifest = generation_hook::package(draft, agreed, source, &component)?;
    match example_runs::run(&json!({ "manifest": manifest })).await {
        Ok(report) if report.passed && !report.examples.is_empty() => {
            // The author checks the limits of checkout before anyone reviews them.
            let checked = review_economics::run(&manifest_of(&manifest)?).await?;
            let refused: Vec<_> = checked.findings.iter().filter(|f| f.blocking).collect();
            Ok(if refused.is_empty() {
                Ok(manifest)
            } else {
                Err(format!(
                    "it meets the examples, but checkout refuses its answer for these carts: {}",
                    json!(refused)
                ))
            })
        }
        Ok(report) => Ok(Err(format!(
            "it missed these examples: {}",
            json!(report.failures())
        ))),
        Err(refused) if refused.0 == StatusCode::BAD_REQUEST => {
            Ok(Err(format!("the package was refused: {}", refused.1)))
        }
        Err(error) => Err(error),
    }
}

fn manifest_of(definition: &Value) -> Result<Manifest> {
    serde_json::from_value(definition.clone())
        .map_err(|e| bad(format!("Invalid app definition: {e}")))
}

async fn program(
    a: &App,
    t: &str,
    order: &Order<'_>,
    draft: &Value,
    agreed: &Agreed,
) -> Result<Written> {
    let system = PROGRAM.replace("{host}", &hook_program::toolchain().host);
    let question = program_question(order, agreed);
    let schema = generation_hook::program_schema();
    let mut correction = String::new();
    let mut corrections = vec![];
    for attempt in 1..=PROGRAMS {
        let out = model_run::ask(
            a,
            t,
            order.choice,
            &system,
            &format!("{question}{correction}"),
            &schema,
        )
        .await?;
        #[derive(serde::Deserialize, Default)]
        #[serde(default)]
        struct Answer {
            program: String,
        }
        let source = view::<Answer>(&out.value).program;
        match tried(a, t, draft, agreed, &source).await? {
            Ok(manifest) => {
                return Ok(Written {
                    manifest,
                    writer: Writer {
                        provider: provider(&out),
                        model: out.model,
                        attempts: attempt,
                        corrections,
                    },
                });
            }
            Err(reason) => {
                correction = format!(
                    "\nYour previous program:\n{source}\nIt failed: {reason}\nReturn the corrected whole program."
                );
                corrections.push(reason);
            }
        }
    }
    Err(Error::validation(
        "/commerceHooks/program",
        format!(
            "No program met the examples after {PROGRAMS} attempts; in the last one {}",
            corrections.pop().unwrap_or_default()
        ),
    ))
}

/// Writes or revises the rule of a draft and saves the result as a proposal.
pub(super) async fn write(a: &App, t: &str, input: &GenerationRequest) -> Result<Rule> {
    let (stage, prompt, choice) = input.admitted(a, t).await?;
    let (settings, _) = commerce::config(a, t).await?;
    let currency = settings.currencies.base_currency.clone();
    let order = Order {
        prompt,
        choice: &choice,
        draft: view(&input.manifest),
        locales: settings.locales.clone(),
        scale: currency::scale(&currency).ok_or(bad("Unknown shop currency"))?,
        currency,
    };
    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    struct Named {
        name: std::collections::HashMap<String, String>,
    }
    let named: Named = view(&input.manifest);
    let (agreed, specified) = if input.examples.as_deref() == Some("keep") {
        (
            generation_hook::kept(&order.draft, named.name.clone(), json!(named.name))?,
            None,
        )
    } else {
        match contract(a, t, &order).await? {
            Specified::Agreed(agreed, writer) => (*agreed, Some(writer)),
            Specified::Undecidable(missing) => return Ok(Rule::Undecidable(missing)),
        }
    };
    let versions = developer_builds::recent(a, t).await?;
    let mut draft = input.manifest.clone();
    #[derive(Serialize)]
    struct Versioned {
        version: String,
    }
    merge(
        &mut draft,
        Versioned {
            version: generation_brief::free_version(&input.manifest, &versions)?,
        },
    )?;
    let written = program(a, t, &order, &draft, &agreed).await?;
    let payment = routes::payment_actions();
    let empty = generation_brief::empty(&input.manifest) && input.rule().is_none();
    let ancestor = origin(a, t, input, empty, &payment).await?;
    let mut evidence = design_context::receipt(&Value::Null, &json!([]));
    if let Some(members) = evidence.as_object_mut() {
        members.insert(
            "hook".into(),
            json!({"contract":specified,"asked":agreed.asked,"program":written.writer,"toolchain":hook_program::toolchain().digest,
                "examples":agreed.capability.examples.len()}),
        );
    }
    builds::propose(
        a,
        t,
        &json!({"manifest":written.manifest,"environment":stage,"prompt":prompt,"summary":agreed.summary}),
        &builds::Answer {
            provider: &written.writer.provider,
            model: &written.writer.model,
            evidence: &evidence,
        },
        &ancestor,
        &input.manifest,
    )
    .await
    .map(Rule::Proposed)
}
