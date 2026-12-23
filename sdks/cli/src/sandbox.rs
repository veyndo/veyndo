//! Private sandboxes over the existing staging API: create, list, review the diff, release selected changes with explicit approval, take a release back and read what the shop consisted of after one.
use crate::Run;
use crate::failure::{Exit, Failure, Outcome};
use crate::output::{self, Format, column};
use crate::places::{Places, unanswered, waiting};
use crate::sandbox_units;
use crate::take_back::{TakeBack, take_back};
use clap::Subcommand;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufRead, IsTerminal};
use veyndo_sdk::RequestOptions;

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
Without --key every change is released that waits for nobody, all of them in one release or
none. What the live shop changed meanwhile stays; a place both shops changed is answered with
--mine (live shop) or --other (sandbox), and --yes never answers one. The changes are listed
first and released only after you confirm, or with --yes. The release is bound to what you
reviewed in both shops; a change edited in between is refused (exit 7).")]
    Release {
        /// Sandbox ID
        sandbox: String,
        /// Release only these change keys (repeatable; see `veyndo sandbox diff`)
        #[arg(long = "key", value_name = "KEY")]
        keys: Vec<String>,
        #[command(flatten)]
        places: Places,
        /// Approve without the interactive confirmation
        #[arg(long)]
        yes: bool,
    },
    /// Take a release of the live shop back in one step
    #[command(after_help = "\
The shop returns to what it was before the release. Later changes stay, what the release added
is switched off, and orders, payments, stock and agreements stay as they are. Everything is
listed first. A place that was changed again since is answered with --mine (as it is now) or
--other (before the release); --yes never answers one (exit 7).")]
    TakeBack(TakeBack),
    /// Show what the live shop consisted of after a release
    Contents {
        /// Release ID (see `veyndo sandbox list`)
        release: String,
        /// List every unit of the shop, not only what changed
        #[arg(long)]
        all: bool,
    },
    /// Record what the live shop consists of now, without a release
    Record,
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
            let releases = listed["releases"].as_array().cloned().unwrap_or_default();
            if run.format == Format::Table && !releases.is_empty() {
                let columns = [
                    column("RELEASE", &["/id"]),
                    column("SANDBOX", &["/environment"]),
                    column("CREATED", &["/createdAt"]),
                    column("TAKES BACK", &["/takesBack"]),
                    column("TAKEN BACK", &["/takenBack/at"]),
                    column("CHANGES", &["/selections"]),
                ];
                println!("\n{}", output::table(&releases, &columns));
            }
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
            if run.json() {
                output::json(&diff);
            } else {
                review(&diff, &rows(&diff));
            }
            Ok(())
        }
        SandboxCommand::Release {
            sandbox,
            keys,
            places,
            yes,
        } => release(run, &sandbox, &keys, &places, yes).await,
        SandboxCommand::TakeBack(asked) => take_back(run, asked).await,
        SandboxCommand::Contents { release, all } => contents(run, &release, all).await,
        SandboxCommand::Record => {
            let recorded = run
                .context
                .client()?
                .studio()
                .post_releases(RequestOptions::json(json!({})))
                .await?;
            if run.json() {
                output::json(&recorded);
            } else {
                let id = output::cell(recorded.get("id"));
                let units = output::cell(recorded.get("units"));
                println!("{id} states the live shop with {units} units");
            }
            Ok(())
        }
    }
}

/// What the two sides of a release are called.
const SIDES: (&str, &str) = ("live shop", "sandbox");

/// A change both shops made, with the places they both changed.
fn merged(change: &Value) -> Option<(&str, &Value)> {
    Some((change["key"].as_str()?, change.get("merge")?))
}

fn main_locale(answer: &Value) -> &str {
    answer["mainLocale"].as_str().unwrap_or_default()
}

/// The changes as a table with what each one means for the agreements already made.
fn review(diff: &Value, changes: &[Value]) {
    let main = main_locale(diff);
    let named: Vec<Value> = changes
        .iter()
        .map(|change| sandbox_units::row(change, main))
        .collect();
    let columns = [
        column("KIND", &["/kind"]),
        column("NAME", &["/name"]),
        column("CONFLICT", &["/conflict"]),
        column("KEY", &["/key"]),
    ];
    output::rows(Format::Table, diff, &named, &columns);
    for note in sandbox_units::notes(changes, main) {
        println!("{note}");
    }
}

/// What the live shop consisted of after a release or when it was recorded.
async fn contents(run: &Run, release: &str, all: bool) -> Outcome {
    let found = run
        .context
        .client()?
        .studio()
        .get_releases_by_id(release, RequestOptions::default())
        .await?;
    if run.json() {
        output::json(&found);
        return Ok(());
    }
    let units = found["units"].as_array().cloned().unwrap_or_default();
    let needed: Vec<String> = ["capabilities", "apps"]
        .iter()
        .flat_map(|kind| found["requires"][*kind].as_array().into_iter().flatten())
        .map(|one| {
            let part = |name: &str| output::cell(one.get(name));
            format!("{} {}", part("id"), part("version"))
        })
        .collect();
    output::fields(
        Format::Table,
        &found,
        &[
            ("created", output::cell(found.get("createdAt"))),
            ("units", units.len().to_string()),
            ("software", output::cell(found.pointer("/software/version"))),
            ("needs", needed.join(", ")),
            ("digest", output::cell(found.get("digest"))),
        ],
    );
    let removed = found["removed"].as_array().cloned().unwrap_or_default();
    let removed = removed.into_iter().map(|mut unit| {
        unit["change"] = json!("removed");
        unit
    });
    let listed: Vec<Value> = units
        .into_iter()
        .filter(|unit| all || !unit["change"].is_null())
        .chain(removed)
        .map(|unit| sandbox_units::row(&unit, main_locale(&found)))
        .collect();
    println!();
    output::rows(
        Format::Table,
        &found,
        &listed,
        &[
            column("KIND", &["/kind"]),
            column("NAME", &["/name"]),
            column("CHANGE", &["/change"]),
            column("KEY", &["/key"]),
        ],
    );
    Ok(())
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

/// Whether a change waits for a person: somebody changed the same places in the live shop, or it cannot be shown whole.
fn waits(change: &Value, decided: &BTreeMap<String, Value>) -> bool {
    let key = change["key"].as_str().unwrap_or_default();
    match change.get("merge") {
        Some(merge) => !waiting(key, merge, decided.get(key), SIDES).is_empty(),
        None => change["conflict"] == json!(true),
    }
}

/// The changes to release: the named keys, which must exist, or every change that waits for nobody.
fn selection(
    changes: &[Value],
    keys: &[String],
    decided: &BTreeMap<String, Value>,
) -> Outcome<Vec<Value>> {
    if keys.is_empty() {
        return Ok(changes
            .iter()
            .filter(|c| !waits(c, decided))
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
            if change["conflict"] == json!(true) && change.get("merge").is_none() {
                return Err(Failure::new(
                    Exit::Conflict,
                    format!(
                        "{key} changed in the live shop too, and your role may not see both sides"
                    ),
                ));
            }
            Ok(change.clone())
        })
        .collect()
}

/// Asks the person at the terminal.
pub fn confirm(question: &str) -> Outcome<bool> {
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

async fn release(run: &Run, sandbox: &str, keys: &[String], places: &Places, yes: bool) -> Outcome {
    let diff = diff(run, sandbox).await?;
    let changes = rows(&diff);
    let merges = changes.iter().filter_map(merged);
    let decided = places.decisions(merges)?;
    let chosen = selection(&changes, keys, &decided)?;
    let open: Vec<String> = if keys.is_empty() { &changes } else { &chosen }
        .iter()
        .filter_map(merged)
        .flat_map(|(key, merge)| waiting(key, merge, decided.get(key), SIDES))
        .collect();
    for line in &open {
        output::note(line);
    }
    if !keys.is_empty() && !open.is_empty() {
        return Err(unanswered(&open));
    }
    if chosen.is_empty() {
        return Err(Failure::new(
            Exit::Findings,
            "Nothing to release: the sandbox has no change that waits for nobody",
        ));
    }
    let limit = diff["limit"].as_u64().unwrap_or(u64::MAX);
    if chosen.len() as u64 > limit {
        return Err(Failure::usage(format!(
            "A release publishes at most {limit} changes and this one has {}; choose with --key and keep in one release what belongs together",
            chosen.len()
        )));
    }
    let shop = run.context.require_shop()?;
    if !run.json() {
        review(&diff, &chosen);
    }
    if !yes
        && !confirm(&format!(
            "Release {} change(s) from {sandbox} to the live shop {shop}?",
            chosen.len()
        ))?
    {
        return Err(Failure::new(
            Exit::Failure,
            "Release cancelled; nothing was published",
        ));
    }
    let selections: Vec<Value> = chosen
        .iter()
        .map(|c| {
            let mut selected = json!({"key": c["key"], "digest": c["digest"], "live": c["live"]});
            if let Some(decided) = c["key"].as_str().and_then(|key| decided.get(key)) {
                selected["decisions"] = decided.clone();
            }
            selected
        })
        .collect();
    let released = run
        .context
        .client()?
        .studio()
        .post_environments_by_id_release(
            sandbox,
            RequestOptions::json(json!({"approve": true, "selections": selections})),
        )
        .await?;
    if run.json() {
        output::json(&json!({"sandbox": sandbox, "releases": [released]}));
    } else {
        println!(
            "Released {} change(s) to {shop} as {}",
            chosen.len(),
            output::cell(released.get("id"))
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_both_shops_made_waits_until_every_place_is_answered() {
        let merge =
            json!({"revision": 0, "conflicts": [{"pointer": "/name", "human": "a", "ai": "b"}]});
        let changes = [
            json!({"key":"product:a","digest":"1","conflict":true,"merge":merge}),
            json!({"key":"product:b","digest":"2","conflict":true,"merge":{"revision":0,"conflicts":[]}}),
        ];
        let keys = |decided: &BTreeMap<String, Value>| -> Vec<Value> {
            let chosen = selection(&changes, &[], decided).unwrap();
            chosen.iter().map(|c| c["key"].clone()).collect()
        };
        assert_eq!(keys(&BTreeMap::new()), ["product:b"]);
        let decided = json!({"revision": 0, "decisions": {"/name": "ai"}});
        let decided = BTreeMap::from([("product:a".to_owned(), decided)]);
        assert_eq!(keys(&decided), ["product:a", "product:b"]);
    }

    #[test]
    fn selection_skips_conflicts_and_checks_named_keys() {
        let selection =
            |changes: &[Value], keys: &[String]| super::selection(changes, keys, &BTreeMap::new());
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
