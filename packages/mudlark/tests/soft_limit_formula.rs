// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! The stored soft limit describes the live depth gates.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `soft_limit_tracks_relaxed_gates` | accessor matches the formula after gate movement |

use torrust_mudlark::{Config, GvGraph};

#[test]
fn soft_limit_tracks_relaxed_gates() {
    let budget = 100;
    let mut graph = GvGraph::<u8, u64, 8>::new(Config {
        split_threshold: u64::MAX,
        depth_create: 6,
        depth_evict: 7,
        budget: Some(budget),
        alpha_relax: 0.5,
        bounded_eviction: true,
    });
    let before = graph.depth_create();
    graph.observe(0, 1u64);
    assert!(graph.depth_create() > before);

    let convergence = 2 * (graph.depth_create() as usize).saturating_sub(1);
    assert_eq!(graph.soft_limit(), Some(budget - graph.headroom().max(convergence)));
}
