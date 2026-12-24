//! The kernel's count of what somebody may still spend, as the components that keep the terms of such a limit read and write it: personal agents (customers) and purchasing units (companies). A refusal of the kernel becomes the answer of the API.
use crate::{Error, Result, StatusCode, bad, conflict};
use sqlx::PgConnection;
pub use veyndo_kernel::principal::Mandate;
use veyndo_kernel::store::PgKernelStore;
pub use veyndo_kernel::store::{CountedPurchase, agent_link_limit, company_unit_limit};
use veyndo_kernel::traits::KernelError;

fn refused(e: KernelError) -> Error {
    match e.code.as_str() {
        "conflict" => conflict(&e.message),
        "unauthorized" => Error(StatusCode::FORBIDDEN, e.message),
        "busy" => Error(StatusCode::SERVICE_UNAVAILABLE, e.message),
        "internal_error" => {
            eprintln!("purchase limit: {}", e.message);
            Error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "The limit of this purchase could not be read".into(),
            )
        }
        _ => bad(e.message),
    }
}

/// The limit with what it has bound in its current period, if the kernel has it. With `lock` other purchases under it wait until the transaction ends.
pub async fn standing(
    conn: &mut PgConnection,
    t: &str,
    limit: &str,
    lock: bool,
) -> Result<Option<Mandate>> {
    PgKernelStore::purchase_limit_in_conn(conn, t, limit, lock)
        .await
        .map_err(refused)
}

/// Counts a purchase against a limit in the transaction that places its order, or refuses it.
pub async fn count(
    conn: &mut PgConnection,
    t: &str,
    limit: &str,
    purchase: CountedPurchase<'_>,
) -> Result<()> {
    PgKernelStore::count_purchase_in_conn(conn, t, limit, purchase)
        .await
        .map_err(refused)
}

/// Gives back once what an order counted, also under the limits and references in `taken`, whose order was not known then.
pub async fn give_back(
    conn: &mut PgConnection,
    t: &str,
    order: &str,
    taken: &[(String, String)],
) -> Result<()> {
    PgKernelStore::return_purchases_in_conn(conn, t, order, taken)
        .await
        .map(drop)
        .map_err(refused)
}

/// Whether a purchase still counts against the limit in any period.
pub async fn used(conn: &mut PgConnection, t: &str, limit: &str) -> Result<bool> {
    PgKernelStore::limit_is_used_in_conn(conn, t, limit)
        .await
        .map_err(refused)
}
