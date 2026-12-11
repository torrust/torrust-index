// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Current-terminal maintenance through the private checked route.
//!
//! # Test index
//!
//! | Test | Focus |
//! | --- | --- |
//! | [`maintenance_reconsiders_new_terminal_parent`] | each removal selects again from current V priority |
//! | [`maintenance_suppresses_restoration_during_real_removal`] | a public batch removes a tip and its repair creates no G node |
//! | [`bulk_items_finish_maintenance_without_publishing_outer_ready`] | inner boundaries after restoration and contraction |
//! | [`observation_maintenance_deposit_refusal_keeps_interrupted_state`] | an armed observation retains the declared refusal |
//! | [`decay_paths_finish_checked_maintenance`] | both decay paths contract a transient checked population |
//! | [`unchecked_target_does_not_evict`] | checked configuration without either limit has no maintenance target |
//! | [`missing_terminal_refuses_before_write`] | corrupt live population cannot masquerade as completed maintenance |
//! | [`pending_queue_drains_at_target_without_removal`] | required repair completes even with no selected tip |
//! | [`prospective_policy_contraction_uses_old_ceiling_until_publication`] | prospective target drains under committed limits |
//! | [`observation_maintenance_shares_its_count_frame`] | pending observation stages remain visible in maintenance |

use crate::config::{AddressableCapacity, CheckedConfig, CreationDepth, LimitRequest, NodeBudget, PolicyLimit, SplitThreshold};
use crate::graph::{CommitState, GvGraph};

#[test]
fn maintenance_reconsiders_new_terminal_parent() {
    let mut graph: GvGraph<u64, u64, 4> = super::admission::admission_only(super::admission::checked_nested_graph);
    let root = graph.g_root();
    let parent = graph.gnodes.get(root.index()).left.expect("left parent");
    let parent_entry = graph.gnodes.get(parent.index()).entry.expect("parent entry");
    assert!(!graph.gnodes.get(parent.index()).is_terminal(), "fixture parent has children");
    let mut selected = Vec::new();
    for (step, target) in [4, 3, 2].into_iter().enumerate() {
        let mut ranked: Vec<_> = graph
            .gnodes
            .iter_occupied()
            .filter_map(|(_, node)| {
                let entry = node.entry?;
                (entry != graph.gnodes.get(root.index()).entry? && node.is_terminal()).then(|| {
                    (
                        entry,
                        crate::vtree::v_depth_uncached(&graph.vnodes, entry),
                        node.lo,
                        node.depth,
                    )
                })
            })
            .collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.2.cmp(&b.2)).then_with(|| a.3.cmp(&b.3)));
        if step == 0 {
            assert!(ranked.len() >= 2);
            assert_eq!(ranked[0].1, ranked[1].1, "fixture must exercise the cell-start tie");
        }
        crate::graph_budget::MAINTENANCE_SELECTIONS.with(|selections| selections.borrow_mut().clear());
        graph.with_test_mutation(|scope| {
            assert_eq!(scope.try_maintain_to(target, false).expect("one removal and repair"), 1);
            scope.complete();
        });
        let selections =
            crate::graph_budget::MAINTENANCE_SELECTIONS.with(|selections| std::mem::take(&mut *selections.borrow_mut()));
        assert_eq!(
            selections,
            [(target + 1, ranked[0].0)],
            "current V priority at target {target}"
        );
        selected.push(selections[0].1);
        assert_eq!(graph.gnodes.count(), target);
        assert_eq!(graph.commit_state, CommitState::Ready);
    }
    assert!(
        selected.contains(&parent_entry),
        "newly terminal parent must enter current selection"
    );
    assert_eq!(graph.gnodes.count(), 2);
    assert_eq!(graph.commit_state, CommitState::Ready);
    crate::invariants::assert_invariants(&graph);
}

#[test]
fn maintenance_suppresses_restoration_during_real_removal() {
    let mut graph: GvGraph<u64, u64, 4> = super::admission::admission_only(super::admission::checked_nested_graph);
    let root = graph.g_root();
    let parent = graph.gnodes.get(root.index()).left.expect("left parent");
    let parent_entry = graph.gnodes.get(parent.index()).entry.expect("left entry");
    graph.gnodes.get_mut(parent.index()).set_own_value(1000);
    crate::gtree::recompute_g_sums(&mut graph.gnodes, parent).expect("represented sum");
    graph.vnodes.get_mut(parent_entry.index()).set_intensity_center_for_test(1000);
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, parent_entry, 1000);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, parent_entry);
    graph.violations = crate::rebalance::find_violated_nodes(&graph.vnodes);
    let before = graph.structural_mutation_counts();

    assert_eq!(graph.check_evictions(), 3, "maintenance removes to target two");
    assert_eq!(graph.gnodes.count(), 2);
    assert_eq!(
        graph.structural_mutation_counts().restorations,
        before.restorations,
        "trailing repair must not restore during maintenance"
    );
    assert!(
        graph.admission_diagnostics.maintenance_suppressions > 0,
        "fixture must offer restoration"
    );
    assert_eq!(graph.commit_state, CommitState::Ready);
    crate::invariants::assert_invariants(&graph);
}

#[test]
fn bulk_items_finish_maintenance_without_publishing_outer_ready() {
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
                1 => Some((3, 1000)),
                2 => Some((12, 1000)),
                _ => None,
            }
        }
    }

    let capacity = AddressableCapacity::for_graph::<u64, u64>();
    let hard = NodeBudget::explicit(11, capacity).expect("valid ceiling").budget();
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
    assert_eq!(graph.gnodes.count(), 5, "fixture reaches the operating target");
    let root = graph.g_root();
    let parent = graph.gnodes.get(root.index()).left.expect("left parent");
    let child = graph.gnodes.get(parent.index()).left.expect("nested child");
    let entry = graph.gnodes.get(child.index()).entry.expect("nested entry");
    graph.with_test_mutation(|scope| {
        crate::evict::evict_tip(scope, entry);
        scope.complete();
    });
    assert_eq!(graph.gnodes.count(), 4, "fixture exposes a restoration opportunity");

    let snapshots = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let before_restorations = graph.structural_mutation_counts().restorations;
    crate::graph_extract::BULK_ITEM_SNAPSHOT.with(|capture| capture.set(None));
    crate::graph_extract::CAPTURE_BULK_ITEM.with(|capture| capture.set(true));
    graph.extend(Probe {
        phase: 0,
        snapshots: snapshots.clone(),
    });
    crate::graph_extract::CAPTURE_BULK_ITEM.with(|capture| capture.set(false));

    let snapshots = snapshots.borrow();
    assert_eq!(snapshots.len(), 2);
    for snapshot in snapshots.iter() {
        assert_eq!(snapshot.state, CommitState::Interrupted, "outer bulk scope remains open");
        assert!(snapshot.queue_empty, "inner repair must finish");
        assert!(snapshot.folds_coherent, "inner folds must finish");
        assert!(snapshot.live_count <= 5, "inner boundary must meet the operating target");
    }
    assert!(
        graph.structural_mutation_counts().restorations > before_restorations,
        "fixture must restore outside maintenance"
    );
    assert_eq!(graph.commit_state, CommitState::Ready);
    crate::invariants::assert_invariants(&graph);
}

#[test]
fn observation_maintenance_deposit_refusal_keeps_interrupted_state() {
    use crate::tests::traits::SparseExact;
    let mut graph: GvGraph<u64, SparseExact, 8> = GvGraph::new(crate::Config {
        split_threshold: SparseExact(2),
        depth_create: 3,
        depth_evict: 6,
        budget: None,
        alpha_relax: 0.75,
        bounded_eviction: true,
    });
    graph.observe(42, SparseExact(3));
    graph.config.split_threshold = SparseExact(11);
    graph.observe(200, SparseExact(1));
    graph.observe(42, SparseExact(3));
    let root = graph.g_root();
    let left = graph.gnodes.get(root.index()).left.expect("left child");
    let left_entry = graph.gnodes.get(left.index()).entry.expect("left entry");
    assert_eq!(crate::evict::current_terminal(&graph), Some(left_entry));
    let capacity = AddressableCapacity::for_graph::<u64, SparseExact>();
    let hard = NodeBudget::explicit(5, capacity).expect("valid ceiling").budget();
    let checked = CheckedConfig::<u64, SparseExact, 8>::new(
        SplitThreshold::new(SparseExact(11)).expect("positive threshold"),
        CreationDepth::new(3),
        Some(hard),
        None,
    )
    .expect("checked configuration");
    let (_, _, limits) = checked.into_parts();
    graph.committed_limits = Some(std::sync::Arc::new(limits));

    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.observe(200, SparseExact(0))));
    let payload = outcome.expect_err("maintenance deposit must refuse");
    let message = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .expect("declared string payload");
    assert_eq!(message, "graph repair refused: absorption deposit is not representable");
    assert_eq!(graph.commit_state, CommitState::Interrupted);
    assert!(
        graph.gnodes.is_occupied(left.index()),
        "refused deposit must not remove its child"
    );
}

#[test]
fn decay_paths_finish_checked_maintenance() {
    for q in [0.0, 0.5] {
        let mut graph: GvGraph<u64, u64, 4> = super::admission::admission_only(super::admission::checked_nested_graph);
        assert_eq!(graph.gnodes.count(), 5, "fixture begins above target two");
        let before = graph.structural_mutation_counts().evictions;
        let root = graph.g_root();
        graph.decay(root, 0.5, q);
        assert_eq!(graph.gnodes.count(), 2, "decay completion must reach its target");
        assert_eq!(graph.structural_mutation_counts().evictions, before + 3);
        assert_eq!(graph.commit_state, CommitState::Ready);
        crate::invariants::assert_invariants(&graph);
    }
}

#[test]
fn unchecked_target_does_not_evict() {
    let checked = CheckedConfig::<u64, u64, 4>::new(
        SplitThreshold::new(1).expect("positive threshold"),
        CreationDepth::new(4),
        None,
        None,
    )
    .expect("checked configuration without limits");
    let mut graph = GvGraph::new_with_checked_limits(checked);
    graph.observe(3, 10);
    graph.observe(3, 10);
    assert_eq!(graph.gnodes.count(), 5);
    assert_eq!(graph.structural_mutation_counts().evictions, 0);
    assert_eq!(graph.commit_state, CommitState::Ready);
    crate::invariants::assert_invariants(&graph);
}

#[test]
fn missing_terminal_refuses_before_write() {
    let capacity = AddressableCapacity::for_graph::<u64, u64>();
    let hard = NodeBudget::explicit(3, capacity).expect("valid ceiling").budget();
    let checked = CheckedConfig::<u64, u64, 4>::new(
        SplitThreshold::new(1).expect("positive threshold"),
        CreationDepth::new(4),
        Some(hard),
        None,
    )
    .expect("checked configuration");
    let mut graph = GvGraph::new_with_checked_limits(checked);
    graph
        .gnodes
        .try_alloc(crate::gnode::GNode::root(0))
        .expect("unreachable fixture node");
    let before = graph.structural_mutation_counts();
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.check_evictions()));
    let payload = outcome.expect_err("missing terminal must refuse");
    let message = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .expect("declared string payload");
    assert_eq!(
        message,
        "graph repair refused: structural failure: no non-root terminal above maintenance target"
    );
    assert_eq!(
        graph.commit_state,
        CommitState::Ready,
        "selection refused before the first write"
    );
    assert_eq!(graph.structural_mutation_counts(), before);
    assert_eq!(graph.gnodes.count(), 2);
}

#[test]
fn pending_queue_drains_at_target_without_removal() {
    let mut graph = super::admission::admission_only(|| {
        let capacity = AddressableCapacity::for_graph::<u64, u64>();
        let hard = NodeBudget::explicit(9, capacity).expect("valid ceiling").budget();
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
        graph
    });
    let (parent, entry) = super::admission::leave_nested_child_missing(&mut graph);
    assert_eq!(graph.gnodes.count(), 4, "fixture meets the operating target");
    graph.gnodes.get_mut(parent.index()).set_own_value(1000);
    crate::gtree::recompute_g_sums(&mut graph.gnodes, parent).expect("represented sum");
    graph.vnodes.get_mut(entry.index()).set_intensity_center_for_test(1000);
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, entry, 1000);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, entry);
    graph.violations = crate::rebalance::find_violated_nodes(&graph.vnodes);
    assert!(!graph.violations.is_empty(), "fixture needs queued repair");
    let before = graph.structural_mutation_counts();

    assert_eq!(graph.check_evictions(), 0, "no tip removal is required");
    assert!(graph.violations.is_empty(), "pending repair still completes");
    assert_eq!(graph.structural_mutation_counts().evictions, before.evictions);
    assert_eq!(graph.structural_mutation_counts().restorations, before.restorations);
    assert!(graph.admission_diagnostics.maintenance_suppressions > 0);
    assert_eq!(graph.commit_state, CommitState::Ready);
    crate::invariants::assert_invariants(&graph);
}

#[test]
fn prospective_policy_contraction_uses_old_ceiling_until_publication() {
    let capacity = AddressableCapacity::for_graph::<u64, u64>();
    let hard = NodeBudget::explicit(11, capacity).expect("valid ceiling").budget();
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
    assert_eq!(graph.gnodes.count(), 5);
    let requested = PolicyLimit::new(2).expect("positive policy target");
    let transition = graph
        .committed_limits
        .as_ref()
        .expect("committed limits")
        .transition(LimitRequest::SetPolicy(Some(requested)))
        .expect("valid prospective pair");
    assert_eq!(transition.maintenance_target(), Some(2));
    let old_policy = graph.committed_limits.as_ref().expect("committed limits").policy();
    graph.with_test_mutation(|scope| {
        scope.try_maintain_to(2, true).expect("contraction completes");
        assert_eq!(scope.gnodes.count(), 2);
        assert_eq!(scope.commit_state, CommitState::Interrupted);
        assert_eq!(
            scope.committed_limits.as_ref().expect("old limits during drain").policy(),
            old_policy
        );
        let next = transition
            .publish(scope.gnodes.count())
            .expect("population meets prospective target");
        scope.committed_limits = Some(std::sync::Arc::new(next));
        scope.complete();
    });
    assert_eq!(
        graph.committed_limits.as_ref().expect("published limits").policy(),
        Some(requested)
    );
    assert_eq!(graph.commit_state, CommitState::Ready);
    crate::invariants::assert_invariants(&graph);
}

#[test]
fn observation_maintenance_shares_its_count_frame() {
    let capacity = AddressableCapacity::for_graph::<u64, f64>();
    let hard = NodeBudget::explicit(5, capacity).expect("valid ceiling").budget();
    let checked = CheckedConfig::<u64, f64, 4>::new(
        SplitThreshold::new(1.0).expect("positive threshold"),
        CreationDepth::new(4),
        Some(hard),
        None,
    )
    .expect("checked configuration");
    let mut graph = GvGraph::new_with_checked_limits(checked);
    crate::graph_budget::PENDING_DURING_CHECKED_MAINTENANCE.with(|pending| pending.set(None));
    graph.observe(3, 10.0);
    let during = crate::graph_budget::PENDING_DURING_CHECKED_MAINTENANCE
        .with(|pending| pending.get().expect("maintenance must see an active count frame"));
    assert!(during > 0, "prior observation stages remain visible during maintenance");
    assert_eq!(graph.gnodes.count(), 2);
    assert_eq!(graph.commit_state, CommitState::Ready);
    crate::invariants::assert_invariants(&graph);
}
