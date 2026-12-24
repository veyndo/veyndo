//! Real PostgreSQL 17.11 Ring-0 algebraic compiler, A1/A2 adversarial, and 4 orthogonal reference composition suite.
#![cfg(feature = "server")]
use sqlx::postgres::PgPoolOptions;
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::sync::Arc;
use veyndo_kernel::algebra::{
    AlgebraicBlueprint, AlgebraicParameterSpec, SubmodelMount, UnitKind, compile_algebraic_model,
};
use veyndo_kernel::allocation::{ResourcePool, ResourceRef, TimeWindow};
use veyndo_kernel::binding::{Agreement, Amendment, ModelLock, OfferVersion, SELLER_PARTY};
use veyndo_kernel::effects::{Attestation, MeterReading};
use veyndo_kernel::ledger::{LedgerAccount, LedgerEntry, LedgerTransaction};
use veyndo_kernel::obligation_dag::{ObligationEdge, ObligationNode, ObligationState};
use veyndo_kernel::principal::{Mandate, Principal};
use veyndo_kernel::store::{
    Acceptance, Binding, NewOutboxEffect, PeriodClose, PeriodCloseReceipt, PeriodSide,
    PgKernelStore,
};
use veyndo_kernel::traits::{
    KernelError, KernelRegistry, ProjectLock, ValuationPort, VersionedPortId, canonical_sha256,
};
use veyndo_kernel::valuation::{ReferenceLinearValuation, ValuationInput};
use veyndo_kernel::wasm::{LINEAR_EVALUATOR_WAT, WasmResourceBudget, WasmValuationPort};

/// Novel 3rd-party Wasm component computing `unit * (qty + usage) + 500` minor-unit surcharge + tax.
const FOREIGN_SURCHARGE_WAT: &str = r#"
(component
  (core module $m
    (memory (export "memory") 1 4)
    (global $bump (mut i32) (i32.const 4096))
    (data (i32.const 64) "surcharge")

    (func (export "cabi_realloc") (param $orig i32) (param $old_size i32) (param $align i32) (param $new_size i32) (result i32)
      (local $ptr i32)
      (local $mask i32)
      (local.set $mask (i32.sub (local.get $align) (i32.const 1)))
      (local.set $ptr (i32.and (i32.add (global.get $bump) (local.get $mask)) (i32.xor (local.get $mask) (i32.const -1))))
      (global.set $bump (i32.add (local.get $ptr) (local.get $new_size)))
      (local.get $ptr)
    )

    (func (export "evaluate-line")
      (param $sel_ptr i32) (param $sel_len i32)
      (param $unit_minor i64) (param $qty i64) (param $usage i64)
      (param $tax_bps i32) (param $cur_ptr i32) (param $cur_len i32)
      (result i32)
      (local $total_units i64)
      (local $net_minor i64)
      (local $tax_minor i64)
      (local $total_minor i64)
      (local $line_ptr i32)
      (local $res_ptr i32)

      (local.set $total_units (i64.add (local.get $qty) (local.get $usage)))
      (local.set $net_minor (i64.add (i64.mul (local.get $unit_minor) (local.get $total_units)) (i64.const 500)))
      (local.set $tax_minor (i64.div_s (i64.mul (local.get $net_minor) (i64.extend_i32_u (local.get $tax_bps))) (i64.const 10000)))
      (local.set $total_minor (i64.add (local.get $net_minor) (local.get $tax_minor)))

      (local.set $line_ptr (i32.const 1024))
      (i32.store (local.get $line_ptr) (local.get $sel_ptr))
      (i32.store (i32.add (local.get $line_ptr) (i32.const 4)) (local.get $sel_len))
      (i32.store (i32.add (local.get $line_ptr) (i32.const 8)) (local.get $cur_ptr))
      (i32.store (i32.add (local.get $line_ptr) (i32.const 12)) (local.get $cur_len))
      (i64.store (i32.add (local.get $line_ptr) (i32.const 16)) (local.get $unit_minor))
      (i64.store (i32.add (local.get $line_ptr) (i32.const 24)) (local.get $total_units))
      (i64.store (i32.add (local.get $line_ptr) (i32.const 32)) (local.get $total_minor))
      (i32.store (i32.add (local.get $line_ptr) (i32.const 40)) (local.get $tax_bps))
      (i64.store (i32.add (local.get $line_ptr) (i32.const 48)) (local.get $tax_minor))

      (local.set $res_ptr (i32.const 1280))
      (i32.store8 (local.get $res_ptr) (i32.const 1))
      (i32.store (i32.add (local.get $res_ptr) (i32.const 4)) (i32.const 64))
      (i32.store (i32.add (local.get $res_ptr) (i32.const 8)) (i32.const 9))
      (i32.store (i32.add (local.get $res_ptr) (i32.const 12)) (local.get $line_ptr))
      (i32.store (i32.add (local.get $res_ptr) (i32.const 16)) (i32.const 1))
      (i32.store (i32.add (local.get $res_ptr) (i32.const 20)) (local.get $cur_ptr))
      (i32.store (i32.add (local.get $res_ptr) (i32.const 24)) (local.get $cur_len))
      (i64.store (i32.add (local.get $res_ptr) (i32.const 32)) (local.get $total_minor))
      (i64.store (i32.add (local.get $res_ptr) (i32.const 40)) (local.get $tax_minor))
      (local.get $res_ptr)
    )
  )
  (core instance $mi (instantiate $m))
  (alias core export $mi "memory" (core memory $mem))
  (alias core export $mi "cabi_realloc" (core func $realloc))
  (type $priced-line (record
    (field "line-id" string)
    (field "unit" string)
    (field "unit-minor" s64)
    (field "quantity" u64)
    (field "total-minor" s64)
    (field "tax-bps" u32)
    (field "tax-minor" s64)
  ))
  (type $eval-result (record
    (field "accepted" bool)
    (field "reason-code" string)
    (field "lines" (list $priced-line))
    (field "currency" string)
    (field "total-minor" s64)
    (field "tax-minor" s64)
  ))
  (func $evaluate-line
    (param "selection-key" string)
    (param "unit-minor" s64)
    (param "quantity" u64)
    (param "usage-units" u64)
    (param "tax-bps" u32)
    (param "currency" string)
    (result $eval-result)
    (canon lift (core func $mi "evaluate-line") (memory $mem) (realloc $realloc))
  )
  (instance $evaluator
    (export "priced-line" (type $priced-line))
    (export "evaluation-result" (type $eval-result))
    (export "evaluate-line" (func $evaluate-line))
  )
  (export "veyndo:kernel/evaluator@1.0.0" (instance $evaluator))
)
"#;

fn db_url() -> String {
    env::var("KERNEL_TEST_DATABASE_URL")
        .or_else(|_| env::var("DATABASE_URL"))
        .unwrap_or_else(|_| "postgres://commerce:ci-only-password@127.0.0.1:15487/commerce".into())
}

async fn connect_store() -> PgKernelStore {
    let pool = PgPoolOptions::new()
        .max_connections(32)
        .connect(&db_url())
        .await
        .expect("connect real PostgreSQL for model algebra tests");
    let store = PgKernelStore::new(pool);
    store
        .apply_kernel_migrations()
        .await
        .expect("apply kernel migrations");
    store
}

fn project_lock_for(caps: &[&str]) -> ProjectLock {
    let capabilities: Vec<String> = caps.iter().map(|c| (*c).to_string()).collect();
    let lock_digest = canonical_sha256(&capabilities).unwrap();
    ProjectLock {
        project_id: "proj-algebra-test".into(),
        modules: BTreeMap::new(),
        capabilities,
        lock_digest,
    }
}

fn node(key: &str, debtor: &str, creditor: &str, uri: &str) -> ObligationNode {
    ObligationNode {
        node_key: key.into(),
        debtor_party: debtor.into(),
        creditor_party: creditor.into(),
        type_uri: uri.into(),
        payload: serde_json::json!({}),
        state: ObligationState::Ready,
        trigger_kind: "manual".into(),
    }
}

/// An obligation that bills metered usage of `unit` with this price.
fn metered(node: ObligationNode, unit: &str, minor_per_unit: i64) -> ObligationNode {
    ObligationNode {
        payload: serde_json::json!({"tariff": {"unit": unit, "minorPerUnit": minor_per_unit}}),
        ..node
    }
}

/// Close a period on the agreement's own terms; `rule` is the only price rule this process has.
async fn close_period(
    store: &PgKernelStore,
    tenant: &str,
    agreement_id: &str,
    period_key: &str,
    rule: Arc<dyn ValuationPort>,
    accounts: (&str, &str),
    idempotency_key: &str,
) -> Result<(PeriodCloseReceipt, Option<LedgerTransaction>), KernelError> {
    let find_rule = |agreed: &VersionedPortId| {
        if rule.port_id() == agreed {
            Ok(Arc::clone(&rule))
        } else {
            Err(KernelError::conflict("price rule missing"))
        }
    };
    store
        .close_agreed_period(
            &PeriodClose {
                tenant,
                agreement_id,
                period_key,
                buyer: PeriodSide {
                    account_prefix: accounts.0,
                    holder: "buyer",
                },
                seller: PeriodSide {
                    account_prefix: accounts.1,
                    holder: "seller",
                },
                idempotency_key,
                actor: "p-clerk",
            },
            &find_rule,
        )
        .await
}

async fn seed_party(store: &PgKernelStore, tenant: &str, id: &str, party_ref: &str) {
    store
        .upsert_principal(&Principal {
            tenant: tenant.into(),
            id: id.into(),
            party_ref: party_ref.into(),
            display_kind: "external".into(),
            active: true,
            revision: 1,
        })
        .await
        .expect("seed principal");
}

async fn ensure_acct(
    store: &PgKernelStore,
    tenant: &str,
    id: &str,
    holder_ref: &str,
    account_kind: &str,
    unit: &str,
) {
    store
        .ensure_ledger_account(&LedgerAccount {
            tenant: tenant.into(),
            id: id.into(),
            agreement_id: None,
            holder_ref: holder_ref.into(),
            account_kind: account_kind.into(),
            unit: unit.into(),
            balance_minor: 0,
            revision: 1,
        })
        .await
        .expect("ensure ledger account");
}

#[tokio::test]
async fn parameter_and_unit_digest_sensitivity() {
    let store = connect_store().await;
    let run_id = uuid::Uuid::new_v4().to_string();
    let tenant = format!("t-digest-{run_id}");
    let pl = project_lock_for(&["cap.valuation"]);

    let base_bp = |currency: &str, period_secs: i64| AlgebraicBlueprint {
        model_id: "metered-contract".into(),
        version: "1.0.0".into(),
        required_capabilities: vec!["cap.valuation".into()],
        pinned_ports: BTreeMap::new(),
        parameters: BTreeMap::from([
            (
                "tariff".into(),
                AlgebraicParameterSpec {
                    unit: UnitKind::Money,
                    required: true,
                    min: Some(0),
                    max: None,
                    currency: Some(currency.into()),
                    default: None,
                },
            ),
            (
                "period".into(),
                AlgebraicParameterSpec {
                    unit: UnitKind::Duration,
                    required: true,
                    min: Some(60),
                    max: None,
                    currency: None,
                    default: None,
                },
            ),
        ]),
        values: BTreeMap::from([
            (
                "tariff".into(),
                serde_json::json!({"amountMinor": 1500, "currency": currency, "unit": "money"}),
            ),
            (
                "period".into(),
                serde_json::json!({"seconds": period_secs, "unit": "duration"}),
            ),
        ]),
        obligations: vec![node(
            "settle_period",
            "buyer",
            "seller",
            "veyndo:ledger:settle",
        )],
        edges: Vec::new(),
        submodels: Vec::new(),
        cross_edges: Vec::new(),
        exports: vec!["settle_period".into()],
    };

    let l_eur_30d = compile_algebraic_model(
        "metered-contract",
        "1.0.0",
        &[base_bp("EUR", 2_592_000)],
        &pl,
    )
    .unwrap();
    let l_usd_30d = compile_algebraic_model(
        "metered-contract",
        "1.0.0",
        &[base_bp("USD", 2_592_000)],
        &pl,
    )
    .unwrap();
    let l_eur_60d = compile_algebraic_model(
        "metered-contract",
        "1.0.0",
        &[base_bp("EUR", 5_184_000)],
        &pl,
    )
    .unwrap();
    assert_ne!(
        l_eur_30d.digest, l_usd_30d.digest,
        "currency unit must alter digest"
    );
    assert_ne!(
        l_eur_30d.digest, l_eur_60d.digest,
        "duration parameter must alter digest"
    );

    // Wrong unit fails compile time
    let mut wrong_unit = base_bp("EUR", 2_592_000);
    wrong_unit.values.insert(
        "tariff".into(),
        serde_json::json!({"amountMinor": 1500, "unit": "duration"}),
    );
    assert!(compile_algebraic_model("metered-contract", "1.0.0", &[wrong_unit], &pl).is_err());

    // Unbound export fails compile time
    let mut bad_export = base_bp("EUR", 2_592_000);
    bad_export.exports.push("nonexistent_export".into());
    assert!(compile_algebraic_model("metered-contract", "1.0.0", &[bad_export], &pl).is_err());

    // Publishing identical digest twice is idempotent; mutated digest at same id+version is rejected
    store.publish_model_lock(&tenant, &l_eur_30d).await.unwrap();
    store.publish_model_lock(&tenant, &l_eur_30d).await.unwrap();
    let mut mutated_same_ver = l_eur_60d.clone();
    mutated_same_ver.id = l_eur_30d.id.clone();
    let err = store
        .publish_model_lock(&tenant, &mutated_same_ver)
        .await
        .unwrap_err();
    assert_eq!(err.code, "conflict");

    // The same id under another version is a conflict as well, never a missing row
    let mut reused_id = l_eur_30d.clone();
    reused_id.version = "1.1.0".into();
    let err = store
        .publish_model_lock(&tenant, &reused_id)
        .await
        .unwrap_err();
    assert_eq!(err.code, "conflict");

    // Two buyers open the first agreement of a model at the same moment: both find it published once
    let mut blueprint = base_bp("EUR", 2_592_000);
    blueprint.model_id = "first-purchase".into();
    let first = compile_algebraic_model("first-purchase", "1.0.0", &[blueprint], &pl).unwrap();
    let mut open = store.pool().begin().await.unwrap();
    sqlx::query("SELECT set_config('rac.tenant', $1, true)")
        .bind(&tenant)
        .execute(&mut *open)
        .await
        .unwrap();
    PgKernelStore::publish_model_lock_in_conn(&mut open, &tenant, &first)
        .await
        .unwrap();
    let second = tokio::spawn({
        let (store, tenant, first) = (store.clone(), tenant.clone(), first.clone());
        async move { store.publish_model_lock(&tenant, &first).await }
    });
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert!(
        !second.is_finished(),
        "the second publication waits for the first"
    );
    open.commit().await.unwrap();
    second.await.unwrap().unwrap();
}

fn dual_device_blueprints(
    wasm_port_id: VersionedPortId,
) -> (AlgebraicBlueprint, AlgebraicBlueprint) {
    let device_sub = AlgebraicBlueprint {
        model_id: "device-class".into(),
        version: "1.0.0".into(),
        required_capabilities: vec!["cap.device".into()],
        pinned_ports: BTreeMap::from([("val".into(), wasm_port_id)]),
        parameters: BTreeMap::from([
            (
                "deposit".into(),
                AlgebraicParameterSpec {
                    unit: UnitKind::Money,
                    required: true,
                    min: Some(0),
                    max: None,
                    currency: Some("EUR".into()),
                    default: None,
                },
            ),
            (
                "termSeconds".into(),
                AlgebraicParameterSpec {
                    unit: UnitKind::Duration,
                    required: true,
                    min: Some(1),
                    max: None,
                    currency: None,
                    default: None,
                },
            ),
        ]),
        values: BTreeMap::new(),
        obligations: vec![
            node("hold_deposit", "lessee", "escrow", "veyndo:ledger:deposit"),
            node("handover", "lessor", "lessee", "veyndo:attest:handover"),
        ],
        edges: vec![ObligationEdge {
            from_node: "hold_deposit".into(),
            to_node: "handover".into(),
            edge_kind: "precondition".into(),
        }],
        submodels: Vec::new(),
        cross_edges: Vec::new(),
        exports: vec!["handover".into()],
    };
    let root = AlgebraicBlueprint {
        model_id: "dual-device-bundle".into(),
        version: "1.0.0".into(),
        required_capabilities: vec!["cap.device".into(), "cap.settlement".into()],
        pinned_ports: BTreeMap::new(),
        parameters: BTreeMap::new(),
        values: BTreeMap::new(),
        obligations: vec![node(
            "bundle_close",
            "lessee",
            "lessor",
            "veyndo:ledger:close",
        )],
        edges: Vec::new(),
        submodels: vec![
            SubmodelMount {
                instance_id: "heavy_crane".into(),
                model_id: "device-class".into(),
                version: "1.0.0".into(),
                bindings: BTreeMap::from([
                    (
                        "deposit".into(),
                        serde_json::json!({"amountMinor": 50_000, "currency": "EUR"}),
                    ),
                    ("termSeconds".into(), serde_json::json!(86_400)),
                ]),
                expected_units: BTreeMap::from([("deposit".into(), UnitKind::Money)]),
                shared_nodes: BTreeMap::new(),
            },
            SubmodelMount {
                instance_id: "sensor_kit".into(),
                model_id: "device-class".into(),
                version: "1.0.0".into(),
                bindings: BTreeMap::from([
                    (
                        "deposit".into(),
                        serde_json::json!({"amountMinor": 5_000, "currency": "EUR"}),
                    ),
                    ("termSeconds".into(), serde_json::json!(604_800)),
                ]),
                expected_units: BTreeMap::from([("deposit".into(), UnitKind::Money)]),
                shared_nodes: BTreeMap::new(),
            },
        ],
        cross_edges: vec![
            ObligationEdge {
                from_node: "heavy_crane::handover".into(),
                to_node: "bundle_close".into(),
                edge_kind: "precondition".into(),
            },
            ObligationEdge {
                from_node: "sensor_kit::handover".into(),
                to_node: "bundle_close".into(),
                edge_kind: "precondition".into(),
            },
        ],
        exports: vec!["bundle_close".into()],
    };
    (device_sub, root)
}

#[tokio::test]
async fn double_submodel_and_unknown_wasm_plugin() {
    let store = connect_store().await;
    let run_id = uuid::Uuid::new_v4().to_string();
    let tenant = format!("t-a1-{run_id}");
    let wasm_port = Arc::new(
        WasmValuationPort::from_wat(
            "ext.surcharge.wasm",
            "1.0.0",
            FOREIGN_SURCHARGE_WAT,
            WasmResourceBudget::default(),
        )
        .expect("compile unknown Wasm port"),
    );
    let mut reg = KernelRegistry::new();
    // Code from outside the host is never offered to every shop.
    assert!(reg.register_valuation(wasm_port.clone()).is_err());
    reg.register_shop_valuation(&tenant, wasm_port.clone())
        .unwrap();
    assert!(reg.valuation(&tenant, wasm_port.port_id()).is_some());
    assert!(reg.valuation("another-shop", wasm_port.port_id()).is_none());
    store
        .register_evaluator(
            &tenant,
            wasm_port.port_id(),
            serde_json::json!({"unit": "EUR"}),
        )
        .await
        .unwrap();

    let (device_sub, root) = dual_device_blueprints(wasm_port.port_id().clone());
    let pl = project_lock_for(&["cap.device", "cap.settlement"]);
    let lock =
        compile_algebraic_model("dual-device-bundle", "1.0.0", &[device_sub, root], &pl).unwrap();
    let keys: BTreeSet<String> = lock
        .definition
        .obligations
        .iter()
        .map(|o| o.node_key.clone())
        .collect();
    assert!(keys.contains("heavy_crane::hold_deposit"));
    assert!(keys.contains("heavy_crane::handover"));
    assert!(keys.contains("sensor_kit::hold_deposit"));
    assert!(keys.contains("sensor_kit::handover"));
    assert!(keys.contains("bundle_close"));
    assert_eq!(
        lock.definition
            .parameters
            .get("heavy_crane::deposit")
            .and_then(|v| v.get("amountMinor"))
            .and_then(|v| v.as_i64()),
        Some(50_000)
    );
    assert_eq!(
        lock.definition
            .parameters
            .get("sensor_kit::deposit")
            .and_then(|v| v.get("amountMinor"))
            .and_then(|v| v.as_i64()),
        Some(5_000)
    );

    seed_party(&store, &tenant, "buyer-a1", "ext:buyer:a1").await;
    store.publish_model_lock(&tenant, &lock).await.unwrap();
    let offer = OfferVersion {
        tenant: tenant.clone(),
        id: "offer-a1".into(),
        model_lock_id: lock.id.clone(),
        offer_version: 1,
        digest: canonical_sha256(&lock.digest).unwrap(),
        parameters: BTreeMap::new(),
        active: true,
    };
    store.publish_offer(&offer).await.unwrap();

    let quote = store
        .create_quote(
            &tenant,
            &format!("q-a1-{run_id}"),
            &offer.id,
            1,
            "buyer-a1",
            wasm_port.as_ref(),
            ValuationInput {
                selection_key: "dual-bundle".into(),
                unit_minor: 1_000,
                quantity: 2,
                usage_units: 0,
                tax_bps: 1900,
                currency: "EUR".into(),
                time_epoch_secs: 0,
                context: BTreeMap::new(),
            },
            300,
        )
        .await
        .unwrap();
    assert_eq!(quote.total_minor, 2_975);
    let agr = store
        .commit_agreement(
            &tenant,
            &quote.id,
            &[],
            vec!["buyer-a1".into(), "lessor".into()],
            BTreeMap::from([(
                wasm_port.port_id().port_id.clone(),
                wasm_port.port_id().digest.clone(),
            )]),
            None,
            Vec::new(),
            &format!("idem-a1-{run_id}"),
        )
        .await
        .unwrap();
    assert_eq!(
        store
            .list_obligations(&tenant, &agr.id)
            .await
            .unwrap()
            .len(),
        5
    );
}

fn compile_upgrade_model_lock(
    port_id: &VersionedPortId,
    pl: &ProjectLock,
    ver: &str,
    unit_rate: i64,
) -> ModelLock {
    let bp = AlgebraicBlueprint {
        model_id: "upgrade-safe-model".into(),
        version: ver.into(),
        required_capabilities: vec!["cap.billing".into()],
        pinned_ports: BTreeMap::from([("eval".into(), port_id.clone())]),
        parameters: BTreeMap::from([(
            "baseFee".into(),
            AlgebraicParameterSpec {
                unit: UnitKind::Money,
                required: true,
                min: Some(0),
                max: None,
                currency: Some("EUR".into()),
                default: None,
            },
        )]),
        values: BTreeMap::from([(
            "baseFee".into(),
            serde_json::json!({"amountMinor": unit_rate, "currency": "EUR"}),
        )]),
        obligations: vec![metered(
            node(
                "deliver_service",
                "seller",
                "buyer",
                "veyndo:attest:service",
            ),
            "calls",
            unit_rate / 4,
        )],
        edges: Vec::new(),
        submodels: Vec::new(),
        cross_edges: Vec::new(),
        exports: vec!["deliver_service".into()],
    };
    compile_algebraic_model("upgrade-safe-model", ver, &[bp], pl).unwrap()
}

async fn verify_post_restart_amendment_and_close(
    tenant: &str,
    run_id: &str,
    agr_v1: &Agreement,
    v1_lock_digest: &str,
    refund_amend: &Amendment,
    rule: Arc<dyn ValuationPort>,
) {
    let restarted = connect_store().await;
    let reloaded = restarted.get_agreement(tenant, &agr_v1.id).await.unwrap();
    assert_eq!(reloaded.model_lock_digest, v1_lock_digest);
    assert_eq!(reloaded.agreement_digest, agr_v1.agreement_digest);
    let updated_agr = restarted
        .accept_amendment(
            tenant,
            &agr_v1.id,
            &refund_amend.id,
            Acceptance {
                principal_id: "buyer-a2",
                party: "buyer-a2",
                proposal_digest: &refund_amend.digest,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        updated_agr.model_lock_digest, v1_lock_digest,
        "amendment never mutates pinned model"
    );
    let accounts = ("acct:buyer:a2", "acct:seller:a2");
    let (closed, posted) = close_period(
        &restarted,
        tenant,
        &agr_v1.id,
        "2026-12",
        Arc::clone(&rule),
        accounts,
        &format!("idem-close-{run_id}"),
    )
    .await
    .unwrap();
    assert_eq!(closed.units, 4);
    assert_eq!(
        posted.unwrap().entries[0].amount_minor,
        1_000,
        "four calls at the price of version 1, not of the version published since"
    );
    let dup_close = close_period(
        &restarted,
        tenant,
        &agr_v1.id,
        "2026-12",
        rule,
        accounts,
        &format!("idem-close2-{run_id}"),
    )
    .await
    .unwrap_err();
    assert_eq!(dup_close.code, "conflict");
}

async fn seed_v1_agreement_for_upgrade(
    store: &PgKernelStore,
    tenant: &str,
    run_id: &str,
    off_v1_id: &str,
    eval_v1: &ReferenceLinearValuation,
) -> Agreement {
    ensure_acct(
        store,
        tenant,
        "acct:buyer:a2",
        "buyer-a2",
        "receivable",
        "EUR",
    )
    .await;
    ensure_acct(
        store,
        tenant,
        "acct:seller:a2",
        "seller-a2",
        "revenue",
        "EUR",
    )
    .await;
    ensure_acct(store, tenant, "acct:escrow:a2", "escrow", "escrow", "EUR").await;
    let q1 = store
        .create_quote(
            tenant,
            &format!("q-a2-v1-{run_id}"),
            off_v1_id,
            1,
            "buyer-a2",
            eval_v1,
            ValuationInput {
                selection_key: "sub-v1".into(),
                unit_minor: 1_000,
                quantity: 2,
                usage_units: 0,
                tax_bps: 0,
                currency: "EUR".into(),
                time_epoch_secs: 0,
                context: BTreeMap::new(),
            },
            300,
        )
        .await
        .unwrap();
    store
        .commit_agreement(
            tenant,
            &q1.id,
            &[],
            vec!["buyer-a2".into(), "seller-a2".into()],
            BTreeMap::from([(
                eval_v1.port_id().port_id.clone(),
                eval_v1.port_id().digest.clone(),
            )]),
            Some(LedgerTransaction {
                tenant: tenant.to_string(),
                id: format!("ltx-init-{run_id}"),
                agreement_id: None,
                idempotency_key: format!("idem-ltx-init-{run_id}"),
                description: "Initial v1 collection".into(),
                reversals_tx_id: None,
                entries: vec![
                    LedgerEntry::debit("acct:escrow:a2", "EUR", 2_000),
                    LedgerEntry::credit("acct:seller:a2", "EUR", 2_000),
                ],
            }),
            Vec::new(),
            &format!("idem-agr-v1-{run_id}"),
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn upgrade_and_restart_preserves_running_agreements() {
    let store = connect_store().await;
    let run_id = uuid::Uuid::new_v4().to_string();
    let tenant = format!("t-a2-{run_id}");
    seed_party(&store, &tenant, "buyer-a2", "ext:buyer:a2").await;
    seed_party(&store, &tenant, "ops-a2", "ext:ops:a2").await;
    let eval_v1 = ReferenceLinearValuation::new("eval.contract", "1.0.0");
    store
        .register_evaluator(
            &tenant,
            eval_v1.port_id(),
            serde_json::json!({"unit": "EUR"}),
        )
        .await
        .unwrap();
    let pl = project_lock_for(&["cap.billing"]);
    let v1_lock = compile_upgrade_model_lock(eval_v1.port_id(), &pl, "1.0.0", 1_000);
    store.publish_model_lock(&tenant, &v1_lock).await.unwrap();
    let off_v1 = OfferVersion {
        tenant: tenant.clone(),
        id: "off-up".into(),
        model_lock_id: v1_lock.id.clone(),
        offer_version: 1,
        digest: canonical_sha256(&v1_lock.digest).unwrap(),
        parameters: BTreeMap::new(),
        active: true,
    };
    store.publish_offer(&off_v1).await.unwrap();
    let agr_v1 =
        seed_v1_agreement_for_upgrade(&store, &tenant, &run_id, &off_v1.id, &eval_v1).await;
    let refund_amend = Amendment {
        tenant: tenant.clone(),
        id: format!("amd-refund-{run_id}"),
        agreement_id: agr_v1.id.clone(),
        amendment_seq: 1,
        delta_dag: serde_json::json!({
            "reason": "partial_refund",
            "addNodes": [node("refund_credit", "seller", "buyer", "veyndo:ledger:refund")],
        }),
        delta_ledger: serde_json::to_value(LedgerTransaction {
            tenant: tenant.clone(),
            id: format!("ltx-ref-{run_id}"),
            agreement_id: Some(agr_v1.id.clone()),
            idempotency_key: format!("idem-ltx-ref-{run_id}"),
            description: "Partial refund reversal".into(),
            reversals_tx_id: Some(format!("ltx-init-{run_id}")),
            entries: vec![
                LedgerEntry::debit("acct:seller:a2", "EUR", 500),
                LedgerEntry::credit("acct:escrow:a2", "EUR", 500),
            ],
        })
        .unwrap(),
        state: "proposed".into(),
        proposer_principal_id: "ops-a2".into(),
        proposer_party: Some(SELLER_PARTY.into()),
        approved_by_principal_id: None,
        digest: String::new(),
        idempotency_key: format!("idem-amd-{run_id}"),
    };
    let refund_amend = store.propose_amendment(&refund_amend).await.unwrap();
    store
        .record_meter_reading(&MeterReading {
            tenant: tenant.clone(),
            id: format!("mr-a2-{run_id}"),
            agreement_id: agr_v1.id.clone(),
            period_key: "2026-12".into(),
            meter_key: "api_calls".into(),
            quantity: 4,
            unit: "calls".into(),
            idempotency_key: format!("idem-mr-{run_id}"),
            period_closed: false,
        })
        .await
        .unwrap();
    let v2_lock = compile_upgrade_model_lock(eval_v1.port_id(), &pl, "2.0.0", 9_999);
    store.publish_model_lock(&tenant, &v2_lock).await.unwrap();
    store
        .retire_evaluator(
            &tenant,
            &eval_v1.port_id().port_id,
            &eval_v1.port_id().version,
        )
        .await
        .unwrap();
    let blocked_q = store
        .create_quote(
            &tenant,
            &format!("q-blocked-{run_id}"),
            &off_v1.id,
            1,
            "buyer-a2",
            &eval_v1,
            ValuationInput {
                selection_key: "new-blocked".into(),
                unit_minor: 1_000,
                quantity: 1,
                usage_units: 0,
                tax_bps: 0,
                currency: "EUR".into(),
                time_epoch_secs: 0,
                context: BTreeMap::new(),
            },
            300,
        )
        .await
        .unwrap_err();
    assert_eq!(blocked_q.code, "conflict");
    verify_post_restart_amendment_and_close(
        &tenant,
        &run_id,
        &agr_v1,
        &v1_lock.digest,
        &refund_amend,
        Arc::new(eval_v1),
    )
    .await;
}

async fn run_dtc_attestations_and_return(
    store: &PgKernelStore,
    tenant: &str,
    agr_id: &str,
    run_id: &str,
) {
    let mut att_seq = 0;
    for key in [
        "allocate_stock",
        "book_receivable",
        "capture_payment",
        "ship_parcel",
    ] {
        let obs = store.list_obligations(tenant, agr_id).await.unwrap();
        let (ob_id, node_info) = obs.iter().find(|(_, o)| o.node_key == key).unwrap();
        assert_eq!(
            node_info.state,
            ObligationState::Ready,
            "expected {key} unlocked"
        );
        att_seq += 1;
        store
            .submit_attestation(&Attestation {
                tenant: tenant.to_string(),
                id: format!("att-dtc-{att_seq}-{run_id}"),
                agreement_id: agr_id.to_string(),
                obligation_id: ob_id.clone(),
                attester_principal_id: "merchant-dtc".into(),
                attestation_type: format!("settled:{key}"),
                proof_digest: canonical_sha256(&(key, att_seq)).unwrap(),
                evidence: serde_json::json!({"partialQty": 1}),
                idempotency_key: format!("idem-att-{att_seq}-{run_id}"),
            })
            .await
            .unwrap();
    }
    let ret = Amendment {
        tenant: tenant.to_string(),
        id: format!("amd-ret-{run_id}"),
        agreement_id: agr_id.to_string(),
        amendment_seq: 1,
        delta_dag: serde_json::json!({
            "reason": "return of one unit",
            "addNodes": [node("return_refund", "merchant", "buyer", "veyndo:ledger:refund")],
        }),
        delta_ledger: serde_json::to_value(LedgerTransaction {
            tenant: tenant.to_string(),
            id: format!("ltx-ret-{run_id}"),
            agreement_id: Some(agr_id.to_string()),
            idempotency_key: format!("idem-ltx-ret-{run_id}"),
            description: "Partial 1-unit DTC return reversal".into(),
            reversals_tx_id: Some(format!("ltx-dtc-{run_id}")),
            entries: vec![
                LedgerEntry::debit("acct:dtc:rev", "EUR", 5_950),
                LedgerEntry::credit("acct:dtc:recv", "EUR", 5_950),
            ],
        })
        .unwrap(),
        state: "proposed".into(),
        proposer_principal_id: "buyer-dtc".into(),
        proposer_party: Some("buyer-dtc".into()),
        approved_by_principal_id: None,
        digest: String::new(),
        idempotency_key: format!("idem-ret-{run_id}"),
    };
    let ret = store.propose_amendment(&ret).await.unwrap();
    store
        .accept_amendment(
            tenant,
            agr_id,
            &ret.id,
            Acceptance {
                principal_id: "merchant-dtc",
                party: SELLER_PARTY,
                proposal_digest: &ret.digest,
            },
        )
        .await
        .unwrap();
    let accts = store.read_ledger_accounts(tenant, None).await.unwrap();
    assert_eq!(
        accts
            .iter()
            .find(|a| a.id == "acct:dtc:rev")
            .unwrap()
            .balance_minor,
        -5_950
    );
    assert_eq!(
        accts
            .iter()
            .find(|a| a.id == "acct:dtc:recv")
            .unwrap()
            .balance_minor,
        5_950
    );
}

#[tokio::test]
async fn dtc_retail_blueprint_e2e_partial_and_return() {
    let store = connect_store().await;
    let run_id = uuid::Uuid::new_v4().to_string();
    let tenant = format!("t-dtc-{run_id}");
    seed_party(&store, &tenant, "buyer-dtc", "cust:dtc").await;
    seed_party(&store, &tenant, "carrier-dtc", "carrier:dhl").await;
    seed_party(&store, &tenant, "merchant-dtc", "merchant:store").await;
    let bp: AlgebraicBlueprint =
        serde_json::from_str(include_str!("../../../profiles/dtc-retail/blueprint.json")).unwrap();
    let pl = project_lock_for(
        &bp.required_capabilities
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    );
    let lock =
        compile_algebraic_model(&bp.model_id, &bp.version, std::slice::from_ref(&bp), &pl).unwrap();
    println!("PROJECT_LOCK_DIGEST dtc_retail={}", pl.lock_digest);
    println!("MODEL_LOCK_DIGEST dtc_retail={}", lock.digest);
    store.publish_model_lock(&tenant, &lock).await.unwrap();
    store
        .upsert_resource_pool(&ResourcePool {
            tenant: tenant.clone(),
            id: "sku-blazer-s".into(),
            resource: ResourceRef {
                owner: "merchant-dtc".into(),
                kind: "sku".into(),
                id: "blazer-s".into(),
                rev: 1,
            },
            capacity: 5,
            unit: "units".into(),
        })
        .await
        .unwrap();
    let hold = store
        .reserve_allocation(
            &tenant,
            "sku-blazer-s",
            "buyer-dtc",
            2,
            300,
            None,
            &format!("hold-dtc-{run_id}"),
        )
        .await
        .unwrap();
    let eval = ReferenceLinearValuation::new("veyndo.linear.valuation", "1.0.0");
    let offer = OfferVersion {
        tenant: tenant.clone(),
        id: "offer-dtc-retail".into(),
        model_lock_id: lock.id.clone(),
        offer_version: 1,
        digest: canonical_sha256(&lock.digest).unwrap(),
        parameters: BTreeMap::new(),
        active: true,
    };
    store.publish_offer(&offer).await.unwrap();
    let quote = store
        .create_quote(
            &tenant,
            &format!("q-dtc-{run_id}"),
            &offer.id,
            1,
            "buyer-dtc",
            &eval,
            ValuationInput {
                selection_key: "blazer-s".into(),
                unit_minor: 5_000,
                quantity: 2,
                usage_units: 0,
                tax_bps: 1900,
                currency: "EUR".into(),
                time_epoch_secs: 0,
                context: BTreeMap::new(),
            },
            300,
        )
        .await
        .unwrap();
    assert_eq!(quote.total_minor, 11_900);
    ensure_acct(
        &store,
        &tenant,
        "acct:dtc:recv",
        "buyer-dtc",
        "receivable",
        "EUR",
    )
    .await;
    ensure_acct(
        &store,
        &tenant,
        "acct:dtc:rev",
        "merchant-dtc",
        "revenue",
        "EUR",
    )
    .await;
    let agr = store
        .commit_agreement(
            &tenant,
            &quote.id,
            &[hold.id],
            vec!["buyer-dtc".into(), "merchant-dtc".into()],
            BTreeMap::from([(
                eval.port_id().port_id.clone(),
                eval.port_id().digest.clone(),
            )]),
            Some(LedgerTransaction {
                tenant: tenant.clone(),
                id: format!("ltx-dtc-{run_id}"),
                agreement_id: None,
                idempotency_key: format!("idem-ltx-dtc-{run_id}"),
                description: "DTC retail sale".into(),
                reversals_tx_id: None,
                entries: vec![
                    LedgerEntry::debit("acct:dtc:recv", "EUR", 11_900),
                    LedgerEntry::credit("acct:dtc:rev", "EUR", 11_900),
                ],
            }),
            Vec::new(),
            &format!("idem-dtc-{run_id}"),
        )
        .await
        .unwrap();
    run_dtc_attestations_and_return(&store, &tenant, &agr.id, &run_id).await;
}

async fn settle_fleet_lease_lifecycle(
    store: &PgKernelStore,
    tenant: &str,
    agr_id: &str,
    meter_wasm: Arc<dyn ValuationPort>,
    run_id: &str,
) {
    let obs = store.list_obligations(tenant, agr_id).await.unwrap();
    let handover_id = obs
        .iter()
        .find(|(_, o)| o.node_key == "handover_device")
        .unwrap()
        .0
        .clone();
    let return_id = obs
        .iter()
        .find(|(_, o)| o.node_key == "return_device")
        .unwrap()
        .0
        .clone();
    store
        .submit_attestation(&Attestation {
            tenant: tenant.to_string(),
            id: format!("att-hand-{run_id}"),
            agreement_id: agr_id.to_string(),
            obligation_id: handover_id,
            attester_principal_id: "partner-1".into(),
            attestation_type: "handover".into(),
            proof_digest: canonical_sha256(&"handover").unwrap(),
            evidence: serde_json::json!({"hoursStart": 100}),
            idempotency_key: format!("idem-hand-{run_id}"),
        })
        .await
        .unwrap();
    store
        .record_meter_reading(&MeterReading {
            tenant: tenant.to_string(),
            id: format!("mr-fl-{run_id}"),
            agreement_id: agr_id.to_string(),
            period_key: "2026-12".into(),
            meter_key: "engine_hours".into(),
            quantity: 5,
            unit: "hours".into(),
            idempotency_key: format!("idem-mrfl-{run_id}"),
            period_closed: false,
        })
        .await
        .unwrap();
    let (closed, posted) = close_period(
        store,
        tenant,
        agr_id,
        "2026-12",
        meter_wasm,
        ("acct:fl:lessee", "acct:fl:partner"),
        &format!("idem-fl-close-{run_id}"),
    )
    .await
    .unwrap();
    assert_eq!(closed.units, 5);
    assert_eq!(posted.unwrap().entries[0].amount_minor, 2_000);
    store
        .submit_attestation(&Attestation {
            tenant: tenant.to_string(),
            id: format!("att-ret-{run_id}"),
            agreement_id: agr_id.to_string(),
            obligation_id: return_id,
            attester_principal_id: "partner-1".into(),
            attestation_type: "return".into(),
            proof_digest: canonical_sha256(&"return").unwrap(),
            evidence: serde_json::json!({"condition": "clean"}),
            idempotency_key: format!("idem-retfl-{run_id}"),
        })
        .await
        .unwrap();
    store
        .post_ledger_transaction(&LedgerTransaction {
            tenant: tenant.to_string(),
            id: format!("ltx-rel-dep-{run_id}"),
            agreement_id: Some(agr_id.to_string()),
            idempotency_key: format!("idem-rel-dep-{run_id}"),
            description: "Release escrow deposit on clean equipment return".into(),
            reversals_tx_id: None,
            entries: vec![
                LedgerEntry::debit("acct:fl:escrow", "EUR", 25_000),
                LedgerEntry::credit("acct:fl:lessee", "EUR", 25_000),
            ],
        })
        .await
        .unwrap();
    let accts = store.read_ledger_accounts(tenant, None).await.unwrap();
    assert_eq!(
        accts.iter().map(|a| a.balance_minor).sum::<i64>(),
        0,
        "global conservation must equal 0"
    );
    assert_eq!(
        accts
            .iter()
            .find(|a| a.id == "acct:fl:escrow")
            .unwrap()
            .balance_minor,
        0
    );
    // The monthly fee went to the partner's own account, metered usage to the one of this agreement.
    assert_eq!(
        accts
            .iter()
            .filter(|a| a.id.starts_with("acct:fl:partner"))
            .map(|a| a.balance_minor)
            .collect::<Vec<_>>(),
        [-8_000, -2_000]
    );
    assert_eq!(
        accts
            .iter()
            .find(|a| a.id == "acct:fl:platform")
            .unwrap()
            .balance_minor,
        -2_000
    );
}

fn fleet_lease_model_lock(port_id: &VersionedPortId) -> ModelLock {
    let bp = AlgebraicBlueprint {
        model_id: "external-fleet-lease".into(),
        version: "1.0.0".into(),
        required_capabilities: vec![
            "cap.time_window".into(),
            "cap.escrow".into(),
            "cap.metering".into(),
        ],
        pinned_ports: BTreeMap::from([("meter".into(), port_id.clone())]),
        parameters: BTreeMap::from([(
            "deposit".into(),
            AlgebraicParameterSpec {
                unit: UnitKind::Money,
                required: true,
                min: Some(1_000),
                max: None,
                currency: Some("EUR".into()),
                default: Some(serde_json::json!({"amountMinor": 25_000, "currency": "EUR"})),
            },
        )]),
        values: BTreeMap::new(),
        obligations: vec![
            node(
                "handover_device",
                "partner-1",
                "lessee-1",
                "veyndo:attest:handover",
            ),
            metered(
                node(
                    "return_device",
                    "lessee-1",
                    "partner-1",
                    "veyndo:attest:return",
                ),
                "hours",
                400,
            ),
        ],
        edges: vec![ObligationEdge {
            from_node: "handover_device".into(),
            to_node: "return_device".into(),
            edge_kind: "precondition".into(),
        }],
        submodels: Vec::new(),
        cross_edges: Vec::new(),
        exports: vec!["return_device".into()],
    };
    let pl = project_lock_for(&["cap.time_window", "cap.escrow", "cap.metering"]);
    compile_algebraic_model("external-fleet-lease", "1.0.0", &[bp], &pl).unwrap()
}

async fn commit_fleet_escrow_agreement(
    store: &PgKernelStore,
    tenant: &str,
    quote_id: &str,
    alloc_id: &str,
    port_id: &VersionedPortId,
    run_id: &str,
) -> Agreement {
    ensure_acct(store, tenant, "acct:fl:lessee", "lessee-1", "wallet", "EUR").await;
    ensure_acct(
        store,
        tenant,
        "acct:fl:escrow",
        "platform-1",
        "deposit_escrow",
        "EUR",
    )
    .await;
    ensure_acct(
        store,
        tenant,
        "acct:fl:partner",
        "partner-1",
        "partner_payable",
        "EUR",
    )
    .await;
    ensure_acct(
        store,
        tenant,
        "acct:fl:platform",
        "platform-1",
        "commission_revenue",
        "EUR",
    )
    .await;
    store
        .commit_agreement(
            tenant,
            quote_id,
            &[alloc_id.to_string()],
            vec!["lessee-1".into(), "partner-1".into(), "platform-1".into()],
            BTreeMap::from([(port_id.port_id.clone(), port_id.digest.clone())]),
            Some(LedgerTransaction {
                tenant: tenant.to_string(),
                id: format!("ltx-dep-{run_id}"),
                agreement_id: None,
                idempotency_key: format!("idem-dep-{run_id}"),
                description: "Hold fleet deposit + monthly fee".into(),
                reversals_tx_id: None,
                entries: vec![
                    LedgerEntry::debit("acct:fl:lessee", "EUR", 35_000),
                    LedgerEntry::credit("acct:fl:escrow", "EUR", 25_000),
                    LedgerEntry::credit("acct:fl:partner", "EUR", 8_000),
                    LedgerEntry::credit("acct:fl:platform", "EUR", 2_000),
                ],
            }),
            Vec::new(),
            &format!("idem-fl-{run_id}"),
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn external_equipment_fleet_e2e_zero_shop() {
    let store = connect_store().await;
    let run_id = uuid::Uuid::new_v4().to_string();
    let tenant = format!("t-fleet-{run_id}");
    seed_party(&store, &tenant, "lessee-1", "ext:org:lessee").await;
    seed_party(&store, &tenant, "partner-1", "ext:partner:owner").await;
    seed_party(&store, &tenant, "platform-1", "ext:platform:ops").await;
    let meter_wasm = Arc::new(
        WasmValuationPort::from_wat(
            "fleet.meter.wasm",
            "1.0.0",
            LINEAR_EVALUATOR_WAT,
            WasmResourceBudget::default(),
        )
        .unwrap(),
    );
    let lock = fleet_lease_model_lock(meter_wasm.port_id());
    println!("MODEL_LOCK_DIGEST equipment_fleet={}", lock.digest);
    store.publish_model_lock(&tenant, &lock).await.unwrap();
    store
        .upsert_resource_pool(&ResourcePool {
            tenant: tenant.clone(),
            id: "forklift-e9".into(),
            resource: ResourceRef {
                owner: "partner-1".into(),
                kind: "heavy_equipment".into(),
                id: "forklift-e9".into(),
                rev: 1,
            },
            capacity: 1,
            unit: "slots".into(),
        })
        .await
        .unwrap();
    let window = TimeWindow::new(1_700_000_000, 1_702_592_000).unwrap();
    let alloc = store
        .reserve_allocation(
            &tenant,
            "forklift-e9",
            "lessee-1",
            1,
            600,
            Some(window),
            &format!("alloc-fl-{run_id}"),
        )
        .await
        .unwrap();
    let overlap_err = store
        .reserve_allocation(
            &tenant,
            "forklift-e9",
            "platform-1",
            1,
            600,
            Some(window),
            &format!("alloc-fl2-{run_id}"),
        )
        .await
        .unwrap_err();
    assert_eq!(overlap_err.code, "conflict");
    let offer = OfferVersion {
        tenant: tenant.clone(),
        id: "offer-fleet".into(),
        model_lock_id: lock.id.clone(),
        offer_version: 1,
        digest: canonical_sha256(&lock.digest).unwrap(),
        parameters: BTreeMap::new(),
        active: true,
    };
    store.publish_offer(&offer).await.unwrap();
    let quote = store
        .create_quote(
            &tenant,
            &format!("q-fl-{run_id}"),
            &offer.id,
            1,
            "lessee-1",
            meter_wasm.as_ref(),
            ValuationInput {
                selection_key: "monthly-fee".into(),
                unit_minor: 10_000,
                quantity: 1,
                usage_units: 0,
                tax_bps: 0,
                currency: "EUR".into(),
                time_epoch_secs: 0,
                context: BTreeMap::new(),
            },
            300,
        )
        .await
        .unwrap();
    let agr = commit_fleet_escrow_agreement(
        &store,
        &tenant,
        &quote.id,
        &alloc.id,
        meter_wasm.port_id(),
        &run_id,
    )
    .await;
    settle_fleet_lease_lifecycle(&store, &tenant, &agr.id, meter_wasm, &run_id).await;
}

async fn close_and_adjust_rfq_period(
    store: &PgKernelStore,
    tenant: &str,
    agr_id: &str,
    eval: Arc<dyn ValuationPort>,
    run_id: &str,
) {
    store
        .record_meter_reading(&MeterReading {
            tenant: tenant.to_string(),
            id: format!("mr-rfq-{run_id}"),
            agreement_id: agr_id.to_string(),
            period_key: "2026-Q4".into(),
            meter_key: "delivered_batches".into(),
            quantity: 10,
            unit: "batches".into(),
            idempotency_key: format!("idem-mrrfq-{run_id}"),
            period_closed: false,
        })
        .await
        .unwrap();
    let accounts = ("acct:rfq:ar", "acct:rfq:rev");
    let (_, posted) = close_period(
        store,
        tenant,
        agr_id,
        "2026-Q4",
        Arc::clone(&eval),
        accounts,
        &format!("idem-close-rfq-{run_id}"),
    )
    .await
    .unwrap();
    assert_eq!(posted.unwrap().entries[0].amount_minor, 75_000);
    let again = close_period(
        store,
        tenant,
        agr_id,
        "2026-Q4",
        eval,
        accounts,
        &format!("idem-close-rfq2-{run_id}"),
    )
    .await;
    assert_eq!(again.unwrap_err().code, "conflict");
    let receivable = format!("acct:rfq:ar:{agr_id}:EUR");
    let revenue = format!("acct:rfq:rev:{agr_id}:EUR");
    store
        .post_ledger_transaction(&LedgerTransaction {
            tenant: tenant.to_string(),
            id: format!("ltx-adj-{run_id}"),
            agreement_id: Some(agr_id.to_string()),
            idempotency_key: format!("idem-adj-{run_id}"),
            description: "Volume rebate adjustment".into(),
            reversals_tx_id: None,
            entries: vec![
                LedgerEntry::debit(&revenue, "EUR", 500),
                LedgerEntry::credit(&receivable, "EUR", 500),
            ],
        })
        .await
        .unwrap();
    let accts = store.read_ledger_accounts(tenant, None).await.unwrap();
    assert_eq!(
        accts
            .iter()
            .find(|a| a.id == receivable)
            .unwrap()
            .balance_minor,
        74_500
    );
    assert_eq!(
        accts
            .iter()
            .find(|a| a.id == revenue)
            .unwrap()
            .balance_minor,
        -74_500
    );
}

async fn approve_rfq_mandate(store: &PgKernelStore, tenant: &str, run_id: &str) {
    let mandate_id = format!("mandate-rfq-{run_id}");
    let cfo_mandate = format!("mandate-rfq-cfo-{run_id}");
    let mandate = |id: &str, principal: &str, from: Option<&str>, threshold: Option<i64>| Mandate {
        tenant: tenant.to_string(),
        id: id.to_string(),
        principal_id: principal.into(),
        role: "procurement".into(),
        allowed_actions: BTreeSet::from(["*".into()]),
        delegated_from: from.map(Into::into),
        approval_threshold_minor: threshold,
        budget_ceiling_minor: Some(500_000),
        budget_unit: Some("EUR".into()),
        action_ceiling_minor: None,
        budget_period: None,
        spent_minor: 0,
        expires_at_epoch_secs: None,
        active: true,
        revision: 1,
    };
    for saved in [
        mandate(&cfo_mandate, "rfq-cfo", None, None),
        Mandate {
            allowed_actions: BTreeSet::from([
                "commit_agreement".into(),
                "close_billing_period".into(),
            ]),
            ..mandate(&mandate_id, "rfq-buyer", Some(&cfo_mandate), Some(20_000))
        },
    ] {
        store.upsert_mandate(&saved).await.unwrap();
    }
    let bind = |approval: Option<String>| async move {
        let action = store
            .begin_action(tenant, "rfq-buyer", "commit_agreement")
            .await?;
        action
            .reserve(Binding {
                subject: "quote:rfq",
                amount_minor: 75_000,
                unit: "EUR",
                reference: "rfq",
                approval_digest: approval.as_deref(),
            })
            .await?
            .commit()
            .await
    };
    let refused = bind(None).await.unwrap_err();
    assert_eq!(refused.code, "approval_required");
    let digest = refused.approval.unwrap().approval_digest;
    store
        .approve_mandate_action(tenant, "rfq-cfo", &mandate_id, &digest, 60, "approve-rfq")
        .await
        .unwrap();
    bind(Some(digest)).await.unwrap();
}

#[tokio::test]
async fn b2b_rfq_approval_close_once_e2e() {
    let store = connect_store().await;
    let run_id = uuid::Uuid::new_v4().to_string();
    let tenant = format!("t-rfq-{run_id}");
    seed_party(&store, &tenant, "rfq-buyer", "org:acme").await;
    seed_party(&store, &tenant, "rfq-cfo", "org:acme:cfo").await;
    approve_rfq_mandate(&store, &tenant, &run_id).await;

    let pl = project_lock_for(&["cap.rfq"]);
    let bp = AlgebraicBlueprint {
        model_id: "b2b-rfq-framework".into(),
        version: "1.0.0".into(),
        required_capabilities: vec!["cap.rfq".into()],
        pinned_ports: BTreeMap::new(),
        parameters: BTreeMap::new(),
        values: BTreeMap::new(),
        obligations: vec![node(
            "postpaid_settlement",
            "rfq-buyer",
            "vendor",
            "veyndo:ledger:invoice",
        )],
        edges: Vec::new(),
        submodels: Vec::new(),
        cross_edges: Vec::new(),
        exports: vec!["postpaid_settlement".into()],
    };
    let lock = compile_algebraic_model("b2b-rfq-framework", "1.0.0", &[bp], &pl).unwrap();
    println!("MODEL_LOCK_DIGEST b2b_rfq={}", lock.digest);
    store.publish_model_lock(&tenant, &lock).await.unwrap();
    let offer = OfferVersion {
        tenant: tenant.clone(),
        id: "offer-rfq-v1".into(),
        model_lock_id: lock.id.clone(),
        offer_version: 1,
        digest: canonical_sha256(&("rfq-offer", 75_000)).unwrap(),
        parameters: BTreeMap::from([("unitMinor".into(), serde_json::json!(7_500))]),
        active: true,
    };
    store.publish_offer(&offer).await.unwrap();
    store
        .upsert_resource_pool(&ResourcePool {
            tenant: tenant.clone(),
            id: "rfq-capacity".into(),
            resource: ResourceRef {
                owner: "vendor".into(),
                kind: "production_slot".into(),
                id: "q4-batch".into(),
                rev: 1,
            },
            capacity: 20,
            unit: "batches".into(),
        })
        .await
        .unwrap();
    let alloc = store
        .reserve_allocation(
            &tenant,
            "rfq-capacity",
            "rfq-buyer",
            10,
            300,
            None,
            &format!("alloc-rfq-{run_id}"),
        )
        .await
        .unwrap();
    let eval = ReferenceLinearValuation::new("rfq.linear", "1.0.0");
    let quote = store
        .create_quote(
            &tenant,
            &format!("q-rfq-{run_id}"),
            &offer.id,
            1,
            "rfq-buyer",
            &eval,
            ValuationInput {
                selection_key: "rfq-batch".into(),
                unit_minor: 7_500,
                quantity: 10,
                usage_units: 0,
                tax_bps: 0,
                currency: "EUR".into(),
                time_epoch_secs: 0,
                context: BTreeMap::new(),
            },
            300,
        )
        .await
        .unwrap();
    assert_eq!(quote.total_minor, 75_000);
    let agr = store
        .commit_agreement(
            &tenant,
            &quote.id,
            &[alloc.id],
            vec!["rfq-buyer".into(), "vendor".into()],
            BTreeMap::from([(
                eval.port_id().port_id.clone(),
                eval.port_id().digest.clone(),
            )]),
            None,
            Vec::new(),
            &format!("idem-agr-rfq-{run_id}"),
        )
        .await
        .unwrap();
    close_and_adjust_rfq_period(&store, &tenant, &agr.id, Arc::new(eval), &run_id).await;
}

async fn verify_holdout_milestone_attestation(
    store: &PgKernelStore,
    tenant: &str,
    agr_id: &str,
    run_id: &str,
) {
    let obs = store.list_obligations(tenant, agr_id).await.unwrap();
    let m1 = obs
        .iter()
        .find(|(_, o)| o.node_key == "m1_foundation")
        .unwrap();
    let m2 = obs
        .iter()
        .find(|(_, o)| o.node_key == "m2_release_payout")
        .unwrap();
    assert_eq!(m1.1.state, ObligationState::Ready);
    assert_eq!(m2.1.state, ObligationState::Pending);
    store
        .submit_attestation(&Attestation {
            tenant: tenant.to_string(),
            id: format!("att-m1-{run_id}"),
            agreement_id: agr_id.to_string(),
            obligation_id: m1.0.clone(),
            attester_principal_id: "inspector".into(),
            attestation_type: "inspection_passed".into(),
            proof_digest: canonical_sha256(&"m1-passed").unwrap(),
            evidence: serde_json::json!({"reportUrl": "https://example.invalid/r1"}),
            idempotency_key: format!("idem-m1-{run_id}"),
        })
        .await
        .unwrap();
    let obs_after = store.list_obligations(tenant, agr_id).await.unwrap();
    let m2_after = obs_after
        .iter()
        .find(|(_, o)| o.node_key == "m2_release_payout")
        .unwrap();
    assert_eq!(
        m2_after.1.state,
        ObligationState::Ready,
        "attester unlocked m2 cleanly"
    );
    let proj = store.agreement_projection(tenant, agr_id).await.unwrap();
    assert_eq!(proj.outbox_effects.len(), 1);
    assert_eq!(proj.obligations.len(), 2);
}

fn holdout_escrow_model_lock(port_id: &VersionedPortId) -> ModelLock {
    let pl = project_lock_for(&["cap.milestone", "cap.outbox"]);
    let bp = AlgebraicBlueprint {
        model_id: "holdout-escrow-milestones".into(),
        version: "1.0.0".into(),
        required_capabilities: vec!["cap.milestone".into(), "cap.outbox".into()],
        pinned_ports: BTreeMap::from([("surcharge".into(), port_id.clone())]),
        parameters: BTreeMap::from([(
            "milestoneTarget".into(),
            AlgebraicParameterSpec {
                unit: UnitKind::Money,
                required: true,
                min: Some(1_000),
                max: None,
                currency: Some("EUR".into()),
                default: Some(serde_json::json!({"amountMinor": 10_000, "currency": "EUR"})),
            },
        )]),
        values: BTreeMap::new(),
        obligations: vec![
            node(
                "m1_foundation",
                "inspector",
                "sponsor",
                "veyndo:attest:milestone1",
            ),
            node(
                "m2_release_payout",
                "sponsor",
                "inspector",
                "veyndo:effect:payout",
            ),
        ],
        edges: vec![ObligationEdge {
            from_node: "m1_foundation".into(),
            to_node: "m2_release_payout".into(),
            edge_kind: "precondition".into(),
        }],
        submodels: Vec::new(),
        cross_edges: Vec::new(),
        exports: vec!["m2_release_payout".into()],
    };
    compile_algebraic_model("holdout-escrow-milestones", "1.0.0", &[bp], &pl).unwrap()
}

#[tokio::test]
async fn holdout_model_and_foreign_wasm_zero_patch_e2e() {
    let store = connect_store().await;
    let run_id = uuid::Uuid::new_v4().to_string();
    let tenant = format!("t-holdout-{run_id}");
    seed_party(&store, &tenant, "sponsor", "ext:sponsor").await;
    seed_party(&store, &tenant, "inspector", "ext:inspector").await;
    let foreign_wasm = Arc::new(
        WasmValuationPort::from_wat(
            "thirdparty.holdout.milestone",
            "1.0.0",
            FOREIGN_SURCHARGE_WAT,
            WasmResourceBudget::default(),
        )
        .unwrap(),
    );
    store
        .register_evaluator(
            &tenant,
            foreign_wasm.port_id(),
            serde_json::json!({"unit": "EUR"}),
        )
        .await
        .unwrap();
    let lock = holdout_escrow_model_lock(foreign_wasm.port_id());
    println!("MODEL_LOCK_DIGEST holdout={}", lock.digest);
    store.publish_model_lock(&tenant, &lock).await.unwrap();
    let offer = OfferVersion {
        tenant: tenant.clone(),
        id: "offer-holdout".into(),
        model_lock_id: lock.id.clone(),
        offer_version: 1,
        digest: canonical_sha256(&lock.digest).unwrap(),
        parameters: BTreeMap::new(),
        active: true,
    };
    store.publish_offer(&offer).await.unwrap();
    let quote = store
        .create_quote(
            &tenant,
            &format!("q-hold-{run_id}"),
            &offer.id,
            1,
            "sponsor",
            foreign_wasm.as_ref(),
            ValuationInput {
                selection_key: "milestone-pack".into(),
                unit_minor: 10_000,
                quantity: 1,
                usage_units: 0,
                tax_bps: 0,
                currency: "EUR".into(),
                time_epoch_secs: 0,
                context: BTreeMap::new(),
            },
            300,
        )
        .await
        .unwrap();
    assert_eq!(quote.total_minor, 10_500);
    ensure_acct(
        &store,
        &tenant,
        "acct:hold:escrow",
        "sponsor",
        "escrow",
        "EUR",
    )
    .await;
    ensure_acct(
        &store,
        &tenant,
        "acct:hold:inspector",
        "inspector",
        "payable",
        "EUR",
    )
    .await;
    let eff_id = format!("eff-hold-{run_id}");
    let agr = store
        .commit_agreement(
            &tenant,
            &quote.id,
            &[],
            vec!["sponsor".into(), "inspector".into()],
            BTreeMap::from([(
                foreign_wasm.port_id().port_id.clone(),
                foreign_wasm.port_id().digest.clone(),
            )]),
            Some(LedgerTransaction {
                tenant: tenant.clone(),
                id: format!("ltx-hold-{run_id}"),
                agreement_id: None,
                idempotency_key: format!("idem-ltxhold-{run_id}"),
                description: "Milestone escrow funding".into(),
                reversals_tx_id: None,
                entries: vec![
                    LedgerEntry::debit("acct:hold:escrow", "EUR", 10_500),
                    LedgerEntry::credit("acct:hold:inspector", "EUR", 10_500),
                ],
            }),
            vec![NewOutboxEffect {
                tenant: tenant.clone(),
                id: eff_id,
                agreement_id: None,
                obligation_id: None,
                adapter_id: "thirdparty.payout.v1".into(),
                action: "release_milestone".into(),
                payload: serde_json::json!({"amountMinor": 10_500}),
                idempotency_key: format!("idem-effhold-{run_id}"),
            }],
            &format!("idem-agrhold-{run_id}"),
        )
        .await
        .unwrap();
    verify_holdout_milestone_attestation(&store, &tenant, &agr.id, &run_id).await;
}
