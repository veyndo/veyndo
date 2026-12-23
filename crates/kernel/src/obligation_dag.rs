//! Atom 5 (Obligation DAG): Acyclic bilateral commitments, topological verification, and precondition readiness.
use crate::references::impersonal_document;
use crate::traits::KernelError;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// State of a bilateral obligation node in an Agreement's DAG.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ObligationState {
    Pending,
    Ready,
    Satisfied,
    Cancelled,
}

impl ObligationState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Ready => "ready",
            Self::Satisfied => "satisfied",
            Self::Cancelled => "cancelled",
        }
    }
}

/// What can settle an obligation: a person's word (`manual`, `attestation`), the commit itself (`on_commit`), the shop's records (`auto`) or the outcome of an external effect (`effect`, `outbox`).
pub const TRIGGER_KINDS: [&str; 6] = [
    "manual",
    "attestation",
    "on_commit",
    "auto",
    "effect",
    "outbox",
];

/// Bilateral commitment node (`debtor -> creditor`, typed capability URI, payload, state).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObligationNode {
    pub node_key: String,
    pub debtor_party: String,
    pub creditor_party: String,
    pub type_uri: String,
    #[serde(default)]
    pub payload: serde_json::Value,
    #[serde(default = "default_pending")]
    pub state: ObligationState,
    #[serde(default = "default_trigger")]
    pub trigger_kind: String,
}

impl ObligationNode {
    /// Refuses a trigger nothing in the kernel acts on: such an obligation would stay open forever, or be settled by whom its author did not mean.
    /// Its payload stays in the history of every agreement and names no person.
    pub fn validate(&self) -> Result<(), KernelError> {
        if TRIGGER_KINDS.contains(&self.trigger_kind.as_str()) {
            return impersonal_document(
                &format!("payload of obligation '{}'", self.node_key),
                &self.payload,
            );
        }
        Err(KernelError::validation(format!(
            "obligation '{}' has the unknown triggerKind '{}'; known are {}",
            self.node_key,
            self.trigger_kind,
            TRIGGER_KINDS.join(", ")
        )))
    }
}

fn default_pending() -> ObligationState {
    ObligationState::Pending
}

fn default_trigger() -> String {
    "manual".into()
}

/// Directed precondition edge (`from_node` must settle before `to_node` becomes ready).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObligationEdge {
    pub from_node: String,
    pub to_node: String,
    #[serde(default = "default_precondition")]
    pub edge_kind: String,
}

fn default_precondition() -> String {
    "precondition".into()
}

/// Directed Acyclic Graph of Obligations with compile-time and pre-commit cycle rejection.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObligationDag {
    pub nodes: Vec<ObligationNode>,
    pub edges: Vec<ObligationEdge>,
}

impl ObligationDag {
    pub fn new(nodes: Vec<ObligationNode>, edges: Vec<ObligationEdge>) -> Self {
        Self { nodes, edges }
    }

    /// Formal Invariant #1: Prove zero cycles exist via deterministic Kahn topological sort.
    pub fn validate_acyclic(&self) -> Result<Vec<String>, KernelError> {
        let mut keys = BTreeSet::new();
        for n in &self.nodes {
            if n.node_key.trim().is_empty() {
                return Err(KernelError::validation(
                    "obligation node_key must not be empty",
                ));
            }
            if !keys.insert(n.node_key.clone()) {
                return Err(KernelError::validation(format!(
                    "duplicate obligation node_key '{}'",
                    n.node_key
                )));
            }
        }

        let mut indegree: BTreeMap<&str, usize> =
            keys.iter().map(|k| (k.as_str(), 0usize)).collect();
        let mut adj: BTreeMap<&str, BTreeSet<&str>> =
            keys.iter().map(|k| (k.as_str(), BTreeSet::new())).collect();

        for edge in &self.edges {
            if edge.from_node == edge.to_node {
                return Err(KernelError::validation(format!(
                    "self-loop edge on obligation '{}'",
                    edge.from_node
                )));
            }
            if !keys.contains(&edge.from_node) || !keys.contains(&edge.to_node) {
                return Err(KernelError::validation(format!(
                    "dangling obligation edge '{}' -> '{}'",
                    edge.from_node, edge.to_node
                )));
            }
            if adj
                .get_mut(edge.from_node.as_str())
                .expect("checked node")
                .insert(edge.to_node.as_str())
            {
                *indegree
                    .get_mut(edge.to_node.as_str())
                    .expect("checked target") += 1;
            }
        }

        let mut queue: VecDeque<&str> = indegree
            .iter()
            .filter_map(|(k, &deg)| if deg == 0 { Some(*k) } else { None })
            .collect();
        let mut topo = Vec::with_capacity(keys.len());

        while let Some(cur) = queue.pop_front() {
            topo.push(cur.to_string());
            if let Some(neighbors) = adj.get(cur) {
                for &next in neighbors {
                    let deg = indegree.get_mut(next).expect("neighbor exists");
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push_back(next);
                    }
                }
            }
        }

        if topo.len() != keys.len() {
            let stuck: Vec<&str> = indegree
                .into_iter()
                .filter_map(|(k, d)| if d > 0 { Some(k) } else { None })
                .collect();
            return Err(KernelError::validation(format!(
                "obligation DAG contains cycle involving [{}]",
                stuck.join(", ")
            )));
        }

        Ok(topo)
    }

    /// Return keys of obligations that are not yet terminal and whose preconditions are all satisfied or left out.
    pub fn executable_nodes(&self) -> Vec<&ObligationNode> {
        let settled: BTreeSet<&str> = self
            .nodes
            .iter()
            .filter(|n| {
                matches!(
                    n.state,
                    ObligationState::Satisfied | ObligationState::Cancelled
                )
            })
            .map(|n| n.node_key.as_str())
            .collect();
        self.nodes
            .iter()
            .filter(|n| matches!(n.state, ObligationState::Pending | ObligationState::Ready))
            .filter(|n| {
                self.edges
                    .iter()
                    .filter(|e| e.to_node == n.node_key)
                    .all(|e| settled.contains(e.from_node.as_str()))
            })
            .collect()
    }
}
