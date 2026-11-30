//! `veyndo-load`: command line for runs, comparisons and fixture checks; a client, never part of the server.
mod compare;
mod config;
mod ops;
mod report;
mod runner;
mod safety;
mod schedule;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "veyndo-load — open-model load generator (see docs/benchmarks.md)

  veyndo-load run --base-url URL --profile NAME --dataset NAME [options]
      --dataset-file PATH       manifest written by a seeding run instead of a committed name
      --environment ENV         local (loopback only), staging or production
      --allow-production        required for production; read-only profiles at ≤5/s only
      --duration 10m            override the profile duration (s, m or h)
      --scale 0.1               multiply every stream rate
      --seed N                  arrival and data seed (default 1)
      --timeout-ms N            per-request timeout (default 10000)
      --max-in-flight N         drop and report arrivals beyond this (default 20000)
      --drain-seconds N         wait for in-flight requests after the end (default 30)
      --out PATH                write the result JSON here
      --baseline PATH           compare against an earlier result
      --strict                  exit 1 when the comparison reports failures
      --print-json              also print the result as one RESULT_JSON line (job logs)
  veyndo-load compare CURRENT.json [--baseline BASE.json] [--threshold 0.15]
      [--max-error-rate 0.01] [--min-samples 20]
                                SLO table and regressions; exit 1 on any failure
  veyndo-load check             validate every scenario, profile, dataset and the SLO file
  Common: --fixtures DIR (default VEYNDO_LOAD_FIXTURES or fixtures/load)";

/// `--key value` pairs, flags and positional arguments.
struct Args {
    values: BTreeMap<String, String>,
    flags: Vec<String>,
    positional: Vec<String>,
}

const FLAGS: &[&str] = &["allow-production", "strict", "print-json"];

fn parse(raw: &[String]) -> Result<Args, String> {
    let mut args = Args {
        values: BTreeMap::new(),
        flags: Vec::new(),
        positional: Vec::new(),
    };
    let mut iter = raw.iter();
    while let Some(arg) = iter.next() {
        if let Some(key) = arg.strip_prefix("--") {
            if FLAGS.contains(&key) {
                args.flags.push(key.to_owned());
            } else {
                let value = iter.next().ok_or(format!("--{key} needs a value"))?;
                args.values.insert(key.to_owned(), value.clone());
            }
        } else {
            args.positional.push(arg.clone());
        }
    }
    Ok(args)
}

impl Args {
    fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    fn flag(&self, key: &str) -> bool {
        self.flags.iter().any(|f| f == key)
    }

    fn number<T: std::str::FromStr>(&self, key: &str, default: T) -> Result<T, String> {
        self.get(key).map_or(Ok(default), |v| {
            v.parse()
                .map_err(|_| format!("--{key}: invalid number {v}"))
        })
    }
}

/// Seconds from `90`, `90s`, `10m` or `4h`.
fn seconds(value: &str) -> Result<u64, String> {
    let (number, unit) = match value.char_indices().last() {
        Some((i, c)) if c.is_ascii_alphabetic() => (&value[..i], c),
        _ => (value, 's'),
    };
    let n: u64 = number
        .parse()
        .map_err(|_| format!("invalid duration {value}"))?;
    match unit {
        's' => Ok(n),
        'm' => Ok(n * 60),
        'h' => Ok(n * 3600),
        _ => Err(format!("invalid duration unit in {value}")),
    }
}

fn read_imports(
    dataset: &config::Dataset,
    manifest: &Path,
) -> Result<Vec<serde_json::Value>, String> {
    let Some(import) = &dataset.import else {
        return Ok(Vec::new());
    };
    let path = manifest
        .parent()
        .unwrap_or(Path::new("."))
        .join(&import.requests_file);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).map_err(|e| format!("{}: {e}", path.display())))
        .collect()
}

fn options(args: &Args, fixtures: &Path) -> Result<(runner::Options, PathBuf), String> {
    let base_url = args
        .get("base-url")
        .ok_or("--base-url required")?
        .trim_end_matches('/')
        .to_owned();
    let declared = args
        .get("environment")
        .map(safety::Environment::parse)
        .transpose()?;
    let environment = safety::classify(&base_url, declared)?;
    let scenarios = config::scenarios(fixtures)?;
    let profile_path = config::resolve(
        fixtures,
        "profiles",
        args.get("profile").ok_or("--profile required")?,
    );
    let profile: config::Profile = config::read_json(&profile_path)?;
    profile.validate(&scenarios)?;
    let manifest = match (args.get("dataset-file"), args.get("dataset")) {
        (Some(path), _) => PathBuf::from(path),
        (None, Some(name)) => config::resolve(fixtures, "datasets", name),
        (None, None) => return Err("--dataset or --dataset-file required".into()),
    };
    let dataset: config::Dataset = config::read_json(&manifest)?;
    dataset.validate()?;
    let scale: f64 = args.number("scale", 1.0)?;
    if !(scale.is_finite() && scale > 0.0) {
        return Err("--scale must be positive".into());
    }
    let duration = args
        .get("duration")
        .map_or(Ok(profile.duration_seconds), seconds)?;
    if duration == 0 {
        return Err("--duration must be positive".into());
    }
    safety::admit(
        environment,
        args.flag("allow-production"),
        &profile,
        &scenarios,
        &dataset,
        scale,
        duration,
    )?;
    let imports = read_imports(&dataset, &manifest)?;
    let options = runner::Options {
        base_url,
        environment,
        profile,
        scenarios,
        dataset,
        imports,
        scale,
        duration,
        seed: args.number("seed", 1)?,
        timeout: Duration::from_millis(args.number("timeout-ms", 10_000)?),
        max_in_flight: args.number("max-in-flight", 20_000)?,
        drain: Duration::from_secs(args.number("drain-seconds", 30)?),
    };
    Ok((options, manifest))
}

fn read_result(path: &str) -> Result<report::RunResult, String> {
    let value: report::RunResult = config::read_json(Path::new(path))?;
    if value.schema != report::RESULT_SCHEMA {
        return Err(format!("{path}: not a {} document", report::RESULT_SCHEMA));
    }
    Ok(value)
}

fn evaluate(
    args: &Args,
    current: &report::RunResult,
    fixtures: &Path,
) -> Result<Vec<String>, String> {
    let baseline = args.get("baseline").map(read_result).transpose()?;
    let limits = compare::Limits {
        threshold: args.number("threshold", 0.15)?,
        min_delta_ms: args.number("min-delta-ms", 2.0)?,
        max_error_rate: args.number("max-error-rate", 0.01)?,
        min_samples: args.number("min-samples", 20)?,
    };
    let (text, failures) = compare::compare(
        current,
        baseline.as_ref(),
        &config::slos(fixtures)?,
        &limits,
    );
    println!("{text}");
    for failure in &failures {
        println!("FAIL {failure}");
    }
    if failures.is_empty() {
        println!("PASS within SLOs, thresholds and correctness");
    }
    Ok(failures)
}

async fn run(args: &Args, fixtures: &Path) -> Result<bool, String> {
    let (options, _) = options(args, fixtures)?;
    let meta = report::Meta {
        base_url: options.base_url.clone(),
        environment: options.environment.name(),
        profile: options.profile.name.clone(),
        profile_description: options.profile.description.clone(),
        dataset_description: options.dataset.description.clone(),
        duration: options.duration,
        scale: options.scale,
        seed: options.seed,
        dataset_id: options.dataset.id.clone(),
        dataset_size: options.dataset.size.clone(),
        started_at: chrono::Utc::now().to_rfc3339(),
    };
    eprintln!(
        "veyndo-load: {} on {} ({}), dataset {}, {}s, scale {}",
        meta.profile, meta.base_url, meta.environment, meta.dataset_id, meta.duration, meta.scale
    );
    let outcome = runner::run(options).await?;
    let result = report::build(outcome, &meta);
    let text = serde_json::to_string_pretty(&result).map_err(|e| e.to_string())?;
    if let Some(out) = args.get("out") {
        if let Some(dir) = Path::new(out)
            .parent()
            .filter(|d| !d.as_os_str().is_empty())
        {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(out, text + "\n").map_err(|e| format!("{out}: {e}"))?;
        eprintln!("veyndo-load: wrote {out}");
    }
    if args.flag("print-json") {
        println!(
            "RESULT_JSON {}",
            serde_json::to_string(&result).map_err(|e| e.to_string())?
        );
    }
    let failures = evaluate(args, &result, fixtures)?;
    Ok(failures.is_empty() || !args.flag("strict"))
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, rest)) = raw.split_first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let args = match parse(rest) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("veyndo-load: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let fixtures = config::fixture_dir(args.get("fixtures"));
    let outcome = match command.as_str() {
        "run" => tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())
            .and_then(|rt| rt.block_on(run(&args, &fixtures))),
        "compare" => args
            .positional
            .first()
            .ok_or("compare needs the current result path".to_owned())
            .and_then(|path| read_result(path))
            .and_then(|current| evaluate(&args, &current, &fixtures))
            .map(|failures| failures.is_empty()),
        "check" => config::check_all(&fixtures).map(|checked| {
            println!(
                "PASS {} load fixtures: {}",
                checked.len(),
                checked.join(", ")
            );
            true
        }),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match outcome {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("veyndo-load: {e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_and_arguments() {
        assert_eq!(seconds("90"), Ok(90));
        assert_eq!(seconds("10m"), Ok(600));
        assert_eq!(seconds("4h"), Ok(14_400));
        assert!(seconds("4d").is_err());
        let raw: Vec<String> = ["a.json", "--strict", "--threshold", "0.2"]
            .map(String::from)
            .to_vec();
        let args = parse(&raw).unwrap();
        assert!(args.flag("strict"));
        assert_eq!(args.number("threshold", 0.0), Ok(0.2));
        assert_eq!(args.positional, vec!["a.json"]);
    }

    #[test]
    fn committed_fixtures_are_valid() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/load");
        let checked = config::check_all(&fixtures).unwrap();
        for profile in [
            "normal",
            "campaign",
            "hot-sku",
            "disruption",
            "soak",
            "production-reads",
        ] {
            assert!(
                checked.contains(&format!("profile {profile}")),
                "{profile} missing"
            );
        }
    }
}
