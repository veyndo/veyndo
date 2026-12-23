//! Real PostgreSQL 17.11 Ring-0 kernel invariant suite covering RLS, 32-way concurrency, triggers, Wasm/WIT, and A3 process crash recovery.
#![cfg(feature = "server")]
use async_trait::async_trait;
use sqlx::postgres::PgPoolOptions;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::env;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinSet;
use veyndo_kernel::allocation::{ResourcePool, ResourceRef, TimeWindow};
use veyndo_kernel::binding::{ModelDefinition, OfferVersion};
use veyndo_kernel::effects::{Attestation, EffectOutcome, EffectState};
use veyndo_kernel::ledger::{LedgerAccount, LedgerEntry, LedgerTransaction};
use veyndo_kernel::obligation_dag::{ObligationEdge, ObligationNode, ObligationState};
use veyndo_kernel::principal::{Mandate, Principal};
use veyndo_kernel::store::{Binding, NewOutboxEffect, PgKernelStore};
use veyndo_kernel::traits::{
    EffectAdapterPort, KernelRegistry, PortRuntimeKind, ProjectSpec, ValuationPort,
    VersionedPortId, canonical_sha256, compile_model, resolve_project,
};
use veyndo_kernel::valuation::{ReferenceLinearValuation, ValuationInput};
use veyndo_kernel::wasm::{LINEAR_EVALUATOR_WAT, WasmResourceBudget, WasmValuationPort};

fn db_url() -> String {
    env::var("KERNEL_TEST_DATABASE_URL")
        .or_else(|_| env::var("DATABASE_URL"))
        .unwrap_or_else(|_| "postgres://commerce:ci-only-password@127.0.0.1:15487/commerce".into())
}

async fn connect_store() -> PgKernelStore {
    let pool = PgPoolOptions::new()
        .max_connections(40)
        .connect(&db_url())
        .await
        .expect("connect real PostgreSQL for kernel invariant suite");
    let store = PgKernelStore::new(pool);
    store
        .apply_kernel_migrations()
        .await
        .expect("apply kernel migrations");
    store
}

#[derive(Clone)]
struct HttpPspAdapter {
    id: VersionedPortId,
    endpoint: String,
    crash_immediately_after_http: bool,
}

#[async_trait]
impl EffectAdapterPort for HttpPspAdapter {
    fn adapter_id(&self) -> &VersionedPortId {
        &self.id
    }

    async fn dispatch(&self, effect: &veyndo_kernel::effects::OutboxEffect) -> EffectOutcome {
        let mut stream = tokio::net::TcpStream::connect(&self.endpoint)
            .await
            .expect("connect mock PSP server");
        let req = format!(
            "POST /charge/{} HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            effect.idempotency_key
        );
        stream
            .write_all(req.as_bytes())
            .await
            .expect("send HTTP charge");
        let mut buf = Vec::new();
        stream
            .read_to_end(&mut buf)
            .await
            .expect("read PSP HTTP ack");

        if self.crash_immediately_after_http {
            // Simulate hard OS process crash immediately after external HTTP charge succeeded,
            // strictly before PostgreSQL TX #2 can mark the outbox effect confirmed.
            std::process::abort();
        }

        let body = String::from_utf8_lossy(&buf);
        if let Some(ext_ref) = body.lines().last().filter(|l| l.starts_with("psp_ch_")) {
            EffectOutcome::Confirmed {
                external_ref: ext_ref.trim().to_string(),
            }
        } else {
            EffectOutcome::Unknown {
                detail: "ambiguous HTTP body".into(),
            }
        }
    }

    async fn reconcile(&self, effect: &veyndo_kernel::effects::OutboxEffect) -> EffectOutcome {
        let mut stream = tokio::net::TcpStream::connect(&self.endpoint)
            .await
            .expect("connect mock PSP server for reconcile");
        let req = format!(
            "GET /reconcile/{} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
            effect.idempotency_key
        );
        stream
            .write_all(req.as_bytes())
            .await
            .expect("send HTTP reconcile");
        let mut buf = Vec::new();
        stream
            .read_to_end(&mut buf)
            .await
            .expect("read reconcile response");
        let body = String::from_utf8_lossy(&buf);
        if let Some(ext_ref) = body.lines().last().filter(|l| l.starts_with("psp_ch_")) {
            EffectOutcome::Confirmed {
                external_ref: ext_ref.trim().to_string(),
            }
        } else {
            EffectOutcome::Unknown {
                detail: "not found at PSP".into(),
            }
        }
    }
}

/// The same new principal, saved by eight transactions at once, is one principal at its first revision for all of them.
#[tokio::test]
async fn concurrent_first_saves_of_one_principal_pg() {
    let store = connect_store().await;
    for _ in 0..60 {
        let id = format!("goal:{}", uuid::Uuid::new_v4());
        let mut saves = JoinSet::new();
        for _ in 0..8 {
            let (store, id) = (store.clone(), id.clone());
            saves.spawn(async move {
                store
                    .upsert_principal(&Principal {
                        tenant: "t-same-principal".into(),
                        id: id.clone(),
                        party_ref: id,
                        display_kind: "goal".into(),
                        active: true,
                        revision: 1,
                    })
                    .await
            });
        }
        for saved in saves.join_all().await {
            assert_eq!(saved.expect("save the same principal").revision, 1);
        }
    }
}

#[tokio::test]
async fn concurrent_last_allocation_and_workerless_ttl_pg() {
    let store = connect_store().await;
    let run_id = uuid::Uuid::new_v4().to_string();
    let tenant_a = format!("t-a-{run_id}");
    let tenant_b = format!("t-b-{run_id}");
    let principal_id = format!("p-{run_id}");
    let pool_id = format!("pool-{run_id}");

    store
        .upsert_principal(&Principal {
            tenant: tenant_a.clone(),
            id: principal_id.clone(),
            party_ref: format!("ext-device-operator-{run_id}"),
            display_kind: "external".into(),
            active: true,
            revision: 1,
        })
        .await
        .expect("create principal A");

    store
        .upsert_principal(&Principal {
            tenant: tenant_b.clone(),
            id: principal_id.clone(),
            party_ref: format!("ext-device-operator-b-{run_id}"),
            display_kind: "external".into(),
            active: true,
            revision: 1,
        })
        .await
        .expect("create principal B");

    store
        .upsert_resource_pool(&ResourcePool {
            tenant: tenant_a.clone(),
            id: pool_id.clone(),
            resource: ResourceRef {
                owner: "fleet-op".into(),
                kind: "vehicle".into(),
                id: format!("van-{run_id}"),
                rev: 1,
            },
            capacity: 1,
            unit: "unit".into(),
        })
        .await
        .expect("create 1-unit pool");

    // Cross-tenant RLS probe: tenant B must NOT see tenant A's resource pool.
    let cross_err = store
        .pool_utilization(&tenant_b, &pool_id)
        .await
        .expect_err("RLS must hide tenant A pool from tenant B");
    assert_eq!(cross_err.code, "validation_error");

    // 32 concurrent clients racing on the exact last available capacity unit
    let mut join_set = JoinSet::new();
    for idx in 0..32_usize {
        let s = store.clone();
        let t = tenant_a.clone();
        let p = pool_id.clone();
        let holder = principal_id.clone();
        let idem = format!("race-{run_id}-{idx}");
        join_set.spawn(async move {
            s.reserve_allocation(&t, &p, &holder, 1, 30, None, &idem)
                .await
        });
    }

    let mut successes = Vec::new();
    let mut conflicts = 0_usize;
    while let Some(res) = join_set.join_next().await {
        match res.expect("task join") {
            Ok(alloc) => successes.push(alloc),
            Err(err) => {
                assert_eq!(err.code, "conflict", "unexpected error kind: {err}");
                conflicts += 1;
            }
        }
    }
    assert_eq!(
        successes.len(),
        1,
        "exactly 1 concurrent client may win last unit"
    );
    assert_eq!(conflicts, 31, "exact 31 deterministic conflicts expected");

    // Release winner, then verify workerless logical TTL expiry
    store
        .release_allocation(&tenant_a, &successes[0].id)
        .await
        .expect("release winning hold");

    let short_hold = store
        .reserve_allocation(
            &tenant_a,
            &pool_id,
            &principal_id,
            1,
            1,
            Some(TimeWindow::new(1_800_000_000, 1_800_003_600).unwrap()),
            &format!("short-{run_id}"),
        )
        .await
        .expect("reserve 1s TTL slot");
    assert_eq!(short_hold.quantity, 1);

    // Immediately overlaps -> must conflict while hold is active
    let overlap_conflict = store
        .reserve_allocation(
            &tenant_a,
            &pool_id,
            &principal_id,
            1,
            10,
            Some(TimeWindow::new(1_800_001_000, 1_800_002_000).unwrap()),
            &format!("overlap-{run_id}"),
        )
        .await
        .expect_err("active TTL hold must block overlapping reservation");
    assert_eq!(overlap_conflict.code, "conflict");

    tokio::time::sleep(std::time::Duration::from_millis(1_300)).await;

    // Without running any background expiration worker, expired TTL hold is logically free!
    let (cap, used) = store
        .pool_utilization(&tenant_a, &pool_id)
        .await
        .expect("check post-TTL pool usage");
    assert_eq!(cap, 1);
    assert_eq!(
        used, 0,
        "expired TTL hold must free capacity without worker"
    );

    let reclaimed = store
        .reserve_allocation(
            &tenant_a,
            &pool_id,
            &principal_id,
            1,
            60,
            Some(TimeWindow::new(1_800_001_000, 1_800_002_000).unwrap()),
            &format!("reclaim-{run_id}"),
        )
        .await
        .expect("new client claims logically expired hold");
    assert_eq!(reclaimed.quantity, 1);
}

async fn seed_lifecycle_principals_and_mandate(
    store: &PgKernelStore,
    tenant: &str,
    buyer: &str,
    seller: &str,
    run_id: &str,
) {
    for (id, party_ref) in [
        (buyer, format!("ext:buyer:{run_id}")),
        (seller, format!("ext:provider:{run_id}")),
    ] {
        store
            .upsert_principal(&Principal {
                tenant: tenant.to_string(),
                id: id.to_string(),
                party_ref,
                display_kind: "external".into(),
                active: true,
                revision: 1,
            })
            .await
            .unwrap();
    }
    let allowed = BTreeSet::from(["reserve_allocation".into(), "commit_agreement".into()]);
    store
        .upsert_mandate(&Mandate {
            tenant: tenant.to_string(),
            id: format!("mandate-{run_id}"),
            principal_id: buyer.to_string(),
            role: "operator".into(),
            allowed_actions: allowed,
            delegated_from: None,
            approval_threshold_minor: Some(5_000),
            budget_ceiling_minor: Some(50_000),
            budget_unit: Some("EUR".into()),
            action_ceiling_minor: None,
            budget_period: None,
            spent_minor: 0,
            expires_at_epoch_secs: None,
            active: true,
            revision: 1,
        })
        .await
        .unwrap();
    store
        .upsert_mandate(&Mandate {
            tenant: tenant.to_string(),
            id: format!("mandate-approver-{run_id}"),
            principal_id: seller.to_string(),
            role: "approver".into(),
            allowed_actions: BTreeSet::from(["approve_mandate_action".into()]),
            delegated_from: None,
            approval_threshold_minor: None,
            budget_ceiling_minor: None,
            budget_unit: None,
            action_ceiling_minor: None,
            budget_period: None,
            spent_minor: 0,
            expires_at_epoch_secs: None,
            active: true,
            revision: 1,
        })
        .await
        .unwrap();
    let bind = |approval: Option<String>| async move {
        let action = store
            .begin_action(tenant, buyer, "commit_agreement")
            .await?;
        action
            .reserve(Binding {
                subject: "quote:over-threshold",
                amount_minor: 8_000,
                unit: "EUR",
                reference: "over-threshold",
                approval_digest: approval.as_deref(),
            })
            .await?
            .commit()
            .await
    };
    let refused = bind(None)
        .await
        .expect_err("over threshold must fail before approval");
    assert_eq!(refused.code, "approval_required");
    let request = refused.approval.expect("the refusal names the request");
    let mandate_id = format!("mandate-{run_id}");
    assert_eq!(request.mandate_id, mandate_id);
    store
        .approve_mandate_action(
            tenant,
            seller,
            &mandate_id,
            &request.approval_digest,
            60,
            "approve-invariants",
        )
        .await
        .unwrap();
    bind(Some(request.approval_digest))
        .await
        .expect("another person's approval of this action unlocks it");
}

async fn verify_pg_ledger_triggers(store: &PgKernelStore) {
    let mut tx = store.pool().begin().await.unwrap();
    sqlx::raw_sql("SELECT set_config('rac.system', 'on', true)")
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::raw_sql(
        "DO $$ \
         DECLARE v_t text; v_a text; v_tx text := 'bad-tx-' || md5(clock_timestamp()::text || random()::text); \
         BEGIN \
             SELECT tenant, id INTO v_t, v_a FROM public.kernel_ledger_accounts ORDER BY created_at DESC LIMIT 1; \
             INSERT INTO public.kernel_ledger_transactions (tenant, id, agreement_id, idempotency_key, description) \
             VALUES (v_t, v_tx, NULL, v_tx, 'unbalanced'); \
             INSERT INTO public.kernel_ledger_entries (tenant, id, transaction_id, account_id, unit, debit_minor, credit_minor) \
             VALUES (v_t, v_tx || '-e', v_tx, v_a, 'EUR', 100, 0); \
         END $$;",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    let trigger_err = tx.commit().await.expect_err(
        "PG DEFERRABLE ledger conservation trigger must reject unbalanced transaction on commit",
    );
    assert!(
        trigger_err.to_string().contains("conservation violation"),
        "expected conservation trigger error, got {trigger_err}"
    );
    let mut tx_upd = store.pool().begin().await.unwrap();
    sqlx::raw_sql("SELECT set_config('rac.system','on',true)")
        .execute(&mut *tx_upd)
        .await
        .unwrap();
    let update_err =
        sqlx::raw_sql("UPDATE public.kernel_ledger_transactions SET description='tamper'")
            .execute(&mut *tx_upd)
            .await
            .expect_err("PG trigger must block mutation of ledger transactions");
    assert!(update_err.to_string().contains("append-only"));
}

async fn verify_handover_return_dag(
    store: &PgKernelStore,
    tenant: &str,
    agreement_id: &str,
    buyer: &str,
    seller: &str,
    run_id: &str,
) {
    let obs = store.list_obligations(tenant, agreement_id).await.unwrap();
    let handover_id = obs
        .iter()
        .find(|(_, n)| n.node_key == "handover")
        .unwrap()
        .0
        .clone();
    let return_id = obs
        .iter()
        .find(|(_, n)| n.node_key == "release_bay")
        .unwrap()
        .0
        .clone();
    let premature = store
        .submit_attestation(&Attestation {
            tenant: tenant.to_string(),
            id: format!("att-prem-{run_id}"),
            agreement_id: agreement_id.to_string(),
            obligation_id: return_id.clone(),
            attester_principal_id: buyer.to_string(),
            attestation_type: "return".into(),
            proof_digest: canonical_sha256(&"prem").unwrap(),
            evidence: serde_json::json!({}),
            idempotency_key: format!("att-prem-{run_id}"),
        })
        .await
        .expect_err("dependent node must block until handover precondition settled");
    assert_eq!(premature.code, "conflict");
    let (_, created) = store
        .submit_attestation(&Attestation {
            tenant: tenant.to_string(),
            id: format!("att-h-{run_id}"),
            agreement_id: agreement_id.to_string(),
            obligation_id: handover_id,
            attester_principal_id: seller.to_string(),
            attestation_type: "handover".into(),
            proof_digest: canonical_sha256(&"handover-ok").unwrap(),
            evidence: serde_json::json!({"signed": true}),
            idempotency_key: format!("att-h-{run_id}"),
        })
        .await
        .unwrap();
    assert!(created);
    let (_, ret_created) = store
        .submit_attestation(&Attestation {
            tenant: tenant.to_string(),
            id: format!("att-r-{run_id}"),
            agreement_id: agreement_id.to_string(),
            obligation_id: return_id,
            attester_principal_id: buyer.to_string(),
            attestation_type: "return".into(),
            proof_digest: canonical_sha256(&"return-ok").unwrap(),
            evidence: serde_json::json!({"clean": true}),
            idempotency_key: format!("att-r-{run_id}"),
        })
        .await
        .unwrap();
    assert!(ret_created);
}

fn compile_bay_booking_model(
    run_id: &str,
    buyer: &str,
    seller: &str,
) -> veyndo_kernel::binding::ModelLock {
    let project_lock = resolve_project(
        ProjectSpec {
            project_id: format!("proj-{run_id}"),
            module_requirements: BTreeMap::new(),
            required_capabilities: Vec::new(),
        },
        &[],
    )
    .unwrap();
    compile_model(
        ModelDefinition {
            model_id: "external.bay.booking".into(),
            version: "1.0.0".into(),
            required_capabilities: Vec::new(),
            parameters: BTreeMap::new(),
            obligations: vec![
                ObligationNode {
                    node_key: "handover".into(),
                    debtor_party: seller.to_string(),
                    creditor_party: buyer.to_string(),
                    type_uri: "veyndo:attest:handover".into(),
                    payload: serde_json::json!({"slot": "bay-1"}),
                    state: ObligationState::Pending,
                    trigger_kind: "manual".into(),
                },
                ObligationNode {
                    node_key: "release_bay".into(),
                    debtor_party: buyer.to_string(),
                    creditor_party: seller.to_string(),
                    type_uri: "veyndo:attest:return".into(),
                    payload: serde_json::json!({}),
                    state: ObligationState::Pending,
                    trigger_kind: "manual".into(),
                },
            ],
            edges: vec![ObligationEdge {
                from_node: "handover".into(),
                to_node: "release_bay".into(),
                edge_kind: "precondition".into(),
            }],
        },
        &project_lock,
    )
    .unwrap()
}

fn register_wasm_and_rust_ports() -> (Arc<WasmValuationPort>, Arc<ReferenceLinearValuation>) {
    let wasm_port = Arc::new(
        WasmValuationPort::from_wat(
            "eval.linear.wasm",
            "1.0.0",
            LINEAR_EVALUATOR_WAT,
            WasmResourceBudget::default(),
        )
        .expect("compile Wasm valuation port"),
    );
    let rust_port = Arc::new(ReferenceLinearValuation::new("eval.linear", "1.0.0"));
    let mut reg = KernelRegistry::new();
    reg.register_shop_valuation("shop", wasm_port.clone())
        .unwrap();
    reg.register_valuation(rust_port.clone()).unwrap();
    (wasm_port, rust_port)
}

#[tokio::test]
async fn full_external_resource_lifecycle_and_pg_triggers() {
    let store = connect_store().await;
    let run_id = uuid::Uuid::new_v4().to_string();
    let tenant = format!("t-life-{run_id}");
    let buyer = format!("buyer-{run_id}");
    let seller = format!("seller-{run_id}");

    seed_lifecycle_principals_and_mandate(&store, &tenant, &buyer, &seller, &run_id).await;

    let (wasm_port, rust_port) = register_wasm_and_rust_ports();
    store
        .register_evaluator(
            &tenant,
            wasm_port.port_id(),
            serde_json::json!({"unit": "EUR"}),
        )
        .await
        .unwrap();

    let model_lock = compile_bay_booking_model(&run_id, &buyer, &seller);
    store
        .publish_model_lock(&tenant, &model_lock)
        .await
        .unwrap();

    let pool_id = format!("bay-pool-{run_id}");
    store
        .upsert_resource_pool(&ResourcePool {
            tenant: tenant.clone(),
            id: pool_id.clone(),
            resource: ResourceRef {
                owner: "external-yard".into(),
                kind: "crane-bay".into(),
                id: format!("bay-{run_id}"),
                rev: 1,
            },
            capacity: 2,
            unit: "bay".into(),
        })
        .await
        .unwrap();
    let hold = store
        .reserve_allocation(
            &tenant,
            &pool_id,
            &buyer,
            1,
            120,
            None,
            &format!("hold-{run_id}"),
        )
        .await
        .unwrap();
    let offer_id = format!("offer-{run_id}");
    store
        .publish_offer(&OfferVersion {
            tenant: tenant.clone(),
            id: offer_id.clone(),
            model_lock_id: model_lock.id.clone(),
            offer_version: 1,
            digest: canonical_sha256(&("offer", &offer_id)).unwrap(),
            parameters: BTreeMap::new(),
            active: true,
        })
        .await
        .unwrap();

    let val_in = ValuationInput {
        selection_key: "bay-day-pass".into(),
        unit_minor: 4_000,
        quantity: 2,
        usage_units: 1,
        tax_bps: 1900,
        currency: "EUR".into(),
        time_epoch_secs: 1_800_000_000,
        context: BTreeMap::new(),
    };
    let rust_eval = rust_port.evaluate(val_in.clone()).unwrap();
    let quote = store
        .create_quote(
            &tenant,
            &format!("q-{run_id}"),
            &offer_id,
            1,
            &buyer,
            wasm_port.as_ref(),
            val_in,
            120,
        )
        .await
        .unwrap();
    assert_eq!(
        quote.total_minor, rust_eval.total_minor,
        "Wasm & Rust quote totals must be identical"
    );

    let buyer_acct = format!("acct-buyer-{run_id}");
    let rev_acct = format!("acct-rev-{run_id}");
    for (id, holder, kind) in [
        (&buyer_acct, &buyer, "receivable"),
        (&rev_acct, &seller, "revenue"),
    ] {
        store
            .ensure_ledger_account(&LedgerAccount {
                tenant: tenant.clone(),
                id: id.clone(),
                agreement_id: None,
                holder_ref: holder.clone(),
                account_kind: kind.into(),
                unit: "EUR".into(),
                balance_minor: 0,
                revision: 1,
            })
            .await
            .unwrap();
    }
    let pinned = BTreeMap::from([(
        wasm_port.port_id().port_id.clone(),
        wasm_port.port_id().digest.clone(),
    )]);
    let agreement = store
        .commit_agreement(
            &tenant,
            &quote.id,
            &[hold.id],
            vec![buyer.clone(), seller.clone()],
            pinned,
            Some(LedgerTransaction {
                tenant: tenant.clone(),
                id: format!("tx-{run_id}"),
                agreement_id: None,
                idempotency_key: format!("ltx-{run_id}"),
                description: "bay reservation recognition".into(),
                reversals_tx_id: None,
                entries: vec![
                    LedgerEntry::debit(&buyer_acct, "EUR", quote.total_minor),
                    LedgerEntry::credit(&rev_acct, "EUR", quote.total_minor),
                ],
            }),
            Vec::new(),
            &format!("commit-{run_id}"),
        )
        .await
        .unwrap();

    verify_handover_return_dag(&store, &tenant, &agreement.id, &buyer, &seller, &run_id).await;
    verify_pg_ledger_triggers(&store).await;
}

async fn spawn_mock_psp_server() -> (
    std::net::SocketAddr,
    Arc<AtomicUsize>,
    Arc<AtomicUsize>,
    tokio::task::JoinHandle<()>,
) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock PSP server");
    let addr = listener.local_addr().unwrap();
    let charge_calls = Arc::new(AtomicUsize::new(0));
    let reconcile_calls = Arc::new(AtomicUsize::new(0));
    let charge_ref = charge_calls.clone();
    let rec_ref = reconcile_calls.clone();
    let handle = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let c_cnt = charge_ref.clone();
            let r_cnt = rec_ref.clone();
            tokio::spawn(async move {
                let mut buf = [0_u8; 2048];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                if first.starts_with("POST /charge/") {
                    c_cnt.fetch_add(1, Ordering::SeqCst);
                } else if first.starts_with("GET /reconcile/") {
                    r_cnt.fetch_add(1, Ordering::SeqCst);
                }
                let resp =
                    "HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\npsp_ch_999";
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });
    (addr, charge_calls, reconcile_calls, handle)
}

async fn setup_a3_capture_agreement(
    store: &PgKernelStore,
    tenant: &str,
    principal_id: &str,
    effect_id: &str,
    run_id: &str,
) -> (String, String) {
    store
        .upsert_principal(&Principal {
            tenant: tenant.to_string(),
            id: principal_id.to_string(),
            party_ref: format!("ext:a3:{run_id}"),
            display_kind: "external".into(),
            active: true,
            revision: 1,
        })
        .await
        .unwrap();
    let model_lock = compile_model(
        ModelDefinition {
            model_id: "a3.psp.capture".into(),
            version: "1.0.0".into(),
            required_capabilities: Vec::new(),
            parameters: BTreeMap::new(),
            obligations: vec![ObligationNode {
                node_key: "capture".into(),
                debtor_party: principal_id.to_string(),
                creditor_party: "merchant".into(),
                type_uri: "veyndo:psp:capture".into(),
                payload: serde_json::json!({}),
                state: ObligationState::Pending,
                trigger_kind: "outbox".into(),
            }],
            edges: Vec::new(),
        },
        &resolve_project(
            ProjectSpec {
                project_id: "a3".into(),
                module_requirements: BTreeMap::new(),
                required_capabilities: Vec::new(),
            },
            &[],
        )
        .unwrap(),
    )
    .unwrap();
    store.publish_model_lock(tenant, &model_lock).await.unwrap();
    let port = ReferenceLinearValuation::new("eval.linear", "1.0.0");
    store
        .publish_offer(&OfferVersion {
            tenant: tenant.to_string(),
            id: format!("off-a3-{run_id}"),
            model_lock_id: model_lock.id.clone(),
            offer_version: 1,
            digest: canonical_sha256(&("off-a3", run_id)).unwrap(),
            parameters: BTreeMap::new(),
            active: true,
        })
        .await
        .unwrap();
    let quote = store
        .create_quote(
            tenant,
            &format!("q-a3-{run_id}"),
            &format!("off-a3-{run_id}"),
            1,
            principal_id,
            &port,
            ValuationInput {
                selection_key: "unit".into(),
                unit_minor: 2_500,
                quantity: 1,
                usage_units: 0,
                tax_bps: 0,
                currency: "EUR".into(),
                time_epoch_secs: 1_800_000_000,
                context: BTreeMap::new(),
            },
            120,
        )
        .await
        .unwrap();
    let agreement = store
        .commit_agreement(
            tenant,
            &quote.id,
            &[],
            vec![principal_id.to_string()],
            BTreeMap::new(),
            None,
            vec![NewOutboxEffect {
                tenant: tenant.to_string(),
                id: effect_id.to_string(),
                agreement_id: None,
                obligation_id: None,
                adapter_id: "adapter.psp.mock".into(),
                action: "capture".into(),
                payload: serde_json::json!({"amountMinor": 2500}),
                idempotency_key: format!("eff-idem-{run_id}"),
            }],
            &format!("agr-a3-{run_id}"),
        )
        .await
        .unwrap();
    let obs = store.list_obligations(tenant, &agreement.id).await.unwrap();
    (agreement.id, obs[0].0.clone())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn crash_after_external_dispatch_reconcile_a3() {
    if env::var("VEYNDO_A3_CRASH_CHILD").ok().as_deref() == Some("1") {
        let tenant = env::var("VEYNDO_A3_TENANT").unwrap();
        let effect_id = env::var("VEYNDO_A3_EFFECT_ID").unwrap();
        let endpoint = env::var("VEYNDO_A3_ENDPOINT").unwrap();
        let store = connect_store().await;
        let adapter = HttpPspAdapter {
            id: VersionedPortId::new(
                "adapter.psp.mock",
                "1.0.0",
                PortRuntimeKind::NativeRust,
                "a".repeat(64),
            )
            .unwrap(),
            endpoint,
            crash_immediately_after_http: true,
        };
        let _ = store
            .dispatch_effect_outside_tx(&tenant, &effect_id, &adapter)
            .await;
        return;
    }

    let (addr, charge_calls, reconcile_calls, server_handle) = spawn_mock_psp_server().await;
    let store = connect_store().await;
    let run_id = uuid::Uuid::new_v4().to_string();
    let tenant = format!("t-a3-{run_id}");
    let principal_id = format!("p-a3-{run_id}");
    let effect_id = format!("eff-a3-{run_id}");
    let (agreement_id, capture_ob_id) =
        setup_a3_capture_agreement(&store, &tenant, &principal_id, &effect_id, &run_id).await;

    let exe = env::current_exe().expect("current test binary path");
    let child_out = tokio::time::timeout(
        std::time::Duration::from_secs(15),
        tokio::process::Command::new(exe)
            .args(["--exact", "crash_after_external_dispatch_reconcile_a3"])
            .env("DATABASE_URL", db_url())
            .env("VEYNDO_A3_CRASH_CHILD", "1")
            .env("VEYNDO_A3_TENANT", &tenant)
            .env("VEYNDO_A3_EFFECT_ID", &effect_id)
            .env("VEYNDO_A3_ENDPOINT", addr.to_string())
            .output(),
    )
    .await
    .expect("crash child must not time out")
    .expect("spawn crash child process");
    assert!(
        !child_out.status.success(),
        "crash child MUST terminate abnormally immediately after external HTTP dispatch"
    );
    assert_eq!(charge_calls.load(Ordering::SeqCst), 1);

    let post_crash = store.get_outbox_effect(&tenant, &effect_id).await.unwrap();
    assert_eq!(post_crash.state, EffectState::Dispatched);
    assert_eq!(post_crash.attempts, 1);

    let recovery_adapter = HttpPspAdapter {
        id: VersionedPortId::new(
            "adapter.psp.mock",
            "1.0.0",
            PortRuntimeKind::NativeRust,
            "a".repeat(64),
        )
        .unwrap(),
        endpoint: addr.to_string(),
        crash_immediately_after_http: false,
    };
    let retry_err = store
        .dispatch_effect_outside_tx(&tenant, &effect_id, &recovery_adapter)
        .await
        .expect_err("must reject direct re-dispatch without reconciliation");
    assert_eq!(retry_err.code, "reconciliation_required");
    assert_eq!(charge_calls.load(Ordering::SeqCst), 1);

    let marked = store
        .mark_effect_unknown(&tenant, &effect_id, "process crashed after PSP dispatch")
        .await
        .unwrap();
    assert_eq!(marked.state, EffectState::Unknown);
    let noted = store
        .mark_effect_unknown(&tenant, &effect_id, "no answer for vera@example.test")
        .await
        .unwrap()
        .last_error
        .unwrap();
    assert!(!noted.contains("vera"), "the record names nobody: {noted}");

    let reconciled = store
        .reconcile_effect_outside_tx(&tenant, &effect_id, &recovery_adapter)
        .await
        .unwrap();
    assert_eq!(reconciled.state, EffectState::Confirmed);
    assert_eq!(reconciled.external_ref.as_deref(), Some("psp_ch_999"));
    assert_eq!(reconcile_calls.load(Ordering::SeqCst), 1);

    let reconciled_again = store
        .reconcile_effect_outside_tx(&tenant, &effect_id, &recovery_adapter)
        .await
        .unwrap();
    assert_eq!(reconciled_again.state, EffectState::Confirmed);
    assert_eq!(charge_calls.load(Ordering::SeqCst), 1);

    for _ in 0..2 {
        let _ = store
            .submit_attestation(&Attestation {
                tenant: tenant.clone(),
                id: uuid::Uuid::new_v4().to_string(),
                agreement_id: agreement_id.clone(),
                obligation_id: capture_ob_id.clone(),
                attester_principal_id: principal_id.clone(),
                attestation_type: "psp.capture.webhook".into(),
                proof_digest: canonical_sha256(&"psp_ch_999").unwrap(),
                evidence: serde_json::json!({"externalRef": "psp_ch_999"}),
                idempotency_key: format!("wh-dup-{run_id}"),
            })
            .await
            .unwrap();
    }
    assert_eq!(
        store
            .count_attestations(&tenant, &agreement_id)
            .await
            .unwrap(),
        1
    );
    server_handle.abort();
}

/// The shop deactivates a buyer in the moment they first trade: the first purchase waits for that decision and keeps it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_first_purchase_keeps_a_principal_deactivated_meanwhile() {
    let store = connect_store().await;
    let tenant = format!("t-meanwhile-{}", uuid::Uuid::new_v4());
    // The shop may use the name the checkout would give, or one of its own.
    for (party, name) in [("acct-1", "principal:acct-1"), ("acct-2", "crm-2")] {
        let mut shop = scoped(&store, &tenant).await;
        PgKernelStore::upsert_principal_in_conn(
            &mut shop,
            &Principal {
                tenant: tenant.clone(),
                id: name.into(),
                party_ref: party.into(),
                display_kind: "customer".into(),
                active: false,
                revision: 1,
            },
        )
        .await
        .unwrap();
        let mut purchase = scoped(&store, &tenant).await;
        let trading = tokio::spawn({
            let tenant = tenant.clone();
            async move {
                let found = PgKernelStore::party_principal_in_conn(
                    &mut purchase,
                    &tenant,
                    party,
                    "customer",
                )
                .await;
                purchase.commit().await.unwrap();
                found
            }
        });
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        assert!(!trading.is_finished(), "the purchase waits for the shop");
        shop.commit().await.unwrap();
        let principal = trading.await.unwrap().expect("the party has a principal");
        assert_eq!(
            (principal.id.as_str(), principal.active),
            (name, false),
            "{party}"
        );
    }
}

/// A model compiled elsewhere passes the same checks as one compiled here before it is stored.
#[tokio::test]
async fn a_model_from_elsewhere_is_checked_before_it_is_stored() {
    let store = connect_store().await;
    let tenant = format!("t-elsewhere-{}", uuid::Uuid::new_v4());
    let lock = |change: fn(&mut ObligationNode)| {
        let mut lock = compile_model(
            ModelDefinition {
                model_id: "elsewhere".into(),
                version: "1.0.0".into(),
                required_capabilities: Vec::new(),
                parameters: BTreeMap::new(),
                obligations: vec![ObligationNode {
                    node_key: "deliver".into(),
                    debtor_party: "merchant".into(),
                    creditor_party: "buyer".into(),
                    type_uri: "veyndo:test:deliver".into(),
                    payload: serde_json::json!({}),
                    state: ObligationState::Pending,
                    trigger_kind: "manual".into(),
                }],
                edges: Vec::new(),
            },
            &resolve_project(
                ProjectSpec {
                    project_id: "elsewhere".into(),
                    module_requirements: BTreeMap::new(),
                    required_capabilities: Vec::new(),
                },
                &[],
            )
            .unwrap(),
        )
        .unwrap();
        change(&mut lock.definition.obligations[0]);
        lock
    };
    for (what, changed) in [
        (
            "a trigger",
            lock(|node| node.trigger_kind = "whenever".into()),
        ),
        (
            "contact data",
            lock(|node| node.payload = serde_json::json!({"notify": "vera@example.test"})),
        ),
        (
            "contact data as a side",
            lock(|node| node.creditor_party = "vera@example.test".into()),
        ),
    ] {
        let refused = store.publish_model_lock(&tenant, &changed).await;
        assert_eq!(refused.expect_err(what).code, "validation_error", "{what}");
    }
    store
        .publish_model_lock(&tenant, &lock(|_| ()))
        .await
        .expect("nothing of a refused model is stored");
}

/// A transaction that sees and writes the rows of one shop.
async fn scoped(store: &PgKernelStore, tenant: &str) -> sqlx::Transaction<'static, sqlx::Postgres> {
    let mut tx = store.pool().begin().await.unwrap();
    sqlx::query("SELECT set_config('rac.tenant', $1, true)")
        .bind(tenant)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx
}
