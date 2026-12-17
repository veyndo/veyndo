//! Versioned commerce source, package integrity and sandbox-only operation plans.
mod business;
mod delegate;
mod extension;
mod flow;
mod mirror;
mod package;
mod pilot;
mod portability;
mod runs;
mod venture;
use crate::{
    Run,
    failure::{Failure, Outcome},
    output, sandbox,
};
use clap::Subcommand;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(clap::Args, Debug)]
pub struct StageModel {
    sandbox: String,
    source: PathBuf,
    app: String,
    journal: PathBuf,
    /// Resume after reconciling earlier batches. Zero based. Requires a new review
    #[arg(long, default_value_t = 0)]
    start: usize,
    #[arg(long)]
    approve: Option<String>,
}
impl StageModel {
    async fn execute(self, run: &Run) -> Outcome<Value> {
        venture::stage(
            run,
            read(&self.source)?,
            &self.sandbox,
            &self.app,
            &self.journal,
            self.start,
            self.approve,
        )
        .await
    }
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Expand a catalogue and reviewed business models into linked format 3 sources
    Venture { source: PathBuf, directory: PathBuf },
    /// Review or stage a complete private model. Use a fresh journal path for every attempt
    StageModel(StageModel),
    /// Review a synthetic experiment note for the selected shop's private knowledge
    Remember {
        note: PathBuf,
        #[arg(long)]
        approve: Option<String>,
    },
    /// Build a static source mirror or discover and pin signed extensions without a shop
    #[command(subcommand)]
    Mirror(mirror::Command),
    /// Resolve a capability request or review a sealed handoff in a private sandbox
    Extend {
        sandbox: String,
        source: PathBuf,
        /// Compare the compiled artifacts, checks and selected providers with another source
        #[arg(long,conflicts_with_all=["approve","handoff"])]
        against: Option<PathBuf>,
        #[arg(long, conflicts_with = "approve")]
        handoff: Option<PathBuf>,
        #[arg(long)]
        approve: Option<String>,
    },
    /// Ask an explicit model to divide a fixed outcome menu into tasks. Never executes it
    Delegate {
        sandbox: String,
        mandate: PathBuf,
        destination: PathBuf,
        #[arg(long)]
        provider: String,
        #[arg(long)]
        model: String,
    },
    /// Generate a reviewable business source from a UTF 8 brief with the selected shop provider
    Design {
        sandbox: String,
        brief: PathBuf,
        destination: PathBuf,
        #[arg(long)]
        extensions: bool,
        #[arg(long)]
        provider: String,
        #[arg(long)]
        model: String,
    },
    /// Review or install a whole business in a private sandbox. Approval requires the preview digest
    Launch {
        sandbox: String,
        source: PathBuf,
        #[arg(long)]
        approve: Option<String>,
    },
    /// Review one candidate price and stage it with a content revision, never copying inventory
    Reprice {
        sandbox: String,
        source: PathBuf,
        product: String,
        #[arg(long)]
        approve: Option<String>,
    },
    /// Test a staged business against its revision. With --task, review the exact release instead
    Pilot {
        sandbox: String,
        source: PathBuf,
        /// Select only price changes to existing products, with every other field unchanged
        #[arg(long)]
        prices_only: bool,
        /// Completed buyer trial from a previous approved pilot invocation
        #[arg(long)]
        task: Option<String>,
        /// Separate digest for each of the private trial and public release
        #[arg(long)]
        approve: Option<String>,
    },
    /// Compare a deployed offer with aggregate shop demand without exposing buyers or changing stock
    Observe { source: PathBuf },
    /// Check the embedded operation graph and local client configuration
    Doctor,
    /// Create a private sandbox of the selected shop and print its connection scope
    Bootstrap { name: String },
    /// Compile a capability into a new directory for app validate and app deploy
    Compile { source: PathBuf, directory: PathBuf },
    /// Verify local file digests against the compiler lock
    Verify { directory: PathBuf },
    /// Compare two versions, including generated permissions and views
    Diff { base: PathBuf, candidate: PathBuf },
    /// Merge independent edits into a new package. Conflicts produce no output files
    Merge {
        base: PathBuf,
        left: PathBuf,
        right: PathBuf,
        directory: PathBuf,
    },
    /// Inspect a TRANSCEND plan and its native manifest. Exit 10 for unresolved entries
    Inspect { plan: PathBuf, manifest: PathBuf },
    /// Preview or submit a durable task or synthetic customer cohort to a private shop
    Submit {
        file: PathBuf,
        #[arg(long)]
        approve: Option<String>,
    },
    /// Read task metadata without exposing model inputs, outputs or customer data
    Status {
        sandbox: String,
        id: String,
        #[arg(long)]
        scenario: bool,
    },
    /// Review or queue a durable sandbox program or the buyer trials of a business
    Run {
        sandbox: String,
        file: PathBuf,
        request_id: String,
        /// Allow approval only when every reachable choice meets the goal on this business source
        #[arg(long)]
        preflight: Option<PathBuf>,
        #[arg(long)]
        approve: Option<String>,
    },
    /// Preview a sandbox plan. Supply its exact digest to execute once
    Plan {
        file: PathBuf,
        #[arg(long)]
        approve: Option<String>,
    },
}

fn read(path: &Path) -> Outcome<Value> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(1_048_577).read_to_end(&mut bytes))
        .map_err(|_| Failure::invalid(format!("Cannot read {}", path.display())))?;
    if bytes.len() > 1_048_576 {
        return Err(Failure::invalid("Document exceeds 1 MiB"));
    }
    serde_json::from_slice(&bytes).map_err(|_| Failure::invalid("Expected valid JSON"))
}
fn hash(value: &Value) -> String {
    format!("{:x}", Sha256::digest(value.to_string()))
}
pub(super) fn check_lock(root: &Path, manifest: &Value, contract: Option<&Value>) -> Outcome {
    if root.join("commerce.lock.json").exists() || root.join("commerce.source.json").exists() {
        package::verify(root, manifest, contract)?;
    }
    Ok(())
}
pub async fn run(run: &Run, command: Command) -> Outcome {
    let report = match command {
        Command::Venture { source, directory } => venture::expand(read(&source)?, &directory)?,
        Command::StageModel(args) => args.execute(run).await?,
        Command::Remember { note, approve } => {
            venture::remember(run, read(&note)?, approve).await?
        }
        Command::Mirror(action) => mirror::run(action)?,
        Command::Extend {
            sandbox,
            source,
            handoff,
            approve,
            against,
        } => {
            extension::extend(
                run,
                &sandbox,
                read(&source)?,
                handoff.as_deref(),
                approve,
                against.as_deref(),
            )
            .await?
        }
        Command::Delegate {
            sandbox,
            mandate,
            destination,
            provider,
            model,
        } => {
            delegate::design(
                run,
                &sandbox,
                read(&mandate)?,
                &provider,
                &model,
                &destination,
            )
            .await?
        }
        Command::Design {
            sandbox,
            brief,
            destination,
            provider,
            model,
            extensions,
        } => {
            business::design(
                run,
                &sandbox,
                &brief,
                &provider,
                &model,
                &destination,
                extensions,
            )
            .await?
        }
        Command::Launch {
            sandbox,
            source,
            approve,
        } => business::launch(run, read(&source)?, &sandbox, approve).await?,
        Command::Reprice {
            sandbox,
            source,
            product,
            approve,
        } => pilot::reprice(run, &sandbox, read(&source)?, &product, approve).await?,
        Command::Pilot {
            prices_only,
            sandbox,
            source,
            task,
            approve,
        } => pilot::run(run, &sandbox, read(&source)?, task, approve, prices_only).await?,
        Command::Observe { source } => pilot::observe(run, read(&source)?).await?,
        Command::Doctor => flow::doctor(run)?,
        Command::Bootstrap { name } => {
            let shop = run.context.require_shop()?;
            let id = sandbox::create(run, &name).await?;
            sandbox::known(run, &id).await?;
            json!({"shop":shop,"sandbox":id,"server":run.context.server,"scope":"private"})
        }
        Command::Compile { source, directory } => {
            package::write(run, read(&source)?, &directory).await?
        }
        Command::Verify { directory } => package::verify(
            &directory,
            &read(&directory.join("manifest.json"))?,
            Some(&read(&directory.join("contract.json"))?),
        )?,
        Command::Diff { base, candidate } => {
            package::diff(run, read(&base)?, read(&candidate)?).await?
        }
        Command::Merge {
            base,
            left,
            right,
            directory,
        } => {
            let source = package::merge(read(&base)?, read(&left)?, read(&right)?)?;
            package::write(run, source, &directory).await?
        }
        Command::Inspect { plan, manifest } => {
            let value = portability::inspect(read(&plan)?, read(&manifest)?)?;
            if value["blocked"] == true {
                output::json(&value);
                return Err(Failure::new(
                    crate::failure::Exit::Findings,
                    "Unresolved translation or service runtime",
                ));
            }
            value
        }
        Command::Submit { file, approve } => runs::submit(run, read(&file)?, approve).await?,
        Command::Status {
            sandbox,
            id,
            scenario,
        } => runs::status(run, &sandbox, &id, scenario).await?,
        Command::Run {
            sandbox,
            file,
            request_id,
            preflight,
            approve,
        } => {
            runs::queue(
                run,
                &sandbox,
                read(&file)?,
                &request_id,
                approve,
                preflight.as_deref().map(read).transpose()?,
            )
            .await?
        }
        Command::Plan { file, approve } => flow::execute(run, read(&file)?, approve).await?,
    };
    output::json(&report);
    Ok(())
}
