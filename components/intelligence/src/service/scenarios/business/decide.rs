//! How a simulated role comes to a decision: by the fixed rules of the run, or by a model that chooses one of the options the role has.
use super::super::super::run_journal as checkpoint;
use super::plan::Plan;
use super::run::Step;
use crate::domain::actors::roles::Role;
use crate::domain::actors::rules::Choice;
use crate::domain::actors::world::Move;
use crate::ports::AgentHost;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;
use veyndo_cognition::inference::{self, Output};
use veyndo_core::admission::reserve_ai_attempt;
use veyndo_core::document::{lenient, view};
use veyndo_core::model_contract::validate_native;
use veyndo_core::{RequestContext, Result, StatusCode};

const PROMPT: &str =
    include_str!("../../../../../../crates/cognition/prompts/business-actor.v1.txt");
/// The longest a run waits for one answer of a model.
const PATIENCE: Duration = Duration::from_secs(190);
/// How many past steps a model sees.
const MEMORY: usize = 12;

/// The registered version of the prompt, for the report.
pub fn evidence() -> Value {
    veyndo_cognition::prompts::evidence(PROMPT)
}

/// How a step was decided.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Decision {
    /// `rules`, `model` or `check`.
    pub by: String,
    /// The provider of the model.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub provider: Value,
    /// The model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Why the model chose it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl Decision {
    fn by(name: &str) -> Self {
        Self {
            by: name.into(),
            ..Self::default()
        }
    }

    /// Decided by the fixed rules.
    pub fn rules() -> Self {
        Self::by("rules")
    }

    /// Decided by the run itself, to check the rights of a role.
    pub fn check() -> Self {
        Self::by("check")
    }
}

/// What a model answered.
pub enum Decided {
    /// One of the options.
    Move(Choice, Decision),
    /// To do nothing.
    Nothing(Decision),
    /// Something that is not possible.
    Invalid(Decision),
    /// The shop's AI budget is used up.
    OutOfBudget,
    /// The run's time ended before the answer.
    OutOfTime,
}

/// The question to the model.
pub struct Asked<'a> {
    /// The run.
    pub plan: &'a Plan,
    /// Who decides.
    pub role: Role,
    /// What the role can do.
    pub moves: &'a [Move],
    /// What happened so far.
    pub steps: &'a [Step],
    /// The model the merchant chose.
    pub choice: Option<inference::Choice>,
    /// The time the run has left.
    pub patience: Duration,
}

/// Lets the model of the run decide. Every call counts against the shop's daily AI budget.
pub async fn by_model<H: AgentHost>(
    host: &H,
    h: &RequestContext,
    t: &str,
    asked: Asked<'_>,
) -> Result<Decided> {
    match reserve_ai_attempt(host.models().core, t).await {
        Err(error) if error.0 == StatusCode::TOO_MANY_REQUESTS => return Ok(Decided::OutOfBudget),
        reserved => reserved?,
    }
    let schema = schema(asked.moves);
    let prompt = question(&asked).to_string();
    let answer = tokio::time::timeout(
        asked.patience.min(PATIENCE),
        Box::pin(checkpoint::model(
            host,
            h,
            asked.choice.as_ref(),
            PROMPT,
            &prompt,
            &schema,
            false,
        )),
    )
    .await;
    let Ok(answer) = answer else {
        return Ok(Decided::OutOfTime);
    };
    Ok(chosen(answer?, asked.moves, &schema))
}

fn option(position: usize) -> String {
    format!("option-{}", position + 1)
}

fn schema(moves: &[Move]) -> Value {
    let mut options: Vec<String> = (0..moves.len()).map(option).collect();
    options.push("wait".into());
    json!({"type":"object","additionalProperties":false,"required":["option","amount","reason"],"properties":{
        "option":{"type":"string","enum":options},"amount":{"type":["integer","null"]},"reason":{"type":"string","maxLength":400}}})
}

/// Names and results only: neither IDs nor credentials nor the shop's other records reach the model.
fn question(asked: &Asked<'_>) -> Value {
    let options: Vec<Value> = asked
        .moves
        .iter()
        .enumerate()
        .map(|(position, step)| json!({"id":option(position),"operation":step.operation,"target":step.target,"amount":step.amount}))
        .collect();
    let recent: Vec<Value> = asked
        .steps
        .iter()
        .skip(asked.steps.len().saturating_sub(MEMORY))
        .map(|step| json!({"role":step.role,"operation":step.operation,"input":step.input,"result":step.result}))
        .collect();
    json!({"role":asked.role,"business":asked.plan.business,"goal":asked.plan.instruction,"currency":asked.plan.currency,
        "step":asked.steps.len() + 1,"stepLimit":asked.plan.step_limit,"recent":recent,"options":options})
}

/// The answer of a model.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Reply {
    #[serde(deserialize_with = "lenient")]
    option: String,
    #[serde(deserialize_with = "lenient")]
    amount: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    reason: Option<String>,
}

fn chosen(output: Output, moves: &[Move], schema: &Value) -> Decided {
    let reply: Reply = view(&output.value);
    let decision = Decision {
        provider: json!(output.provider),
        model: Some(output.model),
        reason: reply.reason.map(|text| text.chars().take(400).collect()),
        ..Decision::by("model")
    };
    if validate_native(schema, &output.value).is_err() {
        return Decided::Invalid(decision);
    }
    let picked = moves
        .iter()
        .enumerate()
        .find(|(position, _)| option(*position) == reply.option);
    match (picked, reply.amount) {
        (None, _) => Decided::Nothing(decision),
        (Some((_, step)), amount) => match (step.amount, amount) {
            (None, _) => Decided::Move(
                Choice {
                    step: step.clone(),
                    amount: None,
                },
                decision,
            ),
            (Some(range), Some(amount)) if range.admits(amount) => Decided::Move(
                Choice {
                    step: step.clone(),
                    amount: Some(amount),
                },
                decision,
            ),
            _ => Decided::Invalid(decision),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::actors::roles::Operation;
    use crate::domain::actors::world::{Amount, Unit};
    use veyndo_cognition::inference::Provider;

    fn moves() -> Vec<Move> {
        let range = Amount {
            unit: Unit::Minor,
            min: 2_000,
            max: 20_000,
            step: 500,
        };
        vec![
            Move::on(Operation::OrderShip, "order-1"),
            Move::with(Operation::RentalOpen, "order-1", range),
        ]
    }

    fn answer(value: Value) -> Decided {
        let output = Output {
            value,
            model: "m".into(),
            provider: Provider::Ollama,
            usage: Value::Null,
        };
        chosen(output, &moves(), &schema(&moves()))
    }

    #[test]
    fn a_model_gets_exactly_the_options_of_the_role() {
        let Decided::Move(choice, decision) =
            answer(json!({"option":"option-2","amount":2500,"reason":"Usual deposit"}))
        else {
            panic!("a listed option with an allowed amount is a move");
        };
        assert_eq!(
            (choice.step, choice.amount),
            (moves().remove(1), Some(2_500))
        );
        assert_eq!(decision.by, "model");
        assert_eq!(decision.reason.as_deref(), Some("Usual deposit"));
        assert!(matches!(
            answer(json!({"option":"wait","amount":null,"reason":""})),
            Decided::Nothing(_)
        ));
        for impossible in [
            json!({"option":"option-3","amount":null,"reason":""}),
            json!({"option":"merchant.product.save","amount":null,"reason":""}),
            json!({"option":"option-2","amount":null,"reason":""}),
            json!({"option":"option-2","amount":2100,"reason":""}),
            json!({"option":"option-2","amount":999_999,"reason":""}),
            json!("option-1"),
        ] {
            assert!(
                matches!(answer(impossible.clone()), Decided::Invalid(_)),
                "{impossible}"
            );
        }
    }

    #[test]
    fn the_prompt_is_registered() {
        assert_eq!(evidence()["registered"], true);
    }
}
