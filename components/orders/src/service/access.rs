//! Access rights that waited for the payment of their order or for an earlier part of its model: each becomes usable in the
//! transaction that brings what it waited for.
use crate::domain::access_unlock::unlocks;
use crate::domain::kernel_steps::{GRANT_ACCESS, LINE_CLAIMED};
use crate::domain::shown_facts::over;
use crate::ports::{OrderFact, OrderRecord, kernel};
use crate::store::commerce_models::{
    AccessTime, lock_waiting_access, revoke_entitlements, transition_entitlement,
};
use crate::store::payment_ledger::find_order_document;
use chrono::DateTime;
use serde::Deserialize;
use serde_json::json;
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

/// The moments a composed model couples access to: steps of the agreement, and the seconds between them and the right.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Coupled {
    /// The right begins this long after the last of these steps was done.
    #[serde(deserialize_with = "lenient")]
    after: Option<Moment>,
    /// The right is over this long before the agreed end of the last of these steps.
    #[serde(deserialize_with = "lenient")]
    until: Option<Moment>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Moment {
    steps: Vec<String>,
    secs: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Promise {
    #[serde(deserialize_with = "lenient")]
    coupled: Option<Coupled>,
}

/// Whether the time of a right depends on another part of its model.
pub fn is_coupled(step: &ObligationNode) -> bool {
    view::<Promise>(&step.payload).coupled.is_some()
}

/// When a step was done, in seconds.
fn done_at(agreement: &AgreementProjection, step: &str) -> Option<i64> {
    let (id, _) = (agreement.obligations.iter()).find(|(_, node)| node.node_key == step)?;
    let facts = (agreement.attestations.iter())
        .filter(|fact| fact.satisfies && fact.attestation.obligation_id == *id);
    facts
        .filter_map(|fact| DateTime::parse_from_rfc3339(&fact.recorded_at).ok())
        .map(|at| at.timestamp())
        .max()
}

/// The time of a right that starts now: the days an order sold count from here, within what its model couples it to, and
/// dates a merchant stated stay.
fn time_at_start(agreement: Option<&AgreementProjection>, right: &str) -> AccessTime {
    let Some(agreement) = agreement else {
        return AccessTime::Stays;
    };
    if claim_of(agreement, right).is_none_or(|(_, claim)| claim.line.is_none()) {
        return AccessTime::Stays;
    }
    let coupled = step_of(agreement, right)
        .and_then(|step| view::<Promise>(&step.payload).coupled)
        .unwrap_or_default();
    let after = coupled.after.and_then(|moment| {
        let done = moment
            .steps
            .iter()
            .filter_map(|step| done_at(agreement, step));
        Some(done.max()?.saturating_add(moment.secs))
    });
    let until = coupled.until.and_then(|moment| {
        let due = &agreement.agreed.due_dates;
        let due = moment
            .steps
            .iter()
            .filter_map(|step| due.get(step).copied());
        Some(due.max()?.saturating_sub(moment.secs))
    });
    AccessTime::AsAgreed { after, until }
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

/// End the access an order gave or promised, or the one right of it that is named: each is revoked and its step says so.
pub async fn take_back(
    conn: &mut PgConnection,
    tenant: &str,
    order: &str,
    only: Option<&str>,
) -> Result<()> {
    for revoked in revoke_entitlements(&mut *conn, tenant, order, only).await? {
        let evidence = json!({
            "entitlementId": revoked.id,
            "subjectId": revoked.subject_id,
            "action": "revoke",
            "state": revoked.state,
            "usedCount": revoked.used_count,
            "revision": revoked.revision,
        });
        kernel()?
            .attest(
                &mut *conn,
                tenant,
                order,
                OrderFact {
                    obligation: GRANT_ACCESS,
                    record: Some(OrderRecord {
                        id: &revoked.id,
                        line: None,
                        may_add: true,
                    }),
                    mode: AttestationMode::Evidence,
                    event: "access.revoke",
                    evidence,
                    key: &format!("access:{}:revoke:{}", revoked.id, revoked.revision),
                },
            )
            .await?;
    }
    Ok(())
}

/// Take back the promised rights whose step both sides have left out: they can never start. The caller holds the order.
pub async fn left_out(conn: &mut PgConnection, tenant: &str, order: &str) -> Result<()> {
    let waiting = lock_waiting_access(&mut *conn, tenant, order).await?;
    if waiting.is_empty() {
        return Ok(());
    }
    let agreement = kernel()?
        .rebuild_order_projection(&mut *conn, tenant, order)
        .await?;
    let Some(agreement) = agreement else {
        return Ok(());
    };
    for right in waiting {
        let step = step_of(&agreement, &right.id);
        if step.is_some_and(|step| step.state == ObligationState::Cancelled) {
            take_back(&mut *conn, tenant, order, Some(&right.id)).await?;
        }
    }
    Ok(())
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
