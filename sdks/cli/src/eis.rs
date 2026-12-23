//! Universal Ring-0 Economic Instruction Set (EIS v1) CLI commands backed by `veyndo_sdk::EisClient`.
use crate::Run;
use crate::failure::{Failure, Outcome};
use crate::output;
use clap::{Args, Subcommand};
use serde_json::{Value, json};
use std::path::PathBuf;
use veyndo_sdk::{ActionSpaceOptions, EisCallOptions};

#[derive(Subcommand, Debug)]
pub enum EisCommand {
    /// List the 14 universal Ring-0 EIS verbs and their JSON schemas
    Verbs,
    /// Inspect deterministic ActionSpace affordances and dynamic Wasm tools
    ActionSpace(ActionSpaceArgs),
    /// Execute any canonical EIS verb or dynamic Wasm tool via EIS dispatcher
    Exec(ExecArgs),
    /// Discover an ActionSpace entry, validate payload against its schema, and execute it
    DiscoverExec(DiscoverExecArgs),
    /// Register a tenant Wasm/WAT evaluator module dynamically without host patches
    RegisterWasm(RegisterWasmArgs),
    /// Setup principals, mandates, resource pools, blueprints and offers for EIS testing
    Setup(SetupArgs),
}

#[derive(Subcommand, Debug)]
pub enum HandoverCommand {
    /// Export a signed portable handover archive
    ///
    /// Fields whose names stand for a secret or for personal data are left out. Text in other fields is exported
    /// as it is, so read the archive before you pass it on.
    Export(HandoverExportArgs),
    /// Import and promote a signed portable handover archive onto the target tenant
    Import(HandoverImportArgs),
}

#[derive(Args, Debug)]
pub struct HandoverExportArgs {
    #[arg(long)]
    out: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct HandoverImportArgs {
    #[arg(long)]
    file: PathBuf,
}

#[derive(Args, Debug)]
pub struct ActionSpaceArgs {
    #[arg(long)]
    agreement_id: Option<String>,
    #[arg(long)]
    principal_id: Option<String>,
    #[arg(long)]
    role: Option<String>,
}

#[derive(Args, Debug)]
pub struct ExecArgs {
    /// Canonical EIS verb name or dynamic MCP port tool (`eis.port.<id>`)
    verb: String,
    #[arg(long)]
    args_json: Option<String>,
    #[arg(long)]
    args_file: Option<PathBuf>,
    #[arg(long)]
    idempotency_key: Option<String>,
    #[arg(long)]
    principal_id: Option<String>,
    #[arg(long)]
    role: Option<String>,
    #[arg(long)]
    query_only: bool,
}

#[derive(Args, Debug)]
pub struct DiscoverExecArgs {
    /// ActionSpace selector (`actionId`, `verb`, or `mcpToolName`)
    selector: String,
    #[arg(long)]
    args_json: Option<String>,
    #[arg(long)]
    agreement_id: Option<String>,
    #[arg(long)]
    idempotency_key: Option<String>,
    #[arg(long)]
    principal_id: Option<String>,
    #[arg(long)]
    role: Option<String>,
}

#[derive(Args, Debug)]
pub struct RegisterWasmArgs {
    #[arg(long)]
    port_id: String,
    #[arg(long)]
    port_version: String,
    #[arg(long)]
    wat_file: PathBuf,
    #[arg(long)]
    unit_schema_json: Option<String>,
}

#[derive(Args, Debug)]
pub struct SetupArgs {
    #[arg(long)]
    file: PathBuf,
}

fn parse_json_arg(raw: Option<&str>, file: Option<&PathBuf>) -> Outcome<Value> {
    if let Some(path) = file {
        let content = std::fs::read_to_string(path)
            .map_err(|e| Failure::usage(format!("failed to read {}: {e}", path.display())))?;
        return serde_json::from_str(&content)
            .map_err(|e| Failure::usage(format!("invalid JSON in {}: {e}", path.display())));
    }
    match raw {
        Some(text) if !text.trim().is_empty() => serde_json::from_str(text)
            .map_err(|e| Failure::usage(format!("invalid --args-json payload: {e}"))),
        _ => Ok(json!({})),
    }
}

pub async fn run_command(run: &Run, cmd: EisCommand) -> Outcome {
    let client = run.context.client()?;
    let eis = client.eis();
    match cmd {
        EisCommand::Verbs => {
            let value = eis.verbs().await?;
            output::json(&value);
        }
        EisCommand::ActionSpace(args) => {
            let report = eis
                .inspect_action_space(ActionSpaceOptions {
                    agreement_id: args.agreement_id,
                    principal_id: args.principal_id,
                    role: args.role,
                })
                .await?;
            let value = serde_json::to_value(report)
                .map_err(|e| Failure::usage(format!("serialize action space failed: {e}")))?;
            output::json(&value);
        }
        EisCommand::Exec(args) => {
            let payload = parse_json_arg(args.args_json.as_deref(), args.args_file.as_ref())?;
            let opts = EisCallOptions {
                idempotency_key: args.idempotency_key,
                principal_id: args.principal_id,
                role: args.role,
            };
            let receipt = if args.query_only {
                eis.query(&args.verb, payload, opts).await?
            } else {
                eis.execute(&args.verb, payload, opts).await?
            };
            let value = serde_json::to_value(receipt)
                .map_err(|e| Failure::usage(format!("serialize receipt failed: {e}")))?;
            output::json(&value);
        }
        EisCommand::DiscoverExec(args) => {
            let payload = parse_json_arg(args.args_json.as_deref(), None)?;
            let receipt = eis
                .discover_and_execute(
                    &args.selector,
                    payload,
                    args.agreement_id.as_deref(),
                    EisCallOptions {
                        idempotency_key: args.idempotency_key,
                        principal_id: args.principal_id,
                        role: args.role,
                    },
                )
                .await?;
            let value = serde_json::to_value(receipt)
                .map_err(|e| Failure::usage(format!("serialize receipt failed: {e}")))?;
            output::json(&value);
        }
        EisCommand::RegisterWasm(args) => {
            let wat = std::fs::read_to_string(&args.wat_file).map_err(|e| {
                Failure::usage(format!("failed to read {}: {e}", args.wat_file.display()))
            })?;
            let unit_schema = parse_json_arg(args.unit_schema_json.as_deref(), None)?;
            let res = eis
                .register_wasm_evaluator(&args.port_id, &args.port_version, &wat, unit_schema)
                .await?;
            output::json(&res);
        }
        EisCommand::Setup(args) => {
            let body = parse_json_arg(None, Some(&args.file))?;
            let res = eis.setup(body).await?;
            output::json(&res);
        }
    }
    Ok(())
}

pub async fn run_handover_command(run: &Run, cmd: HandoverCommand) -> Outcome {
    let client = run.context.client()?;
    let eis = client.eis();
    match cmd {
        HandoverCommand::Export(args) => {
            let bundle = eis.export_handover().await?;
            if let Some(out_path) = args.out {
                let text = serde_json::to_string_pretty(&bundle)
                    .map_err(|e| Failure::usage(format!("serialize handover failed: {e}")))?;
                std::fs::write(&out_path, text).map_err(|e| {
                    Failure::usage(format!("failed to write {}: {e}", out_path.display()))
                })?;
            }
            output::json(&bundle);
        }
        HandoverCommand::Import(args) => {
            let bundle = parse_json_arg(None, Some(&args.file))?;
            let res = eis.import_handover(bundle).await?;
            output::json(&res);
        }
    }
    Ok(())
}
