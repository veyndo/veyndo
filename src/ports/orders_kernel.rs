//! The orders component's kernel port: finds, opens and reads the agreement of an order; evidence and money are in the submodules.
use crate::modular_commerce::map_kernel_err;
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{PortFuture, Result};
use veyndo_kernel::binding::{Agreement, AgreementProjection, ModelLock};
use veyndo_kernel::principal::Principal;
use veyndo_kernel::replay::ReplayReport;
use veyndo_kernel::store::PgKernelStore;
use veyndo_orders::ports::{
    EnsuredAgreement, OrderAttestation, OrderFact, OrderKernel, OrderPosted, OrderPosting,
    agreement_key,
};

pub(crate) mod capacity;
pub(crate) mod facts;
mod money;
pub(crate) mod opening;
#[cfg(test)]
mod port_tests;
mod price;

/// The principal every fact of the shop itself is attested by.
const MERCHANT: &str = "principal:merchant";

pub(crate) struct KernelOrderAdapter;

/// Attestations, held windows and amendments of the shop need this principal.
pub(crate) async fn ensure_merchant(conn: &mut PgConnection, tenant: &str) -> Result<()> {
    PgKernelStore::upsert_principal_in_conn(
        conn,
        &Principal {
            tenant: tenant.into(),
            id: MERCHANT.into(),
            party_ref: "merchant".into(),
            display_kind: "merchant".into(),
            active: true,
            revision: 1,
        },
    )
    .await
    .map(drop)
    .map_err(map_kernel_err)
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
            .map_err(map_kernel_err)?;
        if found.is_some() {
            return Ok(found);
        }
    }
    match PgKernelStore::get_agreement_in_conn(conn, tenant, reference).await {
        Ok(agreement) => Ok(Some(agreement)),
        Err(missing) if missing.code == "validation_error" => Ok(None),
        Err(failed) => Err(map_kernel_err(failed)),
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
        .map_err(map_kernel_err)?;
    let edges = PgKernelStore::list_obligation_edges_in_conn(&mut *conn, tenant, id)
        .await
        .map_err(map_kernel_err)?;
    let attestations = PgKernelStore::list_attestations_in_conn(&mut *conn, tenant, id)
        .await
        .map_err(map_kernel_err)?;
    let ledger_accounts = PgKernelStore::read_ledger_accounts_in_conn(&mut *conn, tenant, Some(id))
        .await
        .map_err(map_kernel_err)?;
    let outbox_effects = PgKernelStore::list_outbox_effects_in_conn(&mut *conn, tenant, id)
        .await
        .map_err(map_kernel_err)?;
    let agreed = PgKernelStore::agreed_terms_in_conn(conn, tenant, id)
        .await
        .map_err(map_kernel_err)?;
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
    fn store_model_lock<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        lock: &'a ModelLock,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            PgKernelStore::publish_model_lock_in_conn(conn, tenant, lock)
                .await
                .map_err(map_kernel_err)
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
        Box::pin(opening::from_document(conn, tenant, order))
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
                .map_err(map_kernel_err)
        })
    }
}

async fn required(conn: &mut PgConnection, tenant: &str, order: &str) -> Result<Agreement> {
    find(conn, tenant, order)
        .await?
        .ok_or_else(|| veyndo_core::conflict("The order has no kernel agreement"))
}
