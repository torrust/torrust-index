// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Value-limit cases awaiting separate behavior decisions.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `dominant_path_stays_within_budget` | repeated hot splits at the hard budget |
//! | `saturating_cross_type_observation_leaves_no_partial_write` | plateau bookkeeping after a saturated own value |

use std::panic::{AssertUnwindSafe, catch_unwind};

use torrust_mudlark::invariants::check_all_invariants;
use torrust_mudlark::{Config, GvGraph};

#[test]
#[ignore = "ADR-M-018 says no split guard is needed; the dominant-path counterexample requires a separate budget decision"]
fn dominant_path_stays_within_budget() {
    let budget = 10;
    let mut graph = GvGraph::<u64, u64, 16>::new(Config {
        split_threshold: 1,
        depth_create: 1,
        depth_evict: 2,
        budget: Some(budget),
        alpha_relax: 0.5,
        bounded_eviction: true,
    });
    graph.observe(0, 2u64);
    for weight in [6u64, 18, 54, 162, 486, 1458, 4374, 13122, 39366] {
        graph.observe(0, weight);
        graph.observe(0, 1u64);
        assert!(graph.node_count() <= u32::try_from(budget).expect("budget fits node count"));
    }
}

#[test]
#[ignore = "ADR-M-043 retains the cross-type plateau identity limit; saturated observation behavior needs a separate decision"]
fn saturating_cross_type_observation_leaves_no_partial_write() {
    let mut graph = GvGraph::<u8, u8, 0>::new(Config {
        split_threshold: 255,
        depth_create: 1,
        depth_evict: 2,
        budget: None,
        alpha_relax: 0.5,
        bounded_eviction: true,
    });
    graph.observe(0, 250u8);
    let outcome = catch_unwind(AssertUnwindSafe(|| graph.observe(0, 10.0f64)));
    let expected_total = if outcome.is_ok() { 255 } else { 250 };
    assert_eq!(graph.total_sum(), expected_total);
    let report = check_all_invariants(&graph);
    assert!(report.violations.is_empty(), "{:?}", report.violations);
}
