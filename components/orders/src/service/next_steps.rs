//! The steps a member can take on an order now and what it still owes, the same on the order page and in the answer to a step.
use crate::domain::goods_back;
use crate::domain::open_obligations::describe;
use crate::domain::order_machine::OrderMachine;
use crate::domain::order_transitions::paid_at_register;
use crate::domain::order_workflow::{may_change, settles_payment, workflow};
use crate::ports::reservations;
use crate::service::kernel_lifecycle::still_open;
use crate::service::withdrawals::awaits_payment;
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::document::merge;
use veyndo_core::{RequestContext, Result};

/// The action catalogue of `order` under the lifecycle it was accepted with, its open obligations, and what can be recorded
/// about goods that are back.
pub async fn next_steps(
    conn: &mut PgConnection,
    h: &RequestContext,
    (tenant, id): (&str, &str),
    order: &Value,
    (machine, revision): (&OrderMachine, i64),
) -> Result<Value> {
    let mut steps = workflow(order, machine, revision, h);
    // Nothing of a sale that was paid at the register is shipped, so no screen asks for an address or a parcel of it.
    merge(&mut steps, json!({"atRegister": paid_at_register(order)}))?;
    let open = still_open(&mut *conn, tenant, id, order).await?;
    let may = may_change(h);
    describe(&mut steps, &open, settles_payment(order), may);
    if may {
        let held = reservations()?.held(conn, tenant, id).await?;
        // The price of an order without an exact one is not settled here.
        let waits = awaits_payment(order).unwrap_or(true);
        goods_back::offer(&mut steps, order, &held, waits);
    }
    Ok(steps)
}
