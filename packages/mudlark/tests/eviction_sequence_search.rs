// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Short small-parameter search over observation and eviction prefixes
//! without a configured node budget.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `short_u8_eviction_sequences_preserve_counts` | independent totals and reachable-node counts after each action |

use torrust_mudlark::invariants::check_all_invariants;
use torrust_mudlark::{Config, GvGraph};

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

fn explore(graph: Graph, total: u8, remaining: u8) {
    assert_eq!(graph.total_sum(), total);
    assert_eq!(graph.node_count(), reachable_count(&graph));
    let report = check_all_invariants(&graph);
    assert!(report.violations.is_empty(), "{:?}", report.violations);
    if remaining == 0 {
        return;
    }

    for (coordinate, weight) in [(0, 2), (128, 18), (0, 226)] {
        if let Some(next_total) = total.checked_add(weight) {
            let mut next = graph.clone();
            next.observe(coordinate, weight);
            explore(next, next_total, remaining - 1);
        }
    }
    let mut next = graph;
    next.check_evictions();
    explore(next, total, remaining - 1);
}

#[test]
fn short_u8_eviction_sequences_preserve_counts() {
    let graph = Graph::new(Config {
        split_threshold: 1,
        depth_create: 1,
        depth_evict: 2,
        budget: None,
        alpha_relax: 0.5,
        bounded_eviction: true,
    });
    explore(graph, 0, 4);
}
