//! Independent finite-state oracle and graph invariants for the domain-neutral composer.
use super::{BTreeMap, BTreeSet, Rule, solve};

fn rule(needs: &[u8], yields: &[u8]) -> Rule<u8> {
    Rule {
        revision: format!("{needs:?}/{yields:?}"),
        needs: needs.iter().copied().collect(),
        yields: yields.iter().copied().collect(),
    }
}

fn bits(mask: usize) -> Vec<u8> {
    (0..3).filter(|i| mask & (1 << i) != 0).collect()
}

#[test]
fn all_three_node_dependency_matrices_match_an_independent_forward_oracle() {
    for mask in 0..512 {
        let graph = (0..3)
            .map(|i| (i.to_string(), rule(&bits(mask >> (3 * i)), &[i as u8])))
            .collect();
        let mut distance = [usize::MAX; 8];
        distance[0] = 0;
        for state in 0..8 {
            for i in 0..3 {
                let need = (mask >> (3 * i)) & 7;
                if state & need == need {
                    let next = state | (1 << i);
                    distance[next] = distance[next].min(distance[state].saturating_add(1));
                }
            }
        }
        for goal in 1..8 {
            let expected = (0..8)
                .filter(|s| s & goal == goal)
                .map(|s| distance[s])
                .min()
                .unwrap();
            let found = solve(
                "t",
                &graph,
                bits(goal).into_iter().collect(),
                3,
                128,
                |_| Ok(()),
            );
            assert!(!found.diagnostics.truncated);
            assert_eq!(
                found
                    .choices
                    .first()
                    .map_or(usize::MAX, |p| p.0.nodes.len()),
                expected,
                "{mask} {goal}"
            );
        }
    }
}

#[test]
fn shared_outputs_alternatives_and_invalidation() {
    let mut graph = BTreeMap::from([
        ("λ".into(), rule(&[], &[1, 2])),
        ("x".into(), rule(&[1], &[3])),
        ("z".into(), rule(&[2], &[4])),
        ("q".into(), rule(&[3, 4], &[5])),
        ("alt".into(), rule(&[], &[1, 2])),
    ]);
    let run = |graph: &BTreeMap<String, Rule<u8>>, scope: &str| {
        solve(scope, graph, BTreeSet::from([5]), 4, 256, |_| Ok(()))
    };
    let result = run(&graph, "t");
    assert_eq!(result.choices.len(), 2);
    let before = result.choices[0].0.stamps();
    graph.get_mut("x").unwrap().revision.push('2');
    let after = run(&graph, "t");
    assert_eq!(
        after.choices[0].0.changed(&before),
        BTreeSet::from(["x".into(), "q".into()])
    );
    assert_eq!(run(&graph, "other").choices[0].0.changed(&before).len(), 4);
    assert!(
        solve("t", &graph, BTreeSet::from([5]), 3, 256, |_| Ok(()))
            .diagnostics
            .over_budget
    );
    assert!(
        solve("t", &graph, BTreeSet::from([5]), 4, 2, |_| Ok(()))
            .diagnostics
            .truncated
    );
}

#[test]
fn a_new_provider_closes_a_gap_and_a_rejected_shortcut_does_not_hide_it() {
    let mut rules = BTreeMap::from([
        ("a".into(), rule(&[1], &[2])),
        ("b".into(), rule(&[2], &[1])),
    ]);
    let run = |r: &BTreeMap<String, Rule<u8>>| {
        solve("t", r, BTreeSet::from([2, 3]), 5, 128, |p| {
            if p.nodes.iter().any(|n| n.id == "shortcut") {
                Err("incompatible".into())
            } else {
                Ok(())
            }
        })
    };
    assert!(run(&rules).diagnostics.missing.contains(&3));
    rules.insert("seed".into(), rule(&[], &[3]));
    assert!(run(&rules).diagnostics.cycles > 0);
    rules.insert("bridge".into(), rule(&[3], &[1]));
    rules.insert("shortcut".into(), rule(&[], &[2, 3]));
    let result = run(&rules);
    assert_eq!(result.choices.len(), 1);
    assert_eq!(result.choices[0].0.nodes.len(), 3);
    assert!(result.diagnostics.rejected.contains("incompatible"));
}
