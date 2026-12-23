//! Relations between the parts of a composed model: stored with the model, covered by its digest and carried out as edges between the obligations of the parts. The one place that says which relations this server carries out.
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_core::{Result, bad};
use veyndo_host::composition::{ModelDefinition, ParameterSpec};
use veyndo_host::model_relations::{ModelRelation, RelationGraph, RelationKind};
use veyndo_kernel::obligation_dag::{ObligationEdge, ObligationNode};

/// The value of a composed definition that holds its relations.
const RELATIONS: &str = "relations";
/// The value of a composed definition that names its parts.
const PARTS: &str = "composedOf";
const MAX_RELATIONS: usize = 256;

/// Keep what a composition states about the order of its parts in its definition.
pub(super) fn state(definition: &mut ModelDefinition, relations: &[ModelRelation]) -> Result<()> {
    if relations.is_empty() {
        return Ok(());
    }
    checked(definition.values.get(PARTS), relations.to_vec())?;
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
    Ok(())
}

/// Which part waits for which, as the beginnings of the names of their lines. A part can be a composition itself; its own
/// order holds inside of it.
fn order(
    parts: Option<&Value>,
    stated: Option<&Value>,
    within: &str,
    found: &mut Vec<(String, String)>,
) -> Result<()> {
    if let Some(stated) = stated {
        let relations = serde_json::from_value(stated.clone()).map_err(|e| bad(e.to_string()))?;
        let graph = checked(parts, relations)?;
        let ordered = (graph.relations.iter()).filter(|one| one.kind == RelationKind::DependsOn);
        found.extend(ordered.map(|one| {
            let lines = |part: &str| format!("{within}{part}:");
            (lines(&one.from), lines(&one.to))
        }));
    }
    for (name, part) in parts.and_then(Value::as_object).into_iter().flatten() {
        let own = |value: &str| part.get("parameters")?.get(value);
        if own(PARTS).is_some() {
            let within = format!("{within}{name}:");
            order(own(PARTS), own(RELATIONS), &within, found)?;
        }
    }
    Ok(())
}

/// The edges between the obligations of a composed model: a part that depends on another one waits for every line of it.
pub(super) fn edges(
    parameters: &BTreeMap<String, Value>,
    obligations: &[ObligationNode],
) -> Result<Vec<ObligationEdge>> {
    let mut ordered = Vec::new();
    let (parts, stated) = (parameters.get(PARTS), parameters.get(RELATIONS));
    order(parts, stated, "", &mut ordered)?;
    let lines = |of: &str| {
        let of = of.to_owned();
        obligations
            .iter()
            .map(|node| &node.node_key)
            .filter(move |key| key.starts_with(&of))
    };
    let mut edges = BTreeMap::new();
    for (from, to) in &ordered {
        for first in lines(from) {
            for then in lines(to) {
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

/// Why this server does not carry a relation out; nothing when it does. `depends_on` orders two parts and `parallel` states
/// that they do not wait for each other. Whatever publishes a model and whatever tells a merchant about a relation asks here.
fn not_carried_out(relation: &ModelRelation) -> Option<String> {
    let plain = ModelRelation {
        condition: None,
        resource_key: None,
        settlement_group: None,
        compensation_policy: None,
        offset_secs: None,
        temporal_anchor: None,
        ..relation.clone()
    };
    let known = matches!(
        relation.kind,
        RelationKind::DependsOn | RelationKind::Parallel
    );
    (!known || *relation != plain).then(|| {
        format!(
            "relation {} between '{}' and '{}' is not carried out; state depends_on or parallel",
            json!(relation.kind),
            relation.from,
            relation.to
        )
    })
}

/// Refuse relations a model cannot be published with.
fn admit(graph: &RelationGraph) -> Result<()> {
    if graph.relations.len() > MAX_RELATIONS {
        return Err(bad(format!("at most {MAX_RELATIONS} relations")));
    }
    if let Some(reason) = graph.relations.iter().find_map(not_carried_out) {
        return Err(bad(reason));
    }
    graph.validate().map_err(bad)
}

/// The relations as a graph over the parts, if a model can be published with them.
fn checked(parts: Option<&Value>, relations: Vec<ModelRelation>) -> Result<RelationGraph> {
    let graph = RelationGraph {
        instances: parts
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|parts| parts.keys().cloned())
            .collect(),
        relations,
    };
    admit(&graph)?;
    Ok(graph)
}

/// Refuse a definition whose relations, or those of a part of it, cannot be published. A model without relations passes.
pub(super) fn admit_definition(definition: &ModelDefinition) -> Result<()> {
    let value = |name: &str| {
        let default = || definition.parameters.get(name)?.default.as_ref();
        definition.values.get(name).or_else(default)
    };
    match value(PARTS) {
        Some(parts) => order(Some(parts), value(RELATIONS), "", &mut Vec::new()),
        None => Ok(()),
    }
}

/// What this server does with a relation.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Judged<'a> {
    kind: RelationKind,
    from: &'a str,
    to: &'a str,
    carried_out: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JudgedKind {
    kind: RelationKind,
    carried_out: bool,
}

/// What a merchant learns about relations before publishing: whether a model can be published with them, and for each one
/// and for every kind whether this server carries it out.
pub(crate) struct Judgement<'a> {
    pub publishable: bool,
    pub relations: Vec<Judged<'a>>,
    pub kinds: Vec<JudgedKind>,
}

/// Whether this server carries a kind out when a relation states nothing but its two parts.
fn judged_kind(kind: RelationKind) -> JudgedKind {
    let relation = ModelRelation {
        kind,
        from: String::new(),
        to: String::new(),
        condition: None,
        resource_key: None,
        settlement_group: None,
        compensation_policy: None,
        offset_secs: None,
        temporal_anchor: None,
    };
    JudgedKind {
        kind,
        carried_out: not_carried_out(&relation).is_none(),
    }
}

/// The kinds a tool may offer, because publishing accepts them.
pub(super) fn offered_kinds() -> Vec<RelationKind> {
    let kinds = RelationKind::ALL.map(judged_kind).into_iter();
    kinds
        .filter(|judged| judged.carried_out)
        .map(|judged| judged.kind)
        .collect()
}

pub(crate) fn judge(graph: &RelationGraph) -> Judgement<'_> {
    Judgement {
        publishable: admit(graph).is_ok(),
        relations: (graph.relations.iter())
            .map(|relation| {
                let reason = not_carried_out(relation);
                Judged {
                    kind: relation.kind,
                    from: &relation.from,
                    to: &relation.to,
                    carried_out: reason.is_none(),
                    reason,
                }
            })
            .collect(),
        kinds: RelationKind::ALL.map(judged_kind).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use veyndo_kernel::obligation_dag::ObligationState;

    fn relations(stated: Value) -> Vec<ModelRelation> {
        serde_json::from_value(stated).unwrap()
    }

    fn definition() -> ModelDefinition {
        ModelDefinition {
            id: "day".into(),
            version: "1.0.0".into(),
            parameters: BTreeMap::new(),
            values: BTreeMap::from([(
                PARTS.into(),
                json!({"goods": {}, "lesson": {}, "usage": {}}),
            )]),
            entries: Vec::new(),
            exports: Vec::new(),
        }
    }

    fn node(key: &str) -> ObligationNode {
        ObligationNode {
            node_key: key.into(),
            debtor_party: "merchant".into(),
            creditor_party: "buyer".into(),
            type_uri: "veyndo:commitment:deliver".into(),
            payload: json!({}),
            state: ObligationState::Ready,
            trigger_kind: "manual".into(),
        }
    }

    #[test]
    fn a_part_waits_for_every_line_of_the_part_it_depends_on() {
        let mut model = definition();
        state(
            &mut model,
            &relations(json!([
                {"kind": "depends_on", "from": "goods", "to": "lesson"},
                {"kind": "depends_on", "from": "goods", "to": "lesson"},
                {"kind": "parallel", "from": "goods", "to": "usage"},
            ])),
        )
        .unwrap();
        let nodes = [
            "goods:a",
            "goods:b",
            "goodsplus:x",
            "lesson:one",
            "usage:meter",
        ]
        .map(node);
        let found: Vec<(String, String)> = edges(&model.values, &nodes)
            .unwrap()
            .into_iter()
            .map(|edge| (edge.from_node, edge.to_node))
            .collect();
        assert_eq!(
            found,
            [
                ("goods:a".into(), "lesson:one".into()),
                ("goods:b".into(), "lesson:one".into())
            ]
        );
    }

    #[test]
    fn the_order_of_a_composition_holds_where_it_is_a_part_of_another_one() {
        let mut inner = definition();
        let stated = |kind: &str| json!({"kind": kind, "from": "goods", "to": "lesson"});
        state(&mut inner, &relations(json!([stated("depends_on")]))).unwrap();
        let mut outer = definition();
        let part = |inner: &ModelDefinition| json!({"day": {"version": "1.0.0", "parameters": inner.values}, "usage": {}});
        outer.values.insert(PARTS.into(), part(&inner));
        let nodes = ["day:goods:a", "day:lesson:one", "usage:meter", "goods:a"].map(node);
        let order = |outer: &ModelDefinition| -> Vec<(String, String)> {
            let edges = edges(&outer.values, &nodes).unwrap().into_iter();
            edges.map(|edge| (edge.from_node, edge.to_node)).collect()
        };
        let own = ("day:goods:a".to_string(), "day:lesson:one".to_string());
        assert_eq!(order(&outer), std::slice::from_ref(&own));
        // The order of the parts applies to every line of the composition beside its own order.
        let after = json!([{"kind": "depends_on", "from": "day", "to": "usage"}]);
        state(&mut outer, &relations(after)).unwrap();
        let usage = |first: &str| (first.to_string(), "usage:meter".to_string());
        assert_eq!(
            order(&outer),
            [own, usage("day:goods:a"), usage("day:lesson:one")]
        );
        // A part with a contradiction from an earlier release cannot be used in a new model.
        let both = json!([stated("depends_on"), stated("parallel")]);
        inner.values.insert(RELATIONS.into(), both);
        outer.values.insert(PARTS.into(), part(&inner));
        let refused = admit_definition(&outer).unwrap_err().1;
        assert!(refused.contains("(goods, lesson)"), "{refused}");
        assert!(edges(&outer.values, &nodes).is_err());
    }

    #[test]
    fn a_model_without_relations_stays_as_it_was() {
        let mut model = definition();
        state(&mut model, &[]).unwrap();
        assert_eq!(model, definition());
        assert!(edges(&model.values, &[node("goods:a")]).unwrap().is_empty());
    }

    #[test]
    fn a_relation_the_server_does_not_carry_out_is_refused() {
        for (stated, expected) in [
            (
                json!([{"kind": "alternative", "from": "goods", "to": "lesson"}]),
                "not carried out",
            ),
            (
                json!([{"kind": "depends_on", "from": "goods", "to": "lesson", "offsetSecs": 60}]),
                "not carried out",
            ),
            (
                json!([{"kind": "depends_on", "from": "goods", "to": "rental"}]),
                "unknown instance",
            ),
            (
                json!([{"kind": "depends_on", "from": "goods", "to": "goods"}]),
                "self-referential",
            ),
            (
                json!([{"kind": "depends_on", "from": "goods", "to": "lesson"}, {"kind": "depends_on", "from": "lesson", "to": "goods"}]),
                "cycle",
            ),
            (
                json!([{"kind": "parallel", "from": "goods", "to": "lesson"}, {"kind": "depends_on", "from": "lesson", "to": "goods"}]),
                "contradictory relations on (goods, lesson): parallel conflicts with the dependency lesson -> goods",
            ),
            (
                json!([
                    {"kind": "depends_on", "from": "goods", "to": "lesson"},
                    {"kind": "depends_on", "from": "lesson", "to": "usage"},
                    {"kind": "parallel", "from": "usage", "to": "goods"},
                ]),
                "contradictory relations on (usage, goods): parallel conflicts with the dependency goods -> lesson -> usage",
            ),
        ] {
            let mut model = definition();
            let refused = state(&mut model, &relations(stated.clone())).unwrap_err();
            assert!(refused.1.contains(expected), "{}", refused.1);
            // An imported definition states its relations itself and is checked the same way.
            model.values.insert(RELATIONS.into(), stated);
            assert!(edges(&model.values, &[]).is_err());
            assert_eq!(admit_definition(&model).unwrap_err().1, refused.1);
            // A value can come from the default of its parameter as well.
            let stated = model.values.remove(RELATIONS);
            assert!(admit_definition(&model).is_ok());
            let default = ParameterSpec {
                value_type: "array".into(),
                required: false,
                unit: None,
                default: stated,
            };
            model.parameters.insert(RELATIONS.into(), default);
            assert_eq!(admit_definition(&model).unwrap_err().1, refused.1);
        }
    }

    #[test]
    fn the_judgement_of_a_relation_is_the_one_publishing_uses() {
        let detail = |kind: RelationKind| match kind {
            RelationKind::Conditional => json!({"condition": "approved"}),
            RelationKind::SharedResource => json!({"resourceKey": "device"}),
            RelationKind::SharedSettlement => json!({"settlementGroup": "invoice"}),
            RelationKind::CompensatesWith => json!({"compensationPolicy": "terminate"}),
            RelationKind::TemporalCoupling => {
                json!({"offsetSecs": 900, "temporalAnchor": "after_completion"})
            }
            _ => json!({}),
        };
        let tool = super::super::schema_core("commerce.models.compile").unwrap();
        let offered = "/properties/relations/items/properties/kind/enum";
        let offered = tool.pointer(offered).and_then(Value::as_array).unwrap();
        for kind in RelationKind::ALL {
            let mut stated = json!({"kind": kind, "from": "goods", "to": "lesson"});
            stated
                .as_object_mut()
                .unwrap()
                .extend(detail(kind).as_object().unwrap().clone());
            let graph = RelationGraph {
                instances: ["goods".to_string(), "lesson".to_string()].into(),
                relations: relations(json!([stated])),
            };
            assert!(graph.validate().is_ok());
            let published = state(&mut definition(), &graph.relations);
            let judged = judge(&graph);
            assert_eq!(judged.publishable, published.is_ok(), "{kind:?}");
            assert_eq!(judged.relations[0].carried_out, published.is_ok());
            let of_kind = judged.kinds.iter().find(|one| one.kind == kind).unwrap();
            assert_eq!(of_kind.carried_out, published.is_ok());
            assert_eq!(offered.contains(&json!(kind)), published.is_ok());
            assert_eq!(
                judged.relations[0].reason,
                published.err().map(|refused| refused.1)
            );
        }
    }
}
