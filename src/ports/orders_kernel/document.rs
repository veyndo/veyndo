//! The agreement of an order from its stored document: opened when it is missing, and brought up to what the document shows.
use super::kernel_error;
use super::opening::{Origin, Terms, currency_code, line_kinds, open, order_lock};
use super::{capacity, facts, money};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::document::{self, lenient};
use veyndo_core::{Result, bad};
use veyndo_kernel::binding::Agreement;
use veyndo_kernel::effects::AttestationMode;
use veyndo_kernel::obligation_dag::ObligationNode;
use veyndo_kernel::store::PgKernelStore;
use veyndo_orders::domain::kernel_ledger::OrderLedgerEvent;
use veyndo_orders::domain::kernel_steps::{
    CAPTURE_PAYMENT, CONFIRM_DELIVERY, SHIP_PARCEL, delivery_lines,
};
use veyndo_orders::domain::obligations::Obligation;
use veyndo_orders::ports::{
    EnsuredAgreement, OrderFact, OrderPosting, OrderRecord, agreement_key, booked_total,
};

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CurrencyView {
    code: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct MoneyView {
    #[serde(deserialize_with = "lenient")]
    currency: Option<CurrencyView>,
    minor: i64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PartyView {
    id: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PartyContextView {
    economic_party: PartyView,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CustomerView {
    customer_id: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CartView {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    line_items: Option<Vec<Value>>,
}

/// The payment the document knows about: taken by this shop, or by the channel the order came from.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PaymentView {
    #[serde(deserialize_with = "lenient")]
    state: String,
    #[serde(deserialize_with = "lenient")]
    captured_minor: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    refunded_minor: Option<i64>,
}

impl PaymentView {
    /// Captured and refunded amounts; a paid order without amounts was paid in full.
    fn settled(&self, total_minor: i64) -> (i64, i64) {
        let paid = matches!(
            self.state.as_str(),
            "paid"
                | "captured"
                | "partially_captured"
                | "captured_late"
                | "partially_refunded"
                | "refunded"
        );
        let captured = self
            .captured_minor
            .unwrap_or(if paid { total_minor } else { 0 });
        let refunded = self.refunded_minor.unwrap_or(if self.state == "refunded" {
            captured
        } else {
            0
        });
        (captured.max(0), refunded.max(0))
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ParcelView {
    #[serde(deserialize_with = "lenient")]
    state: String,
}

/// The parts of an order document its agreement is made of.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct OrderView {
    id: String,
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
    #[serde(deserialize_with = "lenient")]
    model_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    money: Option<MoneyView>,
    #[serde(deserialize_with = "lenient")]
    party_context: Option<PartyContextView>,
    #[serde(deserialize_with = "lenient")]
    order_customer: Option<CustomerView>,
    #[serde(deserialize_with = "lenient")]
    cart: Option<CartView>,
    #[serde(deserialize_with = "lenient")]
    payment: Option<PaymentView>,
    #[serde(deserialize_with = "lenient")]
    deliveries: Option<Vec<ParcelView>>,
    #[serde(deserialize_with = "lenient")]
    historical_import: Option<Value>,
    obligations: Option<Value>,
}

impl OrderView {
    fn historical(&self) -> bool {
        self.state.as_deref() == Some("historical") || self.historical_import.is_some()
    }

    /// An ended order; a payment that arrives afterwards leaves it in review and is owed back.
    fn ended(&self) -> bool {
        matches!(
            self.state.as_deref(),
            Some("cancelled" | "canceled" | "expired" | "payment_review")
        )
    }

    /// What the document says about the parcels: the steps that are done and the event that did them.
    fn parcels(&self) -> Vec<(&'static str, &'static str)> {
        let Some(parcels) = &self.deliveries else {
            return Vec::new();
        };
        if parcels.is_empty() {
            let nothing = "delivery.nothing_to_ship";
            return vec![(SHIP_PARCEL, nothing), (CONFIRM_DELIVERY, nothing)];
        }
        let mut done = Vec::new();
        if parcels.iter().all(|p| p.state != "open") {
            done.push((SHIP_PARCEL, "parcel.shipped"));
        }
        if parcels.iter().all(|p| p.state == "delivered") {
            done.push((CONFIRM_DELIVERY, "parcel.delivered"));
        }
        done
    }
}

/// Record what the document of an order shows and its agreement does not know yet: the end of the order,
/// captured and refunded money, and parcels that are on their way or arrived. `key` names the occasion.
async fn catch_up(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    view: &OrderView,
    key: &str,
) -> Result<()> {
    let Some(price) = &view.money else {
        return Ok(());
    };
    let currency = currency_code(price.currency.as_ref().map_or("", |c| &c.code));
    let nothing = PaymentView::default();
    let payment = view.payment.as_ref().unwrap_or(&nothing);
    let (captured, refunded) = payment.settled(price.minor);
    // Two callers would otherwise both see the same gap and close it twice.
    PgKernelStore::lock_agreement_in_conn(&mut *conn, tenant, &agreement.id)
        .await
        .map_err(kernel_error)?;
    let booked = money::booked(&mut *conn, tenant, agreement).await?;
    let mut events = Vec::new();
    if view.ended() {
        if facts::cancel_open(&mut *conn, tenant, agreement, key).await? > 0 {
            capacity::release_order(&mut *conn, tenant, &view.id).await?;
        }
        events.push((OrderLedgerEvent::Cancelled, key.to_string()));
    }
    let known = booked_total(&booked, "capture") - booked_total(&booked, "void");
    let mut settling = None;
    if captured > known {
        let amount_minor = captured - known;
        let name = format!("{key}:{captured}");
        events.push((OrderLedgerEvent::Captured { amount_minor }, name));
    }
    let known = booked_total(&booked, "refund");
    if refunded > known {
        let amount_minor = refunded - known;
        let name = format!("{key}:{refunded}");
        events.push((OrderLedgerEvent::Refunded { amount_minor }, name));
    }
    for (event, key) in &events {
        let posting = OrderPosting {
            event: *event,
            currency: &currency,
            key,
        };
        let posted = money::post(&mut *conn, tenant, agreement, posting).await?;
        if matches!(event, OrderLedgerEvent::Captured { .. }) {
            settling = posted.ledger_transaction_id;
        }
    }
    if view.ended() {
        return Ok(());
    }
    let mut done = view.parcels();
    if captured > 0 && captured >= price.minor {
        done.insert(0, (CAPTURE_PAYMENT, "payment.captured"));
    }
    let evidence = json!({
        "source": key,
        "paymentState": payment.state,
        "capturedMinor": captured,
        "ledgerTransactionId": settling,
        "parcels": view.deliveries.as_ref().map(Vec::len),
    });
    record(conn, tenant, agreement, &done, &evidence, key).await
}

/// Attest the steps of `done` that are still open and have no settling evidence.
async fn record(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    done: &[(&'static str, &'static str)],
    evidence: &Value,
    key: &str,
) -> Result<()> {
    if done.is_empty() {
        return Ok(());
    }
    let obligations = facts::unsettled(&mut *conn, tenant, agreement).await?;
    let lines = delivery_lines(&obligations);
    for (obligation, event) in done {
        let own = |node: &ObligationNode| node.type_uri == *obligation;
        let named = obligations.iter().any(|(_, node)| own(node));
        let lines: Vec<Option<&str>> = if named {
            vec![None]
        } else if *obligation == CAPTURE_PAYMENT {
            Vec::new()
        } else {
            lines
                .iter()
                .copied()
                .filter(|line| line.is_some())
                .collect()
        };
        for line in lines {
            facts::attest(
                &mut *conn,
                tenant,
                agreement,
                OrderFact {
                    obligation,
                    record: line.map(|line| OrderRecord {
                        id: line,
                        line: Some(line),
                        may_add: false,
                    }),
                    mode: AttestationMode::SettleWhenReady,
                    event,
                    evidence: evidence.clone(),
                    key: &format!("{key}:{obligation}:{}", line.unwrap_or("order")),
                },
            )
            .await?;
        }
    }
    Ok(())
}

/// Record what an order that was just placed starts with: cash paid at the register, or nothing to ship.
pub(crate) async fn placed(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    order: &Value,
) -> Result<()> {
    catch_up(conn, tenant, agreement, &document::view(order), "checkout").await
}

/// The agreement of an order from its document. One that exists already is brought up to what the document shows.
pub(super) async fn agreement(
    conn: &mut PgConnection,
    tenant: &str,
    order: &Value,
) -> Result<EnsuredAgreement> {
    let view: OrderView = document::view(order);
    if view.id.trim().is_empty() {
        return Err(bad("An order needs an id before it can have an agreement"));
    }
    let known = PgKernelStore::find_agreement_by_idempotency_in_conn(
        &mut *conn,
        tenant,
        &agreement_key(&view.id),
    )
    .await
    .map_err(kernel_error)?;
    let ensured = match known {
        Some(agreement) => EnsuredAgreement {
            agreement,
            created: false,
        },
        None => opened(&mut *conn, tenant, &view).await?,
    };
    if !view.historical() {
        catch_up(conn, tenant, &ensured.agreement, &view, "brought_forward").await?;
    }
    Ok(ensured)
}

async fn opened(
    conn: &mut PgConnection,
    tenant: &str,
    view: &OrderView,
) -> Result<EnsuredAgreement> {
    let lines: Vec<Obligation> = match &view.obligations {
        Some(lines) if !lines.is_null() => serde_json::from_value(lines.clone())
            .map_err(|e| bad(format!("The order has unreadable obligations: {e}")))?,
        _ => Vec::new(),
    };
    let model = view.model_id.as_deref().unwrap_or_default();
    let lock = order_lock(&mut *conn, tenant, model, &line_kinds(&lines)).await?;
    // Without a readable price the books would open with a wrong receivable for good.
    let money = view
        .money
        .as_ref()
        .ok_or_else(|| bad("The order has no price its agreement could open with"))?;
    let party = view.party_context.as_ref();
    let customer = view.order_customer.as_ref();
    let buyer = party
        .map(|party| party.economic_party.id.as_str())
        .filter(|id| !id.is_empty())
        .or(customer.and_then(|customer| customer.customer_id.as_deref()))
        .unwrap_or_default();
    let cart = view.cart.as_ref();
    let items = cart.and_then(|cart| cart.line_items.as_ref());
    let terms = Terms {
        order: &view.id,
        buyer,
        currency: money.currency.as_ref().map_or("", |c| c.code.as_str()),
        total_minor: money.minor,
        cart: cart.and_then(|cart| cart.id.as_deref()).unwrap_or_default(),
        item_count: i64::try_from(items.map_or(1, Vec::len)).unwrap_or(1),
        allocations: &[],
        origin: if view.historical() {
            Origin::History
        } else {
            Origin::Recorded
        },
    };
    open(conn, tenant, &terms, &lock).await
}
