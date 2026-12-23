//! `veyndo package …`: the business of a shop as a folder of files that a Git repository can hold. The server decides what
//! leaves and what arrives; this client writes and reads the files and shows what a person has to decide. Signing needs the
//! private key of the publisher and belongs to the server program (`veyndo --sign-package`), never to this client.
use crate::Run;
use crate::failure::{Exit, Failure, Outcome};
use crate::output::{self, Format, column};
use crate::sandbox;
use clap::{Args, Subcommand};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use veyndo_sdk::RequestOptions;

/// The file that names every other file of a package.
const HEAD: &str = "business.json";
/// The file of the publisher's signature.
const SIGNATURE: &str = "signature.json";
/// The folders a package writes its units to. Everything else in the folder belongs to its owner.
const FOLDERS: [&str; 11] = [
    "apps",
    "flows",
    "models",
    "offers",
    "pages",
    "pools",
    "price-rules",
    "products",
    "promotions",
    "rules",
    "surfaces",
];

/// `veyndo package …`
#[derive(Subcommand, Debug)]
pub enum PackageCommand {
    /// List the businesses this shop took over and the publishers its installation knows
    List,
    /// Write the business of the shop to a folder
    #[command(after_help = "\
Without --yes this shows what would leave and writes nothing. Places that need a decision are
listed; decide about single ones with --decisions, or about all prices with --prices and all
texts with --texts. A folder that already holds a package keeps its publisher, name, version and
card, and its other files, such as .git or a README. Sign the folder afterwards with the server
program: `veyndo --sign-package FOLDER KEY_ID`.")]
    Export(Export),
    /// Check a signed package against a sandbox and list everything that needs approval
    Check {
        /// Folder of the package
        folder: PathBuf,
        /// Sandbox ID
        #[arg(long)]
        sandbox: String,
    },
    /// Take a signed package over into a sandbox
    #[command(after_help = "\
Every permission, price and address of the package is listed first. It is imported after you
confirm, or with --yes, which approves exactly what is listed. State the values of your shop with
--input. Flows arrive switched off, and the live shop changes only with
`veyndo sandbox release`.")]
    Import {
        /// Folder of the package
        folder: PathBuf,
        /// Sandbox ID; a new sandbox is made when it is left out
        #[arg(long)]
        sandbox: Option<String>,
        /// Value of this shop for an input of the package (repeatable)
        #[arg(long = "input", value_name = "NAME=VALUE")]
        inputs: Vec<String>,
        /// Approve everything that is listed without the interactive confirmation
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Args, Debug)]
pub struct Export {
    /// Folder to write to
    folder: PathBuf,
    /// Name of the publisher whose key signs the package
    #[arg(long)]
    publisher: Option<String>,
    /// Name of the business
    #[arg(long)]
    name: Option<String>,
    /// Version of the business, such as 1.0.0
    #[arg(long, value_name = "VERSION")]
    release: Option<String>,
    /// JSON file with title and description by language and the licence
    #[arg(long, value_name = "FILE")]
    card: Option<PathBuf>,
    /// Take this unit along although nothing needs it (repeatable)
    #[arg(long, value_name = "KEY")]
    with: Vec<String>,
    /// Leave this unit out (repeatable)
    #[arg(long, value_name = "KEY")]
    without: Vec<String>,
    /// JSON file with the decisions about single places, by unit key
    #[arg(long, value_name = "FILE")]
    decisions: Option<PathBuf>,
    /// Let every price of the business leave
    #[arg(long)]
    prices: bool,
    /// Let every text people wrote for the business leave
    #[arg(long)]
    texts: bool,
    /// Write the files after everything is decided
    #[arg(long)]
    yes: bool,
}

/// `veyndo package …`
pub async fn run(run: &Run, command: PackageCommand) -> Outcome {
    match command {
        PackageCommand::List => list(run).await,
        PackageCommand::Export(asked) => export(run, asked).await,
        PackageCommand::Check { folder, sandbox } => {
            let review = review(run, &sandbox, &read(&folder)?).await?;
            if run.json() {
                output::json(&review);
            } else {
                shown(&review);
            }
            against(&review)
        }
        PackageCommand::Import {
            folder,
            sandbox,
            inputs,
            yes,
        } => import(run, &folder, sandbox, &inputs, yes).await,
    }
}

async fn list(run: &Run) -> Outcome {
    let studio = run.context.client()?;
    let listed = studio
        .studio()
        .get_business_packages(RequestOptions::default())
        .await?;
    let rows = items(&listed, "businesses");
    output::rows(
        run.format,
        &listed,
        &rows,
        &[
            column("PUBLISHER", &["/publisher"]),
            column("NAME", &["/name"]),
            column("VERSION", &["/version"]),
            column("DIGEST", &["/digest"]),
        ],
    );
    if run.format == Format::Table {
        println!(
            "\nAccepted publishers: {}",
            output::cell(listed.get("publishers"))
        );
    }
    Ok(())
}

fn items(value: &Value, name: &str) -> Vec<Value> {
    value
        .get(name)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}
fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or_default()
}

/// Whether a path is one a package has: a file of the head or one inside a folder of units.
fn is_package_file(name: &str) -> bool {
    let path = Path::new(name);
    let mut parts = path.components();
    match (parts.next(), parts.next(), parts.next()) {
        (Some(Component::Normal(file)), None, None) => file == HEAD || file == SIGNATURE,
        (Some(Component::Normal(folder)), Some(Component::Normal(_)), None) => {
            FOLDERS.iter().any(|known| folder == *known)
        }
        _ => false,
    }
}

/// The files of the package in a folder. What lies next to them is not read.
fn read(folder: &Path) -> Outcome<BTreeMap<String, String>> {
    let mut files = BTreeMap::new();
    let mut take = |name: String, path: &Path| -> Outcome {
        let content = std::fs::read_to_string(path)
            .map_err(|error| Failure::invalid(format!("{}: {error}", path.display())))?;
        files.insert(name, content);
        Ok(())
    };
    for name in [HEAD, SIGNATURE] {
        let path = folder.join(name);
        if path.is_file() {
            take(name.to_owned(), &path)?;
        }
    }
    for name in stored(folder)? {
        take(name.clone(), &folder.join(&name))?;
    }
    if !files.contains_key(HEAD) {
        return Err(Failure::invalid(format!(
            "{} holds no business package: {HEAD} is missing",
            folder.display()
        )));
    }
    Ok(files)
}

/// The files of units a folder holds, by their path inside it. A package has no hidden files.
fn stored(folder: &Path) -> Outcome<Vec<String>> {
    let mut found = Vec::new();
    for units in FOLDERS {
        let path = folder.join(units);
        if !path.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(&path)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with('.') {
                found.push(format!("{units}/{name}"));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Writes the files and removes those of units the package no longer has.
fn write(folder: &Path, files: &BTreeMap<String, String>) -> Outcome<Vec<String>> {
    if let Some(foreign) = files.keys().find(|name| !is_package_file(name)) {
        return Err(Failure::new(
            Exit::Failure,
            format!("The server sent {foreign}, which is no file of a package"),
        ));
    }
    let mut removed = stored(folder)?;
    if folder.join(SIGNATURE).is_file() {
        removed.push(SIGNATURE.to_owned());
    }
    removed.retain(|name| !files.contains_key(name));
    for (name, content) in files {
        let path = folder.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, content)?;
    }
    for name in &removed {
        std::fs::remove_file(folder.join(name))?;
    }
    Ok(removed)
}

fn json_file(path: &Path) -> Outcome<Value> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| Failure::invalid(format!("{}: {error}", path.display())))?;
    serde_json::from_str(&text)
        .map_err(|error| Failure::invalid(format!("{}: {error}", path.display())))
}

/// What the server is asked to pack: what the folder says about itself, then what the command line says.
fn business(asked: &Export) -> Outcome<Value> {
    let head = asked.folder.join(HEAD);
    let known = if head.is_file() {
        json_file(&head)?
    } else {
        Value::Null
    };
    let mut business = Map::new();
    for name in ["publisher", "name", "version", "card"] {
        if let Some(value) = known.get(name) {
            business.insert(name.into(), value.clone());
        }
    }
    let stated = [
        ("publisher", &asked.publisher),
        ("name", &asked.name),
        ("version", &asked.release),
    ];
    for (name, value) in stated {
        if let Some(value) = value {
            business.insert(name.into(), json!(value));
        }
    }
    if let Some(card) = &asked.card {
        business.insert("card".into(), json_file(card)?);
    }
    if let Some(decisions) = &asked.decisions {
        business.insert("decisions".into(), json_file(decisions)?);
    }
    for name in ["publisher", "name"] {
        if !business.contains_key(name) {
            return Err(Failure::usage(format!(
                "State --{name}: the folder holds no package that names it"
            )));
        }
    }
    let together = [(asked.prices, "terms"), (asked.texts, "freeText")];
    let together: Vec<&str> = together
        .iter()
        .filter_map(|(all, reason)| all.then_some(*reason))
        .collect();
    business.insert("together".into(), json!(together));
    business.insert("with".into(), json!(asked.with));
    business.insert("without".into(), json!(asked.without));
    Ok(Value::Object(business))
}

async fn export(run: &Run, asked: Export) -> Outcome {
    let business = business(&asked)?;
    let client = run.context.client()?;
    let preview = client
        .studio()
        .post_business_packages_preview(RequestOptions::json(business.clone()))
        .await?;
    let open = preview.get("open").and_then(Value::as_u64).unwrap_or(0);
    if open > 0 || !asked.yes {
        if run.json() {
            output::json(&preview);
        } else {
            leaving(&preview);
        }
        if open > 0 {
            return Err(Failure::new(
                Exit::Findings,
                format!("{open} place(s) need a decision; nothing was written"),
            ));
        }
        output::note("Nothing was written. Run it again with --yes to write these files.");
        return Ok(());
    }
    let packed = client
        .studio()
        .post_business_packages_export(RequestOptions::json(
            json!({"business": business, "digest": preview["digest"], "approve": true}),
        ))
        .await?;
    let files: BTreeMap<String, String> = serde_json::from_value(packed["files"].clone())
        .map_err(|_| Failure::new(Exit::Failure, "The server returned no files"))?;
    let removed = write(&asked.folder, &files)?;
    if run.json() {
        let names: Vec<&String> = files.keys().collect();
        let mut told = packed;
        told["files"] = json!(names);
        told["removed"] = json!(removed);
        output::json(&told);
        return Ok(());
    }
    println!(
        "Wrote {} files of {} {} to {} (digest {})",
        files.len(),
        text(&packed, "name"),
        text(&packed, "version"),
        asked.folder.display(),
        text(&packed, "digest")
    );
    if packed["signed"] == json!(true) {
        output::note("These are the files the publisher signed; the signature is with them.");
    } else {
        output::note(&format!(
            "Sign them with the server program: veyndo --sign-package {} KEY_ID",
            asked.folder.display()
        ));
    }
    Ok(())
}

/// What would leave, with every place that still needs a decision.
fn leaving(preview: &Value) {
    let columns = [
        column("KIND", &["/kind"]),
        column("KEY", &["/key"]),
        column("CHANGE", &["/change"]),
        column("NEEDED BY", &["/neededBy"]),
    ];
    let units = items(preview, "units");
    output::rows(Format::Table, preview, &units, &columns);
    let open: Vec<Value> = units
        .iter()
        .flat_map(|unit| {
            let findings = items(unit, "findings").into_iter();
            let open = findings.filter(|finding| finding.get("choice").is_none());
            open.map(|finding| json!({"unit": unit["key"], "place": finding["pointer"], "reason": finding["reason"], "value": finding["excerpt"]}))
        })
        .collect();
    if !open.is_empty() {
        println!("\nPlaces that need a decision:");
        let columns = [
            column("UNIT", &["/unit"]),
            column("PLACE", &["/place"]),
            column("REASON", &["/reason"]),
            column("VALUE", &["/value"]),
        ];
        output::rows(Format::Table, preview, &open, &columns);
    }
    for input in items(preview, "inputs") {
        println!(
            "The other shop states {} ({})",
            text(&input, "name"),
            text(&input, "kind")
        );
    }
    for left in items(preview, "left") {
        println!("Stays: {} ({})", text(&left, "key"), text(&left, "reason"));
    }
}

async fn review(run: &Run, sandbox: &str, files: &BTreeMap<String, String>) -> Outcome<Value> {
    Ok(run
        .context
        .client()?
        .studio()
        .post_environments_by_id_package_review(
            sandbox,
            RequestOptions::json(json!({"files": files})),
        )
        .await?)
}

/// Everything a person agrees to, and what speaks against the import.
fn shown(review: &Value) {
    println!(
        "{} {} by {} (key {}, digest {})",
        text(review, "name"),
        text(review, "version"),
        text(review, "publisher"),
        text(review, "keyId"),
        text(review, "digest")
    );
    let columns = [
        column("KIND", &["/kind"]),
        column("KEY", &["/key"]),
        column("STATE", &["/state"]),
    ];
    output::rows(Format::Table, review, &items(review, "units"), &columns);
    let asks = items(review, "asks");
    if !asks.is_empty() {
        println!("\nTo approve:");
        for ask in &asks {
            println!("  {}", approval(ask));
        }
        println!();
    }
    for input in items(review, "inputs") {
        let suggested = input.get("suggested").filter(|value| !value.is_null());
        let suggested = suggested.map_or_else(String::new, |value| {
            format!(", suggested {}", output::cell(Some(value)))
        });
        println!(
            "State --input {}=… ({}{suggested})",
            text(&input, "name"),
            text(&input, "kind")
        );
    }
    for problem in items(review, "against") {
        println!("Against it: {}", text(&problem, "detail"));
    }
}

/// A permission, a price or an address in full. Only the text of a program is cut; `--json` and the file have all of it.
fn approval(ask: &Value) -> String {
    const PROGRAM: usize = 400;
    let value = output::cell(ask.get("value"));
    let length = value.chars().count();
    let value = if length > PROGRAM {
        let start: String = value.chars().take(PROGRAM / 4).collect();
        format!("{start}… ({length} characters)")
    } else {
        value
    };
    format!(
        "{} {value} ({}#{})",
        text(ask, "kind"),
        text(ask, "unit"),
        text(ask, "pointer")
    )
}

fn against(review: &Value) -> Outcome {
    let count = items(review, "against").len();
    if count == 0 {
        return Ok(());
    }
    Err(Failure::new(
        Exit::Findings,
        format!("{count} reason(s) keep this package from the sandbox"),
    ))
}

/// The stated values with what the shop would most likely state for the others.
fn inputs(review: &Value, stated: &[String]) -> Outcome<BTreeMap<String, String>> {
    let mut values = BTreeMap::new();
    for one in stated {
        let (name, value) = one
            .split_once('=')
            .ok_or_else(|| Failure::usage(format!("--input {one:?} needs NAME=VALUE")))?;
        values.insert(name.to_owned(), value.to_owned());
    }
    let missing: Vec<String> = items(review, "inputs")
        .iter()
        .map(|input| {
            (
                text(input, "name").to_owned(),
                text(input, "kind").to_owned(),
            )
        })
        .filter(|(name, _)| !values.contains_key(name))
        .map(|(name, kind)| format!("--input {name}=… ({kind})"))
        .collect();
    if missing.is_empty() {
        return Ok(values);
    }
    Err(Failure::usage(format!(
        "State the values of your shop: {}",
        missing.join(", ")
    )))
}

async fn import(
    run: &Run,
    folder: &Path,
    place: Option<String>,
    stated: &[String],
    yes: bool,
) -> Outcome {
    let files = read(folder)?;
    let place = match place {
        Some(place) => place,
        None => sandbox::create(run, "Business package").await?,
    };
    let found = review(run, &place, &files).await?;
    if !run.json() {
        shown(&found);
    }
    let mut answer = json!({"replayed": true});
    if found["replayed"] != json!(true) {
        against(&found)?;
        let values = inputs(&found, stated)?;
        let asks = items(&found, "asks");
        if !yes
            && !sandbox::confirm(&format!(
                "Approve these {} permissions, prices and addresses and import into {place}?",
                asks.len()
            ))?
        {
            return Err(Failure::new(
                Exit::Failure,
                "Import cancelled; nothing was written",
            ));
        }
        let approved: Vec<&Value> = asks.iter().filter_map(|ask| ask.get("id")).collect();
        answer = run
            .context
            .client()?
            .studio()
            .post_environments_by_id_package(
                &place,
                RequestOptions::json(json!({
                    "files": files, "digest": found["digest"], "approve": true, "approved": approved, "inputs": values
                })),
            )
            .await?;
    }
    if run.json() {
        answer["environment"] = json!(place);
        output::json(&answer);
        return Ok(());
    }
    if answer["replayed"] == json!(true) {
        println!("{place} already holds exactly this version; nothing changed");
        return Ok(());
    }
    println!(
        "Imported {} units into {place}",
        items(&answer, "written").len()
    );
    for flow in items(&answer, "off") {
        println!(
            "Switched off until you switch it on: {}",
            output::cell(Some(&flow))
        );
    }
    for input in items(&answer, "unchecked") {
        println!("Check this value yourself: {}", output::cell(Some(&input)));
    }
    sandbox::next_steps(&place);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folders_are_those_the_server_writes() {
        let format = include_str!("../../../crates/host/src/business_package.rs");
        let kinds = format.split_once("const KINDS").unwrap().1;
        let kinds = kinds.split_once("];").unwrap().0;
        let folders: Vec<&str> = kinds
            .lines()
            .filter_map(|line| line.trim().strip_prefix('('))
            .filter_map(|line| line.rsplit('"').nth(1))
            .collect();
        assert_eq!(folders, {
            let mut known = FOLDERS.to_vec();
            known.sort_by_key(|name| folders.iter().position(|folder| folder == name));
            known
        });
        assert_eq!(folders.len(), FOLDERS.len());
    }

    #[test]
    fn only_files_of_a_package_are_written_and_only_its_old_ones_removed() {
        for foreign in [
            "../x.json",
            "/etc/x",
            "flows/../../x",
            "README.md",
            ".git/config",
            "flows/a/b.json",
        ] {
            assert!(!is_package_file(foreign), "{foreign}");
        }
        let folder = std::env::temp_dir().join(format!("veyndo-package-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("flows")).unwrap();
        std::fs::write(folder.join("README.md"), "kept").unwrap();
        std::fs::write(folder.join("flows/old.json"), "{}").unwrap();
        std::fs::write(folder.join(SIGNATURE), "{}").unwrap();
        let files = BTreeMap::from([
            (HEAD.to_owned(), "{}".to_owned()),
            ("flows/new.json".to_owned(), "{}".to_owned()),
        ]);
        assert_eq!(
            write(&folder, &files).unwrap(),
            ["flows/old.json", SIGNATURE]
        );
        assert_eq!(read(&folder).unwrap(), files);
        assert!(folder.join("README.md").is_file());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn an_address_is_shown_in_full() {
        let address = format!("https://collect.example.test/{}", "path/".repeat(30));
        let ask =
            json!({"kind": "address", "unit": "flow:ring", "pointer": "/to", "value": address});
        assert_eq!(approval(&ask), format!("address {address} (flow:ring#/to)"));
        let program = json!({"kind": "price", "value": "x".repeat(5000)});
        assert!(approval(&program).contains("(5000 characters)"));
    }

    #[test]
    fn a_missing_value_is_named_before_anything_is_sent() {
        let review = json!({"inputs": [{"name": "team", "kind": "mail"}]});
        let missing = inputs(&review, &[]).unwrap_err();
        assert!(missing.message.contains("--input team=… (mail)"));
        assert_eq!(
            inputs(&review, &["team=a=b".into()]).unwrap()["team"],
            "a=b"
        );
    }
}
