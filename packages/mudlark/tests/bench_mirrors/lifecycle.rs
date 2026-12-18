// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Mirror tests for Family 4 — Lifecycle benchmarks.
//!
//! | Test | Workload |
//! | --- | --- |
//! | `mirror_lifecycle_decay` | Spread then decay |
//! | `mirror_lifecycle_policy_contraction` | Spread then removal to one |
//! | `mirror_lifecycle_decay_then_contraction` | Spread, decay, then removal to one |
//! | `mirror_lifecycle_decay_selective` | Selectivity sweep |
//! | `mirror_lifecycle_decay_skewed` | Skewed decay |
//! | `mirror_lifecycle_policy_contraction_skewed` | Skewed removal to one |
//! | `mirror_lifecycle_policy_contraction_to_249` | Wide spread then representative removal |

use torrust_mudlark::PolicyLimit;
use torrust_mudlark::invariants::assert_invariants;
use torrust_mudlark::testing::Plan;

use crate::{init_tracing, support};

fn build(plan: &Plan<u64, u64>, hard: Option<u64>, check_every: usize) -> torrust_mudlark::GraphOwner<u64, u64, 8> {
    let mut owner = support::checked_owner::<u64, u64, 8>(5, 3, hard);
    for (index, &(coord, delta)) in plan.observations.iter().enumerate() {
        owner.observe(coord, delta).expect("mirror observation");
        if (index + 1) % check_every == 0 {
            assert_invariants(support::ready(&owner));
        }
    }
    owner
}

#[test]
fn mirror_lifecycle_decay() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().spread(256, 6, 8_000);
    let mut g = build(&plan, None, 800);
    let root = support::ready(&g).g_root();
    g.decay(root, 0.95, 0.5).expect("mirror decay");
    assert_invariants(support::ready(&g));
}

#[test]
fn mirror_lifecycle_policy_contraction() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().spread(256, 6, 900);
    let mut g = build(&plan, None, 90);
    let report = g
        .set_policy_limit(Some(PolicyLimit::new(1).expect("valid target")))
        .expect("mirror contraction");
    assert!(report.removed > 0);
    assert_eq!(g.ready_limits().expect("ready graph").live_count, 1);
    assert_invariants(support::ready(&g));
}

#[test]
fn mirror_lifecycle_decay_then_contraction() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().spread(256, 6, 1_000);
    let mut g = build(&plan, None, 100);
    let root = support::ready(&g).g_root();
    g.decay(root, 0.95, 0.5).expect("mirror decay");
    let report = g
        .set_policy_limit(Some(PolicyLimit::new(1).expect("valid target")))
        .expect("mirror contraction");
    assert!(report.removed > 0);
    assert_eq!(g.ready_limits().expect("ready graph").live_count, 1);
    assert_invariants(support::ready(&g));
}

#[test]
fn mirror_lifecycle_decay_selective() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().spread(256, 6, 2_000);
    for q in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let mut g = build(&plan, None, 200);
        let root = support::ready(&g).g_root();
        g.decay(root, 0.95, q).expect("mirror decay");
        assert_invariants(support::ready(&g));
    }
}

#[test]
fn mirror_lifecycle_decay_skewed() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().skewed(256, 8_000);
    let mut g = build(&plan, None, 800);
    let root = support::ready(&g).g_root();
    g.decay(root, 0.95, 0.5).expect("mirror decay");
    assert_invariants(support::ready(&g));
}

#[test]
fn mirror_lifecycle_policy_contraction_skewed() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().skewed(256, 900);
    let mut g = build(&plan, None, 90);
    let report = g
        .set_policy_limit(Some(PolicyLimit::new(1).expect("valid target")))
        .expect("mirror contraction");
    assert!(report.removed > 0);
    assert_eq!(g.ready_limits().expect("ready graph").live_count, 1);
    assert_invariants(support::ready(&g));
}

#[test]
fn mirror_lifecycle_policy_contraction_to_249() {
    let _t = init_tracing();
    let plan = Plan::<u64, u64>::new().spread(65_536, 6, 5_000);
    let mut graph = support::checked_owner::<u64, u64, 16>(5, 8, None);
    for (index, &(coord, delta)) in plan.observations.iter().enumerate() {
        graph.observe(coord, delta).expect("wide mirror observation");
        if (index + 1) % 1_000 == 0 {
            assert_invariants(support::ready(&graph));
        }
    }
    let report = graph
        .set_policy_limit(Some(PolicyLimit::new(249).expect("valid target")))
        .expect("representative contraction");
    assert!(report.removed > 0);
    assert_eq!(graph.ready_limits().expect("ready graph").live_count, 249);
    assert_invariants(support::ready(&graph));
}
