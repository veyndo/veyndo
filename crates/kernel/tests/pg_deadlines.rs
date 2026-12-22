//! Real PostgreSQL suite for what time makes due: each billing period is planned, taken by one worker and closed once, and a late obligation is marked once.
#![cfg(feature = "server")]
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgConnection, Postgres, Transaction};
use std::collections::BTreeMap;
use std::env;
use std::sync::Arc;
use std::time::{Duration, Instant};
use veyndo_kernel::billing::BillingInterval;
use veyndo_kernel::binding::{Amendment, ModelDefinition, OfferVersion, SELLER_PARTY};
use veyndo_kernel::effects::MeterReading;
use veyndo_kernel::obligation_dag::{ObligationEdge, ObligationNode, ObligationState};
use veyndo_kernel::principal::Principal;
use veyndo_kernel::store::{
    Acceptance, DuePeriod, PeriodClose, PeriodSide, PgKernelStore, SHOP_WORKER,
};
use veyndo_kernel::terms::{TermsChange, period_begin};
use veyndo_kernel::traits::{
    KernelError, KernelRegistry, ProjectSpec, ValuationPort, VersionedPortId, canonical_sha256,
    compile_model, resolve_project,
};
use veyndo_kernel::valuation::{ReferenceLinearValuation, ValuationInput};

struct Shop {
    store: PgKernelStore,
    tenant: String,
}

type Tx = Transaction<'static, Postgres>;

fn native_rule(rule: &VersionedPortId) -> Result<Arc<dyn ValuationPort>, KernelError> {
    KernelRegistry::new()
        .valuation("any", rule)
        .ok_or_else(|| KernelError::conflict("price rule missing"))
}

fn node(key: &str, payload: Value) -> ObligationNode {
    ObligationNode {
        node_key: key.into(),
        debtor_party: "buyer".into(),
        creditor_party: "merchant".into(),
        type_uri: format!("test:{key}"),
        payload,
        state: ObligationState::Pending,
        trigger_kind: "manual".into(),
    }
}

fn monthly() -> Value {
    json!({"tariff": {"unit": "call", "baseMinor": 500, "minorPerUnit": 7}, "period": "month"})
}

impl Shop {
    async fn open(name: &str) -> Self {
        let url = env::var("KERNEL_TEST_DATABASE_URL")
            .or_else(|_| env::var("DATABASE_URL"))
            .expect("KERNEL_TEST_DATABASE_URL names the PostgreSQL database of this suite");
        let pool = PgPoolOptions::new()
            .max_connections(6)
            .connect(&url)
            .await
            .expect("connect PostgreSQL");
        let store = PgKernelStore::new(pool);
        store
            .apply_kernel_migrations()
            .await
            .expect("apply kernel migrations");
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

    /// Commit an agreement on a model with these obligations.
    async fn agree(&self, nodes: Vec<ObligationNode>, edges: Vec<ObligationEdge>) -> String {
        let name = format!("plan-{}", uuid::Uuid::new_v4());
        let project = resolve_project(
            ProjectSpec {
                project_id: "deadlines".into(),
                module_requirements: BTreeMap::new(),
                required_capabilities: Vec::new(),
            },
            &[],
        )
        .unwrap();
        let lock = compile_model(
            ModelDefinition {
                model_id: name.clone(),
                version: "1.0.0".into(),
                required_capabilities: Vec::new(),
                parameters: BTreeMap::new(),
                obligations: nodes,
                edges,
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
                id: name.clone(),
                model_lock_id: lock.id.clone(),
                offer_version: 1,
                digest: canonical_sha256(&lock.digest).unwrap(),
                parameters: BTreeMap::new(),
                active: true,
            })
            .await
            .unwrap();
        let rule = ReferenceLinearValuation::new("eval.linear", "1.0.0");
        let input = ValuationInput {
            selection_key: "seat".into(),
            unit_minor: 100,
            quantity: 1,
            usage_units: 0,
            tax_bps: 0,
            currency: "EUR".into(),
            time_epoch_secs: 0,
            context: BTreeMap::new(),
        };
        let quote = self
            .store
            .create_quote(&self.tenant, &name, &name, 1, "buyer", &rule, input, 120)
            .await
            .unwrap();
        self.store
            .commit_agreement(
                &self.tenant,
                &quote.id,
                &[],
                vec!["buyer".into(), "merchant".into()],
                BTreeMap::new(),
                None,
                Vec::new(),
                &name,
            )
            .await
            .unwrap()
            .id
    }

    async fn begin(&self) -> Tx {
        let mut tx = self.store.pool().begin().await.unwrap();
        sqlx::query("SELECT set_config('rac.tenant', $1, true)")
            .bind(&self.tenant)
            .execute(&mut *tx)
            .await
            .unwrap();
        tx
    }

    /// Run a statement with the shop and an agreement as its arguments.
    async fn run(&self, sql: &'static str, agreement: &str) {
        let mut tx = self.begin().await;
        sqlx::query(sql)
            .bind(&self.tenant)
            .bind(agreement)
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }

    /// The plan of an agreement: period, close moment and attempts.
    async fn plan(&self, agreement: &str) -> Option<(String, i64, i32)> {
        let mut tx = self.begin().await;
        sqlx::query_as(
            "SELECT period_key, extract(epoch FROM close_at)::bigint, attempts FROM kernel_billing_schedule WHERE tenant=$1 AND agreement_id=$2",
        )
        .bind(&self.tenant)
        .bind(agreement)
        .fetch_optional(&mut *tx)
        .await
        .unwrap()
    }

    /// Put the plan back to January 2027, as if that month had just ended.
    async fn january(&self, agreement: &str) {
        self.run(
            "UPDATE kernel_billing_schedule SET period_key='2027-01', close_at=now(), available_at=now() WHERE tenant=$1 AND agreement_id=$2",
            agreement,
        )
        .await;
    }

    async fn meter(
        &self,
        agreement: &str,
        period: &str,
        quantity: i64,
    ) -> Result<bool, KernelError> {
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
    }

    async fn close(&self, conn: &mut PgConnection, due: &DuePeriod) -> i64 {
        let side = |account_prefix| PeriodSide {
            account_prefix,
            holder: "party",
        };
        PgKernelStore::close_agreed_period_in_conn(
            conn,
            &PeriodClose {
                tenant: &self.tenant,
                agreement_id: &due.agreement_id,
                period_key: &due.period_key,
                buyer: side("receivable"),
                seller: side("revenue"),
                idempotency_key: &format!("rate:{}:{}", due.agreement_id, due.period_key),
                actor: SHOP_WORKER,
            },
            &native_rule,
        )
        .await
        .unwrap()
        .bill
        .total_minor
    }

    async fn take(&self, conn: &mut PgConnection) -> Option<DuePeriod> {
        PgKernelStore::take_due_period_in_conn(conn, &self.tenant)
            .await
            .unwrap()
    }

    /// What a worker that came now would take.
    async fn take_now(&self) -> Option<DuePeriod> {
        self.take(&mut *self.begin().await).await
    }

    /// Accept a change of terms the seller proposed.
    async fn amend(&self, agreement: &str, change: Value) -> Result<(), String> {
        let change = TermsChange::parse(&change).map_err(|e| e.message)?;
        let id = uuid::Uuid::new_v4().to_string();
        let proposal = self
            .store
            .propose_amendment(&Amendment {
                tenant: self.tenant.clone(),
                id: id.clone(),
                agreement_id: agreement.into(),
                amendment_seq: 0,
                delta_dag: json!({}),
                delta_ledger: json!({}),
                state: "proposed".into(),
                proposer_principal_id: "merchant".into(),
                proposer_party: Some(SELLER_PARTY.into()),
                approved_by_principal_id: None,
                digest: String::new(),
                idempotency_key: id.clone(),
            })
            .await
            .unwrap();
        let mut tx = self.begin().await;
        let acceptance = Acceptance {
            principal_id: "buyer",
            party: "buyer",
            proposal_digest: &proposal.digest,
        };
        PgKernelStore::accept_amendment_in_conn(&mut tx, &self.tenant, agreement, &id, acceptance)
            .await
            .unwrap();
        PgKernelStore::amend_terms_in_conn(&mut tx, &self.tenant, agreement, &id, &change)
            .await
            .map_err(|e| e.message)?;
        tx.commit().await.unwrap();
        Ok(())
    }

    async fn obligations(&self, agreement: &str) -> BTreeMap<String, String> {
        let mut tx = self.begin().await;
        PgKernelStore::list_obligations_in_conn(&mut tx, &self.tenant, agreement)
            .await
            .unwrap()
            .into_iter()
            .map(|(id, node)| (node.node_key, id))
            .collect()
    }

    async fn mark(&self, ids: &[String]) -> Vec<String> {
        let mut tx = self.begin().await;
        let marked = PgKernelStore::mark_overdue_in_conn(&mut tx, &self.tenant, ids)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        marked
    }

    /// Who the history names for an event of an agreement, once per time it happened.
    async fn actors(&self, agreement: &str, event: &str) -> Vec<Option<String>> {
        let mut tx = self.begin().await;
        sqlx::query_scalar(
            "SELECT actor FROM kernel_state_events WHERE tenant=$1 AND agreement_id=$2 AND event_type=$3 ORDER BY seq",
        )
        .bind(&self.tenant)
        .bind(agreement)
        .bind(event)
        .fetch_all(&mut *tx)
        .await
        .unwrap()
    }

    async fn replays(&self) {
        let report = self.store.replay_tenant(&self.tenant).await.unwrap();
        assert!(report.matches, "{:?}", report.differences);
    }
}

/// A commit plans the running month; one worker takes it, and a stop in the middle leaves it open for the next one.
#[tokio::test]
async fn a_period_is_taken_by_one_worker_and_closed_once() {
    let shop = Shop::open("due-period").await;
    let agreement = shop.agree(vec![node("usage", monthly())], vec![]).await;
    let running = BillingInterval::Month.period_at(chrono_now());
    assert_eq!(
        shop.plan(&agreement).await,
        Some((running.key, running.end + 86_400, 0))
    );
    assert_eq!(shop.take_now().await, None);

    shop.meter(&agreement, "2027-01", 10).await.unwrap();
    shop.january(&agreement).await;
    let mut first = shop.begin().await;
    let due = shop.take(&mut first).await.unwrap();
    assert_eq!((due.period_key.as_str(), due.attempts), ("2027-01", 0));
    // The second worker finds nothing to take while the first one has it, and does not wait.
    assert_eq!(shop.take_now().await, None);
    assert_eq!(shop.close(&mut first, &due).await, 570);
    PgKernelStore::plan_next_period_in_conn(&mut first, &shop.tenant, &due, true)
        .await
        .unwrap();
    // The first worker stops before its transaction ends.
    first.rollback().await.unwrap();
    assert!(shop.actors(&agreement, "meter.closed").await.is_empty());
    assert!(shop.meter(&agreement, "2027-01", 1).await.unwrap());

    let mut second = shop.begin().await;
    let again = shop.take(&mut second).await.unwrap();
    assert_eq!(again, due);
    assert_eq!(shop.close(&mut second, &again).await, 577);
    PgKernelStore::plan_next_period_in_conn(&mut second, &shop.tenant, &again, true)
        .await
        .unwrap();
    second.commit().await.unwrap();
    assert_eq!(
        shop.plan(&agreement).await,
        Some(("2027-02".into(), period_begin("2027-03-02").unwrap(), 0))
    );
    let closed_by = shop.actors(&agreement, "meter.closed").await;
    assert_eq!(closed_by, [Some(SHOP_WORKER.to_string())]);
    shop.replays().await;
}

fn chrono_now() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    i64::try_from(since.unwrap().as_secs()).unwrap()
}

/// A period that cannot be closed waits longer each time and keeps its reason; it stays due all the while.
#[tokio::test]
async fn a_failed_period_is_tried_again_later_with_its_reason() {
    let shop = Shop::open("due-retry").await;
    let agreement = shop.agree(vec![node("usage", monthly())], vec![]).await;
    shop.january(&agreement).await;
    let mut pauses = Vec::new();
    for attempt in 0..3 {
        let mut tx = shop.begin().await;
        let due = shop.take(&mut tx).await.unwrap();
        assert_eq!(due.attempts, attempt);
        PgKernelStore::postpone_period_in_conn(&mut tx, &shop.tenant, &due, "price rule missing")
            .await
            .unwrap();
        // A worker that saw an older attempt changes nothing.
        let stale = DuePeriod {
            attempts: attempt + 7,
            ..due
        };
        PgKernelStore::postpone_period_in_conn(&mut tx, &shop.tenant, &stale, "stale")
            .await
            .unwrap();
        let (pause, reason): (i64, String) = sqlx::query_as(
            "SELECT extract(epoch FROM available_at - now())::bigint, last_error FROM kernel_billing_schedule WHERE tenant=$1",
        )
        .bind(&shop.tenant)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        assert_eq!(reason, "price rule missing");
        pauses.push(pause);
        tx.commit().await.unwrap();
        assert_eq!(shop.take_now().await, None);
        shop.run(
            "UPDATE kernel_billing_schedule SET available_at=now() WHERE tenant=$1 AND agreement_id=$2",
            &agreement,
        )
        .await;
    }
    assert_eq!(pauses, [30, 60, 120]);
}

/// The month in which the metered obligation ends is the last one; without the plan nothing is billed any more.
#[tokio::test]
async fn an_agreement_that_ended_is_billed_for_its_last_period_only() {
    let shop = Shop::open("due-end").await;
    let agreement = shop
        .agree(
            vec![node("usage", monthly()), node("setup", json!({}))],
            vec![],
        )
        .await;
    let owes = async |period: &str| {
        PgKernelStore::owes_period_in_conn(
            &mut *shop.begin().await,
            &shop.tenant,
            &agreement,
            period,
        )
        .await
        .unwrap()
    };
    let month = |moment: i64| BillingInterval::Month.period_at(moment);
    let running = month(chrono_now());
    let next = month(running.end);
    assert!(owes(&running.key).await && owes(&next.key).await);
    let mut tx = shop.begin().await;
    PgKernelStore::record_order_change_in_conn(
        &mut tx,
        &Amendment {
            tenant: shop.tenant.clone(),
            id: uuid::Uuid::new_v4().to_string(),
            agreement_id: agreement.clone(),
            amendment_seq: 0,
            digest: String::new(),
            delta_dag: json!({"cancelNodeKeys": ["usage"]}),
            delta_ledger: json!({}),
            state: "proposed".into(),
            proposer_principal_id: "merchant".into(),
            proposer_party: None,
            approved_by_principal_id: None,
            idempotency_key: "ended".into(),
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    // The setup is still open, but nothing is metered under it.
    assert!(owes(&running.key).await && !owes(&next.key).await);
    // Usage somebody measured afterwards is billed all the same.
    shop.meter(&agreement, &next.key, 1).await.unwrap();
    assert!(owes(&next.key).await);

    let mut tx = shop.begin().await;
    let due = DuePeriod {
        agreement_id: agreement.clone(),
        period_key: running.key.clone(),
        attempts: 0,
    };
    PgKernelStore::plan_next_period_in_conn(&mut tx, &shop.tenant, &due, false)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(shop.plan(&agreement).await, None);
}

/// An amendment gives an agreement its interval from the next whole period on and never changes it afterwards.
#[tokio::test]
async fn an_amendment_adds_an_interval_for_later_periods_and_keeps_it() {
    let shop = Shop::open("due-amend").await;
    let manual = json!({"tariff": {"unit": "call", "minorPerUnit": 7}});
    let agreement = shop.agree(vec![node("usage", manual)], vec![]).await;
    assert_eq!(shop.plan(&agreement).await, None);
    shop.amend(&agreement, json!({"billing": {"interval": "month"}}))
        .await
        .unwrap();
    let following = BillingInterval::Month.first_from(chrono_now());
    let planned = Some((following.key.clone(), following.end + 86_400, 0));
    assert_eq!(shop.plan(&agreement).await, planned);
    // A new price keeps the interval; the running plan does not move.
    let price = json!([{"key": "usage", "tariff": {"unit": "call", "minorPerUnit": 9}}]);
    shop.amend(&agreement, json!({"positions": price}))
        .await
        .unwrap();
    let agreed = shop
        .store
        .agreed_terms(&shop.tenant, &agreement)
        .await
        .unwrap();
    let billing = agreed.terms.last().unwrap().terms.billing.unwrap();
    assert_eq!(billing.interval, BillingInterval::Month);
    let refused = shop
        .amend(&agreement, json!({"billing": {"interval": "year"}}))
        .await;
    assert!(refused.unwrap_err().contains("keeps its billing interval"));
    let longer = json!({"billing": {"interval": "month", "closeAfterSecs": 172_800}});
    shop.amend(&agreement, longer).await.unwrap();
    assert_eq!(shop.plan(&agreement).await, planned);
    // The next period closes under the longer span.
    let mut tx = shop.begin().await;
    let due = DuePeriod {
        agreement_id: agreement.clone(),
        period_key: following.key.clone(),
        attempts: 0,
    };
    PgKernelStore::plan_next_period_in_conn(&mut tx, &shop.tenant, &due, true)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let after = BillingInterval::Month.period_at(following.end);
    assert_eq!(
        shop.plan(&agreement).await,
        Some((after.key, after.end + 172_800, 0))
    );
    shop.replays().await;
}

/// Only an obligation whose turn it is can be late, and it is marked once by the shop itself.
#[tokio::test]
async fn a_late_obligation_is_marked_once_and_nobody_waits_for_a_busy_agreement() {
    let shop = Shop::open("due-late").await;
    let edge = ObligationEdge {
        from_node: "pay".into(),
        to_node: "deliver".into(),
        edge_kind: "depends_on".into(),
    };
    let due_now = || json!({"dueAfterSecs": 0});
    let nodes = || {
        vec![
            node("pay", due_now()),
            node("deliver", due_now()),
            node("later", json!({"dueAfterSecs": 3_600})),
        ]
    };
    let agreement = shop.agree(nodes(), vec![edge.clone()]).await;
    let busy = shop.agree(nodes(), vec![edge]).await;
    let ids = shop.obligations(&agreement).await;
    let all: Vec<String> = ids
        .values()
        .cloned()
        .chain(shop.obligations(&busy).await.into_values())
        .collect();
    // A due moment is a whole second, the nearest to the commit.
    tokio::time::sleep(Duration::from_millis(600)).await;
    let mut holder = shop.begin().await;
    PgKernelStore::lock_agreement_in_conn(&mut holder, &shop.tenant, &busy)
        .await
        .unwrap();
    let started = Instant::now();
    assert_eq!(shop.mark(&all).await, [ids["pay"].clone()]);
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(shop.mark(&[ids["pay"].clone()]).await.is_empty());
    holder.rollback().await.unwrap();
    assert_eq!(shop.mark(&all).await.len(), 1);
    let marked_by = shop.actors(&agreement, "obligation.overdue").await;
    assert_eq!(marked_by, [Some(SHOP_WORKER.to_string())]);
    shop.replays().await;
}
