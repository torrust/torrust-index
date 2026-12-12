// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Float depth ceiling and decay correctness tests.
//!
//! Geometric depth stops at the configured unit resolution. Fractional
//! refinement, including `[2.0, 2.5)` and `[2.0, 2.25)`, remains a
//! requirement for a later opt-in refinement API.
//!
//! The decay tests verify the `GvGraph::decay` operation over f64
//! trees: boundary attenuation values (0.0 and 1.0), selective decay
//! (`q > 0`), subtree scoping, energy conservation, and repeated
//! application — all with full invariant checking after every
//! mutation.
//!
//! # Test index
//!
//! ## Depth computation
//!
//! | Test | Focus |
//! |------|-------|
//! | [`f64_depth_ceiling_at_unit_cells`] | finality at depth *N* |
//! | [`f64_depth_alternating_observations_invariants`] | alternating observations replay + post-decay invariants |
//! | [`f64_depth_hotspot_deep_splits`] | deep-split stress via single-hotspot plan |
//!
//! ## Decay
//!
//! | Test | Focus |
//! |------|-------|
//! | [`f64_decay_noop_at_attenuation_one`] | `att = 1.0` is a no-op |
//! | [`f64_decay_annihilation_zeroes_all`] | `att = 0.0` zeroes all energy |
//! | [`f64_decay_selective_preserves_invariants`] | selective decay (`q > 0`) preserves invariants |
//! | [`f64_decay_multiple_consecutive`] | 10 consecutive selective decays |
//! | [`f64_decay_energy_conservation_uniform`] | uniform decay: total ≈ before × attenuation |
//! | [`f64_decay_subtree_scoped`] | sibling subtree energy is unaffected |
//! | [`f64_decay_selective_q1_root_undecayed`] | at `q = 1.0`, subtree root's own energy is unchanged |

use crate::graph::GvGraph;
use crate::invariants::{assert_invariants, check_all_invariants, dump_gtree, dump_plateaus};
use crate::testing::{Plan, f64_deep_config, f64_default_config, run, run_checked, run_soft_checked};
use crate::tests::init_tracing;
use crate::traits::Coordinate;

// ── Helpers ─────────────────────────────────────────────────────

/// Alternating observation plan: 10 rounds of (2.0, +10.0) then
/// (10.0, +5.0).  Shared across most tests in this module.
fn f64_alternating_plan() -> Plan<f64, f64> {
    (0..10).fold(Plan::new(), |p, _| p.observe(2.0, 10.0).observe(10.0, 5.0))
}

/// Build and validate a populated `GvGraph<f64, f64, 4>` from the
/// alternating plan.
fn make_f64_graph() -> GvGraph<f64, f64, 4> {
    let g = run::<f64, f64, 4>(f64_default_config(), &f64_alternating_plan());
    assert_invariants(&g);
    g
}

// ── Depth computation regression ────────────────────────────────

/// A unit cell is final at the configured geometric depth.
#[test]
fn f64_depth_ceiling_at_unit_cells() {
    let _t = init_tracing();
    assert_eq!(<f64 as Coordinate>::cell_end(2.0, 4, 4), crate::Endpoint::Value(3.0));
    assert_eq!(<f64 as Coordinate>::midpoint(2.0, 4, 4), None);
    assert_eq!(<f64 as Coordinate>::cell_end(15.0, 4, 4), crate::Endpoint::Value(16.0));
}

// ── Invariant-checked f64 tree construction + decay ─────────────

/// Replay alternating f64 observations with soft invariant checks
/// on every step.  On failure, dumps full G-tree + plateau state
/// for diagnosis.  Then applies uniform decay and re-checks.
#[test]
fn f64_depth_alternating_observations_invariants() {
    let _t = init_tracing();

    let config = f64_default_config();
    let plan = f64_alternating_plan();

    let (mut g, errors) = run_soft_checked::<f64, f64, 4>(config, &plan, 1);

    if !errors.is_empty() {
        for (step, errs) in &errors {
            tracing::debug!("INVARIANT VIOLATION at step {step}:");
            for e in &errs.violations {
                tracing::debug!("  ✗ {e}");
            }
        }
        tracing::debug!("\n{}", dump_gtree(&g));
        tracing::debug!("{}", dump_plateaus(&g));

        for (i, gn) in g.gnodes().iter_occupied() {
            tracing::debug!("  G({i}) start={:?} depth={}", gn.lo, gn.depth);
        }

        panic!("Invariant violations during observation: {} failing step(s)", errors.len());
    }

    // Uniform decay — the original trigger for the depth bug.
    g.decay(g.g_root(), 0.5, 0.0);
    let post_decay_errs = check_all_invariants(&g);
    assert!(
        post_decay_errs.violations.is_empty(),
        "Post-decay invariant violations: {post_decay_errs:?}"
    );
}

// ── Deep-split hotspot ──────────────────────────────────────────

/// Feeds repeated observations at one float coordinate and checks that
/// the graph stops at the configured unit resolution.
#[test]
fn f64_depth_hotspot_deep_splits() {
    let _t = init_tracing();

    let config = f64_deep_config();
    let plan: Plan<f64, f64> = Plan::new().hotspot(2.0, 10.0, 100);

    // run_checked panics on first violation with a clear message.
    let g = run_checked::<f64, f64, 4>(config, &plan, 1);

    // Verify the tree actually grew beyond the root.
    assert!(g.node_count() > 1, "hotspot should have triggered splits");
    assert!(g.gnodes().iter_occupied().all(|(_, node)| node.depth <= 4));
    assert!(g.gnodes().iter_occupied().any(|(_, node)| node.depth == 4));
}

// ── f64 decay noop ──────────────────────────────────────────────

/// Decay with attenuation = 1.0 must leave the tree unchanged.
#[test]
fn f64_decay_noop_at_attenuation_one() {
    let _t = init_tracing();

    let mut g = make_f64_graph();
    let before = g.total_sum();
    g.decay(g.g_root(), 1.0, 0.0);

    assert!(
        (g.total_sum() - before).abs() < f64::EPSILON,
        "decay at att=1.0 should be a no-op"
    );
    assert_invariants(&g);
}

// ── f64 decay annihilation ──────────────────────────────────────

/// Decay with attenuation = 0.0 must zero all energy.
#[test]
fn f64_decay_annihilation_zeroes_all() {
    let _t = init_tracing();

    let mut g = make_f64_graph();
    assert!(g.total_sum() > 0.0);

    g.decay(g.g_root(), 0.0, 0.0);

    assert!(
        g.total_sum().abs() < f64::EPSILON,
        "decay at att=0.0 should zero all energy, got {}",
        g.total_sum()
    );
    assert_invariants(&g);
}

// ── f64 selective decay (q > 0) ─────────────────────────────────

/// Selective decay on an f64 tree preserves all invariants.
#[test]
fn f64_decay_selective_preserves_invariants() {
    let _t = init_tracing();

    let mut g = make_f64_graph();

    g.decay(g.g_root(), 0.6, 0.7);
    assert_invariants(&g);
}

// ── f64 multiple consecutive decays ─────────────────────────────

/// 10 consecutive selective decays on an f64 tree.
#[test]
fn f64_decay_multiple_consecutive() {
    let _t = init_tracing();

    let mut g = make_f64_graph();

    for _ in 0..10 {
        g.decay(g.g_root(), 0.9, 0.4);
        assert_invariants(&g);
    }
}

// ── f64 energy conservation ─────────────────────────────────────

/// After uniform decay (q=0), total energy ≈ before × attenuation.
#[test]
fn f64_decay_energy_conservation_uniform() {
    let _t = init_tracing();

    let mut g = make_f64_graph();

    let before = g.total_sum();
    g.decay(g.g_root(), 0.75, 0.0);
    let after = g.total_sum();

    // f64 accumulator: no integer truncation, tolerance is just
    // floating-point rounding.
    let expected = before * 0.75;
    assert!((after - expected).abs() < 1e-6, "expected ≈{expected}, got {after}");
    assert_invariants(&g);
}

// ── f64 subtree-scoped decay ────────────────────────────────────

/// Decay scoped to one subtree must leave the sibling untouched.
#[test]
fn f64_decay_subtree_scoped() {
    let _t = init_tracing();

    let mut g = make_f64_graph();

    let g_root = g.g_root();
    let left_child = g
        .gnodes()
        .get(g_root.index())
        .left
        .expect("expected left child after observations");
    let right_child = g
        .gnodes()
        .get(g_root.index())
        .right
        .expect("expected right child after observations");

    let right_before = g.gnodes().get(right_child.index()).sum_value();

    g.decay(g.gnode_id_from_slot(left_child), 0.5, 0.0);

    let right_after = g.gnodes().get(right_child.index()).sum_value();
    assert!(
        (right_before - right_after).abs() < f64::EPSILON,
        "right subtree should be unaffected by left-subtree decay"
    );
    assert_invariants(&g);
}

// ── f64 selective decay q=1 root undecayed ──────────────────────

/// At q = 1.0, the subtree root's own (`d_local` = 0) gets
/// `att^(1-1) = 1.0` — it should be unchanged.
#[test]
fn f64_decay_selective_q1_root_undecayed() {
    let _t = init_tracing();

    let mut g = make_f64_graph();
    let root = g.g_root();
    let root_own_before = g.gnodes().get(root.index()).own_value();

    g.decay(root, 0.5, 1.0);

    let root_own_after = g.gnodes().get(root.index()).own_value();
    assert!(
        (root_own_before - root_own_after).abs() < f64::EPSILON,
        "at q=1.0, subtree root own should be unchanged"
    );
    assert_invariants(&g);
}
