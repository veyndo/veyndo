//! Verify a process installation before starting services. The embedding binary supplies the catalog.
use crate::plan::{self, ProjectSpec, Requirement};
use crate::{Catalog, Check};
use std::io::Write;
use std::time::Duration;

pub enum Start {
    Printed,
    Empty,
    All,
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

/// The process selection is the outer boundary. Tenant-specific restrictions are applied
/// later by the registered application. Never widen a partial selection to all providers.
pub fn start(catalog: &Catalog, args: &[String]) -> Check<Start> {
    let lock = match args {
        [cmd, rest @ ..] if matches!(cmd.as_str(), "--project-plan" | "--project-lock" | "--project-check") => {
            println!("{}", plan::run(catalog, cmd, rest.to_vec())?);
            return Ok(Start::Printed);
        }
        [cmd, name] if cmd == "init" => {
            match name.as_str() {
                "empty" => init(&Catalog::new())?,
                "full" if !catalog.is_empty() => init(catalog)?,
                _ => return Err("unsupported project template in this build".into()),
            }
            return Ok(Start::Printed);
        }
        [cmd] if cmd == "dev" => plan::resolve(catalog, read("veyndo.json")?)?,
        [cmd, file] if cmd == "--serve-project" => plan::verified(catalog, read(file)?)?,
        [] => plan::resolve(catalog, project(catalog))?,
        _ => return Err("expected init empty, init full, dev, --serve-project LOCK or --project-{plan,lock,check}".into()),
    };
    if lock.order.is_empty() {
        if std::env::var_os("VEYNDO_PROJECTS_FILE").is_some()
            || std::env::var_os("PROCESS_ROLE").is_some_and(|role| role != "all" && role != "http")
            || std::env::var_os("BOOTSTRAP_MODE")
                .is_some_and(|mode| mode != "serve" && mode != "auto")
        {
            return Err("empty project cannot run tenant profiles, workers or migrations".into());
        }
        return Ok(Start::Empty);
    }
    let missing: Vec<_> = catalog
        .keys()
        .filter(|k| !lock.selected.modules.contains(*k))
        .map(String::as_str)
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "partial process installation unsupported; this build still requires: {}",
            missing.join(", ")
        ));
    }
    Ok(Start::All)
}

/// Returns true only for the application owning the complete selection.
/// Both binaries use the same command handling and the same listener. Empty projects
/// initialize no business services, credentials, migrations, background tasks or routes.
pub fn enter(catalog: &Catalog, args: &[String]) -> bool {
    match start(catalog, args) {
        Ok(Start::Printed) => false,
        Ok(Start::All) => true,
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
