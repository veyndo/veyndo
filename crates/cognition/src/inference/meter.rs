//! What a piece of work spent on models: the answered calls and the token counts their providers reported.
//! It is a record beside the budget, which reserves before a call and never depends on this count.
use super::Output;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::future::Future;
use std::sync::{Arc, Mutex};
use veyndo_core::document::{lenient, view};

/// Answered model calls and their reported tokens. A provider that reports none adds none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Cost {
    pub model_calls: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    /// The models that answered.
    pub models: BTreeSet<String>,
}
/// The token counts of the provider protocols in use.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Reported {
    #[serde(deserialize_with = "lenient", alias = "prompt_tokens")]
    input_tokens: u64,
    #[serde(deserialize_with = "lenient", alias = "completion_tokens")]
    output_tokens: u64,
}
impl Cost {
    /// Adds one answered call.
    pub fn add(&mut self, model: &str, usage: &Value) {
        let reported: Reported = view(usage);
        self.model_calls += 1;
        self.input_tokens = self.input_tokens.saturating_add(reported.input_tokens);
        self.output_tokens = self.output_tokens.saturating_add(reported.output_tokens);
        self.models.insert(model.to_owned());
    }
    /// Adds the cost of another piece of the same work.
    pub fn join(&mut self, other: &Self) {
        self.model_calls += other.model_calls;
        self.input_tokens = self.input_tokens.saturating_add(other.input_tokens);
        self.output_tokens = self.output_tokens.saturating_add(other.output_tokens);
        self.models.extend(other.models.iter().cloned());
    }
}

tokio::task_local! { static METER: Arc<Mutex<Cost>>; }

/// Runs work and returns what it spent on models, whatever its outcome.
pub async fn metered<F: Future>(work: F) -> (F::Output, Cost) {
    let meter = Arc::new(Mutex::new(Cost::default()));
    let result = METER.scope(meter.clone(), Box::pin(work)).await;
    let cost = meter.lock().map(|c| c.clone()).unwrap_or_default();
    (result, cost)
}
/// What the current work has spent so far; nothing outside metered work.
pub fn spent() -> Cost {
    METER
        .try_with(|m| m.lock().map(|c| c.clone()).unwrap_or_default())
        .unwrap_or_default()
}
/// Counts one answered call of the current work.
pub(super) fn record(model: &str, usage: &Value) {
    let _ = METER.try_with(|m| {
        if let Ok(mut cost) = m.lock() {
            cost.add(model, usage);
        }
    });
}
/// Counts a call an earlier part of the same work already paid for and saved.
pub fn replayed(output: &Output) {
    record(&output.model, &output.usage);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn work_knows_what_it_spent_even_when_it_fails() {
        let (result, cost) = metered(async {
            record("a", &json!({"input_tokens":10,"output_tokens":4}));
            record("a", &json!({"prompt_tokens":5,"completion_tokens":1}));
            record("b", &json!({"output_tokens":null}));
            assert_eq!(spent().model_calls, 3);
            Err::<(), _>("rejected")
        })
        .await;
        assert!(result.is_err());
        assert_eq!(
            json!(cost),
            json!({"modelCalls":3,"inputTokens":15,"outputTokens":5,"models":["a","b"]})
        );
        // Outside metered work nothing is counted and nothing fails.
        record("a", &json!({"output_tokens":9}));
        assert_eq!(spent(), Cost::default());
        let mut sum = cost.clone();
        sum.join(&cost);
        assert_eq!((sum.model_calls, sum.output_tokens), (6, 10));
    }
}
