//! Real PostgreSQL suite for mandates: one limit under parallel actions, delegated limits, approvals of one action by another person, and the history of both.
#![cfg(feature = "server")]
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::net::SocketAddr;
use std::sync::{Arc, RwLock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use veyndo_kernel::binding::{ModelDefinition, OfferVersion};
use veyndo_kernel::obligation_dag::{ObligationNode, ObligationState};
use veyndo_kernel::principal::{ApprovalRequest, Mandate, Principal};
use veyndo_kernel::replay::EntityKind;
use veyndo_kernel::server::{KernelServerState, kernel_router};
use veyndo_kernel::store::{
    Binding, CountedPurchase, MandateSaving, MandateStanding, PgKernelStore, agent_link_limit,
    company_unit_limit,
};
use veyndo_kernel::traits::{
    KernelError, KernelRegistry, ProjectSpec, canonical_sha256, compile_model, resolve_project,
};
use veyndo_kernel::valuation::{ReferenceLinearValuation, ValuationInput};

const VERB: &str = "commit_agreement";

/// One tenant on its own ids, so the tests can share a database.
struct Shop {
    store: PgKernelStore,
    tenant: String,
}

impl Shop {
    async fn open(name: &str) -> Self {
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
        let shop = Self {
            store,
            tenant: format!("{name}-{}", uuid::Uuid::new_v4()),
        };
        for id in ["agent", "chief", "clerk", "outsider"] {
            shop.store
                .upsert_principal(&Principal {
                    tenant: shop.tenant.clone(),
                    id: id.into(),
                    party_ref: format!("ext:{id}"),
                    display_kind: "external".into(),
                    active: true,
                    revision: 1,
                })
                .await
                .unwrap();
        }
        shop
    }

    /// A mandate for every action, limited in EUR.
    fn mandate(&self, id: &str, principal: &str, ceiling: Option<i64>) -> Mandate {
        Mandate {
            tenant: self.tenant.clone(),
            id: id.into(),
            principal_id: principal.into(),
            role: "operator".into(),
            allowed_actions: BTreeSet::from(["*".into()]),
            delegated_from: None,
            approval_threshold_minor: None,
            budget_ceiling_minor: ceiling,
            budget_unit: ceiling.map(|_| "EUR".into()),
            action_ceiling_minor: None,
            budget_period: None,
            spent_minor: 0,
            expires_at_epoch_secs: None,
            active: true,
            revision: 1,
        }
    }

    async fn save(&self, mandate: Mandate) {
        self.store.upsert_mandate(&mandate).await.unwrap();
    }

    /// Saves a mandate as the person `by`, who read `revision`.
    async fn save_as(&self, by: &str, revision: i64, next: Mandate) -> Result<i64, KernelError> {
        let saving = MandateSaving {
            by: Some(by),
            revision: Some(revision),
            holder: None,
        };
        self.store.save_mandate(&next, saving).await
    }

    /// How every mandate stands for `reader`, by its id.
    async fn standings(&self, reader: &str) -> BTreeMap<String, MandateStanding> {
        let listed = self
            .store
            .mandate_standings(&self.tenant, reader, "", 100)
            .await
            .unwrap();
        listed
            .into_iter()
            .map(|one| (one.mandate.id.clone(), one))
            .collect()
    }

    async fn bind(
        &self,
        principal: &str,
        key: &str,
        amount_minor: i64,
        approval: Option<&str>,
    ) -> Result<(), KernelError> {
        self.bind_in("EUR", principal, key, amount_minor, approval)
            .await
    }

    async fn bind_in(
        &self,
        unit: &str,
        principal: &str,
        key: &str,
        amount_minor: i64,
        approval: Option<&str>,
    ) -> Result<(), KernelError> {
        self.store
            .begin_action(&self.tenant, principal, VERB)
            .await?
            .reserve(Binding {
                subject: &format!("quote:{key}"),
                amount_minor,
                unit,
                reference: key,
                approval_digest: approval,
            })
            .await?
            .commit()
            .await
    }

    /// Approves an action of the mandate `m`.
    async fn approve(
        &self,
        who: &str,
        digest: &str,
        secs: i64,
        key: &str,
    ) -> Result<ApprovalRequest, KernelError> {
        self.store
            .approve_mandate_action(&self.tenant, who, "m", digest, secs, key)
            .await
    }

    async fn spent(&self, id: &str) -> i64 {
        self.store
            .list_mandates(&self.tenant, None)
            .await
            .unwrap()
            .into_iter()
            .find(|mandate| mandate.id == id)
            .unwrap()
            .spent_minor
    }

    async fn count(&self, table: &str) -> i64 {
        let sql = format!("SELECT count(*) FROM public.{table} WHERE tenant = $1");
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .bind(&self.tenant)
            .fetch_one(self.store.pool())
            .await
            .unwrap()
    }

    async fn sql(&self, statement: &str) -> Result<u64, sqlx::Error> {
        sqlx::query(sqlx::AssertSqlSafe(statement.to_string()))
            .bind(&self.tenant)
            .execute(self.store.pool())
            .await
            .map(|done| done.rows_affected())
    }

    /// An offer the agent can commit, and one quote of `total_minor` EUR for each key.
    async fn quote(&self, total_minor: i64, keys: &[&str]) {
        let project = resolve_project(
            ProjectSpec {
                project_id: "authority".into(),
                module_requirements: BTreeMap::new(),
                required_capabilities: Vec::new(),
            },
            &[],
        )
        .unwrap();
        let lock = compile_model(
            ModelDefinition {
                model_id: "authority.sale".into(),
                version: "1.0.0".into(),
                required_capabilities: Vec::new(),
                parameters: BTreeMap::new(),
                obligations: vec![ObligationNode {
                    node_key: "deliver".into(),
                    debtor_party: "seller".into(),
                    creditor_party: "agent".into(),
                    type_uri: "test:deliver".into(),
                    payload: json!({}),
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
                id: "offer".into(),
                model_lock_id: lock.id.clone(),
                offer_version: 1,
                digest: canonical_sha256(&"offer").unwrap(),
                parameters: BTreeMap::new(),
                active: true,
            })
            .await
            .unwrap();
        for key in keys {
            self.store
                .create_quote(
                    &self.tenant,
                    key,
                    "offer",
                    1,
                    "agent",
                    &ReferenceLinearValuation::new("eval.linear", "1.0.0"),
                    ValuationInput {
                        selection_key: "unit".into(),
                        unit_minor: total_minor,
                        quantity: 1,
                        usage_units: 0,
                        tax_bps: 0,
                        currency: "EUR".into(),
                        time_epoch_secs: 1_800_000_000,
                        context: BTreeMap::new(),
                    },
                    600,
                )
                .await
                .unwrap();
        }
    }

    /// The standalone kernel server on a free local port.
    async fn serve(&self) -> SocketAddr {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let router = kernel_router(KernelServerState {
            store: self.store.clone(),
            registry: Arc::new(RwLock::new(KernelRegistry::new())),
            project_lock_digest: "0".repeat(64),
            commit_sha: "test".into(),
        });
        tokio::spawn(async move { axum::serve(listener, router).await });
        address
    }

    async fn assert_replay(&self) {
        let report = self.store.replay_tenant(&self.tenant).await.unwrap();
        assert!(report.matches, "{:?}", report.differences);
    }
}

/// Posts JSON to the standalone server and returns its status and body.
async fn post(address: SocketAddr, path: &str, body: Value) -> (u16, Value) {
    let body = body.to_string();
    let request = format!(
        "POST {path} HTTP/1.1\r\nhost: {address}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    (status, serde_json::from_str(body).unwrap())
}

fn code<T: std::fmt::Debug>(result: Result<T, KernelError>) -> String {
    result.unwrap_err().code
}

/// Of two actions of 40,000 under a limit of 50,000 exactly one passes, however many try at once; a repeat counts once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn parallel_actions_share_one_limit() {
    let shop = Arc::new(Shop::open("limit").await);
    shop.save(shop.mandate("m", "agent", Some(50_000))).await;
    for round in 0..4_i64 {
        shop.save(shop.mandate("m", "agent", Some(50_000 + round * 40_000)))
            .await;
        let mut jobs = tokio::task::JoinSet::new();
        for n in 0..8 {
            let shop = shop.clone();
            jobs.spawn(async move {
                let key = format!("{round}-{n}");
                (shop.bind("agent", &key, 40_000, None).await.is_ok(), key)
            });
        }
        let passed: Vec<String> = jobs
            .join_all()
            .await
            .into_iter()
            .filter_map(|(passed, key)| passed.then_some(key))
            .collect();
        assert_eq!(passed.len(), 1, "round {round}");
        assert_eq!(shop.spent("m").await, (round + 1) * 40_000);
        // The repeated command finds its row; the same key for another amount is another command.
        shop.bind("agent", &passed[0], 40_000, None).await.unwrap();
        assert_eq!(
            code(shop.bind("agent", &passed[0], 1, None).await),
            "conflict"
        );
        assert_eq!(shop.count("kernel_mandate_spend").await, round + 1);
    }
    assert_eq!(
        code(shop.bind_in("USD", "agent", "usd", 1, None).await),
        "validation_error"
    );
    assert_eq!(
        code(shop.bind("agent", "negative", -1, None).await),
        "validation_error"
    );
    shop.bind("agent", "nothing", 0, None).await.unwrap();
    assert_eq!(
        code(shop.bind("clerk", "none", 0, None).await),
        "unauthorized"
    );
    assert_eq!(shop.count("kernel_mandate_spend").await, 4);
    shop.assert_replay().await;
}

/// Parallel repeats of one command reserve once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn parallel_repeats_reserve_once() {
    let shop = Arc::new(Shop::open("repeat").await);
    shop.save(shop.mandate("m", "agent", Some(50_000))).await;
    let mut jobs = tokio::task::JoinSet::new();
    for _ in 0..8 {
        let shop = shop.clone();
        jobs.spawn(async move { shop.bind("agent", "one", 40_000, None).await });
    }
    for done in jobs.join_all().await {
        done.unwrap();
    }
    assert_eq!(shop.spent("m").await, 40_000);
    assert_eq!(shop.count("kernel_mandate_spend").await, 1);
}

/// Saving a mandate changes its terms, never what it has bound or whose it is.
#[tokio::test]
async fn saving_a_mandate_keeps_its_sum() {
    let shop = Shop::open("saving").await;
    shop.save(Mandate {
        spent_minor: 49_999,
        ..shop.mandate("m", "agent", Some(50_000))
    })
    .await;
    assert_eq!(shop.spent("m").await, 0);
    shop.bind("agent", "a", 40_000, None).await.unwrap();
    shop.save(shop.mandate("m", "agent", Some(50_000))).await;
    assert_eq!(shop.spent("m").await, 40_000);
    assert_eq!(
        code(shop.bind("agent", "b", 40_000, None).await),
        "unauthorized"
    );
    // The sum counts one unit; every row stays, so the first unit returns with its sum.
    let dollars = Mandate {
        budget_unit: Some("USD".into()),
        ..shop.mandate("m", "agent", Some(50_000))
    };
    shop.save(dollars).await;
    assert_eq!(shop.spent("m").await, 0);
    shop.bind_in("USD", "agent", "c", 50_000, None)
        .await
        .unwrap();
    shop.save(shop.mandate("m", "agent", Some(50_000))).await;
    assert_eq!(shop.spent("m").await, 40_000);

    let foreign = shop
        .store
        .upsert_mandate(&shop.mandate("m", "clerk", None))
        .await;
    assert_eq!(code(foreign), "conflict");
    let nameless = Mandate {
        budget_unit: None,
        ..shop.mandate("n", "agent", Some(1))
    };
    assert_eq!(
        code(shop.store.upsert_mandate(&nameless).await),
        "validation_error"
    );
    shop.assert_replay().await;
}

/// A delegated mandate spends its origin's limit as well and ends with it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_delegated_mandate_is_never_stronger_than_its_origin() {
    let shop = Arc::new(Shop::open("chain").await);
    shop.save(shop.mandate("origin", "chief", Some(50_000)))
        .await;
    for (id, principal) in [("a", "agent"), ("b", "clerk")] {
        shop.save(Mandate {
            delegated_from: Some("origin".into()),
            ..shop.mandate(id, principal, None)
        })
        .await;
    }
    let mut jobs = tokio::task::JoinSet::new();
    for principal in ["agent", "clerk", "chief"] {
        let shop = shop.clone();
        jobs.spawn(async move { shop.bind(principal, principal, 40_000, None).await.is_ok() });
    }
    let passed = jobs.join_all().await.into_iter().filter(|ok| *ok).count();
    assert_eq!(passed, 1);
    assert_eq!(shop.spent("origin").await, 40_000);
    shop.assert_replay().await;

    let chief = |change: fn(&mut Mandate)| {
        let mut origin = shop.mandate("origin", "chief", None);
        change(&mut origin);
        origin
    };
    for (broken, fits) in [
        (chief(|m| m.active = false), false),
        (chief(|m| m.expires_at_epoch_secs = Some(1)), false),
        (
            chief(|m| m.allowed_actions = BTreeSet::from(["request_quote".into()])),
            false,
        ),
        (chief(|_| ()), true),
    ] {
        shop.save(broken).await;
        let key = uuid::Uuid::new_v4().to_string();
        let effective = shop
            .store
            .effective_mandates(&shop.tenant, "agent")
            .await
            .unwrap();
        let offered = effective[0].active
            && (effective[0].allowed_actions.contains("*")
                || effective[0].allowed_actions.contains(VERB));
        assert_eq!(offered, fits);
        assert_eq!(shop.bind("agent", &key, 1, None).await.is_ok(), fits);
    }
    shop.save(Mandate {
        delegated_from: Some("nowhere".into()),
        ..shop.mandate("a", "agent", None)
    })
    .await;
    assert_eq!(code(shop.bind("agent", "x", 1, None).await), "unauthorized");
    // A circle has no origin that could permit anything.
    for (id, from) in [("a", "b"), ("b", "a")] {
        shop.save(Mandate {
            delegated_from: Some(from.into()),
            ..shop.mandate(id, if id == "a" { "agent" } else { "clerk" }, None)
        })
        .await;
    }
    assert_eq!(code(shop.bind("agent", "y", 1, None).await), "unauthorized");
}

/// One approval by another person lets exactly one action through, once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_approval_is_for_one_action_by_another_person_once() {
    let shop = Arc::new(Shop::open("approval").await);
    shop.save(Mandate {
        approval_threshold_minor: Some(10_000),
        ..shop.mandate("m", "agent", Some(90_000))
    })
    .await;
    shop.save(shop.mandate("m-chief", "chief", None)).await;
    shop.save(Mandate {
        delegated_from: Some("m".into()),
        ..shop.mandate("m-clerk", "clerk", None)
    })
    .await;
    shop.bind("agent", "small", 10_000, None).await.unwrap();

    let refused = shop.bind("agent", "big", 40_000, None).await.unwrap_err();
    let request = *refused.approval.expect("a refusal names what to approve");
    assert_eq!(refused.code, KernelError::APPROVAL_REQUIRED);
    assert_eq!(
        (request.verb.as_str(), request.subject.as_str()),
        (VERB, "quote:big")
    );
    assert_eq!(
        (request.amount_minor, request.unit.as_str()),
        (40_000, "EUR")
    );
    assert_eq!(request.state, "requested");
    let digest = request.approval_digest.as_str();
    // Asking again keeps one request; the refused action bound nothing.
    let again = shop.bind("agent", "big", 40_000, Some(digest)).await;
    assert_eq!(again.unwrap_err().approval.unwrap().approval_digest, digest);
    assert_eq!(shop.count("kernel_mandate_approvals").await, 1);
    assert_eq!(shop.spent("m").await, 10_000);

    let approve = |who: &'static str, digest: String| {
        let shop = shop.clone();
        async move { shop.approve(who, &digest, 60, "approve-big").await }
    };
    let open = |who: &'static str| {
        let shop = shop.clone();
        async move {
            let open = shop
                .store
                .open_approvals(&shop.tenant, who, true)
                .await
                .unwrap();
            open.iter().map(|o| o.can_approve).collect::<Vec<_>>()
        }
    };
    // Its holder, a mandate derived from the holder and a person without the right cannot approve.
    for who in ["agent", "clerk", "outsider"] {
        assert_eq!(code(approve(who, digest.into()).await), "unauthorized");
    }
    assert_eq!(code(approve("chief", "invented".into()).await), "not_found");
    assert_eq!(open("agent").await, [false]);
    assert_eq!(open("chief").await, [true]);
    assert!(open("clerk").await.is_empty() && open("outsider").await.is_empty());

    let granted = approve("chief", digest.into()).await.unwrap();
    assert_eq!(granted.approver_principal_id.as_deref(), Some("chief"));
    assert_eq!(open("chief").await, [false]);
    // The approval is for this amount and this subject only, and the action has to name it.
    for (key, amount, named) in [
        ("big", 40_001, Some(digest)),
        ("other", 40_000, Some(digest)),
        ("big", 40_000, None),
    ] {
        let missed = shop.bind("agent", key, amount, named).await;
        assert_eq!(code(missed), KernelError::APPROVAL_REQUIRED);
    }
    let mut jobs = tokio::task::JoinSet::new();
    for n in 0..6 {
        let (shop, digest) = (shop.clone(), digest.to_string());
        jobs.spawn(async move {
            // The same subject under another key is another action with the same digest.
            shop.store
                .begin_action(&shop.tenant, "agent", VERB)
                .await?
                .reserve(Binding {
                    subject: "quote:big",
                    amount_minor: 40_000,
                    unit: "EUR",
                    reference: &format!("use-{n}"),
                    approval_digest: Some(&digest),
                })
                .await?
                .commit()
                .await
        });
    }
    let used = jobs.join_all().await;
    let refused: Vec<KernelError> = used.into_iter().filter_map(Result::err).collect();
    assert_eq!(refused.len(), 5);
    assert!(refused.iter().all(|e| e.approval.is_some()));
    assert!(refused.iter().any(|e| e.message.contains("is used")));
    assert_eq!(shop.spent("m").await, 50_000);
    shop.assert_replay().await;
}

/// An approval ends with its time and with the right of the person who gave it.
#[tokio::test]
async fn an_approval_needs_its_time_and_its_approver() {
    let shop = Shop::open("expiry").await;
    shop.save(Mandate {
        approval_threshold_minor: Some(0),
        ..shop.mandate("m", "agent", None)
    })
    .await;
    shop.save(shop.mandate("m-chief", "chief", None)).await;
    let request = |key: &'static str| {
        let shop = &shop;
        async move {
            let refused = shop.bind("agent", key, 5, None).await.unwrap_err();
            refused.approval.unwrap().approval_digest
        }
    };
    let short = request("short").await;
    for secs in [0, -5, 8 * 24 * 3600] {
        let approval = shop.approve("chief", &short, secs, "short").await;
        assert_eq!(code(approval), "validation_error");
    }
    shop.approve("chief", &short, 1, "short").await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(1_300)).await;
    let late = shop.bind("agent", "short", 5, Some(&short)).await;
    assert_eq!(code(late), KernelError::APPROVAL_REQUIRED);

    let left = request("left").await;
    shop.approve("chief", &left, 60, "left").await.unwrap();
    shop.store
        .revoke_mandate(&shop.tenant, "m-chief")
        .await
        .unwrap();
    let orphaned = shop.bind("agent", "left", 5, Some(&left)).await;
    assert_eq!(code(orphaned), KernelError::APPROVAL_REQUIRED);
    shop.save(shop.mandate("m-chief", "chief", None)).await;
    shop.bind("agent", "left", 5, Some(&left)).await.unwrap();
    shop.assert_replay().await;
}

/// One approving command grants once. An approval whose approver lost the right passes to another person, still for one use.
#[tokio::test]
async fn an_approving_command_grants_once_and_another_person_may_take_over() {
    let shop = Shop::open("takeover").await;
    shop.save(Mandate {
        approval_threshold_minor: Some(0),
        ..shop.mandate("m", "agent", None)
    })
    .await;
    for (id, who) in [("m-chief", "chief"), ("m-clerk", "clerk")] {
        shop.save(shop.mandate(id, who, None)).await;
    }
    let act = async |reference: &str, digest: Option<&str>| {
        shop.store
            .begin_action(&shop.tenant, "agent", VERB)
            .await?
            .reserve(Binding {
                subject: "quote:q",
                amount_minor: 5,
                unit: "EUR",
                reference,
                approval_digest: digest,
            })
            .await?
            .commit()
            .await
    };
    let wanted = act("a", None).await.unwrap_err().approval.unwrap();
    let digest = wanted.approval_digest.as_str();
    shop.approve("chief", digest, 60, "k").await.unwrap();
    act("a", Some(digest)).await.unwrap();
    // The same action asks again; the repeated command answers with its used approval and grants nothing new.
    let asked = act("b", Some(digest)).await.unwrap_err().approval.unwrap();
    assert_eq!(asked.state, "requested");
    let repeated = shop.approve("chief", digest, 60, "k").await.unwrap();
    assert_eq!(repeated.approver_principal_id.as_deref(), Some("chief"));
    assert!(act("b", Some(digest)).await.is_err());
    let elsewhere = shop.approve("chief", "another", 60, "k").await;
    assert_eq!(code(elsewhere), "conflict");

    shop.approve("chief", digest, 60, "k2").await.unwrap();
    shop.store
        .revoke_mandate(&shop.tenant, "m-chief")
        .await
        .unwrap();
    let asked = act("b", Some(digest)).await.unwrap_err().approval.unwrap();
    assert_eq!(
        (asked.state.as_str(), asked.approver_principal_id),
        ("requested", None)
    );
    let open = async |who: &str| {
        shop.store
            .open_approvals(&shop.tenant, who, true)
            .await
            .unwrap()
    };
    assert!(open("clerk").await[0].can_approve);
    assert_eq!(open("agent").await[0].request.state, "requested");
    let taken = shop.approve("clerk", digest, 60, "k").await.unwrap();
    assert_eq!(taken.approver_principal_id.as_deref(), Some("clerk"));
    shop.save(shop.mandate("m-chief", "chief", None)).await;
    act("b", Some(digest)).await.unwrap();
    assert!(
        act("c", Some(digest)).await.is_err(),
        "both people approved one use"
    );
    shop.assert_replay().await;
}

/// Many requests of one mandate hide no request of another one.
#[tokio::test]
async fn every_mandate_shows_its_open_requests() {
    let shop = Shop::open("queue").await;
    for (id, who) in [("m", "agent"), ("m-clerk", "clerk")] {
        shop.save(Mandate {
            approval_threshold_minor: Some(0),
            ..shop.mandate(id, who, None)
        })
        .await;
    }
    shop.save(shop.mandate("m-chief", "chief", None)).await;
    let first = shop.bind("agent", "first", 5, None).await.unwrap_err();
    for n in 0..110 {
        let refused = shop.bind("clerk", &format!("n{n}"), 5, None).await;
        assert_eq!(code(refused), KernelError::APPROVAL_REQUIRED);
    }
    let digest = first.approval.unwrap().approval_digest;
    for who in ["chief", "clerk"] {
        let open = shop
            .store
            .open_approvals(&shop.tenant, who, true)
            .await
            .unwrap();
        let found = open.iter().find(|o| o.request.approval_digest == digest);
        assert!(found.is_some_and(|o| o.can_approve), "{who}");
    }
}

/// A shop operation counts for whoever holds a mandate, also a revoked one, and runs on the shop's permission for others.
#[tokio::test]
async fn a_shop_operation_stays_within_the_mandate_of_its_person() {
    let shop = Shop::open("operation").await;
    shop.save(shop.mandate("m", "agent", Some(50_000))).await;
    let close = async |who: &str, reference: &str, amount_minor: i64| {
        shop.store
            .begin_shop_action(&shop.tenant, who, "close_billing_period")
            .await?
            .reserve(Binding {
                subject: "period:a|p",
                amount_minor,
                unit: "EUR",
                reference,
                approval_digest: None,
            })
            .await?
            .commit()
            .await
    };
    close("agent", "a", 40_000).await.unwrap();
    assert_eq!(code(close("agent", "b", 40_000).await), "unauthorized");
    close("outsider", "c", 40_000).await.unwrap();
    assert_eq!(shop.spent("m").await, 40_000);
    assert_eq!(shop.count("kernel_mandate_spend").await, 1);
    shop.store.revoke_mandate(&shop.tenant, "m").await.unwrap();
    for amount in [0, 1] {
        assert_eq!(code(close("agent", "d", amount).await), "unauthorized");
    }
}

/// What a mandate bound cannot be changed or removed, and the replay names a sum that does not follow from it.
#[tokio::test]
async fn reservations_stay_and_explain_the_sum() {
    let shop = Shop::open("history").await;
    shop.save(shop.mandate("m", "agent", Some(50_000))).await;
    shop.bind("agent", "a", 40_000, None).await.unwrap();
    for change in [
        "UPDATE public.kernel_mandate_spend SET amount_minor = 1 WHERE tenant = $1",
        "DELETE FROM public.kernel_mandate_spend WHERE tenant = $1",
    ] {
        assert!(shop.sql(change).await.is_err(), "{change}");
    }
    shop.assert_replay().await;
    shop.sql("UPDATE public.kernel_mandates SET spent_minor = 0 WHERE tenant = $1")
        .await
        .unwrap();
    let report = shop.store.replay_tenant(&shop.tenant).await.unwrap();
    assert!(!report.matches);
    let found: Vec<_> = report
        .differences
        .iter()
        .map(|d| (d.entity_kind, d.field.as_deref()))
        .collect();
    assert_eq!(found, [(EntityKind::Mandate, Some("spent_minor"))]);
    shop.sql("UPDATE public.kernel_mandates SET spent_minor = 40000 WHERE tenant = $1")
        .await
        .unwrap();
    shop.assert_replay().await;
}

/// Whoever edits mandates widens neither their own nor one that theirs rests on; they may narrow both, and widen the
/// mandate of somebody else.
#[tokio::test]
async fn nobody_widens_their_own_mandate() {
    let shop = Shop::open("editor").await;
    shop.save(shop.mandate("m-chief", "chief", Some(50_000)))
        .await;
    let own = Mandate {
        delegated_from: Some("m-chief".into()),
        approval_threshold_minor: Some(100),
        ..shop.mandate("m-agent", "agent", Some(20_000))
    };
    shop.save(own.clone()).await;
    let ceiling = |of: &Mandate, minor: i64| Mandate {
        budget_ceiling_minor: Some(minor),
        ..of.clone()
    };
    let revision = shop.standings("agent").await["m-agent"].mandate.revision;
    for next in [
        ceiling(&own, 20_001),
        Mandate {
            approval_threshold_minor: None,
            ..own.clone()
        },
        Mandate {
            delegated_from: None,
            ..own.clone()
        },
    ] {
        let refused = shop.save_as("agent", revision, next).await;
        assert_eq!(code(refused), "unauthorized");
    }
    let origin = shop.mandate("m-chief", "chief", Some(50_000));
    let refused = shop.save_as("agent", 1, ceiling(&origin, 60_000)).await;
    assert_eq!(code(refused), "unauthorized");
    let second = shop
        .save_as("agent", 0, shop.mandate("m-second", "agent", Some(1)))
        .await;
    assert_eq!(code(second), "unauthorized");
    assert!(!shop.standings("agent").await.contains_key("m-second"));

    // A lower limit is saved, and the way back is closed, also after a revocation.
    let narrowed = shop
        .save_as("agent", revision, ceiling(&own, 10_000))
        .await
        .unwrap();
    assert_eq!(narrowed, revision + 1);
    let back = shop.save_as("agent", narrowed, own.clone()).await;
    assert_eq!(code(back), "unauthorized");
    let ended = Mandate {
        active: false,
        ..ceiling(&own, 10_000)
    };
    let ended_at = shop.save_as("agent", narrowed, ended).await.unwrap();
    let revived = shop.save_as("agent", ended_at, ceiling(&own, 10_000)).await;
    assert_eq!(code(revived), "unauthorized");

    // Another person decides about it, and the agent about mandates that do not concern them.
    shop.save_as("clerk", ended_at, ceiling(&own, 30_000))
        .await
        .unwrap();
    let other = shop.mandate("m-clerk", "clerk", Some(10));
    shop.save_as("agent", 0, other.clone()).await.unwrap();
    shop.save_as("agent", 1, ceiling(&other, 90_000))
        .await
        .unwrap();
    shop.assert_replay().await;
}

/// The origin a mandate waits for is not created by the person whose mandate it would revive, and origins form no circle.
#[tokio::test]
async fn an_origin_exists_and_rests_on_nothing_below_it() {
    let shop = Shop::open("origin").await;
    let waiting = Mandate {
        delegated_from: Some("m-missing".into()),
        ..shop.mandate("m-agent", "agent", None)
    };
    shop.save(waiting).await;
    assert_eq!(
        shop.standings("agent").await["m-agent"].ended.as_deref(),
        Some("origin")
    );
    let missing = shop.mandate("m-missing", "chief", None);
    let refused = shop.save_as("agent", 0, missing.clone()).await;
    assert_eq!(code(refused), "unauthorized");
    shop.save_as("chief", 0, missing.clone()).await.unwrap_err();
    shop.save_as("clerk", 0, missing.clone()).await.unwrap();
    assert_eq!(shop.standings("agent").await["m-agent"].ended, None);

    let from = |origin: &str| Mandate {
        delegated_from: Some(origin.into()),
        ..missing.clone()
    };
    for origin in ["m-agent", "m-missing", "m-unknown"] {
        let refused = shop.save_as("clerk", 1, from(origin)).await;
        assert_eq!(code(refused), "validation_error", "{origin}");
    }
}

/// Of two people who read the same mandate, the second one to save is told that it changed.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_change_names_the_revision_it_was_made_from() {
    let shop = Shop::open("revision").await;
    shop.save(shop.mandate("m", "agent", Some(50_000))).await;
    let next = |minor| shop.mandate("m", "agent", Some(minor));
    let (first, second) = tokio::join!(
        shop.save_as("clerk", 1, next(60_000)),
        shop.save_as("chief", 1, next(70_000))
    );
    assert_eq!([&first, &second].iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(code(if first.is_ok() { second } else { first }), "conflict");
    let taken = shop.save_as("clerk", 0, next(1)).await;
    assert_eq!(code(taken), "conflict", "an id in use is no new mandate");
}

/// A mandate shows why it ended, what is left under every origin, who can approve and what it was used for.
#[tokio::test]
async fn a_mandate_shows_how_it_stands_and_what_it_bound() {
    let shop = Shop::open("standing").await;
    shop.save(shop.mandate("m-chief", "chief", Some(50_000)))
        .await;
    let agent = Mandate {
        delegated_from: Some("m-chief".into()),
        approval_threshold_minor: Some(20_000),
        ..shop.mandate("m", "agent", Some(45_000))
    };
    shop.save(agent.clone()).await;
    shop.save(Mandate {
        allowed_actions: BTreeSet::from([VERB.into()]),
        ..shop.mandate("m-clerk", "clerk", None)
    })
    .await;
    shop.bind("chief", "own", 15_000, None).await.unwrap();
    shop.bind("agent", "small", 20_000, None).await.unwrap();
    let above = shop.bind("agent", "above", 25_000, None).await.unwrap_err();
    assert_eq!(above.code, "unauthorized", "the chief has 15,000 left");

    let standing = shop.standings("agent").await;
    let mine = &standing["m"];
    assert_eq!(
        (mine.left_minor, mine.approval_above_minor, mine.own),
        (Some(15_000), Some(20_000), true)
    );
    // The clerk may bind money but not approve; the chief may, and is not on the agent's side of a small amount.
    assert_eq!(mine.approvers, ["chief"]);
    assert!(standing["m-chief"].own, "it widens the agent's rights");
    assert!(!standing["m-clerk"].own);
    assert_eq!(standing["m-clerk"].left_minor, None);

    shop.save(shop.mandate("m-chief", "chief", Some(90_000)))
        .await;
    let refused = shop.bind("agent", "above", 25_000, None).await.unwrap_err();
    let digest = refused.approval.unwrap().approval_digest;
    shop.approve("chief", &digest, 60, "ok").await.unwrap();
    shop.bind("agent", "above", 25_000, Some(&digest))
        .await
        .unwrap();
    let newest = shop
        .store
        .mandate_uses(&shop.tenant, "m-chief", None, 2)
        .await
        .unwrap();
    let seen: Vec<_> = newest
        .iter()
        .map(|one| (one.amount_minor, one.under_mandate_id.as_deref()))
        .collect();
    assert_eq!(seen, [(25_000, Some("m")), (20_000, Some("m"))]);
    assert_eq!(newest[0].approver_principal_id.as_deref(), Some("chief"));
    let rest = shop
        .store
        .mandate_uses(&shop.tenant, "m-chief", Some(&newest[1].id), 2)
        .await
        .unwrap();
    assert_eq!(rest.len(), 1);
    assert_eq!(
        (rest[0].amount_minor, rest[0].subject.as_str()),
        (15_000, "quote:own")
    );

    shop.sql(
        "UPDATE public.kernel_principals SET active = false WHERE tenant = $1 AND id = 'clerk'",
    )
    .await
    .unwrap();
    shop.save(Mandate {
        expires_at_epoch_secs: Some(1),
        ..shop.mandate("m-chief", "chief", Some(90_000))
    })
    .await;
    let ended = shop.standings("chief").await;
    let why = |id: &str| ended[id].ended.clone().unwrap();
    assert_eq!(
        (why("m-chief"), why("m"), why("m-clerk")),
        ("expired".into(), "origin".into(), "holder".into())
    );
    assert!(ended["m"].approvers.is_empty());
    shop.store.revoke_mandate(&shop.tenant, "m").await.unwrap();
    assert_eq!(
        shop.standings("chief").await["m"].ended.as_deref(),
        Some("revoked")
    );
}

/// Counts a purchase of `order` against the mandate `m` in a transaction of its own.
async fn buy(
    shop: &Shop,
    order: &str,
    amount_minor: i64,
    approved: bool,
) -> Result<(), KernelError> {
    let mut tx = shop.store.pool().begin().await.unwrap();
    let purchase = CountedPurchase {
        order,
        reference: &format!("purchase-{order}"),
        amount_minor,
        unit: "EUR",
        approved,
    };
    PgKernelStore::count_purchase_in_conn(&mut tx, &shop.tenant, "m", purchase).await?;
    tx.commit().await.unwrap();
    Ok(())
}

/// Gives back what `order` counted, and answers how many counts that were.
async fn give_back(shop: &Shop, order: &str) -> usize {
    let mut tx = shop.store.pool().begin().await.unwrap();
    let returned = PgKernelStore::return_purchases_in_conn(&mut tx, &shop.tenant, order, &[])
        .await
        .unwrap();
    tx.commit().await.unwrap();
    returned
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_limit_per_period_counts_purchases_and_gives_them_back_once() {
    let shop = Shop::open("period").await;
    let monthly = Mandate {
        action_ceiling_minor: Some(6_000),
        budget_period: Some("month".into()),
        allowed_actions: BTreeSet::from(["place_order".into(), "exceed_limit".into()]),
        ..shop.mandate("m", "agent", Some(10_000))
    };
    shop.save(monthly.clone()).await;

    // The second purchase waits for the first and then finds the limit used.
    let mut held = shop.store.pool().begin().await.unwrap();
    let open = CountedPurchase {
        order: "a",
        reference: "purchase-a",
        amount_minor: 6_000,
        unit: "EUR",
        approved: false,
    };
    PgKernelStore::count_purchase_in_conn(&mut held, &shop.tenant, "m", open)
        .await
        .unwrap();
    let (second, ()) = tokio::join!(buy(&shop, "b", 6_000, false), async {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        held.commit().await.unwrap();
    });
    assert_eq!(second.unwrap_err().code, "unauthorized");
    let (placed, refused) = ("a", "b");
    buy(&shop, placed, 6_000, false).await.unwrap();
    assert_eq!(
        shop.spent("m").await,
        6_000,
        "the same purchase counts once"
    );
    assert_eq!(
        buy(&shop, placed, 5_999, false).await.unwrap_err().code,
        "conflict"
    );
    let above = buy(&shop, "above", 6_001, false).await.unwrap_err();
    assert!(above.message.contains("in one action"), "{}", above.message);

    // Two ends of the same order at once give back one amount, and it is free again.
    let (one, other) = tokio::join!(give_back(&shop, placed), give_back(&shop, placed));
    assert_eq!((one + other, give_back(&shop, placed).await), (1, 0));
    assert_eq!(shop.spent("m").await, 0);
    buy(&shop, refused, 6_000, false).await.unwrap();

    // Only an approval passes the ceilings, and only where the mandate lets it.
    buy(&shop, "approved", 7_000, true).await.unwrap();
    assert_eq!(shop.spent("m").await, 13_000);
    shop.save(Mandate {
        allowed_actions: BTreeSet::from(["place_order".into()]),
        approval_threshold_minor: Some(100),
        budget_ceiling_minor: Some(20_000),
        ..monthly.clone()
    })
    .await;
    let unapproved = buy(&shop, "small", 101, false).await.unwrap_err();
    assert!(
        unapproved.message.contains("approval"),
        "{}",
        unapproved.message
    );
    buy(&shop, "small", 101, true).await.unwrap();
    assert!(buy(&shop, "large", 6_001, true).await.is_err());
    let stored: i64 = sqlx::query_scalar(
        "SELECT spent_minor FROM public.kernel_mandates WHERE tenant=$1 AND id='m'",
    )
    .bind(&shop.tenant)
    .fetch_one(shop.store.pool())
    .await
    .unwrap();
    assert_eq!(stored, 0, "a mandate with a period keeps no second sum");
    shop.assert_replay().await;

    shop.store.revoke_mandate(&shop.tenant, "m").await.unwrap();
    assert!(
        buy(&shop, "late", 1, true)
            .await
            .unwrap_err()
            .message
            .contains("revoked")
    );
    assert_eq!(
        give_back(&shop, "small").await,
        1,
        "an ended limit still gives back"
    );
    shop.assert_replay().await;
}

#[tokio::test]
async fn the_limit_of_a_link_or_a_unit_is_changed_only_by_its_owner() {
    let shop = Shop::open("owned").await;
    for id in [agent_link_limit("l"), company_unit_limit("u")] {
        let taken = shop.mandate(&id, "agent", None);
        assert_eq!(
            shop.store.upsert_mandate(&taken).await.unwrap_err().code,
            "conflict"
        );
        assert_eq!(
            shop.store
                .revoke_mandate(&shop.tenant, &id)
                .await
                .unwrap_err()
                .code,
            "conflict"
        );
        for (name, party) in [(id.as_str(), "somebody"), ("somebody", id.as_str())] {
            let principal = Principal {
                tenant: shop.tenant.clone(),
                id: name.into(),
                party_ref: party.into(),
                display_kind: "external".into(),
                active: true,
                revision: 1,
            };
            assert_eq!(
                shop.store
                    .upsert_principal(&principal)
                    .await
                    .unwrap_err()
                    .code,
                "conflict",
                "'{name}' for '{party}'"
            );
        }
    }
    let wrong = Mandate {
        budget_period: Some("fortnight".into()),
        ..shop.mandate("m", "agent", Some(1))
    };
    assert_eq!(
        shop.store.upsert_mandate(&wrong).await.unwrap_err().code,
        "validation_error"
    );
}

/// The standalone server counts in the same transaction on both of its routes, and names what needs approval.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_standalone_server_reserves_with_the_action() {
    let shop = Shop::open("standalone").await;
    shop.quote(40_000, &["q1", "q2"]).await;
    let limited = shop.mandate("m", "agent", Some(50_000));
    shop.save(limited.clone()).await;
    let address = shop.serve().await;
    let scope = json!({ "tenant": shop.tenant, "principalId": "agent", "role": "operator" });
    let typed = |quote: &str, approval: Option<&str>| {
        json!({
            "scope": scope, "idempotencyKey": format!("commit-{quote}"),
            "verb": { "verb": "commit_agreement", "params": { "quote_id": quote, "approval_digest": approval } },
        })
    };
    let named = json!({
        "scope": scope, "idempotencyKey": "commit-q2", "verb": "commit_agreement", "args": { "quoteId": "q2" },
    });

    let (first, second) = tokio::join!(
        post(address, "/kernel/execute", typed("q1", None)),
        post(address, "/api/v1/kernel/eis/execute", named),
    );
    let mut statuses = [first.0, second.0];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 403], "{first:?} {second:?}");
    assert_eq!(shop.spent("m").await, 40_000);
    assert_eq!(shop.count("kernel_agreements").await, 1);

    let (passed, refused) = if first.0 == 200 {
        ("q1", "q2")
    } else {
        ("q2", "q1")
    };
    let (status, repeated) = post(address, "/kernel/execute", typed(passed, None)).await;
    assert_eq!(status, 200, "{repeated}");
    assert_eq!(shop.count("kernel_mandate_spend").await, 1);

    // With more to spend, the second action needs another person above 10,000.
    shop.save(Mandate {
        approval_threshold_minor: Some(10_000),
        budget_ceiling_minor: Some(90_000),
        ..limited
    })
    .await;
    shop.save(shop.mandate("mc", "chief", None)).await;
    let (status, named) = post(address, "/kernel/execute", typed(refused, None)).await;
    let wanted = &named["approval"];
    assert_eq!(
        (status, &wanted["amountMinor"], &wanted["unit"]),
        (403, &json!(40_000), &json!("EUR")),
        "{named}"
    );
    let digest = wanted["approvalDigest"].as_str().unwrap();
    shop.approve("chief", digest, 600, "approve").await.unwrap();
    let (status, body) = post(address, "/kernel/execute", typed(refused, Some(digest))).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(shop.spent("m").await, 80_000);
    shop.assert_replay().await;
}
