//! The orders component's kernel port: finds, opens and reads the agreement of an order; evidence and money are in the submodules.
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Error, PortFuture, Result, StatusCode};
use veyndo_kernel::binding::{Agreement, AgreementProjection, ModelLock};
use veyndo_kernel::replay::ReplayReport;
use veyndo_kernel::store::PgKernelStore;
use veyndo_kernel::traits::KernelError;
use veyndo_orders::ports::{
    BookedMoney, EndingPart, EnsuredAgreement, Leaving, OrderAttestation, OrderFact, OrderKernel,
    OrderPosted, OrderPosting, agreement_key,
};

pub(crate) mod buyer_names;
pub(crate) mod capacity;
pub(crate) mod document;
pub(crate) mod facts;
mod money;
pub(crate) mod opening;
mod paid_back;
pub(crate) mod parts;
#[cfg(test)]
mod port_tests;
pub(crate) mod price;
pub(crate) mod shares;

/// The principal every fact of the shop itself is attested by.
pub(crate) const MERCHANT: &str = "principal:merchant";

pub(crate) struct KernelOrderAdapter;

/// What the caller learns about a refused kernel write. A failure of the storage itself is no fault of the request:
/// it is logged, and the order, payment or return write it belongs to rolls back.
pub(crate) fn kernel_error(failed: KernelError) -> Error {
    if failed.code != "internal_error" {
        return crate::modular_commerce::map_kernel_err(failed);
    }
    eprintln!("kernel: {}", failed.message);
    Error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "The agreement of the order could not be updated".into(),
    )
}

/// The party an order was placed by, as its agreement and its access rights name it.
pub(crate) fn buyer(agreement: &Agreement) -> &str {
    agreement.parties.first().map_or("buyer", |party| {
        party.strip_prefix("principal:").unwrap_or(party)
    })
}

/// Attestations, held windows and amendments of the shop need this principal.
pub(crate) async fn ensure_merchant(conn: &mut PgConnection, tenant: &str) -> Result<()> {
    PgKernelStore::party_principal_in_conn(conn, tenant, "merchant", "merchant")
        .await
        .map(drop)
        .map_err(kernel_error)
}

/// Frees what an ended order holds, once: the windows nobody uses, and what it counted against the limit of a personal
/// agent and the budget of a purchasing unit. Returns how many windows there were.
async fn release_ended(conn: &mut PgConnection, tenant: &str, order: &str) -> Result<usize> {
    let freed = capacity::release_order(&mut *conn, tenant, order).await?;
    veyndo_customers::service::agent_links::returned(&mut *conn, tenant, order).await?;
    #[cfg(feature = "b2b")]
    if !crate::migrations::procurement_absent(&mut *conn).await? {
        veyndo_b2b::store::purchase::release_budget(conn, tenant, order).await?;
    }
    Ok(freed)
}

/// The agreement of an order comes before one a merchant bound under the same id.
async fn find(conn: &mut PgConnection, tenant: &str, reference: &str) -> Result<Option<Agreement>> {
    if reference.trim().is_empty() {
        return Ok(None);
    }
    let mut keys = vec![agreement_key(reference)];
    keys.extend(reference.strip_prefix("agr_").map(agreement_key));
    keys.push(reference.to_string());
    for key in keys {
        let found = PgKernelStore::find_agreement_by_idempotency_in_conn(&mut *conn, tenant, &key)
            .await
            .map_err(kernel_error)?;
        if found.is_some() {
            return Ok(found);
        }
    }
    match PgKernelStore::get_agreement_in_conn(conn, tenant, reference).await {
        Ok(agreement) => Ok(Some(agreement)),
        Err(missing) if missing.code == "validation_error" => Ok(None),
        Err(failed) => Err(kernel_error(failed)),
    }
}

async fn find_for_subscription(
    conn: &mut PgConnection,
    tenant: &str,
    subscription: &str,
) -> Result<Option<Agreement>> {
    for key in [
        subscription.to_string(),
        format!("subscription:{subscription}"),
    ] {
        if let Some(found) = find(&mut *conn, tenant, &key).await? {
            return Ok(Some(found));
        }
    }
    let Some(signed_up) =
        veyndo_payments::store::subscriptions::lock(&mut *conn, tenant, subscription, None).await?
    else {
        return Ok(None);
    };
    find(conn, tenant, &signed_up.initial_order_id).await
}

/// Everything the kernel knows about an agreement, read in the caller's transaction.
async fn project(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: Agreement,
) -> Result<AgreementProjection> {
    let id = agreement.id.as_str();
    let obligations = PgKernelStore::list_obligations_in_conn(&mut *conn, tenant, id)
        .await
        .map_err(kernel_error)?;
    let edges = PgKernelStore::list_obligation_edges_in_conn(&mut *conn, tenant, id)
        .await
        .map_err(kernel_error)?;
    let attestations = PgKernelStore::list_attestations_in_conn(&mut *conn, tenant, id)
        .await
        .map_err(kernel_error)?;
    let ledger_accounts = PgKernelStore::read_ledger_accounts_in_conn(&mut *conn, tenant, Some(id))
        .await
        .map_err(kernel_error)?;
    let outbox_effects = PgKernelStore::list_outbox_effects_in_conn(&mut *conn, tenant, id)
        .await
        .map_err(kernel_error)?;
    let agreed = PgKernelStore::agreed_terms_in_conn(conn, tenant, id)
        .await
        .map_err(kernel_error)?;
    Ok(AgreementProjection {
        agreement,
        obligations,
        edges,
        ledger_accounts,
        outbox_effects,
        attestations,
        agreed,
    })
}

impl OrderKernel for KernelOrderAdapter {
    fn ending_parts<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a Value,
        leaving: Leaving<'a>,
    ) -> PortFuture<'a, Vec<EndingPart>> {
        Box::pin(async move {
            let id = order.get("id").and_then(Value::as_str).unwrap_or_default();
            let agreement = required(&mut *conn, tenant, id).await?;
            parts::ending(conn, tenant, &agreement, (order, leaving)).await
        })
    }

    fn stop_access<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        parts: &'a [EndingPart],
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            let agreement = required(&mut *conn, tenant, order).await?;
            parts::stop_access(conn, tenant, &agreement, parts).await
        })
    }

    fn end_parts<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        parts: &'a [EndingPart],
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            let agreement = required(&mut *conn, tenant, order).await?;
            parts::end_all(conn, tenant, &agreement, parts).await
        })
    }

    fn store_model_lock<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        lock: &'a ModelLock,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            PgKernelStore::publish_model_lock_in_conn(conn, tenant, lock)
                .await
                .map_err(kernel_error)
        })
    }

    fn find_agreement<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        reference: &'a str,
    ) -> PortFuture<'a, Option<Agreement>> {
        Box::pin(find(conn, tenant, reference))
    }

    fn find_subscription_agreement<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        subscription: &'a str,
    ) -> PortFuture<'a, Option<Agreement>> {
        Box::pin(find_for_subscription(conn, tenant, subscription))
    }

    fn ensure_agreement<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a Value,
    ) -> PortFuture<'a, EnsuredAgreement> {
        Box::pin(document::agreement(conn, tenant, order))
    }

    fn attest<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        fact: OrderFact<'a>,
    ) -> PortFuture<'a, Option<OrderAttestation>> {
        Box::pin(async move {
            let agreement = required(&mut *conn, tenant, order).await?;
            facts::attest(conn, tenant, &agreement, fact).await
        })
    }

    fn post_ledger<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        posting: OrderPosting<'a>,
    ) -> PortFuture<'a, OrderPosted> {
        Box::pin(async move {
            let agreement = required(&mut *conn, tenant, order).await?;
            money::post(conn, tenant, &agreement, posting).await
        })
    }

    fn booked_money<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
    ) -> PortFuture<'a, Vec<BookedMoney>> {
        Box::pin(async move {
            let agreement = required(&mut *conn, tenant, order).await?;
            money::booked(conn, tenant, &agreement).await
        })
    }

    fn release_windows<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
    ) -> PortFuture<'a, usize> {
        Box::pin(release_ended(conn, tenant, order))
    }

    fn cancel_open_obligations<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        order: &'a str,
        key: &'a str,
    ) -> PortFuture<'a, usize> {
        Box::pin(async move {
            let agreement = required(&mut *conn, tenant, order).await?;
            facts::cancel_open(conn, tenant, &agreement, key).await
        })
    }

    fn rebuild_order_projection<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        reference: &'a str,
    ) -> PortFuture<'a, Option<AgreementProjection>> {
        Box::pin(async move {
            match find(&mut *conn, tenant, reference).await? {
                Some(agreement) => Ok(Some(project(conn, tenant, agreement).await?)),
                None => Ok(None),
            }
        })
    }

    fn replay<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        agreement: &'a str,
    ) -> PortFuture<'a, ReplayReport> {
        Box::pin(async move {
            PgKernelStore::replay_in_conn(conn, tenant, Some(agreement))
                .await
                .map_err(kernel_error)
        })
    }
}

async fn required(conn: &mut PgConnection, tenant: &str, order: &str) -> Result<Agreement> {
    find(conn, tenant, order)
        .await?
        .ok_or_else(|| veyndo_core::conflict("The order has no kernel agreement"))
}
