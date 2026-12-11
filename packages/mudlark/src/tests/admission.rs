// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Checked live-count admission through the private graph construction route.
//!
//! # Test index
//!
//! | Test | Focus |
//! | --- | --- |
//! | [`split_admits_both_children_together`] | a full bisection fits or is declined before allocation |
//! | [`bootstrap_refuses_two_children_with_one_slot_left`] | bootstrap admission checks its full growth before allocation |
//! | [`creation_controller_decline_is_not_budget_refusal`] | a depth-controller decline has its own diagnostic unit |
//! | [`restoration_reads_occupied_count_before_later_credit`] | restoration admission sees arena growth before graph-level bookkeeping |
//! | [`admitted_allocation_refusal_is_not_budget_refusal`] | physical slot exhaustion retains allocation classification |
//! | [`partial_split_keeps_population_current`] | a failed second child leaves the first creation counted |
//! | [`repair_dispatch_obeys_creation_admission`] | restoration dispatch and maintenance skip consume one repair queue |
//! | [`public_drains_keep_checked_repair_context`] | observation credits restoration and eviction maintenance suppresses it |
//! | [`declined_split_keeps_preprocessing_repair`] | contraction and its queued work survive a later creation decline |
//! | [`bulk_inner_boundaries_capture_population`] | creation counts and coherent non-ready inner boundaries |
//! | [`retired_slots_can_refuse_admitted_creation`] | physical retirement can refuse below the live hard ceiling |
//! | [`admission_diagnostics_saturate_without_changing_decisions`] | exhausted count marks lost precision, not admission policy |

use crate::config::{AddressableCapacity, CheckedConfig, CreationDepth, NodeBudget, PolicyLimit, SplitThreshold};
use crate::gnode::GNode;
use crate::graph::{AdmissionDiagnostics, CommitState, GvGraph};

/// Keep admission-specific fixtures at their transient population so their
/// creation predicates can be inspected independently of completion.
pub(super) fn admission_only<R>(f: impl FnOnce() -> R) -> R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            crate::graph::PAUSE_CHECKED_MAINTENANCE.with(|paused| paused.set(self.0));
        }
    }
    let previous = crate::graph::PAUSE_CHECKED_MAINTENANCE.with(|paused| paused.replace(true));
    let _restore = Restore(previous);
    f()
}

pub(super) fn checked_nested_graph() -> GvGraph<u64, u64, 4> {
    let capacity = AddressableCapacity::for_graph::<u64, u64>();
    let hard = NodeBudget::explicit(5, capacity).expect("valid hard ceiling").budget();
    let checked = CheckedConfig::<u64, u64, 4>::new(
        SplitThreshold::new(1).expect("positive threshold"),
        CreationDepth::new(4),
        Some(hard),
        None,
    )
    .expect("checked configuration");
    let mut graph = GvGraph::new_with_checked_limits(checked);
    graph.observe(3, 10);
    graph.observe(3, 10);
    assert_eq!(graph.gnodes.count(), 5, "fixture needs a nested split");
    graph
}

fn evict_nested_child_then_repair(graph: &mut GvGraph<u64, u64, 4>, maintenance: bool) -> usize {
    let root = graph.g_root();
    let parent = graph.gnodes.get(root.index()).left.expect("left child");
    let child = graph.gnodes.get(parent.index()).left.expect("nested child");
    let entry = graph.gnodes.get(child.index()).entry.expect("nested entry");
    graph.with_test_mutation(|scope| {
        crate::evict::evict_tip(scope, entry);
        assert_eq!(scope.gnodes.count(), 4, "eviction leaves one physical place");
        let parent_entry = scope.gnodes.get(parent.index()).entry.expect("semi-internal entry");
        scope.gnodes.get_mut(parent.index()).set_own_value(1000);
        crate::gtree::recompute_g_sums(&mut scope.gnodes, parent).expect("represented parent sum");
        scope.vnodes.get_mut(parent_entry.index()).set_intensity_center_for_test(1000);
        crate::vtree::update_parent_cached_intensity(&mut scope.vnodes, parent_entry, 1000);
        crate::vtree::propagate_v_sums(&mut scope.vnodes, parent_entry);
        scope.violations = crate::rebalance::find_violated_nodes(&scope.vnodes);
        assert!(
            scope.violations.contains(&parent_entry),
            "fixture must queue semi-internal repair"
        );
        let admission = scope.creation_admission(maintenance);
        let graph = &mut *scope.graph;
        let new_gnodes = crate::rebalance::rebalance_with_admission(
            &mut graph.vnodes,
            &mut graph.gnodes,
            &mut graph.violations,
            graph.live_depth_evict,
            4,
            true,
            crate::rebalance::RepairContext::new(admission, &mut graph.admission_diagnostics, &mut graph.node_count),
        )
        .expect("repair succeeds")
        .into_new_gnodes();
        graph.handle_legacy_promotes(&new_gnodes);
        #[cfg(feature = "dynamic-contour-tracking")]
        {
            let keys: Vec<_> = graph.plateaus.keys().copied().collect();
            for key in keys {
                graph.recompute_plateau(&key);
            }
        }
        assert!(scope.violations.is_empty(), "the drain completes its queued repair");
        scope.complete();
        new_gnodes.len()
    })
}

#[test]
fn repair_dispatch_obeys_creation_admission() {
    admission_only(|| {
        let mut normal = checked_nested_graph();
        assert_eq!(
            evict_nested_child_then_repair(&mut normal, false),
            1,
            "normal repair restores the missing child"
        );
        assert_eq!(normal.node_count(), 5);
        assert_eq!(normal.structural_mutation_counts().restorations, 1);
        assert_eq!(normal.commit_state, CommitState::Ready);
        crate::invariants::assert_invariants(&normal);

        let mut maintenance = checked_nested_graph();
        assert_eq!(
            evict_nested_child_then_repair(&mut maintenance, true),
            0,
            "maintenance uses skip promotion"
        );
        assert_eq!(maintenance.node_count(), 4);
        assert_eq!(maintenance.admission_diagnostics.maintenance_suppressions, 1);
        assert_eq!(maintenance.commit_state, CommitState::Ready);
        crate::invariants::assert_invariants(&maintenance);
    });
}

pub(super) fn leave_nested_child_missing(
    graph: &mut GvGraph<u64, u64, 4>,
) -> (crate::handle::GSlotPointer, crate::handle::VSlotPointer) {
    let root = graph.g_root();
    let parent = graph.gnodes.get(root.index()).left.expect("left child");
    let child = graph.gnodes.get(parent.index()).left.expect("nested child");
    let entry = graph.gnodes.get(child.index()).entry.expect("nested entry");
    graph.with_test_mutation(|scope| {
        crate::evict::evict_tip(scope, entry);
        scope.complete();
    });
    let parent_entry = graph.gnodes.get(parent.index()).entry.expect("semi-internal entry");
    assert_eq!(graph.gnodes.count(), 4, "fixture leaves one available live slot");
    (parent, parent_entry)
}

#[test]
fn public_drains_keep_checked_repair_context() {
    admission_only(|| {
        let mut observation = checked_nested_graph();
        leave_nested_child_missing(&mut observation);
        observation.observe(3, 1000);
        assert_eq!(observation.gnodes.count(), 5, "observation restores the missing child");
        assert_eq!(
            observation.node_count(),
            5,
            "observation credits the restoration at allocation"
        );
        assert_eq!(observation.structural_mutation_counts().restorations, 1);
        assert_eq!(observation.commit_state, CommitState::Ready);
        crate::invariants::assert_invariants(&observation);

        let mut maintenance = checked_nested_graph();
        let (parent, parent_entry) = leave_nested_child_missing(&mut maintenance);
        maintenance.gnodes.get_mut(parent.index()).set_own_value(1000);
        crate::gtree::recompute_g_sums(&mut maintenance.gnodes, parent).expect("represented parent sum");
        maintenance
            .vnodes
            .get_mut(parent_entry.index())
            .set_intensity_center_for_test(1000);
        crate::vtree::update_parent_cached_intensity(&mut maintenance.vnodes, parent_entry, 1000);
        crate::vtree::propagate_v_sums(&mut maintenance.vnodes, parent_entry);
        maintenance.violations = crate::rebalance::find_violated_nodes(&maintenance.vnodes);
        assert!(
            maintenance.violations.contains(&parent_entry),
            "maintenance fixture needs queued repair"
        );
        maintenance.live_depth_evict = u32::MAX;
        assert_eq!(maintenance.check_evictions(), 0, "the queued repair needs no eviction");
        assert_eq!(maintenance.gnodes.count(), 4, "maintenance skips the missing child");
        assert_eq!(maintenance.admission_diagnostics.maintenance_suppressions, 1);
        assert_eq!(maintenance.commit_state, CommitState::Ready);
        crate::invariants::assert_invariants(&maintenance);
    });
}

#[test]
fn declined_split_keeps_preprocessing_repair() {
    admission_only(|| {
        let capacity = AddressableCapacity::for_graph::<u64, u64>();
        let hard = NodeBudget::explicit(5, capacity).expect("valid hard ceiling").budget();
        let checked = CheckedConfig::<u64, u64, 4>::new(
            SplitThreshold::new(1).expect("positive threshold"),
            CreationDepth::new(4),
            Some(hard),
            None,
        )
        .expect("checked configuration");
        let mut graph = GvGraph::new_with_checked_limits(checked);
        graph.observe(3, 10);
        let root = graph.g_root();
        let left = graph.gnodes.get(root.index()).left.expect("left child");
        let left_entry = graph.gnodes.get(left.index()).entry.expect("left entry");
        graph.gnodes.get_mut(left.index()).set_own_value(8);
        crate::gtree::recompute_g_sums(&mut graph.gnodes, left).expect("represented sum");
        graph.vnodes.get_mut(left_entry.index()).set_intensity_center_for_test(8);
        crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, left_entry, 8);
        crate::vtree::propagate_v_sums(&mut graph.vnodes, left_entry);
        graph.with_test_mutation(|scope| {
            crate::split::attempt_split(scope, left);
            assert_eq!(scope.violations, []);
            scope.complete();
        });
        assert_eq!(graph.gnodes.count(), 5);
        let right = graph.gnodes.get(root.index()).right.expect("right child");
        let right_entry = graph.gnodes.get(right.index()).entry.expect("right entry");
        graph.gnodes.get_mut(right.index()).set_own_value(1000);
        crate::gtree::recompute_g_sums(&mut graph.gnodes, right).expect("represented sum");
        graph.vnodes.get_mut(right_entry.index()).set_intensity_center_for_test(1000);
        crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, right_entry, 1000);
        crate::vtree::propagate_v_sums(&mut graph.vnodes, right_entry);
        #[cfg(feature = "dynamic-contour-tracking")]
        {
            let keys: Vec<_> = graph.plateaus.keys().copied().collect();
            for key in keys {
                graph.recompute_plateau(&key);
            }
        }
        let parent = graph.vnodes.get(right_entry.index()).parent.expect("right V parent");
        let crate::vnode::VKind::Structural { children, .. } = &graph.vnodes.get(parent.index()).kind else {
            panic!("right parent must be structural");
        };
        assert_eq!(children.len(), 3, "fixture must enter preprocessing");
        let before_v = graph.vnodes.count();
        graph.with_test_mutation(|scope| {
            crate::split::attempt_split(scope, right);
            assert_eq!(scope.vnodes.count(), before_v + 1, "contraction creates its merged V node");
            assert_eq!(scope.gnodes.count(), 5, "admission declines both G children");
            assert_eq!(scope.admission_diagnostics.split_budget_refusals, 1);
            assert_ne!(scope.violations, [], "contraction must leave queued repair work");
            let admission = scope.creation_admission(false);
            let graph = &mut *scope.graph;
            let new_gnodes = crate::rebalance::rebalance_with_admission(
                &mut graph.vnodes,
                &mut graph.gnodes,
                &mut graph.violations,
                graph.live_depth_evict,
                4,
                true,
                crate::rebalance::RepairContext::new(admission, &mut graph.admission_diagnostics, &mut graph.node_count),
            )
            .expect("repair succeeds")
            .into_new_gnodes();
            graph.handle_legacy_promotes(&new_gnodes);
            assert!(scope.violations.is_empty(), "preprocessing consequences were repaired");
            scope.complete();
        });
        assert_eq!(graph.gnodes.count(), 5, "the ceiling declines two more children");
        assert_eq!(graph.admission_diagnostics.split_budget_refusals, 1);
        assert_eq!(graph.commit_state, CommitState::Ready);
        crate::invariants::assert_invariants(&graph);
    });
}

#[test]
fn bulk_inner_boundaries_capture_population() {
    struct Probe {
        phase: u8,
        snapshots: std::rc::Rc<std::cell::RefCell<Vec<crate::graph_extract::BulkItemSnapshot>>>,
    }
    impl Iterator for Probe {
        type Item = (u64, u64);

        fn next(&mut self) -> Option<Self::Item> {
            if self.phase > 0 {
                let snapshot = crate::graph_extract::BULK_ITEM_SNAPSHOT
                    .with(|capture| capture.take().expect("previous inner item snapshot"));
                self.snapshots.borrow_mut().push(snapshot);
            }
            self.phase += 1;
            match self.phase {
                1 => Some((3, 10)),
                2 => Some((3, 0)),
                _ => None,
            }
        }
    }

    let capacity = AddressableCapacity::for_graph::<u64, u64>();
    let hard = NodeBudget::explicit(7, capacity).expect("valid hard ceiling").budget();
    let checked = CheckedConfig::<u64, u64, 4>::new(
        SplitThreshold::new(1).expect("positive threshold"),
        CreationDepth::new(4),
        Some(hard),
        None,
    )
    .expect("checked configuration");
    let mut graph = GvGraph::new_with_checked_limits(checked);
    let snapshots = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    crate::graph_extract::BULK_ITEM_SNAPSHOT.with(|capture| capture.set(None));
    crate::graph_extract::BULK_CREATION_COUNTS.with(|counts| counts.borrow_mut().clear());
    crate::graph_extract::CAPTURE_BULK_ITEM.with(|capture| capture.set(true));
    graph.extend(Probe {
        phase: 0,
        snapshots: snapshots.clone(),
    });
    crate::graph_extract::CAPTURE_BULK_ITEM.with(|capture| capture.set(false));

    let creations = crate::graph_extract::BULK_CREATION_COUNTS.with(|counts| std::mem::take(&mut *counts.borrow_mut()));
    assert_eq!(creations, [2, 3], "each created child is checked against the live ceiling");
    let snapshots = snapshots.borrow();
    assert_eq!(snapshots.len(), 2);
    for snapshot in snapshots.iter() {
        assert_eq!(snapshot.state, CommitState::Interrupted, "the outer bulk scope is still open");
        assert!(snapshot.folds_coherent);
        assert!(snapshot.queue_empty);
        assert_eq!(snapshot.hard_ceiling, Some(7));
        assert_eq!(snapshot.operating_target, Some(3));
        assert!(
            snapshot.live_count <= 3,
            "each completed inner item is at the operating target"
        );
    }
    assert_eq!(graph.commit_state, CommitState::Ready);
    crate::invariants::assert_invariants(&graph);
}

#[test]
fn retired_slots_can_refuse_admitted_creation() {
    admission_only(|| {
        let capacity = AddressableCapacity::for_graph::<u64, u64>();
        let hard = NodeBudget::explicit(5, capacity).expect("valid hard ceiling").budget();
        let checked = CheckedConfig::<u64, u64, 4>::new(
            SplitThreshold::new(1).expect("positive threshold"),
            CreationDepth::new(4),
            Some(hard),
            None,
        )
        .expect("checked configuration");
        let mut graph = GvGraph::new_with_checked_limits(checked);
        graph.observe(3, 10);
        let root = graph.g_root();
        let left = graph.gnodes.get(root.index()).left.expect("left child");
        let left_entry = graph.gnodes.get(left.index()).entry.expect("left entry");
        graph.gnodes.set_generation_for_test(left.index(), u32::MAX);
        graph.with_test_mutation(|scope| {
            crate::evict::evict_tip(scope, left_entry);
            let admission = scope.creation_admission(true);
            let graph = &mut *scope.graph;
            let new_gnodes = crate::rebalance::rebalance_with_admission(
                &mut graph.vnodes,
                &mut graph.gnodes,
                &mut graph.violations,
                graph.live_depth_evict,
                4,
                true,
                crate::rebalance::RepairContext::new(admission, &mut graph.admission_diagnostics, &mut graph.node_count),
            )
            .expect("repair succeeds")
            .into_new_gnodes();
            graph.handle_legacy_promotes(&new_gnodes);
            assert!(scope.violations.is_empty(), "retirement repair finishes");
            scope.complete();
        });
        assert_eq!(graph.gnodes.count(), 2);
        assert_eq!(graph.gnodes.slot_len(), 3);
        assert!(!graph.gnodes.is_occupied(left.index()), "the public slot retired");
        graph.gnodes.limit_new_slots_for_test(3);

        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.observe(12, 10)))
            .expect_err("admitted growth still needs a fresh physical slot");
        let message = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .expect("declared string payload");
        assert_eq!(message, "graph allocation refused: slot index exhausted");
        assert_eq!(graph.commit_state, CommitState::Interrupted);
        assert_eq!(graph.gnodes.count(), 2);
        assert_eq!(graph.admission_diagnostics.split_budget_refusals, 0);
    });
}

#[test]
fn split_admits_both_children_together() {
    admission_only(|| {
        let capacity = AddressableCapacity::for_graph::<u64, u64>();
        let hard = NodeBudget::explicit(4, capacity).expect("valid hard ceiling").budget();
        let checked = CheckedConfig::<u64, u64, 8>::new(
            SplitThreshold::new(1).expect("positive threshold"),
            CreationDepth::new(3),
            Some(hard),
            Some(PolicyLimit::new(1).expect("valid policy")),
        )
        .expect("checked configuration");
        let mut graph = GvGraph::new_with_checked_limits(checked);

        graph.observe(42, 2);
        assert_eq!(graph.gnodes.count(), 3, "the first bisection creates both children");
        assert_eq!(graph.structural_mutation_counts().splits, 2);
        assert_eq!(graph.admission_diagnostics.split_budget_refusals, 0);
        assert!(!graph.admits_g_growth(2), "a read-only probe sees the ceiling");
        assert_eq!(
            graph.admission_diagnostics.split_budget_refusals, 0,
            "a probe is not a decision"
        );
        graph.observe(42, 2);
        assert_eq!(graph.gnodes.count(), 3, "one free slot cannot admit a bisection");
        assert_eq!(graph.admission_diagnostics.split_budget_refusals, 1);
        assert_eq!(
            graph.structural_mutation_counts().splits,
            2,
            "declined creation adds no child count"
        );
        assert_eq!(graph.commit_state, CommitState::Ready);
        crate::invariants::assert_invariants(&graph);
    });
}

#[test]
fn bootstrap_refuses_two_children_with_one_slot_left() {
    admission_only(|| {
        let capacity = AddressableCapacity::for_graph::<u64, u64>();
        let hard = NodeBudget::explicit(3, capacity).expect("valid hard ceiling").budget();
        let checked = CheckedConfig::<u64, u64, 8>::new(
            SplitThreshold::new(1).expect("positive threshold"),
            CreationDepth::new(3),
            Some(hard),
            None,
        )
        .expect("checked configuration");
        let mut graph = GvGraph::new_with_checked_limits(checked);
        graph.gnodes.try_alloc(GNode::root(0)).expect("fixture orphan");
        graph.node_count = graph.gnodes.count();
        graph.observe(42, 2);
        assert_eq!(graph.gnodes.count(), 2, "bootstrap must admit both children together");
        assert_eq!(graph.structural_mutation_counts().splits, 0);
        assert_eq!(graph.admission_diagnostics.split_budget_refusals, 1);
    });
}

#[test]
fn creation_controller_decline_is_not_budget_refusal() {
    admission_only(|| {
        let capacity = AddressableCapacity::for_graph::<u64, u64>();
        let hard = NodeBudget::explicit(5, capacity).expect("valid hard ceiling").budget();
        let checked = CheckedConfig::<u64, u64, 8>::new(
            SplitThreshold::new(1).expect("positive threshold"),
            CreationDepth::new(4),
            Some(hard),
            None,
        )
        .expect("checked configuration");
        let mut graph = GvGraph::new_with_checked_limits(checked);
        graph.observe(42, 2);
        assert_eq!(graph.gnodes.count(), 3, "fixture needs a bootstrap split");
        graph.live_depth_create = 0;
        graph.observe(42, 2);
        assert_eq!(graph.gnodes.count(), 3, "the controller declines refinement");
        assert_eq!(
            graph.admission_diagnostics.split_policy_declines, 1,
            "a depth decline is recorded apart from budget admission"
        );
        assert_eq!(graph.admission_diagnostics.split_budget_refusals, 0);
        assert_eq!(graph.commit_state, CommitState::Ready);
        crate::invariants::assert_invariants(&graph);
    });
}

#[test]
fn restoration_reads_occupied_count_before_later_credit() {
    admission_only(|| {
        let capacity = AddressableCapacity::for_graph::<u64, u64>();
        let hard = NodeBudget::explicit(5, capacity).expect("valid hard ceiling").budget();
        let checked = CheckedConfig::<u64, u64, 8>::new(
            SplitThreshold::new(1).expect("positive threshold"),
            CreationDepth::new(3),
            Some(hard),
            None,
        )
        .expect("checked configuration");
        let mut graph = GvGraph::new_with_checked_limits(checked);
        graph.observe(42, 2);
        let root = graph.g_root();
        let left = graph.gnodes.get(root.index()).left.expect("left child");
        let candidate = graph.gnodes.get(left.index()).entry.expect("non-root entry");
        assert!(crate::vtree::v_depth(&graph.vnodes, candidate) > 0);
        assert!(
            graph.creation_admission(false).permits_restoration(
                &graph.gnodes,
                &graph.vnodes,
                candidate,
                0,
                &mut graph.admission_diagnostics
            ),
            "three live nodes leave room for a restoration"
        );

        graph.gnodes.try_alloc(GNode::root(0)).expect("first uncredited creation");
        graph.gnodes.try_alloc(GNode::root(0)).expect("second uncredited creation");
        assert_eq!(graph.node_count(), 3, "the delayed graph credit is deliberately stale");
        assert_eq!(graph.gnodes.count(), 5);
        assert!(
            !graph.creation_admission(false).permits_restoration(
                &graph.gnodes,
                &graph.vnodes,
                candidate,
                0,
                &mut graph.admission_diagnostics
            ),
            "the occupied arena count must decline the next restoration"
        );
        assert!(
            !graph.creation_admission(true).permits_restoration(
                &graph.gnodes,
                &graph.vnodes,
                candidate,
                0,
                &mut graph.admission_diagnostics
            ),
            "maintenance suppresses restoration independently of the ceiling"
        );
        assert_eq!(graph.admission_diagnostics.restoration_budget_refusals, 1);
        assert_eq!(graph.admission_diagnostics.maintenance_suppressions, 1);
    });
}

#[test]
fn admitted_allocation_refusal_is_not_budget_refusal() {
    let capacity = AddressableCapacity::for_graph::<u64, u64>();
    let hard = NodeBudget::explicit(3, capacity).expect("valid hard ceiling").budget();
    let checked = CheckedConfig::<u64, u64, 8>::new(
        SplitThreshold::new(1).expect("positive threshold"),
        CreationDepth::new(3),
        Some(hard),
        None,
    )
    .expect("checked configuration");
    let mut graph = GvGraph::new_with_checked_limits(checked);
    graph.gnodes.limit_new_slots_for_test(1);

    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.observe(42, 2)))
        .expect_err("the admitted child needs a physical slot");
    let message = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .expect("declared string payload");
    assert_eq!(message, "graph allocation refused: slot index exhausted");
    assert_eq!(graph.commit_state, CommitState::Interrupted);
    assert_eq!(graph.gnodes.count(), 1);
    assert_eq!(graph.admission_diagnostics.split_budget_refusals, 0);
}

#[test]
fn partial_split_keeps_population_current() {
    let capacity = AddressableCapacity::for_graph::<u64, u64>();
    let hard = NodeBudget::explicit(3, capacity).expect("valid hard ceiling").budget();
    let checked = CheckedConfig::<u64, u64, 8>::new(
        SplitThreshold::new(1).expect("positive threshold"),
        CreationDepth::new(3),
        Some(hard),
        None,
    )
    .expect("checked configuration");
    let mut graph = GvGraph::new_with_checked_limits(checked);
    graph.gnodes.limit_new_slots_for_test(2);

    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.observe(42, 2)))
        .expect_err("the second child has no physical slot");
    let message = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .expect("declared string payload");
    assert_eq!(message, "graph allocation refused: slot index exhausted");
    assert_eq!(graph.commit_state, CommitState::Interrupted);
    assert_eq!(graph.gnodes.count(), 2);
    assert_eq!(graph.node_count(), 2, "the first child is credited at its allocation");
    assert_eq!(graph.admission_diagnostics.split_budget_refusals, 0);
}

#[test]
fn admission_diagnostics_saturate_without_changing_decisions() {
    let mut diagnostics = AdmissionDiagnostics {
        split_budget_refusals: u64::MAX,
        ..AdmissionDiagnostics::default()
    };
    diagnostics.split_refused();
    assert_eq!(diagnostics.split_budget_refusals, u64::MAX);
    assert!(diagnostics.count_saturated, "an exhausted count loses exactness visibly");
}
