//! Relations between the parts of a composed model: stored with the model, covered by its digest and carried out as edges between the obligations of the parts. The one place that says which relations this server carries out, and why not.
use super::offer_versions::MAX_DAYS;
use super::sale::admit_overall_price;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::document_release::input;
use veyndo_core::{Error, Result, bad};
use veyndo_host::composition::{ModelDefinition, ParameterSpec};
pub(crate) use veyndo_host::model_relations::is_in;
use veyndo_host::model_relations::{
    CompensationPolicy, Composition, GroupShare, ModelRelation, OpenParts, RelationGraph,
    RelationKind, TemporalAnchor, shared_bookings,
};
use veyndo_host::profile::{BusinessModelProfile, CommitmentSpec, joined_lines};
use veyndo_kernel::binding::{ModelDefinition as KernelModel, ModelLock};
use veyndo_kernel::obligation_dag::{ObligationEdge, ObligationNode};
use veyndo_kernel::references::reference;
use veyndo_kernel::traits::canonical_sha256;
use veyndo_orders::domain::kernel_steps::{HAND_OVER_RENTAL, LineKind, start_of_loan};

/// The value of a composed definition that holds its relations.
pub(crate) const RELATIONS: &str = "relations";
/// The value of a composed definition that names its parts.
pub(crate) const PARTS: &str = "composedOf";
const MAX_RELATIONS: usize = 256;
/// The facts a condition can ask for.
pub(crate) const CONDITIONS: [&str; 4] = ["started", "returned", "damaged", "fulfilled"];

/// Keep what a composition states about its parts in its definition.
pub(super) fn state(
    definition: &mut ModelDefinition,
    relations: &[ModelRelation],
    renewing: &BTreeSet<String>,
) -> Result<Judgement> {
    let judged = judge(&Parts::of(&definition.values)?, relations, renewing);
    judged.admit()?;
    if relations.is_empty() {
        return Ok(judged);
    }
    definition.parameters.insert(
        RELATIONS.into(),
        ParameterSpec {
            value_type: "array".into(),
            required: true,
            unit: None,
            default: None,
        },
    );
    definition.values.insert(RELATIONS.into(), json!(relations));
    Ok(judged)
}

/// The parts of a definition or a published lock and what holds between them, also inside of a composition among them. It is
/// read as it stands: what was published before a rule was added keeps working.
pub(crate) fn composition(parameters: &BTreeMap<String, Value>) -> Result<Composition> {
    Composition::of(&|name| parameters.get(name)).map_err(bad)
}

fn stated(value: Option<&Value>) -> Result<Vec<ModelRelation>> {
    value.map_or_else(
        || Ok(Vec::new()),
        |stated| serde_json::from_value(stated.clone()).map_err(|e| bad(e.to_string())),
    )
}

/// What a published composition leaves open until somebody buys it, which of its lines use one booking together, and what it
/// says about its parts.
pub(super) fn sold_with(
    parameters: &BTreeMap<String, Value>,
    lines: &[CommitmentSpec],
) -> Result<(OpenParts, Vec<Vec<String>>, Composition)> {
    let composition = composition(parameters)?;
    let booked = joined_lines(&composition.relations, lines);
    Ok((composition.open(), booked, composition))
}

/// The value of a lock made from another one that names what the order took.
const PARTS_TAKEN: &str = "partsTaken";
/// The value of such a lock that names the published one.
const SOLD_AS: &str = "soldAs";
/// What a composition states line by line.
const BY_LINE: [&str; 2] = ["priceProducts", "accessTerms"];

/// The lock behind the agreement of an order that chose between parts or that gets one later: the published one without the
/// parts the buyer did not take. It carries the name of the published version with these parts behind a plus sign, so equal
/// purchases share it, and it is a record that is never on sale.
pub(super) fn taken(published: &ModelLock, lines: &BTreeSet<&str>) -> Result<ModelLock> {
    let model = &published.definition;
    let parts = composition(&model.parameters)?.parts;
    let parts: BTreeSet<&String> = (parts.iter())
        .filter(|part| lines.iter().any(|line| is_in(line, part)))
        .collect();
    let holds = |line: &str| parts.iter().any(|part| is_in(line, part));
    let chosen = canonical_sha256(&(&published.digest, &parts)).map_err(bad)?;
    let version = format!("{}+parts.1.{}", published.version, &chosen[..16]);
    let mut parameters = model.parameters.clone();
    // The relations stay with the published version; a lock with a composition in it would be on sale.
    parameters.remove(PARTS);
    parameters.remove(RELATIONS);
    for name in BY_LINE {
        if let Some(Value::Object(stated)) = parameters.get_mut(name) {
            stated.retain(|line, _| holds(line));
        }
    }
    if let Some(Value::Array(stated)) = parameters.get_mut("commitments") {
        let line = |own: &Value| own.get("lineId").and_then(Value::as_str).is_some_and(holds);
        stated.retain(line);
    }
    parameters.insert(PARTS_TAKEN.into(), json!(parts));
    parameters.insert(SOLD_AS.into(), json!(published.id));
    let obligations = model.obligations.iter();
    let edges = model.edges.iter();
    let definition = KernelModel {
        model_id: model.model_id.clone(),
        version: version.clone(),
        required_capabilities: model.required_capabilities.clone(),
        parameters,
        obligations: obligations
            .filter(|node| holds(&node.node_key))
            .cloned()
            .collect(),
        edges: edges
            .filter(|edge| holds(&edge.from_node) && holds(&edge.to_node))
            .cloned()
            .collect(),
    };
    Ok(ModelLock {
        id: format!("{}@{version}", published.model_id),
        model_id: published.model_id.clone(),
        version,
        project_lock_digest: published.project_lock_digest.clone(),
        digest: canonical_sha256(&definition).map_err(bad)?,
        definition,
    })
}

/// What the lock of an agreement says about the version it was sold as and the parts it holds; nothing when it is the
/// published one.
pub(crate) fn sold_as(lock: &ModelLock) -> Option<(&str, BTreeSet<String>)> {
    let parameters = &lock.definition.parameters;
    let parts = parameters.get(PARTS_TAKEN)?.as_array()?;
    let parts = (parts.iter().filter_map(Value::as_str)).map(str::to_owned);
    Some((parameters.get(SOLD_AS)?.as_str()?, parts.collect()))
}

/// One part that waits for another, as the beginnings of the names of their lines.
struct Turn {
    from: String,
    to: String,
    /// Whether the start of `from` is enough; otherwise it has to be fulfilled.
    at_start: bool,
}

/// Which part waits for which. A part can be a composition itself; its own order holds inside of it.
fn order(
    parts: Option<&Value>,
    relations: Option<&Value>,
    within: &str,
    found: &mut Vec<Turn>,
) -> Result<()> {
    let relations = stated(relations)?;
    let ordered = relations.iter().filter(|one| one.orders());
    found.extend(ordered.map(|one| Turn {
        from: format!("{within}{}:", one.from),
        to: format!("{within}{}:", one.to),
        at_start: one.temporal_anchor == Some(TemporalAnchor::AfterStart),
    }));
    for (name, part) in parts.and_then(Value::as_object).into_iter().flatten() {
        let own = |value: &str| part.get("parameters")?.get(value);
        if own(PARTS).is_some() {
            let within = format!("{within}{name}:");
            order(own(PARTS), own(RELATIONS), &within, found)?;
        }
    }
    Ok(())
}

fn turns(parameters: &BTreeMap<String, Value>) -> Result<Vec<Turn>> {
    let mut found = Vec::new();
    let relations = parameters.get(RELATIONS);
    order(parameters.get(PARTS), relations, "", &mut found)?;
    Ok(found)
}

/// The steps a composed model needs beside its lines: one for the start of every loan that another part starts with.
pub(super) fn steps(
    parameters: &BTreeMap<String, Value>,
    lines: &[ObligationNode],
) -> Result<Vec<ObligationNode>> {
    let turns = turns(parameters)?;
    let lent = LineKind::Rental.composed_type();
    let starts = |line: &&ObligationNode| {
        line.type_uri == lent
            && (turns.iter()).any(|turn| turn.at_start && line.node_key.starts_with(&turn.from))
    };
    Ok(lines
        .iter()
        .filter(starts)
        .map(|line| start_of_loan(&line.node_key))
        .collect())
}

/// The edges between the obligations of a composed model: a part that depends on another one waits for every line of it, and
/// one that starts with another part waits for the handover of what that part lends and for the access it gives.
pub(super) fn edges(
    parameters: &BTreeMap<String, Value>,
    obligations: &[ObligationNode],
) -> Result<Vec<ObligationEdge>> {
    let access = LineKind::Access.composed_type();
    let lines = |of: &str| {
        let of = of.to_owned();
        (obligations.iter()).filter(move |node| node.node_key.starts_with(&of))
    };
    let mut edges = BTreeMap::new();
    for turn in &turns(parameters)? {
        let says_so = |node: &&ObligationNode| {
            let start = node.type_uri == HAND_OVER_RENTAL;
            if turn.at_start {
                start || node.type_uri == access
            } else {
                !start
            }
        };
        for first in lines(&turn.from).filter(says_so) {
            for then in lines(&turn.to) {
                let (first, then) = (&first.node_key, &then.node_key);
                edges.insert(
                    (first, then),
                    ObligationEdge {
                        from_node: first.clone(),
                        to_node: then.clone(),
                        edge_kind: "depends_on".into(),
                    },
                );
            }
        }
    }
    Ok(edges.into_values().collect())
}

/// The moments access is coupled to, written into its promise: the steps it counts its start from, and those whose agreed
/// end it counts back from. Who starts the right finds them there.
pub(super) fn moments(
    parameters: &BTreeMap<String, Value>,
    obligations: &mut [ObligationNode],
) -> Result<()> {
    let access = LineKind::Access.composed_type();
    let lent = LineKind::Rental.composed_type();
    let composition = composition(parameters)?;
    let open = composition.open();
    for one in composition.relations {
        let (Some(anchor), Some(secs)) = (one.temporal_anchor, one.offset_secs) else {
            continue;
        };
        let ends = anchor == TemporalAnchor::BeforeEnd;
        if !ends && secs == 0 {
            continue;
        }
        let counts = |node: &&ObligationNode| {
            let start = node.type_uri == HAND_OVER_RENTAL;
            open.holds(&one.from, &node.node_key)
                && match anchor {
                    TemporalAnchor::AfterStart => start || node.type_uri == access,
                    TemporalAnchor::AfterCompletion => !start,
                    TemporalAnchor::BeforeEnd => node.type_uri == lent,
                }
        };
        let steps: Vec<String> = (obligations.iter().filter(counts))
            .map(|node| node.node_key.clone())
            .collect();
        let coupled = (obligations.iter_mut())
            .filter(|node| node.type_uri == access && is_in(&node.node_key, &one.to));
        for node in coupled {
            let side = if ends { "until" } else { "after" };
            if let Some(payload) = node.payload.as_object_mut() {
                let coupled = payload.entry("coupled").or_insert_with(|| json!({}));
                coupled[side] = json!({"steps": steps, "secs": secs});
            }
        }
    }
    Ok(())
}

/// One line of a part, as far as the relations of the part depend on it.
#[derive(Clone, Debug)]
struct Line {
    kind: LineKind,
    /// The pool a booked time or a loan counts in.
    pool: Option<String>,
    /// The product whose price it is sold for.
    product: Option<String>,
    paid: bool,
}

/// What a period of a subscription plan can promise again. It is an order of its own that books no time and hands nothing
/// over.
const REPEATED: [LineKind; 4] = [
    LineKind::Access,
    LineKind::Delivery,
    LineKind::Extension,
    LineKind::Service,
];

/// Whether a period of a subscription plan can keep every part of a composition, and so the order of them too.
pub(super) fn repeated(parameters: &BTreeMap<String, Value>) -> Result<bool> {
    let parts = Parts::of(parameters)?;
    Ok((parts.known.values().flatten()).all(|part| part.only(&REPEATED)))
}

/// The products of a composed model that states more about its parts than their order. Whether they may renew by a
/// subscription plan is for `admits_renewal` to say.
pub(super) fn bound_products(parameters: &BTreeMap<String, Value>) -> Result<Vec<String>> {
    let more = (composition(parameters)?.relations.iter()).any(|one| one.kind.is_more());
    Ok(if more {
        Parts::of(parameters)?.products()
    } else {
        Vec::new()
    })
}

/// Whether a published composition can renew while the products in `renewing` have a subscription plan. A plan can be put on
/// a product after the model was published, so its sale asks again.
pub(super) fn admits_renewal(
    parameters: &BTreeMap<String, Value>,
    renewing: &BTreeSet<String>,
) -> Result<bool> {
    let parts = Parts::of(parameters)?;
    let graph = parts.with(&stated(parameters.get(RELATIONS))?);
    let open = OpenParts::of(&graph.relations);
    let mut search = Search::over(&parts, &graph, &open);
    search.renewals(renewing);
    Ok(search.found.is_empty())
}

/// What one part of a composition promises.
#[derive(Clone, Debug, Default)]
pub(crate) struct Part {
    lines: Vec<Line>,
}

impl Part {
    fn new<'a>(
        lines: impl IntoIterator<Item = &'a CommitmentSpec>,
        product: impl Fn(&CommitmentSpec) -> Option<String>,
    ) -> Self {
        let lines = lines.into_iter().map(|line| {
            let kind = LineKind::of_commitment(&line.commitment);
            let product = product(line);
            Line {
                kind,
                pool: (line.resource_type == "capacity_window")
                    .then(|| line.resource_key.clone())
                    .flatten(),
                paid: product.is_some() || line.tariff.is_some() || kind == LineKind::Delivery,
                product,
            }
        });
        Self {
            lines: lines.collect(),
        }
    }

    fn has(&self, kind: LineKind) -> bool {
        self.lines.iter().any(|line| line.kind == kind)
    }

    fn only(&self, kinds: &[LineKind]) -> bool {
        self.lines.iter().all(|line| kinds.contains(&line.kind))
    }

    fn paid(&self) -> bool {
        self.lines.iter().any(|line| line.paid)
    }
}

/// What a composition is judged by: its parts by name, nothing for a name the shop does not know, and what compositions
/// among them state about their own. A composition that was opened stands beside its parts, with what it promises when it is
/// bought.
#[derive(Clone, Debug, Default)]
pub(crate) struct Parts {
    known: BTreeMap<String, Option<Part>>,
    inner: Composition,
}

impl Parts {
    /// The parts a composed definition or a published lock names, with the lines the composition gave them.
    pub(crate) fn of(values: &BTreeMap<String, Value>) -> Result<Self> {
        let lines: Vec<CommitmentSpec> = values
            .get("commitments")
            .map_or_else(
                || Ok(Vec::new()),
                |lines| serde_json::from_value(lines.clone()),
            )
            .map_err(|e| bad(e.to_string()))?;
        let product = |line: &CommitmentSpec| {
            let product = values.get("priceProducts")?.get(&line.line_id)?;
            Some(product.as_str()?.to_owned())
        };
        let inner = Composition::of_parts(values.get(PARTS)).map_err(bad)?;
        Ok(Self::sorted(inner, &lines, product))
    }

    /// The models of the shop or built-in ones, before anybody chose their products.
    pub(crate) fn of_profiles(
        named: impl IntoIterator<Item = (String, Option<BusinessModelProfile>)>,
    ) -> Result<Self> {
        let (mut inner, mut lines, mut unknown) = (Composition::default(), Vec::new(), Vec::new());
        for (name, profile) in named {
            let Some(profile) = profile else {
                unknown.push((name, None));
                continue;
            };
            let stated = |value: &str| profile.parameters.get(value);
            inner.add(&name, Composition::of(&stated).map_err(bad)?);
            let pool = stated("resourceKey").and_then(Value::as_str);
            lines.extend(profile.commitments.iter().map(|line| {
                CommitmentSpec {
                    line_id: format!("{name}:{}", line.line_id),
                    resource_key: (line.resource_key.clone())
                        .or_else(|| Some(pool.unwrap_or(&profile.id).to_owned())),
                    ..line.clone()
                }
            }));
        }
        let mut parts = Self::sorted(inner, &lines, |_| None);
        parts.known.extend(unknown);
        Ok(parts)
    }

    fn sorted(
        inner: Composition,
        lines: &[CommitmentSpec],
        product: impl Fn(&CommitmentSpec) -> Option<String>,
    ) -> Self {
        let open = inner.open();
        let promised = |name: &String| {
            let own = (lines.iter()).filter(|line| open.holds(name, &line.line_id));
            (name.clone(), Some(Part::new(own, &product)))
        };
        let known = (inner.parts.iter().chain(&inner.opened)).map(promised);
        Self {
            known: known.collect(),
            inner,
        }
    }

    /// Everything that holds between the parts once these relations do: what compositions among them state comes first.
    fn with(&self, relations: &[ModelRelation]) -> RelationGraph {
        RelationGraph {
            instances: self.known.keys().cloned().collect(),
            relations: [&self.inner.relations[..], relations].concat(),
        }
    }

    /// The place of a relation in the list that is judged; nothing for one that a composition among the parts states.
    fn place(&self, index: usize) -> Option<usize> {
        index.checked_sub(self.inner.relations.len())
    }

    /// The products the parts are sold for.
    pub(crate) fn products(&self) -> Vec<String> {
        let lines = self.known.values().flatten().flat_map(|part| &part.lines);
        let products: BTreeSet<&String> = lines.filter_map(|line| line.product.as_ref()).collect();
        products.into_iter().cloned().collect()
    }
}

/// Why a model cannot be published with what it states.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Refusal {
    /// The place of the relation in its list; a model can also be refused for its parts and for what they state themselves.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    pub code: &'static str,
    pub from: String,
    pub to: String,
    pub reason: String,
}

/// What this server does with a relation. `carriedOut` is null for a part the shop does not know.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Judged {
    index: usize,
    kind: RelationKind,
    from: String,
    to: String,
    carried_out: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

/// What follows from the relations without being stated.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Implied {
    part: String,
    /// The part whose beginning or end has this effect.
    from: String,
    effect: &'static str,
    when: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JudgedKind {
    kind: RelationKind,
    carried_out: bool,
}

/// What a merchant learns about relations before publishing, and what publishing goes by.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Judgement {
    /// Null when the answer depends on a part the shop does not know.
    pub publishable: Option<bool>,
    pub relations: Vec<Judged>,
    pub implied: Vec<Implied>,
    /// The groups of which a buyer takes one part.
    pub choices: Vec<Vec<String>>,
    /// The parts a fact after the purchase adds.
    pub later: Vec<String>,
    #[serde(skip)]
    pub refusals: Vec<Refusal>,
    /// Whether the statements fit together at all, whatever this release makes of them.
    #[serde(skip)]
    pub fits: bool,
}

impl Judgement {
    /// Refuse what cannot be published, with every reason.
    pub(crate) fn admit(&self) -> Result<()> {
        if self.refusals.is_empty() {
            return Ok(());
        }
        let mut sentences: Vec<&str> = Vec::new();
        for refusal in &self.refusals {
            if !sentences.contains(&refusal.reason.as_str()) {
                sentences.push(&refusal.reason);
            }
        }
        Err(Error::invalid_because(sentences.join("; "), &self.refusals))
    }
}

/// The fields a kind reads beside its two parts.
fn foreign_field(one: &ModelRelation) -> Option<&'static str> {
    let kind = one.kind;
    [
        (
            "condition",
            one.condition.is_some(),
            RelationKind::Conditional,
        ),
        (
            "resourceKey",
            one.resource_key.is_some(),
            RelationKind::SharedResource,
        ),
        (
            "settlementGroup",
            one.settlement_group.is_some(),
            RelationKind::SharedSettlement,
        ),
        (
            "shares",
            !one.shares.is_empty(),
            RelationKind::SharedSettlement,
        ),
        (
            "compensationPolicy",
            one.compensation_policy.is_some(),
            RelationKind::CompensatesWith,
        ),
        (
            "offsetSecs",
            one.offset_secs.is_some(),
            RelationKind::TemporalCoupling,
        ),
        (
            "temporalAnchor",
            one.temporal_anchor.is_some(),
            RelationKind::TemporalCoupling,
        ),
    ]
    .into_iter()
    .find(|(_, stated, owner)| *stated && *owner != kind)
    .map(|(name, _, _)| name)
}

/// Every kind there is. This server carries all of them out; what it refuses is a statement, with its reason.
pub(crate) fn kinds() -> Vec<JudgedKind> {
    let judged = |kind| JudgedKind {
        kind,
        carried_out: true,
    };
    RelationKind::ALL.map(judged).into()
}

/// The relations as a tool takes them.
pub(super) fn schema() -> Value {
    json!({
        "type": "array",
        "maxItems": MAX_RELATIONS,
        "description": "How the parts of the composition belong together, by their ids. The preview names every statement this shop cannot carry out, with the reason. \
    depends_on: `to` starts after everything in `from` is fulfilled. \
    parallel: neither part waits for the other, also not over a third one. \
    alternative: the buyer takes either `from` or `to`; state every pair of a group. \
    conditional: `to` is no promise at the purchase and is added when `from` meets `condition`; only a free service or free access can come later. \
    shared_resource: both parts use the same booking of `resourceKey`. \
    shared_settlement: both parts are paid as one amount; `shares` on one relation of the group give partners a part of what was really paid. \
    compensates_with: what happens to `to` when what `from` lent is back or `from` is withdrawn. \
    temporal_coupling: when `to` starts or ends, counted from `from`.",
        "items": {
            "type": "object",
            "properties": {
                "kind": {"type": "string", "enum": RelationKind::ALL},
                "from": {"type": "string"},
                "to": {"type": "string"},
                "condition": {"type": "string", "enum": CONDITIONS, "description": "conditional: the recorded fact about `from` that adds `to`."},
                "resourceKey": {"type": "string", "description": "shared_resource: the pool both parts book."},
                "settlementGroup": {"type": "string", "description": "shared_settlement: the name of the amount."},
                "shares": {
                    "type": "array",
                    "description": "shared_settlement: partners and their share in 1/10000 of the money paid; the shop keeps the rest.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "partyId": {"type": "string"},
                            "role": {"type": "string"},
                            "shareBps": {"type": "integer", "minimum": 1, "maximum": 10_000}
                        },
                        "required": ["partyId", "role", "shareBps"],
                        "additionalProperties": false
                    }
                },
                "compensationPolicy": {"type": "string", "enum": [CompensationPolicy::Cascade, CompensationPolicy::Terminate, CompensationPolicy::Keep], "description": "compensates_with: terminate ends `to` with `from`; cascade also gives its money back when `from` is withdrawn; keep leaves it."},
                "temporalAnchor": {"type": "string", "enum": [TemporalAnchor::AfterStart, TemporalAnchor::AfterCompletion, TemporalAnchor::BeforeEnd], "description": "temporal_coupling: the moment of `from` the time counts from."},
                "offsetSecs": {"type": "integer", "minimum": 0, "description": "temporal_coupling: seconds between that moment and `to`; more than 0 only for access."}
            },
            "required": ["kind", "from", "to"],
            "additionalProperties": false
        }
    })
}

/// The search for reasons against a model, over all of its relations.
struct Search<'a> {
    parts: &'a Parts,
    /// What the compositions among the parts state, followed by the relations that are judged.
    graph: &'a RelationGraph,
    choices: &'a [Vec<String>],
    later: &'a [String],
    found: Vec<Refusal>,
}

impl<'a> Search<'a> {
    fn over(parts: &'a Parts, graph: &'a RelationGraph, open: &'a OpenParts) -> Self {
        Self {
            parts,
            graph,
            choices: &open.choices,
            later: &open.later,
            found: Vec::new(),
        }
    }

    /// What a part promises; a part nobody knows promises nothing that could be refused.
    fn part(&self, name: &str) -> Option<&'a Part> {
        self.parts.known.get(name).and_then(Option::as_ref)
    }

    /// The parts a buyer gets one by one. An opened composition promises nothing beside its parts.
    fn single(&self) -> impl Iterator<Item = (&'a String, &'a Part)> + use<'a> {
        let Parts { known, inner } = self.parts;
        (known.iter())
            .filter(|(name, _)| !inner.opened.contains(*name))
            .filter_map(|(name, part)| Some((name, part.as_ref()?)))
    }

    fn of(&self, kind: RelationKind) -> impl Iterator<Item = (usize, &'a ModelRelation)> + use<'a> {
        let relations = &self.graph.relations;
        (relations.iter().enumerate()).filter(move |(_, one)| one.kind == kind)
    }

    fn refuse(&mut self, index: usize, code: &'static str, reason: String) {
        let one = &self.graph.relations[index];
        self.found.push(Refusal {
            index: self.parts.place(index),
            code,
            from: one.from.clone(),
            to: one.to.clone(),
            reason,
        });
    }

    /// Whether a buyer who takes one of two parts goes without the other one.
    fn members(&self, a: &str, b: &str) -> bool {
        let around = |group: &'a Vec<String>, name: &str| {
            (group.iter()).position(|member| member == name || is_in(name, member))
        };
        (self.choices.iter()).any(|group| match (around(group, a), around(group, b)) {
            (Some(a), Some(b)) => a != b,
            _ => false,
        })
    }

    fn fields(&mut self) {
        for (index, one) in self.graph.relations.iter().enumerate() {
            let (kind, from, to) = (json!(one.kind), &one.from, &one.to);
            let kind = kind.as_str().unwrap_or_default();
            if let Some(field) = foreign_field(one) {
                self.refuse(
                    index,
                    "foreign_field",
                    format!("'{field}' does not belong to the relation {kind} between '{from}' and '{to}'"),
                );
            }
        }
    }

    /// A relation names the parts of its own composition. One about a part of an inner composition would reach into what
    /// that one promises as a whole.
    fn names(&mut self) {
        let opened = &self.parts.inner.opened;
        for (index, one) in self.graph.relations.iter().enumerate() {
            if self.parts.place(index).is_none() {
                continue;
            }
            for name in [&one.from, &one.to] {
                if let Some(around) = opened.iter().find(|around| is_in(name, around)) {
                    self.refuse(
                        index,
                        "unknown_part",
                        format!(
                            "'{name}' belongs to '{around}'; a relation names '{around}' as a whole"
                        ),
                    );
                }
            }
        }
    }

    fn choice(&mut self) {
        let pairs: Vec<(usize, &ModelRelation)> = self.of(RelationKind::Alternative).collect();
        for group in self.choices {
            let Some((index, _)) = pairs.iter().find(|(_, one)| group.contains(&one.from)) else {
                continue;
            };
            for (at, a) in group.iter().enumerate() {
                for b in &group[at + 1..] {
                    let paired = |(_, one): &(usize, &ModelRelation)| {
                        [(&one.from, &one.to), (&one.to, &one.from)].contains(&(a, b))
                    };
                    if !pairs.iter().any(paired) {
                        self.refuse(
                            *index,
                            "choice_incomplete",
                            format!("'{a}' and '{b}' belong to one choice; state them as alternatives as well"),
                        );
                    }
                }
            }
        }
        for (index, one) in self.graph.relations.iter().enumerate() {
            if one.kind != RelationKind::Alternative
                && !one.orders()
                && one.kind != RelationKind::Parallel
                && self.members(&one.from, &one.to)
            {
                self.refuse(
                    index,
                    "choice_only",
                    format!(
                        "the buyer takes either '{}' or '{}', so nothing else can join them",
                        one.from, one.to
                    ),
                );
            }
        }
    }

    /// A choice is made with the purchase of the offer around it, by whoever buys all of it.
    fn inner_choices(&mut self) {
        for (index, one) in self.graph.relations.iter().enumerate() {
            // The part that is refused, and the one beside it.
            let sides = match one.kind {
                RelationKind::Alternative => vec![(&one.from, &one.to), (&one.to, &one.from)],
                RelationKind::Conditional => vec![(&one.to, &one.from)],
                _ => continue,
            };
            let leaves = |(part, _): &&(&String, &String)| {
                (self.choices.iter().flatten()).any(|member| is_in(member, part.as_str()))
            };
            if let Some((part, other)) = sides.iter().find(leaves) {
                self.found.push(Refusal {
                    index: self.parts.place(index),
                    code: "choice_inside",
                    from: (*part).clone(),
                    to: (*other).clone(),
                    reason: format!("'{part}' leaves its buyer a choice, so it is neither one side of another choice nor comes later; compose its parts instead"),
                });
            }
        }
    }

    fn conditions(&mut self) {
        for (index, one) in self.graph.relations.iter().enumerate() {
            if one.kind == RelationKind::Conditional {
                continue;
            }
            let later = [&one.from, &one.to]
                .into_iter()
                .find(|part| self.later.contains(part));
            let Some(later) = later else { continue };
            let (code, reason) = if one.kind == RelationKind::Alternative {
                (
                    "choice_only",
                    format!("'{later}' comes later by itself, so a buyer cannot choose it"),
                )
            } else {
                (
                    "later_only",
                    format!(
                        "'{later}' comes later by itself, so only a further condition can name it"
                    ),
                )
            };
            self.refuse(index, code, reason);
        }
        for (index, one) in self.of(RelationKind::Conditional) {
            let condition = one.condition.as_deref().unwrap_or_default();
            if !CONDITIONS.contains(&condition) {
                self.refuse(
                    index,
                    "unknown_condition",
                    format!(
                        "'{condition}' is no condition; state {}",
                        CONDITIONS.join(", ")
                    ),
                );
                continue;
            }
            if let Some(from) = self.part(&one.from) {
                let (lends, opens) = (from.has(LineKind::Rental), from.has(LineKind::Access));
                let records = match condition {
                    "started" => lends || opens,
                    "returned" | "damaged" => lends,
                    _ => true,
                };
                if !records {
                    self.refuse(
                        index,
                        "no_such_fact",
                        format!("'{}' never records that it is {condition}", one.from),
                    );
                }
            }
            let Some(to) = self.part(&one.to) else {
                continue;
            };
            if !to.only(&[LineKind::Access, LineKind::Service, LineKind::Extension]) {
                self.refuse(
                    index,
                    "later_kind",
                    format!("'{}' cannot come later: goods, loans, times and use are chosen with the order", one.to),
                );
            } else if to.paid() {
                self.refuse(
                    index,
                    "later_priced",
                    format!("'{}' cannot come later: it has a price, and an order is paid as it was placed", one.to),
                );
            }
        }
    }

    fn resources(&mut self) {
        for (index, one) in self.of(RelationKind::SharedResource) {
            let pool = one.resource_key.as_deref().unwrap_or_default();
            for name in [&one.from, &one.to] {
                let books = |part: &Part| {
                    part.lines
                        .iter()
                        .any(|line| line.pool.as_deref() == Some(pool))
                };
                if self.part(name).is_some_and(|part| !books(part)) {
                    self.refuse(
                        index,
                        "not_booked",
                        format!("'{name}' books no time of '{pool}'"),
                    );
                }
            }
        }
        for booking in shared_bookings(&self.graph.relations) {
            let pool = booking.resource_key.as_str();
            let first = self.of(RelationKind::SharedResource).find(|(_, one)| {
                one.resource_key.as_deref() == Some(pool) && booking.parts.contains(&one.from)
            });
            let Some((index, _)) = first else { continue };
            let mut lent: Vec<&str> = Vec::new();
            for (name, part) in self.single() {
                let within = |one: &String| one == name || is_in(name, one);
                if !booking.parts.iter().any(within) {
                    continue;
                }
                let lends = |line: &&Line| {
                    line.kind == LineKind::Rental && line.pool.as_deref() == Some(pool)
                };
                lent.extend(part.lines.iter().filter(lends).map(|_| name.as_str()));
            }
            let twice = lent.iter().enumerate().find_map(|(at, a)| {
                let b = (lent[at + 1..].iter()).find(|b| !self.members(a, b))?;
                Some((*a, *b))
            });
            if let Some((a, b)) = twice {
                self.refuse(
                    index,
                    "one_loan",
                    format!("'{a}' and '{b}' both lend '{pool}', and one booking holds one loan"),
                );
            }
        }
    }

    fn settlement(&mut self) {
        let mut first: Option<&str> = None;
        for (index, one) in self.of(RelationKind::SharedSettlement) {
            let group = one.settlement_group.as_deref().unwrap_or_default();
            if *first.get_or_insert(group) != group {
                self.refuse(
                    index,
                    "second_group",
                    format!(
                        "an order is paid as one amount, so '{group}' cannot stand beside '{}'",
                        first.unwrap_or_default()
                    ),
                );
            }
        }
        let shared: Vec<(usize, &ModelRelation)> = self
            .of(RelationKind::SharedSettlement)
            .filter(|(_, one)| !one.shares.is_empty())
            .collect();
        let Some((index, one)) = shared.first().copied() else {
            return;
        };
        if let Some((second, _)) = shared.get(1) {
            self.refuse(
                *second,
                "second_group",
                "the shares of a group are stated on one of its relations".into(),
            );
        }
        let parties: BTreeSet<&str> = (one.shares.iter())
            .map(|share| share.party_id.as_str())
            .collect();
        let total: u64 = one
            .shares
            .iter()
            .map(|share| u64::from(share.share_bps))
            .sum();
        if parties.len() != one.shares.len()
            || !parties.iter().all(|party| names_partner(party))
            || one.shares.iter().any(|share| {
                let role = share.role.trim();
                share.share_bps == 0 || role.is_empty() || role != share.role || role == "platform"
            })
            || total > 10_000
        {
            self.refuse(
                index,
                "invalid_shares",
                "each share names another partner with a role and at least 1 of 10000, and all of them are 10000 at most; the shop keeps the rest".into(),
            );
        }
        let within: BTreeSet<&str> = self
            .of(RelationKind::SharedSettlement)
            .flat_map(|(_, one)| [one.from.as_str(), one.to.as_str()])
            .collect();
        for (name, part) in self.single() {
            let inside = |one: &&str| name == one || is_in(name, one);
            if part.has(LineKind::Settlement) {
                self.refuse(
                    index,
                    "split_twice",
                    format!("'{name}' already divides the money of the order"),
                );
            } else if part.paid() && !within.iter().any(inside) {
                self.refuse(
                    index,
                    "outside_group",
                    format!("'{name}' is paid but stands outside the group whose money is shared"),
                );
            }
        }
    }

    fn endings(&mut self) {
        const ENDS: [LineKind; 2] = [LineKind::Access, LineKind::Usage];
        for (index, one) in self.of(RelationKind::CompensatesWith) {
            let ends = one.compensation_policy == Some(CompensationPolicy::Terminate);
            if ends && self.part(&one.to).is_some_and(|part| !part.only(&ENDS)) {
                self.refuse(
                    index,
                    "needs_cascade",
                    format!(
                        "'{}' is delivered once and cannot end without its money; state cascade",
                        one.to
                    ),
                );
            }
            let starts_with = self.of(RelationKind::TemporalCoupling).any(|(_, coupled)| {
                coupled.temporal_anchor == Some(TemporalAnchor::AfterStart)
                    && (&coupled.from, &coupled.to) == (&one.from, &one.to)
            });
            if one.compensation_policy == Some(CompensationPolicy::Keep) && starts_with {
                self.refuse(
                    index,
                    "cannot_keep",
                    format!("'{}' starts with '{}', so it cannot stay when '{1}' never starts; state terminate or cascade", one.to, one.from),
                );
            }
        }
        for name in &self.graph.instances {
            let Ok(plan) = self.graph.reversal_plan(name) else {
                continue;
            };
            let ended = |part: &String| {
                plan.cascade_reverse.contains(part) || plan.terminate.contains(part)
            };
            let policies: Vec<_> = self.of(RelationKind::CompensatesWith).collect();
            for (index, one) in &policies {
                let stated = policies
                    .iter()
                    .any(|(_, other)| other.from == *name && other.to == one.to);
                if plan.terminate.contains(&one.from)
                    && one.compensation_policy != Some(CompensationPolicy::Keep)
                    && !ended(&one.to)
                    && !stated
                {
                    self.refuse(
                        *index,
                        "chain_open",
                        format!("'{name}' ends '{}', and '{0}' ends '{}'; state what happens to '{1}' when '{name}' ends", one.from, one.to),
                    );
                }
            }
            if !self
                .part(name)
                .is_some_and(|part| part.has(LineKind::Rental))
            {
                continue;
            }
            // What waits for the return of the thing that also ends it would never start.
            for (index, one) in self.graph.relations.iter().enumerate() {
                if one.from != *name
                    || !one.orders()
                    || one.temporal_anchor == Some(TemporalAnchor::AfterStart)
                {
                    continue;
                }
                let mut behind = self.graph.waiting_for(&one.to);
                behind.insert(one.to.clone());
                if let Some(never) = behind.iter().find(|part| ended(part)) {
                    self.refuse(
                        index,
                        "ends_before_start",
                        format!("'{never}' waits until '{name}' is back and ends with it, so it would never start"),
                    );
                }
            }
        }
    }

    fn moments(&mut self) {
        for (index, one) in self.of(RelationKind::TemporalCoupling) {
            let (Some(anchor), Some(offset)) = (one.temporal_anchor, one.offset_secs) else {
                continue;
            };
            let from = self.part(&one.from);
            if anchor == TemporalAnchor::AfterStart
                && from
                    .is_some_and(|part| !part.has(LineKind::Rental) && !part.has(LineKind::Access))
            {
                self.refuse(
                    index,
                    "no_start",
                    format!(
                        "'{}' records no start; only a loan and an access right do",
                        one.from
                    ),
                );
            }
            if anchor == TemporalAnchor::BeforeEnd
                && from.is_some_and(|part| !part.has(LineKind::Rental))
            {
                self.refuse(
                    index,
                    "no_agreed_end",
                    format!("'{}' has no agreed end; only a loan has one", one.from),
                );
            }
            if offset < 0 {
                self.refuse(
                    index,
                    "offset_negative",
                    format!(
                        "the time between '{}' and '{}' cannot be negative",
                        one.from, one.to
                    ),
                );
                continue;
            }
            if offset > i64::from(MAX_DAYS) * 86_400 {
                self.refuse(
                    index,
                    "offset_too_long",
                    format!(
                        "the time between '{}' and '{}' is at most {MAX_DAYS} days",
                        one.from, one.to
                    ),
                );
                continue;
            }
            let ends = anchor == TemporalAnchor::BeforeEnd;
            if !ends && offset == 0 {
                continue;
            }
            if self
                .part(&one.to)
                .is_some_and(|part| !part.only(&[LineKind::Access]))
            {
                self.refuse(
                    index,
                    "offset_access_only",
                    format!(
                        "only access can start or end at a distance from another part, not '{}'",
                        one.to
                    ),
                );
            }
            let twice =
                self.of(RelationKind::TemporalCoupling)
                    .take(index + 1)
                    .any(|(earlier, other)| {
                        let (a, b) = (&other.to, &one.to);
                        earlier < index
                            && (a == b || is_in(a, b) || is_in(b, a))
                            && (other.temporal_anchor == Some(TemporalAnchor::BeforeEnd)) == ends
                            && (ends || other.offset_secs.is_some_and(|offset| offset > 0))
                    });
            if twice {
                self.refuse(
                    index,
                    "second_moment",
                    format!("'{}' has two such times; keep one of them", one.to),
                );
            }
            let shared = self.of(RelationKind::SharedResource).any(|(_, other)| {
                [(&other.from, &other.to), (&other.to, &other.from)].contains(&(&one.from, &one.to))
            });
            if shared {
                self.refuse(
                    index,
                    "one_window",
                    format!(
                        "'{}' and '{}' use one booking, so they start and end together",
                        one.from, one.to
                    ),
                );
            }
        }
    }

    /// Whether a withdrawal has to tell the parts apart by the products they are sold as.
    fn products(&mut self) {
        let tells_apart = |one: &ModelRelation| {
            matches!(
                one.compensation_policy,
                Some(CompensationPolicy::Cascade | CompensationPolicy::Terminate)
            ) || one.temporal_anchor == Some(TemporalAnchor::AfterStart)
        };
        let Some(index) = self.graph.relations.iter().position(tells_apart) else {
            return;
        };
        let mut sold: BTreeMap<&str, &str> = BTreeMap::new();
        for (name, part) in self.single() {
            for product in (part.lines.iter()).filter_map(|line| line.product.as_deref()) {
                let first = *sold.entry(product).or_insert(name);
                if first != name && !self.members(first, name) {
                    self.refuse(
                        index,
                        "same_product",
                        format!(
                            "'{first}' and '{name}' are sold as the same product; give each its own"
                        ),
                    );
                }
            }
        }
    }

    /// A period of a subscription plan is an order of its own that charges and promises the parts of the first one again. A
    /// choice, shares and the order of the parts mean the same in every period; what reacts to a booking, an end, a moment
    /// or a fact does not, and neither does a part that promises more than goods, access or a service.
    fn renewals(&mut self, renewing: &BTreeSet<String>) {
        let renews = |part: &Part| {
            let mut products = part.lines.iter().filter_map(|line| line.product.as_ref());
            products.any(|product| renewing.contains(product))
        };
        let plan = self.single().find(|(_, part)| renews(part));
        let more = self.graph.relations.iter().any(|one| one.kind.is_more());
        let Some((plan, _)) = plan.filter(|_| more) else {
            return;
        };
        for (index, one) in self.graph.relations.iter().enumerate() {
            let (from, to) = (&one.from, &one.to);
            let why = match one.kind {
                RelationKind::DependsOn
                | RelationKind::Parallel
                | RelationKind::Alternative
                | RelationKind::SharedSettlement => continue,
                RelationKind::Conditional => {
                    format!("nothing says whether every period adds '{to}' after '{from}' again")
                }
                RelationKind::SharedResource => {
                    format!("a period books no time that '{from}' and '{to}' could share")
                }
                RelationKind::CompensatesWith => format!(
                    "every period charges a part that ended again, so '{to}' cannot end with '{from}' for good"
                ),
                RelationKind::TemporalCoupling => {
                    format!(
                        "nothing says whether '{to}' counts its time from '{from}' in every period"
                    )
                }
            };
            self.refuse(
                index,
                "renews",
                format!("'{plan}' renews by a subscription plan, and {why}"),
            );
        }
        for (name, part) in self.single() {
            let (code, reason) = if !part.only(&REPEATED) {
                (
                    "renews_kind",
                    format!(
                        "'{name}' promises more than goods, access or a service, and a period of the subscription plan of '{plan}' repeats nothing else"
                    ),
                )
            } else if part.paid() && !renews(part) {
                (
                    "renews_alone",
                    format!(
                        "'{name}' has no subscription plan while '{plan}' renews, and an order renews as a whole"
                    ),
                )
            } else {
                continue;
            };
            self.found.push(Refusal {
                index: None,
                code,
                from: name.clone(),
                to: name.clone(),
                reason,
            });
        }
    }
}

/// What nobody stated but follows from the start and the end of the parts.
fn implied(parts: &Parts, relations: &[ModelRelation]) -> Vec<Implied> {
    let mut found = Vec::new();
    for one in relations {
        let (from, to) = (&one.from, &one.to);
        if one.temporal_anchor == Some(TemporalAnchor::AfterStart) {
            found.push(Implied {
                part: to.clone(),
                from: from.clone(),
                effect: "withdrawn",
                when: format!("'{from}' is withdrawn before it starts"),
            });
        }
        let lends = |name| {
            parts
                .known
                .get(name)
                .and_then(Option::as_ref)
                .is_some_and(|part| part.has(LineKind::Rental))
        };
        if matches!(
            one.compensation_policy,
            Some(CompensationPolicy::Cascade | CompensationPolicy::Terminate)
        ) && !lends(from)
        {
            found.push(Implied {
                part: to.clone(),
                from: from.clone(),
                effect: "stays",
                when: format!("the time of '{from}' runs out or its access is taken back by hand"),
            });
        }
    }
    found
}

/// Whether a model can be published with these relations, and what they do. `renewing` holds the products with a
/// subscription plan. Whatever publishes a model and whatever tells a merchant about a relation asks here.
pub(crate) fn judge(
    parts: &Parts,
    relations: &[ModelRelation],
    renewing: &BTreeSet<String>,
) -> Judgement {
    let graph = parts.with(relations);
    let left_open = OpenParts::of(&graph.relations);
    let mut refusals: Vec<Refusal> = graph
        .contradictions()
        .into_iter()
        .map(|found| Refusal {
            index: parts.place(found.index),
            code: found.code,
            from: graph.relations[found.index].from.clone(),
            to: graph.relations[found.index].to.clone(),
            reason: found.reason,
        })
        .collect();
    let fits = refusals.is_empty();
    let mut search = Search::over(parts, &graph, &left_open);
    if relations.len() > MAX_RELATIONS {
        search.found.push(Refusal {
            index: None,
            code: "too_many",
            from: String::new(),
            to: String::new(),
            reason: format!("at most {MAX_RELATIONS} relations"),
        });
    }
    search.fields();
    search.names();
    // The rules below read statements that fit together and name only what belongs to them.
    if fits && search.found.is_empty() {
        search.choice();
        search.inner_choices();
        search.conditions();
        search.resources();
        search.settlement();
        search.endings();
        search.moments();
        search.products();
        search.renewals(renewing);
    }
    refusals.extend(search.found);
    let known = |name: &String| parts.known.get(name).is_some_and(Option::is_some);
    let judged: Vec<Judged> = relations
        .iter()
        .enumerate()
        .map(|(index, one)| {
            let refused = refusals.iter().find(|refusal| refusal.index == Some(index));
            let missing = [&one.from, &one.to].into_iter().find(|name| !known(name));
            let (carried_out, code, reason) = match (refused, missing) {
                (Some(refused), _) => (
                    Some(false),
                    Some(refused.code),
                    Some(refused.reason.clone()),
                ),
                (None, Some(name)) => (
                    None,
                    Some("unknown_part"),
                    Some(format!(
                        "the shop sells no model '{name}' that could say what it promises"
                    )),
                ),
                (None, None) => (Some(true), None, None),
            };
            Judged {
                index,
                kind: one.kind,
                from: one.from.clone(),
                to: one.to.clone(),
                carried_out,
                code,
                reason,
            }
        })
        .collect();
    let open = judged.iter().any(|one| one.carried_out.is_none());
    Judgement {
        publishable: if refusals.is_empty() && open {
            None
        } else {
            Some(refusals.is_empty())
        },
        relations: judged,
        implied: implied(parts, relations),
        choices: left_open.choices,
        later: left_open.later,
        refusals,
        fits,
    }
}

/// Whether somebody can be paid a share under this reference. The shop keeps the rest itself, and the input of a package
/// or of a shared model names nobody yet.
pub(crate) fn names_partner(party: &str) -> bool {
    reference("partyId", party).is_ok() && party != "merchant" && input(party).is_none()
}

/// The values of a definition with the defaults of those it leaves out.
fn values_of(definition: &ModelDefinition) -> BTreeMap<String, Value> {
    let mut values = definition.values.clone();
    for (name, spec) in &definition.parameters {
        if let Some(default) = &spec.default {
            values
                .entry(name.clone())
                .or_insert_with(|| default.clone());
        }
    }
    values
}

/// Who a definition gives a share of the money, itself or in a composition among its parts.
pub(super) fn shares(definition: &ModelDefinition) -> Result<Vec<GroupShare>> {
    let relations = composition(&values_of(definition))?.relations;
    Ok(relations.into_iter().flat_map(|one| one.shares).collect())
}

/// The products of a definition that must be asked for a subscription plan before it is published in a shop.
pub(super) fn products_of(definition: &ModelDefinition) -> Result<Vec<String>> {
    let values = values_of(definition);
    if !values.contains_key(PARTS) {
        return Ok(Vec::new());
    }
    bound_products(&values)
}

/// Refuse a definition whose relations, or those of a part of it, cannot be published while the products in `renewing` have a
/// subscription plan. A model without relations passes.
pub(super) fn admit_definition(
    definition: &ModelDefinition,
    renewing: &BTreeSet<String>,
) -> Result<()> {
    let values = values_of(definition);
    if !values.contains_key(PARTS) {
        return Ok(());
    }
    let relations = stated(values.get(RELATIONS))?;
    judge(&Parts::of(&values)?, &relations, renewing).admit()?;
    admit_overall_price(&composition(&values)?.open(), &values)?;
    admit_parts(values.get(PARTS))
}

/// The same for a composition that is a part itself. Its lines were judged with it, so only what excludes itself is left.
fn admit_parts(parts: Option<&Value>) -> Result<()> {
    for part in parts
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|parts| parts.values())
    {
        let own = |value: &str| part.get("parameters")?.get(value);
        if let Some(inner) = own(PARTS) {
            let graph = RelationGraph {
                instances: (inner.as_object().into_iter())
                    .flat_map(|parts| parts.keys().cloned())
                    .collect(),
                relations: stated(own(RELATIONS))?,
            };
            graph.validate().map_err(bad)?;
            admit_parts(Some(inner))?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "relations_tests.rs"]
mod tests;
