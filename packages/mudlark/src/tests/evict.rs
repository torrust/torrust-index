// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Correctness tests for **tip eviction** (`evict_tip`) and
//! **candidate scanning** (`scan_for_candidates`) (§IDEA M-12).
//!
//! Eviction removes a terminal V-entry from the tree, folding its
//! energy back into the parent G-node so that the root sum is
//! preserved.  These tests verify energy conservation across single
//! and sequential evictions, correct `terminal_count` bookkeeping,
//! expected panics on illegal targets, and the depth-based candidate
//! scan that decides *which* tips are eligible for removal.
//!
//! The plateau tests (behind `feature = "dynamic-contour-tracking"`)
//! confirm that thatch structures are correctly created or destroyed
//! when eviction changes a node between terminal and semi-internal
//! status.
//!
//! # Test index
//!
//! ## `evict_tip` — basic
//!
//! | Test | Focus |
//! |------|-------|
//! | [`evict_single_left_child`] | evict left child; parent keeps right, energy conserved |
//! | [`evict_single_right_child`] | evict right child; parent keeps left, energy conserved |
//! | [`maximum_total_moves_between_v_branches`] | a representable maximum crosses distinct V branches without a transient overflow |
//! | [`evict_both_children_makes_parent_terminal`] | both children evicted → parent regains terminal + exposed status |
//! | [`zero_child_preserves_parent_scalar_bits`] | zero absorption keeps receiving pairs and skips G/plateau numerical walks |
//! | [`interrupted_absorption_refuses_reuse`] | an interruption between V removal and G transfer permanently refuses later mutation |
//! | [`broken_absorption_link_refuses_before_write`] | corrupt G membership refuses without interrupting or changing the graph |
//! | [`public_eviction_refuses_broken_membership_at_the_commit_boundary`] | first-candidate refusal stays ready; refusal after an earlier removal interrupts |
//! | [`standalone_eviction_interruption_retains_owner`] | Committed removal and empty trailing evidence writes keep refusal armed |
//! | [`evict_after_observations_conserves_energy`] | eviction after additional observations still conserves energy |
//!
//! ## `evict_tip` — deeper trees
//!
//! | Test | Focus |
//! |------|-------|
//! | [`evict_grandchild_conserves_energy`] | evict a deep terminal found by scan; root sum unchanged |
//! | [`sequential_evictions_conserve_energy`] | loop-evict all candidates; energy + invariants hold at every step |
//!
//! ## `evict_tip` — `terminal_count` tracking
//!
//! | Test | Focus |
//! |------|-------|
//! | [`terminal_count_decreases_on_eviction`] | internal parent becomes semi-internal and records one eviction |
//! | [`terminal_count_unchanged_when_parent_becomes_terminal`] | semi-internal parent becomes terminal and records the second eviction |
//! | [`legacy_promotion_records_a_restoration`] | a missing child is recreated and recorded separately from splits |
//!
//! ## `evict_tip` — `semi_internal_count` tracking
//!
//! | Test | Focus |
//! |------|-------|
//! | [`semi_internal_count_rises_when_one_child_is_evicted`] | a surviving sibling leaves the parent half subdivided |
//! | [`semi_internal_count_returns_to_zero_on_restoration`] | legacy promotion makes the parent internal again |
//!
//! ## Structural-mutation counter saturation
//!
//! | Test | Focus |
//! |------|-------|
//! | [`splits_saturate_at_the_ceiling`] | a bisection at the ceiling holds `splits` at `u64::MAX` |
//! | [`evictions_saturate_at_the_ceiling`] | a tip eviction at the ceiling holds `evictions` at `u64::MAX` |
//! | [`restorations_saturate_at_the_ceiling`] | a legacy promotion at the ceiling holds `restorations` at `u64::MAX` |
//!
//! ## `evict_tip` — panics
//!
//! | Test | Focus |
//! |------|-------|
//! | [`evict_root_panics`] | evicting the G-root entry panics |
//! | [`evict_structural_panics`] | evicting a structural V-node panics |
//!
//! ## `scan_for_candidates`
//!
//! | Test | Focus |
//! |------|-------|
//! | [`no_candidates_when_within_d_evict`] | entries within `D_evict` depth yield no candidates |
//! | [`finds_candidates_past_d_evict`] | lowered `D_evict` surfaces non-root evictable entries |
//! | [`prunes_subtrees_without_evictable`] | only evictable entries appear in results |
//! | [`scan_on_single_node_graph`] | single-node graph trivially has no candidates |
//! | [`scan_deep_tree_finds_candidates`] | deep N=8 tree with lowered `D_evict` finds non-root candidates |
//!
//! ## Plateau (`feature = "dynamic-contour-tracking"`)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`evict_to_terminal_destroys_thatch`] | evicting both children destroys thatch, leaves 1 plateau |
//! | [`evict_to_semi_internal_creates_thatch`] | evicting one child → semi-internal maintains/increases plateaus |

use crate::evict::{evict_tip, scan_for_candidates};
use crate::graph::{Config, GvGraph};
use crate::handle::VSlotPointer;
use crate::invariants::assert_invariants;
use crate::rebalance::legacy_promote;
use crate::split::attempt_split;
use crate::testing::{GraphCreator, default_config, evictable_config, plan_evictable, run_checked};
use crate::traits::{Accumulator, Coordinate, Inspectable};
use crate::vnode::VKind;

// ── Helpers ─────────────────────────────────────────────────────

/// Build a graph with a bootstrap split (root + 2 children), N=4.
fn graph_with_split() -> GvGraph<u64, u64, 4> {
    let g: GvGraph<u64, u64, 4> = GraphCreator::new(default_config())
        .observe(3, 10) // triggers bootstrap split
        .check_every(1)
        .build();
    assert_eq!(g.node_count(), 3);
    g
}

/// Build a graph whose left child has itself split into two children.
fn graph_with_nested_split() -> GvGraph<u64, u64, 4> {
    let mut graph = graph_with_split();
    let root = graph.g_root();
    let left = graph.gnodes.get(root.index()).left.expect("root must have a left child");
    let entry = graph.gnodes.get(left.index()).entry.expect("left child must have an entry");

    graph.gnodes.get_mut(left.index()).set_own_value(10);
    graph.gnodes.get_mut(left.index()).set_sum_center_for_test(10);
    graph.vnodes.get_mut(entry.index()).set_intensity_center_for_test(10);
    crate::gtree::recompute_g_sums(&mut graph.gnodes, left).unwrap();
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, entry, 10);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, entry);
    graph.with_test_mutation(|scope| {
        attempt_split(scope, left);
        assert_eq!(scope.violations, []);
        scope.complete();
    });

    assert_eq!(graph.node_count(), 5);
    assert_eq!(graph.structural_mutation_counts().splits, 4);
    assert_invariants(&graph);
    graph
}

/// Evict a V-entry, rebalance, and handle legacy promotes.
fn evict_and_rebalance<C: Coordinate, V: Accumulator + Inspectable, const N: u32>(g: &mut GvGraph<C, V, N>, v_id: VSlotPointer) {
    g.with_test_mutation(|scope| {
        evict_tip(scope, v_id);
        let graph = &mut *scope.graph;
        let new_gnodes = crate::rebalance::rebalance(
            &mut graph.vnodes,
            &mut graph.gnodes,
            &mut graph.violations,
            graph.live_depth_evict,
            N,
        );
        graph.handle_legacy_promotes(&new_gnodes);
        assert_eq!(scope.violations, []);
        scope.complete();
    });
}

/// Return the V-entry id for a G-node's left child.
fn left_entry(g: &GvGraph<u64, u64, 4>) -> VSlotPointer {
    let root = g.g_root();
    let left_id = g.gnodes.get(root.index()).left.expect("root must have a left child");
    g.gnodes.get(left_id.index()).entry.expect("left child must have V-entry")
}

#[test]
fn zero_child_preserves_parent_scalar_bits() {
    let mut graph: GvGraph<u64, f64, 4> = GraphCreator::new(crate::testing::f64_default_config())
        .observe(3, 10.0)
        .build();
    let root = graph.g_root();
    let root_entry = graph.gnodes.get(root.index()).entry.expect("root must have an entry");
    let child = graph.gnodes.get(root.index()).left.expect("split must create a left child");
    let child_entry = graph.gnodes.get(child.index()).entry.expect("child must have an entry");

    graph.gnodes.get_mut(root.index()).set_own_value(-0.0);
    graph.gnodes.get_mut(root.index()).set_sum_center_for_test(-0.0);
    graph.vnodes.get_mut(root_entry.index()).set_intensity_center_for_test(-0.0);
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, root_entry, -0.0);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, root_entry);

    let own_before = graph.gnodes.get(root.index()).own_pair();
    let sum_before = graph.gnodes.get(root.index()).sum_pair();
    let entry_before = graph.vnodes.get(root_entry.index()).intensity_pair();
    crate::gtree::take_refold_visits();
    #[cfg(feature = "dynamic-contour-tracking")]
    crate::graph_plateau::take_affected_path_visits();

    graph.with_test_mutation(|scope| evict_tip(scope, child_entry));

    assert_eq!(graph.gnodes.get(root.index()).own_value().to_bits(), (-0.0f64).to_bits());
    assert_eq!(graph.gnodes.get(root.index()).sum_value().to_bits(), (-0.0f64).to_bits());
    assert_eq!(
        graph.vnodes.get(root_entry.index()).intensity_value().to_bits(),
        (-0.0f64).to_bits()
    );
    assert_eq!(graph.gnodes.get(root.index()).own_pair().parts().1, own_before.parts().1);
    assert_eq!(graph.gnodes.get(root.index()).sum_pair().parts().1, sum_before.parts().1);
    assert_eq!(
        graph.vnodes.get(root_entry.index()).intensity_pair().parts().1,
        entry_before.parts().1
    );
    assert_eq!(crate::gtree::take_refold_visits(), 0);
    #[cfg(feature = "dynamic-contour-tracking")]
    assert_eq!(crate::graph_plateau::take_affected_path_visits(), 0);

    let mut nonzero: GvGraph<u64, f64, 4> = GraphCreator::new(crate::testing::f64_default_config())
        .observe(3, 10.0)
        .observe(0, 1.0)
        .build();
    let receiver = nonzero.g_root();
    let source = nonzero
        .gnodes
        .get(receiver.index())
        .left
        .expect("split must create a left child");
    let source_entry = nonzero.gnodes.get(source.index()).entry.expect("source must have an entry");
    assert_ne!(nonzero.gnodes.get(source.index()).sum_value(), 0.0);
    crate::gtree::take_refold_visits();
    #[cfg(feature = "dynamic-contour-tracking")]
    crate::graph_plateau::take_affected_path_visits();
    nonzero.with_test_mutation(|scope| evict_tip(scope, source_entry));
    assert!(crate::gtree::take_refold_visits() > 0);
    #[cfg(feature = "dynamic-contour-tracking")]
    assert!(crate::graph_plateau::take_affected_path_visits() > 0);
}

#[test]
fn maximum_total_moves_between_v_branches() {
    let mut graph = GvGraph::<u8, u8, 8>::new(Config {
        split_threshold: 1,
        depth_create: 3,
        depth_evict: 4,
        budget: None,
        alpha_relax: 0.5,
        bounded_eviction: true,
    });
    for (coordinate, weight) in [(0, 2), (128, 2), (64, 2), (192, 2), (32, 2), (96, 2), (0, 243)] {
        graph.observe(coordinate, weight);
    }
    assert_eq!(graph.total_sum(), u8::MAX);
    let source = graph
        .gnodes
        .iter_occupied()
        .filter_map(|(_, node)| (node.is_terminal() && node.sum_value() > 0).then_some(node.entry).flatten())
        .find(|&entry| {
            let VKind::Entry { gnode, .. } = graph.vnodes.get(entry.index()).kind else {
                return false;
            };
            let Some(parent) = graph.gnodes.get(gnode.index()).parent else {
                return false;
            };
            let Some(receiver) = graph.gnodes.get(parent.index()).entry else {
                return false;
            };
            graph.vnodes.get(entry.index()).parent != graph.vnodes.get(receiver.index()).parent
        })
        .expect("a terminal source and receiver occupy distinct V branches");
    let transfer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        evict_and_rebalance(&mut graph, source);
    }));
    assert!(transfer.is_ok(), "representable maximum transfer must not panic");
    assert_eq!(graph.total_sum(), u8::MAX);
    assert_invariants(&graph);
}

#[test]
fn standalone_eviction_interruption_retains_owner() {
    fn panic_text(payload: &(dyn std::any::Any + Send)) -> &str {
        payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .expect("string payload")
    }

    let mut graph = graph_with_split();
    graph.live_depth_evict = 0;
    let before = graph.structural_mutation_counts().evictions;
    crate::graph_budget::PANIC_AFTER_EVICTION.with(|flag| flag.set(true));
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.check_evictions()));
    let payload = interrupted.expect_err("committed eviction must reach the hook");
    assert_eq!(panic_text(&*payload), "interrupted after eviction");
    assert!(graph.structural_mutation_counts().evictions > before);
    assert_eq!(graph.commit_state, crate::graph::CommitState::Interrupted);
    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.check_evictions()));
    let payload = refused.expect_err("interrupted graph must refuse eviction");
    assert_eq!(panic_text(&*payload), "graph mutation refused: interrupted commit");

    let mut empty: GvGraph<u64, u64, 4> = GvGraph::new(default_config());
    crate::graph_budget::PANIC_DURING_EVICTION_COMPLETION.with(|flag| flag.set(true));
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| empty.check_evictions()));
    let payload = interrupted.expect_err("empty batch records evidence before completion");
    assert_eq!(panic_text(&*payload), "interrupted during eviction completion");
    assert_eq!(empty.structural_mutation_counts().evictions, 0);
    assert_eq!(empty.commit_state, crate::graph::CommitState::Interrupted);
}

#[test]
fn interrupted_absorption_refuses_reuse() {
    let mut graph = graph_with_split();
    graph.observe(0, 1);
    let child_entry = left_entry(&graph);
    let child_id = graph.gnodes.get(graph.g_root().index()).left.expect("left child");
    assert_ne!(graph.gnodes.get(child_id.index()).sum_value(), 0);
    crate::evict::PANIC_AFTER_V_REMOVAL.with(|flag| flag.set(true));
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        graph.with_test_mutation(|scope| evict_tip(scope, child_entry));
    }));
    let payload = interrupted.expect_err("armed transfer must interrupt");
    let message = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied());
    assert_eq!(message, Some("interrupted between absorption transfer phases"));
    assert_eq!(graph.commit_state, crate::graph::CommitState::Interrupted);
    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.check_evictions()));
    let payload = refused.expect_err("interrupted graph must refuse mutation");
    let message = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied());
    assert_eq!(message, Some("graph mutation refused: interrupted commit"));
}

#[test]
fn broken_absorption_link_refuses_before_write() {
    let mut graph = graph_with_split();
    let child_entry = left_entry(&graph);
    let root = graph.g_root();
    let child = graph.gnodes.get(root.index()).left.expect("left child");
    graph.gnodes.get_mut(root.index()).left = None;
    let before = format!("{graph:?}");
    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        graph.with_test_mutation(|scope| evict_tip(scope, child_entry));
    }));
    let payload = refused.expect_err("broken child link must refuse eviction");
    let message = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied());
    let expected = format!(
        "evict_tip: G-node {} is not a child of parent {}",
        child.index(),
        root.index()
    );
    assert_eq!(message, Some(expected.as_str()));
    assert_eq!(graph.commit_state, crate::graph::CommitState::Ready);
    assert_eq!(format!("{graph:?}"), before);
}

#[test]
fn public_eviction_refuses_broken_membership_at_the_commit_boundary() {
    fn break_link(graph: &mut GvGraph<u64, u64, 4>, entry: VSlotPointer) -> String {
        let VKind::Entry { gnode: child, .. } = graph.vnodes.get(entry.index()).kind else {
            panic!("candidate must be a V-entry");
        };
        let parent = graph
            .gnodes
            .get(child.index())
            .parent
            .expect("candidate must have a G-parent");
        let p = graph.gnodes.get_mut(parent.index());
        if p.left == Some(child) {
            p.left = None;
        } else {
            assert_eq!(p.right, Some(child));
            p.right = None;
        }
        format!(
            "evict_tip: G-node {} is not a child of parent {}",
            child.index(),
            parent.index()
        )
    }
    fn payload_text(payload: &(dyn std::any::Any + Send)) -> &str {
        payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .expect("string panic payload")
    }

    let mut first = graph_with_split();
    first.live_depth_evict = 0;
    let candidates = scan_for_candidates(&first);
    assert!(candidates.len() >= 2, "split must offer a later candidate");
    let expected = break_link(&mut first, candidates[0]);
    let before = format!("{first:?}");
    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| first.check_evictions()));
    let payload = refused.expect_err("first candidate must refuse");
    assert_eq!(payload_text(&*payload), expected);
    assert_eq!(first.commit_state, crate::graph::CommitState::Ready);
    assert_eq!(format!("{first:?}"), before);

    let mut later = graph_with_split();
    later.live_depth_evict = 0;
    let candidates = scan_for_candidates(&later);
    assert!(candidates.len() >= 2, "split must offer a later candidate");
    let expected = break_link(&mut later, candidates[1]);
    let before_evictions = later.structural_mutation_counts().evictions;
    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| later.check_evictions()));
    let payload = refused.expect_err("later candidate must refuse after an eviction");
    assert_eq!(payload_text(&*payload), expected);
    assert!(later.structural_mutation_counts().evictions > before_evictions);
    assert_eq!(later.commit_state, crate::graph::CommitState::Interrupted);
}

/// Return the V-entry id for a G-node's right child.
fn right_entry(g: &GvGraph<u64, u64, 4>) -> VSlotPointer {
    let root = g.g_root();
    let right_id = g.gnodes.get(root.index()).right.expect("root must have a right child");
    g.gnodes.get(right_id.index()).entry.expect("right child must have V-entry")
}

/// Assert that a V-entry is evictable.
fn assert_evictable(g: &GvGraph<u64, u64, 4>, v_id: VSlotPointer) {
    let VKind::Entry { is_evictable, .. } = &g.vnodes.get(v_id.index()).kind else {
        panic!("V-node {} should be an entry, not structural", v_id.index());
    };
    assert!(is_evictable, "V-entry {} should be evictable", v_id.index());
}

// ── evict_tip — basic ───────────────────────────────────────────

#[test]
fn evict_single_left_child() {
    let mut g = graph_with_split();
    let root = g.g_root();
    let root_sum_before = g.gnodes.get(root.index()).sum_value();

    let entry = left_entry(&g);
    assert_evictable(&g, entry);

    evict_and_rebalance(&mut g, entry);

    assert_eq!(g.node_count(), 2);
    assert!(g.gnodes.get(root.index()).left.is_none());
    assert!(g.gnodes.get(root.index()).right.is_some());
    assert_eq!(g.gnodes.get(root.index()).sum_value(), root_sum_before, "energy conservation");
    assert_invariants(&g);
}

#[test]
fn evict_single_right_child() {
    let mut g = graph_with_split();
    let root = g.g_root();
    let root_sum_before = g.gnodes.get(root.index()).sum_value();

    let entry = right_entry(&g);
    assert_evictable(&g, entry);

    evict_and_rebalance(&mut g, entry);

    assert_eq!(g.node_count(), 2);
    assert!(g.gnodes.get(root.index()).right.is_none());
    assert!(g.gnodes.get(root.index()).left.is_some());
    assert_eq!(g.gnodes.get(root.index()).sum_value(), root_sum_before, "energy conservation");
    assert_invariants(&g);
}

#[test]
fn evict_both_children_makes_parent_terminal() {
    let mut g = graph_with_split();
    let root = g.g_root();
    let root_sum_before = g.gnodes.get(root.index()).sum_value();

    let le = left_entry(&g);
    let re = right_entry(&g);

    // Evict left.
    evict_and_rebalance(&mut g, le);
    assert_eq!(g.node_count(), 2);
    assert_invariants(&g);

    // Evict right.
    evict_and_rebalance(&mut g, re);
    assert_eq!(g.node_count(), 1);

    // Root is now terminal again.
    let root_g = g.gnodes.get(root.index());
    assert!(root_g.left.is_none());
    assert!(root_g.right.is_none());
    assert_eq!(root_g.sum_value(), root_sum_before, "energy conservation");

    // Root's entry: exposed + evictable.
    let root_entry = root_g.entry.expect("root must have V-entry");
    let VKind::Entry {
        is_evictable,
        is_exposed,
        ..
    } = &g.vnodes.get(root_entry.index()).kind
    else {
        panic!("root V-node should be an entry");
    };
    assert!(is_exposed, "root should be exposed after evicting both children");
    assert!(is_evictable, "root should be evictable after evicting both children");

    assert_invariants(&g);
}

#[test]
fn evict_after_observations_conserves_energy() {
    let mut g = graph_with_split();
    // Small deltas below split threshold (5) keep children terminal.
    g.observe(3u64, 3u64);
    g.observe(12u64, 4u64);
    let root_sum_before = g.gnodes.get(g.g_root().index()).sum_value();
    assert_invariants(&g);

    let entry = left_entry(&g);
    evict_and_rebalance(&mut g, entry);

    assert_eq!(
        g.gnodes.get(g.g_root().index()).sum_value(),
        root_sum_before,
        "energy conservation"
    );
    assert_invariants(&g);
}

// ── evict_tip — deeper trees ────────────────────────────────────

#[test]
fn evict_grandchild_conserves_energy() {
    // Build a deeper tree via plan_evictable (N=8) and evict a
    // terminal descendant found by scan_for_candidates.
    let mut g: GvGraph<u64, u64, 8> = run_checked(evictable_config(), &plan_evictable(), 1);
    assert!(g.node_count() > 3, "should have more than 3 nodes after plan_evictable");

    // Lower live_depth_evict so deep terminals become candidates.
    // Must also adjust live_depth_create to satisfy D-I3: create < evict.
    g.live_depth_evict = 2;
    g.live_depth_create = 2 - g.depth_buffer();

    let candidates = scan_for_candidates(&g);
    assert!(!candidates.is_empty(), "should find evictable candidates in deep tree");

    let root_sum_before = g.gnodes.get(g.g_root().index()).sum_value();
    let target = candidates[0];

    evict_and_rebalance(&mut g, target);

    assert_eq!(
        g.gnodes.get(g.g_root().index()).sum_value(),
        root_sum_before,
        "energy conservation"
    );
    assert_invariants(&g);
}

#[test]
fn sequential_evictions_conserve_energy() {
    // Build a deep tree (N=8) and evict multiple terminals one by
    // one, verifying energy conservation on every step.
    let mut g: GvGraph<u64, u64, 8> = run_checked(evictable_config(), &plan_evictable(), 1);
    let initial_count = g.node_count();
    assert!(initial_count > 3);

    // Lower live_depth_evict so scan finds candidates.
    // Must also adjust live_depth_create to satisfy D-I3: create < evict.
    g.live_depth_evict = 2;
    g.live_depth_create = 2 - g.depth_buffer();

    let root_sum = g.gnodes.get(g.g_root().index()).sum_value();
    let mut evicted = 0u32;

    loop {
        let candidates = scan_for_candidates(&g);
        if candidates.is_empty() {
            break;
        }
        evict_and_rebalance(&mut g, candidates[0]);
        evicted += 1;

        assert_eq!(
            g.gnodes.get(g.g_root().index()).sum_value(),
            root_sum,
            "energy conservation after eviction #{evicted}"
        );
        assert_invariants(&g);
    }

    assert!(evicted >= 2, "should have evicted at least 2 nodes, got {evicted}");
    assert!(g.node_count() < initial_count, "node count should decrease after evictions");
}

// ── evict_tip — terminal_count tracking ─────────────────────────

#[test]
fn terminal_count_decreases_on_eviction() {
    // After evicting one child of a 3-node tree, the parent
    // stays semi-internal → net terminal_count decreases by 1.
    let mut g = graph_with_split();
    let tc_before = g.terminal_count();
    let nc_before = g.node_count();
    let mutations_before = g.structural_mutation_counts();

    let entry = left_entry(&g);
    evict_and_rebalance(&mut g, entry);

    // Parent still has a right child, so it's semi-internal, not terminal.
    assert_eq!(g.terminal_count(), tc_before - 1, "terminal count should decrease by 1");
    assert_eq!(g.node_count(), nc_before - 1);
    let mutations = g.structural_mutation_counts();
    assert_eq!(mutations.evictions, mutations_before.evictions + 1);
    assert_eq!(mutations.restorations, mutations_before.restorations);
    assert_invariants(&g);
}

#[test]
fn terminal_count_unchanged_when_parent_becomes_terminal() {
    // After evicting both children, the parent becomes terminal.
    // The second eviction removes a terminal (−1) but the parent
    // gains terminal status (+1) → net change is 0.
    let mut g = graph_with_split();
    let le = left_entry(&g);
    evict_and_rebalance(&mut g, le);
    let tc_after_first = g.terminal_count();

    let root = g.g_root();
    let right_id = g.gnodes.get(root.index()).right.expect("right child should still exist");
    let re = g.gnodes.get(right_id.index()).entry.expect("right child must have V-entry");
    evict_and_rebalance(&mut g, re);

    assert_eq!(
        g.terminal_count(),
        tc_after_first,
        "terminal count should be unchanged (parent became terminal)"
    );
    assert_eq!(g.terminal_count(), 1, "single root terminal");
    assert_eq!(g.node_count(), 1, "the parent is the sole remaining node");
    let mutations = g.structural_mutation_counts();
    assert_eq!(mutations.splits, 2);
    assert_eq!(mutations.evictions, 2);
    assert_eq!(mutations.restorations, 0);
    assert_invariants(&g);
}

#[test]
fn full_width_u8_missing_half_and_restoration_route_exactly() {
    let mut graph: GvGraph<u8, u64, 8> = GraphCreator::new(default_config()).observe(3, 10).check_every(1).build();
    let root = graph.g_root();
    let parent = graph.gnodes.get(root.index()).left.expect("root must have a left child");
    let parent_entry = graph.gnodes.get(parent.index()).entry.expect("left child must have an entry");

    graph.gnodes.get_mut(parent.index()).set_own_value(10);
    graph.gnodes.get_mut(parent.index()).set_sum_center_for_test(10);
    graph.vnodes.get_mut(parent_entry.index()).set_intensity_center_for_test(10);
    crate::gtree::recompute_g_sums(&mut graph.gnodes, parent).unwrap();
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, parent_entry, 10);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, parent_entry);
    graph.with_test_mutation(|scope| {
        attempt_split(scope, parent);
        assert_eq!(scope.violations, []);
        scope.complete();
    });

    let child = graph
        .gnodes
        .get(parent.index())
        .left
        .expect("nested split must have a left child");
    let child_entry = graph
        .gnodes
        .get(child.index())
        .entry
        .expect("nested child must have an entry");
    graph.with_test_mutation(|scope| {
        evict_tip(scope, child_entry);
        assert_eq!(scope.structural_mutation_counts().evictions, 1);
        for point in u8::MIN..=u8::MAX {
            let cell = scope.get(point);
            assert!(cell.end.contains_from(cell.start, point));
            assert_eq!(cell.end, <u8 as Coordinate>::cell_end(cell.start, cell.depth, 8));
        }
        let parent_entry = scope
            .gnodes
            .get(parent.index())
            .entry
            .expect("semi-internal parent must retain its entry");
        let graph = &mut *scope.graph;
        let restored_child = legacy_promote(&mut graph.vnodes, &mut graph.gnodes, parent_entry, 8);
        graph.handle_legacy_promotes(&[restored_child]);
        assert_eq!(scope.violations, []);
        scope.complete();
    });
    assert_eq!(graph.structural_mutation_counts().restorations, 1);
    for point in u8::MIN..=u8::MAX {
        let cell = graph.get(point);
        assert!(cell.end.contains_from(cell.start, point));
        assert_eq!(cell.end, <u8 as Coordinate>::cell_end(cell.start, cell.depth, 8));
    }
    assert_invariants(&graph);
}

#[test]
fn legacy_promotion_records_a_restoration() {
    let mut graph = graph_with_nested_split();
    let root = graph.g_root();
    let parent = graph.gnodes.get(root.index()).left.expect("root must have a left child");
    let child = graph
        .gnodes
        .get(parent.index())
        .left
        .expect("nested split must have a left child");
    let child_entry = graph
        .gnodes
        .get(child.index())
        .entry
        .expect("nested child must have an entry");

    graph.with_test_mutation(|scope| {
        evict_tip(scope, child_entry);
        let after_eviction = scope.structural_mutation_counts();
        assert_eq!(after_eviction.splits, 4);
        assert_eq!(after_eviction.evictions, 1);
        assert_eq!(after_eviction.restorations, 0);
        assert_eq!(scope.node_count(), 4);
        let parent_entry = scope
            .gnodes
            .get(parent.index())
            .entry
            .expect("semi-internal parent must retain its entry");
        let graph = &mut *scope.graph;
        let restored_child = legacy_promote(&mut graph.vnodes, &mut graph.gnodes, parent_entry, 4);
        graph.handle_legacy_promotes(&[restored_child]);
        assert_eq!(scope.violations, []);
        scope.complete();
    });

    let after_restoration = graph.structural_mutation_counts();
    assert_eq!(after_restoration.splits, 4, "restoration is not a bisection");
    assert_eq!(after_restoration.evictions, 1);
    assert_eq!(after_restoration.restorations, 1);
    assert_eq!(graph.node_count(), 5);
    assert_invariants(&graph);
}

// ── evict_tip — semi_internal_count tracking ────────────────────

#[test]
fn semi_internal_count_rises_when_one_child_is_evicted() {
    // A bootstrap split gives the root both children, so the population
    // of half-subdivided nodes starts empty.
    let mut g = graph_with_split();
    assert_eq!(g.semi_internal_count(), 0, "both children present: the root is internal");

    let entry = left_entry(&g);
    evict_and_rebalance(&mut g, entry);

    // The root keeps its right child alone: the half that was never
    // subdivided accumulates locally, so the root is a cell in its own
    // right as well as an ancestor.
    assert_eq!(g.node_count(), 2);
    assert_eq!(g.semi_internal_count(), 1, "one child left: the root is half subdivided");
    assert_invariants(&g);
}

#[test]
fn semi_internal_count_returns_to_zero_on_restoration() {
    let mut graph = graph_with_nested_split();
    assert_eq!(graph.semi_internal_count(), 0, "every parent still carries both children");

    let root = graph.g_root();
    let parent = graph.gnodes.get(root.index()).left.expect("root must have a left child");
    let child = graph
        .gnodes
        .get(parent.index())
        .left
        .expect("nested split must have a left child");
    let child_entry = graph
        .gnodes
        .get(child.index())
        .entry
        .expect("nested child must have an entry");

    graph.with_test_mutation(|scope| {
        evict_tip(scope, child_entry);
        assert_eq!(scope.semi_internal_count(), 1, "the parent lost one of its two children");
        let parent_entry = scope
            .gnodes
            .get(parent.index())
            .entry
            .expect("semi-internal parent must retain its entry");
        let graph = &mut *scope.graph;
        let restored_child = legacy_promote(&mut graph.vnodes, &mut graph.gnodes, parent_entry, 4);
        graph.handle_legacy_promotes(&[restored_child]);
        assert_eq!(scope.violations, []);
        scope.complete();
    });

    // Restoration is the transition that ends the semi-internal state
    // without removing the node, so the scan must fall back to zero.
    assert_eq!(graph.semi_internal_count(), 0, "promotion recreated the missing child");
    assert_invariants(&graph);
}

// ── structural-mutation counter saturation ──────────────────────

#[test]
fn splits_saturate_at_the_ceiling() {
    // A bisection counts one split per child created, so `+2` from one
    // below the ceiling crosses it in a single step: the saturating form
    // holds at the ceiling where a wrapping one would read zero.
    let mut graph = graph_with_nested_split();
    graph.structural_mutation_counts.splits = u64::MAX - 1;

    let root = graph.g_root();
    let right = graph.gnodes.get(root.index()).right.expect("root must have a right child");
    let entry = graph.gnodes.get(right.index()).entry.expect("right child must have an entry");

    graph.gnodes.get_mut(right.index()).set_own_value(10);
    graph.gnodes.get_mut(right.index()).set_sum_center_for_test(10);
    graph.vnodes.get_mut(entry.index()).set_intensity_center_for_test(10);
    crate::gtree::recompute_g_sums(&mut graph.gnodes, right).unwrap();
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, entry, 10);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, entry);
    graph.with_test_mutation(|scope| {
        attempt_split(scope, right);
        assert_eq!(scope.violations, []);
        scope.complete();
    });

    assert_eq!(graph.node_count(), 7, "the bisection created both children");
    let counts = graph.structural_mutation_counts();
    assert_eq!(counts.splits, u64::MAX, "two more splits at the ceiling stay at the ceiling");
    assert_eq!(counts.evictions, 0, "a bisection removes nothing");
    assert_eq!(counts.restorations, 0, "a bisection recreates nothing");
    assert_invariants(&graph);
}

#[test]
fn evictions_saturate_at_the_ceiling() {
    // An eviction counts one per terminal child removed, so the ceiling
    // itself is the boundary: `+1` there must hold, where a wrapping
    // form would read zero.
    let mut g = graph_with_split();
    g.structural_mutation_counts.evictions = u64::MAX;

    let entry = left_entry(&g);
    evict_and_rebalance(&mut g, entry);

    assert_eq!(g.node_count(), 2, "the left tip was removed");
    let counts = g.structural_mutation_counts();
    assert_eq!(
        counts.evictions,
        u64::MAX,
        "one more eviction at the ceiling stays at the ceiling"
    );
    assert_eq!(counts.splits, 2, "the bootstrap bisection is untouched");
    assert_eq!(counts.restorations, 0, "the surviving sibling needs no recreation");
    assert_invariants(&g);
}

#[test]
fn restorations_saturate_at_the_ceiling() {
    // A legacy promotion counts one per recreated child, so the ceiling
    // itself is the boundary here too.
    let mut graph = graph_with_nested_split();
    let root = graph.g_root();
    let parent = graph.gnodes.get(root.index()).left.expect("root must have a left child");
    let child = graph
        .gnodes
        .get(parent.index())
        .left
        .expect("nested split must have a left child");
    let child_entry = graph
        .gnodes
        .get(child.index())
        .entry
        .expect("nested child must have an entry");

    graph.with_test_mutation(|scope| {
        evict_tip(scope, child_entry);
        scope.structural_mutation_counts.restorations = u64::MAX;
        let parent_entry = scope
            .gnodes
            .get(parent.index())
            .entry
            .expect("semi-internal parent must retain its entry");
        let graph = &mut *scope.graph;
        let restored_child = legacy_promote(&mut graph.vnodes, &mut graph.gnodes, parent_entry, 4);
        graph.handle_legacy_promotes(&[restored_child]);
        assert_eq!(scope.violations, []);
        scope.complete();
    });

    assert_eq!(graph.node_count(), 5, "the missing child is back");
    let counts = graph.structural_mutation_counts();
    assert_eq!(
        counts.restorations,
        u64::MAX,
        "one more restoration at the ceiling stays at the ceiling"
    );
    assert_eq!(counts.splits, 4, "a restoration is not a bisection");
    assert_eq!(counts.evictions, 1, "the eviction that left the gap");
    assert_invariants(&graph);
}

// ── evict_tip — panics ──────────────────────────────────────────

#[test]
#[should_panic(expected = "cannot evict the G-root")]
fn evict_root_panics() {
    let mut g = graph_with_split();
    let root_entry = g.gnodes.get(g.g_root().index()).entry.expect("root must have V-entry");

    // Artificially mark the root entry as evictable so we reach
    // the G-root guard (not the debug_assert on is_evictable).
    if let VKind::Entry { is_evictable, .. } = &mut g.vnodes.get_mut(root_entry.index()).kind {
        *is_evictable = true;
    }

    g.with_test_mutation(|scope| evict_tip(scope, root_entry));
}

#[test]
#[should_panic(expected = "is structural, not an entry")]
fn evict_structural_panics() {
    let mut g = graph_with_split();
    // The V-root (after a split) should be structural.
    let v_root = g.v_root.expect("graph must have a V-root");
    let is_structural = matches!(&g.vnodes.get(v_root.index()).kind, VKind::Structural { .. });
    assert!(is_structural, "V-root should be structural after a split");

    g.with_test_mutation(|scope| evict_tip(scope, v_root));
}

// ── scan_for_candidates ─────────────────────────────────────────

#[test]
fn no_candidates_when_within_d_evict() {
    // Default D_evict = 6. After a bootstrap split, child entries
    // are at V-depth 2 or 3 — well within bounds.
    let g = graph_with_split();
    let candidates = scan_for_candidates(&g);
    assert!(candidates.is_empty(), "unexpected eviction candidates: {candidates:?}");
}

#[test]
fn finds_candidates_past_d_evict() {
    let config = Config {
        depth_create: 1,
        depth_evict: 2,
        ..default_config()
    };
    let mut g: GvGraph<u64, u64, 4> = GvGraph::new(config);
    g.observe(3u64, 10u64); // bootstrap split

    // Lower live_depth_evict so entries at depth 2 satisfy `depth > D_evict`.
    g.live_depth_evict = 1;
    assert_eq!(g.node_count(), 3);

    let candidates = scan_for_candidates(&g);
    assert!(!candidates.is_empty(), "should find candidates past D_evict");
    // All candidates must be evictable entries (not root).
    for &c in &candidates {
        let VKind::Entry { gnode, is_evictable, .. } = &g.vnodes.get(c.index()).kind else {
            panic!("candidate {} should be an entry, not structural", c.index());
        };
        assert!(is_evictable);
        assert_ne!(*gnode, g.g_root().slot());
    }
}

#[test]
fn prunes_subtrees_without_evictable() {
    let config = Config {
        depth_create: 1,
        depth_evict: 2,
        ..default_config()
    };
    let mut g: GvGraph<u64, u64, 4> = GvGraph::new(config);
    g.observe(3u64, 10u64);
    g.live_depth_evict = 0; // everything past depth 0 is eligible

    let candidates = scan_for_candidates(&g);
    // No candidate should be a non-evictable entry.
    for &c in &candidates {
        let VKind::Entry { is_evictable, .. } = &g.vnodes.get(c.index()).kind else {
            panic!("candidate {} should be an entry, not structural", c.index());
        };
        assert!(is_evictable, "only evictable entries should be candidates");
    }
}

#[test]
fn scan_on_single_node_graph() {
    // Before any observation: single root, trivially no candidates.
    let g: GvGraph<u64, u64, 4> = GvGraph::new(default_config());
    assert_eq!(g.node_count(), 1);
    let candidates = scan_for_candidates(&g);
    assert!(candidates.is_empty(), "single-node graph should have no candidates");
}

#[test]
fn scan_deep_tree_finds_candidates() {
    // Build a deep tree with plan_evictable and verify scan
    // discovers candidates once live_depth_evict is lowered.
    let mut g: GvGraph<u64, u64, 8> = run_checked(evictable_config(), &plan_evictable(), 1);

    // At the default live_depth_evict, there may or may not be
    // candidates. Lower it to force candidates.
    g.live_depth_evict = 2;
    g.live_depth_create = 2 - g.depth_buffer();

    let candidates = scan_for_candidates(&g);
    assert!(!candidates.is_empty(), "deep tree should have candidates at low D_evict");

    // Every candidate must be a non-root evictable entry.
    for &c in &candidates {
        let VKind::Entry { gnode, is_evictable, .. } = &g.vnodes.get(c.index()).kind else {
            panic!("candidate {} should be an entry", c.index());
        };
        assert!(is_evictable, "candidate {} must be evictable", c.index());
        assert_ne!(*gnode, g.g_root().slot(), "candidate must not be the G-root");
    }
}

// ── Plateau unit tests (feature = "dynamic-contour-tracking") ───

#[cfg(feature = "dynamic-contour-tracking")]
#[test]
fn evict_to_terminal_destroys_thatch() {
    let mut g = graph_with_split();
    let root = g.g_root();

    // Evict left child.
    let le = left_entry(&g);
    evict_and_rebalance(&mut g, le);
    assert_invariants(&g);

    let plateaus_after_first = g.plateaus.len();

    // Evict right child to make root terminal again.
    let right_id = g.gnodes.get(root.index()).right.expect("right child should still exist");
    let re = g.gnodes.get(right_id.index()).entry.expect("right child must have V-entry");
    evict_and_rebalance(&mut g, re);
    assert_invariants(&g);

    // Root is terminal → exactly 1 plateau.
    assert_eq!(g.plateaus.len(), 1);
    assert!(
        g.plateaus.len() <= plateaus_after_first,
        "thatch should be destroyed when parent becomes terminal",
    );
}

#[cfg(feature = "dynamic-contour-tracking")]
#[test]
fn evict_to_semi_internal_creates_thatch() {
    let mut g = graph_with_split();
    assert_eq!(g.node_count(), 3);

    let plateaus_before = g.plateaus.len();

    // Evict left child → root becomes semi-internal.
    let le = left_entry(&g);
    evict_and_rebalance(&mut g, le);
    assert_invariants(&g);

    // Root is now semi-internal — it should be a basis element
    // of a plateau (the uncovered half's plateau). P-I4 checked
    // by assert_invariants.
    assert!(
        g.plateaus.len() >= plateaus_before,
        "eviction to semi-internal should maintain or increase plateau count",
    );
}
