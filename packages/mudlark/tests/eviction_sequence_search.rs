// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Short small-parameter search over bounded observation prefixes.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `short_u8_bounded_sequences_preserve_counts` | independent totals and reachable-node counts after each completed boundary |

use torrust_mudlark::GvGraph;
use torrust_mudlark::invariants::check_all_invariants;

mod support;

type Graph = GvGraph<u8, u8, 8>;

fn reachable_count(graph: &Graph) -> u32 {
    let mut count = 0;
    let mut stack = vec![graph.g_root()];
    while let Some(node) = stack.pop() {
        count += 1;
        if let Some(children) = graph.gnode_children(node) {
            stack.extend(children.left);
            stack.extend(children.right);
        }
    }
    count
}

fn explore(observations: &[(u8, u8)], total: u8, remaining: u8) {
    let mut owner = support::checked_owner::<u8, u8, 8>(1, 1, Some(3));
    for &(coordinate, weight) in observations {
        owner.observe(coordinate, weight).expect("bounded observation succeeds");
    }
    let graph = support::ready(&owner);
    assert_eq!(graph.total_sum(), total);
    assert_eq!(graph.node_count(), reachable_count(graph));
    let report = check_all_invariants(graph);
    assert!(report.violations.is_empty(), "{:?}", report.violations);
    if remaining == 0 {
        return;
    }

    for (coordinate, weight) in [(0, 2), (128, 18), (0, 226)] {
        if let Some(next_total) = total.checked_add(weight) {
            let mut next = observations.to_vec();
            next.push((coordinate, weight));
            explore(&next, next_total, remaining - 1);
        }
    }
}

#[test]
fn short_u8_bounded_sequences_preserve_counts() {
    explore(&[], 0, 4);
}
