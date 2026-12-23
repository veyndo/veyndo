//! What a fact about one part of a composed order means for its other parts. The relations of the published model say it: what ends when a lent thing is back, and what comes only then.
//!
//! The state decides, not the fact that brought it: every effect is written once under a key of its own, so a call that was
//! lost is made up by the next fact, and a second worker finds nothing left to do.
use super::facts::{
    Obligation, Written, amend, claimed_records, count_open, is_open, note, obligations, stand_for,
};
use super::{buyer, capacity, ensure_merchant, kernel_error};
use crate::modular_commerce::relations::{self, PARTS, RELATIONS};
use crate::modular_commerce::sale::SoldOnce;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::BTreeSet;
use veyndo_core::document::{lenient, view};
use veyndo_core::{Result, conflict, economic_time};
use veyndo_host::model_relations::{ModelRelation, OpenParts, RelationGraph, RelationKind};
use veyndo_inventory::store::allocations::holder;
use veyndo_kernel::binding::{Agreement, ModelLock};
use veyndo_kernel::effects::RecordedAttestation;
use veyndo_kernel::obligation_dag::{ObligationNode, ObligationState};
use veyndo_kernel::store::{AmendmentDelta, PgKernelStore};
use veyndo_orders::domain::access_unlock::unlocks;
use veyndo_orders::domain::entitlements::right_of_line;
use veyndo_orders::domain::kernel_steps::{
    ACCESS_GRANTED, LineKind, RENTAL_DAMAGED, RENTAL_HANDED_OVER, RENTAL_RETURNED,
};
use veyndo_orders::domain::shown_facts::over;
use veyndo_orders::ports::order_of;
use veyndo_orders::service::access::unlock;
use veyndo_orders::store::commerce_models::{
    grant_entitlement, list_rentals_for_order, revoke_entitlements,
};
use veyndo_orders::store::payment_ledger::find_order_document;

/// The fact that a part ended because another one did.
const PART_ENDED: &str = "part.ended";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct AboutRental {
    #[serde(deserialize_with = "lenient")]
    rental_id: Option<String>,
}

/// What the model of an agreement says about its parts beside their order.
pub(super) struct Agreed {
    /// The version the order was sold as.
    model: ModelLock,
    pub relations: Vec<ModelRelation>,
    /// The parts of the agreement: the ones the buyer took, and those that come later.
    parts: BTreeSet<String>,
}

impl Agreed {
    /// The statements about parts of this order. One about a part the buyer did not take says nothing here.
    fn graph(&self) -> RelationGraph {
        let here =
            |one: &&ModelRelation| self.parts.contains(&one.from) && self.parts.contains(&one.to);
        RelationGraph {
            instances: self.parts.clone(),
            relations: self.relations.iter().filter(here).cloned().collect(),
        }
    }
}

/// Read what the model of an agreement says; nothing for a model that says nothing beside an order of its parts.
pub(super) async fn agreed(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<Option<Agreed>> {
    let pinned =
        PgKernelStore::get_model_lock_in_conn(&mut *conn, tenant, &agreement.model_lock_id)
            .await
            .map_err(kernel_error)?;
    let taken = match relations::sold_as(&pinned) {
        Some((published, parts)) => {
            let published = PgKernelStore::get_model_lock_in_conn(conn, tenant, published)
                .await
                .map_err(kernel_error)?;
            Some((published, parts))
        }
        None => None,
    };
    let (model, taken) = taken.map_or((pinned, None), |(model, parts)| (model, Some(parts)));
    let parameters = &model.definition.parameters;
    let relations: Vec<ModelRelation> = relations::stated(parameters.get(RELATIONS))?;
    if !relations.iter().any(|one| relations::is_more(one.kind)) {
        return Ok(None);
    }
    let parts = match taken {
        Some(taken) => taken
            .into_iter()
            .chain(OpenParts::of(&relations).later)
            .collect(),
        None => (parameters.get(PARTS).and_then(|parts| parts.as_object()))
            .into_iter()
            .flat_map(|parts| parts.keys().cloned())
            .collect(),
    };
    Ok(Some(Agreed {
        model,
        relations,
        parts,
    }))
}

/// What the agreement of an order holds right now.
struct State {
    nodes: Vec<Obligation>,
    facts: Vec<RecordedAttestation>,
}

impl State {
    async fn read(conn: &mut PgConnection, tenant: &str, agreement: &Agreement) -> Result<Self> {
        let nodes = obligations(&mut *conn, tenant, agreement).await?;
        let facts = PgKernelStore::list_attestations_in_conn(conn, tenant, &agreement.id)
            .await
            .map_err(kernel_error)?;
        Ok(Self { nodes, facts })
    }

    /// The promises of a part, without the steps the model put beside them.
    fn lines(&self, part: &str) -> impl Iterator<Item = (LineKind, &Obligation)> {
        let first = format!("{part}:");
        self.nodes.iter().filter_map(move |line| {
            let kind = LineKind::of_obligation(&line.1.type_uri)?;
            let own =
                line.1.node_key.starts_with(&first) && line.1.type_uri == kind.composed_type();
            own.then_some((kind, line))
        })
    }

    /// The things a part lends, each with whether it has seen this event.
    fn loans<'a>(&'a self, part: &str, event: &'a str) -> impl Iterator<Item = bool> + 'a {
        let records = claimed_records(&self.facts);
        let lent: Vec<&Obligation> = (self.lines(part))
            .filter(|(kind, _)| *kind == LineKind::Rental)
            .map(|(_, line)| line)
            .collect();
        lent.into_iter().map(move |(id, _)| {
            let record = records.get(id.as_str());
            record.is_some()
                && (self.facts.iter().map(|stored| &stored.attestation))
                    .filter(|fact| fact.attestation_type == event)
                    .any(|fact| view::<AboutRental>(&fact.evidence).rental_id.as_ref() == record)
        })
    }

    /// Whether everything a part lends has seen this event. A part that lends nothing never has.
    fn loans_saw(&self, part: &str, event: &str) -> bool {
        let mut loans = self.loans(part, event).peekable();
        loans.peek().is_some() && loans.all(|saw| saw)
    }

    fn any_loan_saw(&self, part: &str, event: &str) -> bool {
        self.loans(part, event).any(|saw| saw)
    }

    /// Whether a part has reached the moment a condition names.
    fn meets(&self, part: &str, condition: &str) -> bool {
        let mut lines = self.lines(part).peekable();
        if lines.peek().is_none() {
            return false;
        }
        match condition {
            "returned" => self.loans_saw(part, RENTAL_RETURNED),
            "damaged" => self.any_loan_saw(part, RENTAL_DAMAGED),
            "started" if self.lends(part) => self.loans_saw(part, RENTAL_HANDED_OVER),
            "started" => {
                let mut access = lines
                    .filter(|(kind, _)| *kind == LineKind::Access)
                    .peekable();
                access.peek().is_some() && access.all(|(_, (id, _))| self.saw(id, ACCESS_GRANTED))
            }
            _ => lines.all(|(_, (_, node))| node.state == ObligationState::Satisfied),
        }
    }

    fn saw(&self, obligation: &str, event: &str) -> bool {
        (self.facts.iter().map(|stored| &stored.attestation))
            .any(|fact| fact.obligation_id == obligation && fact.attestation_type == event)
    }

    fn lends(&self, part: &str) -> bool {
        self.lines(part).any(|(kind, _)| kind == LineKind::Rental)
    }

    fn knows(&self, key: &str) -> bool {
        (self.facts.iter()).any(|stored| stored.attestation.idempotency_key == key)
    }
}

/// One line of a part that ends because another part ended.
struct End<'a> {
    part: String,
    because_of: String,
    kind: LineKind,
    line: &'a Obligation,
    key: String,
}

/// The next line that has to end: access and metered use of a part that ends with a loan that is back. What was delivered,
/// booked, provided or lent stays as agreed.
fn next_end<'a>(state: &'a State, graph: &RelationGraph, order: &str) -> Option<End<'a>> {
    for back in &graph.instances {
        if !state.loans_saw(back, RENTAL_RETURNED) {
            continue;
        }
        let Ok(plan) = graph.reversal_plan(back) else {
            continue;
        };
        let ended: BTreeSet<&String> = plan.cascade_reverse.union(&plan.terminate).collect();
        for part in ended.into_iter().filter(|part| *part != back) {
            for (kind, line) in state.lines(part) {
                let key = format!("order:{order}:part:{part}:ended:{}", line.1.node_key);
                if matches!(kind, LineKind::Access | LineKind::Usage) && !state.knows(&key) {
                    return Some(End {
                        part: part.clone(),
                        because_of: back.clone(),
                        kind,
                        line,
                        key,
                    });
                }
            }
        }
    }
    None
}

/// Take the access of the line back, whether it has started or still waits, and settle what the line promised.
async fn end(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    state: &State,
    end: End<'_>,
) -> Result<()> {
    let order = order_of(agreement);
    let (id, node) = end.line;
    if end.kind == LineKind::Access
        && let Some(right) = claimed_records(&state.facts).get(id.as_str())
    {
        for revoked in revoke_entitlements(&mut *conn, tenant, order, Some(right)).await? {
            let taken_back = Written {
                event: "access.revoke",
                key: format!(
                    "order:{order}:access:{}:revoke:{}",
                    revoked.id, revoked.revision
                ),
                evidence: revoked.evidence("revoke"),
            };
            note(&mut *conn, tenant, agreement, end.line, false, taken_back).await?;
        }
    }
    let fact = Written {
        event: PART_ENDED,
        evidence: json!({"part": end.part, "because": end.because_of, "line": node.node_key}),
        key: end.key,
    };
    note(conn, tenant, agreement, end.line, true, fact).await
}

/// The name of the record of a further line on a window that a line of the order stands for already.
pub(crate) fn shared_window(window: &str, line: &str) -> String {
    format!("{window}#{line}")
}

/// The window a record of a booked line is about.
pub(crate) fn window_of(record: &str) -> &str {
    record.split_once('#').map_or(record, |(window, _)| window)
}

impl State {
    /// The windows the booked lines of a composition stand for, each with whether the line is still to be provided.
    fn booked(&self) -> Vec<(String, bool)> {
        let records = claimed_records(&self.facts);
        let promise = LineKind::Capacity.composed_type();
        (self.nodes.iter())
            .filter(|(_, node)| node.type_uri == promise)
            .filter_map(|(id, node)| {
                let window = window_of(records.get(id.as_str())?).to_owned();
                Some((window, is_open(node.state)))
            })
            .collect()
    }
}

/// Whether a booked line of the order still needs a window, so that a loan which is back does not free it.
pub(crate) async fn still_booked(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: Option<&Agreement>,
    window: &str,
) -> Result<bool> {
    let Some(agreement) = agreement else {
        return Ok(false);
    };
    let state = State::read(conn, tenant, agreement).await?;
    Ok((state.booked().iter()).any(|(booked, open)| *open && booked == window))
}

/// Free the windows several lines of an order shared, once the last of these lines has ended.
pub(super) async fn free_unused(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<()> {
    let order = order_of(agreement);
    let mut users = State::read(&mut *conn, tenant, agreement).await?.booked();
    for rental in list_rentals_for_order(&mut *conn, tenant, order).await? {
        let back = matches!(rental.state.as_str(), "returned" | "closed");
        users.extend(rental.allocation_id.map(|window| (window, !back)));
    }
    let shared = |window: &String| users.iter().filter(|(one, _)| one == window).count() > 1;
    let needed = |window: &String| users.iter().any(|(one, open)| *open && one == window);
    let unused: BTreeSet<&String> = (users.iter().map(|(window, _)| window))
        .filter(|window| shared(window) && !needed(window))
        .collect();
    let mut held = Vec::new();
    for window in unused {
        if holder(&mut *conn, tenant, window).await?.as_deref() == Some(order) {
            held.push(window.clone());
        }
    }
    capacity::release(conn, tenant, &held).await.map(drop)
}

/// The next part whose conditions hold and that the agreement does not have yet. One about a part the buyer did not take
/// never holds.
fn next_part<'a>(state: &State, agreed: &'a Agreed) -> Option<&'a str> {
    let conditions = |part: &str| {
        (agreed.relations.iter())
            .filter(move |one| one.kind == RelationKind::Conditional && one.to == part)
            .collect::<Vec<_>>()
    };
    let due = |part: &&str| {
        state.lines(part).next().is_none()
            && conditions(part).iter().all(|one| {
                let condition = one.condition.as_deref().unwrap_or_default();
                state.meets(&one.from, condition)
            })
    };
    let mut later = (agreed.relations.iter())
        .filter(|one| one.kind == RelationKind::Conditional)
        .map(|one| one.to.as_str());
    later.find(due)
}

/// Give the agreement a part that comes with a fact. Its access belongs to the buyer and starts as soon as the order gives
/// any; it lasts as the offer said when the order was placed.
async fn add(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    (agreed, part): (&Agreed, &str),
    document: &Value,
) -> Result<()> {
    let order = order_of(agreement);
    let nodes: Vec<ObligationNode> = (agreed.model.definition.obligations.iter())
        .filter(|node| relations::is_in(&node.node_key, part))
        .cloned()
        .collect();
    let delta = AmendmentDelta {
        added_obligations: nodes,
        ..AmendmentDelta::default()
    };
    amend(
        &mut *conn,
        tenant,
        agreement,
        delta,
        format!("order:{order}:part:{part}:added"),
    )
    .await?;
    let state = State::read(&mut *conn, tenant, agreement).await?;
    let access: Vec<&Obligation> = (state.lines(part))
        .filter(|(kind, _)| *kind == LineKind::Access)
        .map(|(_, line)| line)
        .collect();
    if access.is_empty() {
        return count_open(conn, tenant, agreement).await.map(drop);
    }
    let Some(sold) = SoldOnce::of(&mut *conn, tenant, document).await? else {
        return Err(conflict("The offer this order was sold as is gone"));
    };
    let holder = buyer(agreement);
    let now = economic_time::seconds(&mut *conn, tenant).await?;
    for line in access {
        let name = &line.1.node_key;
        let Some((subject, terms)) = sold.access(name)? else {
            continue;
        };
        let (from, until, uses) = terms.span(now);
        let id = right_of_line(order, name);
        let right = grant_entitlement(
            &mut *conn, tenant, &id, order, &subject, holder, false, from, until, uses,
        )
        .await?;
        stand_for(&mut *conn, tenant, agreement, line, &right.id).await?;
        let granted = Written {
            event: "access.grant",
            key: format!("order:{order}:access:{}:grant:{}", right.id, right.revision),
            evidence: right.evidence("grant"),
        };
        note(&mut *conn, tenant, agreement, line, false, granted).await?;
    }
    count_open(&mut *conn, tenant, agreement).await?;
    if unlocks(document) {
        unlock(conn, tenant, order).await?;
    }
    Ok(())
}

/// Bring the parts of an order in line with what has happened to the others. Returns whether anything changed. The caller
/// holds the order.
pub(crate) async fn follow(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<bool> {
    let Some(agreed) = agreed(&mut *conn, tenant, agreement).await? else {
        return Ok(false);
    };
    let graph = agreed.graph();
    let order = order_of(agreement);
    let mut document = None;
    loop {
        let state = State::read(&mut *conn, tenant, agreement).await?;
        let (ends, comes) = (next_end(&state, &graph, order), next_part(&state, &agreed));
        if ends.is_none() && comes.is_none() {
            return Ok(document.is_some());
        }
        if document.is_none() {
            // An order that is over gave everything back already.
            let placed = find_order_document(&mut *conn, tenant, order).await?;
            let Some(placed) = placed.filter(|placed| !over(placed)) else {
                return Ok(false);
            };
            ensure_merchant(&mut *conn, tenant).await?;
            document = Some(placed);
        }
        if let Some(due) = ends {
            end(&mut *conn, tenant, agreement, &state, due).await?;
        } else if let (Some(part), Some(document)) = (comes, &document) {
            add(&mut *conn, tenant, agreement, (&agreed, part), document).await?;
        }
    }
}
