//! Evidence about one obligation of an agreement: which obligation a fact is about, and what recording it does.
use super::kernel_error;
use super::{MERCHANT, ensure_merchant, parts};
use serde::Deserialize;
use serde_json::json;
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::{Result, bad, conflict, uid};
use veyndo_kernel::binding::{Agreement, Amendment};
use veyndo_kernel::effects::{Attestation, AttestationMode, RecordedAttestation};
use veyndo_kernel::obligation_dag::{ObligationNode, ObligationState};
use veyndo_kernel::store::{AmendmentDelta, PgKernelStore};
use veyndo_kernel::traits::canonical_sha256;
use veyndo_orders::domain::kernel_steps::{HAND_OVER_RENTAL, LINE_CLAIMED, LineKind, line_of};
use veyndo_orders::ports::{OrderAttestation, OrderFact, OrderRecord, mirror_of, order_of};
use veyndo_orders::service::access::take_turns;
use veyndo_orders::store::commerce_models::project_open_obligations;

pub(crate) type Obligation = (String, ObligationNode);

/// The record a line of the agreement stands for, by the obligation it claimed.
pub(crate) fn claimed_records(attestations: &[RecordedAttestation]) -> BTreeMap<&str, String> {
    #[derive(Deserialize)]
    struct Claimed {
        record: String,
    }
    attestations
        .iter()
        .map(|recorded| &recorded.attestation)
        .filter(|a| a.attestation_type == LINE_CLAIMED)
        .filter_map(|a| {
            let claimed = Claimed::deserialize(&a.evidence).ok()?;
            Some((a.obligation_id.as_str(), claimed.record))
        })
        .collect()
}

/// The obligation a fact is about, and whether the fact completes it.
struct Target {
    obligation: Obligation,
    completes: bool,
}

pub(super) fn is_open(state: ObligationState) -> bool {
    matches!(state, ObligationState::Ready | ObligationState::Pending)
}

pub(super) async fn obligations(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<Vec<Obligation>> {
    let mut rows = PgKernelStore::list_obligations_in_conn(conn, tenant, &agreement.id)
        .await
        .map_err(kernel_error)?;
    // `rental_2` comes before `rental_10`.
    rows.sort_by(|a, b| {
        (a.1.node_key.len(), &a.1.node_key).cmp(&(b.1.node_key.len(), &b.1.node_key))
    });
    Ok(rows)
}

/// The open obligations nobody has done yet. One that only waits for an earlier step has its settling evidence.
pub(super) async fn unsettled(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<Vec<Obligation>> {
    let mut open = obligations(&mut *conn, tenant, agreement).await?;
    open.retain(|(_, node)| is_open(node.state));
    if open.is_empty() {
        return Ok(open);
    }
    let done: BTreeSet<String> =
        PgKernelStore::list_attestations_in_conn(conn, tenant, &agreement.id)
            .await
            .map_err(kernel_error)?
            .into_iter()
            .filter(|stored| stored.satisfies)
            .map(|stored| stored.attestation.obligation_id)
            .collect();
    open.retain(|(id, _)| !done.contains(id));
    Ok(open)
}

fn attestation(
    tenant: &str,
    agreement: &Agreement,
    obligation: &str,
    event: &str,
    evidence: serde_json::Value,
    key: String,
) -> Result<Attestation> {
    Ok(Attestation {
        tenant: tenant.into(),
        id: format!("att_{}", uid()),
        agreement_id: agreement.id.clone(),
        obligation_id: obligation.into(),
        attester_principal_id: MERCHANT.into(),
        attestation_type: event.into(),
        proof_digest: canonical_sha256(&(event, &evidence)).map_err(bad)?,
        evidence,
        idempotency_key: key,
    })
}

/// Record a change the shop's own order made to its agreement, once per key.
pub(super) async fn amend(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    delta: AmendmentDelta,
    key: String,
) -> Result<()> {
    let delta_dag = json!({
        "addedObligations": delta.added_obligations,
        "addedEdges": delta.added_edges,
        "cancelNodeKeys": delta.cancel_node_keys,
    });
    let amendment = Amendment {
        tenant: tenant.into(),
        id: format!("amd_{}", uid()),
        agreement_id: agreement.id.clone(),
        amendment_seq: 0,
        digest: String::new(),
        delta_dag,
        delta_ledger: json!({}),
        state: "proposed".into(),
        proposer_principal_id: MERCHANT.into(),
        proposer_party: None,
        approved_by_principal_id: None,
        idempotency_key: key,
    };
    PgKernelStore::record_order_change_in_conn(conn, &amendment)
        .await
        .map(drop)
        .map_err(kernel_error)
}

/// Make the open obligations of a new agreement exactly the declared ones, and return them all.
/// Without any difference the agreement stays as it was committed.
pub(crate) async fn declare(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    declared: Vec<ObligationNode>,
) -> Result<Vec<Obligation>> {
    let known = obligations(&mut *conn, tenant, agreement).await?;
    let wanted: BTreeSet<&str> = declared.iter().map(|node| node.node_key.as_str()).collect();
    let committed: BTreeSet<String> = known.iter().map(|(_, n)| n.node_key.clone()).collect();
    let cancel_node_keys: Vec<String> = known
        .iter()
        .filter(|(_, node)| is_open(node.state) && !wanted.contains(node.node_key.as_str()))
        .map(|(_, node)| node.node_key.clone())
        .collect();
    let added_obligations: Vec<ObligationNode> = declared
        .into_iter()
        .filter(|node| !committed.contains(&node.node_key))
        .collect();
    if cancel_node_keys.is_empty() && added_obligations.is_empty() {
        return Ok(known);
    }
    let delta = AmendmentDelta {
        added_obligations,
        cancel_node_keys,
        ..AmendmentDelta::default()
    };
    let key = format!("agreement:{}:declared", agreement.id);
    amend(&mut *conn, tenant, agreement, delta, key).await?;
    obligations(conn, tenant, agreement).await
}

/// Cancel every obligation that is still open, and say how many there were. What an accepted withdrawal owes in either
/// direction outlives the order.
pub(super) async fn cancel_open(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    key: &str,
) -> Result<usize> {
    PgKernelStore::lock_agreement_in_conn(&mut *conn, tenant, &agreement.id)
        .await
        .map_err(kernel_error)?;
    let open: Vec<String> = obligations(&mut *conn, tenant, agreement)
        .await?
        .into_iter()
        .filter(|(_, node)| {
            is_open(node.state) && LineKind::of_step(&node.type_uri) != Some(LineKind::Return)
        })
        .map(|(_, node)| node.node_key)
        .collect();
    let count = open.len();
    if count == 0 {
        return Ok(0);
    }
    ensure_merchant(&mut *conn, tenant).await?;
    let delta = AmendmentDelta {
        cancel_node_keys: open,
        ..AmendmentDelta::default()
    };
    let key = format!("order:{}:cancelled:{key}", order_of(agreement));
    amend(&mut *conn, tenant, agreement, delta, key).await?;
    project_open_obligations(conn, tenant, &mirror_of(agreement), 0).await?;
    Ok(count)
}

/// Give the agreement another line of a kind it has no free one of.
async fn add_line(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    known: &[Obligation],
    kind: LineKind,
    record: &str,
) -> Result<()> {
    let (nodes, edges) = kind.line(kind.next_index(known.iter().map(|(_, node)| node)));
    let delta = AmendmentDelta {
        added_obligations: nodes,
        added_edges: edges,
        ..AmendmentDelta::default()
    };
    let key = format!("order:{}:line:{record}:added", order_of(agreement));
    amend(conn, tenant, agreement, delta, key).await
}

/// The key of the fact that ties a record of an order to the promise it stands for.
pub(super) fn claim_of(order: &str, record: &str) -> String {
    format!("order:{order}:line:{record}")
}

/// The obligation that stands for a record: the first step of its line, or the one obligation of a composed line.
async fn claim(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    known: &mut Vec<Obligation>,
    kind: LineKind,
    record: OrderRecord<'_>,
) -> Result<Option<Obligation>> {
    let key = claim_of(order_of(agreement), record.id);
    let claimed = PgKernelStore::find_attestation_in_conn(&mut *conn, tenant, &key)
        .await
        .map_err(kernel_error)?;
    if let Some(claimed) = claimed {
        let id = claimed.attestation.obligation_id;
        return Ok(known.iter().find(|(known, _)| *known == id).cloned());
    }
    let taken: BTreeSet<String> =
        PgKernelStore::list_attestations_in_conn(&mut *conn, tenant, &agreement.id)
            .await
            .map_err(kernel_error)?
            .into_iter()
            .filter(|a| a.attestation.attestation_type == LINE_CLAIMED)
            .map(|a| a.attestation.obligation_id)
            .collect();
    let (opening, composed) = (kind.opening_step(), kind.composed_type());
    let free = |known: &[Obligation]| {
        let mut lines = known.iter().filter(|(id, node)| {
            (node.type_uri == opening || node.type_uri == composed)
                && node.state != ObligationState::Cancelled
                && !taken.contains(id)
        });
        let first = lines.clone().next();
        lines
            .find(|(_, node)| Some(node.node_key.as_str()) == record.line)
            .or(first)
            .cloned()
    };
    let mut line = free(known);
    if line.is_none() && record.may_add {
        add_line(&mut *conn, tenant, agreement, known, kind, record.id).await?;
        *known = obligations(&mut *conn, tenant, agreement).await?;
        line = free(known);
    }
    let Some(line) = line else {
        return Ok(None);
    };
    tie(conn, tenant, agreement, &line, record.id, record.line, key).await?;
    Ok(Some(line))
}

/// Tie a record to the obligation it stands for.
async fn tie(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    line: &Obligation,
    record: &str,
    sold: Option<&str>,
    key: String,
) -> Result<()> {
    let evidence = json!({ "record": record, "line": sold });
    let claim = attestation(tenant, agreement, &line.0, LINE_CLAIMED, evidence, key)?;
    PgKernelStore::attest_in_conn(conn, &claim, AttestationMode::Evidence)
        .await
        .map(drop)
        .map_err(kernel_error)
}

/// Let a new record stand for a line of a composed order.
pub(super) async fn stand_for(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    line: &Obligation,
    record: &str,
) -> Result<()> {
    let key = claim_of(order_of(agreement), record);
    let sold = Some(line.1.node_key.as_str());
    tie(conn, tenant, agreement, line, record, sold, key).await
}

fn composed(obligation: Obligation, kind: LineKind, step: &str) -> Target {
    Target {
        obligation,
        completes: step == kind.closing_step(),
    }
}

async fn target(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    known: &mut Vec<Obligation>,
    fact: &OrderFact<'_>,
) -> Result<Option<Target>> {
    let kind = LineKind::of_step(fact.obligation);
    if let Some(kind) = kind.filter(|kind| *kind != LineKind::Delivery)
        && let Some(record) = fact.record
    {
        let Some(line) = claim(conn, tenant, agreement, known, kind, record).await? else {
            return Ok(None);
        };
        if line.1.type_uri == kind.composed_type() {
            // A composed line can have a step of its own for what other parts wait for, such as the start of a loan.
            let own = known.iter().find(|(_, node)| {
                node.type_uri == fact.obligation && line_of(node) == Some(line.1.node_key.as_str())
            });
            return Ok(Some(match own {
                Some(step) => Target {
                    obligation: step.clone(),
                    completes: true,
                },
                None => composed(line, kind, fact.obligation),
            }));
        }
        return Ok(known
            .iter()
            .find(|(_, node)| node.type_uri == fact.obligation && line_of(node) == line_of(&line.1))
            .cloned()
            .map(|obligation| Target {
                obligation,
                completes: true,
            }));
    }
    let first_of = |wanted: &str| {
        let mut nodes = known.iter().filter(|(_, node)| node.type_uri == wanted);
        let any = nodes.clone().next();
        nodes.find(|(_, node)| is_open(node.state)).or(any).cloned()
    };
    if let Some(obligation) = first_of(fact.obligation) {
        return Ok(Some(Target {
            obligation,
            completes: true,
        }));
    }
    let Some(kind) = kind else {
        return Ok(None);
    };
    let wanted = kind.composed_type();
    let named = fact.record.and_then(|record| record.line).and_then(|line| {
        known
            .iter()
            .find(|(_, node)| node.type_uri == wanted && node.node_key == line)
            .cloned()
    });
    Ok(named
        .or_else(|| first_of(&wanted))
        .map(|obligation| composed(obligation, kind, fact.obligation)))
}

/// Record a fact about the obligation it names, once per key.
pub(super) async fn attest(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    fact: OrderFact<'_>,
) -> Result<Option<OrderAttestation>> {
    PgKernelStore::lock_agreement_in_conn(&mut *conn, tenant, &agreement.id)
        .await
        .map_err(kernel_error)?;
    let mut known = obligations(&mut *conn, tenant, agreement).await?;
    let open = |known: &[Obligation]| known.iter().filter(|(_, n)| is_open(n.state)).count();
    let key = format!("order:{}:{}", order_of(agreement), fact.key);
    let repeated = PgKernelStore::find_attestation_in_conn(&mut *conn, tenant, &key)
        .await
        .map_err(kernel_error)?;
    if let Some(stored) = repeated {
        let stored = stored.attestation;
        let (_, node) = known
            .iter()
            .find(|(id, _)| *id == stored.obligation_id)
            .ok_or_else(|| conflict("The fact belongs to another agreement"))?;
        if stored.attestation_type != fact.event {
            return Err(conflict("The key already belongs to another fact"));
        }
        return Ok(Some(OrderAttestation {
            agreement_id: agreement.id.clone(),
            attestation_id: stored.id,
            node_key: node.node_key.clone(),
            state: node.state,
            obligation_id: stored.obligation_id,
            open_obligations: open(&known),
            created: false,
        }));
    }
    ensure_merchant(&mut *conn, tenant).await?;
    let Some(target) = target(&mut *conn, tenant, agreement, &mut known, &fact).await? else {
        return Ok(None);
    };
    // What a composed model puts after another part is prepared until then, not handed over and not completed.
    if target.obligation.1.state == ObligationState::Pending
        && fact.mode == AttestationMode::Settle
        && (target.completes || fact.obligation == HAND_OVER_RENTAL)
    {
        return Err(conflict("This part of the order waits for an earlier one"));
    }
    if fact.obligation == HAND_OVER_RENTAL
        && parts::is_withdrawn(&mut *conn, tenant, agreement, &target.obligation.0).await?
    {
        return Err(conflict("This part of the order was withdrawn"));
    }
    let mode = if target.completes && is_open(target.obligation.1.state) {
        fact.mode
    } else {
        AttestationMode::Evidence
    };
    let fact = Written {
        event: fact.event,
        evidence: fact.evidence,
        key,
    };
    let written = write(&mut *conn, tenant, agreement, target.obligation, mode, fact).await?;
    followed(conn, tenant, agreement, written).await.map(Some)
}

pub(super) struct Written<'a> {
    pub event: &'a str,
    pub evidence: serde_json::Value,
    pub key: String,
}

/// Record something the shop concluded about an obligation. With `settles` the obligation is done with it, at the latest when
/// its turn comes; one that is done already keeps the evidence.
pub(super) async fn note(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    obligation: &Obligation,
    settles: bool,
    fact: Written<'_>,
) -> Result<()> {
    let mode = if settles && is_open(obligation.1.state) {
        AttestationMode::SettleWhenReady
    } else {
        AttestationMode::Evidence
    };
    write(conn, tenant, agreement, obligation.clone(), mode, fact)
        .await
        .map(drop)
}

/// The answer to a new fact, after everything that follows from it for the other parts of the order.
async fn followed(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    mut written: OrderAttestation,
) -> Result<OrderAttestation> {
    if written.created && parts::follow(&mut *conn, tenant, agreement).await? {
        let known = obligations(conn, tenant, agreement).await?;
        written.open_obligations = known.iter().filter(|(_, n)| is_open(n.state)).count();
    }
    Ok(written)
}

/// Store the evidence, start the access rights whose turn came with it, and bring the mirror row of the agreement in
/// line with what is still open.
async fn write(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    (id, node): Obligation,
    mode: AttestationMode,
    fact: Written<'_>,
) -> Result<OrderAttestation> {
    let written = attestation(tenant, agreement, &id, fact.event, fact.evidence, fact.key)?;
    let receipt = PgKernelStore::attest_in_conn(&mut *conn, &written, mode)
        .await
        .map_err(kernel_error)?;
    if receipt.created && receipt.state == ObligationState::Satisfied {
        take_turns(&mut *conn, tenant, order_of(agreement)).await?;
    }
    let open = count_open(conn, tenant, agreement).await?;
    Ok(OrderAttestation {
        agreement_id: agreement.id.clone(),
        attestation_id: receipt.attestation.id,
        obligation_id: id,
        node_key: node.node_key,
        state: receipt.state,
        open_obligations: open,
        created: receipt.created,
    })
}

/// Bring the mirror row of an agreement in line with what is still open, and say how much that is.
pub(super) async fn count_open(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<usize> {
    let open = (obligations(&mut *conn, tenant, agreement).await?.iter())
        .filter(|(_, node)| is_open(node.state))
        .count();
    let stored = i64::try_from(open).map_err(|_| bad("Too many obligations"))?;
    project_open_obligations(conn, tenant, &mirror_of(agreement), stored).await?;
    Ok(open)
}

/// Settle every obligation of an imported order: whatever it promised was done before the import.
/// Each is named by its id, because an order can have several of one type that wait for each other.
pub(super) async fn settle_history(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    order: &str,
) -> Result<()> {
    for obligation in obligations(&mut *conn, tenant, agreement).await? {
        let node_key = obligation.1.node_key.clone();
        let fact = Written {
            event: "order.imported_as_history",
            evidence: json!({ "order": order, "nodeKey": node_key }),
            key: format!("order:{order}:history:{node_key}"),
        };
        let mode = AttestationMode::SettleWhenReady;
        write(&mut *conn, tenant, agreement, obligation, mode, fact).await?;
    }
    Ok(())
}

/// Settle exactly one ready obligation because the merchant says so.
pub(crate) async fn settle(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    obligation: (String, ObligationNode),
    evidence: serde_json::Value,
    key: String,
) -> Result<OrderAttestation> {
    ensure_merchant(&mut *conn, tenant).await?;
    let fact = Written {
        event: "merchant_settlement",
        evidence,
        key,
    };
    let mode = AttestationMode::Settle;
    let provided = obligation.1.type_uri == LineKind::Capacity.composed_type();
    let written = write(&mut *conn, tenant, agreement, obligation, mode, fact).await?;
    if provided && written.created {
        parts::free_unused(&mut *conn, tenant, agreement).await?;
    }
    followed(conn, tenant, agreement, written).await
}
