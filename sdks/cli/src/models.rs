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
    /// Invoke one installed action through the merchant task dispatcher.
    Invoke(Invocation),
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
        ModelCommand::Invoke(call) => {
            let result = client
                .orders()
                .post_merchant_commerce_tasks_invoke(call.request()?)
                .await?;
            output::json(&result);
            return task_outcome(&result);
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
                    column("MODULE", &["/module"]),
                    column("INSTANCE", &["/instanceId"]),
                    column("GOAL", &["/locales/en/title", "/goalKey"]),
                    column("STATE", &["/initialState"]),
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
            let scoped = profile.is_some();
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
            let mut columns = vec![column("TOOL", &["/name"])];
            if scoped {
                columns.extend([
                    column("TASK", &["/taskId"]),
                    column("ACTION", &["/actionId"]),
                    column("STATE", &["/state"]),
                ]);
            }
            columns.push(column("DESCRIPTION", &["/description"]));
            output::rows(run.format, &val, &result.tools, &columns);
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

/// Keep the action address and confirmation outside the argument file.
#[derive(clap::Args, Debug)]
pub struct Invocation {
    profile: String,
    task: String,
    action: String,
    #[arg(long, value_parser = ["agent", "admin", "storefront", "embed"])]
    channel: String,
    #[arg(long)]
    state: String,
    /// JSON object containing only the operation's inputs.
    #[arg(long)]
    arguments: PathBuf,
    /// Confirm this action explicitly. The server still enforces the current permissions.
    #[arg(long)]
    confirm: bool,
    /// Reuse this caller-owned key for the same operation where the contract requires it.
    #[arg(long)]
    idempotency_key: Option<String>,
}

impl Invocation {
    fn request(self) -> Outcome<RequestOptions> {
        let arguments = read_json(&self.arguments)?;
        self.with_arguments(arguments)
    }

    fn with_arguments(self, arguments: Value) -> Outcome<RequestOptions> {
        if !arguments.is_object() {
            return Err(Failure::invalid("Task arguments must be a JSON object"));
        }
        let mut request = RequestOptions::json(json!({
            "profileId": self.profile, "channel": self.channel, "taskId": self.task,
            "state": self.state, "actionId": self.action, "arguments": arguments, "confirm": self.confirm
        }));
        if let Some(key) = self.idempotency_key {
            if key.trim().is_empty() || key.bytes().any(|b| b.is_ascii_control()) {
                return Err(Failure::invalid("Invalid idempotency key"));
            }
            request.headers.push(("Idempotency-Key".into(), key));
        }
        Ok(request)
    }
}

/// HTTP 200 can still mean a blocked action. Never retry a write on the caller's behalf.
fn task_outcome(result: &Value) -> Outcome {
    let (exit, message) = match result["status"].as_str() {
        Some("ok")
            if result.get("data").is_some()
                && result["nextState"]
                    .as_str()
                    .is_some_and(|s| !s.trim().is_empty()) =>
        {
            return Ok(());
        }
        Some("needsInput") => (Exit::Invalid, "Task needs input"),
        Some("requiresApproval") => (Exit::Findings, "Task needs approval"),
        Some("awaitingExternal") => (
            Exit::Findings,
            "External result pending. Reconcile before retrying",
        ),
        Some("conflict") => (Exit::Conflict, "Task state changed. Review before retrying"),
        Some("rejected") => (Exit::Findings, "Task rejected"),
        _ => (Exit::Failure, "Unexpected task result"),
    };
    Err(Failure::new(exit, message))
}

fn read_json(file: &Path) -> Outcome<Value> {
    let raw = std::fs::read(file)
        .map_err(|e| Failure::invalid(format!("Cannot read {}: {e}", file.display())))?;
    serde_json::from_slice(&raw)
        .map_err(|e| Failure::invalid(format!("Invalid JSON in {}: {e}", file.display())))
}

fn payload(file: &Path) -> Outcome<RequestOptions> {
    Ok(RequestOptions::json(read_json(file)?))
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
    fn arguments_cannot_change_the_selected_action_or_consent() {
        let invocation = || Invocation {
            profile: "profile".into(),
            task: "second.task".into(),
            action: "read".into(),
            state: "open".into(),
            channel: "agent".into(),
            confirm: false,
            arguments: PathBuf::new(),
            idempotency_key: Some("reviewed-key".into()),
        };
        let input = json!({"confirm":true,"actionId":"replace","taskId":"first.task"});
        let req = invocation().with_arguments(input.clone()).unwrap();
        assert_eq!(
            req.headers,
            [("Idempotency-Key".to_string(), "reviewed-key".to_string())]
        );
        assert_eq!(
            req.body.unwrap(),
            json!({"profileId":"profile","channel":"agent","state":"open",
            "taskId":"second.task","actionId":"read","confirm":false,"arguments":input})
        );
        assert!(invocation().with_arguments(json!([])).is_err());
    }

    #[test]
    fn task_results_do_not_confuse_transport_success_with_execution() {
        task_outcome(&json!({"status":"ok","data":{},"nextState":"accepted"})).unwrap();
        for (status, exit) in [
            ("needsInput", Exit::Invalid),
            ("requiresApproval", Exit::Findings),
            ("awaitingExternal", Exit::Findings),
            ("conflict", Exit::Conflict),
            ("rejected", Exit::Findings),
            ("unknown", Exit::Failure),
            ("ok", Exit::Failure),
        ] {
            assert_eq!(
                task_outcome(&json!({"status":status})).unwrap_err().exit,
                exit
            );
        }
    }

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
