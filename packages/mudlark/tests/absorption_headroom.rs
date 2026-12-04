// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Value headroom during eviction.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `eviction_at_the_value_limit_conserves_the_total` | absorption never counts the moved value twice |

use torrust_mudlark::invariants::check_all_invariants;
use torrust_mudlark::{Config, GvGraph};

#[test]
fn eviction_at_the_value_limit_conserves_the_total() {
    let mut graph = GvGraph::<u8, u8, 8>::new(Config {
        split_threshold: 1,
        depth_create: 1,
        depth_evict: 2,
        budget: None,
        alpha_relax: 0.5,
        bounded_eviction: true,
    });
    for (coordinate, weight) in [(0, 2), (128, 2), (0, 6), (0, 1), (0, 18), (0, 226)] {
        graph.observe(coordinate, weight);
    }
    assert_eq!(graph.total_sum(), u8::MAX);
    let before = check_all_invariants(&graph);
    assert!(before.violations.is_empty(), "{:?}", before.violations);

    assert!(graph.check_evictions() > 0);
    assert_eq!(graph.total_sum(), u8::MAX);
    let report = check_all_invariants(&graph);
    assert!(report.violations.is_empty(), "{:?}", report.violations);
}
