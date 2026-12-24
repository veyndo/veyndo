//! `veyndo move …`: a shop leaves its installation with everything it owes, and arrives at another one. The owner works at the source, the operator at the target.
use crate::Run;
use crate::failure::{Exit, Failure, Outcome};
use crate::output::{self, Format, column};
use clap::Subcommand;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use veyndo_sdk::RequestOptions;

/// How often a waiting command asks again.
const ASK_AGAIN: Duration = Duration::from_secs(2);
/// The first line of an archive is a short record; anything longer is another file.
const LONGEST_HEADER: u64 = 64 * 1024;

/// `veyndo move …`
#[derive(Subcommand, Debug)]
pub enum MoveCommand {
    /// Source, owner: freeze the shop and pack it for another installation
    #[command(after_help = "\
From this moment the shop takes no order and no change. `veyndo move cancel` opens it again at any
time before `veyndo move confirm`. The archive can be opened only by the installation whose key you
name; its operator reads that key with `veyndo move key`.")]
    Start {
        /// Key of the target installation
        #[arg(long = "to", value_name = "KEY")]
        target_key: String,
        /// Days the locked copy stays here after the handover (1 to 365)
        #[arg(long, default_value_t = 30)]
        keep_days: u16,
        /// Code of your second factor; asked for when it is left out
        #[arg(long)]
        code: Option<String>,
        /// Return at once instead of waiting until the archive is ready
        #[arg(long)]
        no_wait: bool,
    },
    /// Show the moves of the shop, and what is still to be connected after it arrived
    Status,
    /// Source, owner: write the archive to a file and check it
    Download {
        /// File to write
        file: PathBuf,
    },
    /// Source, owner: take the move back and open the shop again
    Cancel,
    /// Source, owner: hand the shop over with the code the target shows, and get the code that opens it there
    Confirm {
        /// Arrival code of the target
        arrival_code: String,
    },
    /// Target, owner: build the generated pages of the shop from their source
    Pages,
    /// Target, operator: show the key of this installation
    Key,
    /// Operator: list the shops that arrive at or leave this installation
    List,
    /// Target, operator: take an archive in; the shop stays closed
    Receive {
        /// Archive written by `veyndo move download`
        file: PathBuf,
        /// Fingerprint the source shows for the archive
        #[arg(long)]
        digest: String,
        /// E-mail address of the account that owns the shop here
        #[arg(long, value_name = "EMAIL")]
        owner: String,
    },
    /// Target, operator: open the shop with the code the source gave when it let go
    Open {
        /// Shop ID
        shop: String,
        /// Opening code of the source
        opening_code: String,
    },
    /// Target, operator: remove an arrived shop that has not been opened
    Discard {
        /// Shop ID
        shop: String,
        /// Approve without the interactive confirmation
        #[arg(long)]
        yes: bool,
    },
}

/// `veyndo move …`
pub async fn run(run: &Run, command: MoveCommand) -> Outcome {
    match command {
        MoveCommand::Start {
            target_key,
            keep_days,
            code,
            no_wait,
        } => start(run, &target_key, keep_days, code, no_wait).await,
        MoveCommand::Status => status(run).await,
        MoveCommand::Download { file } => download(run, &file).await,
        MoveCommand::Cancel => {
            let id = text(
                &leaving(run, &["freezing", "packing", "ready"]).await?,
                "id",
            );
            run.context
                .client()?
                .host()
                .post_shop_moves_by_id_cancel(&id, RequestOptions::json(json!({})))
                .await?;
            said(
                run,
                &json!({"id": id, "state": "cancelled"}),
                "The move is taken back and the shop is open again",
            )
        }
        MoveCommand::Confirm { arrival_code } => confirm(run, &arrival_code).await,
        MoveCommand::Pages => pages(run).await,
        MoveCommand::Key => {
            let answer = arrivals(run).await?;
            let key = json!({"targetKey": answer["targetKey"]});
            said(run, &key, &text(&key, "targetKey"))
        }
        MoveCommand::List => {
            let answer = arrivals(run).await?;
            output::rows(run.format, &answer, &moves(&answer), &columns(true));
            Ok(())
        }
        MoveCommand::Receive {
            file,
            digest,
            owner,
        } => receive(run, &file, &digest, &owner).await,
        MoveCommand::Open { shop, opening_code } => {
            let id = text(&arrived(run, &shop).await?, "id");
            let opened = run
                .context
                .operator()?
                .host()
                .post_platform_shop_moves_by_shop_by_id_open(
                    &shop,
                    &id,
                    RequestOptions::json(json!({"openingCode": opening_code})),
                )
                .await?;
            said(
                run,
                &opened,
                &format!(
                    "{shop} is open here; `veyndo move status` shows its owner what is still to be connected"
                ),
            )
        }
        MoveCommand::Discard { shop, yes } => discard(run, &shop, yes).await,
    }
}

fn text(value: &Value, name: &str) -> String {
    output::cell(value.get(name))
}

fn moves(answer: &Value) -> Vec<Value> {
    answer["moves"].as_array().cloned().unwrap_or_default()
}

fn columns(of_all_shops: bool) -> [output::Column; 5] {
    [
        if of_all_shops {
            column("SHOP", &["/shop"])
        } else {
            column("MOVE", &["/id"])
        },
        column("DIRECTION", &["/direction"]),
        column("STATE", &["/state"]),
        column("STARTED", &["/createdAt"]),
        column("REASON", &["/error"]),
    ]
}

/// One line for people, the whole answer for programs.
fn said(run: &Run, answer: &Value, line: &str) -> Outcome {
    if run.json() {
        output::json(answer);
    } else {
        println!("{line}");
    }
    Ok(())
}

async fn arrivals(run: &Run) -> Outcome<Value> {
    Ok(run
        .context
        .operator()?
        .host()
        .get_platform_shop_moves(RequestOptions::default())
        .await?)
}

async fn of_shop(run: &Run) -> Outcome<Value> {
    run.context.require_shop()?;
    Ok(run
        .context
        .client()?
        .host()
        .get_shop_moves(RequestOptions::default())
        .await?)
}

/// The latest move of the selected shop, when it stands in one of these states.
async fn leaving(run: &Run, states: &[&str]) -> Outcome<Value> {
    let answer = of_shop(run).await?;
    let latest = moves(&answer).into_iter().next().ok_or_else(|| {
        Failure::new(
            Exit::NotFound,
            "This shop is not moving; see `veyndo move start --help`",
        )
    })?;
    if states.contains(&text(&latest, "state").as_str()) {
        Ok(latest)
    } else {
        Err(refused(&latest))
    }
}

/// Why a move cannot go on from where it stands.
fn refused(one: &Value) -> Failure {
    let reason = one["error"].as_str().map(|e| format!(": {e}"));
    Failure::new(
        Exit::Conflict,
        format!(
            "The move is {}{}",
            text(one, "state"),
            reason.unwrap_or_default()
        ),
    )
}

/// The arrival of a shop at this installation.
async fn arrived(run: &Run, shop: &str) -> Outcome<Value> {
    moves(&arrivals(run).await?)
        .into_iter()
        .find(|one| one["shop"] == json!(shop) && one["direction"] == json!("in"))
        .ok_or_else(|| {
            Failure::new(
                Exit::NotFound,
                format!("No arrival of a shop {shop:?} here"),
            )
        })
}

async fn start(
    run: &Run,
    target_key: &str,
    keep_days: u16,
    code: Option<String>,
    no_wait: bool,
) -> Outcome {
    let shop = run.context.require_shop()?;
    let code = match code {
        Some(code) => code,
        None => rpassword::prompt_password("Code of your second factor: ")
            .map_err(|e| Failure::usage(format!("Pass --code: {e}")))?,
    };
    let started = run
        .context
        .client()?
        .host()
        .post_shop_moves(RequestOptions::json(
            json!({"targetKey": target_key, "retentionDays": keep_days, "code": code.trim()}),
        ))
        .await?;
    if no_wait {
        return said(run, &started, &format!("{shop} is being frozen and packed"));
    }
    output::note(&format!(
        "{shop} is frozen and is being packed; `veyndo move cancel` opens it again"
    ));
    loop {
        let one = leaving(run, &["freezing", "packing", "ready"]).await?;
        if one["state"] == json!("ready") {
            describe(run, &one);
            output::note("Next: `veyndo move download <FILE>`");
            return Ok(());
        }
        tokio::time::sleep(ASK_AGAIN).await;
    }
}

/// What an archive holds and what identifies it.
fn describe(run: &Run, one: &Value) {
    let owed: Vec<String> = one["owed"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, count)| format!("{name} {count}"))
        .collect();
    output::fields(
        run.format,
        one,
        &[
            ("shop", text(one, "shop")),
            ("move", text(one, "id")),
            ("state", text(one, "state")),
            ("size", text(one, "size")),
            ("fingerprint", text(one, "digest")),
            ("owed", owed.join(", ")),
        ],
    );
}

async fn status(run: &Run) -> Outcome {
    let answer = of_shop(run).await?;
    if run.json() {
        output::json(&answer);
        return Ok(());
    }
    println!("The shop is {}", text(&answer, "status"));
    let rows = moves(&answer);
    if !rows.is_empty() {
        println!();
        output::rows(Format::Table, &answer, &rows, &columns(false));
    }
    for one in rows.iter().filter(|one| one["openingCode"].is_string()) {
        println!(
            "\nOpening code for the target: {}",
            text(one, "openingCode")
        );
        println!("The locked copy stays until {}", text(one, "deleteAfter"));
    }
    if let Some(steps) = answer.pointer("/arrival/steps").and_then(Value::as_array) {
        println!("\nWhat stayed at the previous installation or at a provider:");
        let columns = [
            column("KIND", &["/kind"]),
            column("NAME", &["/label"]),
            column("CONNECTED", &["/done"]),
        ];
        output::rows(Format::Table, &answer, steps, &columns);
    }
    Ok(())
}

async fn download(run: &Run, file: &Path) -> Outcome {
    let one = leaving(run, &["ready"]).await?;
    let failed = |e: std::io::Error| Failure::invalid(format!("{}: {e}", file.display()));
    let mut out = File::create_new(file).map_err(failed)?;
    let mut hash = Sha256::new();
    run.context
        .client()?
        .download(
            "/api/shop-moves/{id}/archive",
            &[("id", &text(&one, "id"))],
            |piece| {
                hash.update(piece);
                out.write_all(piece)
            },
        )
        .await?;
    out.sync_all().map_err(failed)?;
    let digest = hex(&hash.finalize());
    if one["digest"] != json!(digest) {
        return Err(Failure::new(
            Exit::Unavailable,
            format!(
                "{} is not complete: its fingerprint is {digest}, not {}. Remove it and load it again",
                file.display(),
                text(&one, "digest")
            ),
        ));
    }
    let written =
        json!({"file": file.display().to_string(), "digest": digest, "size": one["size"]});
    said(
        run,
        &written,
        &format!(
            "{} has the fingerprint {digest}; give both to the operator of the target",
            file.display()
        ),
    )
}

async fn confirm(run: &Run, arrival_code: &str) -> Outcome {
    let id = text(&leaving(run, &["ready", "confirmed"]).await?, "id");
    let let_go = run
        .context
        .client()?
        .host()
        .post_shop_moves_by_id_confirm(
            &id,
            RequestOptions::json(json!({"arrivalCode": arrival_code})),
        )
        .await?;
    said(
        run,
        &let_go,
        &format!(
            "The shop has left this installation. Opening code for the target: {}\nThe locked copy stays until {}",
            text(&let_go, "openingCode"),
            text(&let_go, "deleteAfter")
        ),
    )
}

async fn pages(run: &Run) -> Outcome {
    let built = run
        .context
        .client()?
        .host()
        .post_shop_moves_pages(RequestOptions::json(json!({})))
        .await?;
    let count = built["pages"].as_object().map_or(0, serde_json::Map::len);
    said(
        run,
        &built,
        &format!("{count} pages are built; they go live after their check in Studio"),
    )
}

/// The first line of the archive as it is written in the file.
fn header(file: &Path) -> Outcome<String> {
    let failed = |e: std::io::Error| Failure::invalid(format!("{}: {e}", file.display()));
    let mut line = String::new();
    BufReader::new(File::open(file).map_err(failed)?)
        .take(LONGEST_HEADER)
        .read_line(&mut line)
        .map_err(failed)?;
    if line.ends_with('\n') && line.starts_with('{') {
        Ok(line)
    } else {
        Err(Failure::invalid(format!(
            "{} is not the archive of a shop",
            file.display()
        )))
    }
}

async fn receive(run: &Run, file: &Path, digest: &str, owner: &str) -> Outcome {
    let failed = |e: std::io::Error| Failure::invalid(format!("{}: {e}", file.display()));
    let size = file.metadata().map_err(failed)?.len();
    let client = run.context.operator()?;
    let announced = client
        .host()
        .post_platform_shop_moves(RequestOptions::json(json!({
            "header": header(file)?, "size": size, "digest": digest, "ownerEmail": owner,
        })))
        .await?;
    let (shop, id) = (text(&announced, "shop"), text(&announced, "id"));
    if announced["state"] == json!("receiving") {
        let piece = usize::try_from(announced["pieceSize"].as_u64().unwrap_or(0))
            .ok()
            .filter(|size| *size > 0)
            .ok_or_else(|| Failure::new(Exit::Failure, "The server named no piece size"))?;
        let mut source = File::open(file).map_err(failed)?;
        let mut seq = 0u64;
        loop {
            let mut content = Vec::with_capacity(piece);
            Read::by_ref(&mut source)
                .take(piece as u64)
                .read_to_end(&mut content)
                .map_err(failed)?;
            if content.is_empty() {
                break;
            }
            client
                .upload(
                    "/api/platform/shop-moves/{shop}/{id}/pieces/{seq}",
                    &[("shop", &shop), ("id", &id), ("seq", &seq.to_string())],
                    content,
                )
                .await?;
            seq += 1;
        }
        client
            .host()
            .post_platform_shop_moves_by_shop_by_id_check(
                &shop,
                &id,
                RequestOptions::json(json!({})),
            )
            .await?;
        output::note(&format!("{shop} is here and is being checked"));
    }
    loop {
        let one = arrived(run, &shop).await?;
        match one["state"].as_str() {
            Some("checking") => tokio::time::sleep(ASK_AGAIN).await,
            Some("arrived" | "open") => {
                describe(run, &one);
                if !run.json() {
                    println!("arrival code  {}", text(&one, "arrivalCode"));
                }
                output::note(
                    "Next: its owner enters the arrival code at the source and gets the opening code",
                );
                return Ok(());
            }
            _ => return Err(refused(&one)),
        }
    }
}

async fn discard(run: &Run, shop: &str, yes: bool) -> Outcome {
    let id = text(&arrived(run, shop).await?, "id");
    if !yes {
        eprint!("Remove everything of {shop} from this installation? Type the shop ID: ");
        let mut answer = String::new();
        std::io::stdin()
            .read_line(&mut answer)
            .map_err(|e| Failure::usage(e.to_string()))?;
        if answer.trim() != shop {
            return Err(Failure::usage("Nothing was removed"));
        }
    }
    let gone = run
        .context
        .operator()?
        .host()
        .post_platform_shop_moves_by_shop_by_id_discard(
            shop,
            &id,
            RequestOptions::json(json!({"confirmShopId": shop})),
        )
        .await?;
    said(
        run,
        &gone,
        &format!("{shop} is removed from this installation"),
    )
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_file_that_begins_with_a_record_is_an_archive() {
        let folder = std::env::temp_dir().join(format!("veyndo-move-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("a");
        std::fs::write(&file, b"{\"format\":\"x\"}\n\x00\xff\x00").unwrap();
        assert_eq!(header(&file).unwrap(), "{\"format\":\"x\"}\n");
        for other in [&b"PK\x03\x04"[..], b"{\"format\":\"x\"}", b""] {
            std::fs::write(&file, other).unwrap();
            assert_eq!(header(&file).unwrap_err().exit, Exit::Invalid);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_refusal_names_the_state_and_its_reason() {
        let failure = refused(&json!({"state": "refused", "error": "Piece 3 was changed"}));
        assert_eq!(failure.exit, Exit::Conflict);
        assert_eq!(failure.message, "The move is refused: Piece 3 was changed");
        assert_eq!(
            refused(&json!({"state": "confirmed"})).message,
            "The move is confirmed"
        );
    }
}
