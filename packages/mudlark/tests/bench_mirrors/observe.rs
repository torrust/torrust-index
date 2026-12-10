// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Mirror tests for Family 1 — Observe benchmarks.
//!
//! | Test | Workload |
//! | --- | --- |
//! | `mirror_observe_spread` | Uniform unsigned observations |
//! | `mirror_observe_spread_budgeted` | Uniform observations under a node budget |
//! | `mirror_observe_skewed` | Skewed observations |
//! | `mirror_observe_deep` | Deep sweep |
//! | `mirror_observe_zigzag` | Alternating extremes |
//! | `mirror_observe_diamond` | Diamond walk |
//! | `mirror_observe_golden_spiral` | Golden spiral walk |
//! | `mirror_observe_plateau_f64` | Float observations on one- and three-member plateau bases |

use torrust_mudlark::testing::*;

use crate::init_tracing;

#[cfg(feature = "dynamic-contour-tracking")]
#[test]
fn mirror_observe_plateau_f64() {
    use torrust_mudlark::invariants::check_all_invariants;
    use torrust_mudlark::{BasisEdge, Endpoint, GvGraph};

    let _t = init_tracing();
    let mut config = f64_default_config();
    config.depth_create = 8;
    config.depth_evict = 12;
    let plan = Plan::<u64, f64>::new().spread(65_536, 6.0, 512);
    let mut prepared: GvGraph<u64, f64, 16> = run_checked(config, &plan, 64);
    prepared.decay(prepared.g_root(), 0.0, 0.0);
    for (coord, expected_basis) in [(0_u64, 1_usize), (488, 3)] {
        let key = BasisEdge(Endpoint::Value(coord));
        let mut graph = prepared.clone();
        let before = graph.node_count();
        for _ in 0..64 {
            graph.observe(coord, 0.01);
            assert_eq!(check_all_invariants(&graph).violations, Vec::<String>::new());
        }
        assert_eq!(graph.node_count(), before);
        let plateau = *graph.plateaus().get(&key).expect("retained plateau");
        let range = graph.contour_range(key, BasisEdge(plateau.end)).expect("current range");
        assert_eq!(range.basis.len(), expected_basis);
        assert_eq!(plateau.sum.to_bits(), range.energy.to_bits());
    }
}

#[test]
fn mirror_observe_spread() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().spread(256, 6, 8_000);
    let _g = run_checked::<u64, u64, 8>(default_config(), &plan, 800);
}

#[test]
fn mirror_observe_spread_budgeted() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().spread(256, 6, 1_400);
    let _g = run_checked::<u64, u64, 8>(budget_config(500), &plan, 140);
}

#[test]
fn mirror_observe_skewed() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().skewed(256, 12_000);
    let _g = run_checked::<u64, u64, 8>(default_config(), &plan, 1_200);
}

#[test]
fn mirror_observe_deep() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().sweep(256, 3_000);
    let _g = run_checked::<u64, u64, 8>(deep_config(), &plan, 300);
}

#[test]
fn mirror_observe_zigzag() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().zigzag(0, 255, 6, 8_000);
    let _g = run_checked::<u64, u64, 8>(default_config(), &plan, 800);
}

#[test]
fn mirror_observe_diamond() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().diamond(256, 6, 8_000);
    let _g = run_checked::<u64, u64, 8>(default_config(), &plan, 800);
}

#[test]
fn mirror_observe_golden_spiral() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().golden_spiral(256, 6, 8_000);
    let _g = run_checked::<u64, u64, 8>(default_config(), &plan, 800);
}
