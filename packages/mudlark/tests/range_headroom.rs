// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Partial range contributions at the accumulator limit.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `partial_range_sum_stays_within_stored_total` | rounded overlap cannot exceed the represented nonnegative value |

use torrust_mudlark::{Config, GvGraph};

#[test]
fn partial_range_sum_stays_within_stored_total() {
    let mut graph = GvGraph::<u64, u64, 63>::new(Config {
        split_threshold: 1,
        depth_create: 3,
        depth_evict: 6,
        budget: None,
        alpha_relax: 0.5,
        bounded_eviction: true,
    });
    graph.observe(0, u64::MAX - 2);
    graph.observe(0, 2u64);
    assert_eq!(graph.total_sum(), u64::MAX);

    let partial = graph.range_sum(0..(1u64 << 63) - 1);
    assert!(partial <= graph.total_sum());
}
