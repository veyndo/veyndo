//! Modular business-model CLI commands built directly on the generated Rust SDK (`veyndo model …`).
use crate::Run;
use crate::failure::{Exit, Failure, Outcome};
use crate::output::{self, column};
use clap::Subcommand;
use serde_json::{Value, json};
use std::path::PathBuf;
use veyndo_sdk::tools::{CommerceTasksPlanInput, CommerceToolsDiscoverInput};
use veyndo_sdk::{Error, RequestOptions};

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
    },
    /// Compile a JSON/YAML-derived model bundle definition file via native `commerce.models.compile`
    Compile {
        /// Path to a JSON model compilation request (`{rootId, versionReq, definitions}`)
        file: PathBuf,
    },
    /// Show what the shop runs and whether its release evidence is verified, unverified or blocked
    ReleaseStatus,
}

/// Dispatch `veyndo model …` subcommands via the generated `veyndo-sdk` client.
pub async fn run_command(run: &Run, cmd: ModelCommand) -> Outcome {
    let client = run.context.client()?;
    match cmd {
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
            Ok(())
        }
        ModelCommand::Discover { query } => {
            let result = client
                .mcp()
                .call(&CommerceToolsDiscoverInput {
                    q: (!query.is_empty()).then_some(query),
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
            Ok(())
        }
        ModelCommand::Compile { file } => {
            let raw = std::fs::read_to_string(&file)
                .map_err(|e| Failure::invalid(format!("Cannot read {}: {e}", file.display())))?;
            let body: Value = serde_json::from_str(&raw).map_err(|e| {
                Failure::invalid(format!("Invalid JSON in {}: {e}", file.display()))
            })?;
            let val = json!(
                client
                    .host()
                    .post_merchant_commerce_models_compile(RequestOptions {
                        body: Some(body),
                        ..Default::default()
                    })
                    .await?
            );
            if run.json() {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&val)
                        .map_err(|e| Failure::invalid(e.to_string()))?
                );
            } else {
                println!("{}", val["digest"].as_str().unwrap_or("compiled"));
            }
            Ok(())
        }
        ModelCommand::ReleaseStatus => {
            let answer = client
                .host()
                .get_merchant_commerce_release_status(RequestOptions::default())
                .await;
            // Blocked evidence answers as a conflict and carries the same report.
            let (val, blocked) = match answer {
                Ok(val) => (val, false),
                Err(Error::Api(refused)) if refused.body["release"].is_object() => {
                    (refused.body, true)
                }
                Err(error) => return Err(error.into()),
            };
            if run.json() {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&val)
                        .map_err(|e| Failure::invalid(e.to_string()))?
                );
            } else {
                println!(
                    "templates={} operations={} modules={} release={}",
                    val["templatesCount"],
                    val["operationsCount"],
                    val["modulesCount"],
                    output::cell(val["release"].get("status"))
                );
            }
            if blocked {
                let reasons: Vec<&str> = val["release"]["rejectionReasons"]
                    .as_array()
                    .map_or(&[][..], Vec::as_slice)
                    .iter()
                    .filter_map(|reason| reason.as_str())
                    .collect();
                return Err(Failure::new(
                    Exit::Conflict,
                    format!("The release evidence is blocked: {}", reasons.join("; ")),
                ));
            }
            Ok(())
        }
    }
}
