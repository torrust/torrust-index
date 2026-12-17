// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Mirror tests for Family 4 — Lifecycle benchmarks (decay + eviction).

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
fn mirror_lifecycle_eviction() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().spread(256, 6, 900);
    let mut g = build(&plan, Some(500), 90);
    g.maintain().expect("mirror maintenance");
    assert_invariants(support::ready(&g));
}

#[test]
fn mirror_lifecycle_decay_evict() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().spread(256, 6, 1_000);
    let mut g = build(&plan, Some(500), 100);
    let root = support::ready(&g).g_root();
    g.decay(root, 0.95, 0.5).expect("mirror decay");
    g.maintain().expect("mirror maintenance");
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
fn mirror_lifecycle_eviction_skewed() {
    let _t = init_tracing();

    let plan = Plan::<u64, u64>::new().skewed(256, 900);
    let mut g = build(&plan, Some(500), 90);
    g.maintain().expect("mirror maintenance");
    assert_invariants(support::ready(&g));
}
