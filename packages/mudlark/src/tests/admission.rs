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
//! | [`observation_drains_keep_checked_repair_context`] | observation credits restoration at its allocation |
//! | [`declined_split_keeps_preprocessing_repair`] | the contraction's queued merge survives an admission decline and drains under the ceiling |
//! | [`bulk_inner_boundaries_capture_population`] | creation counts and coherent non-ready inner boundaries |
//! | [`retired_slots_can_refuse_admitted_creation`] | owning observation classifies physical retirement as allocation failure below the live hard ceiling |
//! | [`admission_diagnostics_saturate_without_changing_decisions`] | exhausted count marks lost precision, not admission policy |
//! | [`structural_counts_share_saturation_owner`] | split, eviction and restoration count loss marks the same flag |
//! | [`public_diagnostics_expose_saturated_split_count`] | owning observation publishes the shared saturation flag |

use crate::config::{AddressableCapacity, CheckedConfig, CreationDepth, NodeBudget, SplitThreshold};
use crate::gnode::GNode;
use crate::graph::{AdmissionDiagnostics, CommitState, GvGraph, StructuralMutationCounts};

pub(super) fn checked_nested_graph() -> GvGraph<u64, u64, 4> {
    let checked = CheckedConfig::<u64, u64, 4>::new(
        SplitThreshold::new(1).expect("positive threshold"),
        CreationDepth::new(4),
        None,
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
        let graph = &mut **scope;
        let new_gnodes = crate::rebalance::rebalance_with_admission(
            &mut graph.vnodes,
            &mut graph.gnodes,
            &mut graph.violations,
            0,
            4,
            true,
            crate::rebalance::RepairContext::new(admission, &mut graph.mutation_diagnostics.admission, &mut graph.node_count),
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
        scope.complete_borrowed();
        new_gnodes.len()
    })
}

#[test]
fn repair_dispatch_obeys_creation_admission() {
    {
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
        assert_eq!(maintenance.mutation_diagnostics.admission.maintenance_suppressions, 1);
        assert_eq!(maintenance.commit_state, CommitState::Ready);
        crate::invariants::assert_invariants(&maintenance);
    };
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
        scope.complete_borrowed();
    });
    let parent_entry = graph.gnodes.get(parent.index()).entry.expect("semi-internal entry");
    assert_eq!(graph.gnodes.count(), 4, "fixture leaves one available live slot");
    (parent, parent_entry)
}

#[test]
fn observation_drains_keep_checked_repair_context() {
    {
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
    };
}

#[test]
fn declined_split_keeps_preprocessing_repair() {
    {
        let checked = CheckedConfig::<u64, u64, 4>::new(
            SplitThreshold::new(1).expect("positive threshold"),
            CreationDepth::new(4),
            None,
            None,
        )
        .expect("checked configuration");
        let mut graph = GvGraph::new_with_checked_limits(checked);
        graph.observe(3, 10);
        let root = graph.g_root();
        let left = graph.gnodes.get(root.index()).left.expect("left child");
        set_decline_fixture_value(&mut graph, left, 8);
        graph.with_test_mutation(|scope| {
            crate::split::attempt_split(scope, left);
            assert_eq!(scope.violations, []);
            scope.complete_borrowed();
        });
        assert_eq!(graph.gnodes.count(), 5);
        let first = graph.gnodes.get(left.index()).left.expect("left first child");
        set_decline_fixture_value(&mut graph, first, 5);
        let right = graph.gnodes.get(root.index()).right.expect("right child");
        let right_entry = set_decline_fixture_value(&mut graph, right, 9);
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
        assert_eq!(
            crate::rebalance::find_violated_nodes(&graph.vnodes),
            [],
            "the fixture must start without a hand-made violation"
        );
        let before_v = graph.vnodes.count();
        crate::tests::stage_limits(&mut graph, Some(5), None);
        graph.with_test_mutation(|scope| {
            crate::rebalance::with_queue_oracle(|| crate::split::attempt_split(scope, right));
            assert_eq!(scope.vnodes.count(), before_v + 1, "contraction creates its merged V node");
            assert_eq!(scope.gnodes.count(), 5, "admission declines both G children");
            assert_eq!(scope.mutation_diagnostics.admission.split_budget_refusals, 1);
            let parent = scope
                .vnodes
                .get(right_entry.index())
                .parent
                .expect("right entry remains linked");
            let crate::vnode::VKind::Structural { children, .. } = &scope.vnodes.get(parent.index()).kind else {
                panic!("contraction keeps a structural parent");
            };
            let merged = children
                .iter()
                .find_map(|(id, _)| (id != right_entry).then_some(id))
                .expect("contraction creates a merged sibling");
            assert!(
                crate::rebalance::is_violated(&scope.vnodes, merged),
                "contraction must create a merged-node violation"
            );
            assert_eq!(scope.violations, [merged], "contraction must queue its violated merged node");
            let events = crate::rebalance::queue_oracle_events();
            assert!(events.contains(&"split preprocessing"), "contraction route must be recorded");
            assert!(
                events.contains(&"split admission decline after preprocessing"),
                "admission decline must follow preprocessing"
            );
            let admission = scope.creation_admission(false);
            let graph = &mut **scope;
            let new_gnodes = crate::rebalance::rebalance_with_admission(
                &mut graph.vnodes,
                &mut graph.gnodes,
                &mut graph.violations,
                0,
                4,
                true,
                crate::rebalance::RepairContext::new(admission, &mut graph.mutation_diagnostics.admission, &mut graph.node_count),
            )
            .expect("repair succeeds")
            .into_new_gnodes();
            graph.handle_legacy_promotes(&new_gnodes);
            assert!(scope.violations.is_empty(), "preprocessing consequences were repaired");
            scope.complete_borrowed();
        });
        assert_eq!(graph.gnodes.count(), 5, "the ceiling declines two more children");
        assert_eq!(graph.mutation_diagnostics.admission.split_budget_refusals, 1);
        assert_eq!(graph.commit_state, CommitState::Ready);
        crate::tests::stage_limits(&mut graph, None, None);
        crate::invariants::assert_invariants(&graph);
    };
}

fn set_decline_fixture_value(
    graph: &mut GvGraph<u64, u64, 4>,
    gnode: crate::handle::GSlotPointer,
    value: u64,
) -> crate::handle::VSlotPointer {
    let entry = graph.gnodes.get(gnode.index()).entry.expect("terminal has an entry");
    graph.gnodes.get_mut(gnode.index()).set_own_value(value);
    crate::gtree::recompute_g_sums(&mut graph.gnodes, gnode).expect("represented sum");
    graph.vnodes.get_mut(entry.index()).set_intensity_center_for_test(value);
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, entry, value);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, entry);
    entry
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
    let mut owner = crate::GraphOwner::from_checked(checked);
    let snapshots = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    crate::graph_extract::BULK_ITEM_SNAPSHOT.with(|capture| capture.set(None));
    crate::graph_extract::BULK_CREATION_COUNTS.with(|counts| counts.borrow_mut().clear());
    crate::graph_extract::CAPTURE_BULK_ITEM.with(|capture| capture.set(true));
    owner
        .extend_observations(Probe {
            phase: 0,
            snapshots: snapshots.clone(),
        })
        .expect("bulk observations complete");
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
    let graph = owner.ready().expect("bulk completion publishes ready storage");
    assert_eq!(graph.commit_state, CommitState::Ready);
    crate::invariants::assert_invariants(graph);
}

#[test]
fn retired_slots_can_refuse_admitted_creation() {
    {
        let checked = CheckedConfig::<u64, u64, 4>::new(
            SplitThreshold::new(1).expect("positive threshold"),
            CreationDepth::new(4),
            None,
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
            let graph = &mut **scope;
            let new_gnodes = crate::rebalance::rebalance_with_admission(
                &mut graph.vnodes,
                &mut graph.gnodes,
                &mut graph.violations,
                0,
                4,
                true,
                crate::rebalance::RepairContext::new(admission, &mut graph.mutation_diagnostics.admission, &mut graph.node_count),
            )
            .expect("repair succeeds")
            .into_new_gnodes();
            graph.handle_legacy_promotes(&new_gnodes);
            assert!(scope.violations.is_empty(), "retirement repair finishes");
            scope.complete_borrowed();
        });
        assert_eq!(graph.gnodes.count(), 2);
        assert_eq!(graph.gnodes.slot_len(), 3);
        assert!(!graph.gnodes.is_occupied(left.index()), "the public slot retired");
        graph.gnodes.limit_new_slots_for_test(3);
        crate::tests::stage_limits(&mut graph, Some(5), None);

        assert_eq!(graph.mutation_diagnostics.admission.split_budget_refusals, 0);
        let mut owner = crate::GraphOwner::new(graph);
        assert_eq!(
            owner.observe(12, 10),
            Err(crate::OwnerMutationError::Interrupted(crate::RepairFailure::Allocation(
                "slot index exhausted"
            ))),
            "admitted physical slot exhaustion is an owning allocation failure"
        );
        assert_eq!(
            owner
                .scope_graph()
                .expect("interrupted owner retains live storage")
                .mutation_diagnostics
                .admission
                .split_budget_refusals,
            0,
            "allocation refusal must not increment the budget refusal counter"
        );
        assert!(
            owner.ready().is_none(),
            "a refused allocation after arming retains degraded storage"
        );
        assert!(owner.degraded().is_some());
    };
}

#[test]
fn split_admits_both_children_together() {
    {
        let checked = CheckedConfig::<u64, u64, 8>::new(
            SplitThreshold::new(1).expect("positive threshold"),
            CreationDepth::new(3),
            None,
            None,
        )
        .expect("checked configuration");
        let mut graph = GvGraph::new_with_checked_limits(checked);

        graph.observe(42, 2);
        assert_eq!(graph.gnodes.count(), 3, "the first bisection creates both children");
        crate::tests::stage_limits(&mut graph, Some(4), Some(1));
        assert_eq!(graph.structural_mutation_counts().splits, 2);
        assert_eq!(graph.mutation_diagnostics.admission.split_budget_refusals, 0);
        assert!(!graph.admits_g_growth(2), "a read-only probe sees the ceiling");
        assert_eq!(
            graph.mutation_diagnostics.admission.split_budget_refusals, 0,
            "a probe is not a decision"
        );
        let left = graph
            .gnodes
            .get(graph.g_root().index())
            .left
            .expect("first bisection has a left child");
        graph.gnodes.get_mut(left.index()).set_sum_center_for_test(2);
        graph.with_test_mutation(|scope| {
            crate::split::attempt_split(scope, left);
            scope.complete_borrowed();
        });
        assert_eq!(graph.gnodes.count(), 3, "one free slot cannot admit a bisection");
        assert_eq!(graph.mutation_diagnostics.admission.split_budget_refusals, 1);
        assert_eq!(
            graph.structural_mutation_counts().splits,
            2,
            "declined creation adds no child count"
        );
        assert_eq!(graph.commit_state, CommitState::Ready);
    };
}

#[test]
fn bootstrap_refuses_two_children_with_one_slot_left() {
    {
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
        let root = graph.g_root();
        graph.gnodes.get_mut(root.index()).set_sum_center_for_test(2);
        graph.with_test_mutation(|scope| {
            crate::split::attempt_split(scope, root.slot());
            scope.complete_borrowed();
        });
        assert_eq!(graph.gnodes.count(), 2, "bootstrap must admit both children together");
        assert_eq!(graph.structural_mutation_counts().splits, 0);
        assert_eq!(graph.mutation_diagnostics.admission.split_budget_refusals, 1);
    };
}

#[test]
fn creation_controller_decline_is_not_budget_refusal() {
    {
        let checked = CheckedConfig::<u64, u64, 8>::new(
            SplitThreshold::new(1).expect("positive threshold"),
            CreationDepth::new(4),
            None,
            None,
        )
        .expect("checked configuration");
        let mut graph = GvGraph::new_with_checked_limits(checked);
        graph.observe(42, 2);
        assert_eq!(graph.gnodes.count(), 3, "fixture needs a bootstrap split");
        crate::tests::stage_limits(&mut graph, Some(5), None);
        graph.live_depth_create = 0;
        let left = graph
            .gnodes
            .get(graph.g_root().index())
            .left
            .expect("first bisection has a left child");
        graph.gnodes.get_mut(left.index()).set_sum_center_for_test(2);
        graph.with_test_mutation(|scope| {
            crate::split::attempt_split(scope, left);
            scope.complete_borrowed();
        });
        assert_eq!(graph.gnodes.count(), 3, "the controller declines refinement");
        assert_eq!(
            graph.mutation_diagnostics.admission.split_policy_declines, 1,
            "a depth decline is recorded apart from budget admission"
        );
        assert_eq!(graph.mutation_diagnostics.admission.split_budget_refusals, 0);
        assert_eq!(graph.commit_state, CommitState::Ready);
    };
}

#[test]
fn restoration_reads_occupied_count_before_later_credit() {
    {
        let checked = CheckedConfig::<u64, u64, 8>::new(
            SplitThreshold::new(1).expect("positive threshold"),
            CreationDepth::new(3),
            None,
            None,
        )
        .expect("checked configuration");
        let mut graph = GvGraph::new_with_checked_limits(checked);
        graph.observe(42, 2);
        crate::tests::stage_limits(&mut graph, Some(5), None);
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
                &mut graph.mutation_diagnostics.admission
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
                &mut graph.mutation_diagnostics.admission
            ),
            "the occupied arena count must decline the next restoration"
        );
        assert!(
            !graph.creation_admission(true).permits_restoration(
                &graph.gnodes,
                &graph.vnodes,
                candidate,
                0,
                &mut graph.mutation_diagnostics.admission
            ),
            "maintenance suppresses restoration independently of the ceiling"
        );
        assert_eq!(graph.mutation_diagnostics.admission.restoration_budget_refusals, 1);
        assert_eq!(graph.mutation_diagnostics.admission.maintenance_suppressions, 1);
    };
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
    assert_eq!(graph.mutation_diagnostics.admission.split_budget_refusals, 0);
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
    assert_eq!(graph.mutation_diagnostics.admission.split_budget_refusals, 0);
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

#[test]
fn public_diagnostics_expose_saturated_split_count() {
    let checked = CheckedConfig::<u64, u64, 4>::new(
        SplitThreshold::new(1).expect("positive threshold"),
        CreationDepth::new(4),
        None,
        None,
    )
    .expect("checked configuration");
    let mut owner = crate::GraphOwner::from_checked(checked);
    owner
        .scope_graph()
        .expect("ready fixture")
        .mutation_diagnostics
        .structural
        .splits = u64::MAX;
    owner.observe(3, 10).expect("public observation refines the graph");
    let diagnostics = owner.ready_diagnostics().expect("ready diagnostic readout");
    assert_eq!(diagnostics.structural.splits, u64::MAX);
    assert!(
        diagnostics.count_saturated,
        "a lost split count is visible at the public boundary"
    );
}

#[test]
fn structural_counts_share_saturation_owner() {
    let mut diagnostics = AdmissionDiagnostics::default();
    let mut counts = StructuralMutationCounts {
        splits: u64::MAX - 2,
        ..StructuralMutationCounts::default()
    };
    counts.record_split(&mut diagnostics);
    assert_eq!(counts.splits, u64::MAX);
    assert!(
        !diagnostics.count_saturated,
        "representable terminal count loses no precision"
    );
    counts.record_split(&mut diagnostics);
    assert_eq!(counts.splits, u64::MAX);
    assert!(diagnostics.count_saturated, "split count loss is observable");

    let mut diagnostics = AdmissionDiagnostics::default();
    let mut counts = StructuralMutationCounts {
        evictions: u64::MAX,
        ..StructuralMutationCounts::default()
    };
    counts.record_eviction(&mut diagnostics);
    assert_eq!(counts.evictions, u64::MAX);
    assert!(diagnostics.count_saturated, "eviction count loss is observable");

    let mut diagnostics = AdmissionDiagnostics::default();
    let mut counts = StructuralMutationCounts {
        restorations: u64::MAX,
        ..StructuralMutationCounts::default()
    };
    counts.record_restoration(&mut diagnostics);
    assert_eq!(counts.restorations, u64::MAX);
    assert!(diagnostics.count_saturated, "restoration count loss is observable");
}
