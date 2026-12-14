//! Backward composition of finite, typed capabilities. A proof describes dependencies, never authority.
use crate::digest;
use serde::Serialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// One invocation per id. The revision commits to its contract and any supplied inputs.
pub struct Rule<T> {
    pub revision: String,
    pub needs: BTreeSet<T>,
    pub yields: BTreeSet<T>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Edge<T> {
    pub need: T,
    pub from: String,
}

#[derive(Debug, Serialize)]
pub struct Node<T> {
    pub id: String,
    pub inputs: Vec<Edge<T>>,
    pub stamp: String,
}

#[derive(Debug, Serialize)]
pub struct Proof<T> {
    pub nodes: Vec<Node<T>>,
    pub outputs: Vec<Edge<T>>,
    pub digest: String,
}

impl<T> Proof<T> {
    pub fn stamps(&self) -> BTreeMap<String, String> {
        self.nodes
            .iter()
            .map(|n| (n.id.clone(), n.stamp.clone()))
            .collect()
    }
    /// Structural invalidation only. Runtime observations and authorizations are never reused.
    pub fn changed(&self, before: &BTreeMap<String, String>) -> BTreeSet<String> {
        let now = self.stamps();
        now.keys()
            .chain(before.keys())
            .filter(|k| now.get(*k) != before.get(*k))
            .cloned()
            .collect()
    }
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostics<T> {
    pub expanded: usize,
    pub truncated: bool,
    pub missing: BTreeSet<T>,
    pub cycles: usize,
    pub over_budget: bool,
    pub rejected: BTreeSet<String>,
}

pub struct Search<T, P> {
    pub diagnostics: Diagnostics<T>,
    pub choices: Vec<(Proof<T>, P)>,
}

#[derive(Clone)]
struct Partial<T> {
    open: Vec<(Option<String>, T)>,
    nodes: BTreeMap<String, Vec<Edge<T>>>,
    outputs: Vec<Edge<T>>,
}

impl<T: Ord + Clone + Serialize> Partial<T> {
    fn assign(&mut self, to: Option<String>, need: T, id: &str, rule: &Rule<T>) {
        let edge = Edge {
            need,
            from: id.into(),
        };
        match to {
            Some(target) => self.nodes.get_mut(&target).unwrap().push(edge),
            None => self.outputs.push(edge),
        }
        if !self.nodes.contains_key(id) {
            self.nodes.insert(id.into(), vec![]);
            self.open
                .extend(rule.needs.iter().cloned().map(|t| (Some(id.into()), t)));
        }
    }

    fn finish(mut self, scope: &str, rules: &BTreeMap<String, Rule<T>>) -> Option<Proof<T>> {
        let mut stamps = BTreeMap::new();
        let mut nodes = vec![];
        while !self.nodes.is_empty() {
            let id = self
                .nodes
                .iter()
                .find(|(_, edges)| edges.iter().all(|e| stamps.contains_key(&e.from)))?
                .0
                .clone();
            let inputs = self.nodes.remove(&id)?;
            let sources = inputs.iter().map(|e| &stamps[&e.from]).collect::<Vec<_>>();
            let rule = &rules[&id];
            let stamp = digest(&json!([1, scope, id, rule.revision, inputs, sources]));
            stamps.insert(id.clone(), stamp.clone());
            nodes.push(Node { id, inputs, stamp });
        }
        let outputs = self.outputs;
        let digest = digest(&json!([1, scope, stamps, outputs]));
        Some(Proof {
            nodes,
            outputs,
            digest,
        })
    }
}

/// Search by distinct invocation count. Each consumer chooses an origin for every
/// obligation, including when a shared producer is already in the graph. Only
/// complete acyclic graphs accepted by the host count towards the optimum.
pub fn solve<T: Ord + Clone + Serialize, P>(
    scope: &str,
    rules: &BTreeMap<String, Rule<T>>,
    goals: BTreeSet<T>,
    budget: usize,
    limit: usize,
    mut lower: impl FnMut(&Proof<T>) -> Result<P, String>,
) -> Search<T, P> {
    let mut index: BTreeMap<&T, Vec<&String>> = BTreeMap::new();
    for (id, rule) in rules {
        for t in &rule.yields {
            index.entry(t).or_default().push(id);
        }
    }
    let mut queue = BTreeMap::from([(
        0,
        vec![Partial {
            open: goals.into_iter().map(|t| (None, t)).collect(),
            nodes: BTreeMap::new(),
            outputs: vec![],
        }],
    )]);
    let mut created = 1;
    let mut result = Search {
        choices: vec![],
        diagnostics: Diagnostics {
            expanded: 0,
            truncated: false,
            missing: BTreeSet::new(),
            cycles: 0,
            over_budget: false,
            rejected: BTreeSet::new(),
        },
    };
    let d = &mut result.diagnostics;
    let mut best = budget;
    while let Some((cost, mut bucket)) = queue.pop_first() {
        if cost > best {
            break;
        }
        while let Some(mut state) = bucket.pop() {
            d.expanded += 1;
            let Some((to, t)) = state.open.pop() else {
                let Some(proof) = state.finish(scope, rules) else {
                    d.cycles += 1;
                    continue;
                };
                match lower(&proof) {
                    Ok(p) => {
                        best = cost;
                        result.choices.push((proof, p));
                        if result.choices.len() >= 16 {
                            d.truncated = true;
                            return result;
                        }
                    }
                    Err(reason) => {
                        d.rejected.insert(reason);
                    }
                }
                continue;
            };
            let Some(producers) = index.get(&t) else {
                d.missing.insert(t);
                d.missing.extend(
                    state
                        .open
                        .iter()
                        .filter(|(_, n)| !index.contains_key(n))
                        .map(|(_, n)| n.clone()),
                );
                continue;
            };
            for &id in producers {
                if to.as_ref() == Some(id) {
                    d.cycles += 1;
                    continue;
                }
                let next = cost + usize::from(!state.nodes.contains_key(id));
                if next > best {
                    d.over_budget |= next > budget;
                    continue;
                }
                if created >= limit {
                    d.truncated = true;
                    return result;
                }
                let mut child = state.clone();
                child.assign(to.clone(), t.clone(), id, &rules[id]);
                created += 1;
                if next == cost {
                    bucket.push(child);
                } else {
                    queue.entry(next).or_default().push(child);
                }
            }
        }
    }
    result
}

#[cfg(test)]
mod tests;
