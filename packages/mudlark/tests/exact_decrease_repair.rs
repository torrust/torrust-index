// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Ordering repair after a decreasing observation on an exact graph.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `exact_decrease_repairs_weakened_uncles` | a lowered entry leaves no V-I3 finding |

use torrust_mudlark::invariants::check_all_invariants;
use torrust_mudlark::{Config, GvGraph};

#[test]
#[cfg_attr(
    all(feature = "dynamic-contour-tracking", debug_assertions),
    ignore = "the lossy float-to-integer observation has a retained plateau identity finding before ordering can be read"
)]
fn exact_decrease_repairs_weakened_uncles() {
    let mut graph = GvGraph::<u8, u64, 8>::new(Config {
        split_threshold: 1,
        depth_create: 1,
        depth_evict: 2,
        budget: None,
        alpha_relax: 0.5,
        bounded_eviction: true,
    });
    for (coordinate, weight) in [(0u8, 2u64), (128, 2), (0, 6), (0, 1), (0, 18)] {
        graph.observe(coordinate, weight);
    }
    assert_eq!(graph.total_sum(), 29);
    let before = check_all_invariants(&graph);
    assert!(before.violations.is_empty(), "{:?}", before.violations);

    graph.observe(0, -18.0f64);
    let report = check_all_invariants(&graph);
    let max_uncle: Vec<_> = report
        .violations
        .iter()
        .filter(|violation| violation.starts_with("V-I3"))
        .collect();
    assert!(max_uncle.is_empty(), "{max_uncle:?}");
}
