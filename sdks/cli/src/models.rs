//! Modular business-model CLI commands built directly on the generated Rust SDK (`veyndo model …`).
use crate::Run;
use crate::failure::{Exit, Failure, Outcome};
use crate::output::{self, column};
use clap::Subcommand;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use veyndo_sdk::RequestOptions;
use veyndo_sdk::tools::{CommerceTasksPlanInput, CommerceToolsDiscoverInput};

/// `veyndo model …`
#[derive(Subcommand, Debug)]
pub enum ModelCommand {
    /// Compile and inspect deterministic TaskSpecs for any business-model profile & surface channel
    Plan {
        /// Business-model profile ID (e.g. physical-goods, combined-messdienst, marketplace)
        profile: String,
        /// Target surface channel (`agent`, `storefront`, `admin`, `embed`)
        #[arg(default_value = "storefront")]
        channel: String,
    },
    /// Discover goal-relevant permitted native operations without loading full schema payloads
    Discover {
        /// Keyword filter (e.g. `orders`, `entitlement`, `metering`, `splits`)
        #[arg(default_value = "")]
        query: String,
        #[arg(long)]
        profile: Option<String>,
        #[arg(long)]
        channel: Option<String>,
        #[arg(long)]
        task: Option<String>,
        #[arg(long)]
        state: Option<String>,
        #[arg(long)]
        include_schema: bool,
    },
    /// Compile a JSON/YAML-derived model bundle definition file via native `commerce.models.compile`
    Compile {
        /// Path to a JSON model compilation request (`{rootId, versionReq, definitions}`)
        file: PathBuf,
    },
    /// Prepare a builder input using the active project's installed task bindings.
    Design { profile: String, brand: String },
    /// Upload a controlled design or an independently built HTML/source/manifest JSON file.
    Preview { file: PathBuf },
    /// Fetch current release diff, immutable artifact digest and preview URL.
    Review { revision: String },
    /// Approve exactly the reviewed JSON as the current personal operator.
    Approve { review: PathBuf },
    /// Deploy the approved bytes with an atomic generation check.
    #[command(alias = "publish")]
    Release { approval: PathBuf },
    /// Re-select a previous deployment using a fresh review and approval.
    Rollback { approval: PathBuf },
    /// Sign a portable model. Optional explicit digest includes the live artifact and source.
    Export {
        profile: String,
        #[arg(long)]
        artifact_digest: Option<String>,
        #[arg(long)]
        revoke_agent_key: Vec<String>,
    },
    /// Verify a signed handover and install its definitions and private preview.
    Import { file: PathBuf },
    /// Show release readiness. Supply both pins to fail unless this exact release is verified.
    ReleaseStatus {
        /// Expected full build commit, supplied by the CI checkout.
        #[arg(long, requires = "expect_project")]
        expect_commit: Option<String>,
        /// Expected project digest from the verified project lock.
        #[arg(long, requires = "expect_commit")]
        expect_project: Option<String>,
    },
}

/// Dispatch `veyndo model …` subcommands via the generated `veyndo-sdk` client.
pub async fn run_command(run: &Run, cmd: ModelCommand) -> Outcome {
    let client = run.context.client()?;
    let body = |value| RequestOptions {
        body: Some(value),
        ..Default::default()
    };
    let studio = client.studio();
    let result = match cmd {
        ModelCommand::Design { profile, brand } => {
            let input = json!({"profileId":profile, "brandName":brand});
            studio
                .post_merchant_commerce_design_plan(body(input))
                .await?
        }
        ModelCommand::Preview { file } => {
            studio
                .post_merchant_commerce_design_preview(payload(&file)?)
                .await?
        }
        ModelCommand::Review { revision } => {
            studio
                .get_merchant_commerce_design_review_by_revision(
                    &revision,
                    RequestOptions::default(),
                )
                .await?
        }
        ModelCommand::Approve { review } => {
            studio
                .post_merchant_commerce_design_approve(payload(&review)?)
                .await?
        }
        ModelCommand::Release { approval } => {
            studio
                .post_merchant_commerce_design_publish(payload(&approval)?)
                .await?
        }
        ModelCommand::Rollback { approval } => {
            studio
                .post_merchant_commerce_design_rollback(payload(&approval)?)
                .await?
        }
        ModelCommand::Export {
            profile,
            artifact_digest,
            revoke_agent_key,
        } => {
            let input = json!({"profileId":profile, "artifactDigest":artifact_digest, "revokeAgentKeys":revoke_agent_key});
            studio
                .post_merchant_commerce_handover_export(body(input))
                .await?
        }
        ModelCommand::Import { file } => {
            studio
                .post_merchant_commerce_handover_import(payload(&file)?)
                .await?
        }
        ModelCommand::Plan { profile, channel } => {
            let result = client
                .mcp()
                .call(&CommerceTasksPlanInput {
                    profile_id: profile,
                    channel,
                    extra: Default::default(),
                })
                .await?;
            let val = json!(result);
            output::rows(
                run.format,
                &val,
                val["tasks"].as_array().map_or(&[], Vec::as_slice),
                &[
                    column("TASK", &["/id"]),
                    column("CAPABILITY", &["/capability"]),
                    column("GOAL", &["/goal"]),
                    column("STATE", &["/state"]),
                ],
            );
            return Ok(());
        }
        ModelCommand::Discover {
            query,
            profile,
            channel,
            task,
            state,
            include_schema,
        } => {
            let result = client
                .mcp()
                .call(&CommerceToolsDiscoverInput {
                    q: (!query.is_empty()).then_some(query),
                    profile_id: profile,
                    channel,
                    task_id: task,
                    state,
                    include_schema: include_schema.then_some(true),
                })
                .await?;
            let val = json!(result);
            output::rows(
                run.format,
                &val,
                val["tools"].as_array().map_or(&[], Vec::as_slice),
                &[
                    column("TOOL", &["/name"]),
                    column("DESCRIPTION", &["/description"]),
                ],
            );
            return Ok(());
        }
        ModelCommand::Compile { file } => {
            let val = client
                .orders()
                .post_merchant_commerce_models_compile(payload(&file)?)
                .await?;
            if run.json() {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&val)
                        .map_err(|e| Failure::invalid(e.to_string()))?
                );
            } else {
                println!("{}", val["digest"].as_str().unwrap_or("compiled"));
            }
            return Ok(());
        }
        ModelCommand::ReleaseStatus {
            expect_commit,
            expect_project,
        } => {
            return release_status(run, expect_commit.as_deref(), expect_project.as_deref()).await;
        }
    };
    output::json(&result);
    Ok(())
}

fn payload(file: &Path) -> Outcome<RequestOptions> {
    let raw = std::fs::read(file)
        .map_err(|e| Failure::invalid(format!("Cannot read {}: {e}", file.display())))?;
    let body = serde_json::from_slice(&raw)
        .map_err(|e| Failure::invalid(format!("Invalid JSON in {}: {e}", file.display())))?;
    Ok(RequestOptions {
        body: Some(body),
        ..Default::default()
    })
}

fn check_release(release: &Value, commit: &str, project: &str) -> Outcome {
    if release["commit"] != commit || release["projectDigest"] != project {
        return Err(Failure::new(
            Exit::Conflict,
            "The active build or project differs from the expected release",
        ));
    }
    if release["status"] != "Verified" || !release["reasons"].as_array().is_some_and(Vec::is_empty)
    {
        return Err(Failure::new(
            Exit::Findings,
            "Release verification is incomplete",
        ));
    }
    Ok(())
}

async fn release_status(run: &Run, commit: Option<&str>, project: Option<&str>) -> Outcome {
    let expected = match (commit, project) {
        (None, None) => None,
        (Some(c), Some(p))
            if c.len() == 40
                && p.len() == 64
                && c.bytes().chain(p.bytes()).all(|b| b.is_ascii_hexdigit()) =>
        {
            Some((c, p))
        }
        _ => {
            return Err(Failure::invalid(
                "Expected both a 40-digit commit and a 64-digit project digest",
            ));
        }
    };
    let value = run
        .context
        .client()?
        .orders()
        .get_merchant_commerce_release_status(RequestOptions::default())
        .await?;
    let release = &value["release"];
    if run.json() {
        output::json(&value);
    } else {
        println!(
            "templates={} operations={} modules={}",
            value["templatesCount"], value["operationsCount"], value["modulesCount"]
        );
        for key in ["status", "commit", "projectDigest", "reasons"] {
            println!("{key}={}", output::cell(release.get(key)));
        }
    }
    if let Some((c, p)) = expected {
        check_release(release, c, p)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_requires_both_pins_and_a_positive_verdict_without_blockers() {
        let c = "b".repeat(40);
        let p = "c".repeat(64);
        let mut report = json!({"status":"Verified","reasons":[],"commit":c,"projectDigest":p});
        check_release(&report, &c, &p).unwrap();
        for (commit, project) in [("other", p.as_str()), (c.as_str(), "other")] {
            assert_eq!(
                check_release(&report, commit, project).unwrap_err().exit,
                Exit::Conflict
            );
        }
        for (status, reasons) in [
            ("Unverified", json!([])),
            ("Verified", json!(["expired"])),
            ("Verified", Value::Null),
        ] {
            report["status"] = json!(status);
            report["reasons"] = reasons;
            assert_eq!(
                check_release(&report, &c, &p).unwrap_err().exit,
                Exit::Findings
            );
        }
    }
}
