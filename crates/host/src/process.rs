//! Verify a process installation before starting services. The embedding binary supplies the catalog.
use crate::plan::{self, ProjectSpec, Requirement};
use crate::resolved_plan::Planner;
use crate::{Catalog, Check, local::Registry};
use std::io::Write;
use std::time::Duration;

enum Start {
    Printed,
    Empty,
    Application(Box<plan::Contributions>),
}

fn project(catalog: &Catalog) -> ProjectSpec {
    ProjectSpec {
        format: 1,
        capabilities: catalog
            .iter()
            .map(|(name, m)| Requirement {
                id: m.id.clone(),
                version: format!("={}", m.version),
                provider: Some(name.clone()),
            })
            .collect(),
    }
}

fn read<T: serde::de::DeserializeOwned>(path: &str) -> Check<T> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{path}: {e}"))
}

fn init(catalog: &Catalog) -> Check<()> {
    let spec = project(catalog);
    plan::resolve(catalog, spec.clone())?;
    let data = serde_json::to_string_pretty(&spec).map_err(|e| e.to_string())?;
    let mut file =
        std::fs::File::create_new("veyndo.json").map_err(|e| format!("veyndo.json: {e}"))?;
    writeln!(file, "{data}").map_err(|e| e.to_string())?;
    println!("Created veyndo.json");
    Ok(())
}

const USAGE: &str = "expected one of
  init empty | init full | init <template>
  --templates                         List machine-readable starter templates from templates/projects.json
  add ID... | remove ID...            Edit veyndo.json after validating the whole graph
  call NAME                           Read a local operation's JSON input from stdin
  dev                                 Start veyndo.json
  --project-catalog                   List providers compiled into this binary
  --project-plan SPEC [PRIOR]         Preview the change from an optional spec or lock
  --project-lock SPEC                 Resolve a project and write the lock to stdout
  --project-check LOCK [--runtime]    Verify the lock and optionally report process requirements
  --profile-plan PROFILE [PRIOR]      Preview a versioned business-model profile
  --profile-lock PROFILE              Freeze a versioned business-model profile to a lock
  --model-compile FILE ROOT [REQ]     Compile a recursive business-model definition graph
  --agreement-retire-check FILE P V   Verify a superseded provider version has no open agreements
  --surface-plan PROFILE CHANNEL      Deterministically compile TaskSpec UI plan (agent|storefront|admin|embed)
  --design-plan PROFILE BRAND         Generate site map, 3 visual directions and quality audits on TaskSpec bindings
  --handover-check PROFILE_JSON       Build the portable handover bundle of a profile and the client distribution manifest
  --release-check                     Verify operational placement, hot-path isolation, recovery and release ledger
  --project-tools LOCK                Describe installed local functions and their schemas
  --project-run LOCK NAME             Read JSON input and run a local function
  --serve-project LOCK [--provision]  Start the verified project, or provision the database set up for it";

fn command(catalog: &Catalog, local: &Registry, planner: Planner, args: &[String]) -> Check<()> {
    match args {
        [cmd] if cmd == "--help" || cmd == "-h" => println!("{USAGE}"),
        [cmd, rest @ ..]
            if matches!(
                cmd.as_str(),
                "--project-plan" | "--project-lock" | "--project-check"
            ) =>
        {
            println!("{}", plan::run(catalog, cmd, rest.to_vec())?);
        }
        [cmd, rest @ ..] if matches!(cmd.as_str(), "--profile-plan" | "--profile-lock") => {
            println!("{}", crate::profile::run(catalog, cmd, rest.to_vec())?);
        }
        [cmd, rest @ ..] if cmd == "--model-compile" => {
            println!("{}", crate::composition::run(rest.to_vec())?);
        }
        [cmd, rest @ ..] if cmd == "--agreement-retire-check" => {
            println!("{}", crate::agreement::run(rest.to_vec())?);
        }
        [cmd, profile_id, channel] if cmd == "--surface-plan" => {
            let profile = crate::profile::BusinessModelProfile::builtin(profile_id)
                .ok_or_else(|| format!("unknown builtin profile {profile_id}"))?;
            let ch = crate::tasks::SurfaceChannel::parse(channel)
                .ok_or_else(|| format!("unknown surface channel {channel}"))?;
            let plan = planner(&profile)?.surface(ch);
            println!(
                "{}",
                serde_json::to_string_pretty(&plan).map_err(|e| e.to_string())?
            );
        }
        [cmd, rest @ ..] if cmd == "--design-plan" => {
            println!("{}", crate::design_system::run(planner, rest.to_vec())?);
        }
        [cmd, rest @ ..] if cmd == "--handover-check" => {
            println!(
                "{}",
                crate::autonomous::run(catalog, planner, rest.to_vec())?
            );
        }
        [cmd, rest @ ..] if cmd == "--release-check" => {
            println!("{}", crate::operations::run_with_args(rest.to_vec())?);
        }
        [cmd, names @ ..] if matches!(cmd.as_str(), "add" | "remove") => {
            crate::edit::change(catalog, cmd == "add", names)?;
        }
        [cmd] if cmd == "--project-catalog" => {
            println!(
                "{}",
                serde_json::to_string(catalog).map_err(|e| e.to_string())?
            );
        }
        [cmd, file, name] if cmd == "--project-run" => {
            local.install(catalog, read(file)?)?.one(name)?
        }
        [cmd, name] if cmd == "call" => {
            local
                .bind(plan::resolve(catalog, read("veyndo.json")?)?)?
                .one(name)?;
        }
        [cmd, file] if cmd == "--project-tools" => {
            let installed = local.install(catalog, read(file)?)?;
            let contracts = installed.contracts().collect::<Vec<_>>();
            println!(
                "{}",
                serde_json::to_string_pretty(&contracts).map_err(|e| e.to_string())?
            );
        }
        [cmd] if cmd == "--templates" => {
            let templates = crate::templates::TemplateCatalog::load_embedded()?;
            println!(
                "{}",
                serde_json::to_string_pretty(&templates).map_err(|e| e.to_string())?
            );
        }
        [cmd, name] if cmd == "init" => match name.as_str() {
            "empty" => init(&Catalog::new())?,
            "full" if !catalog.is_empty() => init(catalog)?,
            other => {
                let templates = crate::templates::TemplateCatalog::load_embedded()?;
                let Some(profile) = templates.resolve_profile(other) else {
                    return Err("unsupported project template in this build".into());
                };
                let spec = profile.to_project_spec()?;
                plan::resolve(catalog, spec.clone())?;
                let data = serde_json::to_string_pretty(&spec).map_err(|e| e.to_string())?;
                let mut file = std::fs::File::create_new("veyndo.json")
                    .map_err(|e| format!("veyndo.json: {e}"))?;
                writeln!(file, "{data}").map_err(|e| e.to_string())?;
                println!("Created veyndo.json");
            }
        },
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn start(
    catalog: &Catalog,
    local: &Registry,
    planner: Planner,
    args: &[String],
    optional: fn(&str) -> bool,
) -> Check<Start> {
    let inspect = matches!(args, [cmd, _, flag] if cmd == "--project-check" && flag == "--runtime");
    let provision = matches!(args, [_, _, job] if job == "--provision");
    let lock = match args {
        [cmd] if cmd == "dev" => plan::resolve(catalog, read("veyndo.json")?)?,
        [_, file, _] if inspect => plan::verified(catalog, read(file)?)?,
        [cmd, file, ..] if cmd == "--serve-project" && (args.len() == 2 || provision) => {
            plan::verified(catalog, read(file)?)?
        }
        [] => plan::resolve(catalog, project(catalog))?,
        _ => {
            command(catalog, local, planner, args)?;
            return Ok(Start::Printed);
        }
    };
    let application = lock.order.iter().any(|name| !local.contains(name));
    let missing: Vec<_> = catalog
        .iter()
        .filter(|(name, _)| {
            application
                && !local.contains(name)
                && !optional(name)
                && !lock.selected.modules.contains(*name)
        })
        .map(|(_, m)| &m.id)
        .collect();
    if inspect {
        let mode = if application {
            "application"
        } else if lock.order.is_empty() {
            "empty"
        } else {
            "local"
        };
        let report = serde_json::json!({
            "matches": true,
            "lockSha256": plan::digest(&lock),
            "mode": mode,
            "supportedByBuild": missing.is_empty(),
            "missingCapabilities": missing,
            "localOperations": lock.order.iter().filter(|name| local.contains(name)).collect::<Vec<_>>(),
            "requiresApplicationChecks": application,
        });
        println!("{report}");
        return Ok(Start::Printed);
    }
    if !missing.is_empty() {
        let ids = missing
            .iter()
            .map(|id| id.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "partial process installation unsupported: this build also requires {ids}"
        ));
    }
    if !application {
        if provision
            || std::env::var_os("VEYNDO_PROJECTS_FILE").is_some()
            || std::env::var_os("PROCESS_ROLE").is_some_and(|role| role != "all" && role != "http")
            || std::env::var_os("BOOTSTRAP_MODE")
                .is_some_and(|mode| mode != "serve" && mode != "auto")
        {
            return Err(
                "local or empty project cannot run tenant profiles, workers or migrations".into(),
            );
        }
        if lock.order.is_empty() {
            return Ok(Start::Empty);
        }
        let installed = local.bind(lock)?;
        installed.stream(std::io::stdin().lock(), std::io::stdout().lock())?;
        return Ok(Start::Printed);
    }
    Ok(Start::Application(Box::new(lock.selected)))
}

pub fn enter(catalog: &Catalog, args: &[String]) -> bool {
    enter_with(catalog, &Registry::default(), args)
}

/// The default embedding has no support for partially installed application modules, and no
/// module of it declares the capabilities a business model needs.
pub fn enter_with(catalog: &Catalog, local: &Registry, args: &[String]) -> bool {
    let planner = |profile: &crate::profile::BusinessModelProfile| {
        Err(format!(
            "this build declares no capability for the business model {}",
            profile.id
        ))
    };
    enter_application(catalog, local, planner, args, |_| false, |_| Ok(()))
}

/// The embedding application must enforce this installation before it opens any service.
/// Both empty and local-only processes complete here without starting application code.
pub fn enter_application(
    catalog: &Catalog,
    local: &Registry,
    planner: Planner,
    args: &[String],
    optional: fn(&str) -> bool,
    admit: impl FnOnce(plan::Contributions) -> Check<()>,
) -> bool {
    match start(catalog, local, planner, args, optional) {
        Ok(Start::Printed) => false,
        Ok(Start::Application(selected)) => {
            if let Err(error) = admit(*selected) {
                eprintln!("{error}");
                std::process::exit(2);
            }
            true
        }
        Ok(Start::Empty) => {
            let router = axum::Router::new().route(
                "/health",
                axum::routing::get(|| async {
                    axum::Json(serde_json::json!({"status":"ok","modules":[]}))
                }),
            );
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(serve(
                    router,
                    || {},
                    || {},
                    Duration::ZERO,
                    Duration::from_secs(5),
                ));
            false
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2)
        }
    }
}

pub async fn serve(
    app: axum::Router,
    draining: impl FnOnce() + Send + 'static,
    stopped: impl FnOnce() + Send + 'static,
    drain_delay: Duration,
    drain_timeout: Duration,
) {
    let addr = std::env::var("BIND_ADDR").unwrap_or("127.0.0.1:8787".into());
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    println!(
        "veyndo listening on http://{}",
        listener.local_addr().unwrap()
    );
    let (stopped_tx, stopped_rx) = tokio::sync::oneshot::channel::<()>();
    let server = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        let terminated = shutdown().await;
        // Readiness turns 503 first; the replica keeps serving while the load balancer
        // deregisters it, then stops accepting and lets in-flight requests finish.
        draining();
        let delay = if terminated {
            drain_delay
        } else {
            std::time::Duration::ZERO
        };
        println!("shutdown_draining delay_ms={}", delay.as_millis());
        tokio::time::sleep(delay).await;
        stopped();
        let _ = stopped_tx.send(());
    });
    let serving = tokio::spawn(async move { server.await });
    let mut serving = std::pin::pin!(serving);
    tokio::select! {
        result = &mut serving => result.expect("server task").unwrap(),
        _ = stopped_rx => {
            match tokio::time::timeout(drain_timeout, &mut serving).await {
                Ok(result) => result.expect("server task").unwrap(),
                Err(_) => eprintln!(
                    "shutdown_timeout in-flight requests exceeded {}s; stopping anyway",
                    drain_timeout.as_secs()
                ),
            }
        }
    }
    println!("shutdown_requests_drained");
}

/// Waits for Ctrl-C or SIGTERM; true for SIGTERM, the orchestrator's stop that deserves the
/// load balancer drain delay. An interactive Ctrl-C stops without it.
pub async fn shutdown() -> bool {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("termination signal");
        tokio::select! { _ = tokio::signal::ctrl_c() => false, _ = terminate.recv() => true }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
        false
    }
}
