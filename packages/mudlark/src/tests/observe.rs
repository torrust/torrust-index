// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Correctness tests for **`GvGraph::observe()`** (§IDEA M-8).
//!
//! `observe` is the primary mutation entry-point: it inserts energy at a
//! coordinate, propagates g-sums up the tree, manages the V-layer
//! entries, and drives the full split → violation → eviction pipeline.
//! These tests exercise each stage in isolation and in combination:
//!
//! * **Accumulation** — energy is recorded in `own`/`sum` and mirrored
//!   in the V-entry intensity, both for repeated and distinct coords.
//! * **Routing** — after a split, subsequent observations land in the
//!   correct child and g-sums propagate back to the root.
//! * **Split triggers** — bootstrap and cascading splits fire (or not)
//!   based on the threshold, and V-entry terminal flags flip correctly.
//! * **Violations & eviction** — the violations queue is fully drained
//!   by the time `observe` returns, and the hard budget guarantee
//!   (ADR-M-018) is never breached.
//! * **Boundary coordinates** — domain extremes (0 and max) route to
//!   the expected children.
//! * **Plateaus** — when `dynamic-contour-tracking` is enabled, plateau
//!   sums and structure are maintained.
//!
//! # Test index
//!
//! ## Accumulation — single & additive
//!
//! | Test | Focus |
//! |------|-------|
//! | [`observe_accumulates_own`] | single observation sets `own` and `sum` on root |
//! | [`observe_updates_v_entry_intensity`] | V-entry intensity mirrors the accumulated value |
//! | [`observe_accumulates_additively`] | same coordinate accumulates additively |
//! | [`observe_accumulates_distinct_coordinates`] | distinct coordinates both land in root pre-split |
//!
//! ## Routing — post-split observation dispatch
//!
//! | Test | Focus |
//! |------|-------|
//! | [`observe_routes_after_split`] | second observation routes to correct child |
//! | [`observe_propagates_g_sums_correctly`] | g-sums propagate up through left and right children |
//! | [`observe_refuses_unrepresentable_whole_total_before_write`] | a fitting receiver cannot overflow an unaffected sibling's fold |
//! | [`observe_domain_refusal_is_value_free_until_legacy_adaptation`] | staged own value stays out of the typed refusal while the public payload keeps it |
//! | [`bulk_total_refusal_interrupts_after_committed_prefix`] | a later preflight refusal preserves the outer interruption boundary |
//!
//! ## Split triggers
//!
//! | Test | Focus |
//! |------|-------|
//! | [`observe_no_split_below_threshold`] | energy below threshold leaves root as leaf |
//! | [`observe_triggers_bootstrap_split`] | energy above threshold creates two children |
//! | [`cascading_splits`] | repeated hotspot triggers cascading child splits |
//! | [`v_entry_terminal_flag_flipped_after_split`] | parent V-entry becomes non-exposed after split |
//!
//! ## Violations queue
//!
//! | Test | Focus |
//! |------|-------|
//! | [`observe_violations_drained`] | violations queue is empty after every observe call |
//! | [`unsigned_spread_keeps_queue_coverage`] | unsigned spread completes with producer coverage |
//!
//! ## Budget & eviction (pipeline step 8)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`observe_triggers_eviction_when_over_budget`] | hard budget (ADR-M-018) never exceeded |
//! | [`observe_violations_empty_after_eviction`] | violations drained after eviction cycle |
//! | [`observe_invariants_hold_after_eviction_cycle`] | full invariants hold across 50 observe+evict rounds |
//!
//! ## Boundary coordinates
//!
//! | Test | Focus |
//! |------|-------|
//! | [`observe_at_domain_boundary_zero`] | coord 0 routes to left child |
//! | [`observe_at_domain_boundary_max`] | coord `2^N − 1` routes to right child |
//!
//! ## Public API consistency
//!
//! | Test | Focus |
//! |------|-------|
//! | [`observe_total_sum_matches_root_sum`] | `total_sum()` equals root g-node `sum` |
//!
//! ## Plateau (`feature = "dynamic-contour-tracking"`)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`observe_updates_plateau_sum`] | plateau sum tracks accumulated energy |
//! | [`observe_preserves_plateau_structure`] | plateau keys and depths unchanged by observation |
//! | [`plateau_history_keeps_queue_coverage_without_drain_capture`] | the mirror's float history preserves producer coverage on the production split path |

use crate::GvGraph;
use crate::config::{AddressableCapacity, CheckedConfig, CreationDepth, NodeBudget, SplitThreshold};
use crate::traits::{Accumulator, Coordinate};
use crate::vnode::VKind;

/// Construct a checked graph for structural observation fixtures.
fn fresh<C: Coordinate, V: Accumulator, const N: u32>(threshold: V, depth: u32, hard: Option<u64>) -> GvGraph<C, V, N> {
    let explicit = hard.map(|requested| {
        NodeBudget::explicit(requested, AddressableCapacity::for_graph::<C, V>())
            .expect("fixture hard limit is addressable")
            .budget()
    });
    let checked = CheckedConfig::new(
        SplitThreshold::new(threshold).expect("fixture threshold is positive"),
        CreationDepth::new(depth),
        explicit,
        None,
    )
    .expect("fixture configuration is valid");
    GvGraph::new_with_checked_limits(checked)
}

// ── Accumulation — single & additive ────────────────────────────

#[test]
fn observe_accumulates_own() {
    let mut g: GvGraph<u64, u64, 4> = fresh(100, 3, None);
    g.observe(5u64, 7u64);

    let root = g.gnodes.get(g.g_root.index());
    assert_eq!(root.own_value(), 7);
    assert_eq!(root.sum_value(), 7);
    crate::invariants::assert_invariants(&g);
}

#[test]
fn observe_updates_v_entry_intensity() {
    let mut g: GvGraph<u64, u64, 4> = fresh(100, 3, None);
    g.observe(5u64, 7u64);

    let entry_id = g.gnodes.get(g.g_root.index()).entry.unwrap();
    let v = g.vnodes.get(entry_id.index());
    assert_eq!(v.intensity_value(), 7);
    crate::invariants::assert_invariants(&g);
}

#[test]
fn observe_accumulates_additively() {
    let mut g: GvGraph<u64, u64, 4> = fresh(100, 3, None);
    g.observe(5u64, 3u64);
    g.observe(5u64, 4u64);

    let root = g.gnodes.get(g.g_root.index());
    assert_eq!(root.own_value(), 7);
    assert_eq!(root.sum_value(), 7);

    let entry_id = root.entry.unwrap();
    assert_eq!(g.vnodes.get(entry_id.index()).intensity_value(), 7);
    crate::invariants::assert_invariants(&g);
}

#[test]
fn observe_accumulates_distinct_coordinates() {
    let mut g: GvGraph<u64, u64, 4> = fresh(100, 3, None);
    g.observe(3u64, 5u64);
    g.observe(10u64, 8u64);

    // Both observations land in the root (no split).
    let root = g.gnodes.get(g.g_root.index());
    assert_eq!(root.own_value(), 13);
    assert_eq!(root.sum_value(), 13);
    assert_eq!(g.total_sum(), 13);
    assert_eq!(g.node_count(), 1);
    crate::invariants::assert_invariants(&g);
}

// ── Routing — post-split observation dispatch ───────────────────

#[test]
fn observe_routes_after_split() {
    let mut g: GvGraph<u64, u64, 4> = fresh(5, 3, None);
    // First observation triggers bootstrap split.
    g.observe(3u64, 10u64);
    // Second observation routes to the left child [0,8).
    g.observe(3u64, 4u64);

    let root = g.gnodes.get(g.g_root.index());
    let left = g.gnodes.get(root.left.unwrap().index());
    assert_eq!(left.own_value(), 4);
    // Root's sum = own(10) + left.sum(4) + right.sum(0) = 14.
    assert_eq!(root.sum_value(), 14);
    crate::invariants::assert_invariants(&g);
}

#[test]
fn observe_propagates_g_sums_correctly() {
    let mut g: GvGraph<u64, u64, 4> = fresh(5, 3, None);
    g.observe(3u64, 10u64); // bootstrap split
    g.observe(3u64, 2u64); // goes to left child [0,8)
    g.observe(10u64, 3u64); // goes to right child [8,16)

    let root = g.gnodes.get(g.g_root.index());
    // root.sum = root.own(10) + left.sum(2) + right.sum(3) = 15
    assert_eq!(root.sum_value(), 15);
    assert_eq!(root.own_value(), 10);

    let left = g.gnodes.get(root.left.unwrap().index());
    assert_eq!(left.own_value(), 2);
    assert_eq!(left.sum_value(), 2);

    let right = g.gnodes.get(root.right.unwrap().index());
    assert_eq!(right.own_value(), 3);
    assert_eq!(right.sum_value(), 3);

    assert_eq!(g.total_sum(), 15);
    crate::invariants::assert_invariants(&g);
}

// ── Split triggers ──────────────────────────────────────────────

#[test]
fn observe_no_split_below_threshold() {
    let mut g: GvGraph<u64, u64, 4> = fresh(100, 3, None);
    g.observe(5u64, 3u64);

    // 3 < 100 → no split.
    let root = g.gnodes.get(g.g_root.index());
    assert!(root.left.is_none());
    assert!(root.right.is_none());
    assert_eq!(g.node_count(), 1);
    crate::invariants::assert_invariants(&g);
}

#[test]
fn observe_triggers_bootstrap_split() {
    let mut g: GvGraph<u64, u64, 4> = fresh(5, 3, None);
    // 10 > 5 threshold → bootstrap split
    g.observe(3u64, 10u64);

    // Root should now have two G-children.
    let root = g.gnodes.get(g.g_root.index());
    assert!(root.left.is_some());
    assert!(root.right.is_some());

    // Children cover [0,8) and [8,16).
    let left = g.gnodes.get(root.left.unwrap().index());
    let right = g.gnodes.get(root.right.unwrap().index());
    assert_eq!((left.lo, left.end(4)), (0, crate::Endpoint::Value(8)));
    assert_eq!((right.lo, right.end(4)), (8, crate::Endpoint::Value(16)));

    assert_eq!(g.node_count(), 3);
    crate::invariants::assert_invariants(&g);
}

#[test]
fn cascading_splits() {
    let mut g: GvGraph<u64, u64, 4> = fresh(5, 3, None);
    // First split: root [0,16) → [0,8) + [8,16)
    g.observe(3u64, 10u64);
    assert_eq!(g.node_count(), 3);

    // Second observation on left child [0,8): own = 10 > 5 → split
    g.observe(3u64, 10u64);
    assert_eq!(g.node_count(), 5);

    // Verify left child now has children [0,4) and [4,8).
    let left_id = g.gnodes.get(g.g_root.index()).left.unwrap();
    let left = g.gnodes.get(left_id.index());
    assert!(left.left.is_some());
    assert!(left.right.is_some());

    let ll = g.gnodes.get(left.left.unwrap().index());
    let lr = g.gnodes.get(left.right.unwrap().index());
    assert_eq!((ll.lo, ll.end(4)), (0, crate::Endpoint::Value(4)));
    assert_eq!((lr.lo, lr.end(4)), (4, crate::Endpoint::Value(8)));
    crate::invariants::assert_invariants(&g);
}

#[test]
fn v_entry_terminal_flag_flipped_after_split() {
    let mut g: GvGraph<u64, u64, 4> = fresh(5, 3, None);
    g.observe(3u64, 10u64); // triggers bootstrap split

    // The root's V-entry should no longer be exposed (internal node).
    let root_entry_id = g.gnodes.get(g.g_root.index()).entry.unwrap();
    let root_v = g.vnodes.get(root_entry_id.index());
    match &root_v.kind {
        VKind::Entry {
            is_exposed,
            is_evictable,
            ..
        } => {
            assert!(!is_exposed);
            assert!(!is_evictable);
        }
        VKind::Structural { .. } => panic!("expected entry"),
    }

    // Children's V-entries should be exposed and evictable (terminal).
    let left_id = g.gnodes.get(g.g_root.index()).left.unwrap();
    let left_entry_id = g.gnodes.get(left_id.index()).entry.unwrap();
    match &g.vnodes.get(left_entry_id.index()).kind {
        VKind::Entry {
            is_exposed,
            is_evictable,
            ..
        } => {
            assert!(is_exposed);
            assert!(is_evictable);
        }
        VKind::Structural { .. } => panic!("expected entry"),
    }
    crate::invariants::assert_invariants(&g);
}

// ── Violations queue ────────────────────────────────────────────

#[test]
fn observe_violations_drained() {
    let mut g: GvGraph<u64, u64, 4> = fresh(5, 3, None);
    // Multiple observations — violations queue should be empty
    // after each observe call returns.
    g.observe(3u64, 10u64);
    assert!(g.violations.is_empty(), "unexpected invariant violations: {:?}", g.violations);
    g.observe(3u64, 20u64);
    assert!(g.violations.is_empty(), "unexpected invariant violations: {:?}", g.violations);
    g.observe(10u64, 5u64);
    assert!(g.violations.is_empty(), "unexpected invariant violations: {:?}", g.violations);
    crate::invariants::assert_invariants(&g);
}

// ── Budget & eviction (pipeline step 8) ─────────────────────────

#[test]
fn observe_triggers_eviction_when_over_budget() {
    // Hard ceiling 7 gives an operating target of 3 nodes.
    // A second split crosses the target and current-terminal maintenance removes it.
    let mut g: GvGraph<u64, u64, 4> = fresh(5, 2, Some(7));
    // Trigger bootstrap split: 3 nodes.
    g.observe(3u64, 10u64);
    assert_eq!(g.node_count(), 3);

    // Large observation on left child: triggers catalytic split.
    // Pipeline step 8 should evict back down.
    g.observe(1u64, 20u64);
    assert_eq!(g.node_count(), 3, "maintenance returns to the committed target");
    assert!(g.violations.is_empty(), "violations queue should be empty");
    crate::invariants::assert_invariants(&g);
}

#[test]
fn observe_violations_empty_after_eviction() {
    let mut g: GvGraph<u64, u64, 4> = fresh(5, 2, Some(12));
    // Build up some nodes.
    for i in 0..10u64 {
        g.observe(i % 16, 6u64);
    }
    // After each observe, violations should be fully drained.
    assert!(g.violations.is_empty(), "unexpected invariant violations: {:?}", g.violations);
    crate::invariants::assert_invariants(&g);
}

#[test]
fn observe_invariants_hold_after_eviction_cycle() {
    let mut g: GvGraph<u64, u64, 4> = fresh(5, 2, Some(12));
    // Many observations to trigger splits and evictions.
    for i in 0..50u64 {
        g.observe(i % 16, 3u64);
        crate::invariants::assert_invariants(&g);
    }
}

// ── Boundary coordinates ────────────────────────────────────────

#[test]
fn observe_at_domain_boundary_zero() {
    let mut g: GvGraph<u64, u64, 4> = fresh(5, 3, None);
    g.observe(0, 10);
    g.observe(0, 5);
    crate::invariants::assert_invariants(&g);

    assert_eq!(g.total_sum(), 15);
    // Observation at coord 0 lands in the left child.
    let root = g.gnodes.get(g.g_root.index());
    let left = g.gnodes.get(root.left.unwrap().index());
    assert_eq!(left.own_value(), 5);
}

#[test]
fn observe_at_domain_boundary_max() {
    let mut g: GvGraph<u64, u64, 4> = fresh(5, 3, None);
    g.observe(15, 10);
    g.observe(15, 5);
    crate::invariants::assert_invariants(&g);

    assert_eq!(g.total_sum(), 15);
    // Observation at coord 15 lands in the right child.
    let root = g.gnodes.get(g.g_root.index());
    let right = g.gnodes.get(root.right.unwrap().index());
    assert_eq!(right.own_value(), 5);
}

// ── Public API consistency ──────────────────────────────────────

#[test]
fn observe_domain_refusal_is_value_free_until_legacy_adaptation() {
    let mut g: GvGraph<u8, f64, 8> = fresh(1.0, 1, None);
    assert_eq!(
        g.with_test_mutation(|scope| scope.try_observe_inner(4, -1.0f64)),
        Err(crate::rebalance::RepairFailure::InvalidOwn)
    );
    assert_eq!(g.commit_state, crate::graph::CommitState::Ready);
    assert_eq!(g.total_sum(), 0.0);

    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| g.observe(4, -1.0f64)));
    let payload = refused.expect_err("invalid own value must refuse");
    let message = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied());
    assert_eq!(message, Some("stored own value is outside the declared domain: -1.0"));
    assert_eq!(g.commit_state, crate::graph::CommitState::Ready);
}

#[test]
fn observe_total_sum_matches_root_sum() {
    let mut g: GvGraph<u64, u64, 4> = fresh(5, 3, None);
    g.observe(3u64, 10u64); // bootstrap split
    g.observe(3u64, 2u64);
    g.observe(10u64, 3u64);
    g.observe(7u64, 1u64);

    let root_sum = g.gnodes.get(g.g_root.index()).sum_value();
    assert_eq!(g.total_sum(), root_sum);
    assert_eq!(g.total_sum(), 16);
    crate::invariants::assert_invariants(&g);
}

#[test]
fn observe_refuses_unrepresentable_whole_total_before_write() {
    let mut g: GvGraph<u8, u8, 8> = fresh(1, 1, None);
    g.observe(0, 100u8);
    g.observe(128, 100u8);
    assert_eq!(g.total_sum(), 200);
    let receiver = crate::gtree::route_to_receiver(&g.gnodes, g.g_root, 128, 8);
    let before_own = g.gnodes.get(receiver.index()).own_value();
    let before_queue = g.violations.clone();

    let typed = g.with_test_mutation(|scope| scope.try_observe_inner(128, 60u8));
    assert_eq!(
        typed,
        Err(crate::rebalance::RepairFailure::Validation {
            operation: "observe()",
            reason: "prospective total is not representable",
        })
    );
    assert_eq!(
        g.commit_state,
        crate::graph::CommitState::Ready,
        "typed refusal wrote before arming"
    );
    assert_eq!(g.gnodes.get(receiver.index()).own_value(), before_own);

    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| g.observe(128, 60u8)));
    let payload = refused.expect_err("whole-total refusal");
    let message = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied());
    assert_eq!(message, Some("observe(): prospective total is not representable"));
    assert_eq!(g.commit_state, crate::graph::CommitState::Ready);
    assert_eq!(g.gnodes.get(receiver.index()).own_value(), before_own);
    assert_eq!(g.total_sum(), 200);
    assert_eq!(g.violations, before_queue);
    crate::invariants::assert_invariants(&g);

    g.observe(128, 10u8);
    assert_eq!(g.total_sum(), 210);
    crate::invariants::assert_invariants(&g);
}

#[test]
fn bulk_total_refusal_interrupts_after_committed_prefix() {
    let checked = crate::CheckedConfig::<u8, u8, 8>::new(
        crate::SplitThreshold::new(1).unwrap(),
        crate::CreationDepth::new(1),
        None,
        None,
    )
    .unwrap();
    let mut owner = crate::GraphOwner::from_checked(checked);
    let refused = owner.extend_observations([(0, 100u8), (128, 100u8), (128, 60u8)]);
    assert_eq!(
        refused,
        Err(crate::OwnerMutationError::Interrupted(
            crate::rebalance::RepairFailure::Validation {
                operation: "observe()",
                reason: "prospective total is not representable",
            }
        ))
    );
    assert!(owner.ready().is_none());
    assert!(owner.degraded().is_some());
    assert_eq!(owner.observe(0, 0u8), Err(crate::OwnerMutationError::AlreadyDegraded));
}

// ── Plateau unit tests (Step 2G) ────────────────────────────────

#[test]
#[cfg(feature = "dynamic-contour-tracking")]
fn observe_updates_plateau_sum() {
    let mut g: GvGraph<u64, u64, 4> = fresh(100, 3, None);
    g.observe(5u64, 7u64);
    crate::invariants::assert_invariants(&g);

    // Single plateau; its sum should equal root.sum.
    let p = &g.plateaus()[&crate::plateau::BasisEdge(crate::Endpoint::Value(0u64))];
    assert_eq!(p.sum, 7u64);

    g.observe(5u64, 3u64);
    let p = &g.plateaus()[&crate::plateau::BasisEdge(crate::Endpoint::Value(0u64))];
    assert_eq!(p.sum, 10u64);
}

#[test]
#[cfg(feature = "dynamic-contour-tracking")]
fn observe_preserves_plateau_structure() {
    let mut g: GvGraph<u64, u64, 4> = fresh(100, 3, None);
    let keys_before: Vec<_> = g.plateaus().keys().copied().collect();
    g.observe(5u64, 7u64);
    let keys_after: Vec<_> = g.plateaus().keys().copied().collect();
    // No structural change: same keys, same depths.
    assert_eq!(keys_before, keys_after);
    assert_eq!(g.plateaus()[&keys_after[0]].depth, 0);
}

#[test]
#[cfg(feature = "dynamic-contour-tracking")]
fn plateau_history_keeps_queue_coverage_without_drain_capture() {
    use std::cell::Cell;
    use std::io::Write as _;

    use crate::plateau::BasisEdge;
    use crate::testing::Plan;
    use crate::{Endpoint, GraphOwner};

    let plan = Plan::<u64, f64>::new().spread(65_536, 6.0, 512);
    let checked = CheckedConfig::<u64, f64, 16>::new(
        SplitThreshold::new(5.0).expect("positive threshold"),
        CreationDepth::new(8),
        None,
        None,
    )
    .expect("valid configuration");
    let initial = GraphOwner::from_checked(checked);
    let initial_graph = initial.ready().expect("ready initial graph").clone();

    for coord in [0_u64, 468] {
        let mut owner = GraphOwner::new(initial_graph.clone());
        let progress = Cell::new(("setup", 0_usize));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut replay = || {
                crate::rebalance::with_queue_oracle(|| {
                    for (index, &(position, value)) in plan.observations.iter().enumerate() {
                        progress.set(("setup", index));
                        owner.observe(position, value).expect("replay observation");
                        assert_split_replay_boundary(owner.ready().expect("ready after setup observation"), "setup", index);
                    }
                    let setup_events = crate::rebalance::queue_oracle_events();
                    let setup_route_counts = assert_split_setup_routes(&setup_events);
                    assert!(crate::rebalance::queue_oracle_saw_violations(), "setup exercises repair");
                    progress.set(("decay", 0));
                    let root = owner.ready().expect("ready before decay").g_root();
                    owner.decay(root, 0.0, 0.0).expect("replay reset");
                    let pinned_events_start = crate::rebalance::queue_oracle_events().len();

                    for index in 0..64 {
                        progress.set(("pinned", index));
                        owner.observe(coord, 0.01).expect("pinned observation");
                        let graph = owner.ready().expect("ready after observation");
                        assert_split_replay_boundary(graph, "pinned", index);
                    }

                    let events = crate::rebalance::queue_oracle_events();
                    let pinned_events = &events[pinned_events_start..];
                    assert!(
                        pinned_events.iter().any(|event| event.contains("contraction")),
                        "pinned observations must reach contraction"
                    );
                    assert!(
                        pinned_events.iter().any(|event| event.contains("promotion")),
                        "pinned observations must reach promotion"
                    );

                    let graph = owner.ready().expect("ready after replay");
                    let probe = BasisEdge(Endpoint::Value(coord));
                    let plateaus = graph.plateaus();
                    let (&key, plateau) = plateaus.range(..=probe).next_back().expect("plateau at pinned coordinate");
                    let width = graph
                        .contour_range(key, BasisEdge(plateau.end))
                        .expect("retained contour range")
                        .basis
                        .len();
                    (key, width, setup_route_counts)
                })
            };
            replay()
        }));
        let (key, width, setup_route_counts) = match result {
            Ok(values) => values,
            Err(payload) => {
                writeln!(
                    std::io::stderr(),
                    "plateau replay failed: coord={coord} at {:?}",
                    progress.get()
                )
                .expect("replay failure context is writable");
                std::panic::resume_unwind(payload);
            }
        };
        writeln!(
            std::io::stderr(),
            "plateau replay: coord={coord} key={key:?} basis_width={width} setup_route_counts={setup_route_counts:?}"
        )
        .expect("replay result is writable");
    }
}

fn assert_split_replay_boundary<V: Accumulator + crate::traits::Inspectable>(
    graph: &GvGraph<u64, V, 16>,
    phase: &str,
    index: usize,
) {
    assert_eq!(graph.violations, Vec::new(), "drain must finish {phase} observation {index}");
    let residual = crate::diagnostic::audit_violations(&graph.vnodes, &graph.violations, "SPLIT-REPLAY");
    assert_eq!(residual, Vec::new(), "debug residual audit at {phase} observation {index}");
    let findings = crate::invariants::check_all_invariants(graph).violations;
    assert_eq!(
        findings,
        Vec::<String>::new(),
        "full invariants at {phase} observation {index}"
    );
}

const SPLIT_REPLAY_ROUTES: [&str; 7] = [
    "bootstrap split",
    "catalytic split without preprocessing",
    "split preprocessing",
    "split depth decline after preprocessing",
    "catalytic split with preprocessing",
    "catalytic split with preprocessing moved receiver",
    "catalytic split with preprocessing isolated receiver",
];

fn assert_split_setup_routes(events: &[&str]) -> [usize; SPLIT_REPLAY_ROUTES.len()] {
    // Nonnegative histories test composition and can expose a missing preprocessing candidate.
    // P2 and P3 leave the bootstrap and catalytic schedulers to signed and visit witnesses.
    SPLIT_REPLAY_ROUTES.map(|route| {
        let count = events.iter().filter(|event| **event == route).count();
        assert!(count > 0, "setup must take {route}");
        count
    })
}

#[test]
fn unsigned_spread_keeps_queue_coverage() {
    use std::io::Write as _;

    use crate::GraphOwner;
    use crate::testing::Plan;

    let plan = Plan::<u64, u64>::new().spread(65_536, 6, 512);
    let checked = CheckedConfig::<u64, u64, 16>::new(
        SplitThreshold::new(5).expect("positive threshold"),
        CreationDepth::new(8),
        None,
        None,
    )
    .expect("valid configuration");
    let initial = GraphOwner::from_checked(checked);
    let initial_graph = initial.ready().expect("ready initial graph").clone();
    {
        let mut owner = GraphOwner::new(initial_graph);
        let mut replay = || {
            crate::rebalance::with_queue_oracle(|| {
                for (index, &(position, value)) in plan.observations.iter().enumerate() {
                    owner.observe(position, value).expect("spread observation");
                    assert_split_replay_boundary(owner.ready().expect("ready after spread observation"), "setup", index);
                }
                let events = crate::rebalance::queue_oracle_events();
                let route_counts = assert_split_setup_routes(&events);
                assert!(crate::rebalance::queue_oracle_saw_violations(), "spread exercises repair");
                route_counts
            })
        };
        let route_counts = replay();
        writeln!(
            std::io::stderr(),
            "unsigned split replay: setup_route_counts={route_counts:?}"
        )
        .expect("replay result is writable");
    }
}
