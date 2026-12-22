//! Frozen configuration cases use the same field validation and bounded guest as real cart configuration.
use crate::domain::configuration_inputs;
use crate::service::configuration_runtime as runtime;
use std::sync::Arc;
use veyndo_app_model::configuration::{Contract, Example};
use veyndo_apps::sandbox::Sandbox;
use veyndo_core::{Error, Result};

/// The fee the module gave for one case. A refused input has no fee and names the reason.
pub struct Observation {
    pub id: String,
    /// Place of the case in the definition.
    pub pointer: String,
    /// `None` expects a refusal.
    pub expected: Option<i64>,
    pub observed: Option<i64>,
    pub error: Option<String>,
}

impl Observation {
    /// Whether the module did what the case expects.
    pub fn passed(&self) -> bool {
        self.observed == self.expected
    }
}

async fn observe(c: &Contract, guest: &Arc<Sandbox>, index: usize, case: &Example) -> Observation {
    let answer = match configuration_inputs::arguments(c, &case.fields) {
        Ok(_) => {
            runtime::configured_contribution(
                guest.clone(),
                c,
                case.material_fee_minor,
                &case.fields,
            )
            .await
        }
        Err(refused) => Err(refused),
    };
    let (observed, error) = match answer {
        Ok(fee) => (Some(fee), None),
        Err(refused) => (None, Some(refused.1.chars().take(500).collect())),
    };
    Observation {
        id: case.id.clone(),
        pointer: format!("/configuration/inputs/examples/{index}"),
        expected: case.expected_fee_minor,
        observed,
        error,
    }
}

/// Runs every case for its author; a wrong expectation is only reported.
pub async fn run(c: &Contract) -> Result<Vec<Observation>> {
    let Some(inputs) = &c.inputs else {
        return Ok(vec![]);
    };
    let guest = runtime::prepare(c).await?;
    let mut cases = Vec::with_capacity(inputs.examples.len());
    for (index, case) in inputs.examples.iter().enumerate() {
        cases.push(observe(c, &guest, index, case).await);
    }
    Ok(cases)
}

/// The gate before a package is stored or installed: every case must give its recorded result.
pub async fn verify(c: &Contract) -> Result<()> {
    match run(c).await?.into_iter().find(|case| !case.passed()) {
        None => Ok(()),
        Some(wrong) => Err(Error::validation(
            &format!("{}/expectedFeeMinor", wrong.pointer),
            format!(
                "Configuration example {} does not match its frozen expected result",
                wrong.id
            ),
        )),
    }
}
#[cfg(test)]
mod tests {
    use super::verify;
    use veyndo_app_model::manifest::Manifest;
    #[tokio::test]
    async fn configuration_examples_fence_real_guest_changes_and_rejections() {
        let m: Manifest = serde_json::from_str(include_str!(
            "../../../../extensions/apps/furniture-configurator/manifest.json"
        ))
        .unwrap();
        let c = m.configuration.unwrap();
        verify(&c).await.unwrap();
        let mut changed = c.clone();
        changed.wasm_source = changed
            .wasm_source
            .replace("i64.const 4800", "i64.const 5800");
        assert_eq!(
            verify(&changed).await.unwrap_err().problem()["pointer"],
            "/configuration/inputs/examples/1/expectedFeeMinor"
        );
        let mut wrong = c;
        wrong.inputs.as_mut().unwrap().examples[0].expected_fee_minor = Some(1);
        assert!(verify(&wrong).await.is_err());
    }
}
