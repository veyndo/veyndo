//! Real child-worker PostgreSQL lease crash helper & lease-fencing verification for Gate G4 (A5).
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use veyndo_studio::store::glass::{NewBuildRun, acquire_resume_lease, insert_build_run};

#[test]
fn glass_lease_fencing_blocks_active_lease_steal_and_allows_expired_crash_recovery() {
    // Runs only when invoked with a migrated PostgreSQL database URL and JSON parameters.
    let Ok(raw_cfg) = std::env::var("VEYNDO_CRASH_GLASS_RUN_JSON") else {
        return;
    };
    let cfg: Value = serde_json::from_str(&raw_cfg).expect("valid VEYNDO_CRASH_GLASS_RUN_JSON");
    let db_url = cfg["databaseUrl"]
        .as_str()
        .expect("databaseUrl")
        .to_string();
    let tenant = cfg["tenant"].as_str().expect("tenant").to_string();
    let run_id = cfg["runId"].as_str().expect("runId").to_string();
    let model_lock_id = cfg["modelLockId"]
        .as_str()
        .expect("modelLockId")
        .to_string();
    let model_lock_digest = cfg["modelLockDigest"]
        .as_str()
        .expect("modelLockDigest")
        .to_string();
    let project_lock_digest = cfg["projectLockDigest"]
        .as_str()
        .expect("projectLockDigest")
        .to_string();
    let contract_digest = cfg["contractDigest"]
        .as_str()
        .expect("contractDigest")
        .to_string();
    let brand_name = cfg["brandName"]
        .as_str()
        .unwrap_or("RecoveryCo")
        .to_string();
    let lease_ttl_secs = cfg["leaseTtlSecs"].as_i64().unwrap_or(2);

    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    rt.block_on(async move {
        let pool = PgPoolOptions::new()
            .max_connections(2)
            .connect(&db_url)
            .await
            .expect("connect to PG for crashed glass worker");
        let mut tx = pool.begin().await.expect("begin PG tx");
        sqlx::query(
            "SELECT set_config('rac.system', 'on', true), set_config('rac.tenant', $1, true)",
        )
        .bind(&tenant)
        .execute(&mut *tx)
        .await
        .expect("set RLS context");

        let checks = json!({
            "brandName": brand_name,
            "sandboxDriver": "firecracker-portable",
            "syntheticTwinPrepared": true,
        });
        insert_build_run(
            &mut tx,
            NewBuildRun {
                tenant: &tenant,
                id: &run_id,
                role: "builder",
                step_cursor: "sandbox_prepared",
                lease_owner: "crashed-worker-pid",
                lease_ttl_secs,
                model_lock_id: &model_lock_id,
                model_lock_digest: &model_lock_digest,
                project_lock_digest: &project_lock_digest,
                contract_digest: &contract_digest,
                direction_id: "editorial",
                surface: "storefront",
                sandbox_driver: "firecracker-portable",
                checks: &checks,
            },
        )
        .await
        .expect("insert running glass build run");

        // Verify an active unexpired lease cannot be stolen immediately by another worker.
        let blocked = acquire_resume_lease(&mut tx, &tenant, &run_id, "competing-worker")
            .await
            .expect("lease fence check");
        assert!(
            blocked.is_none(),
            "active unexpired lease must block takeover"
        );

        tx.commit()
            .await
            .expect("commit running glass build run before abort");
        println!("CRASHED_RUN_ID={run_id}");
    });

    // Terminate with real OS SIGABRT (-6) leaving the short-lived PG lease orphaned in `running`.
    std::process::abort();
}
