//! Real PostgreSQL suite for agreed terms: written once at commit, unmoved by later model versions, changed only by an accepted amendment for later periods.
#![cfg(feature = "server")]
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use std::collections::BTreeMap;
use std::env;
use std::sync::{Arc, RwLock};
use veyndo_kernel::binding::{Amendment, ModelDefinition, ModelLock, OfferVersion, SELLER_PARTY};
use veyndo_kernel::effects::MeterReading;
use veyndo_kernel::eis::{
    agreed_rule, register_wasm_evaluator_persistent, sync_and_collect_evaluators,
};
use veyndo_kernel::obligation_dag::{ObligationNode, ObligationState};
use veyndo_kernel::principal::Principal;
use veyndo_kernel::replay::EntityKind;
use veyndo_kernel::store::{Acceptance, PeriodClose, PeriodSide, PgKernelStore};
use veyndo_kernel::terms::{PositionPrice, TermsChange};
use veyndo_kernel::traits::{
    KernelError, KernelRegistry, ProjectSpec, ValuationPort, VersionedPortId, canonical_sha256,
    compile_model, resolve_project,
};
use veyndo_kernel::valuation::{ReferenceLinearValuation, ValuationInput};
use veyndo_kernel::wasm::LINEAR_EVALUATOR_WAT;

/// One tenant with an offer `offer-<version>` per published model version.
struct Shop {
    store: PgKernelStore,
    tenant: String,
}

async fn connect_store() -> PgKernelStore {
    let url = env::var("KERNEL_TEST_DATABASE_URL")
        .or_else(|_| env::var("DATABASE_URL"))
        .expect("KERNEL_TEST_DATABASE_URL names the PostgreSQL database of this suite");
    let pool = PgPoolOptions::new()
        .max_connections(8)
        .connect(&url)
        .await
        .expect("connect PostgreSQL");
    let store = PgKernelStore::new(pool);
    store
        .apply_kernel_migrations()
        .await
        .expect("apply kernel migrations");
    store
}

fn native_rule(rule: &VersionedPortId) -> Result<Arc<dyn ValuationPort>, KernelError> {
    KernelRegistry::new()
        .valuation("any", rule)
        .ok_or_else(|| KernelError::conflict("price rule missing"))
}

impl Shop {
    async fn open(name: &str) -> Self {
        let store = connect_store().await;
        let tenant = format!("{name}-{}", uuid::Uuid::new_v4());
        for party in ["merchant", "buyer"] {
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
        Self { store, tenant }
    }

    /// Publish a version of the model `plan` whose usage obligation carries this payload, and offer it.
    async fn publish(&self, version: i32, usage: Value) -> ModelLock {
        let project = resolve_project(
            ProjectSpec {
                project_id: "terms".into(),
                module_requirements: BTreeMap::new(),
                required_capabilities: Vec::new(),
            },
            &[],
        )
        .unwrap();
        let lock = compile_model(
            ModelDefinition {
                model_id: "plan".into(),
                version: format!("{version}.0.0"),
                required_capabilities: Vec::new(),
                parameters: BTreeMap::new(),
                obligations: vec![ObligationNode {
                    node_key: "usage".into(),
                    debtor_party: "buyer".into(),
                    creditor_party: "merchant".into(),
                    type_uri: "test:usage".into(),
                    payload: usage,
                    state: ObligationState::Pending,
                    trigger_kind: "manual".into(),
                }],
                edges: Vec::new(),
            },
            &project,
        )
        .unwrap();
        self.store
            .publish_model_lock(&self.tenant, &lock)
            .await
            .unwrap();
        self.store
            .publish_offer(&OfferVersion {
                tenant: self.tenant.clone(),
                id: format!("offer-{version}"),
                model_lock_id: lock.id.clone(),
                offer_version: version,
                digest: canonical_sha256(&lock.digest).unwrap(),
                parameters: BTreeMap::new(),
                active: true,
            })
            .await
            .unwrap();
        lock
    }

    /// Quote and commit the given offer version with `rule`; returns the agreement.
    async fn commit(&self, version: i32, rule: &dyn ValuationPort) -> String {
        let quote = self
            .store
            .create_quote(
                &self.tenant,
                &uuid::Uuid::new_v4().to_string(),
                &format!("offer-{version}"),
                version,
                "buyer",
                rule,
                ValuationInput {
                    selection_key: "seat".into(),
                    unit_minor: 100,
                    quantity: 1,
                    usage_units: 0,
                    tax_bps: 1_900,
                    currency: "EUR".into(),
                    time_epoch_secs: 0,
                    context: BTreeMap::new(),
                },
                120,
            )
            .await
            .unwrap();
        let rule = rule.port_id();
        self.store
            .commit_agreement(
                &self.tenant,
                &quote.id,
                &[],
                vec!["buyer".into(), "merchant".into()],
                BTreeMap::from([(rule.port_id.clone(), rule.digest.clone())]),
                None,
                Vec::new(),
                &uuid::Uuid::new_v4().to_string(),
            )
            .await
            .unwrap()
            .id
    }

    async fn meter(&self, agreement: &str, period: &str, quantity: i64) {
        self.store
            .record_meter_reading(&MeterReading {
                tenant: self.tenant.clone(),
                id: uuid::Uuid::new_v4().to_string(),
                agreement_id: agreement.into(),
                period_key: period.into(),
                meter_key: "calls".into(),
                quantity,
                unit: "call".into(),
                idempotency_key: uuid::Uuid::new_v4().to_string(),
                period_closed: false,
            })
            .await
            .unwrap();
    }

    /// Close a period; returns the amount before tax, or the refusal's code.
    async fn close(&self, agreement: &str, period: &str) -> Result<i64, String> {
        self.close_as(agreement, period, &format!("close:{agreement}:{period}"))
            .await
            .map(|(amount, _)| amount)
    }

    /// Close a period under a key; returns the amount before tax and the posting, or the refusal's code.
    async fn close_as(
        &self,
        agreement: &str,
        period: &str,
        key: &str,
    ) -> Result<(i64, Option<String>), String> {
        let side = |account_prefix| PeriodSide {
            account_prefix,
            holder: "party",
        };
        let (closed, _) = self
            .store
            .close_agreed_period(
                &PeriodClose {
                    tenant: &self.tenant,
                    agreement_id: agreement,
                    period_key: period,
                    buyer: side("receivable"),
                    seller: side("revenue"),
                    idempotency_key: key,
                    actor: "p-clerk",
                },
                &native_rule,
            )
            .await
            .map_err(|e| e.code)?;
        let amount = closed
            .bill
            .rated
            .iter()
            .map(|part| part.total_minor - part.tax_minor)
            .sum();
        Ok((amount, closed.ledger_transaction_id))
    }

    /// The seller proposes the next change of an agreement; returns the stored proposal.
    async fn offer_change(&self, agreement: &str, change: Value) -> Result<Amendment, KernelError> {
        let id = uuid::Uuid::new_v4().to_string();
        self.store
            .propose_amendment(&Amendment {
                tenant: self.tenant.clone(),
                id: id.clone(),
                agreement_id: agreement.into(),
                amendment_seq: 0,
                delta_dag: change,
                delta_ledger: json!({}),
                state: "proposed".into(),
                proposer_principal_id: "merchant".into(),
                proposer_party: Some(SELLER_PARTY.into()),
                approved_by_principal_id: None,
                digest: String::new(),
                idempotency_key: id,
            })
            .await
    }

    /// Propose an amendment that states nothing itself; returns its id.
    async fn propose(&self, agreement: &str) -> String {
        let proposal = self.offer_change(agreement, json!({})).await;
        proposal.unwrap().id
    }

    /// The buyer accepts exactly the stored proposal.
    async fn accept(
        &self,
        conn: &mut sqlx::PgConnection,
        agreement: &str,
        amendment: &str,
    ) -> Result<(), KernelError> {
        let digest = match self.store.get_amendment(&self.tenant, amendment).await {
            Ok(proposal) => proposal.digest,
            Err(missing) => return Err(missing),
        };
        let acceptance = Acceptance {
            principal_id: "buyer",
            party: "buyer",
            proposal_digest: &digest,
        };
        PgKernelStore::accept_amendment_in_conn(
            conn,
            &self.tenant,
            agreement,
            amendment,
            acceptance,
        )
        .await
        .map(|_| ())
    }

    /// Accept an amendment, unless `accept` is false, and put its new terms in force in the same transaction.
    async fn amend(
        &self,
        agreement: &str,
        amendment: &str,
        change: Value,
        accept: bool,
    ) -> Result<i32, String> {
        let change = TermsChange::parse(&change).map_err(|e| e.code)?;
        let mut tx = self.begin().await;
        if accept {
            self.accept(&mut tx, agreement, amendment)
                .await
                .map_err(|e| e.code)?;
        }
        let stored = PgKernelStore::amend_terms_in_conn(
            &mut tx,
            &self.tenant,
            agreement,
            amendment,
            &change,
        )
        .await
        .map_err(|e| e.code)?;
        tx.commit().await.unwrap();
        Ok(stored.seq)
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

    /// Run a statement on this tenant; returns the error message of a refusal.
    async fn run(&self, sql: &'static str, key: &str) -> Result<(), String> {
        let mut tx = self.begin().await;
        sqlx::query(sql)
            .bind(&self.tenant)
            .bind(key)
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
        tx.commit().await.map_err(|e| e.to_string())
    }

    /// Change a row past the guards of the database, which only its owner can.
    async fn tamper(&self, sql: &'static str, key: &str) {
        let mut tx = self.begin().await;
        sqlx::query("SET LOCAL session_replication_role = replica")
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query(sql)
            .bind(&self.tenant)
            .bind(key)
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }

    /// Turn an agreement into one an earlier release committed, which stored no terms.
    async fn forget_terms(&self, agreement: &str) {
        let mut tx = self.begin().await;
        sqlx::query("SET LOCAL session_replication_role = replica")
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("UPDATE kernel_agreements SET terms = '{}' WHERE id = $1")
            .bind(agreement)
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
}

fn tariff(minor_per_unit: i64) -> Value {
    json!({"tariff": {"unit": "call", "minorPerUnit": minor_per_unit}, "dueAfterSecs": 1_209_600})
}

fn new_price(minor_per_unit: i64) -> Value {
    json!({"positions": [{"key": "usage", "taxBps": 1900,
                          "tariff": {"unit": "call", "minorPerUnit": minor_per_unit}}]})
}

/// An obligation of the buyer as a proposal adds it.
fn fee(key: &str, payload: Value) -> Value {
    json!({"nodeKey": key, "debtorParty": "buyer", "creditorParty": "merchant", "typeUri": "veyndo:pay:fee",
           "payload": payload, "state": "pending", "triggerKind": "attestation"})
}

/// A later model version with another price changes nothing about an agreement of the first one, also in a new process.
#[tokio::test]
async fn an_agreement_keeps_the_terms_it_was_committed_with() {
    let shop = Shop::open("terms-keep").await;
    let rule = ReferenceLinearValuation::new("eval.linear", "1.0.0");
    let first_model = shop.publish(1, tariff(7)).await;
    let first = shop.commit(1, &rule).await;
    let agreed = shop.store.agreed_terms(&shop.tenant, &first).await.unwrap();
    let [committed] = agreed.terms.as_slice() else {
        panic!("one version of the terms expected");
    };
    assert_eq!(committed.seq, 0);
    assert_eq!(committed.terms.model.digest, first_model.digest);
    assert_eq!(&committed.terms.price_rule, rule.port_id());
    assert!(matches!(
        &committed.terms.positions[1].price,
        PositionPrice::Tariff(tariff) if tariff.minor_per_unit == 7
    ));
    // The obligation is due two weeks after the commit, by the database's clock.
    let due = agreed.due_dates["usage"];
    let now = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    )
    .unwrap();
    assert!((due - now - 1_209_600).abs() < 120, "{due}");

    shop.publish(2, tariff(9)).await;
    let second = shop.commit(2, &rule).await;
    for (agreement, period) in [
        (&first, "2027-01"),
        (&first, "2027-02"),
        (&second, "2027-01"),
    ] {
        shop.meter(agreement, period, 100).await;
    }
    assert_eq!(shop.close(&first, "2027-01").await, Ok(700));
    assert_eq!(shop.close(&second, "2027-01").await, Ok(900));
    let restarted = Shop {
        store: connect_store().await,
        tenant: shop.tenant.clone(),
    };
    assert_eq!(restarted.close(&first, "2027-02").await, Ok(700));

    // Neither the terms nor a due date can be edited afterwards.
    for sql in [
        "UPDATE kernel_agreements SET terms = '{}' WHERE tenant = $1 AND id = $2",
        "UPDATE kernel_obligations SET due_at = now() WHERE tenant = $1 AND agreement_id = $2",
    ] {
        let refused = shop.run(sql, &first).await.unwrap_err();
        assert!(refused.contains("agree"), "{refused}");
    }
    let report = shop.store.replay_tenant(&shop.tenant).await.unwrap();
    assert!(report.matches, "{:?}", report.differences);
}

/// New terms count once their amendment is accepted, and only for periods that begin afterwards.
#[tokio::test]
async fn an_accepted_amendment_changes_later_periods_only() {
    let shop = Shop::open("terms-amend").await;
    let rule = ReferenceLinearValuation::new("eval.linear", "1.0.0");
    shop.publish(1, tariff(7)).await;
    let agreement = shop.commit(1, &rule).await;
    for period in ["2020-01", "2999-01", "2999-02", "first-week"] {
        shop.meter(&agreement, period, 100).await;
    }
    let amendment = shop.propose(&agreement).await;
    // Nobody accepted it yet: nothing changes.
    assert_eq!(
        shop.amend(&agreement, &amendment, new_price(5), false)
            .await,
        Err("conflict".into())
    );
    assert_eq!(shop.close(&agreement, "2999-01").await, Ok(700));
    // The same terms again change nothing, others for the same amendment are refused.
    for _ in 0..2 {
        assert_eq!(
            shop.amend(&agreement, &amendment, new_price(5), true).await,
            Ok(1)
        );
    }
    assert_eq!(
        shop.amend(&agreement, &amendment, new_price(4), true).await,
        Err("conflict".into())
    );
    assert_eq!(shop.close(&agreement, "2999-02").await, Ok(500));
    // A calendar period of the past and one that began with a reading before the amendment keep the old price.
    assert_eq!(shop.close(&agreement, "2020-01").await, Ok(700));
    assert_eq!(shop.close(&agreement, "first-week").await, Ok(700));
    shop.meter(&agreement, "second-week", 100).await;
    assert_eq!(shop.close(&agreement, "second-week").await, Ok(500));

    let next = shop.propose(&agreement).await;
    for (change, code) in [
        (
            json!({"currency": {"code": "USD", "minorDigits": 2}}),
            "validation_error",
        ),
        (new_price(-1), "validation_error"),
        (
            json!({"priceRule": {"portId": "eval.linear", "version": "1.0.0",
                                 "runtimeKind": "nativeRust", "digest": "a".repeat(64)}}),
            "validation_error",
        ),
    ] {
        assert_eq!(
            shop.amend(&agreement, &next, change, true).await,
            Err(code.into())
        );
    }
    assert_eq!(
        shop.amend(&agreement, "missing", new_price(3), true).await,
        Err("validation_error".into())
    );
    let other = shop.commit(1, &rule).await;
    assert_eq!(
        shop.amend(&other, &next, new_price(3), true).await,
        Err("validation_error".into())
    );
    // Refused changes left no trace; the amendment can still carry valid terms.
    assert_eq!(
        shop.amend(&agreement, &next, new_price(3), true).await,
        Ok(2)
    );
    let agreed = shop
        .store
        .agreed_terms(&shop.tenant, &agreement)
        .await
        .unwrap();
    assert_eq!(
        agreed.terms.iter().map(|v| v.seq).collect::<Vec<_>>(),
        [0, 1, 2]
    );
    assert!(
        shop.run(
            "UPDATE kernel_agreement_terms SET effective_from = '2000-01-01' WHERE tenant = $1 AND agreement_id = $2",
            &agreement
        )
        .await
        .is_err()
    );
    // Both changes are in the history, for the shop and for the agreement alone.
    let mut tx = shop.begin().await;
    let scoped = PgKernelStore::replay_in_conn(&mut tx, &shop.tenant, Some(&agreement))
        .await
        .unwrap();
    drop(tx);
    let whole = shop.store.replay_tenant(&shop.tenant).await.unwrap();
    for report in [&scoped, &whole] {
        assert!(report.matches, "{:?}", report.differences);
        let terms = report.tables[&EntityKind::AgreementTerms];
        assert_eq!((terms.stored, terms.rebuilt, terms.equal), (2, 2, 2));
    }
    // Terms changed or removed behind the kernel are named by their amendment.
    shop.tamper(
        "UPDATE kernel_agreement_terms SET terms = terms || '{\"taxBasis\":\"none\"}' WHERE tenant = $1 AND amendment_id = $2",
        &next,
    )
    .await;
    let found = shop.store.replay_tenant(&shop.tenant).await.unwrap();
    let [changed] = found.differences.as_slice() else {
        panic!("{:?}", found.differences)
    };
    assert_eq!(
        (
            changed.entity_kind,
            changed.entity_id.as_str(),
            changed.field.as_deref()
        ),
        (EntityKind::AgreementTerms, next.as_str(), Some("terms"))
    );
    shop.tamper(
        "DELETE FROM kernel_agreement_terms WHERE tenant = $1 AND amendment_id = $2",
        &next,
    )
    .await;
    let found = shop.store.replay_tenant(&shop.tenant).await.unwrap();
    assert_eq!(found.differences[0].reason, "missing_row");
}

/// While the clock of a sandbox stands still, a change is in force a moment later than that clock shows. What begins after
/// the change still counts by its terms, and what began before it does not.
#[tokio::test]
async fn a_period_begun_after_a_change_has_its_terms_while_the_clock_stands_still() {
    let shop = Shop::open("terms-still").await;
    let rule = ReferenceLinearValuation::new("eval.linear", "1.0.0");
    shop.publish(1, tariff(7)).await;
    let agreement = shop.commit(1, &rule).await;
    shop.meter(&agreement, "trip-1", 100).await;
    let amendment = shop.propose(&agreement).await;
    assert_eq!(
        shop.amend(&agreement, &amendment, new_price(5), true).await,
        Ok(1)
    );
    shop.tamper(
        "UPDATE kernel_agreement_terms SET effective_from = now() + interval '1 hour' WHERE tenant = $1 AND amendment_id = $2",
        &amendment,
    )
    .await;
    shop.meter(&agreement, "trip-2", 100).await;
    assert_eq!(shop.close(&agreement, "trip-1").await, Ok(700));
    assert_eq!(shop.close(&agreement, "trip-2").await, Ok(500));
}

/// An agreement from before terms existed stays readable; its periods close after one amendment fixed the tariff.
#[tokio::test]
async fn an_agreement_without_terms_needs_an_amendment_to_close() {
    let shop = Shop::open("terms-none").await;
    let rule = ReferenceLinearValuation::new("eval.linear", "1.0.0");
    shop.publish(1, tariff(7)).await;
    let agreement = shop.commit(1, &rule).await;
    shop.forget_terms(&agreement).await;
    assert!(
        shop.store
            .agreed_terms(&shop.tenant, &agreement)
            .await
            .unwrap()
            .terms
            .is_empty()
    );
    shop.meter(&agreement, "2020-01", 100).await;
    assert_eq!(
        shop.close(&agreement, "2020-01").await,
        Err("conflict".into())
    );
    let amendment = shop.propose(&agreement).await;
    // Everything the commit did not store has to be stated once.
    assert_eq!(
        shop.amend(&agreement, &amendment, new_price(6), true).await,
        Err("validation_error".into())
    );
    let mut complete = new_price(6);
    complete["currency"] = json!({"code": "EUR", "minorDigits": 2});
    assert_eq!(
        shop.amend(&agreement, &amendment, complete, true).await,
        Ok(1)
    );
    // The period began before the amendment; it uses the only terms both sides ever fixed.
    assert_eq!(shop.close(&agreement, "2020-01").await, Ok(600));
}

/// A proposal carries its new terms itself: they are checked when proposed, count from the acceptance on and never without it.
#[tokio::test]
async fn a_proposal_states_the_terms_the_other_side_accepts() {
    let shop = Shop::open("terms-proposal").await;
    let rule = ReferenceLinearValuation::new("eval.linear", "1.0.0");
    shop.publish(1, tariff(7)).await;
    let agreement = shop.commit(1, &rule).await;
    for period in ["2999-01", "2999-02"] {
        shop.meter(&agreement, period, 100).await;
    }
    for unusable in [
        json!({"terms": new_price(-1)}),
        json!({"terms": {}}),
        json!({"terms": {"discount": 5}}),
        json!({"terms": {"currency": {"code": "USD", "minorDigits": 2}}}),
        json!({"add_nodes": [fee("late", json!({"dueAfterSecs": -1}))]}),
    ] {
        let refused = shop.offer_change(&agreement, unusable.clone()).await;
        assert_eq!(refused.unwrap_err().code, "validation_error", "{unusable}");
    }
    let proposal = shop
        .offer_change(
            &agreement,
            json!({"terms": new_price(5), "add_nodes": [fee("setup_fee", json!({"dueAfterSecs": 86_400}))]}),
        )
        .await
        .unwrap();
    // Proposed is not agreed.
    assert_eq!(shop.close(&agreement, "2999-01").await, Ok(700));
    for _ in 0..2 {
        let mut tx = shop.begin().await;
        shop.accept(&mut tx, &agreement, &proposal.id)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
    assert_eq!(shop.close(&agreement, "2999-02").await, Ok(500));
    let agreed = shop
        .store
        .agreed_terms(&shop.tenant, &agreement)
        .await
        .unwrap();
    assert_eq!(agreed.terms.len(), 2);
    assert_eq!(agreed.terms[1].amendment_id.as_ref(), Some(&proposal.id));
    // The added obligation is due a day after the acceptance, which is two weeks before the first one is.
    let wait = agreed.due_dates["usage"] - agreed.due_dates["setup_fee"];
    assert!((wait - (1_209_600 - 86_400)).abs() < 120, "{wait}");

    // The shop's own order records cannot change a price.
    let mut silent = proposal.clone();
    silent.id = uuid::Uuid::new_v4().to_string();
    silent.idempotency_key.clone_from(&silent.id);
    let mut tx = shop.begin().await;
    let refused = PgKernelStore::record_order_change_in_conn(&mut tx, &silent).await;
    assert_eq!(refused.unwrap_err().code, "validation_error");
    drop(tx);
    let report = shop.store.replay_tenant(&shop.tenant).await.unwrap();
    assert!(report.matches, "{:?}", report.differences);
}

/// An amendment is accepted while the same agreement takes a reading and closes a period: each waits for the other, none fails.
#[tokio::test]
async fn an_amendment_and_a_close_at_the_same_time_both_finish() {
    let shop = Shop::open("terms-race").await;
    let rule = ReferenceLinearValuation::new("eval.linear", "1.0.0");
    shop.publish(1, tariff(7)).await;
    let agreement = shop.commit(1, &rule).await;
    shop.meter(&agreement, "2999-01", 100).await;
    let amendment = shop.propose(&agreement).await;

    let mut accepting = shop.begin().await;
    shop.accept(&mut accepting, &agreement, &amendment)
        .await
        .unwrap();
    let change = async {
        // The other two have started and wait by now.
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        let change = TermsChange::parse(&new_price(5)).unwrap();
        PgKernelStore::amend_terms_in_conn(
            &mut accepting,
            &shop.tenant,
            &agreement,
            &amendment,
            &change,
        )
        .await
        .map_err(|e| e.message)?;
        accepting.commit().await.map_err(|e| e.to_string())
    };
    let (changed, closed, ()) = tokio::join!(
        change,
        shop.close(&agreement, "2999-01"),
        shop.meter(&agreement, "2999-02", 100)
    );
    assert_eq!(changed, Ok(()));
    // The close came second, so it bills the period with the new terms.
    assert_eq!(closed, Ok(500));
    assert_eq!(shop.close(&agreement, "2999-02").await, Ok(500));
}

/// A key stands for the one period it closed. Used again for another period it is refused, and that period stays open.
#[tokio::test]
async fn a_key_closes_one_period_only() {
    let shop = Shop::open("terms-key").await;
    let rule = ReferenceLinearValuation::new("eval.linear", "1.0.0");
    shop.publish(1, tariff(7)).await;
    let agreement = shop.commit(1, &rule).await;
    // Equal usage gives equal postings, so only the key tells the periods apart.
    for (period, quantity) in [("2027-01", 100), ("2027-02", 100), ("2027-03", 0)] {
        shop.meter(&agreement, period, quantity).await;
    }
    let (amount, first) = shop.close_as(&agreement, "2027-01", "k").await.unwrap();
    assert!(amount == 700 && first.is_some());
    let refused = shop.close_as(&agreement, "2027-02", "k").await;
    assert_eq!(refused, Err("conflict".into()));
    let (amount, second) = shop.close_as(&agreement, "2027-02", "k2").await.unwrap();
    assert!(amount == 700 && second.is_some() && second != first);
    // Neither key answers for the period of the other.
    for (period, key, posted) in [("2027-01", "k", &first), ("2027-02", "k2", &second)] {
        let again = shop.close_as(&agreement, period, key).await;
        assert_eq!(again, Ok((700, posted.clone())));
    }
    for (period, key) in [("2027-01", "k2"), ("2027-02", "k")] {
        let crossed = shop.close_as(&agreement, period, key).await;
        assert_eq!(crossed, Err("conflict".into()));
    }
    // A period without a price posts nothing, also when its key posts for another period later.
    shop.meter(&agreement, "2027-04", 100).await;
    for (period, amount) in [("2027-03", 0), ("2027-04", 700), ("2027-03", 0)] {
        let (closed, posted) = shop.close_as(&agreement, period, "k3").await.unwrap();
        assert_eq!((closed, posted.is_some()), (amount, amount > 0), "{period}");
    }
}

/// Two shops use the same rule name for different code, in one process and after a restart.
#[tokio::test]
async fn a_rule_belongs_to_the_shop_that_registered_it() {
    let (one, two) = (Shop::open("rule-one").await, Shop::open("rule-two").await);
    let registry = Arc::new(RwLock::new(KernelRegistry::new()));
    // The second source adds a comment, so its digest differs.
    let changed = format!("{LINEAR_EVALUATOR_WAT}\n;; second shop\n");
    let register = async |shop: &Shop, source: &str, name: &str| {
        register_wasm_evaluator_persistent(
            &shop.store,
            &registry,
            &shop.tenant,
            name,
            "1.0.0",
            source,
            json!({}),
        )
        .await
        .map_err(|e| e.code)
    };
    let own = register(&one, LINEAR_EVALUATOR_WAT, "price.own")
        .await
        .unwrap();
    // Code of the first shop is unknown to the second, before and after it registers its own.
    let foreign = agreed_rule(&registry, &two.tenant, &own.rule());
    assert_eq!(foreign.err().unwrap().code, "conflict");
    let other = register(&two, &changed, "price.own").await.unwrap();
    assert_ne!(own.artifact_digest, other.artifact_digest);
    assert!(agreed_rule(&registry, &two.tenant, &own.rule()).is_err());
    assert_eq!(
        register(&one, &changed, "price.own").await.unwrap_err(),
        "conflict"
    );
    for native in ["eval.linear", "veyndo.order.valuation"] {
        assert_eq!(
            register(&one, LINEAR_EVALUATOR_WAT, native)
                .await
                .unwrap_err(),
            "conflict"
        );
    }
    for registry in [registry, Arc::new(RwLock::new(KernelRegistry::new()))] {
        for (shop, mine, theirs) in [(&one, &own, &other), (&two, &other, &own)] {
            let listed = sync_and_collect_evaluators(&shop.store, &registry, &shop.tenant)
                .await
                .unwrap();
            let digests: Vec<_> = listed.iter().map(|e| &e.artifact_digest).collect();
            assert_eq!(digests, [&mine.artifact_digest]);
            assert!(agreed_rule(&registry, &shop.tenant, &mine.rule()).is_ok());
            assert!(agreed_rule(&registry, &shop.tenant, &theirs.rule()).is_err());
        }
    }
}
