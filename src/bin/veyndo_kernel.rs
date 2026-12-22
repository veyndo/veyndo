//! Standalone Ring-0 `veyndo-kernel` binary with zero domain crates, shop tables, or commerce routes.
//!
//! `--replay <TENANT>` rebuilds one tenant's kernel state from its history, compares every row, prints the report and
//! exits with 1 on any difference or when no row is visible. It only reads and works on every database with the history.
//!
//! A request to the server names its tenant and principal itself. The server is for tests and diagnosis on one machine; on any other
//! address than loopback it starts only with `KERNEL_ACCESS_TOKEN`, which every request then has to carry.
use axum::Json;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use sqlx::postgres::PgPoolOptions;
use std::env;
use std::net::SocketAddr;
use std::sync::Arc;
use veyndo_host::operations::{ReleaseInputs, ReleaseLedger, ReleaseStatus};
use veyndo_host::registry::HostPortRegistry;
use veyndo_kernel::server::{KernelServerState, ServerAccess, kernel_router};
use veyndo_kernel::store::PgKernelStore;
use veyndo_kernel::traits::{ProjectSpec, canonical_sha256};

#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let database_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://commerce:ci-only-password@127.0.0.1:15487/commerce".into());

    let mut registry = HostPortRegistry::new();
    let _linear = registry
        .register_native_linear_valuation("eval.linear", "1.0.0")
        .expect("register built-in deterministic linear evaluator");
    let spec = ProjectSpec {
        project_id: "veyndo-kernel-empty-host".into(),
        module_requirements: Default::default(),
        required_capabilities: Vec::new(),
    };
    let lock = registry
        .resolve(spec)
        .expect("resolve empty host project lock");
    let lock_digest = canonical_sha256(&lock).unwrap_or(lock.lock_digest.clone());

    let pool = PgPoolOptions::new()
        .max_connections(8)
        .connect(&database_url)
        .await
        .expect("connect kernel PostgreSQL pool");
    let store = PgKernelStore::new(pool);

    if let Some(flag) = args.iter().position(|a| a == "--replay") {
        let tenant = args.get(flag + 1).expect("--replay needs a tenant id");
        let report = store.replay_tenant(tenant).await.expect("replay tenant");
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
        // Row security hides everything from a login without the tenant's scope; that is no successful replay.
        let compared = report.tables.values().any(|table| table.stored > 0);
        std::process::exit(i32::from(!(report.matches && compared)));
    }

    if args
        .iter()
        .any(|a| a == "--migrate-only" || a == "--check-tables")
    {
        store
            .apply_kernel_migrations()
            .await
            .expect("apply standalone kernel migrations");
        let tables = store
            .table_inventory()
            .await
            .expect("inspect kernel table inventory");
        println!(
            "{}",
            serde_json::to_string_pretty(&tables).unwrap_or_default()
        );
        return;
    }

    let bind = env::var("KERNEL_BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8090".into());
    let addr: SocketAddr = bind.parse().expect("valid KERNEL_BIND_ADDR socket address");
    let access =
        match ServerAccess::for_address(addr, env::var("KERNEL_ACCESS_TOKEN").ok().as_deref()) {
            Ok(access) => access,
            Err(refused) => {
                eprintln!("veyndo-kernel does not start: {refused}");
                std::process::exit(2);
            }
        };
    store
        .apply_kernel_migrations()
        .await
        .expect("apply standalone kernel migrations");

    let mut inner_reg = registry.into_inner();
    let _ = inner_reg.register_effect_adapter(Arc::new(
        veyndo_kernel::effects::DeterministicEffectAdapter::new("payout.webhook", "1.0.0"),
    ));
    // `effect.psp` stays unbound: this binary has no payment ledger, so a money effect remains pending.
    let ledger_root = env::current_dir().unwrap_or_default();
    let state = KernelServerState {
        store,
        registry: Arc::new(std::sync::RwLock::new(inner_reg)),
        project_lock_digest: lock_digest,
        commit_sha: option_env!("GIT_SHA").unwrap_or("working-tree").into(),
    };

    let router = kernel_router(state).route(
        "/release/status",
        get(move || async move {
            let ledger = ReleaseLedger::evaluate_strict(ReleaseInputs {
                database_checked: true,
                workspace_root: Some(ledger_root.clone()),
                strict_commit_match: false,
                ..Default::default()
            });
            let status_code = if ledger.status == ReleaseStatus::Blocked {
                StatusCode::CONFLICT
            } else {
                StatusCode::OK
            };
            (status_code, Json(ledger)).into_response()
        }),
    );

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind veyndo-kernel HTTP listener");
    println!("veyndo-kernel listening on http://{addr}");
    axum::serve(listener, access.guard(router))
        .await
        .expect("serve veyndo-kernel HTTP process");
}
