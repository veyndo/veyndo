//! Private sandboxes over the existing staging API: create, list, review the diff and release selected changes with explicit approval.
use crate::Run;
use crate::failure::{Exit, Failure, Outcome};
use crate::output::{self, column};
use clap::Subcommand;
use serde_json::{Value, json};
use std::io::{BufRead, IsTerminal};
use veyndo_sdk::RequestOptions;

/// The server releases at most this many reviewed changes per approval.
const RELEASE_BATCH: usize = 50;

/// `veyndo sandbox …`
#[derive(Subcommand, Debug)]
pub enum SandboxCommand {
    /// List the private sandboxes of the selected shop and recent releases
    List,
    /// Clone the live shop into a new private sandbox
    Create {
        /// Sandbox name
        #[arg(long, default_value = "CLI sandbox")]
        name: String,
    },
    /// Show what a sandbox would change in the live shop
    Diff {
        /// Sandbox ID
        sandbox: String,
    },
    /// Publish reviewed sandbox changes to the live shop
    #[command(after_help = "\
Without --key every non-conflicting change is released. The changes are listed first and
released only after you confirm, or with --yes. Each release is bound to the digest of the
change you reviewed; a change edited in between is refused (exit 7).")]
    Release {
        /// Sandbox ID
        sandbox: String,
        /// Release only these change keys (repeatable; see `veyndo sandbox diff`)
        #[arg(long = "key", value_name = "KEY")]
        keys: Vec<String>,
        /// Require the lock revision shown by a prior sandbox diff
        #[arg(long)]
        revision: Option<String>,
        /// Approve without the interactive confirmation
        #[arg(long)]
        yes: bool,
    },
    /// Reverse reviewed presentation changes without restoring prices or stock
    Revert {
        sandbox: String,
        /// Original release ID shown in the REVERT column
        #[arg(long)]
        release: String,
        /// Select only these reversible units
        #[arg(long = "key", required = true)]
        keys: Vec<String>,
        /// Lock revision from sandbox diff
        #[arg(long)]
        revision: String,
        #[arg(long)]
        yes: bool,
    },
}

/// Creates a sandbox of the selected shop and returns its ID.
pub async fn create(run: &Run, name: &str) -> Outcome<String> {
    let created = run
        .context
        .client()?
        .studio()
        .post_environments(RequestOptions::json(json!({"name": name})))
        .await?;
    created["id"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| Failure::new(Exit::Failure, "The server returned no sandbox ID"))
}

/// Confirms that `sandbox` is a sandbox of the selected shop (the server checks ownership again on every call).
pub async fn known(run: &Run, sandbox: &str) -> Outcome {
    let listed = run
        .context
        .client()?
        .studio()
        .get_environments(RequestOptions::default())
        .await?;
    let found = listed["environments"]
        .as_array()
        .is_some_and(|all| all.iter().any(|e| e["id"] == json!(sandbox)));
    if found {
        Ok(())
    } else {
        Err(Failure::new(
            Exit::NotFound,
            format!(
                "No sandbox {sandbox:?} in shop {}; see `veyndo sandbox list`",
                run.context.require_shop()?
            ),
        ))
    }
}

/// The next steps after writing into a sandbox.
pub fn next_steps(sandbox: &str) {
    output::note(&format!(
        "Review with `veyndo sandbox diff {sandbox}`, then publish with `veyndo sandbox release {sandbox}`."
    ));
}

/// `veyndo sandbox …`
pub async fn run(run: &Run, command: SandboxCommand) -> Outcome {
    match command {
        SandboxCommand::List => {
            let listed = run
                .context
                .client()?
                .studio()
                .get_environments(RequestOptions::default())
                .await?;
            let rows = listed["environments"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            output::rows(
                run.format,
                &listed,
                &rows,
                &[
                    column("ID", &["/id"]),
                    column("NAME", &["/name"]),
                    column("CREATED", &["/createdAt"]),
                ],
            );
            Ok(())
        }
        SandboxCommand::Create { name } => {
            let id = create(run, &name).await?;
            if run.json() {
                output::json(&json!({"id": id, "name": name}));
            } else {
                println!("Created sandbox {id}");
            }
            Ok(())
        }
        SandboxCommand::Diff { sandbox } => {
            let diff = diff(run, &sandbox).await?;
            let mut rows = rows(&diff);
            rows.extend(diff["reverts"].as_array().into_iter().flatten().cloned());
            if !run.json()
                && let Some(revision) = diff["lock"]["revision"].as_str()
            {
                println!("Revision {revision}");
            }
            output::rows(
                run.format,
                &diff,
                &rows,
                &[
                    column("KEY", &["/key"]),
                    column("ACTION", &["/strategy"]),
                    column("STAGE", &["/stagedParts"]),
                    column("LIVE", &["/liveParts"]),
                    column("CONFLICT", &["/conflicts", "/conflict"]),
                    column("REVERT", &["/revertId"]),
                    column("DIGEST", &["/digest"]),
                ],
            );
            Ok(())
        }
        SandboxCommand::Release {
            sandbox,
            keys,
            yes,
            revision,
        } => release(run, &sandbox, &keys, yes, revision.as_deref(), None).await,
        SandboxCommand::Revert {
            sandbox,
            release: id,
            keys,
            yes,
            revision,
        } => release(run, &sandbox, &keys, yes, Some(&revision), Some(&id)).await,
    }
}

async fn diff(run: &Run, sandbox: &str) -> Outcome<Value> {
    Ok(run
        .context
        .client()?
        .studio()
        .get_environments_by_id_diff(sandbox, RequestOptions::default())
        .await?)
}

fn rows(diff: &Value) -> Vec<Value> {
    diff["changes"].as_array().cloned().unwrap_or_default()
}

/// The changes to release: the named keys (each must exist and be free of conflicts) or every clean change.
fn selection(changes: &[Value], keys: &[String]) -> Outcome<Vec<Value>> {
    if keys.is_empty() {
        return Ok(changes
            .iter()
            .filter(|c| c["conflict"] != json!(true))
            .cloned()
            .collect());
    }
    keys.iter()
        .map(|key| {
            let change = changes
                .iter()
                .find(|c| c["key"] == json!(key))
                .ok_or_else(|| {
                    Failure::new(Exit::NotFound, format!("The sandbox has no change {key:?}"))
                })?;
            if change["conflict"] == json!(true) {
                return Err(Failure::new(
                    Exit::Conflict,
                    format!("{key} changed in the live shop too; resolve it in Studio"),
                ));
            }
            Ok(change.clone())
        })
        .collect()
}

fn confirm(question: &str) -> Outcome<bool> {
    if !std::io::stdin().is_terminal() {
        return Err(Failure::usage(
            "Confirmation needs a terminal; review the diff and pass --yes",
        ));
    }
    eprint!("{question} [y/N] ");
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer)?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
}

fn reviewed(
    diff: &Value,
    keys: &[String],
    revision: Option<&str>,
    undo: Option<&str>,
) -> Outcome<Vec<Value>> {
    if revision.is_some() && diff["lock"]["revision"].as_str() != revision {
        return Err(Failure::new(
            Exit::Conflict,
            "Shop revision changed. Review the diff again",
        ));
    }
    let chosen = if let Some(id) = undo {
        if keys.is_empty() || revision.is_none() {
            return Err(Failure::usage("Select a release, revision and keys"));
        }
        let candidates: Vec<_> = diff["reverts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|row| row["revertId"].as_str() == Some(id))
            .cloned()
            .collect();
        selection(&candidates, keys)?
    } else {
        selection(&rows(diff), keys)?
    };
    if revision.is_some() && chosen.len() > RELEASE_BATCH {
        return Err(Failure::usage(
            "An atomic review can select at most 50 units",
        ));
    }
    Ok(chosen)
}
fn selection_body(change: &Value) -> Value {
    let mut body = json!({"key":change["key"],"digest":change["digest"]});
    if let Some(id) = change["revertId"].as_str() {
        body["revertId"] = json!(id);
    }
    body
}

async fn release(
    run: &Run,
    sandbox: &str,
    keys: &[String],
    yes: bool,
    revision: Option<&str>,
    undo: Option<&str>,
) -> Outcome {
    let diff = diff(run, sandbox).await?;
    let chosen = reviewed(&diff, keys, revision, undo)?;
    if chosen.is_empty() {
        return Err(Failure::new(
            Exit::Findings,
            "Nothing to release: the sandbox has no change free of conflicts",
        ));
    }
    let shop = run.context.require_shop()?;
    if !run.json() {
        for change in &chosen {
            println!(
                "  {} {} {}",
                output::cell(change.get("strategy")),
                output::cell(change.get("key")),
                output::cell(change.get("stagedParts"))
            );
        }
    }
    if !yes
        && !confirm(&format!(
            "{} {} change(s) from {sandbox} in the live shop {shop}?",
            if undo.is_some() { "Revert" } else { "Release" },
            chosen.len()
        ))?
    {
        return Err(Failure::new(
            Exit::Failure,
            "Release cancelled; nothing was published",
        ));
    }
    let client = run.context.client()?;
    let mut releases = Vec::new();
    for batch in chosen.chunks(RELEASE_BATCH) {
        let selections: Vec<Value> = batch.iter().map(selection_body).collect();
        let mut body = json!({"approve":true,"selections":selections});
        if let Some(id) = revision {
            body["revision"] = json!(id);
        }
        let released = client
            .studio()
            .post_environments_by_id_release(sandbox, RequestOptions::json(body))
            .await?;
        releases.push(released);
    }
    if run.json() {
        output::json(&json!({"sandbox": sandbox, "releases": releases}));
    } else {
        println!(
            "Released {} change(s) to {shop} in {} release(s)",
            chosen.len(),
            releases.len()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reversals_require_the_reviewed_revision_and_explicit_unit() {
        let diff = json!({"lock":{"revision":"v1"},"changes":[{"key":"experience","digest":"forward"}],
            "reverts":[{"key":"experience","digest":"undo","revertId":"r1","conflict":false}]});
        let keys = ["experience".into()];
        assert!(reviewed(&diff, &keys, Some("v0"), Some("r1")).is_err());
        assert!(reviewed(&diff, &keys, Some("v1"), Some("r2")).is_err());
        assert!(reviewed(&diff, &[], Some("v1"), Some("r1")).is_err());
        assert_eq!(
            reviewed(&diff, &[], Some("v1"), None).unwrap()[0]["digest"],
            "forward"
        );
        let changes = reviewed(&diff, &keys, Some("v1"), Some("r1")).unwrap();
        assert_eq!(
            selection_body(&changes[0]),
            json!({"key":"experience","digest":"undo","revertId":"r1"})
        );
    }
    #[test]
    fn selection_skips_conflicts_and_checks_named_keys() {
        let changes = [
            json!({"key":"product:a","digest":"1","conflict":false}),
            json!({"key":"settings","digest":"2","conflict":true}),
        ];
        assert_eq!(selection(&changes, &[]).unwrap().len(), 1);
        assert_eq!(
            selection(&changes, &["product:a".into()]).unwrap()[0]["digest"],
            "1"
        );
        assert_eq!(
            selection(&changes, &["settings".into()]).unwrap_err().exit,
            Exit::Conflict
        );
        assert_eq!(
            selection(&changes, &["nope".into()]).unwrap_err().exit,
            Exit::NotFound
        );
    }
}
