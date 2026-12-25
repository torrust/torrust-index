// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Correctness tests for **`attempt_split`** (§IDEA M-10).
//!
//! Splitting is the primary mechanism for refining the G-tree: when a
//! terminal G-node accumulates energy above the split threshold *θ*,
//! it is bisected into two children that cover its left and right
//! half-intervals.  The first split on a fresh root is the
//! *bootstrap* split (§IDEA M-10.3); all subsequent splits are
//! *catalytic* (§IDEA M-10.2) and may trigger preprocessing
//! contraction when the parent structural V-node is already a 3-node.
//!
//! The tests are arranged in four tiers:
//! 1. **Guard tests** — verify every early-return path in
//!    `attempt_split` (non-terminal, below threshold, width-1
//!    interval, missing V-entry).
//! 2. **Bootstrap split** — shape checks on the G-tree and V-tree
//!    produced by the very first split.
//! 3. **Catalytic split** — deeper splits, depth-gate rejection,
//!    and preprocessing contraction.
//! 4. **High-level / `observe()`** — splits triggered through the
//!    public API to confirm end-to-end behaviour.
//!
//! An additional section covers **plateau tracking** behind the
//! `dynamic-contour-tracking` feature gate.
//!
//! # Test index
//!
//! ## `attempt_split` guards
//!
//! | Test | Focus |
//! |------|-------|
//! | [`no_split_when_not_terminal`] | guard 1: already has G-children |
//! | [`no_split_when_below_threshold`] | guard 3: sum ≤ θ |
//! | [`no_split_when_at_exact_threshold`] | guard 3 boundary: sum == θ (strict `>`) |
//! | [`no_split_when_width_1`] | guard 2: interval indivisible |
//! | [`no_split_when_entry_is_none`] | guard 4: missing V-entry |
//!
//! ## Bootstrap split (§IDEA M-10.3)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`bootstrap_split_creates_correct_structure`] | root split creates two G-children and records both creations |
//! | [`bootstrap_split_visits_five_roles`] | scheduling visits the root, old entry, inner node, and both new entries |
//!
//! ## Catalytic split (§IDEA M-10.2)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`catalytic_split_after_bootstrap`] | second split records two more child creations |
//! | [`catalytic_split_visits_new_entries`] | scheduling visits the newborn structural node and entries |
//! | [`direct_depth_decline_does_not_visit_or_arm`] | direct depth decline preserves pending work without visits or arming |
//! | [`catalytic_split_is_violation_free`] | no max-uncle violations |
//! | [`preprocessing_contraction_before_catalytic_split`] | 3-node contraction before split |
//!
//! ## High-level (via `observe()`)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`observe_triggers_three_node_bootstrap_split`] | split through public API |
//! | [`observe_triggers_catalytic_split`] | deeper split through repeated hotspot |
//!
//! ## Plateau (`feature = "dynamic-contour-tracking"`)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`bootstrap_split_plateau_count`] | single plateau after bootstrap |
//! | [`bootstrap_split_plateau_depth`] | plateau depth == 1 |
//! | [`catalytic_split_creates_boundary`] | >1 plateau after catalytic splits |

use crate::GvGraph;
use crate::handle::VSlotPointer;
use crate::rebalance::is_violated;
use crate::split::attempt_split;
use crate::tests::init_tracing;
use crate::vnode::VKind;

// ── attempt_split guards ────────────────────────────────────

#[test]
fn no_split_when_not_terminal() {
    let mut graph: GvGraph<u64, u64, 8> = crate::tests::checked_fixture(5, 3, None);
    // Manually give the root enough intensity to split.
    let root = graph.g_root();
    graph.gnodes.get_mut(root.index()).set_own_value(10);
    graph.gnodes.get_mut(root.index()).set_sum_center_for_test(10);
    let entry_id = graph.gnodes.get(root.index()).entry.unwrap();
    graph.vnodes.get_mut(entry_id.index()).set_intensity_center_for_test(10);
    // Bootstrap split creates children — root is no longer terminal.
    graph.with_test_mutation(|scope| {
        attempt_split(scope, root.slot());
        assert_eq!(scope.violations, []);
        scope.complete_borrowed();
    });
    assert_eq!(graph.node_count(), 3);

    // Second split on the same (now non-terminal) node is rejected.
    let count_before = graph.node_count();
    graph.with_test_mutation(|scope| {
        attempt_split(scope, root.slot());
        assert_eq!(scope.violations, []);
        scope.complete_borrowed();
    });
    assert_eq!(graph.node_count(), count_before);
    crate::invariants::assert_invariants(&graph);
}

#[test]
fn no_split_when_below_threshold() {
    let mut graph: GvGraph<u64, u64, 8> = crate::tests::checked_fixture(5, 3, None);
    let root = graph.g_root();
    graph.gnodes.get_mut(root.index()).set_own_value(3);
    graph.gnodes.get_mut(root.index()).set_sum_center_for_test(3);
    let entry_id = graph.gnodes.get(root.index()).entry.unwrap();
    graph.vnodes.get_mut(entry_id.index()).set_intensity_center_for_test(3);
    // Manual sum change → keep plateau consistent.
    #[cfg(feature = "dynamic-contour-tracking")]
    graph.recompute_plateau(&crate::plateau::BasisEdge(crate::Endpoint::Value(0u64)));
    graph.with_test_mutation(|scope| {
        attempt_split(scope, root.slot());
        assert_eq!(scope.violations, []);
        scope.complete_borrowed();
    });
    // sum=3 < θ=5, no split.
    assert_eq!(graph.node_count(), 1);
    crate::invariants::assert_invariants(&graph);
}

#[test]
fn no_split_when_at_exact_threshold() {
    // Guard 3 uses strict `>`, so sum == θ must NOT split.
    let mut graph: GvGraph<u64, u64, 8> = crate::tests::checked_fixture(5, 3, None);
    let root = graph.g_root();
    graph.gnodes.get_mut(root.index()).set_own_value(5);
    graph.gnodes.get_mut(root.index()).set_sum_center_for_test(5);
    let entry_id = graph.gnodes.get(root.index()).entry.unwrap();
    graph.vnodes.get_mut(entry_id.index()).set_intensity_center_for_test(5);
    #[cfg(feature = "dynamic-contour-tracking")]
    graph.recompute_plateau(&crate::plateau::BasisEdge(crate::Endpoint::Value(0u64)));
    graph.with_test_mutation(|scope| {
        attempt_split(scope, root.slot());
        assert_eq!(scope.violations, []);
        scope.complete_borrowed();
    });
    // sum=5 == θ=5, guard uses `>` so no split.
    assert_eq!(graph.node_count(), 1);
    crate::invariants::assert_invariants(&graph);
}

#[test]
fn no_split_when_width_1() {
    // N=3, domain [0,8). Create a graph, manually shrink a node to width 1.
    let mut graph: GvGraph<u64, u64, 3> = crate::tests::checked_fixture(5, 3, None);
    let root = graph.g_root();
    // Manually set range to [3,4) — width 1, can't split.
    let g = graph.gnodes.get_mut(root.index());
    g.lo = 3;
    g.depth = 3;
    g.set_own_value(100);
    g.set_sum_center_for_test(100);
    let entry_id = graph.gnodes.get(root.index()).entry.unwrap();
    graph.vnodes.get_mut(entry_id.index()).set_intensity_center_for_test(100);
    graph.with_test_mutation(|scope| {
        attempt_split(scope, root.slot());
        assert_eq!(scope.violations, []);
        scope.complete_borrowed();
    });
    assert_eq!(graph.node_count(), 1);
    // Note: full invariant check skipped — the manual interval
    // mutation [0,8)→[3,4) intentionally breaks domain coverage
    // (P-I1). This test only verifies the width-1 split guard.
}

#[test]
fn no_split_when_entry_is_none() {
    // Guard 4: if g.entry is None, attempt_split returns early.
    let mut graph: GvGraph<u64, u64, 8> = crate::tests::checked_fixture(5, 3, None);
    let root = graph.g_root();
    // Remove the entry link.
    graph.gnodes.get_mut(root.index()).entry = None;
    graph.gnodes.get_mut(root.index()).set_own_value(100);
    graph.gnodes.get_mut(root.index()).set_sum_center_for_test(100);
    graph.with_test_mutation(|scope| {
        attempt_split(scope, root.slot());
        assert_eq!(scope.violations, []);
        scope.complete_borrowed();
    });
    assert_eq!(graph.node_count(), 1);
}

// ── bootstrap split ─────────────────────────────────────────

#[test]
fn bootstrap_split_creates_correct_structure() {
    let mut graph: GvGraph<u64, u64, 3> = crate::tests::checked_fixture(5, 3, None);
    let root = graph.g_root();

    // Set root intensity above θ.
    graph.gnodes.get_mut(root.index()).set_own_value(10);
    graph.gnodes.get_mut(root.index()).set_sum_center_for_test(10);
    let entry_id = graph.gnodes.get(root.index()).entry.unwrap();
    graph.vnodes.get_mut(entry_id.index()).set_intensity_center_for_test(10);

    graph.with_test_mutation(|scope| {
        attempt_split(scope, root.slot());

        assert_eq!(scope.violations, []);
        scope.complete_borrowed();
    });

    // G-Tree: root + 2 children = 3 nodes, with one event per child.
    assert_eq!(graph.node_count(), 3);
    let mutations = graph.structural_mutation_counts();
    assert_eq!(mutations.splits, 2);
    assert_eq!(mutations.evictions, 0);
    assert_eq!(mutations.restorations, 0);

    // G-children cover correct ranges.
    let g = graph.gnodes.get(root.index());
    let left_id = g.left.expect("should have left child");
    let right_id = g.right.expect("should have right child");
    let left = graph.gnodes.get(left_id.index());
    let right = graph.gnodes.get(right_id.index());
    assert_eq!(left.lo, 0);
    assert_eq!(left.end(3), crate::Endpoint::Value(4));
    assert_eq!(right.lo, 4);
    assert_eq!(right.end(3), crate::Endpoint::Value(8));
    assert_eq!(left.sum_value(), 0);
    assert_eq!(right.sum_value(), 0);

    // V-Tree: root_s(2-node) -> [entry(10,F), cs(2-node)] -> [le(0,T), re(0,T)]
    // 5 V-nodes total: root_s, entry, cs, le, re
    assert_eq!(graph.vnodes.count(), 5);

    let v_root = graph.v_root().unwrap();
    let vr = graph.vnodes.get(v_root.index());
    assert_eq!(vr.intensity_value(), 10);
    if let VKind::Structural { children, .. } = &vr.kind {
        assert_eq!(children.len(), 2);
    } else {
        panic!("V-root should be structural");
    }

    // Entry is frozen (internal: not exposed, not evictable).
    let entry = graph.vnodes.get(entry_id.index());
    if let VKind::Entry {
        is_exposed,
        is_evictable,
        ..
    } = &entry.kind
    {
        assert!(!is_exposed);
        assert!(!is_evictable);
    } else {
        panic!("should be entry");
    }
    crate::invariants::assert_invariants(&graph);
}

#[test]
fn bootstrap_split_visits_five_roles() {
    let mut graph: GvGraph<u64, u64, 3> = crate::tests::checked_fixture(5, 3, None);
    let root = graph.g_root();
    let old_entry = graph.gnodes.get(root.index()).entry.expect("root has an entry");
    graph.gnodes.get_mut(root.index()).set_own_value(10);
    graph.gnodes.get_mut(root.index()).set_sum_center_for_test(10);
    graph.vnodes.get_mut(old_entry.index()).set_intensity_center_for_test(10);

    crate::rebalance::take_current_candidate_visits();
    graph.with_test_mutation(|scope| {
        attempt_split(scope, root.slot());
        scope.complete_borrowed();
    });

    let new_root = graph.v_root().expect("bootstrap creates a structural root");
    let VKind::Structural { children, .. } = &graph.vnodes.get(new_root.index()).kind else {
        panic!("bootstrap root must be structural");
    };
    let inner = children
        .iter()
        .find_map(|(id, _)| (id != old_entry).then_some(id))
        .expect("bootstrap creates an inner node");
    let VKind::Structural { children, .. } = &graph.vnodes.get(inner.index()).kind else {
        panic!("bootstrap inner node must be structural");
    };
    let new_entries: Vec<_> = children.iter().map(|(id, _)| id).collect();
    let expected = [new_root, old_entry, inner, new_entries[0], new_entries[1]];
    assert_eq!(crate::rebalance::take_current_candidate_visits(), expected);
    crate::invariants::assert_invariants(&graph);
}

#[test]
fn direct_depth_decline_does_not_visit_or_arm() {
    let mut graph: GvGraph<u64, u64, 3> = crate::tests::checked_fixture(5, 3, None);
    let root = graph.g_root();
    let root_entry = graph.gnodes.get(root.index()).entry.expect("root has an entry");
    graph.gnodes.get_mut(root.index()).set_own_value(10);
    graph.gnodes.get_mut(root.index()).set_sum_center_for_test(10);
    graph.vnodes.get_mut(root_entry.index()).set_intensity_center_for_test(10);
    graph.with_test_mutation(|scope| {
        attempt_split(scope, root.slot());
        scope.complete_borrowed();
    });

    let left = graph.gnodes.get(root.index()).left.expect("bootstrap has a left child");
    let left_entry = graph.gnodes.get(left.index()).entry.expect("left child has an entry");
    graph.gnodes.get_mut(left.index()).set_own_value(8);
    graph.gnodes.get_mut(left.index()).set_sum_center_for_test(8);
    graph.vnodes.get_mut(left_entry.index()).set_intensity_center_for_test(8);
    crate::gtree::recompute_g_sums(&mut graph.gnodes, left).expect("fixed G path can refold");
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, left_entry, 8);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, left_entry);
    graph.live_depth_create = 0;
    graph.violations.push(left_entry);
    let queue_before = graph.violations.clone();
    assert!(!queue_before.is_empty(), "the decline must preserve existing pending work");
    let node_count_before = graph.node_count();
    let declines_before = graph.mutation_diagnostics.admission.split_policy_declines;
    crate::rebalance::take_current_candidate_visits();
    crate::rebalance::take_repair_refold_visits();
    graph.with_test_mutation(|scope| {
        attempt_split(scope, left);
        assert!(!scope.is_armed(), "a direct depth decline must not arm mutation");
        assert_eq!(
            scope.violations, queue_before,
            "a direct depth decline must preserve the queue"
        );
    });
    assert_eq!(
        graph.node_count(),
        node_count_before,
        "the depth gate must decline child creation"
    );
    assert_eq!(
        graph.mutation_diagnostics.admission.split_policy_declines,
        declines_before + 1,
        "the split must reach the depth gate"
    );
    assert_eq!(
        crate::rebalance::take_current_candidate_visits(),
        [],
        "a direct depth decline must not visit candidates"
    );
    assert_eq!(
        crate::rebalance::take_repair_refold_visits(),
        [],
        "a direct depth decline must not refold candidates"
    );
}

// ── catalytic split ─────────────────────────────────────────

#[test]
fn catalytic_split_after_bootstrap() {
    let _t = init_tracing();
    let mut graph: GvGraph<u64, u64, 3> = crate::tests::checked_fixture(5, 3, None);
    let root = graph.g_root();

    // Bootstrap: observe enough to split root.
    let entry_id = graph.gnodes.get(root.index()).entry.unwrap();
    graph.gnodes.get_mut(root.index()).set_own_value(10);
    graph.gnodes.get_mut(root.index()).set_sum_center_for_test(10);
    graph.vnodes.get_mut(entry_id.index()).set_intensity_center_for_test(10);
    graph.with_test_mutation(|scope| {
        attempt_split(scope, root.slot());
        assert_eq!(scope.violations, []);
        scope.complete_borrowed();
    });
    assert_eq!(graph.node_count(), 3);

    // Now give left child enough to split.
    let left_id = graph.gnodes.get(root.index()).left.unwrap();
    graph.gnodes.get_mut(left_id.index()).set_own_value(15);
    graph.gnodes.get_mut(left_id.index()).set_sum_center_for_test(15);
    let le_entry = graph.gnodes.get(left_id.index()).entry.unwrap();
    graph.vnodes.get_mut(le_entry.index()).set_intensity_center_for_test(15);

    // Propagate G-sums and V-sums to maintain invariants.
    crate::gtree::recompute_g_sums(&mut graph.gnodes, left_id).unwrap();
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, le_entry, 15);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, le_entry);

    // Manual state setup may create max-uncle violations; enqueue
    // and rebalance just as observe() would.
    if is_violated(&graph.vnodes, le_entry) {
        tracing::debug!(
            entry = %crate::rebalance::Ctx(&graph.vnodes, le_entry),
            "enqueuing test violation",
        );
        graph.violations.push(le_entry);
    }

    let new_gnodes = graph.with_test_mutation(|scope| {
        attempt_split(scope, left_id);
        let graph = &mut **scope;
        let new_gnodes = crate::rebalance::rebalance(&mut graph.vnodes, &mut graph.gnodes, &mut graph.violations, 0, 3);
        graph.handle_legacy_promotes(&new_gnodes);
        assert_eq!(scope.violations, []);
        scope.complete_borrowed();
        new_gnodes
    });

    // G-Tree: root + left + right + left.left + left.right = 5 nodes.
    assert_eq!(graph.node_count(), 5);
    let mutations = graph.structural_mutation_counts();
    assert_eq!(mutations.splits, 4);
    assert_eq!(mutations.evictions, 0);
    assert_eq!(mutations.restorations, u64::try_from(new_gnodes.len()).unwrap_or(u64::MAX));

    // Left child is no longer terminal.
    let left = graph.gnodes.get(left_id.index());
    assert!(left.left.is_some());
    assert!(left.right.is_some());

    // Left's V-entry is frozen (internal: not exposed, not evictable).
    let le = graph.vnodes.get(le_entry.index());
    if let VKind::Entry {
        is_exposed,
        is_evictable,
        ..
    } = &le.kind
    {
        assert!(!is_exposed);
        assert!(!is_evictable);
    }
    crate::invariants::assert_invariants(&graph);
}

#[test]
fn catalytic_split_visits_new_entries() {
    let mut graph: GvGraph<u64, u64, 3> = crate::tests::checked_fixture(5, 3, None);
    let root = graph.g_root();
    let root_entry = graph.gnodes.get(root.index()).entry.expect("root has an entry");
    graph.gnodes.get_mut(root.index()).set_own_value(10);
    graph.gnodes.get_mut(root.index()).set_sum_center_for_test(10);
    graph.vnodes.get_mut(root_entry.index()).set_intensity_center_for_test(10);
    graph.with_test_mutation(|scope| {
        attempt_split(scope, root.slot());
        scope.complete_borrowed();
    });

    let left = graph.gnodes.get(root.index()).left.expect("bootstrap has a left child");
    let left_entry = graph.gnodes.get(left.index()).entry.expect("left child has an entry");
    graph.gnodes.get_mut(left.index()).set_own_value(8);
    graph.gnodes.get_mut(left.index()).set_sum_center_for_test(8);
    graph.vnodes.get_mut(left_entry.index()).set_intensity_center_for_test(8);
    crate::gtree::recompute_g_sums(&mut graph.gnodes, left).expect("fixed G path can refold");
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, left_entry, 8);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, left_entry);

    crate::rebalance::take_current_candidate_visits();
    graph.with_test_mutation(|scope| {
        attempt_split(scope, left);
        scope.complete_borrowed();
    });

    let left_g = graph.gnodes.get(left.index());
    let first = graph.gnodes.get(left_g.left.expect("split has a left child").index());
    let second = graph.gnodes.get(left_g.right.expect("split has a right child").index());
    let first_entry = first.entry.expect("new child has an entry");
    let second_entry = second.entry.expect("new child has an entry");
    let newborn = graph
        .vnodes
        .get(first_entry.index())
        .parent
        .expect("new entries have a structural parent");
    let visits = crate::rebalance::take_current_candidate_visits();
    assert_eq!(visits, [newborn, first_entry, second_entry]);
    crate::invariants::assert_invariants(&graph);
}

#[test]
fn catalytic_split_is_violation_free() {
    let mut graph: GvGraph<u64, u64, 3> = crate::tests::checked_fixture(5, 3, None);
    let root = graph.g_root();

    // Bootstrap split.
    let entry_id = graph.gnodes.get(root.index()).entry.unwrap();
    graph.gnodes.get_mut(root.index()).set_own_value(10);
    graph.gnodes.get_mut(root.index()).set_sum_center_for_test(10);
    graph.vnodes.get_mut(entry_id.index()).set_intensity_center_for_test(10);
    graph.with_test_mutation(|scope| {
        attempt_split(scope, root.slot());
        assert_eq!(scope.violations, []);
        scope.complete_borrowed();
    });

    // Catalytic split on left child.
    let left_id = graph.gnodes.get(root.index()).left.unwrap();
    graph.gnodes.get_mut(left_id.index()).set_own_value(8);
    graph.gnodes.get_mut(left_id.index()).set_sum_center_for_test(8);
    let le_entry = graph.gnodes.get(left_id.index()).entry.unwrap();
    graph.vnodes.get_mut(le_entry.index()).set_intensity_center_for_test(8);
    crate::gtree::recompute_g_sums(&mut graph.gnodes, left_id).unwrap();
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, le_entry, 8);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, le_entry);
    graph.with_test_mutation(|scope| {
        attempt_split(scope, left_id);
        assert_eq!(scope.violations, []);
        scope.complete_borrowed();
    });

    // Check: no V-node is violated.
    for i in 0..20 {
        if graph.vnodes.is_occupied(i) {
            let id = VSlotPointer::from_index(i);
            assert!(!is_violated(&graph.vnodes, id), "node at index {i} should not be violated");
        }
    }
    crate::invariants::assert_invariants(&graph);
}

#[test]
fn preprocessing_contraction_before_catalytic_split() {
    // After bootstrap + one catalytic split, the child structural cs
    // becomes a 3-node. A second catalytic split on its child triggers
    // preprocessing contraction.
    let mut graph: GvGraph<u64, u64, 4> = crate::tests::checked_fixture(5, 3, None);
    let root = graph.g_root();

    // Bootstrap.
    let entry_id = graph.gnodes.get(root.index()).entry.unwrap();
    graph.gnodes.get_mut(root.index()).set_own_value(10);
    graph.gnodes.get_mut(root.index()).set_sum_center_for_test(10);
    graph.vnodes.get_mut(entry_id.index()).set_intensity_center_for_test(10);
    graph.with_test_mutation(|scope| {
        attempt_split(scope, root.slot());
        assert_eq!(scope.violations, []);
        scope.complete_borrowed();
    });
    assert_eq!(graph.node_count(), 3); // root, left, right

    // Catalytic split on left [0,8) -> [0,4), [4,8).
    let left_id = graph.gnodes.get(root.index()).left.unwrap();
    graph.gnodes.get_mut(left_id.index()).set_own_value(8);
    graph.gnodes.get_mut(left_id.index()).set_sum_center_for_test(8);
    let le_entry = graph.gnodes.get(left_id.index()).entry.unwrap();
    graph.vnodes.get_mut(le_entry.index()).set_intensity_center_for_test(8);
    crate::gtree::recompute_g_sums(&mut graph.gnodes, left_id).unwrap();
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, le_entry, 8);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, le_entry);
    graph.with_test_mutation(|scope| {
        attempt_split(scope, left_id);
        assert_eq!(scope.violations, []);
        scope.complete_borrowed();
    });
    assert_eq!(graph.node_count(), 5);

    // Now the right child [8,16) should also be splittable.
    // Its parent in V-tree (cs or wherever it ended up) might be a
    // 3-node after the catalytic split added a child.
    let right_id = graph.gnodes.get(root.index()).right.unwrap();
    graph.gnodes.get_mut(right_id.index()).set_own_value(7);
    graph.gnodes.get_mut(right_id.index()).set_sum_center_for_test(7);
    let re_entry = graph.gnodes.get(right_id.index()).entry.unwrap();
    graph.vnodes.get_mut(re_entry.index()).set_intensity_center_for_test(7);
    crate::gtree::recompute_g_sums(&mut graph.gnodes, right_id).unwrap();
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, re_entry, 7);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, re_entry);
    graph.with_test_mutation(|scope| {
        attempt_split(scope, right_id);
        assert_eq!(scope.violations, []);
        scope.complete_borrowed();
    });

    // Should have split (after possible preprocessing contraction).
    assert_eq!(graph.node_count(), 7);
    crate::invariants::assert_invariants(&graph);
}

// ── High-level (via observe()) ──────────────────────────────

#[test]
fn observe_triggers_three_node_bootstrap_split() {
    // A single observation above θ should trigger bootstrap split
    // through the public API, producing 3 G-nodes.
    let mut g: GvGraph<u64, u64, 3> = crate::tests::checked_fixture(5, 3, None);
    g.observe(3, 10);
    crate::invariants::assert_invariants(&g);
    assert_eq!(g.node_count(), 3);
    crate::invariants::assert_invariants(&g);
}

#[test]
fn observe_triggers_catalytic_split() {
    // Repeated hotspot should drive the tree deeper via catalytic
    // splits, checked at every step.
    let mut g: GvGraph<u64, u64, 3> = crate::tests::checked_fixture(5, 3, None);
    for _ in 0..5 {
        g.observe(3, 10);
        crate::invariants::assert_invariants(&g);
    }
    assert!(g.node_count() > 3, "repeated hotspot should trigger catalytic split");
    crate::invariants::assert_invariants(&g);
}

// ── Plateau unit tests (Step 2G) ────────────────────────────

#[test]
#[cfg(feature = "dynamic-contour-tracking")]
fn bootstrap_split_plateau_count() {
    // After bootstrap split, the tree is uniformly one level deeper.
    // The root now has both children at the same depth → still
    // one plateau (or more, depending on whether adjacent regions
    // are at the same depth).
    let mut graph: GvGraph<u64, u64, 4> = crate::tests::checked_fixture(5, 3, None);
    let root = graph.g_root();
    graph.gnodes.get_mut(root.index()).set_own_value(10);
    graph.gnodes.get_mut(root.index()).set_sum_center_for_test(10);
    let entry_id = graph.gnodes.get(root.index()).entry.unwrap();
    graph.vnodes.get_mut(entry_id.index()).set_intensity_center_for_test(10);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, entry_id);
    graph.recompute_plateau(&crate::plateau::BasisEdge(crate::Endpoint::Value(0u64)));

    graph.with_test_mutation(|scope| {
        attempt_split(scope, root.slot());

        assert_eq!(scope.violations, []);
        scope.complete_borrowed();
    });
    crate::invariants::assert_invariants(&graph);

    // Still exactly 1 plateau (uniform depth after first split).
    assert_eq!(graph.plateaus.len(), 1);
}

#[test]
#[cfg(feature = "dynamic-contour-tracking")]
fn bootstrap_split_plateau_depth() {
    let mut graph: GvGraph<u64, u64, 4> = crate::tests::checked_fixture(5, 3, None);
    let root = graph.g_root();
    graph.gnodes.get_mut(root.index()).set_own_value(10);
    graph.gnodes.get_mut(root.index()).set_sum_center_for_test(10);
    let entry_id = graph.gnodes.get(root.index()).entry.unwrap();
    graph.vnodes.get_mut(entry_id.index()).set_intensity_center_for_test(10);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, entry_id);
    graph.recompute_plateau(&crate::plateau::BasisEdge(crate::Endpoint::Value(0u64)));

    graph.with_test_mutation(|scope| {
        attempt_split(scope, root.slot());

        assert_eq!(scope.violations, []);
        scope.complete_borrowed();
    });
    crate::invariants::assert_invariants(&graph);

    // The sole plateau should have depth = 1 (children are at depth 1).
    let p = graph.plateaus.values().next().unwrap();
    assert_eq!(p.depth, 1);
}

#[test]
#[cfg(feature = "dynamic-contour-tracking")]
fn catalytic_split_creates_boundary() {
    // Drive enough observations through observe() to trigger
    // catalytic splits that create new plateau boundaries.
    let mut g: GvGraph<u64, u64, 4> = crate::tests::checked_fixture(5, 3, None);
    for _ in 0..10 {
        g.observe(3u64, 10u64);
    }
    crate::invariants::assert_invariants(&g);

    // Multiple splits should have created > 1 plateau.
    assert!(
        g.plateaus.len() > 1,
        "catalytic splits should create plateau boundaries: got {}",
        g.plateaus.len(),
    );
}
