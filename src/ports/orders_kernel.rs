//! Server port bridging userland order views and model locks to authoritative Ring-0 kernel storage.
use sqlx::PgConnection;
use veyndo_core::{PortFuture, Result, bad, conflict};
use veyndo_kernel::binding::ModelLock;
use veyndo_kernel::store::{AgreementProjection, PgKernelStore};
use veyndo_kernel::traits::KernelError;
use veyndo_orders::ports::OrderKernelProjection;

pub(crate) struct KernelOrderAdapter;

fn map_kernel_err(err: KernelError) -> veyndo_core::Error {
    if err.code == "conflict" {
        conflict(&err.message)
    } else {
        bad(err.message)
    }
}

/// Assemble a complete Ring-0 AgreementProjection inside an active tenant connection.
pub(crate) async fn load_projection_in_conn(
    conn: &mut PgConnection,
    tenant: &str,
    agreement_or_idempotency: &str,
) -> Result<Option<AgreementProjection>> {
    let agreement = if let Some(found) = PgKernelStore::find_agreement_by_idempotency_in_conn(
        &mut *conn,
        tenant,
        agreement_or_idempotency,
    )
    .await
    .map_err(map_kernel_err)?
    {
        found
    } else {
        match PgKernelStore::get_agreement_in_conn(&mut *conn, tenant, agreement_or_idempotency)
            .await
        {
            Ok(a) => a,
            Err(e) if e.code == "validation_error" => return Ok(None),
            Err(e) => return Err(map_kernel_err(e)),
        }
    };
    let obligations = PgKernelStore::list_obligations_in_conn(&mut *conn, tenant, &agreement.id)
        .await
        .map_err(map_kernel_err)?;
    let edges = PgKernelStore::list_obligation_edges_in_conn(&mut *conn, tenant, &agreement.id)
        .await
        .map_err(map_kernel_err)?;
    let ledger_accounts =
        PgKernelStore::read_ledger_accounts_in_conn(&mut *conn, tenant, Some(&agreement.id))
            .await
            .map_err(map_kernel_err)?;
    let outbox_effects =
        PgKernelStore::list_outbox_effects_in_conn(&mut *conn, tenant, &agreement.id)
            .await
            .map_err(map_kernel_err)?;
    Ok(Some(AgreementProjection {
        agreement,
        obligations,
        edges,
        ledger_accounts,
        outbox_effects,
    }))
}

impl OrderKernelProjection for KernelOrderAdapter {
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

    fn rebuild_order_projection<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        agreement_or_idempotency: &'a str,
    ) -> PortFuture<'a, Option<AgreementProjection>> {
        Box::pin(load_projection_in_conn(
            conn,
            tenant,
            agreement_or_idempotency,
        ))
    }
}
