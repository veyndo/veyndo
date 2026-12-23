//! Access rights that waited for the payment of their order or for an earlier part of its model: each becomes usable in the
//! transaction that brings what it waited for.
use crate::domain::access_unlock::unlocks;
use crate::domain::kernel_steps::{GRANT_ACCESS, LINE_CLAIMED};
use crate::domain::shown_facts::over;
use crate::ports::{OrderFact, OrderRecord, kernel};
use crate::store::commerce_models::{AccessTime, lock_waiting_access, transition_entitlement};
use crate::store::payment_ledger::find_order_document;
use serde::Deserialize;
use sqlx::PgConnection;
use veyndo_core::Result;
use veyndo_core::document::{lenient, view};
use veyndo_kernel::binding::AgreementProjection;
use veyndo_kernel::effects::{Attestation, AttestationMode};
use veyndo_kernel::obligation_dag::{ObligationNode, ObligationState};

/// The kind of edge a model puts between two of its parts.
const PART_ORDER: &str = "depends_on";

#[derive(Deserialize, Default)]
#[serde(default)]
struct Claim {
    #[serde(deserialize_with = "lenient")]
    record: Option<String>,
    /// The line of the order that sold the right; none for one the merchant granted.
    #[serde(deserialize_with = "lenient")]
    line: Option<String>,
}

/// What the agreement says about a right: the fact that ties it to its step, and the line that sold it.
fn claim_of<'a>(
    agreement: &'a AgreementProjection,
    right: &str,
) -> Option<(&'a Attestation, Claim)> {
    let facts = agreement
        .attestations
        .iter()
        .map(|stored| &stored.attestation);
    facts
        .filter(|fact| fact.attestation_type == LINE_CLAIMED)
        .map(|fact| (fact, view::<Claim>(&fact.evidence)))
        .find(|(_, claim)| claim.record.as_deref() == Some(right))
}

/// The step of the agreement a right stands for.
fn step_of<'a>(agreement: &'a AgreementProjection, right: &str) -> Option<&'a ObligationNode> {
    let (claimed, _) = claim_of(agreement, right)?;
    agreement
        .obligations
        .iter()
        .find(|(id, _)| *id == claimed.obligation_id)
        .map(|(_, node)| node)
}

fn follows_a_part(agreement: &AgreementProjection, step: &ObligationNode) -> bool {
    agreement
        .edges
        .iter()
        .any(|edge| edge.edge_kind == PART_ORDER && edge.to_node == step.node_key)
}

/// The time of a right that starts now: the days an order sold count from here, dates a merchant stated stay.
fn time_at_start(agreement: Option<&AgreementProjection>, right: &str) -> AccessTime {
    let sold = agreement
        .and_then(|known| claim_of(known, right))
        .is_some_and(|(_, claim)| claim.line.is_some());
    if sold {
        AccessTime::FromNow
    } else {
        AccessTime::Stays
    }
}

/// The time of a waiting right that the merchant starts by hand; the same as if it had started by itself.
pub async fn time_of_start(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    right: &str,
) -> Result<AccessTime> {
    let agreement = kernel()?
        .rebuild_order_projection(conn, tenant, order)
        .await?;
    Ok(time_at_start(agreement.as_ref(), right))
}

/// Start the rights of an order that is paid now. A right whose part of the model still waits for an earlier one stays
/// a promise, and money that arrives after the end of an order starts nothing: it goes back. The caller holds the order.
pub async fn unlock(conn: &mut PgConnection, tenant: &str, order: &str) -> Result<()> {
    if lock_waiting_access(&mut *conn, tenant, order)
        .await?
        .is_empty()
    {
        return Ok(());
    }
    let document = find_order_document(&mut *conn, tenant, order).await?;
    if document.is_some_and(|document| over(&document)) {
        return Ok(());
    }
    start(conn, tenant, order, |agreement, right| {
        step_of(agreement, right).is_none_or(|step| {
            matches!(
                step.state,
                ObligationState::Ready | ObligationState::Satisfied
            )
        })
    })
    .await
}

/// Start the rights whose turn in the model came with the step that was just settled, if the order gives access.
/// The caller holds the order.
pub async fn take_turns(conn: &mut PgConnection, tenant: &str, order: &str) -> Result<()> {
    if lock_waiting_access(&mut *conn, tenant, order)
        .await?
        .is_empty()
    {
        return Ok(());
    }
    let document = find_order_document(&mut *conn, tenant, order).await?;
    if !document.is_some_and(|document| unlocks(&document)) {
        return Ok(());
    }
    start(conn, tenant, order, |agreement, right| {
        step_of(agreement, right).is_some_and(|step| {
            step.state == ObligationState::Ready && follows_a_part(agreement, step)
        })
    })
    .await
}

/// Activate the waiting rights whose turn has come and attest each on the agreement of the order. One that starts can be
/// what the next one waited for.
async fn start(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    turn: impl Fn(&AgreementProjection, &str) -> bool + Send + Sync,
) -> Result<()> {
    loop {
        let waiting = lock_waiting_access(&mut *conn, tenant, order).await?;
        if waiting.is_empty() {
            return Ok(());
        }
        let agreement = kernel()?
            .rebuild_order_projection(&mut *conn, tenant, order)
            .await?;
        let next = waiting.into_iter().find(|right| {
            agreement
                .as_ref()
                .is_none_or(|known| turn(known, &right.id))
        });
        let Some(next) = next else {
            return Ok(());
        };
        let time = time_at_start(agreement.as_ref(), &next.id);
        let right = transition_entitlement(
            &mut *conn,
            tenant,
            &next.id,
            "activate",
            next.revision,
            time,
        )
        .await?;
        kernel()?
            .attest(
                &mut *conn,
                tenant,
                order,
                OrderFact {
                    obligation: GRANT_ACCESS,
                    record: Some(OrderRecord {
                        id: &right.id,
                        line: None,
                        may_add: true,
                    }),
                    mode: AttestationMode::Settle,
                    event: "access.granted",
                    evidence: right.evidence("activate"),
                    key: &right.granted_key(),
                },
            )
            .await?;
    }
}
