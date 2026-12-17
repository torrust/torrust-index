// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Mirror tests for Family 5 — Spray benchmarks.
//!
//! | Test | Workload |
//! | --- | --- |
//! | `mirror_spray_cold_start` | Unbounded random growth |
//! | `mirror_spray_steady_state` | Narrow warmup and suffix at both configured ceilings |
//! | `mirror_spray_interleave` | Narrow observe and sample at both configured ceilings |
//! | `mirror_spray_scaling_budget` | Narrow spray at every named hard ceiling |
//! | `mirror_spray_wide_budget_pressure` | Wide pressure at four hard ceilings |
//! | `mirror_spray_wide_steady_state` | Wide warmup and suffix at both operating targets |

use torrust_mudlark::invariants::assert_invariants;
use torrust_mudlark::testing::*;

use crate::init_tracing;
use crate::support::{self, TestRng};

#[test]
fn mirror_spray_cold_start() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().random_spray(42, 256, 6, 18_000);
    let _g = run_checked::<u64, u64, 8>(default_config(), &plan, 1_800);
}

#[test]
fn mirror_spray_steady_state() {
    let _t = init_tracing();

    let warmup = Plan::<u64, u64>::new().random_spray(42, 256, 6, 750);
    let spray = Plan::<u64, u64>::new().random_spray(99, 256, 6, 750);
    for hard in [500, 839] {
        let mut g = support::checked_owner::<u64, u64, 8>(5, 3, Some(hard));
        g.extend_observations(warmup.observations.clone()).expect("spray warmup");
        for &(coord, delta) in &spray.observations {
            g.observe(coord, delta).expect("spray observation");
        }
        assert_invariants(support::ready(&g));
    }
}

#[test]
fn mirror_spray_interleave() {
    let _t = init_tracing();

    let warmup = Plan::<u64, u64>::new().random_spray(42, 256, 6, 750);
    let spray = Plan::<u64, u64>::new().random_spray(99, 256, 6, 750);
    for hard in [500, 839] {
        let mut g = support::checked_owner::<u64, u64, 8>(5, 3, Some(hard));
        g.extend_observations(warmup.observations.clone()).expect("spray warmup");
        let mut rng = TestRng(123);
        for &(coord, delta) in &spray.observations {
            g.observe(coord, delta).expect("spray observation");
            let _ = support::ready(&g).sample(&mut rng);
        }
        assert_invariants(support::ready(&g));
    }
}

#[test]
fn mirror_spray_scaling_budget() {
    let _t = init_tracing();

    for budget in [200, 239, 500, 839, 2_000, 3_839, 10_000, 19_839] {
        let plan = Plan::<u64, u64>::new().random_spray(42, 256, 6, 450);
        let _g = run_checked::<u64, u64, 8>(budget_config(budget), &plan, 45);
    }
}

#[test]
fn mirror_spray_wide_budget_pressure() {
    let _t = init_tracing();
    let plan = Plan::<u64, u64>::new().random_spray(42, 65_536, 6, 5_000);
    for hard in [200, 239, 500, 839] {
        super::observe::checked_wide_pressure(&plan, hard);
    }
}

#[test]
fn mirror_spray_wide_steady_state() {
    let _t = init_tracing();
    let warmup = Plan::<u64, u64>::new().random_spray(42, 65_536, 6, 5_000);
    for hard in [500, 839] {
        for n in [100, 1_000] {
            let mut graph = support::checked_owner::<u64, u64, 16>(5, 8, Some(hard));
            for (index, &(coord, delta)) in warmup.observations.iter().enumerate() {
                graph.observe(coord, delta).expect("wide spray warmup");
                if (index + 1) % 1_000 == 0 {
                    assert_invariants(support::ready(&graph));
                }
            }
            let spray = Plan::<u64, u64>::new().random_spray(99, 65_536, 6, n);
            for &(coord, delta) in &spray.observations {
                graph.observe(coord, delta).expect("wide spray observation");
            }
            assert_invariants(support::ready(&graph));
        }
    }
}
