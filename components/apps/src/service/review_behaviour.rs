//! The behaviour review: every frozen example observed in the bounded component, and a trial installation of exactly
//! this build into the live shop with one sample record per entity. The trial is always rolled back.
use crate::domain::generation_hook::decided;
use crate::domain::release_review::{Conclusion, Finding, Role};
use crate::domain::sample_records;
use crate::ports::Platform;
use crate::service::{example_runs, hook_builds};
use crate::store::developer_reviews::{self, Reviewed};
use crate::store::{locks, managed_data, package_install, records};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Acquire;
use std::collections::BTreeSet;
use veyndo_app_model::business_capability::Example;
use veyndo_app_model::manifest::Manifest;
use veyndo_core::Result;
use veyndo_core::document::{lenient, view};

/// The id of the sample record; it exists only inside the rolled-back transaction.
const SAMPLE: &str = "review-sample";

/// The frozen examples of another version, by id.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Earlier {
    #[serde(deserialize_with = "lenient")]
    capability: EarlierCapability,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct EarlierCapability {
    #[serde(deserialize_with = "lenient")]
    examples: Vec<Value>,
}

/// Hooks no example runs, and examples that changed since the version this one descends from.
fn coverage(m: &Manifest, earlier: Option<&Value>) -> Vec<Finding> {
    let examples: &[Example] = m.capability.as_ref().map_or(&[], |c| &c.examples);
    let mut findings: Vec<_> = m
        .commerce_hooks
        .iter()
        .flat_map(|c| &c.hooks)
        .filter(|hook| !examples.iter().any(|e| e.hook == **hook))
        .map(|hook| Finding::blocking("hook_without_example", hook.clone(), ""))
        .collect();
    if m.configuration.as_ref().is_some_and(|c| {
        c.inputs
            .as_ref()
            .is_none_or(|inputs| inputs.examples.is_empty())
    }) {
        findings.push(Finding::blocking(
            "configuration_without_example",
            m.id.clone(),
            "",
        ));
    }
    if let Some(earlier) = earlier {
        let now: BTreeSet<_> = examples.iter().map(|e| decided(&json!(e))).collect();
        let changed = view::<Earlier>(earlier)
            .capability
            .examples
            .iter()
            .filter(|example| {
                serde_json::from_value::<Example>((*example).clone())
                    .is_ok_and(|e| !now.contains(&decided(&json!(e))))
            })
            .count();
        if changed > 0 {
            findings.push(Finding::note(
                "examples_changed",
                m.id.clone(),
                changed.to_string(),
            ));
        }
    }
    findings
}

/// What the trial installation showed.
#[derive(Default)]
struct Trial {
    findings: Vec<Finding>,
    saved: Vec<String>,
    refused: Option<String>,
}

/// Installs the build into the live shop as the release would, saves and reads one record per entity, and takes
/// everything back. Short limits keep the shop free while it runs.
async fn trial(a: &Platform, t: &str, m: &Manifest, main: &str) -> Result<Trial> {
    let mut seen = Trial::default();
    let mut tx = a.db.begin_privileged().await?;
    locks::review_timeouts(&mut tx).await?;
    let installed =
        package_install::install_tx(a.rules, a.commerce, &mut tx, t, m.clone(), None).await;
    if let Err(refused) = installed {
        // A busy shop says nothing about the build; the run is repeated instead of failed.
        if refused.0.is_server_error() {
            return Err(refused);
        }
        seen.findings.push(Finding::blocking(
            "installation_refused",
            m.id.clone(),
            refused.1.clone(),
        ));
        seen.refused = Some(refused.1);
        tx.rollback().await?;
        return Ok(seen);
    }
    let writes = m.permissions.iter().any(|p| p == "data.write");
    for entity in m.entities.iter().filter(|_| writes) {
        let sample = match sample_records::fields(entity, main) {
            Ok(fields) => json!({"id": SAMPLE, "fields": fields}),
            Err(reason) => {
                seen.findings.push(Finding::note(
                    "record_not_sampled",
                    entity.name.clone(),
                    reason,
                ));
                continue;
            }
        };
        // Each record in its own savepoint, so that one refusal does not hide the next.
        let mut step = tx.begin().await?;
        let saved = async {
            managed_data::save_tx(a.rules, &mut step, t, m, entity, &sample).await?;
            locks::constraints_immediate(&mut step).await?;
            records::get(&mut step, t, &m.id, &entity.name, SAMPLE, false).await
        }
        .await;
        step.rollback().await?;
        match saved {
            Ok(Some(_)) => seen.saved.push(entity.name.clone()),
            Ok(None) => {
                seen.findings
                    .push(Finding::blocking("record_lost", entity.name.clone(), ""))
            }
            Err(refused) if refused.0.is_server_error() => return Err(refused),
            Err(refused) => seen.findings.push(Finding::blocking(
                "record_refused",
                entity.name.clone(),
                refused.1,
            )),
        }
    }
    tx.rollback().await?;
    Ok(seen)
}

/// Observes the build; nothing of the run stays in the shop.
pub async fn run(
    a: &Platform,
    t: &str,
    b: &Reviewed,
    m: &Manifest,
    main: &str,
) -> Result<Conclusion> {
    let mut findings = vec![];
    let bench = match example_runs::run(&json!({"manifest": b.manifest})).await {
        Ok(report) => {
            findings.extend(
                report
                    .examples
                    .iter()
                    .filter(|case| !case.passed)
                    .map(|case| {
                        Finding::blocking(
                            "example_failed",
                            case.id.clone(),
                            case.error.clone().unwrap_or_default(),
                        )
                    }),
            );
            json!(report)
        }
        Err(refused) => {
            findings.push(Finding::blocking(
                "examples_unrunnable",
                m.id.clone(),
                refused.1.clone(),
            ));
            json!({"error": refused.1})
        }
    };
    let mut tx = a.db.begin().await?;
    let proven = hook_builds::admit(&mut tx, t, m.commerce_hooks.as_ref()).await;
    let earlier = match &b.parent_digest {
        Some(digest) => developer_reviews::build_with_digest(&mut tx, t, digest)
            .await?
            .map(|build| build.manifest),
        None => None,
    };
    tx.commit().await?;
    findings.extend(coverage(m, earlier.as_ref()));
    let program = match (&m.commerce_hooks, proven) {
        (None, _) => "none",
        (Some(_), Err(refused)) => {
            findings.push(Finding::blocking(
                "component_unproven",
                m.id.clone(),
                refused.1,
            ));
            "unproven"
        }
        (Some(hooks), Ok(())) if hooks.program.is_none() => {
            findings.push(Finding::note("component_without_program", m.id.clone(), ""));
            "component text only"
        }
        _ => "built from the shown program",
    };
    if m.runtime == "service" && !m.actions.is_empty() {
        findings.push(Finding::note("service_not_observed", m.id.clone(), ""));
    }
    let trial = trial(a, t, m, main).await?;
    findings.extend(trial.findings);
    Ok(Conclusion::rules(
        Role::Behaviour,
        findings,
        json!({"bench": bench, "component": program, "trialInstallation": {
            "rolledBack": true, "refused": trial.refused, "savedRecords": trial.saved}}),
    ))
}

#[cfg(test)]
mod tests {
    use super::coverage;
    use serde_json::{Value, json};
    use veyndo_app_model::manifest::Manifest;

    fn package() -> Value {
        serde_json::from_str(include_str!(
            "../../../../extensions/apps/snapshot-pricing/manifest.json"
        ))
        .unwrap()
    }
    fn rules(m: &Value, earlier: Option<&Value>) -> Vec<String> {
        let m: Manifest = serde_json::from_value(m.clone()).unwrap();
        coverage(&m, earlier).into_iter().map(|f| f.rule).collect()
    }

    #[test]
    fn every_hook_needs_an_example_and_changed_examples_are_named() {
        let whole = package();
        assert!(rules(&whole, Some(&whole)).is_empty());
        let mut without = whole.clone();
        without["capability"]["examples"]
            .as_array_mut()
            .unwrap()
            .retain(|e| e["hook"] != "shipping");
        assert_eq!(rules(&without, None), ["hook_without_example"]);
        assert_eq!(
            rules(&without, Some(&whole)),
            ["hook_without_example", "examples_changed"]
        );
        let mut other = whole.clone();
        other["capability"]["examples"][1]["expected"]["adjustment"]["minor"] = json!(101);
        assert_eq!(rules(&other, Some(&whole)), ["examples_changed"]);
        // An editor that writes a whole number without its decimal point changed nothing.
        let mut earlier = whole.clone();
        earlier["capability"]["examples"][0]["context"] =
            json!({"shippingCosts":{"totalPrice":5.0}});
        let mut sent = whole.clone();
        sent["capability"]["examples"][0]["context"] = json!({"shippingCosts":{"totalPrice":5}});
        assert!(rules(&sent, Some(&earlier)).is_empty());
    }
}
