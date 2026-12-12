//! Startup, schema setup with release grants, persisted extensions and outbox worker.
use crate::foundation::App;
use crate::routes::router;
use crate::{
    apps, currencies, demo_catalog, marketing, migrations, performance, platform, provision,
    runtime_config, workers,
};
use crate::{capabilities, documents, events};
use sqlx::postgres::PgPoolOptions;
use std::env;
use std::sync::Arc;
use veyndo_apps::sandbox::Sandbox;
use veyndo_cognition::inference::Inference;
use veyndo_core::channel_metrics;
use veyndo_intelligence::knowledge;
use veyndo_runtime::scoped_pool::ScopedPool as PgPool;

pub(crate) async fn bootstrap() -> App {
    tracing_subscriber::fmt()
        .with_span_events(tracing_subscriber::fmt::format::FmtSpan::CLOSE)
        .with_env_filter(env::var("RUST_LOG").unwrap_or("info".into()))
        .init();
    let _configuration = runtime_config::get();
    veyndo_catalog::service::media_objects::validate();
    // An invalid GRAPHQL_* value stops startup here, before the fleet connection lease is taken.
    crate::graphql::runtime::settings();
    crate::ports::install();
    let mode = env::var("BOOTSTRAP_MODE").unwrap_or("auto".into());
    assert!(
        ["auto", "serve", "migrate"].contains(&mode.as_str()),
        "Unsupported BOOTSTRAP_MODE"
    );
    let database_url = if mode == "serve" {
        env::var("DATABASE_RUNTIME_URL")
            .or_else(|_| env::var("DATABASE_URL"))
            .expect("Runtime database connection required")
    } else {
        env::var("DATABASE_URL").expect("DATABASE_URL required for migration")
    };
    let setup = if mode == "serve" {
        None
    } else {
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect(&database_url)
            .await
            .expect("PostgreSQL setup connection");
        migrations::apply(&pool).await;
        provision::after_migrate(&pool)
            .await
            .unwrap_or_else(|e| panic!("Release grants: {e}"));
        Some(pool)
    };
    let db = performance::connect_database(&database_url).await;
    performance::verify_row_security(&db).await;
    migrations::ready(&db).await;
    // Personal-only hosting has no shared bootstrap credential. Legacy development mode still requires one.
    let auth = if env::var("ALLOW_BOOTSTRAP_AUTH").as_deref() == Ok("false") {
        String::new()
    } else {
        let token = env::var("MERCHANT_TOKEN").expect("MERCHANT_TOKEN required");
        assert!(
            token.len() >= 24,
            "MERCHANT_TOKEN must have at least 24 characters"
        );
        token
    };
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .unwrap();
    veyndo_core::store::capacity::check_server(&db).await;
    let connection_budget = performance::cluster_lease::Lease::connection_budget(&db)
        .await
        .expect("Cluster database connection budget exhausted");
    veyndo_core::store::capacity::start_sampler(db.clone());
    let a = App {
        _connection_budget: Arc::new(connection_budget),
        models: veyndo_intelligence::service::models::Inferencing {
            inference: Inference::from_env(http.clone()).with_database(db.clone()),
            slots: Arc::new(tokio::sync::Semaphore::new(
                env::var("INFERENCE_CONCURRENCY")
                    .ok()
                    .and_then(|s| s.parse::<usize>().ok())
                    .filter(|n| (1..=256).contains(n))
                    .unwrap_or(4),
            )),
            model: Arc::new(env::var("OLLAMA_MODEL").unwrap_or("qwen3.6:35b".into())),
        },
        identity: veyndo_identity::service::bootstrap::IdentityState {
            bootstrap_token: Arc::new(auth),
        },
        core: veyndo_core::State {
            db: db.clone(),
            http,
            admission: Arc::new(performance::Admission::default()),
            metrics: Arc::new(channel_metrics::ChannelMetrics::default()),
        },
        apps: veyndo_app_platform::service::runtime_state::AppRuntime::default(),
    };
    veyndo_shop::service::read_cache::register_conditions(marketing::validate_condition);
    crate::ports::register(&a);
    if let Some(setup) = setup {
        if env::var("SEED_DEMO").as_deref() != Ok("false") {
            migrations::seed_demo(&a, &setup).await;
            demo_catalog::seed_builtin(&a)
                .await
                .expect("fashion demo seed");
        }
        setup.close().await;
    }
    let seeded = crate::store::migrations::demo_seeded(&a.db)
        .await
        .expect("completed setup");
    assert!(
        seeded || env::var("SEED_DEMO").as_deref() == Ok("false"),
        "Setup is incomplete: run BOOTSTRAP_MODE=migrate"
    );
    // Only the two built-in demo policies are eager. Other tenant policies are
    // validated lazily against their persisted source in the existing checkout path.
    for t in ["atelier", "workshop"] {
        if let Some(wat) = crate::store::shops::extension(&a.db, t)
            .await
            .expect("persisted extension")
        {
            a.apps.sandboxes.insert(
                t.into(),
                Arc::new(Sandbox::new(&wat).expect("saved extension")),
            );
        }
    }
    a
}

pub(crate) async fn run() {
    if env::var("BOOTSTRAP_MODE").is_ok_and(|s| s == "migrate") {
        // Migrations install hosted app packages through component code that reads the
        // validated process configuration, so it is installed before the first migration.
        let _configuration = runtime_config::get();
        crate::ports::install();
        let database_url = env::var("DATABASE_URL").expect("DATABASE_URL required");
        let db = PgPoolOptions::new()
            .max_connections(1)
            .connect(&database_url)
            .await
            .expect("PostgreSQL migration connection");
        migrations::apply(&db).await;
        migrations::ready(&PgPool::new(db.clone(), false)).await;
        // Every release grants its new tables to the existing runtime, connector and tenant roles.
        provision::after_migrate(&db)
            .await
            .unwrap_or_else(|e| panic!("Release grants: {e}"));
        let aliases = knowledge::vector_namespace::migrate_configured()
            .await
            .expect("Qdrant namespace migration failed");
        println!("Qdrant namespace aliases created: {aliases}");
        db.close().await;
        println!("Migration-only setup complete");
        return;
    }
    let role = env::var("PROCESS_ROLE").unwrap_or_else(|_| "all".into());
    let app_enabled = workers::app_enabled(&role);
    let a = bootstrap().await;
    let app_workers = workers::start(&a, &role, app_enabled);
    currencies::worker(&a);
    performance::start_invalidations();
    if matches!(role.as_str(), "all" | "memory-worker") {
        knowledge::vectors::start(a.db.clone());
    }
    if role.ends_with("-worker") {
        shutdown().await;
        veyndo_core::store::capacity::start_draining();
        if let Some(worker) = app_workers {
            worker.drain().await;
        }
        a._connection_budget.release().await;
        a.db.close().await;
        return;
    }
    let replica = performance::cluster_lease::Lease::http_replica(&a.db)
        .await
        .expect("HTTP replica registration");
    let app = router(a.clone());
    let addr = env::var("BIND_ADDR").unwrap_or("127.0.0.1:8787".into());
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    println!("veyndo listening on http://{addr}");
    let stop_app = app_workers.as_ref().map(workers::AppWorkers::stop_handle);
    let (drain_delay, drain_timeout) = veyndo_core::store::capacity::shutdown_timing();
    let (stopped_tx, stopped_rx) = tokio::sync::oneshot::channel::<()>();
    let server = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        let terminated = shutdown().await;
        // Readiness turns 503 first; the replica keeps serving while the load balancer
        // deregisters it, then stops accepting and lets in-flight requests finish.
        veyndo_core::store::capacity::start_draining();
        let delay = if terminated {
            drain_delay
        } else {
            std::time::Duration::ZERO
        };
        println!("shutdown_draining delay_ms={}", delay.as_millis());
        tokio::time::sleep(delay).await;
        if let Some(stop) = stop_app {
            stop.send_replace(true);
        }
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
    replica.release().await;
    if let Some(worker) = app_workers {
        worker.drain().await;
    }
    a.metrics.flush(&a.db).await;
    // Request leases release from Drop on spawned tasks; give them a moment before closing the pool.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    a._connection_budget.release().await;
    a.db.close().await;
    println!("shutdown_complete");
}

/// Waits for Ctrl-C or SIGTERM; true for SIGTERM, the orchestrator's stop that deserves the
/// load balancer drain delay. An interactive Ctrl-C stops without it.
async fn shutdown() -> bool {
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

/// Run the actual host compiler offline. Empty publisher trust cannot authorize a service.
fn check_app() -> Result<(), String> {
    use veyndo_app_platform::domain::{manifest_validation, package_contract};
    let mut args = env::args().skip(2);
    let path = args
        .next()
        .ok_or("Expected MANIFEST.json [CONTRACT.json]")?;
    let read = |file| std::fs::read(file).map_err(|error| error.to_string());
    let manifest = serde_json::from_slice(&read(path)?).map_err(|error| error.to_string())?;
    let trust = serde_json::json!({});
    manifest_validation::validate(&manifest, &trust).map_err(|error| error.1)?;
    let contract = args.next();
    if args.next().is_some() {
        return Err("Expected MANIFEST.json [CONTRACT.json]".into());
    }
    if let Some(path) = &contract {
        let facts =
            serde_json::from_slice(&read(path.clone())?).map_err(|error| error.to_string())?;
        package_contract::validate(&manifest, &facts, &trust).map_err(|error| error.1)?;
    }
    println!(
        "{}",
        serde_json::json!({"valid":true,"contractChecked":contract.is_some(),
       "manifestDigest":veyndo_app_model::manifest::canonical_digest(&manifest)})
    );
    Ok(())
}

pub(crate) fn entry() {
    if env::args().nth(1).as_deref() == Some("--commerce") {
        match capabilities::compile_offline(&env::args().skip(2).collect::<Vec<_>>()) {
            Ok(report) => println!("{report}"),
            Err(error) => {
                eprintln!("{}", error.1);
                std::process::exit(2);
            }
        }
        return;
    }
    if env::args().nth(1).as_deref() == Some("--check-app") {
        if let Err(message) = check_app() {
            eprintln!("{message}");
            std::process::exit(2);
        }
        return;
    }
    if env::args().nth(1).as_deref() == Some("--operation-contracts") {
        println!("{}", capabilities::export());
        return;
    }
    if env::args().nth(1).as_deref() == Some("--event-contracts") {
        println!("{}", events::export());
        return;
    }
    if env::args().nth(1).as_deref() == Some("--database-authority") {
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(veyndo::database_scope::provision::run())
            .expect("Database authority command failed");
        return;
    }
    if env::args().nth(1).as_deref() == Some("--provision") {
        tokio::runtime::Runtime::new()
            .unwrap()
            // The optional operator bootstrap writes system rows that forced row security admits only in system scope.
            .block_on(veyndo::tenant_scope::scoped(
                veyndo::tenant_scope::Scope::System,
                provision::command(),
            ));
        return;
    }
    if env::args().nth(1).as_deref() == Some("--sign-app") {
        apps::sign_package();
        return;
    }
    if env::args().nth(1).as_deref() == Some("--app-digest") {
        apps::print_digest();
        return;
    }
    if env::args().nth(1).as_deref() == Some("--extract-pdf") {
        documents::extract_pdf();
        return;
    }
    if env::args().nth(1).as_deref() == Some("--bootstrap-operator") {
        tokio::runtime::Runtime::new()
            .unwrap()
            // Like serving, setup writes system rows (leases, outbox checkpoints) that forced row security admits only in system scope.
            .block_on(veyndo::tenant_scope::scoped(
                veyndo::tenant_scope::Scope::System,
                platform::bootstrap_operator(),
            ));
        return;
    }
    // Nested native operations (an MCP call driving cart, legal and checkout steps in one request) poll
    // deep future chains; unoptimised builds overflowed tokio's default 2 MiB worker stack.
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_stack_size(SERVING_STACK)
        .build()
        .unwrap()
        .block_on(veyndo::tenant_scope::scoped(
            veyndo::tenant_scope::Scope::System,
            run(),
        ));
}

/// Stack of each serving worker thread.
const SERVING_STACK: usize = 8 * 1024 * 1024;
