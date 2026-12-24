//! What a fact about one part of a composed order means for its other parts. The relations of the published model say it: what ends when a lent thing is back, and what comes only then.
//!
//! The state decides, not the fact that brought it: every effect is written once under a key of its own, so a call that was
//! lost is made up by the next fact, and a second worker finds nothing left to do.
use super::facts::{
    Obligation, Written, amend, claim_of, claimed_records, count_open, is_open, note, obligations,
    stand_for,
};
use super::{buyer, capacity, ensure_merchant, kernel_error};
use crate::modular_commerce::relations::{self, is_in};
use crate::modular_commerce::sale::SoldOnce;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::document::{lenient, view};
use veyndo_core::{Result, bad, conflict, economic_time};
use veyndo_host::model_relations::{
    Composition, ModelRelation, OpenParts, RelationGraph, RelationKind,
};
use veyndo_inventory::store::allocations::holder;
use veyndo_kernel::binding::{Agreement, ModelLock};
use veyndo_kernel::effects::RecordedAttestation;
use veyndo_kernel::obligation_dag::{ObligationEdge, ObligationNode, ObligationState};
use veyndo_kernel::store::{AmendmentDelta, PgKernelStore};
use veyndo_orders::domain::access_unlock::unlocks;
use veyndo_orders::domain::entitlements::right_of_line;
use veyndo_orders::domain::kernel_steps::{
    ACCESS_GRANTED, LineKind, RENTAL_DAMAGED, RENTAL_HANDED_OVER, RENTAL_RETURNED, USAGE_BILLED,
    is_start_of_loan,
};
use veyndo_orders::domain::returns::{Quantity, SoldLine, sold_lines};
use veyndo_orders::domain::shown_facts::over;
use veyndo_orders::ports::{EndingPart, Leaving, order_of};
use veyndo_orders::service::access::unlock;
use veyndo_orders::store::commerce_models::{
    grant_entitlement, list_rentals_for_order, revoke_entitlements,
};
use veyndo_orders::store::payment_ledger::find_order_document;

/// The fact that a part ended because another one did.
const PART_ENDED: &str = "part.ended";
/// The fact that a part was withdrawn, or went with one that was. What waits for it does not wait any more.
const PART_WITHDRAWN: &str = "part.withdrawn";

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
    pub says: Composition,
    /// The parts of the agreement: the ones the buyer took, and those that come later.
    parts: BTreeSet<String>,
}

impl Agreed {
    /// The statements about parts of this order, those of an inner composition among them. One about a part the buyer did
    /// not take says nothing here.
    fn graph(&self) -> RelationGraph {
        let holds = |around: &&String| self.parts.iter().any(|part| is_in(part, around));
        let around = self.says.opened.iter().filter(holds);
        let instances: BTreeSet<String> = self.parts.iter().chain(around).cloned().collect();
        let here =
            |one: &&ModelRelation| instances.contains(&one.from) && instances.contains(&one.to);
        RelationGraph {
            relations: self.says.relations.iter().filter(here).cloned().collect(),
            instances,
        }
    }
}

/// Read what the model of an agreement says; nothing for a model that says nothing beside an order of its parts.
pub(super) async fn agreed(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<Option<Agreed>> {
    let agreed = composed(conn, tenant, agreement).await?;
    let more = |one: &Agreed| one.says.relations.iter().any(|one| one.kind.is_more());
    Ok(agreed.filter(more))
}

/// Read the parts of an agreement; nothing for a model that has none.
async fn composed(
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
    let says = relations::composition(&model.definition.parameters)?;
    let parts: BTreeSet<String> = match taken {
        Some(taken) => {
            let later = says.open().later;
            let comes = later.iter().flat_map(|part| says.behind(part));
            comes.map(str::to_owned).chain(taken).collect()
        }
        None => says.parts.clone(),
    };
    if parts.is_empty() {
        return Ok(None);
    }
    Ok(Some(Agreed { model, says, parts }))
}

/// What the agreement of an order holds right now.
struct State {
    nodes: Vec<Obligation>,
    facts: Vec<RecordedAttestation>,
    /// What the offer left open, where somebody asks for its parts.
    open: OpenParts,
}

impl State {
    async fn read(conn: &mut PgConnection, tenant: &str, agreement: &Agreement) -> Result<Self> {
        let nodes = obligations(&mut *conn, tenant, agreement).await?;
        let facts = PgKernelStore::list_attestations_in_conn(conn, tenant, &agreement.id)
            .await
            .map_err(kernel_error)?;
        Ok(Self {
            nodes,
            facts,
            open: OpenParts::default(),
        })
    }

    /// The same for the parts of this composition.
    async fn of(
        conn: &mut PgConnection,
        tenant: &str,
        (agreement, agreed): (&Agreement, &Agreed),
    ) -> Result<Self> {
        Ok(Self {
            open: agreed.says.open(),
            ..Self::read(conn, tenant, agreement).await?
        })
    }

    /// The promises of a part, without the steps the model put beside them.
    fn lines(&self, part: &str) -> impl Iterator<Item = (LineKind, &Obligation)> {
        let part = part.to_owned();
        self.nodes.iter().filter_map(move |line| {
            let kind = LineKind::of_obligation(&line.1.type_uri)?;
            let own =
                self.open.holds(&part, &line.1.node_key) && line.1.type_uri == kind.composed_type();
            own.then_some((kind, line))
        })
    }

    /// The promises a condition counts. What was withdrawn is no part of an inner composition any more, as long as
    /// something else is left of it.
    fn counted(&self, part: &str) -> Vec<(LineKind, &Obligation)> {
        let (gone, left): (Vec<_>, Vec<_>) =
            (self.lines(part)).partition(|(_, (id, _))| self.saw(id, PART_WITHDRAWN));
        if left.is_empty() { gone } else { left }
    }

    /// Whether everything that was bought of an inner composition has ended or was withdrawn.
    fn is_over(&self, part: &str) -> bool {
        let mut lines = self.lines(part).peekable();
        lines.peek().is_some()
            && lines.all(|(_, (id, _))| self.saw(id, PART_ENDED) || self.saw(id, PART_WITHDRAWN))
    }

    /// The things a part lends, each with whether it has seen this event.
    fn loans<'a>(&'a self, part: &str, event: &'a str) -> impl Iterator<Item = bool> + 'a {
        let records = claimed_records(&self.facts);
        let lent: Vec<&Obligation> = (self.counted(part).into_iter())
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
        let mut lines = self.counted(part).into_iter();
        if lines.len() == 0 {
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
            _ => lines.all(|(_, (id, node))| {
                node.state == ObligationState::Satisfied && !self.saw(id, PART_WITHDRAWN)
            }),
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
        for named in ended.into_iter().filter(|part| *part != back) {
            for (kind, line) in state.lines(named) {
                // An inner composition ends part by part.
                let own = graph.behind(named).into_iter();
                let mut own = own.filter(|part| is_in(&line.1.node_key, part));
                let Some(part) = own.next() else { continue };
                let key = format!("order:{order}:part:{part}:ended:{}", line.1.node_key);
                if matches!(kind, LineKind::Access | LineKind::Usage)
                    && !state.knows(&key)
                    && !state.saw(&line.0, PART_WITHDRAWN)
                {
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
    let node = &end.line.1;
    if end.kind == LineKind::Access {
        take_back(&mut *conn, tenant, agreement, state, end.line).await?;
    }
    let fact = Written {
        event: PART_ENDED,
        evidence: json!({"part": end.part, "because": end.because_of, "line": node.node_key}),
        key: end.key,
    };
    note(conn, tenant, agreement, end.line, true, fact).await
}

/// Revoke the right an access line gave or promised.
async fn take_back(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    state: &State,
    line: &Obligation,
) -> Result<()> {
    let order = order_of(agreement);
    let records = claimed_records(&state.facts);
    let Some(right) = records.get(line.0.as_str()) else {
        return Ok(());
    };
    for revoked in revoke_entitlements(&mut *conn, tenant, order, Some(right)).await? {
        let taken_back = Written {
            event: "access.revoke",
            key: format!(
                "order:{order}:access:{}:revoke:{}",
                revoked.id, revoked.revision
            ),
            evidence: revoked.evidence("revoke"),
        };
        note(&mut *conn, tenant, agreement, line, false, taken_back).await?;
    }
    Ok(())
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
    /// The windows the booked lines of a composition stand for.
    fn booked(&self) -> Vec<Booked> {
        let records = claimed_records(&self.facts);
        let promise = LineKind::Capacity.composed_type();
        (self.nodes.iter())
            .filter(|(_, node)| node.type_uri == promise)
            .filter_map(|(id, node)| {
                let withdrawn = self.saw(id, PART_WITHDRAWN);
                Some(Booked {
                    window: window_of(records.get(id.as_str())?).to_owned(),
                    // The step of a withdrawn part stays open while it waits for another part, and nobody comes any more.
                    needed: is_open(node.state) && !withdrawn,
                    withdrawn,
                })
            })
            .collect()
    }

    /// The loans of withdrawn parts, by their records.
    fn withdrawn_loans(&self) -> BTreeSet<String> {
        let promise = LineKind::Rental.composed_type();
        let withdrawn =
            |(id, node): &&Obligation| node.type_uri == promise && self.saw(id, PART_WITHDRAWN);
        let records = claimed_records(&self.facts);
        (self.nodes.iter().filter(withdrawn))
            .filter_map(|(id, _)| records.get(id.as_str()).cloned())
            .collect()
    }
}

/// One use of a time window by a line of an order.
struct Booked {
    window: String,
    /// Whether the line still needs the window.
    needed: bool,
    withdrawn: bool,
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
    Ok((state.booked().iter()).any(|line| line.needed && line.window == window))
}

/// Free the windows no line of an order needs any more: those several lines shared, once the last of them has ended, and
/// those of withdrawn parts.
pub(super) async fn free_unused(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<()> {
    let order = order_of(agreement);
    let state = State::read(&mut *conn, tenant, agreement).await?;
    let (mut users, gone) = (state.booked(), state.withdrawn_loans());
    for rental in list_rentals_for_order(&mut *conn, tenant, order).await? {
        let withdrawn = gone.contains(&rental.id);
        let back = matches!(rental.state.as_str(), "returned" | "closed");
        users.extend(rental.allocation_id.map(|window| Booked {
            window,
            needed: !back && !withdrawn,
            withdrawn,
        }));
    }
    let of = |window: &str| {
        let window = window.to_owned();
        users.iter().filter(move |line| line.window == window)
    };
    let free = |window: &&String| {
        let several = of(window).count() > 1 || of(window).any(|line| line.withdrawn);
        several && !of(window).any(|line| line.needed)
    };
    let unused: BTreeSet<&String> = users.iter().map(|line| &line.window).filter(free).collect();
    let mut held = Vec::new();
    for window in unused {
        if holder(&mut *conn, tenant, window).await?.as_deref() == Some(order) {
            held.push(window.clone());
        }
    }
    capacity::release(conn, tenant, &held).await.map(drop)
}

/// The next part whose conditions hold and that the agreement does not have yet. One about a part the buyer did not take
/// never holds, and an inner composition that is over gets nothing more.
fn next_part<'a>(state: &State, agreed: &'a Agreed) -> Option<&'a str> {
    let conditions = |part: &str| {
        (agreed.says.relations.iter())
            .filter(move |one| one.kind == RelationKind::Conditional && one.to == part)
            .collect::<Vec<_>>()
    };
    let around = |part: &str| {
        let part = part.to_owned();
        (agreed.says.opened.iter()).filter(move |around| is_in(&part, around))
    };
    let due = |part: &&str| {
        state.lines(part).next().is_none()
            && !around(part).any(|around| state.is_over(around))
            && conditions(part).iter().all(|one| {
                let condition = one.condition.as_deref().unwrap_or_default();
                state.meets(&one.from, condition)
            })
    };
    let mut later = (agreed.says.relations.iter())
        .filter(|one| one.kind == RelationKind::Conditional)
        .map(|one| one.to.as_str());
    later.find(due)
}

/// Give the agreement a part that comes with a fact, in its own order if it is a composition. Its access belongs to the
/// buyer and starts as soon as the order gives any; it lasts as the offer said when the order was placed.
async fn add(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    (agreed, part): (&Agreed, &str),
    document: &Value,
) -> Result<()> {
    let order = order_of(agreement);
    let open = agreed.says.open();
    let model = &agreed.model.definition;
    let comes = |node: &str| open.holds(part, node);
    let nodes: Vec<ObligationNode> = (model.obligations.iter())
        .filter(|node| comes(&node.node_key))
        .cloned()
        .collect();
    let edges: Vec<ObligationEdge> = (model.edges.iter())
        .filter(|edge| comes(&edge.from_node) && comes(&edge.to_node))
        .cloned()
        .collect();
    let delta = AmendmentDelta {
        added_obligations: nodes,
        added_edges: edges,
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
    let state = State::of(&mut *conn, tenant, (agreement, agreed)).await?;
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
        let state = State::of(&mut *conn, tenant, (agreement, &agreed)).await?;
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

impl State {
    /// Whether a part has begun to give what it promises: a loan was handed over, a right started, something was measured
    /// or billed, or a line is done.
    fn has_begun(&self, part: &str, measured: bool) -> bool {
        self.any_loan_saw(part, RENTAL_HANDED_OVER)
            || self.lines(part).any(|(kind, (id, node))| match kind {
                LineKind::Access => self.saw(id, ACCESS_GRANTED),
                // It could be used until the loan came back that ended it.
                LineKind::Usage => {
                    measured || self.saw(id, USAGE_BILLED) || self.saw(id, PART_ENDED)
                }
                LineKind::Rental => false,
                _ => node.state == ObligationState::Satisfied,
            })
    }

    /// Whether the buyer can use a part right now: its access was granted, or its use is measured and billed.
    fn is_open_to_use(&self, part: &str) -> bool {
        self.lines(part).any(|(kind, (id, node))| match kind {
            LineKind::Access => self.saw(id, ACCESS_GRANTED),
            LineKind::Usage => node.state == ObligationState::Ready,
            _ => false,
        })
    }

    /// Whether the buyer has something a part lent.
    fn is_out(&self, part: &str) -> bool {
        (self
            .loans(part, RENTAL_HANDED_OVER)
            .zip(self.loans(part, RENTAL_RETURNED)))
        .any(|(left, back)| left && !back)
    }

    /// The loans of a part that never left the shop.
    fn kept(&self, part: &str) -> Vec<String> {
        let records = claimed_records(&self.facts);
        let lent = (self.counted(part).into_iter()).filter(|(kind, _)| *kind == LineKind::Rental);
        (lent.zip(self.loans(part, RENTAL_HANDED_OVER)))
            .filter(|(_, left)| !left)
            .filter_map(|((_, (id, _)), _)| records.get(id.as_str()).cloned())
            .collect()
    }
}

/// The parts of an order that end when something leaves it.
pub(super) async fn ending(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    (order, leaving): (&Value, Leaving<'_>),
) -> Result<Vec<EndingPart>> {
    let Some(agreed) = composed(&mut *conn, tenant, agreement).await? else {
        return match leaving {
            Leaving::Articles(_) => Ok(Vec::new()),
            Leaving::Part(_) => Err(conflict("The order was not sold as an offer with parts")),
        };
    };
    let graph = agreed.graph();
    let sold = sold_lines(order);
    let of = |part: &str| {
        let part = part.to_owned();
        (sold.iter()).filter(move |line| is_in(&line.line, &part) && line.left > 0)
    };
    let named: Vec<&str> = match leaving {
        Leaving::Part(part) => {
            if !graph.instances.contains(part) {
                return Err(bad("The order has no such part"));
            }
            if of(part).next().is_none() {
                return Err(conflict("Nothing is left of this part of the order"));
            }
            vec![part]
        }
        Leaving::Articles(pieces) => {
            let whole = |line: &SoldLine| {
                let named =
                    |piece: &Quantity| piece.id == line.article && piece.quantity == line.left;
                !line.shared && pieces.iter().any(named)
            };
            (agreed.parts.iter().map(String::as_str))
                .filter(|part| of(part).next().is_some() && of(part).all(whole))
                .collect()
        }
    };
    if named.is_empty() {
        return Ok(Vec::new());
    }
    let state = State::of(&mut *conn, tenant, (agreement, &agreed)).await?;
    let measured = PgKernelStore::metered_subjects_in_conn(&mut *conn, tenant, &agreement.id)
        .await
        .map_err(kernel_error)?;
    let begun = |part: &&String| state.has_begun(part, !measured.is_empty());
    let begun: BTreeSet<String> = agreed.parts.iter().filter(begun).cloned().collect();
    // Withdrawn before, or added by a fact and never bought.
    let empty = |part: &&String| of(part).next().is_none();
    let empty: BTreeSet<String> = agreed.parts.iter().filter(empty).cloned().collect();
    let found = graph.withdrawal(&named, &begun, &empty);
    let refunded = (found.withdrawn.into_iter()).map(|(part, because)| (part, because, true));
    let ended = (found.ended.into_iter()).map(|(part, because)| (part, Some(because), false));
    let over = |part: &str| (state.lines(part)).all(|(_, line)| state.saw(&line.0, PART_ENDED));
    let mut parts = Vec::new();
    for (part, because, refunded) in refunded.chain(ended) {
        // What was withdrawn before does not go again, and what has ended does not end again.
        if of(&part).next().is_none() || !refunded && over(&part) {
            continue;
        }
        if refunded && of(&part).any(|line| line.shared) {
            return Err(conflict(
                "Two parts of this order were sold as the same product; withdraw the whole order",
            ));
        }
        parts.push(EndingPart {
            started: begun.contains(&part),
            out: state.is_out(&part),
            articles: of(&part).map(|line| line.article.clone()).collect(),
            kept: state.kept(&part),
            because,
            refunded,
            part,
        });
    }
    parts.sort_by_key(|one| (one.because.is_some(), !one.refunded));
    Ok(parts)
}

/// Take back the access of parts that end.
pub(super) async fn stop_access(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    parts: &[EndingPart],
) -> Result<()> {
    let state = State::read(&mut *conn, tenant, agreement).await?;
    for one in parts {
        let access = (state.lines(&one.part)).filter(|(kind, _)| *kind == LineKind::Access);
        for (_, line) in access {
            take_back(&mut *conn, tenant, agreement, &state, line).await?;
        }
    }
    Ok(())
}

/// Settle what is left of parts that end, so that what waits for them goes on, and free the times nobody needs any more.
pub(super) async fn end_all(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    parts: &[EndingPart],
) -> Result<()> {
    if parts.is_empty() {
        return Ok(());
    }
    ensure_merchant(&mut *conn, tenant).await?;
    let order = order_of(agreement);
    let state = State::read(&mut *conn, tenant, agreement).await?;
    for one in parts {
        let event = if one.refunded {
            PART_WITHDRAWN
        } else {
            PART_ENDED
        };
        let own = (state.nodes.iter()).filter(|line| is_in(&line.1.node_key, &one.part));
        for line in own {
            let name = &line.1.node_key;
            let fact = Written {
                event,
                evidence: json!({"part": one.part, "because": one.because, "line": name, "started": one.started}),
                key: format!("order:{order}:{event}:{name}"),
            };
            note(&mut *conn, tenant, agreement, line, true, fact).await?;
        }
    }
    free_unused(&mut *conn, tenant, agreement).await?;
    // What is over can be what a part waited for that comes only then.
    follow(conn, tenant, agreement).await.map(drop)
}

/// How one part of an order stands.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PartStanding {
    pub(crate) part: String,
    /// The promises and steps of the part in the agreement.
    pub(crate) lines: Vec<String>,
    /// `waiting`, `running`, `fulfilled`, `ended` or `withdrawn`.
    pub(crate) state: &'static str,
    /// When the part ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    since: Option<String>,
    /// The part it ended with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) because: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Because {
    because: Option<String>,
}

/// The parts an order was sold with, or got later, as they stand; none for an offer without parts.
pub(crate) async fn standing(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<Vec<PartStanding>> {
    let Some(agreed) = composed(&mut *conn, tenant, agreement).await? else {
        return Ok(Vec::new());
    };
    let state = State::of(&mut *conn, tenant, (agreement, &agreed)).await?;
    let measured = !PgKernelStore::metered_subjects_in_conn(conn, tenant, &agreement.id)
        .await
        .map_err(kernel_error)?
        .is_empty();
    let stands = |part: &String| {
        let own: Vec<&Obligation> = (state.nodes.iter())
            .filter(|(_, node)| is_in(&node.node_key, part))
            .collect();
        // A part that comes only with a fact is not there before it.
        let first = own.first()?;
        let end = |event: &str| {
            (state.facts.iter()).find(|stored| {
                stored.attestation.obligation_id == first.0
                    && stored.attestation.attestation_type == event
            })
        };
        let withdrawn = end(PART_WITHDRAWN);
        let over = withdrawn.or_else(|| end(PART_ENDED));
        let done = |line: &&Obligation| line.1.state == ObligationState::Satisfied;
        Some(PartStanding {
            part: part.clone(),
            lines: own.iter().map(|(_, node)| node.node_key.clone()).collect(),
            state: if withdrawn.is_some() {
                "withdrawn"
            } else if over.is_some() {
                "ended"
            } else if state.is_open_to_use(part) {
                // Granted access is done for the agreement, not for the buyer.
                "running"
            } else if own.iter().all(done) {
                "fulfilled"
            } else if state.has_begun(part, measured) {
                "running"
            } else {
                "waiting"
            },
            since: over.map(|stored| stored.recorded_at.clone()),
            because: over.and_then(|stored| view::<Because>(&stored.attestation.evidence).because),
        })
    };
    Ok(agreed.parts.iter().filter_map(stands).collect())
}

/// What a buyer reads about an access right beside its state.
#[derive(Clone, Debug, Default)]
pub(crate) struct RightStanding {
    /// The parts whose step comes first, each with whether its handover is enough.
    pub(crate) waits_for: Vec<(String, bool)>,
    pub(crate) ended_at: Option<i64>,
    /// The part the right ended with.
    pub(crate) ended_with: Option<String>,
}

/// What rights wait for or ended with, by their IDs. `rights` names each right with its order.
pub(crate) async fn standing_of_rights(
    conn: &mut PgConnection,
    tenant: &str,
    rights: &[(&str, &str)],
) -> Result<BTreeMap<String, RightStanding>> {
    let claims: BTreeMap<String, (&str, &str)> = (rights.iter())
        .map(|(order, right)| (claim_of(order, right), (*order, *right)))
        .collect();
    let keys: Vec<String> = claims.keys().cloned().collect();
    let ends = [PART_ENDED, PART_WITHDRAWN, "access.revoke"].map(str::to_owned);
    let found = PgKernelStore::standing_of_claims_in_conn(conn, tenant, &keys, &ends)
        .await
        .map_err(kernel_error)?;
    Ok((found.into_iter())
        .filter_map(|one| {
            let (order, right) = *claims.get(&one.claim)?;
            let own = right.strip_prefix(&right_of_line(order, ""));
            let before = |step: &String| {
                let part = part_before(step, own.unwrap_or_default())?;
                Some((part.to_owned(), is_start_of_loan(step)))
            };
            let mut waits_for: Vec<(String, bool)> = Vec::new();
            for step in one.waits_for.iter().filter_map(before) {
                if !waits_for.contains(&step) {
                    waits_for.push(step);
                }
            }
            let standing = RightStanding {
                waits_for,
                ended_at: one.ended_at,
                ended_with: one.because,
            };
            Some((right.to_owned(), standing))
        })
        .collect())
}

/// The part a step belongs to, for a line outside of it. Within one composition that is one of its parts, and for
/// everything else the composition as a whole.
fn part_before<'a>(step: &'a str, line: &str) -> Option<&'a str> {
    let mut parts = step.match_indices(':').map(|(end, _)| &step[..end]);
    parts.find(|part| !is_in(line, part))
}

/// Whether the part an obligation belongs to was withdrawn.
pub(super) async fn is_withdrawn(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
    obligation: &str,
) -> Result<bool> {
    let facts = PgKernelStore::list_attestations_in_conn(conn, tenant, &agreement.id)
        .await
        .map_err(kernel_error)?;
    Ok((facts.iter().map(|stored| &stored.attestation))
        .any(|fact| fact.obligation_id == obligation && fact.attestation_type == PART_WITHDRAWN))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Gone {
    started: bool,
}

/// Whether every metered line of an agreement was withdrawn before anything was measured, so that no base fee is owed for
/// the days it stood.
pub(crate) async fn never_used(
    conn: &mut PgConnection,
    tenant: &str,
    agreement: &Agreement,
) -> Result<bool> {
    let state = State::read(conn, tenant, agreement).await?;
    let promise = LineKind::Usage.composed_type();
    let unused = |id: &str| {
        (state.facts.iter().map(|stored| &stored.attestation))
            .filter(|fact| fact.obligation_id == id && fact.attestation_type == PART_WITHDRAWN)
            .any(|fact| !view::<Gone>(&fact.evidence).started)
    };
    let mut metered = (state.nodes.iter()).filter(|(_, node)| node.type_uri == promise);
    let mut any = metered.clone();
    Ok(any.next().is_some() && metered.all(|(id, _)| unused(id)))
}
