//! One model call of App Studio: it holds an inference slot of this process and of the cluster only while the model
//! answers, and every call counts against the daily AI quota of the shop.
use crate::foundation::App;
use crate::performance::cluster_lease::Lease;
use serde_json::Value;
use veyndo_cognition::inference::{Choice, Output};
use veyndo_core::admission::reserve_ai_attempt;
use veyndo_core::{Error, Result, StatusCode};

pub(super) async fn ask(
    a: &App,
    t: &str,
    choice: &Choice,
    system: &str,
    question: &str,
    schema: &Value,
) -> Result<Output> {
    let _slot = a.models.slots.clone().try_acquire_owned().map_err(|_| {
        Error(
            StatusCode::TOO_MANY_REQUESTS,
            "Inference capacity busy".into(),
        )
    })?;
    let _cluster = Lease::acquire(a, t, "model", 2).await?;
    reserve_ai_attempt(a, t).await?;
    a.models
        .inference
        .structured(Some(choice), system, question, schema)
        .await
        .map_err(Error::from)
}
