//! The order kernel port on a real database under forced row security: orders from other channels, evidence by obligation type and money events, each inside the caller's transaction.
//!
//! Run by the registered `store_isolation` suite, which provisions the restricted login behind `STORE_ISOLATION_RUNTIME_URL`.
use super::KernelOrderAdapter;
use serde_json::{Value, json};
use sqlx::PgConnection;
use sqlx::postgres::PgPoolOptions;
use std::collections::BTreeMap;
use veyndo_core::Result;
use veyndo_kernel::effects::AttestationMode;
use veyndo_kernel::store::PgKernelStore;
use veyndo_orders::domain::kernel_ledger::OrderLedgerEvent;
use veyndo_orders::domain::kernel_steps::{
    BILL_USAGE, CAPTURE_PAYMENT, CONFIRM_DELIVERY, RECEIVE_RETURN, REFUND_RETURN, SHIP_PARCEL,
};
use veyndo_orders::ports::{
    OrderAttestation, OrderFact, OrderKernel, OrderPosted, OrderPosting, OrderRecord,
};
use veyndo_orders::store::placement::{NewOrder, insert_order};
use veyndo_runtime::scoped_pool::ScopedPool;
use veyndo_runtime::tenant_scope::{Scope, scoped};

const PORT: KernelOrderAdapter = KernelOrderAdapter;

#[derive(Clone)]
struct Shop {
    pool: ScopedPool,
    tenant: String,
}

impl Shop {
    async fn open(name: &str) -> Self {
        let url = std::env::var("STORE_ISOLATION_RUNTIME_URL")
            .expect("STORE_ISOLATION_RUNTIME_URL is set by scripts/store_isolation.py");
        let raw = PgPoolOptions::new()
            .max_connections(8)
            .connect(&url)
            .await
            .expect("runtime login");
        let shop = Self {
            pool: ScopedPool::new(raw, true),
            tenant: format!("port-{name}-{}", uuid::Uuid::new_v4().simple()),
        };
        // What happens to an agreement is announced to the shop, so there has to be one.
        scoped(Scope::System, async {
            let mut tx = shop.pool.begin().await.expect("system transaction");
            let created =
                veyndo_core::store::provisioning::create(&mut tx, &shop.tenant, "Port shop").await;
            assert!(created.expect("shop"), "the shop is new");
            tx.commit().await.expect("commit");
        })
        .await;
        shop
    }

    fn neighbour(&self) -> Self {
        Self {
            pool: self.pool.clone(),
            tenant: format!("{}-other", self.tenant),
        }
    }

    /// One transaction of the caller. The port opens none of its own, so `commit` decides about all of it.
    async fn within<T>(
        &self,
        commit: bool,
        work: impl AsyncFnOnce(&mut PgConnection, &str) -> T,
    ) -> T {
        scoped(Scope::Tenant(self.tenant.clone()), async {
            let mut tx = self.pool.begin().await.expect("scoped transaction");
            let out = work(&mut tx, &self.tenant).await;
            if commit {
                tx.commit().await.expect("commit");
            }
            out
        })
        .await
    }

    async fn ensure(&self, order: &Value) -> (String, bool) {
        self.within(true, async |c: &mut PgConnection, t: &str| {
            let ensured = PORT.ensure_agreement(c, t, order).await.unwrap();
            (ensured.agreement.id, ensured.created)
        })
        .await
    }

    async fn attest(&self, order: &str, fact: OrderFact<'_>) -> Result<Option<OrderAttestation>> {
        self.within(true, async |c: &mut PgConnection, t: &str| {
            PORT.attest(c, t, order, fact).await
        })
        .await
    }

    async fn post(
        &self,
        order: &str,
        event: OrderLedgerEvent<'_>,
        key: &str,
    ) -> Result<OrderPosted> {
        let posting = OrderPosting {
            event,
            currency: "EUR",
            key,
        };
        self.within(true, async |c: &mut PgConnection, t: &str| {
            PORT.post_ledger(c, t, order, posting).await
        })
        .await
    }

    async fn state(&self, order: &str) -> State {
        let found = self
            .within(false, async |c: &mut PgConnection, t: &str| {
                PORT.rebuild_order_projection(c, t, order).await.unwrap()
            })
            .await;
        let Some(found) = found else {
            return State::default();
        };
        State {
            model: found.agreement.model_lock_id,
            obligations: found
                .obligations
                .into_iter()
                .map(|(_, node)| (node.node_key, node.state.as_str().to_string()))
                .collect(),
            balances: found
                .ledger_accounts
                .into_iter()
                .filter(|account| account.balance_minor != 0)
                .map(|account| (account.account_kind, account.balance_minor))
                .collect(),
            attestations: found.attestations.len(),
            agreed: serde_json::to_value(found.agreed).unwrap(),
        }
    }

    async fn replay_matches(&self) {
        let report = self
            .within(false, async |c: &mut PgConnection, t: &str| {
                PgKernelStore::replay_in_conn(c, t, None).await.unwrap()
            })
            .await;
        assert!(report.events > 0);
        assert!(report.matches, "{:?}", report.differences);
    }
}

#[derive(Debug, Default)]
struct State {
    model: String,
    obligations: BTreeMap<String, String>,
    balances: BTreeMap<String, i64>,
    attestations: usize,
    agreed: Value,
}

impl State {
    fn keys(&self, state: &str) -> Vec<&str> {
        self.obligations
            .iter()
            .filter(|(_, is)| *is == state)
            .map(|(key, _)| key.as_str())
            .collect()
    }

    fn balances<const N: usize>(&self, expected: [(&str, i64); N]) {
        let expected: BTreeMap<String, i64> =
            expected.map(|(kind, minor)| (kind.into(), minor)).into();
        assert_eq!(self.balances, expected);
    }
}

fn document(id: &str, state: &str, payment: Value) -> Value {
    json!({
        "id": id, "state": state, "channel": "marketplace", "payment": payment,
        "money": {"minor": 1000, "currency": {"code": "EUR", "scale": 2}},
        "orderCustomer": {"customerId": "customer-1"},
        "cart": {"id": "cart-1", "lineItems": [{"id": "line-1"}]},
    })
}

fn fact<'a>(
    obligation: &'a str,
    mode: AttestationMode,
    event: &'a str,
    key: &'a str,
) -> OrderFact<'a> {
    OrderFact {
        obligation,
        record: None,
        mode,
        event,
        evidence: json!({"key": key}),
        key,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs the database of the store_isolation suite"]
async fn an_order_of_another_channel_gets_one_agreement_in_the_callers_transaction() {
    let shop = Shop::open("ensure").await;
    let order = document(
        "external",
        "placed",
        json!({"state": "captured", "externallyPaid": true}),
    );
    let undone = shop
        .within(false, async |c: &mut PgConnection, t: &str| {
            PORT.ensure_agreement(c, t, &order).await.unwrap().created
        })
        .await;
    assert!(undone);
    assert_eq!(
        shop.state("external").await.obligations.len(),
        0,
        "a rollback leaves nothing"
    );

    let mut jobs = tokio::task::JoinSet::new();
    for _ in 0..6 {
        let (shop, order) = (shop.clone(), order.clone());
        jobs.spawn(async move { shop.ensure(&order).await });
    }
    let calls = jobs.join_all().await;
    assert_eq!(
        calls.iter().filter(|(_, created)| *created).count(),
        1,
        "{calls:?}"
    );
    assert!(calls.iter().all(|(id, _)| *id == calls[0].0));

    let state = shop.state("external").await;
    assert_eq!(state.model, "dtc-retail@1.0.0");
    assert_eq!(
        state.keys("satisfied"),
        ["allocate_stock", "book_receivable", "capture_payment"]
    );
    assert_eq!(state.keys("ready"), ["ship_parcel"]);
    assert_eq!(state.attestations, 3);
    state.balances([("cash", 1000), ("revenue", -1000)]);
    let versions = state.agreed["terms"].as_array().unwrap();
    assert_eq!(versions.len(), 1, "{:?}", state.agreed);
    let terms = &versions[0]["terms"];
    assert_eq!(terms["model"]["id"], "dtc-retail");
    assert_eq!(terms["model"]["version"], "1.0.0");
    assert_eq!(terms["model"]["digest"].as_str().unwrap().len(), 64);
    assert_eq!(terms["priceRule"]["portId"], "veyndo.order.valuation");
    assert_eq!(terms["priceRule"]["digest"].as_str().unwrap().len(), 64);
    assert_eq!(terms["currency"], json!({"code": "EUR", "minorDigits": 2}));
    assert_eq!(terms["positions"][0]["amount"]["totalMinor"], 1000);
    // The payment was due before this order was recorded, and the order promises no delivery date.
    assert_eq!(state.agreed["dueDates"], json!({}));
    assert_eq!(
        shop.neighbour().state("external").await.obligations.len(),
        0
    );

    let mut dated = document("dated", "placed", json!({"state": "captured"}));
    dated["deliveries"] =
        json!([{"deliveryDate": {"earliest": "2027-01-04", "latest": "2027-01-06"}}]);
    shop.ensure(&dated).await;
    // The last second of 6 January 2027.
    assert_eq!(
        shop.state("dated").await.agreed["dueDates"],
        json!({"ship_parcel": 1_799_279_999, "attest_delivery": 1_799_279_999})
    );

    let cancelled = document(
        "cancelled",
        "cancelled",
        json!({"state": "partially_refunded", "capturedMinor": 1000, "refundedMinor": 400}),
    );
    shop.ensure(&cancelled).await;
    let state = shop.state("cancelled").await;
    assert!(
        state.keys("ready").is_empty() && state.keys("pending").is_empty(),
        "{state:?}"
    );
    // The buyer still gets 600 back.
    state.balances([("cash", 600), ("receivable", -600)]);

    let missing_price = json!({"id": "no-price", "state": "placed"});
    let refused = shop
        .within(false, async |c: &mut PgConnection, t: &str| {
            PORT.ensure_agreement(c, t, &missing_price).await
        })
        .await;
    assert!(refused.is_err());
    shop.replay_matches().await;
}

#[tokio::test]
#[ignore = "needs the database of the store_isolation suite"]
async fn an_imported_order_opens_settled_with_every_line() {
    let shop = Shop::open("history").await;
    let line = |id: &str, kind: &str| {
        json!({
            "id": format!("old:{id}"), "orderId": "old", "lineId": id, "quantity": 1,
            "fulfilledQuantity": 0, "state": "pending", "fulfilment": {"kind": kind},
            "subject": {"tenant": shop.tenant, "source": "inventory", "resourceType": "gear", "id": id, "version": "1"},
        })
    };
    let mut order = document("old", "historical", json!({"state": "captured"}));
    order["obligations"] = json!([
        line("gear-1", "rental_handover"),
        line("gear-2", "rental_handover"),
        line("goods", "shipment"),
    ]);
    shop.ensure(&order).await;
    let state = shop.state("old").await;
    assert_eq!(state.obligations.len(), 15, "{state:?}");
    assert_eq!(state.keys("satisfied").len(), 15, "{state:?}");
    assert_eq!(state.attestations, 15);
    state.balances([("opening", 1000), ("revenue", -1000)]);
    shop.replay_matches().await;
}

#[tokio::test]
#[ignore = "needs the database of the store_isolation suite"]
async fn a_fact_names_its_obligation_by_type_and_happens_once() {
    use AttestationMode::{Evidence, Settle, SettleWhenReady};
    let shop = Shop::open("facts").await;
    let paid = document("goods", "placed", json!({"state": "captured"}));
    let early = shop
        .attest("goods", fact(SHIP_PARCEL, Settle, "parcel.shipped", "p1"))
        .await;
    assert_eq!(
        early.unwrap_err().0.as_u16(),
        409,
        "an order without an agreement is refused"
    );
    shop.ensure(&paid).await;

    let blocked = shop
        .attest(
            "goods",
            fact(CONFIRM_DELIVERY, Settle, "parcel.delivered", "d0"),
        )
        .await;
    assert_eq!(
        blocked.unwrap_err().0.as_u16(),
        409,
        "nothing is delivered before it is shipped"
    );
    let shipped = shop
        .attest("goods", fact(SHIP_PARCEL, Settle, "parcel.shipped", "p1"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (
            shipped.node_key.as_str(),
            shipped.created,
            shipped.open_obligations
        ),
        ("ship_parcel", true, 1)
    );
    let again = shop
        .attest("goods", fact(SHIP_PARCEL, Settle, "parcel.shipped", "p1"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (again.attestation_id, again.created),
        (shipped.attestation_id, false)
    );
    let other = shop
        .attest("goods", fact(SHIP_PARCEL, Settle, "parcel.lost", "p1"))
        .await;
    assert_eq!(other.unwrap_err().0.as_u16(), 409, "a key names one fact");
    // A second parcel of a shipped order is evidence, not a second settlement.
    let second = shop
        .attest("goods", fact(SHIP_PARCEL, Settle, "parcel.shipped", "p2"))
        .await
        .unwrap()
        .unwrap();
    assert!(second.created && second.open_obligations == 1);
    let unknown = shop
        .attest(
            "goods",
            fact(BILL_USAGE, Evidence, "usage.period_billed", "u1"),
        )
        .await;
    assert!(unknown.unwrap().is_none(), "goods have no usage to bill");
    let foreign = shop
        .neighbour()
        .attest("goods", fact(SHIP_PARCEL, Evidence, "parcel.shipped", "p3"))
        .await;
    assert_eq!(
        foreign.unwrap_err().0.as_u16(),
        409,
        "another shop has no such order"
    );

    let returned = |obligation, event, key| OrderFact {
        record: Some(OrderRecord {
            id: "return-1",
            line: None,
            may_add: true,
        }),
        ..fact(obligation, Settle, event, key)
    };
    let received = shop
        .attest(
            "goods",
            returned(RECEIVE_RETURN, "return.received", "r1:received"),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(received.node_key, "return_1_receive");
    let refunded = shop
        .attest(
            "goods",
            returned(REFUND_RETURN, "return.refunded", "r1:refunded"),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(refunded.node_key, "return_1_refund");
    // Payment arrived twice: the second fact keeps its evidence and changes nothing.
    let paid_again = shop
        .attest(
            "goods",
            fact(CAPTURE_PAYMENT, SettleWhenReady, "payment.captured", "c2"),
        )
        .await
        .unwrap()
        .unwrap();
    assert!(paid_again.created && paid_again.open_obligations == 1);

    let cancelled = shop
        .within(true, async |c: &mut PgConnection, t: &str| {
            let first = PORT
                .cancel_open_obligations(&mut *c, t, "goods", "stop")
                .await
                .unwrap();
            (
                first,
                PORT.cancel_open_obligations(c, t, "goods", "stop")
                    .await
                    .unwrap(),
            )
        })
        .await;
    assert_eq!(cancelled, (1, 0));
    let late = shop
        .attest(
            "goods",
            fact(CONFIRM_DELIVERY, Settle, "parcel.delivered", "d1"),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        late.state.as_str(),
        "cancelled",
        "a late delivery is documented, not settled"
    );
    shop.replay_matches().await;
}

#[tokio::test]
#[ignore = "needs the database of the store_isolation suite"]
async fn money_events_post_once_and_roll_back_with_their_caller() {
    use OrderLedgerEvent::{
        Cancelled, Captured, DisputeLost, DisputeOpened, DisputeWon, Refunded, Voided,
    };
    let shop = Shop::open("money").await;
    shop.ensure(&document("paid", "placed", json!({"state": "pending"})))
        .await;
    shop.state("paid")
        .await
        .balances([("receivable", 1000), ("revenue", -1000)]);

    let undone = shop
        .within(false, async |c: &mut PgConnection, t: &str| {
            let posting = OrderPosting {
                event: Captured { amount_minor: 1000 },
                currency: "EUR",
                key: "receipt-0",
            };
            PORT.post_ledger(&mut *c, t, "paid", posting).await.unwrap();
            PORT.attest(
                c,
                t,
                "paid",
                fact(
                    CAPTURE_PAYMENT,
                    AttestationMode::Settle,
                    "payment.captured",
                    "receipt-0",
                ),
            )
            .await
            .unwrap()
            .unwrap()
        })
        .await;
    assert_eq!(undone.node_key, "capture_payment");
    let state = shop.state("paid").await;
    state.balances([("receivable", 1000), ("revenue", -1000)]);
    assert_eq!(
        state.keys("ready"),
        ["capture_payment"],
        "evidence and money roll back together"
    );
    assert_eq!(state.attestations, 2);

    let captured = shop
        .post("paid", Captured { amount_minor: 1000 }, "receipt-1")
        .await
        .unwrap();
    assert!(captured.created && captured.open_receivable_minor == 0);
    let again = shop
        .post("paid", Captured { amount_minor: 1000 }, "receipt-1")
        .await
        .unwrap();
    assert_eq!(
        (again.ledger_transaction_id, again.created),
        (captured.ledger_transaction_id, false)
    );
    let other = shop
        .post("paid", Captured { amount_minor: 900 }, "receipt-1")
        .await;
    assert_eq!(other.unwrap_err().0.as_u16(), 409, "a key names one amount");
    shop.post("paid", Voided { amount_minor: 1000 }, "receipt-1")
        .await
        .unwrap();
    shop.state("paid")
        .await
        .balances([("receivable", 1000), ("revenue", -1000)]);
    shop.post("paid", Captured { amount_minor: 1000 }, "receipt-2")
        .await
        .unwrap();
    shop.post("paid", Refunded { amount_minor: 300 }, "refund-1")
        .await
        .unwrap();
    shop.post("paid", DisputeOpened { amount_minor: 200 }, "case-1")
        .await
        .unwrap();
    shop.post("paid", DisputeWon { amount_minor: 200 }, "case-1")
        .await
        .unwrap();
    shop.post("paid", DisputeOpened { amount_minor: 100 }, "case-2")
        .await
        .unwrap();
    shop.post("paid", DisputeLost { amount_minor: 100 }, "case-2")
        .await
        .unwrap();
    shop.state("paid").await.balances([
        ("cash", 600),
        ("dispute_losses", 100),
        ("refunds", 300),
        ("revenue", -1000),
    ]);
    let nothing = shop.post("paid", Cancelled, "stop").await.unwrap();
    assert!(
        nothing.ledger_transaction_id.is_none(),
        "a paid order owes nothing to reverse"
    );

    shop.ensure(&document("open", "placed", json!({"state": "pending"})))
        .await;
    let reversed = shop.post("open", Cancelled, "stop").await.unwrap();
    assert_eq!(
        (reversed.amount_minor, reversed.open_receivable_minor),
        (1000, 0)
    );
    let reverses = shop
        .within(false, async |c: &mut PgConnection, t: &str| {
            let id = reversed.ledger_transaction_id.as_deref().unwrap();
            PgKernelStore::ledger_transaction_in_conn(c, t, id)
                .await
                .unwrap()
                .reversals_tx_id
        })
        .await;
    assert_eq!(reverses.as_deref(), Some("ltx:checkout:open"));
    shop.state("open").await.balances([]);
    let foreign = shop.neighbour().post("open", Cancelled, "stop").await;
    assert_eq!(foreign.unwrap_err().0.as_u16(), 409);
    shop.replay_matches().await;
}

#[tokio::test]
#[ignore = "needs the database of the store_isolation suite"]
async fn a_change_first_brings_the_agreement_up_to_the_stored_order() {
    let shop = Shop::open("catch-up").await;
    shop.ensure(&document("old", "placed", json!({"state": "pending"})))
        .await;
    let payment =
        json!({"state": "partially_refunded", "capturedMinor": 1000, "refundedMinor": 400});
    let mut order = document("old", "in_progress", payment);
    order["deliveries"] = json!([{"id": "parcel-1", "state": "shipped"}]);
    for _ in 0..2 {
        let (_, created) = shop.ensure(&order).await;
        assert!(!created);
        let state = shop.state("old").await;
        assert_eq!(state.keys("ready"), ["attest_delivery"], "{state:?}");
        state.balances([("cash", 600), ("refunds", 400), ("revenue", -1000)]);
    }
    let booked = shop
        .within(false, async |c: &mut PgConnection, t: &str| {
            PORT.booked_money(c, t, "old").await.unwrap()
        })
        .await;
    let booked: Vec<(&str, i64)> = booked
        .iter()
        .map(|money| (money.event.as_str(), money.amount_minor))
        .collect();
    assert_eq!(booked, [("capture", 1000), ("refund", 400)]);

    order["state"] = json!("cancelled");
    shop.ensure(&order).await;
    let state = shop.state("old").await;
    assert!(
        state.keys("ready").is_empty() && state.keys("pending").is_empty(),
        "{state:?}"
    );
    state.balances([("cash", 600), ("refunds", 400), ("revenue", -1000)]);
    shop.replay_matches().await;
}

#[tokio::test]
#[ignore = "needs the database of the store_isolation suite"]
async fn no_order_is_stored_without_its_agreement() {
    veyndo_orders::ports::install_kernel(Box::new(KernelOrderAdapter));
    let shop = Shop::open("refusal").await;
    let order = document("loose", "placed", json!({"state": "pending"}));
    let refused = shop
        .within(false, async |c: &mut PgConnection, t: &str| {
            let placed = NewOrder {
                id: "loose",
                tenant: t,
                cart: "cart-1",
                key: "loose-1",
                fingerprint: "loose",
                data: &order,
            };
            insert_order(c, &placed).await
        })
        .await
        .unwrap_err();
    assert_eq!(refused.0.as_u16(), 409);
    assert_eq!(
        refused.1,
        "An order needs its kernel agreement before it is stored"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs the database of the store_isolation suite"]
async fn a_change_that_is_still_open_holds_up_no_other_order_of_the_shop() {
    let shop = Shop::open("parallel").await;
    for order in ["first", "second"] {
        shop.ensure(&document(order, "placed", json!({"state": "pending"})))
            .await;
    }
    let pay = async |c: &mut PgConnection, t: &str, order: &str| {
        let posting = OrderPosting {
            event: OrderLedgerEvent::Captured { amount_minor: 1000 },
            currency: "EUR",
            key: "receipt",
        };
        PORT.post_ledger(&mut *c, t, order, posting).await.unwrap();
        let settle = AttestationMode::Settle;
        let paid = fact(CAPTURE_PAYMENT, settle, "payment.captured", "receipt");
        PORT.attest(c, t, order, paid).await.unwrap();
    };
    shop.within(true, async |c: &mut PgConnection, t: &str| {
        pay(c, t, "first").await;
        let other = shop.within(true, async |c: &mut PgConnection, t: &str| {
            pay(c, t, "second").await;
        });
        tokio::time::timeout(std::time::Duration::from_secs(10), other)
            .await
            .expect("the second order waits for the first");
    })
    .await;
    for order in ["first", "second"] {
        shop.state(order)
            .await
            .balances([("cash", 1000), ("revenue", -1000)]);
    }
}

async fn buyer_of(shop: &Shop, order: &str) -> String {
    shop.within(false, async |c: &mut PgConnection, t: &str| {
        let found = PORT.rebuild_order_projection(c, t, order).await.unwrap();
        found.unwrap().agreement.parties[0].clone()
    })
    .await
}

#[tokio::test]
#[ignore = "needs the database of the store_isolation suite"]
async fn words_an_earlier_release_named_a_buyer_by_become_references() {
    use super::buyer_names::{Position, step};
    let shop = Shop::open("names").await;
    let bought = |id: &str, customer: Option<&str>| {
        let mut order = document(id, "placed", json!({"state": "captured"}));
        order["cart"]["id"] = json!(format!("cart-{id}"));
        order["orderCustomer"]["customerId"] = json!(customer);
        order
    };
    // Two purchases carry the same words. The shop has no document of them, so they stand for themselves.
    for id in ["one", "two"] {
        shop.ensure(&bought(id, Some("Ada-Lovelace"))).await;
    }
    shop.ensure(&bought("guest", None)).await;
    let before = shop.state("one").await.balances;
    let named = buyer_of(&shop, "one").await;

    for status in ["leaving", "active"] {
        scoped(Scope::System, async {
            let mut tx = shop.pool.begin().await.unwrap();
            veyndo_core::store::tenants::set_status(&mut *tx, &shop.tenant, status)
                .await
                .unwrap();
            tx.commit().await.unwrap();
        })
        .await;
        let mut position = Some(Position::default());
        while let Some(after) = position {
            let own = Scope::Tenant(shop.tenant.clone());
            position = step(&shop.pool, own, after).await.unwrap();
        }
        if status == "leaving" {
            // A shop on its way out takes no change, and the pass goes on without it.
            assert_eq!(buyer_of(&shop, "one").await, named);
            continue;
        }
        assert_eq!(buyer_of(&shop, "one").await, "principal:order:one");
        assert_eq!(buyer_of(&shop, "two").await, "principal:order:two");
        assert_eq!(buyer_of(&shop, "guest").await, "principal:cart:cart-guest");
        assert_eq!(shop.state("one").await.balances, before);
        shop.replay_matches().await;
    }
}
