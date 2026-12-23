//! Where an order is in its life, for records that promise something more or hand something over.
use crate::domain::order_workflow::finishes;
use crate::domain::returns::wholly_withdrawn;
use crate::domain::shown_facts::shown;
use crate::service::transitions::accepted_machine;
use crate::store::machine::machine_conn;
use crate::store::order_mutation::lock_data;
use crate::types::order_document::OrderControl;
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::document::view;
use veyndo_core::{Result, conflict};

/// What an order still takes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderStage {
    /// It can promise more, and what it promised can be handed over.
    Running,
    /// It is done: a new promise would stay open for good.
    Finished,
    /// It was cancelled, its payment ended or its whole contract was withdrawn: its windows are free again, and only what
    /// left comes back.
    Ended,
}

impl OrderStage {
    /// Refuse a record that adds a promise to an order that is over.
    pub fn takes_promises(self) -> Result<()> {
        if self == Self::Running {
            Ok(())
        } else {
            Err(conflict("terminalOrder"))
        }
    }

    /// Refuse to give out anything for an order that ended without being fulfilled.
    pub fn hands_over(self) -> Result<()> {
        if self == Self::Ended {
            Err(conflict("terminalOrder"))
        } else {
            Ok(())
        }
    }
}

/// The stage of an order under its row lock, which ending the order takes as well. Take it before the agreement is
/// locked. A reference without an order has none.
pub async fn stage(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
) -> Result<Option<OrderStage>> {
    let Some(document) = lock_data(&mut *conn, tenant, order).await? else {
        return Ok(None);
    };
    if over(&document) {
        return Ok(Some(OrderStage::Ended));
    }
    let (machine, revision) = machine_conn(conn, tenant).await?;
    let (machine, _) = accepted_machine(&document, machine, revision)?;
    let state = view::<OrderControl>(&document).state;
    Ok(Some(
        if finishes(&machine, state.as_str().unwrap_or("placed")) {
            OrderStage::Finished
        } else {
            OrderStage::Running
        },
    ))
}

/// Whether nothing leaves the order any more. A withdrawn one still waits for its goods or its money.
fn over(document: &Value) -> bool {
    shown(document).ended || wholly_withdrawn(document)
}

#[cfg(test)]
mod tests {
    use super::OrderStage::{Ended, Finished, Running};
    use super::over;
    use serde_json::json;

    #[test]
    fn a_wholly_withdrawn_order_is_over_before_its_money_is_back() {
        for (state, whole, ended) in [
            ("placed", true, true),
            ("placed", false, false),
            ("cancelled", false, true),
        ] {
            let order = json!({"state":state,"payment":{"state":"captured"},"returns":[{"id":"w","state":"received","whole":whole}]});
            assert_eq!(over(&order), ended, "{order}");
        }
    }

    #[test]
    fn a_finished_order_promises_nothing_more_and_an_ended_one_gives_nothing_out() {
        assert!(Running.takes_promises().is_ok() && Running.hands_over().is_ok());
        assert!(Finished.takes_promises().is_err() && Finished.hands_over().is_ok());
        assert!(Ended.takes_promises().is_err() && Ended.hands_over().is_err());
    }
}
