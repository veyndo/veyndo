//! Real PostgreSQL suite for the kernel history: replay from events, evidence modes, idempotent postings, metering closes and peak occupancy.
#![cfg(feature = "server")]
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use std::collections::BTreeMap;
use std::env;
use veyndo_kernel::allocation::{AllocationState, ResourcePool, ResourceRef, TimeWindow};
use veyndo_kernel::binding::{Amendment, ModelDefinition, OfferVersion, SELLER_PARTY};
use veyndo_kernel::effects::{
    Attestation, AttestationMode, EffectOutcome, MeterReading, OutboxEffect,
};
use veyndo_kernel::ledger::{LedgerAccount, LedgerEntry, LedgerTransaction};
use veyndo_kernel::obligation_dag::{ObligationEdge, ObligationNode, ObligationState};
use veyndo_kernel::principal::Principal;
use veyndo_kernel::replay::EntityKind;
use veyndo_kernel::store::party_names::NamedParty;
use veyndo_kernel::store::{Acceptance, NewOutboxEffect, PeriodClose, PeriodSide, PgKernelStore};
use veyndo_kernel::traits::{
    EffectAdapterPort, KernelError, PortRuntimeKind, ProjectSpec, VersionedPortId,
    canonical_sha256, compile_model, resolve_project,
};
use veyndo_kernel::valuation::{ReferenceLinearValuation, ValuationInput, bundled_rules};

/// One tenant with a two-party agreement, on its own ids so the tests can share a database.
struct Shop {
    store: PgKernelStore,
    tenant: String,
    agreement: String,
}

/// An effect adapter whose other side always answers.
struct Notified(VersionedPortId);

#[veyndo_kernel::async_trait::async_trait]
impl EffectAdapterPort for Notified {
    fn adapter_id(&self) -> &VersionedPortId {
        &self.0
    }
    async fn dispatch(&self, effect: &OutboxEffect) -> EffectOutcome {
        EffectOutcome::Confirmed {
            external_ref: format!("notice-{}", effect.id),
        }
    }
    async fn reconcile(&self, effect: &OutboxEffect) -> EffectOutcome {
        self.dispatch(effect).await
    }
}

async fn connect_store() -> PgKernelStore {
    let url = env::var("KERNEL_TEST_DATABASE_URL")
        .or_else(|_| env::var("DATABASE_URL"))
        .expect("KERNEL_TEST_DATABASE_URL names the PostgreSQL database of this suite");
    let pool = PgPoolOptions::new()
        .max_connections(24)
        .connect(&url)
        .await
        .expect("connect PostgreSQL");
    let store = PgKernelStore::new(pool);
    store
        .apply_kernel_migrations()
        .await
        .expect("apply kernel migrations");
    // A second run finds both migrations applied and changes nothing.
    store
        .apply_kernel_migrations()
        .await
        .expect("repeat kernel migrations");
    store
}

fn node(key: &str) -> ObligationNode {
    ObligationNode {
        node_key: key.into(),
        debtor_party: "seller".into(),
        creditor_party: "buyer".into(),
        type_uri: format!("test:{key}"),
        payload: json!({}),
        state: ObligationState::Pending,
        trigger_kind: "manual".into(),
    }
}

fn edge(from: &str, to: &str) -> ObligationEdge {
    ObligationEdge {
        from_node: from.into(),
        to_node: to.into(),
        edge_kind: "precondition".into(),
    }
}

impl Shop {
    /// An agreement that bills ten cents for each call after the fifth of a period.
    async fn open(name: &str) -> Self {
        let tariff = json!({"unit": "call", "includedUnits": 5, "minorPerUnit": 10});
        Self::open_with(name, tariff).await
    }

    /// Commit an agreement with the chain `reserve -> hand_over -> return`, this tariff, one held room and one effect.
    async fn open_with(name: &str, tariff: serde_json::Value) -> Self {
        let store = connect_store().await;
        let tenant = format!("{name}-{}", uuid::Uuid::new_v4());
        for party in ["seller", "buyer"] {
            store
                .upsert_principal(&Principal {
                    tenant: tenant.clone(),
                    id: party.into(),
                    party_ref: format!("ext:{party}"),
                    display_kind: "external".into(),
                    active: true,
                    revision: 1,
                })
                .await
                .unwrap();
        }
        let project = resolve_project(
            ProjectSpec {
                project_id: "history".into(),
                module_requirements: BTreeMap::new(),
                required_capabilities: Vec::new(),
            },
            &[],
        )
        .unwrap();
        let lock = compile_model(
            ModelDefinition {
                model_id: "history.chain".into(),
                version: "1.0.0".into(),
                required_capabilities: Vec::new(),
                parameters: BTreeMap::new(),
                obligations: vec![
                    node("reserve"),
                    node("hand_over"),
                    ObligationNode {
                        payload: json!({"tariff": tariff}),
                        ..node("return")
                    },
                ],
                edges: vec![edge("reserve", "hand_over"), edge("hand_over", "return")],
            },
            &project,
        )
        .unwrap();
        store.publish_model_lock(&tenant, &lock).await.unwrap();
        store
            .publish_offer(&OfferVersion {
                tenant: tenant.clone(),
                id: "offer".into(),
                model_lock_id: lock.id.clone(),
                offer_version: 1,
                digest: canonical_sha256(&"offer").unwrap(),
                parameters: BTreeMap::new(),
                active: true,
            })
            .await
            .unwrap();
        let quote = store
            .create_quote(
                &tenant,
                "quote",
                "offer",
                1,
                "buyer",
                &ReferenceLinearValuation::new("eval.linear", "1.0.0"),
                ValuationInput {
                    selection_key: "unit".into(),
                    unit_minor: 100,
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
        store
            .upsert_resource_pool(&pool(&tenant, "room", 1))
            .await
            .unwrap();
        let room = store
            .reserve_allocation(
                &tenant,
                "room",
                "buyer",
                1,
                600,
                Some(TimeWindow::new(1_000, 2_000).unwrap()),
                "room-1",
            )
            .await
            .unwrap();
        let agreement = store
            .commit_agreement(
                &tenant,
                &quote.id,
                std::slice::from_ref(&room.id),
                vec!["buyer".into(), "seller".into()],
                BTreeMap::new(),
                None,
                vec![NewOutboxEffect {
                    tenant: tenant.clone(),
                    id: "effect".into(),
                    agreement_id: None,
                    obligation_id: None,
                    adapter_id: "notify".into(),
                    action: "notify".into(),
                    payload: json!({"text": "committed"}),
                    idempotency_key: "effect".into(),
                }],
                "agreement",
            )
            .await
            .unwrap()
            .id;
        Self {
            store,
            tenant,
            agreement,
        }
    }

    async fn states(&self) -> BTreeMap<String, ObligationState> {
        self.store
            .list_obligations(&self.tenant, &self.agreement)
            .await
            .unwrap()
            .into_iter()
            .map(|(_, n)| (n.node_key, n.state))
            .collect()
    }

    async fn attest(
        &self,
        node_key: &str,
        key: &str,
        mode: AttestationMode,
    ) -> Result<(bool, ObligationState), String> {
        let obligation_id = self
            .store
            .list_obligations(&self.tenant, &self.agreement)
            .await
            .unwrap()
            .into_iter()
            .find(|(_, n)| n.node_key == node_key)
            .unwrap()
            .0;
        let mut tx = self.begin().await;
        let receipt = PgKernelStore::attest_in_conn(
            &mut tx,
            &Attestation {
                tenant: self.tenant.clone(),
                id: uuid::Uuid::new_v4().to_string(),
                agreement_id: self.agreement.clone(),
                obligation_id,
                attester_principal_id: "seller".into(),
                attestation_type: format!("test:{key}"),
                proof_digest: canonical_sha256(&key).unwrap(),
                evidence: json!({"key": key}),
                idempotency_key: key.into(),
            },
            mode,
        )
        .await
        .map_err(|e| e.code)?;
        tx.commit().await.unwrap();
        Ok((receipt.created, receipt.state))
    }

    async fn begin(&self) -> sqlx::Transaction<'_, sqlx::Postgres> {
        let mut tx = self.store.pool().begin().await.unwrap();
        sqlx::query("SELECT set_config('rac.tenant', $1, true)")
            .bind(&self.tenant)
            .execute(&mut *tx)
            .await
            .unwrap();
        tx
    }

    async fn account(&self, id: &str) {
        self.store
            .ensure_ledger_account(&LedgerAccount {
                tenant: self.tenant.clone(),
                id: id.into(),
                agreement_id: Some(self.agreement.clone()),
                holder_ref: id.into(),
                account_kind: "test".into(),
                unit: "EUR".into(),
                balance_minor: 0,
                revision: 1,
            })
            .await
            .unwrap();
    }

    fn posting(&self, id: &str, key: &str, amount: i64) -> LedgerTransaction {
        LedgerTransaction {
            tenant: self.tenant.clone(),
            id: id.into(),
            agreement_id: Some(self.agreement.clone()),
            idempotency_key: key.into(),
            description: "test".into(),
            reversals_tx_id: None,
            entries: vec![
                LedgerEntry::debit("receivable", "EUR", amount),
                LedgerEntry::credit("revenue", "EUR", amount),
            ],
        }
    }

    async fn meter(&self, period: &str, key: &str, quantity: i64) -> Result<bool, String> {
        self.store
            .record_meter_reading(&MeterReading {
                tenant: self.tenant.clone(),
                id: uuid::Uuid::new_v4().to_string(),
                agreement_id: self.agreement.clone(),
                period_key: period.into(),
                meter_key: "calls".into(),
                quantity,
                unit: "call".into(),
                idempotency_key: key.into(),
                period_closed: false,
            })
            .await
            .map_err(|e| e.code)
    }

    /// Close a period on the agreed terms; returns `(posting, amount, created)`.
    async fn close(&self, period: &str, key: &str) -> Result<(Option<String>, i64, bool), String> {
        let side = |account_prefix| PeriodSide {
            account_prefix,
            holder: "party",
        };
        let find_rule = |rule: &VersionedPortId| {
            bundled_rules()
                .into_iter()
                .find(|bundled| bundled.port_id() == rule)
                .ok_or_else(|| KernelError::conflict("price rule missing"))
        };
        let mut tx = self.begin().await;
        let receipt = PgKernelStore::close_agreed_period_in_conn(
            &mut tx,
            &PeriodClose {
                tenant: &self.tenant,
                agreement_id: &self.agreement,
                period_key: period,
                buyer: side("receivable"),
                seller: side("revenue"),
                idempotency_key: key,
                actor: "p-clerk",
            },
            &find_rule,
        )
        .await
        .map_err(|e| e.code)?;
        tx.commit().await.unwrap();
        Ok((
            receipt.ledger_transaction_id,
            receipt.bill.total_minor,
            receipt.created,
        ))
    }

    async fn run(&self, sql: &'static str) {
        let mut tx = self.begin().await;
        sqlx::query(sql)
            .bind(&self.tenant)
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
}

fn pool(tenant: &str, id: &str, capacity: i64) -> ResourcePool {
    ResourcePool {
        tenant: tenant.into(),
        id: id.into(),
        resource: ResourceRef {
            owner: "seller".into(),
            kind: "room".into(),
            id: id.into(),
            rev: 1,
        },
        capacity,
        unit: "slot".into(),
    }
}

/// Every kind of kernel write, then a replay of the agreement and of the tenant, then the edits a replay must notice.
#[tokio::test]
async fn replay_rebuilds_every_row_and_names_each_unexplained_change() {
    let shop = Shop::open("replay").await;
    shop.account("receivable").await;
    shop.account("revenue").await;
    shop.store
        .post_ledger_transaction(&shop.posting("ltx-1", "ltx-1", 700))
        .await
        .unwrap();
    shop.attest("reserve", "reserved", AttestationMode::Settle)
        .await
        .unwrap();
    shop.attest("reserve", "note", AttestationMode::Evidence)
        .await
        .unwrap();
    shop.meter("2026-12", "reading-1", 40).await.unwrap();
    shop.close("2026-12", "close-1").await.unwrap();
    shop.store
        .dispatch_effect_outside_tx(
            &shop.tenant,
            "effect",
            &Notified(
                VersionedPortId::new(
                    "notify",
                    "1.0.0",
                    PortRuntimeKind::NativeRust,
                    "0".repeat(64),
                )
                .unwrap(),
            ),
        )
        .await
        .unwrap();
    shop.store
        .upsert_resource_pool(&pool(&shop.tenant, "room", 3))
        .await
        .unwrap();

    let mut tx = shop.begin().await;
    let scoped = PgKernelStore::replay_in_conn(&mut tx, &shop.tenant, Some(&shop.agreement))
        .await
        .unwrap();
    drop(tx);
    assert!(scoped.matches, "{:?}", scoped.differences);
    let whole = shop.store.replay_tenant(&shop.tenant).await.unwrap();
    assert!(whole.matches, "{:?}", whole.differences);
    for (kind, rows) in [
        (EntityKind::Principal, 2),
        (EntityKind::ResourcePool, 1),
        (EntityKind::Allocation, 1),
        (EntityKind::ModelLock, 1),
        (EntityKind::Offer, 1),
        (EntityKind::Quote, 1),
        (EntityKind::Agreement, 1),
        (EntityKind::Obligation, 3),
        (EntityKind::LedgerAccount, 4),
        (EntityKind::Effect, 1),
        (EntityKind::MeterPeriod, 1),
    ] {
        for report in [&scoped, &whole] {
            let table = report.tables[&kind];
            assert_eq!(
                (table.stored, table.rebuilt, table.equal),
                (rows, rows, rows),
                "{kind:?}"
            );
        }
    }

    // The history and the evidence cannot be rewritten to match an edited row.
    for sql in [
        "UPDATE kernel_state_events SET payload = '{}' WHERE tenant = $1",
        "DELETE FROM kernel_state_events WHERE tenant = $1",
        "DELETE FROM kernel_attestations WHERE tenant = $1",
        "DELETE FROM kernel_obligation_edges WHERE tenant = $1",
        "UPDATE kernel_meter_readings SET quantity = quantity + 1 WHERE tenant = $1",
        "UPDATE kernel_meter_readings SET period_closed = false WHERE tenant = $1",
    ] {
        let mut tx = shop.begin().await;
        let refused = sqlx::query(sql).bind(&shop.tenant).execute(&mut *tx).await;
        assert!(refused.is_err(), "{sql} went through");
    }

    // Each direct edit of a state row is one named difference.
    shop.run("UPDATE kernel_obligations SET state = 'satisfied' WHERE tenant = $1 AND node_key = 'return'")
        .await;
    shop.run(
        "UPDATE kernel_ledger_accounts SET balance_minor = balance_minor + 1 WHERE tenant = $1 AND id = 'revenue'",
    )
    .await;
    shop.run("DELETE FROM kernel_outbox_effects WHERE tenant = $1")
        .await;
    shop.run(
        "INSERT INTO kernel_principals (tenant, id, party_ref, display_kind) VALUES ($1, 'intruder', 'x', 'x')",
    )
    .await;
    let edited = shop.store.replay_tenant(&shop.tenant).await.unwrap();
    assert!(!edited.matches);
    let found: Vec<(EntityKind, &str, Option<&str>)> = edited
        .differences
        .iter()
        .map(|d| (d.entity_kind, d.reason.as_str(), d.field.as_deref()))
        .collect();
    assert_eq!(
        found,
        [
            (EntityKind::Principal, "missing_history", None),
            (EntityKind::Obligation, "changed", Some("state")),
            (EntityKind::LedgerAccount, "changed", Some("balance_minor")),
            (EntityKind::Effect, "missing_row", None),
        ]
    );
    let balance = &edited.differences[2];
    assert_eq!(
        (&balance.replayed, &balance.stored),
        (&json!(-700), &json!(-699))
    );
}

/// Evidence out of order waits for its preconditions, evidence without settlement changes no state.
#[tokio::test]
async fn attestation_modes_and_amendments_drive_the_graph() {
    use ObligationState::{Pending, Ready, Satisfied};
    let shop = Shop::open("modes").await;
    let state = |s: &BTreeMap<String, ObligationState>| (s["reserve"], s["hand_over"], s["return"]);
    assert_eq!(state(&shop.states().await), (Ready, Pending, Pending));

    let early = shop
        .attest("return", "early", AttestationMode::Settle)
        .await;
    assert_eq!(early.unwrap_err(), "conflict");
    let waiting = shop
        .attest("hand_over", "handed", AttestationMode::SettleWhenReady)
        .await
        .unwrap();
    assert_eq!(waiting, (true, Pending));
    let note = shop
        .attest("return", "damage", AttestationMode::Evidence)
        .await
        .unwrap();
    assert_eq!(note, (true, Pending));
    assert_eq!(state(&shop.states().await), (Ready, Pending, Pending));

    // The missing first step settles and takes the waiting second one along; the note settles nothing.
    let first = shop
        .attest("reserve", "reserved", AttestationMode::Settle)
        .await
        .unwrap();
    assert_eq!(first, (true, Satisfied));
    assert_eq!(state(&shop.states().await), (Satisfied, Satisfied, Ready));

    let repeated = shop
        .attest("reserve", "reserved", AttestationMode::Settle)
        .await
        .unwrap();
    assert_eq!(repeated, (false, Satisfied));
    let elsewhere = shop
        .attest("return", "reserved", AttestationMode::Settle)
        .await;
    assert_eq!(elsewhere.unwrap_err(), "conflict");

    // An added step behind a satisfied one opens with the amendment, and so does one behind a step that is left out.
    let proposed = shop
        .store
        .propose_amendment(&Amendment {
            tenant: shop.tenant.clone(),
            id: "amendment".into(),
            agreement_id: shop.agreement.clone(),
            amendment_seq: 1,
            delta_dag: json!({
                "addNodes": [node("inspect"), node("invoice")],
                "addEdges": [edge("hand_over", "inspect"), edge("return", "invoice")],
                "cancelNodeKeys": ["return"],
            }),
            delta_ledger: json!({}),
            state: "proposed".into(),
            proposer_principal_id: "seller".into(),
            proposer_party: Some(SELLER_PARTY.into()),
            approved_by_principal_id: None,
            digest: String::new(),
            idempotency_key: "amendment".into(),
        })
        .await
        .unwrap();
    for _ in 0..2 {
        let agreement = shop
            .store
            .accept_amendment(
                &shop.tenant,
                &shop.agreement,
                "amendment",
                Acceptance {
                    principal_id: "buyer",
                    party: "buyer",
                    proposal_digest: &proposed.digest,
                },
            )
            .await
            .unwrap();
        assert_eq!(agreement.revision, 2);
    }
    let states = shop.states().await;
    assert_eq!((states["inspect"], states["invoice"]), (Ready, Ready));
    assert_eq!(states["return"], ObligationState::Cancelled);
    let report = shop.store.replay_tenant(&shop.tenant).await.unwrap();
    assert!(report.matches, "{:?}", report.differences);
}

/// A key names one posting: repeats return it, other amounts are refused, parallel repeats post once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ledger_key_names_one_posting() {
    let shop = std::sync::Arc::new(Shop::open("posting").await);
    shop.account("receivable").await;
    shop.account("revenue").await;
    let mut jobs = tokio::task::JoinSet::new();
    for n in 0..12 {
        let shop = shop.clone();
        jobs.spawn(async move {
            shop.store
                .post_ledger_transaction(&shop.posting(&format!("ltx-{n}"), "one", 900))
                .await
                .unwrap()
        });
    }
    let receipts = jobs.join_all().await;
    assert_eq!(receipts.iter().filter(|r| r.created).count(), 1);
    assert!(
        receipts
            .iter()
            .all(|r| r.transaction_id == receipts[0].transaction_id)
    );
    let other = shop
        .store
        .post_ledger_transaction(&shop.posting("ltx-x", "one", 901))
        .await;
    assert_eq!(other.unwrap_err().code, "conflict");
    let accounts = shop
        .store
        .read_ledger_accounts(&shop.tenant, Some(&shop.agreement))
        .await
        .unwrap();
    let balances: Vec<i64> = accounts.iter().map(|a| a.balance_minor).collect();
    assert_eq!(balances, [900, -900]);
}

/// A period closes once with the amount its agreement gives; the same call answers the same, another key is refused.
#[tokio::test]
async fn metering_close_repeats_and_never_bills_twice() {
    let shop = Shop::open("metering").await;
    assert_eq!(shop.meter("p1", "e1", 30).await, Ok(true));
    assert_eq!(shop.meter("p1", "e1", 30).await, Ok(false));
    assert_eq!(shop.meter("p1", "e1", 31).await, Err("conflict".into()));
    // Five calls are included, twenty-five cost ten each.
    let (posting, amount, created) = shop.close("p1", "c1").await.unwrap();
    assert!(posting.is_some() && created);
    assert_eq!(amount, 250);
    assert_eq!(
        shop.close("p1", "c1").await,
        Ok((posting.clone(), 250, false))
    );
    assert_eq!(shop.close("p1", "c2").await, Err("conflict".into()));
    // A late repeat of a known reading is not an error, a new reading is.
    assert_eq!(shop.meter("p1", "e1", 30).await, Ok(false));
    assert_eq!(shop.meter("p1", "e2", 1).await, Err("conflict".into()));
    // A period without usage costs nothing here and closes the same way.
    assert_eq!(shop.close("p2", "c3").await, Ok((None, 0, true)));
    assert_eq!(shop.close("p2", "c3").await, Ok((None, 0, false)));
    assert_eq!(shop.close("p2", "c4").await, Err("conflict".into()));
    // One key posts one period: another period stays open instead of closing without a posting.
    assert_eq!(shop.meter("p4", "e4", 30).await, Ok(true));
    assert_eq!(shop.close("p4", "c1").await, Err("conflict".into()));
    let (own, _, created) = shop.close("p4", "c6").await.unwrap();
    assert!(own.is_some() && own != posting && created);
    let report = shop.store.replay_tenant(&shop.tenant).await.unwrap();
    assert!(report.matches, "{:?}", report.differences);
    assert_eq!(report.tables[&EntityKind::MeterPeriod].equal, 3);

    // A base fee is owed without any usage, once.
    let fee = Shop::open_with(
        "base-fee",
        json!({"unit": "call", "baseMinor": 990, "minorPerUnit": 10}),
    )
    .await;
    let (posting, amount, _) = fee.close("p3", "c5").await.unwrap();
    assert!(posting.is_some());
    assert_eq!(amount, 990);
    assert_eq!(fee.close("p3", "c5").await, Ok((posting, 990, false)));
}

/// Capacity counts the busiest instant: two bookings that never meet leave room for a third one across both.
#[tokio::test]
async fn windows_share_capacity_only_while_they_overlap() {
    let shop = Shop::open("window").await;
    shop.store
        .upsert_resource_pool(&pool(&shop.tenant, "cars", 2))
        .await
        .unwrap();
    let book = async |from, to, key: &'static str| {
        shop.store
            .reserve_allocation(
                &shop.tenant,
                "cars",
                "buyer",
                1,
                600,
                Some(TimeWindow::new(from, to).unwrap()),
                key,
            )
            .await
            .map_err(|e| e.code)
    };
    let first = book(100, 200, "a").await.unwrap();
    book(200, 300, "b").await.unwrap();
    book(100, 300, "c").await.unwrap();
    assert_eq!(book(150, 250, "d").await.unwrap_err(), "conflict");
    book(300, 400, "e").await.unwrap();
    // The key repeats its booking and never moves to another window.
    assert_eq!(book(100, 200, "a").await.unwrap().id, first.id);
    assert_eq!(book(100, 201, "a").await.unwrap_err(), "conflict");
    for revision in [2, 2] {
        let released = shop
            .store
            .release_allocation(&shop.tenant, &first.id)
            .await
            .unwrap();
        assert_eq!(released.state, AllocationState::Released);
        assert_eq!(released.revision, revision);
    }
    book(100, 200, "f").await.unwrap();
}

/// The words an earlier release wrote down for a buyer.
const WORDS: &str = "Ada-Lovelace";

impl Shop {
    /// An agreement that names its buyer in words, as an earlier release opened it. One account names the agreement,
    /// the other belongs to it by its entry only.
    async fn worded(&self, key: &str) -> NamedParty {
        let principal = format!("principal:{WORDS}");
        let mut tx = self.begin().await;
        PgKernelStore::party_principal_in_conn(&mut tx, &self.tenant, WORDS, "customer")
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let quote = self
            .store
            .create_quote(
                &self.tenant,
                &format!("quote:{key}"),
                "offer",
                1,
                &principal,
                &ReferenceLinearValuation::new("eval.linear", "1.0.0"),
                ValuationInput {
                    selection_key: "unit".into(),
                    unit_minor: 100,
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
        let agreement = self
            .store
            .commit_agreement(
                &self.tenant,
                &quote.id,
                &[],
                vec![principal.clone(), "seller".into()],
                BTreeMap::new(),
                None,
                Vec::new(),
                key,
            )
            .await
            .unwrap()
            .id;
        let accounts = [
            (format!("deposit:{key}"), Some(agreement.clone())),
            (format!("receivable:{key}"), None),
        ];
        for (id, agreement_id) in accounts {
            self.store
                .ensure_ledger_account(&LedgerAccount {
                    tenant: self.tenant.clone(),
                    id,
                    agreement_id,
                    holder_ref: WORDS.into(),
                    account_kind: "receivable".into(),
                    unit: "EUR".into(),
                    balance_minor: 0,
                    revision: 1,
                })
                .await
                .unwrap();
        }
        self.store
            .post_ledger_transaction(&LedgerTransaction {
                agreement_id: Some(agreement.clone()),
                entries: vec![
                    LedgerEntry::debit(format!("receivable:{key}"), "EUR", 100),
                    LedgerEntry::credit("revenue", "EUR", 100),
                ],
                ..self.posting(&format!("placed:{key}"), &format!("placed:{key}"), 100)
            })
            .await
            .unwrap();
        NamedParty {
            tenant: self.tenant.clone(),
            agreement,
            idempotency_key: key.into(),
            principal,
            party_ref: WORDS.into(),
        }
    }

    /// How many rows and events hold the words.
    async fn mentions(&self) -> i64 {
        let mut tx = self.begin().await;
        sqlx::query_scalar(
            "SELECT count(*) FROM (
               SELECT to_jsonb(k)::text AS stored FROM kernel_principals k WHERE tenant = $1
               UNION ALL SELECT to_jsonb(k)::text FROM kernel_quotes k WHERE tenant = $1
               UNION ALL SELECT to_jsonb(k)::text FROM kernel_agreements k WHERE tenant = $1
               UNION ALL SELECT to_jsonb(k)::text FROM kernel_ledger_accounts k WHERE tenant = $1
               UNION ALL SELECT to_jsonb(k)::text FROM kernel_state_events k WHERE tenant = $1) entries
             WHERE strpos(stored, $2) > 0",
        )
        .bind(&self.tenant)
        .bind(WORDS)
        .fetch_one(&mut *tx)
        .await
        .unwrap()
    }

    async fn refer(&self, named: &NamedParty, reference: &str) -> bool {
        let mut tx = self.begin().await;
        let changed = PgKernelStore::refer_to_party_in_conn(&mut tx, named, reference, "guest")
            .await
            .unwrap();
        tx.commit().await.unwrap();
        changed
    }
}

/// A reference takes the place of the words in every row and in the history, which still explains the rows.
#[tokio::test]
async fn a_buyer_named_in_words_becomes_a_reference() {
    let shop = Shop::open("words").await;
    shop.account("revenue").await;
    let (first, second) = (shop.worded("order:1").await, shop.worded("order:2").await);
    let (all, listed) = (shop.mentions().await, async |after: &str| {
        let mut tx = shop.begin().await;
        PgKernelStore::named_parties_in_conn(&mut tx, "order:", (&shop.tenant, after), 10)
            .await
            .unwrap()
            .into_iter()
            .filter(|named| named.tenant == shop.tenant)
            .map(|named| named.agreement)
            .collect::<Vec<_>>()
    });
    let mut both = vec![first.agreement.clone(), second.agreement.clone()];
    both.sort();
    assert_eq!(listed("").await, both);
    assert_eq!(listed(&both[0]).await, both[1..]);

    assert!(shop.refer(&first, "cart:1").await);
    let left = shop.mentions().await;
    assert!(
        0 < left && left < all,
        "the other agreement keeps its words for now"
    );
    assert_eq!(listed("").await, std::slice::from_ref(&second.agreement));
    assert!(shop.refer(&second, "customer-2").await);
    assert!(!shop.refer(&second, "customer-2").await, "it happens once");
    assert_eq!(shop.mentions().await, 0);
    for (named, principal) in [
        (&first, "principal:cart:1"),
        (&second, "principal:customer-2"),
    ] {
        let mut tx = shop.begin().await;
        let agreement =
            PgKernelStore::get_agreement_in_conn(&mut tx, &shop.tenant, &named.agreement)
                .await
                .unwrap();
        assert_eq!(agreement.parties, [principal, "seller"]);
    }
    let whole = shop.store.replay_tenant(&shop.tenant).await.unwrap();
    assert!(whole.matches, "{:?}", whole.differences);

    // Naming a party opens the history for that one replacement and for nothing else.
    let words = json!({"namedPrincipal": "buyer", "named": "x", "principal": "principal:cart:3", "reference": "cart:3"});
    let reference = json!({"namedPrincipal": "principal:cart:1", "named": "cart:1", "principal": "principal:x", "reference": "x"});
    for (party, sql) in [
        (
            &words,
            "UPDATE kernel_state_events SET payload = public.kernel_referred(payload, $2) || '{\"state\": \"ended\"}' WHERE tenant = $1 AND entity_kind = 'agreement'",
        ),
        (
            &words,
            "DELETE FROM kernel_state_events WHERE tenant = $1 AND entity_id = 'buyer' AND $2::jsonb IS NOT NULL",
        ),
        (
            &reference,
            "UPDATE kernel_state_events SET payload = public.kernel_referred(payload, $2) WHERE tenant = $1 AND entity_kind = 'agreement'",
        ),
    ] {
        let mut tx = shop.begin().await;
        sqlx::query("SELECT set_config('rac.kernel_party', $1, true)")
            .bind(party.to_string())
            .execute(&mut *tx)
            .await
            .unwrap();
        let refused = sqlx::query(sql)
            .bind(&shop.tenant)
            .bind(party)
            .execute(&mut *tx)
            .await
            .unwrap_err();
        assert!(refused.to_string().contains("append-only"), "{refused}");
    }
}

/// The statements of a migration in their order, with one space between words. The commerce set builds an index beside the
/// shop that sells, checks a constraint in a step of its own, protects its tables by policies and fills in rows from before in
/// portions; `schema_upgrade_large` counts those rows.
fn statements(script: &str) -> Vec<String> {
    let lines: Vec<&str> = script
        .lines()
        .filter(|line| {
            !line.trim_start().starts_with("--") && !line.contains(" VALIDATE CONSTRAINT ")
        })
        .collect();
    let (mut found, mut current) = (Vec::new(), String::new());
    for (part, text) in lines.join("\n").split("$$").enumerate() {
        // The body of a function is part of its statement.
        if part % 2 == 1 {
            current += &format!("$${text}$$");
            continue;
        }
        let mut pieces = text.split(';').peekable();
        while let Some(piece) = pieces.next() {
            current += piece;
            if pieces.peek().is_some() {
                found.push(std::mem::take(&mut current));
            }
        }
    }
    let plain = |statement: String| {
        let words: Vec<&str> = statement.split_whitespace().collect();
        let line = words.join(" ").replace(" CONCURRENTLY", "");
        line.replace(" USING btree", "")
    };
    let apart = [" ROW LEVEL SECURITY", " POLICY ", "'baseline'"];
    found
        .into_iter()
        .map(plain)
        .filter(|statement| !apart.iter().any(|word| statement.contains(word)))
        .collect()
}

/// What one of the two sets does and the other does not, apart from what names something only the server has.
fn differences(standalone: &str, commerce: &str, server: &[&str]) -> Vec<String> {
    let (kernel, shop) = (statements(standalone), statements(commerce));
    let missing = kernel
        .iter()
        .filter(|statement| !shop.contains(statement))
        .map(|statement| format!("only standalone: {statement}"));
    let more = shop
        .iter()
        .filter(|statement| {
            !kernel.contains(statement) && !server.iter().any(|name| statement.contains(name))
        })
        .map(|statement| format!("only commerce: {statement}"));
    missing.chain(more).collect()
}

/// The standalone and the commerce migrations create the same tables and guards; only the policies and the way they arrive differ.
#[test]
fn both_migration_sets_carry_the_same_kernel() {
    macro_rules! sets {
        ($standalone:literal, $commerce:literal) => {
            (
                include_str!(concat!("../../../migrations/kernel/", $standalone)),
                include_str!(concat!("../../../components/core/migrations/", $commerce)),
            )
        };
    }
    let events = sets!(
        "0002-kernel-state-events.sql",
        "0025-kernel-state-events.sql"
    );
    let terms = sets!(
        "0003-kernel-agreement-terms.sql",
        "0026-kernel-agreement-terms.sql"
    );
    let mandates = sets!("0004-mandate-authority.sql", "0027-mandate-authority.sql");
    let deadlines = sets!("0005-kernel-deadlines.sql", "0029-kernel-deadlines.sql");
    let offers = sets!("0005-offer-versions.sql", "0030-offer-versions.sql");
    let aftermath = sets!("0005-kernel-aftermath.sql", "0031-kernel-aftermath.sql");
    let history = sets!(
        "0036-agreement-terms-history.sql",
        "0036-agreement-names-and-terms-history.sql"
    );
    let scope: &[&str] = &["veyndo_append_only", "veyndo_configure_scope"];
    let published: &[&str] = &["publish_kernel_event", "trg_kernel_state_events_publish"];
    let names: &[&str] = &[
        "kernel_agreement_names",
        "kernel_agreements_names",
        "kernel_names_of_agreement",
    ];
    for ((standalone, commerce), statements_at_least, server) in [
        (events, 10, &[][..]),
        (terms, 6, &[][..]),
        (mandates, 12, scope),
        (deadlines, 4, published),
        (offers, 2, &[][..]),
        (aftermath, 8, &[][..]),
        (history, 3, names),
    ] {
        let found = statements(standalone);
        assert!(found.len() >= statements_at_least, "{found:#?}");
        let same: Vec<String> = Vec::new();
        assert_eq!(differences(standalone, commerce, server), same);
        // A statement that one set leaves out is named, whichever it is.
        for left_out in &found {
            let rest: Vec<String> = found
                .iter()
                .filter(|statement| *statement != left_out)
                .cloned()
                .collect();
            let shorter = format!("{};", rest.join(";"));
            assert_ne!(differences(&shorter, commerce, server), same, "{left_out}");
        }
    }
}
