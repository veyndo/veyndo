//! `veyndo sandbox take-back`: a release of the live shop goes back in one step. The review is printed first, and only what it listed is approved.
use crate::Run;
use crate::failure::{Exit, Failure, Outcome};
use crate::output::{self, Format, column};
use crate::places::{Places, unanswered, waiting};
use crate::sandbox::confirm;
use crate::sandbox_units;
use clap::Args;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_sdk::RequestOptions;

#[derive(Args, Debug)]
pub struct TakeBack {
    /// Release ID (see `veyndo sandbox list`)
    release: String,
    /// Leave this unit as it is now (repeatable)
    #[arg(long, value_name = "UNIT")]
    keep: Vec<String>,
    #[command(flatten)]
    places: Places,
    /// What happens to an app whose earlier version does not know every value: `back` deletes them, `stay` keeps the app (repeatable)
    #[arg(long = "app", value_name = "ID=back|stay")]
    apps: Vec<String>,
    /// Approve what is listed without the interactive confirmation
    #[arg(long)]
    yes: bool,
}

/// What happens to a unit, in words.
fn state(unit: &Value) -> &str {
    match unit["state"].as_str().unwrap_or_default() {
        "back" => "comes back",
        "off" => "is switched off",
        "merged" => "comes back beside later changes",
        "kept" => "changed since, stays",
        "same" => "is as before already",
        "waits" => "waits for you",
        "stays" => "stays",
        "left" => "you leave it",
        "gone" => "deleted since",
        "forgotten" => "is no longer noted",
        "sells" => "on sale again",
        other => other,
    }
}

fn apps(stated: &[String]) -> Outcome<BTreeMap<&str, &str>> {
    stated
        .iter()
        .map(|one| {
            one.split_once('=')
                .filter(|(app, way)| !app.is_empty() && ["back", "stay"].contains(way))
                .ok_or_else(|| Failure::usage(format!("--app {one:?} needs ID=back or ID=stay")))
        })
        .collect()
}

fn units(review: &Value) -> impl Iterator<Item = &Value> {
    review["units"].as_array().into_iter().flatten()
}

/// The sentences about one unit a person has to read before it goes back.
fn facts(unit: &Value) -> Vec<String> {
    let key = unit["key"].as_str().unwrap_or_default();
    let facts = &unit["facts"];
    let count = |path: &str| facts.pointer(path).and_then(Value::as_i64);
    let mut found = Vec::new();
    if let Some(carts) = count("/carts").filter(|carts| *carts > 0) {
        found.push(if key.starts_with("offer:") {
            format!("{key}: in {carts} open cart(s) the offer has to be added again")
        } else {
            format!("{key}: {carts} open cart(s) get the earlier price")
        });
    }
    if let (Some(done), Some(waiting)) = (count("/runs/done"), count("/runs/waiting")) {
        found.push(format!(
            "{key}: {done} run(s) are done and stay done, {waiting} finish the way they started"
        ));
    }
    if let Some(booked) = count("/booked") {
        found.push(format!(
            "{key}: {booked} are booked at once, more than the capacity then; bookings stay"
        ));
    }
    for loss in facts["losses"].as_array().into_iter().flatten() {
        let part = |name: &str| output::cell(loss.get(name));
        let app = key.strip_prefix("app:").unwrap_or(key);
        found.push(format!(
            "{key}: {} record(s) have a value in {}.{}, which the earlier version does not know; decide with --app {app}=back (deletes them) or --app {app}=stay",
            part("records"),
            part("entity"),
            part("field")
        ));
    }
    if unit["hidden"] == json!(true) {
        found.push(format!("{key}: your role may not see it"));
    }
    found
}

/// The review as a table with what it means, and what waits.
fn shown(review: &Value) {
    let main = review["mainLocale"].as_str().unwrap_or_default();
    let named: Vec<Value> = units(review)
        .map(|unit| {
            let mut row = sandbox_units::row(unit, main);
            row["state"] = json!(state(unit));
            row
        })
        .collect();
    let columns = [
        column("KIND", &["/kind"]),
        column("NAME", &["/name"]),
        column("WHAT HAPPENS", &["/state"]),
        column("KEY", &["/key"]),
    ];
    output::rows(Format::Table, review, &named, &columns);
    for sale in review["sells"].as_array().into_iter().flatten() {
        let model = output::cell(sale.get("model"));
        match sale["to"].as_str() {
            Some(version) => println!("{model} is sold in version {version} again."),
            None => println!("{model} is no longer on sale."),
        }
    }
    let returning: Vec<Value> = units(review)
        .filter(|unit| ["back", "merged", "sells"].contains(&unit["state"].as_str().unwrap_or("")))
        .cloned()
        .collect();
    for note in sandbox_units::notes(&returning, main) {
        println!("{note}");
    }
    for note in units(review).flat_map(facts) {
        println!("{note}");
    }
    for input in review["inputs"].as_array().into_iter().flatten() {
        println!("{} keeps its value.", output::cell(Some(input)));
    }
}

pub async fn take_back(run: &Run, asked: TakeBack) -> Outcome {
    let shop = run.context.require_shop()?.to_owned();
    let release = asked.release.as_str();
    let mut ask = json!({"keep": asked.keep, "apps": apps(&asked.apps)?});
    let mut review = look(run, release, &ask).await?;
    if !asked.places.is_empty() {
        let merges = units(&review).filter_map(|unit| {
            let merge = &unit["merge"];
            (!merge.is_null()).then_some((unit["key"].as_str()?, merge))
        });
        ask["decisions"] = json!(asked.places.decisions(merges)?);
        review = look(run, release, &ask).await?;
    }
    match review["state"].as_str() {
        Some("taken") => {
            return Err(Failure::new(
                Exit::Conflict,
                format!(
                    "{release} was taken back already as {}",
                    output::cell(review.pointer("/takenBack/id"))
                ),
            ));
        }
        Some("notRecorded") => {
            return Err(Failure::new(
                Exit::Conflict,
                format!("The contents of {release} were not recorded, so it cannot go back"),
            ));
        }
        _ => {}
    }
    if run.json() && !asked.yes {
        output::json(&review);
    } else if !run.json() {
        shown(&review);
    }
    admit(&review, &ask)?;
    let count = review["written"].as_u64().unwrap_or(0);
    if !asked.yes
        && !confirm(&format!(
            "Take {count} change(s) of {release} back in the live shop {shop}?"
        ))?
    {
        return Err(Failure::new(
            Exit::Failure,
            "Cancelled; nothing was changed",
        ));
    }
    ask["approve"] = json!(true);
    ask["digest"] = review["digest"].clone();
    let done = run
        .context
        .client()?
        .studio()
        .post_releases_by_id_take_back(release, RequestOptions::json(ask))
        .await?;
    if run.json() {
        output::json(&done);
    } else {
        println!(
            "Took {count} change(s) of {release} back in {shop} as {}",
            output::cell(done.get("id"))
        );
    }
    Ok(())
}

/// Ends with every place that waits, or with what keeps the release from going back.
fn admit(review: &Value, ask: &Value) -> Outcome {
    let open: Vec<&Value> = units(review)
        .filter(|unit| unit["state"] == json!("waits"))
        .collect();
    let lines: Vec<String> = open
        .iter()
        .flat_map(|unit| {
            let key = unit["key"].as_str().unwrap_or_default();
            let decided = ask["decisions"].get(key);
            waiting(
                key,
                &unit["merge"],
                decided,
                ("as it is now", "before the release"),
            )
        })
        .collect();
    if !lines.is_empty() {
        for line in &lines {
            output::note(line);
        }
        return Err(unanswered(&lines));
    }
    if !open.is_empty() {
        return Err(Failure::new(
            Exit::Conflict,
            format!(
                "{} app(s) wait for --app ID=back or --app ID=stay; nothing was changed",
                open.len()
            ),
        ));
    }
    if let Some(detail) = review.pointer("/blocked/detail").and_then(Value::as_str) {
        let leave = review.pointer("/blocked/unit").and_then(Value::as_str);
        let leave = leave.map_or_else(String::new, |unit| {
            format!("; leave it as it is with --keep {unit}")
        });
        return Err(Failure::new(Exit::Conflict, format!("{detail}{leave}")));
    }
    Ok(())
}

async fn look(run: &Run, release: &str, ask: &Value) -> Outcome<Value> {
    Ok(run
        .context
        .client()?
        .studio()
        .post_releases_by_id_take_back_review(release, RequestOptions::json(ask.clone()))
        .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_goes_back_or_stays() {
        let stated = ["notes=back".to_owned(), "care=stay".to_owned()];
        let read = apps(&stated).unwrap();
        assert_eq!((read["notes"], read["care"]), ("back", "stay"));
        for wrong in ["notes", "notes=gone", "=back"] {
            assert_eq!(apps(&[wrong.to_owned()]).unwrap_err().exit, Exit::Usage);
        }
    }

    #[test]
    fn nothing_goes_back_while_a_place_waits_or_a_writer_refuses() {
        let merge =
            json!({"revision": 0, "conflicts": [{"pointer": "/price", "human": 5, "ai": 4}]});
        let waits = json!({"units": [{"key": "product:a", "state": "waits", "merge": merge}]});
        assert_eq!(admit(&waits, &json!({})).unwrap_err().exit, Exit::Conflict);
        let app = json!({"units": [{"key": "app:notes", "state": "waits"}]});
        assert!(
            admit(&app, &json!({}))
                .unwrap_err()
                .message
                .contains("--app")
        );
        let blocked = json!({"units": [], "blocked": {"unit": "product:a", "detail": "Refused"}});
        let refused = admit(&blocked, &json!({})).unwrap_err();
        assert_eq!(
            refused.message,
            "Refused; leave it as it is with --keep product:a"
        );
        let clean = json!({"units": [{"key": "product:a", "state": "back"}]});
        assert!(admit(&clean, &json!({})).is_ok());
    }

    #[test]
    fn a_person_reads_what_it_means_for_buyers_and_data() {
        let app = json!({"key": "app:notes", "facts": {"losses": [{"entity": "notes", "field": "place", "records": 2}]}});
        assert!(facts(&app)[0].contains("--app notes=back"));
        let offer = json!({"key": "offer:offer:fleet@2.0.0", "facts": {"carts": 3}});
        assert!(facts(&offer)[0].contains("added again"));
        assert!(facts(&json!({"key": "rule:a", "facts": null})).is_empty());
    }
}
