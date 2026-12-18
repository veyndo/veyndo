//! Modular business-model CLI commands built directly on the generated Rust SDK (`veyndo model …`).
use crate::Run;
use crate::failure::{Exit, Failure, Outcome};
use crate::output::{self, column};
use clap::Subcommand;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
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
    /// Assemble a recursive model request locally without contacting the server.
    Compose(Composition),
    /// Validate and persist all model definitions on the selected shop via commerce.models.compile.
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
    let client = || run.context.client();
    let body = |value| RequestOptions {
        body: Some(value),
        ..Default::default()
    };
    let result = match cmd {
        ModelCommand::Design { profile, brand } => {
            let input = json!({"profileId":profile, "brandName":brand});
            client()?
                .studio()
                .post_merchant_commerce_design_plan(body(input))
                .await?
        }
        ModelCommand::Preview { file } => {
            client()?
                .studio()
                .post_merchant_commerce_design_preview(payload(&file)?)
                .await?
        }
        ModelCommand::Review { revision } => {
            client()?
                .studio()
                .get_merchant_commerce_design_review_by_revision(
                    &revision,
                    RequestOptions::default(),
                )
                .await?
        }
        ModelCommand::Approve { review } => {
            client()?
                .studio()
                .post_merchant_commerce_design_approve(payload(&review)?)
                .await?
        }
        ModelCommand::Release { approval } => {
            client()?
                .studio()
                .post_merchant_commerce_design_publish(payload(&approval)?)
                .await?
        }
        ModelCommand::Rollback { approval } => {
            client()?
                .studio()
                .post_merchant_commerce_design_rollback(payload(&approval)?)
                .await?
        }
        ModelCommand::Export {
            profile,
            artifact_digest,
            revoke_agent_key,
        } => {
            let input = json!({"profileId":profile, "artifactDigest":artifact_digest, "revokeAgentKeys":revoke_agent_key});
            client()?
                .studio()
                .post_merchant_commerce_handover_export(body(input))
                .await?
        }
        ModelCommand::Import { file } => {
            client()?
                .studio()
                .post_merchant_commerce_handover_import(payload(&file)?)
                .await?
        }
        ModelCommand::Invoke(call) => {
            let result = client()?
                .orders()
                .post_merchant_commerce_tasks_invoke(call.request()?)
                .await?;
            output::json(&result);
            return task_outcome(&result);
        }
        ModelCommand::Plan { profile, channel } => {
            let result = client()?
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
            let result = client()?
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
        ModelCommand::Compose(input) => input.assemble()?,
        ModelCommand::Compile { file } => return compile_request(run, &file).await,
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

async fn compile_request(run: &Run, file: &Path) -> Outcome {
    let val = run
        .context
        .client()?
        .orders()
        .post_merchant_commerce_models_compile(payload(file)?)
        .await?;
    let digest = val["digest"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| Failure::new(Exit::Failure, "The server did not return a model digest"))?;
    if run.json() {
        output::json(&val);
    } else {
        println!("{digest}");
    }
    Ok(())
}

/// Assemble an ordinary compile request. Only the server can bind it to an installation.
#[derive(clap::Args, Debug)]
pub struct Composition {
    /// New root model ID.
    id: String,
    /// Exact release version of the new root.
    model_version: String,
    /// A named instance of a definition or of a previous compose result. Repeatable.
    #[arg(long = "part", value_name = "INSTANCE=FILE", required = true)]
    parts: Vec<String>,
    /// JSON file mapping instance names to their parameter objects.
    #[arg(long)]
    bindings: Option<PathBuf>,
    /// Expose a child entry to the parent. Omitted entries stay private.
    #[arg(long = "export", value_name = "INSTANCE::ENTRY")]
    exports: Vec<String>,
}

type Definitions = BTreeMap<(String, String), Value>;

fn release_key(def: &Value) -> Outcome<(String, String)> {
    let (Some(id), Some(version)) = (def["id"].as_str(), def["version"].as_str()) else {
        return Err(Failure::invalid("Expected model id and version"));
    };
    if id.is_empty() || version.is_empty() || !def["entries"].is_array() {
        return Err(Failure::invalid(
            "Expected a versioned model definition with entries",
        ));
    }
    Ok((id.to_owned(), format!("={version}")))
}

/// Never introduce unrelated definitions into the transaction. Only follow exact links from
/// compose output. Version range resolution and business validation belong to the host.
fn unpack(part: Value) -> Outcome<((String, String), Definitions)> {
    if part.get("definitions").is_none() {
        let root = release_key(&part)?;
        if part["entries"]
            .as_array()
            .is_some_and(|entries| entries.iter().any(|e| e["kind"] == "sub_model"))
        {
            return Err(Failure::invalid(
                "Nested parts need a complete compose result",
            ));
        }
        return Ok((root.clone(), BTreeMap::from([(root, part)])));
    }
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Bundle {
        root_id: String,
        version_req: String,
        definitions: Vec<Value>,
    }
    let bundle: Bundle = serde_json::from_value(part)
        .map_err(|_| Failure::invalid("Expected a complete compose result"))?;
    let root = (bundle.root_id, bundle.version_req);
    let mut defs = Definitions::new();
    for def in bundle.definitions {
        if defs.insert(release_key(&def)?, def).is_some() {
            return Err(Failure::invalid("Duplicate definition in a part"));
        }
    }
    let mut pending = vec![root.clone()];
    let mut seen = BTreeSet::new();
    while let Some(key) = pending.pop() {
        if !seen.insert(key.clone()) {
            continue;
        }
        let def = defs
            .get(&key)
            .ok_or_else(|| Failure::invalid("Missing or unpinned model dependency"))?;
        for entry in def["entries"].as_array().expect("checked entries") {
            if entry["kind"] == "sub_model" {
                pending.push((
                    entry["modelId"].as_str().unwrap_or_default().to_owned(),
                    entry["version"].as_str().unwrap_or_default().to_owned(),
                ));
            }
        }
    }
    if seen.len() != defs.len() {
        return Err(Failure::invalid("Unrelated definition in a part"));
    }
    Ok((root, defs))
}

impl Composition {
    fn assemble(self) -> Outcome<Value> {
        let mut bindings = match self.bindings {
            Some(path) => serde_json::from_value::<BTreeMap<String, Value>>(read_json(&path)?)
                .map_err(|_| Failure::invalid("Expected bindings by instance name"))?,
            None => BTreeMap::new(),
        };
        let mut parts = BTreeMap::new();
        for arg in self.parts {
            let (name, file) = arg
                .split_once('=')
                .ok_or_else(|| Failure::invalid("Use --part INSTANCE=FILE"))?;
            if name.is_empty() || name.contains("::") || parts.contains_key(name) {
                return Err(Failure::invalid("Empty, nested or duplicate instance name"));
            }
            parts.insert(name.to_owned(), read_json(Path::new(file))?);
        }
        let mut exports = self.exports;
        exports.sort();
        if exports.windows(2).any(|pair| pair[0] == pair[1])
            || exports.iter().any(|e| {
                !e.split_once("::")
                    .is_some_and(|(name, path)| parts.contains_key(name) && !path.is_empty())
            })
        {
            return Err(Failure::invalid(
                "Expected unique exports from named instances",
            ));
        }
        let mut defs = Definitions::new();
        let mut entries = Vec::new();
        for (name, part) in parts {
            let ((id, pin), dependencies) = unpack(part)?;
            for (key, def) in dependencies {
                if key.0 == self.id || defs.get(&key).is_some_and(|prev| prev != &def) {
                    return Err(Failure::invalid(
                        "Root collision or conflicting model definitions",
                    ));
                }
                defs.insert(key, def);
            }
            let values = bindings.remove(&name).unwrap_or_else(|| json!({}));
            if !values.is_object() {
                return Err(Failure::invalid(
                    "Expected an object for each instance's bindings",
                ));
            }
            entries.push(json!({"kind":"sub_model","instanceId":name,"modelId":id,"version":pin,"bindings":values}));
        }
        if !bindings.is_empty() {
            return Err(Failure::invalid("Bindings name an unknown instance"));
        }
        let mut definitions: Vec<_> = defs.into_values().collect();
        definitions.push(
            json!({"id":self.id,"version":self.model_version,"entries":entries,"exports":exports}),
        );
        Ok(
            json!({"rootId":self.id,"versionReq":format!("={}", self.model_version),"definitions":definitions}),
        )
    }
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
    let ledger = &release["releaseLedger"];
    let recovery = &release["recovery"];
    let outstanding = ledger["openObligations"].as_u64();
    if release["status"] != "Verified"
        || !release["reasons"].as_array().is_some_and(Vec::is_empty)
        || ledger["databaseChecked"] != true
        || ledger["designAuditsPassed"] != true
        || ledger["externalBenchmarkStatus"] != "verified"
        || !ledger["unmappedTaskActions"]
            .as_array()
            .is_some_and(Vec::is_empty)
        || !ledger["builtinProfilesChecked"]
            .as_u64()
            .is_some_and(|n| n > 0)
        || !ledger["registeredOperations"]
            .as_u64()
            .is_some_and(|n| n > 0)
        || outstanding.is_none()
        || recovery["openObligations"].as_u64() != outstanding
        || recovery["canSwitchVersionSafely"].as_bool() != Some(outstanding == Some(0))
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
        for key in ["openObligations", "canSwitchVersionSafely"] {
            println!("{key}={}", output::cell(release["recovery"].get(key)));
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
    fn composition_reuses_only_exact_reachable_dependencies() {
        let leaf = json!({"id":"first","version":"2.0.0","entries":[{"kind":"capability","entryId":"item","capability":"orders.fulfilment","version":"^1"}]});
        let parent = json!({"id":"pair","version":"1.0.0","entries":[{"kind":"sub_model","instanceId":"left","modelId":"first","version":"=2.0.0"}]});
        let package = json!({"rootId":"pair","versionReq":"=1.0.0","definitions":[parent,leaf]});
        let (key, defs) = unpack(package.clone()).unwrap();
        assert_eq!(key, ("pair".into(), "=1.0.0".into()));
        assert_eq!(defs.len(), 2);
        assert!(unpack(parent.clone()).is_err());
        for bad in [
            json!([parent]),
            json!([parent, leaf, leaf]),
            json!([parent,leaf,{"id":"extra","version":"1.0.0","entries":[]}]),
        ] {
            let mut changed = package.clone();
            changed["definitions"] = bad;
            assert!(unpack(changed).is_err());
        }
        let mut changed = package;
        changed["definitions"][0]["entries"][0]["version"] = json!("^2");
        assert!(unpack(changed).is_err());
    }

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
        assert_eq!(
            check_release(&report, &c, &p).unwrap_err().exit,
            Exit::Findings
        );
        report["releaseLedger"] = json!({"registeredOperations":1, "builtinProfilesChecked":1,
            "unmappedTaskActions":[], "openObligations":31, "databaseChecked":true,
            "externalBenchmarkStatus":"verified", "designAuditsPassed":true});
        report["recovery"] = json!({"openObligations":31,"canSwitchVersionSafely":false});
        check_release(&report, &c, &p).unwrap();
        for (path, replacement) in [
            ("/releaseLedger/databaseChecked", json!(false)),
            ("/releaseLedger/registeredOperations", json!(0)),
            ("/releaseLedger/builtinProfilesChecked", json!(false)),
            ("/releaseLedger/unmappedTaskActions", json!(["missing"])),
            ("/recovery/openObligations", json!(25)),
            ("/recovery/canSwitchVersionSafely", json!(true)),
        ] {
            let mut inconsistent = report.clone();
            *inconsistent.pointer_mut(path).unwrap() = replacement;
            assert_eq!(
                check_release(&inconsistent, &c, &p).unwrap_err().exit,
                Exit::Findings
            );
        }
        report["releaseLedger"]["openObligations"] = json!(0);
        report["recovery"] = json!({"openObligations":0,"canSwitchVersionSafely":true});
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
