//! The agreement of an order from its stored document: opened when it is missing, and brought up to what the document shows.
use super::kernel_error;
use super::opening::{Origin, Terms, currency_code, line_kinds, open, order_lock};
use super::{facts, money, release_ended};
use crate::modular_commerce::sale;
use crate::store::kernel_events::announce;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::document::{self, lenient};
use veyndo_core::party::PartyRef;
use veyndo_core::{Result, bad};
use veyndo_kernel::binding::Agreement;
use veyndo_kernel::effects::AttestationMode;
use veyndo_kernel::obligation_dag::ObligationNode;
use veyndo_kernel::store::PgKernelStore;
use veyndo_orders::domain::access_unlock::unlocks;
use veyndo_orders::domain::kernel_ledger::OrderLedgerEvent;
use veyndo_orders::domain::kernel_steps::{
    BOOK_RECEIVABLE, CAPTURE_PAYMENT, RESERVE_STOCK, delivery_lines,
};
use veyndo_orders::domain::obligations::Obligation;
use veyndo_orders::domain::shown_facts::shown;
use veyndo_orders::ports::{
    EnsuredAgreement, OrderFact, OrderPosting, OrderRecord, agreement_key, booked_total,
};
use veyndo_orders::service::access::unlock;
use veyndo_orders::store::app_orders;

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

/// The company of a business order.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CompanyView {
    company_id: String,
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
    b2b: Option<CompanyView>,
    #[serde(deserialize_with = "lenient")]
    order_customer: Option<CustomerView>,
    #[serde(deserialize_with = "lenient")]
    cart: Option<CartView>,
    #[serde(deserialize_with = "lenient")]
    historical_import: Option<Value>,
    /// The subscription that placed the order for another period.
    #[serde(deserialize_with = "lenient")]
    subscription: Option<Value>,
    obligations: Option<Value>,
}

impl OrderView {
    fn historical(&self) -> bool {
        self.state.as_deref() == Some("historical") || self.historical_import.is_some()
    }

    /// The buyer the server recorded: the company, the customer account or the cart of the order. The party a
    /// document describes in other words identifies nobody.
    fn buyer(&self, tenant: &str) -> String {
        let company = self.b2b.as_ref().map(|b2b| b2b.company_id.as_str());
        let account = self
            .order_customer
            .as_ref()
            .and_then(|customer| customer.customer_id.as_deref());
        let cart = self.cart.as_ref().and_then(|cart| cart.id.as_deref());
        PartyRef::buyer(tenant, company, account, cart)
            .map(|party| party.reference())
            .unwrap_or_default()
    }
}

/// Record what the document of an order shows and its agreement does not know yet: the end of the order,
/// captured and refunded money, and parcels that are on their way or arrived. `key` names the occasion.
/// Access that waited for money the document shows starts with it.
async fn catch_up(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    order: &Value,
    key: &str,
) -> Result<()> {
    let view: OrderView = document::view(order);
    let Some(price) = &view.money else {
        return Ok(());
    };
    let currency = currency_code(price.currency.as_ref().map_or("", |c| &c.code));
    let shown = shown(order);
    let (captured, refunded) = (shown.captured_minor, shown.refunded_minor);
    // Two callers would otherwise both see the same gap and close it twice.
    PgKernelStore::lock_agreement_in_conn(&mut *conn, tenant, &agreement.id)
        .await
        .map_err(kernel_error)?;
    let booked = money::booked(&mut *conn, tenant, agreement).await?;
    let mut events = Vec::new();
    if shown.ended {
        facts::cancel_open(&mut *conn, tenant, agreement, key).await?;
        release_ended(&mut *conn, tenant, &view.id).await?;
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
    if shown.ended {
        return Ok(());
    }
    let evidence = json!({
        "source": key,
        "paymentState": shown.payment_state,
        "capturedMinor": captured,
        "ledgerTransactionId": settling,
        "parcels": shown.parcels,
    });
    placed_before(&mut *conn, tenant, agreement, &view.id, price.minor).await?;
    let paid_meanwhile = settling.is_some() && unlocks(order);
    record(&mut *conn, tenant, agreement, &shown.done, &evidence, key).await?;
    if paid_meanwhile {
        unlock(conn, tenant, &view.id).await?;
    }
    Ok(())
}

/// Attest what placing the order already did, for an agreement whose release did not record it: the stock is reserved,
/// and the entry that opened the books names what the buyer owes.
async fn placed_before(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    order: &str,
    total_minor: i64,
) -> Result<()> {
    let open = facts::unsettled(&mut *conn, tenant, agreement).await?;
    let waits = |step: &str| open.iter().any(|(_, node)| node.type_uri == step);
    let mut steps = Vec::new();
    if waits(RESERVE_STOCK) {
        steps.push((RESERVE_STOCK, "order.recorded", json!({"order": order})));
    }
    if waits(BOOK_RECEIVABLE) {
        let key = money::opening_key(order);
        let entry = PgKernelStore::find_ledger_transaction_in_conn(&mut *conn, tenant, &key)
            .await
            .map_err(kernel_error)?;
        if entry.is_some() || total_minor <= 0 {
            let owed = json!({"amountMinor": total_minor.max(0), "ledgerTransactionId": entry});
            steps.push((BOOK_RECEIVABLE, "ledger.receivable_booked", owed));
        }
    }
    for (obligation, event, evidence) in steps {
        facts::attest(
            &mut *conn,
            tenant,
            agreement,
            OrderFact {
                obligation,
                record: None,
                mode: AttestationMode::SettleWhenReady,
                event,
                evidence,
                key: &format!("open:{obligation}"),
            },
        )
        .await?;
    }
    Ok(())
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
    catch_up(conn, tenant, agreement, order, "checkout").await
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
    // An order that was there before its agreement did all this earlier: nobody is told about it now.
    let earlier = known.is_none()
        && (view.historical() || app_orders::exists(&mut *conn, tenant, &view.id).await?);
    let announced = if earlier {
        Some(announce(&mut *conn, false).await?)
    } else {
        None
    };
    let ensured = match known {
        Some(agreement) => EnsuredAgreement {
            agreement,
            created: false,
        },
        None => opened(&mut *conn, tenant, order, &view).await?,
    };
    if !view.historical() {
        catch_up(
            &mut *conn,
            tenant,
            &ensured.agreement,
            order,
            "brought_forward",
        )
        .await?;
    }
    if let Some(announced) = announced {
        announce(conn, announced).await?;
    }
    Ok(ensured)
}

async fn opened(
    conn: &mut PgConnection,
    tenant: &str,
    order: &Value,
    view: &OrderView,
) -> Result<EnsuredAgreement> {
    let lines: Vec<Obligation> = match &view.obligations {
        Some(lines) if !lines.is_null() => serde_json::from_value(lines.clone())
            .map_err(|e| bad(format!("The order has unreadable obligations: {e}")))?,
        _ => Vec::new(),
    };
    let again = match view.subscription {
        Some(_) => sale::agreed_again(&mut *conn, tenant, order).await?,
        None => None,
    };
    let (lock, offer) = match again {
        Some((lock, offer)) => (lock, Some(offer)),
        None => {
            let model = view.model_id.as_deref().unwrap_or_default();
            let lock = order_lock(&mut *conn, tenant, model, &line_kinds(&lines)).await?;
            (lock, None)
        }
    };
    // Without a readable price the books would open with a wrong receivable for good.
    let money = view
        .money
        .as_ref()
        .ok_or_else(|| bad("The order has no price its agreement could open with"))?;
    let cart = view.cart.as_ref();
    let items = cart.and_then(|cart| cart.line_items.as_ref());
    let terms = Terms {
        order: &view.id,
        buyer: &view.buyer(tenant),
        currency: money.currency.as_ref().map_or("", |c| c.code.as_str()),
        total_minor: money.minor,
        cart: cart.and_then(|cart| cart.id.as_deref()).unwrap_or_default(),
        item_count: i64::try_from(items.map_or(1, Vec::len)).unwrap_or(1),
        document: order,
        lines: &lines,
        allocations: &[],
        origin: if view.historical() {
            Origin::History
        } else {
            Origin::Recorded
        },
        offer: offer.as_ref().map(|(id, version)| (id.as_str(), *version)),
    };
    open(conn, tenant, &terms, &lock).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recorded_order_names_its_company_account_or_cart_and_no_text() {
        let buyer = |order: Value| document::view::<OrderView>(&order).buyer("shop");
        let text = json!({"economicParty": {"id": "account-1"}});
        assert_eq!(
            buyer(json!({"id": "o", "partyContext": text, "cart": {"id": "c1"}})),
            "cart:c1"
        );
        assert_eq!(
            buyer(
                json!({"id": "o", "partyContext": text, "cart": {"id": "c1"},
                "orderCustomer": {"customerId": "account-2"}})
            ),
            "account-2"
        );
        assert_eq!(
            buyer(json!({"id": "o", "b2b": {"companyId": "acme"},
                "orderCustomer": {"customerId": "account-2"}})),
            "company:acme"
        );
        assert_eq!(buyer(json!({"id": "o", "partyContext": text})), "");
    }
}
