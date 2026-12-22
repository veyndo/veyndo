//! Relations between the parts of a composed model: stored with the model, covered by its digest and carried out as edges between the obligations of the parts.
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

/// The edges between the obligations of a composed model: a part that depends on another one waits for every line of it.
pub(super) fn edges(
    parameters: &BTreeMap<String, Value>,
    obligations: &[ObligationNode],
) -> Result<Vec<ObligationEdge>> {
    let Some(stated) = parameters.get(RELATIONS) else {
        return Ok(Vec::new());
    };
    let relations = serde_json::from_value(stated.clone()).map_err(|e| bad(e.to_string()))?;
    let graph = checked(parameters.get(PARTS), relations)?;
    let lines = |part: &str| {
        let prefix = format!("{part}:");
        obligations
            .iter()
            .map(|node| &node.node_key)
            .filter(move |key| key.starts_with(&prefix))
    };
    let mut edges = BTreeMap::new();
    for relation in graph
        .relations
        .iter()
        .filter(|relation| relation.kind == RelationKind::DependsOn)
    {
        for first in lines(&relation.from) {
            for then in lines(&relation.to) {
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

/// The relations as a graph over the parts. Only what the server carries out is accepted: `depends_on` orders two parts,
/// `parallel` states that they do not wait for each other.
fn checked(parts: Option<&Value>, relations: Vec<ModelRelation>) -> Result<RelationGraph> {
    if relations.len() > MAX_RELATIONS {
        return Err(bad(format!("at most {MAX_RELATIONS} relations")));
    }
    for relation in &relations {
        let plain = ModelRelation {
            kind: relation.kind,
            from: relation.from.clone(),
            to: relation.to.clone(),
            condition: None,
            resource_key: None,
            settlement_group: None,
            compensation_policy: None,
            offset_secs: None,
            temporal_anchor: None,
        };
        if !matches!(
            relation.kind,
            RelationKind::DependsOn | RelationKind::Parallel
        ) || *relation != plain
        {
            return Err(bad(format!(
                "relation {} between '{}' and '{}' is not carried out; state depends_on or parallel",
                json!(relation.kind),
                relation.from,
                relation.to
            )));
        }
    }
    let graph = RelationGraph {
        instances: parts
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|parts| parts.keys().cloned())
            .collect(),
        relations,
    };
    graph.validate().map_err(bad)?;
    Ok(graph)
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
        ] {
            let mut model = definition();
            let refused = state(&mut model, &relations(stated.clone())).unwrap_err();
            assert!(refused.1.contains(expected), "{}", refused.1);
            // An imported definition states its relations itself and is checked the same way.
            model.values.insert(RELATIONS.into(), stated);
            assert!(edges(&model.values, &[]).is_err());
        }
    }
}
