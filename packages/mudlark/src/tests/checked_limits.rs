// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Publication of private checked runtime limits.
//!
//! # Test index
//!
//! | Test | Focus |
//! | --- | --- |
//! | [`contraction_precedes_hard_move`] | prospective policy target, old ceiling, and no removal on hard moves |
//! | [`policy_only_source_and_refusals`] | derived source, binding validation, and no-op publication |
//! | [`publication_interruptions_keep_the_respective_tuple`] | old tuple before assignment and new tuple after it |
//! | [`public_setter_interruptions_withhold_ready_storage`] | owning hard setter withholds readiness around metadata publication |
//! | [`later_deposit_refusal_keeps_old_limits_and_prior_removals`] | a post-write repair failure is not a validation rejection |
//! | [`public_later_deposit_refusal_is_interrupted`] | owning setter reports an armed arithmetic refusal with old limits |
//! | [`first_deposit_refusal_keeps_ready_graph_unchanged`] | a refusal before the first write leaves ready storage intact |
//! | [`policy_only_contraction_uses_old_derived_ceiling`] | maintenance reads the old derived ceiling until publication |
//! | [`checked_limit_traces_name_committed_inputs`] | setter and maintenance events carry the committed values and outcome |
//! | [`restoration_refusal_traces_committed_budget`] | a refused restoration emits the same committed budget fields as other admission decisions |
//! | [`observation_restoration_refusal_emits_budget_event`] | the observation drain reaches the restoration event with committed inputs |
//! | [`ready_checker_uses_committed_operating_target`] | ready occupancy is checked against the selected target |
//! | [`limited_observations_emit_no_info_budget_events`] | observations under a limit do not emit budget events at INFO |

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use tracing_subscriber::Layer;
use tracing_subscriber::layer::SubscriberExt;

use crate::config::{
    AddressableCapacity, BindingSource, CheckedConfig, ConfigError, CreationDepth, LimitRequest, LimitSource, NodeBudget,
    PolicyLimit, SplitThreshold,
};
use crate::graph::{CommitState, GvGraph};
use crate::graph_owner::{GraphOwner, OwnerMutationError};
use crate::rebalance::RepairFailure;
use crate::tests::traits::SparseExact;

type Graph = GvGraph<u64, u64, 8>;

#[test]
fn ready_checker_uses_committed_operating_target() {
    let graph = {
        let mut graph = checked_graph(None, None);
        for cell in 0..8 {
            graph.observe(cell, 10);
        }
        crate::tests::stage_limits(&mut graph, Some(21), Some(2));
        graph
    };
    let occupied = graph.gnodes.count();
    assert!(occupied > 2, "fixture exceeds the ready operating target");
    let report = crate::invariants::check_all_invariants(&graph);
    assert!(
        report
            .violations
            .iter()
            .any(|entry| entry.contains("Ready operating target violated")),
        "ready graph above the committed target must be reported: {report:?}"
    );
}

fn policy(value: u32) -> PolicyLimit {
    PolicyLimit::new(value).expect("positive policy")
}

fn hard(value: u64) -> NodeBudget {
    NodeBudget::explicit(value, AddressableCapacity::for_graph::<u64, u64>())
        .expect("addressable hard limit")
        .budget()
}

fn checked_graph(explicit: Option<NodeBudget>, policy_limit: Option<PolicyLimit>) -> Graph {
    let checked = CheckedConfig::<u64, u64, 8>::new(
        SplitThreshold::new(1).expect("positive threshold"),
        CreationDepth::new(8),
        explicit,
        policy_limit,
    )
    .expect("checked configuration");
    Graph::new_with_checked_limits(checked)
}

fn snapshot(graph: &Graph) -> (Option<u32>, Option<u32>, Option<u32>, LimitSource, BindingSource, Option<u32>) {
    let limits = &graph.committed_limits;
    (
        limits.explicit().map(NodeBudget::ceiling),
        limits.effective().map(NodeBudget::ceiling),
        limits.policy().map(PolicyLimit::value),
        limits.source(),
        limits.binding(),
        limits.soft_target(),
    )
}

fn sparse_deposit_fixture() -> GvGraph<u64, SparseExact, 8> {
    let mut graph: GvGraph<u64, SparseExact, 8> = crate::tests::checked_fixture(SparseExact(2), 3, None);
    for (cell, value) in [(42, 3), (200, 1), (42, 3), (200, 1)] {
        graph.observe(cell, SparseExact(value));
    }
    assert_eq!(graph.gnodes.count(), 5, "fixture has two removable zero children");
    crate::invariants::assert_invariants(&graph);

    let capacity = AddressableCapacity::for_graph::<u64, SparseExact>();
    let hard = NodeBudget::explicit(11, capacity).expect("valid old ceiling").budget();
    let checked = CheckedConfig::<u64, SparseExact, 8>::new(
        SplitThreshold::new(SparseExact(2)).expect("positive threshold"),
        CreationDepth::new(3),
        Some(hard),
        Some(policy(5)),
    )
    .expect("checked limits");
    let (_, _, old_limits) = checked.into_parts();
    graph.committed_limits = std::sync::Arc::new(old_limits);
    graph
}

fn change(graph: &mut Graph, request: LimitRequest) -> Result<bool, RepairFailure> {
    graph.try_change_checked_limits(request).expect("valid prospective pair")
}

#[derive(Clone, Default)]
struct EventFields(BTreeMap<&'static str, String>);

impl tracing::field::Visit for EventFields {
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        self.0.insert(field.name(), value.to_owned());
    }

    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.0.insert(field.name(), format!("{value:?}"));
    }
}

struct BudgetEventCapture(Arc<Mutex<Vec<EventFields>>>);

impl<S: tracing::Subscriber + for<'a> tracing_subscriber::registry::LookupSpan<'a>> tracing_subscriber::Layer<S>
    for BudgetEventCapture
{
    fn on_event(&self, event: &tracing::Event<'_>, _ctx: tracing_subscriber::layer::Context<'_, S>) {
        let mut fields = EventFields::default();
        event.record(&mut fields);
        if fields.0.get("message").is_some_and(|message| message == "checked budget") {
            self.0.lock().expect("capture lock").push(fields);
        }
    }
}

#[test]
fn limited_observations_emit_no_info_budget_events() {
    super::diagnostic::keep_capture_callsites_interested();
    let captured = Arc::new(Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::registry()
        .with(BudgetEventCapture(Arc::clone(&captured)).with_filter(tracing_subscriber::filter::LevelFilter::INFO));
    let mut graph = checked_graph(Some(hard(21)), None);
    tracing::subscriber::with_default(subscriber, || {
        for cell in [2, 42, 100, 200] {
            graph.observe(cell, 2);
        }
    });
    assert!(
        captured.lock().expect("capture lock").is_empty(),
        "limited observations emitted INFO budget events"
    );
}

#[test]
fn restoration_refusal_traces_committed_budget() {
    super::diagnostic::keep_capture_callsites_interested();
    let captured = Arc::new(Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::registry().with(BudgetEventCapture(Arc::clone(&captured)));
    let mut graph = checked_graph(None, None);
    graph.observe(42, 2);
    crate::tests::stage_limits(&mut graph, Some(3), None);
    assert_eq!(graph.gnodes.count(), 3, "fixture fills the committed ceiling");
    let root = graph.g_root();
    let left = graph.gnodes.get(root.index()).left.expect("split left child");
    let candidate = graph.gnodes.get(left.index()).entry.expect("split entry");
    tracing::subscriber::with_default(subscriber, || {
        assert!(
            !graph.creation_admission(false).permits_restoration(
                &graph.gnodes,
                &graph.vnodes,
                candidate,
                0,
                &mut graph.mutation_diagnostics.admission,
            ),
            "a full committed ceiling refuses restoration"
        );
    });
    assert_eq!(graph.mutation_diagnostics.admission.restoration_budget_refusals, 1);
    let events = captured.lock().expect("capture lock").clone();
    assert_eq!(events.len(), 1, "one refused decision emits one event");
    let fields = &events[0].0;
    for (name, value) in [
        ("phase", "admission"),
        ("outcome", "restoration_refused"),
        (
            "explicit",
            "Some(PlainNodeCountUnrestrictedRestorations(CheckedNodeCeiling(3)))",
        ),
        ("policy", "None"),
        (
            "effective",
            "Some(PlainNodeCountUnrestrictedRestorations(CheckedNodeCeiling(3)))",
        ),
        ("source", "Explicit"),
        ("current_count", "3"),
        ("target", "1"),
    ] {
        assert_eq!(fields.get(name).map(String::as_str), Some(value), "incorrect {name} field");
    }
}

#[test]
fn observation_restoration_refusal_emits_budget_event() {
    super::diagnostic::keep_capture_callsites_interested();
    let captured = Arc::new(Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::registry().with(BudgetEventCapture(Arc::clone(&captured)));
    let mut graph = super::admission::checked_nested_graph();
    super::admission::leave_nested_child_missing(&mut graph);
    crate::tests::stage_limits(&mut graph, Some(4), None);
    assert_eq!(graph.gnodes.count(), 4, "the committed ceiling is full before observation");
    tracing::subscriber::with_default(subscriber, || graph.observe(3, 1000));
    assert_eq!(graph.mutation_diagnostics.admission.restoration_budget_refusals, 1);
    let events = captured.lock().expect("capture lock").clone();
    let refused: Vec<_> = events
        .iter()
        .filter(|event| event.0.get("outcome").is_some_and(|outcome| outcome == "restoration_refused"))
        .collect();
    assert_eq!(refused.len(), 1, "the production drain emits the refusal exactly once");
    let fields = &refused[0].0;
    assert_eq!(fields.get("phase").map(String::as_str), Some("admission"));
    assert_eq!(fields.get("current_count").map(String::as_str), Some("4"));
    assert_eq!(fields.get("target").map(String::as_str), Some("1"));
}

#[test]
fn checked_limit_traces_name_committed_inputs() {
    super::diagnostic::keep_capture_callsites_interested();
    let captured = Arc::new(Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::registry().with(BudgetEventCapture(Arc::clone(&captured)));
    let mut graph = checked_graph(None, Some(policy(10)));
    let mut contraction = checked_graph(Some(hard(100)), Some(policy(49)));
    for cell in 0..128 {
        contraction.observe(cell, 10);
    }
    assert!(contraction.gnodes.count() > 24, "fixture requires maintenance");
    tracing::subscriber::with_default(subscriber, || {
        assert_eq!(change(&mut graph, LimitRequest::SetExplicit(Some(hard(21)))), Ok(true));
        assert_eq!(change(&mut graph, LimitRequest::SetExplicit(Some(hard(21)))), Ok(false));
        assert_eq!(change(&mut contraction, LimitRequest::SetPolicy(Some(policy(24)))), Ok(true));
    });
    let events = captured.lock().expect("capture lock").clone();
    assert_eq!(events.len(), 5, "publication, no-op, maintenance entry and exit, publication");
    for (event, (phase, outcome, target)) in events.iter().zip([
        ("setter", "published", "10"),
        ("setter", "unchanged", "10"),
        ("maintenance", "entered", "24"),
        ("maintenance", "completed", "24"),
        ("setter", "published", "24"),
    ]) {
        assert_eq!(event.0.get("phase").map(String::as_str), Some(phase));
        assert_eq!(event.0.get("outcome").map(String::as_str), Some(outcome));
        for field in ["explicit", "policy", "effective", "source", "current_count", "target"] {
            assert!(event.0.contains_key(field), "budget event omits {field}");
        }
        assert_eq!(event.0.get("target").map(String::as_str), Some(target));
    }
    for event in &events[2..4] {
        assert_eq!(
            event.0.get("explicit").map(String::as_str),
            Some("Some(PlainNodeCountUnrestrictedRestorations(CheckedNodeCeiling(100)))")
        );
        assert_eq!(event.0.get("policy").map(String::as_str), Some("Some(PolicyLimit(49))"));
    }
}

#[test]
fn contraction_precedes_hard_move() {
    let mut graph = checked_graph(Some(hard(100)), Some(policy(49)));
    for cell in 0..128 {
        graph.observe(cell, 10);
    }
    assert!(graph.gnodes.count() > 24, "fixture must require contraction");
    assert!(graph.gnodes.count() <= 49);
    let n_entry = graph.gnodes.count();
    let old = snapshot(&graph);
    let old_removals = graph.structural_mutation_counts().evictions;
    crate::graph_budget::LIMITS_DURING_CHECKED_MAINTENANCE.with(|capture| capture.set(None));
    assert_eq!(change(&mut graph, LimitRequest::SetPolicy(Some(policy(24)))), Ok(true));
    assert_eq!(
        crate::graph_budget::LIMITS_DURING_CHECKED_MAINTENANCE.with(std::cell::Cell::get),
        Some((Some(100), Some(100), Some(49))),
        "contraction begins under the old committed tuple"
    );
    assert_eq!(graph.gnodes.count(), 24, "policy contraction stops at its target");
    assert_eq!(
        graph.structural_mutation_counts().evictions - old_removals,
        u64::from(n_entry - 24),
        "one current terminal is removed for each excess live node"
    );
    assert_eq!(
        old,
        (
            Some(100),
            Some(100),
            Some(49),
            LimitSource::Explicit,
            BindingSource::Both,
            Some(49)
        )
    );
    assert_eq!(
        snapshot(&graph),
        (
            Some(100),
            Some(100),
            Some(24),
            LimitSource::Explicit,
            BindingSource::Policy,
            Some(24)
        )
    );
    let removals = graph.structural_mutation_counts().evictions;
    assert_eq!(change(&mut graph, LimitRequest::SetExplicit(Some(hard(50)))), Ok(true));
    assert_eq!(
        snapshot(&graph),
        (
            Some(50),
            Some(50),
            Some(24),
            LimitSource::Explicit,
            BindingSource::Both,
            Some(24)
        )
    );
    assert_eq!(
        graph.structural_mutation_counts().evictions,
        removals,
        "hard move performs no eviction"
    );
    assert_eq!(graph.commit_state, CommitState::Ready);

    let mut growth = checked_graph(Some(hard(50)), Some(policy(24)));
    let old_removals = growth.structural_mutation_counts().evictions;
    assert_eq!(change(&mut growth, LimitRequest::SetExplicit(Some(hard(100)))), Ok(true));
    assert_eq!(
        snapshot(&growth),
        (
            Some(100),
            Some(100),
            Some(24),
            LimitSource::Explicit,
            BindingSource::Policy,
            Some(24)
        )
    );
    assert_eq!(change(&mut growth, LimitRequest::SetPolicy(Some(policy(49)))), Ok(true));
    assert_eq!(
        snapshot(&growth),
        (
            Some(100),
            Some(100),
            Some(49),
            LimitSource::Explicit,
            BindingSource::Both,
            Some(49)
        )
    );
    assert_eq!(growth.structural_mutation_counts().evictions, old_removals);
}

#[test]
fn policy_only_contraction_uses_old_derived_ceiling() {
    let mut graph = checked_graph(None, Some(policy(24)));
    for cell in 0..128 {
        graph.observe(cell, 10);
    }
    let n_entry = graph.gnodes.count();
    assert!(n_entry > 10, "fixture requires contraction");
    let before = graph.structural_mutation_counts().evictions;
    crate::graph_budget::LIMITS_DURING_CHECKED_MAINTENANCE.with(|capture| capture.set(None));
    assert_eq!(change(&mut graph, LimitRequest::SetPolicy(Some(policy(10)))), Ok(true));
    assert_eq!(
        crate::graph_budget::LIMITS_DURING_CHECKED_MAINTENANCE.with(std::cell::Cell::get),
        Some((None, Some(49), Some(24))),
        "maintenance reads the old derived ceiling"
    );
    assert_eq!(graph.gnodes.count(), 10);
    assert_eq!(graph.structural_mutation_counts().evictions - before, u64::from(n_entry - 10));
    assert_eq!(
        snapshot(&graph),
        (
            None,
            Some(21),
            Some(10),
            LimitSource::DerivedFromPolicy,
            BindingSource::Both,
            Some(10)
        )
    );
}

#[test]
fn policy_only_source_and_refusals() {
    let mut graph = checked_graph(None, Some(policy(10)));
    assert_eq!(
        snapshot(&graph),
        (
            None,
            Some(21),
            Some(10),
            LimitSource::DerivedFromPolicy,
            BindingSource::Both,
            Some(10)
        )
    );
    let before = format!("{graph:?}");
    assert_eq!(
        graph.try_change_checked_limits(LimitRequest::SetExplicit(Some(hard(20)))),
        Err(ConfigError::PolicyNotBindingAfter)
    );
    assert_eq!(
        format!("{graph:?}"),
        before,
        "pre-write refusal leaves graph and evidence unchanged"
    );
    assert_eq!(graph.commit_state, CommitState::Ready);
    assert_eq!(change(&mut graph, LimitRequest::SetExplicit(Some(hard(21)))), Ok(true));
    assert_eq!(
        snapshot(&graph),
        (
            Some(21),
            Some(21),
            Some(10),
            LimitSource::Explicit,
            BindingSource::Both,
            Some(10)
        )
    );
    assert_eq!(change(&mut graph, LimitRequest::SetExplicit(None)), Ok(true));
    assert_eq!(
        snapshot(&graph),
        (
            None,
            Some(21),
            Some(10),
            LimitSource::DerivedFromPolicy,
            BindingSource::Both,
            Some(10)
        )
    );
    let before = format!("{graph:?}");
    assert_eq!(change(&mut graph, LimitRequest::SetExplicit(None)), Ok(false));
    assert_eq!(format!("{graph:?}"), before, "unchanged setter writes no evidence");
    assert_eq!(
        snapshot(&graph),
        (
            None,
            Some(21),
            Some(10),
            LimitSource::DerivedFromPolicy,
            BindingSource::Both,
            Some(10)
        )
    );

    assert_eq!(change(&mut graph, LimitRequest::SetPolicy(Some(policy(5)))), Ok(true));
    assert_eq!(
        snapshot(&graph),
        (
            None,
            Some(11),
            Some(5),
            LimitSource::DerivedFromPolicy,
            BindingSource::Both,
            Some(5)
        )
    );
    assert_eq!(change(&mut graph, LimitRequest::SetPolicy(Some(policy(12)))), Ok(true));
    assert_eq!(
        snapshot(&graph),
        (
            None,
            Some(25),
            Some(12),
            LimitSource::DerivedFromPolicy,
            BindingSource::Both,
            Some(12)
        )
    );

    let mut nonbinding = checked_graph(Some(hard(21)), Some(policy(20)));
    assert_eq!(
        nonbinding.try_change_checked_limits(LimitRequest::SetExplicit(Some(hard(23)))),
        Err(ConfigError::PolicyNotBindingBefore)
    );
    assert_eq!(nonbinding.commit_state, CommitState::Ready);
    let clamped = NodeBudget::explicit(u64::MAX, AddressableCapacity::limited_for_test(20, 43)).expect("clamped input");
    let mut derived = checked_graph(None, Some(policy(10)));
    assert_eq!(
        derived.try_change_checked_limits(LimitRequest::SetExplicit(Some(clamped.budget()))),
        Err(ConfigError::PolicyNotBindingAfter)
    );
    assert_eq!(derived.commit_state, CommitState::Ready);
}

#[test]
fn publication_interruptions_keep_the_respective_tuple() {
    for (before, message) in [
        (true, "interrupted before limit publication"),
        (false, "interrupted after limit publication"),
    ] {
        let mut graph = checked_graph(Some(hard(100)), Some(policy(20)));
        let old_tuple = snapshot(&graph);
        if before {
            crate::graph_budget::PANIC_BEFORE_LIMIT_PUBLICATION.with(|flag| flag.set(true));
        } else {
            crate::graph_budget::PANIC_AFTER_LIMIT_PUBLICATION.with(|flag| flag.set(true));
        }
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = change(&mut graph, LimitRequest::SetExplicit(Some(hard(50))));
        }));
        let payload = outcome.expect_err("publication interruption");
        let actual = payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .expect("string payload");
        assert_eq!(actual, message);
        assert_eq!(
            snapshot(&graph),
            if before {
                old_tuple
            } else {
                (
                    Some(50),
                    Some(50),
                    Some(20),
                    LimitSource::Explicit,
                    BindingSource::Policy,
                    Some(20),
                )
            }
        );
        assert_eq!(graph.commit_state, CommitState::Interrupted);
        assert_eq!(
            graph.try_change_checked_limits(LimitRequest::SetPolicy(Some(policy(10)))),
            Ok(Err(RepairFailure::AlreadyDegraded))
        );
    }

    let mut contraction = checked_graph(Some(hard(100)), Some(policy(49)));
    for cell in 0..128 {
        contraction.observe(cell, 10);
    }
    let n_entry = contraction.gnodes.count();
    assert!(n_entry > 24, "fixture requires contraction");
    let old_tuple = snapshot(&contraction);
    let old_removals = contraction.structural_mutation_counts().evictions;
    crate::graph_budget::PANIC_BEFORE_LIMIT_PUBLICATION.with(|flag| flag.set(true));
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = change(&mut contraction, LimitRequest::SetPolicy(Some(policy(24))));
    }));
    let payload = outcome.expect_err("contraction publication interruption");
    let actual = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .expect("string payload");
    assert_eq!(actual, "interrupted before limit publication");
    assert_eq!(snapshot(&contraction), old_tuple, "old tuple survives completed maintenance");
    assert_eq!(contraction.gnodes.count(), 24);
    assert_eq!(
        contraction.structural_mutation_counts().evictions - old_removals,
        u64::from(n_entry - 24)
    );
    assert_eq!(contraction.commit_state, CommitState::Interrupted);
}

#[test]
fn public_setter_interruptions_withhold_ready_storage() {
    for (before, message) in [
        (true, "interrupted before limit publication"),
        (false, "interrupted after limit publication"),
    ] {
        let mut owner = GraphOwner::new(checked_graph(Some(hard(100)), Some(policy(20))));
        let old_tuple = snapshot(owner.ready().expect("ready fixture"));
        if before {
            crate::graph_budget::PANIC_BEFORE_LIMIT_PUBLICATION.with(|flag| flag.set(true));
        } else {
            crate::graph_budget::PANIC_AFTER_LIMIT_PUBLICATION.with(|flag| flag.set(true));
        }
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = owner.set_hard_limit(Some(hard(50)));
        }));
        let payload = outcome.expect_err("publication interruption");
        let actual = payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .expect("string payload");
        assert_eq!(actual, message);
        assert!(owner.ready().is_none(), "an armed interruption withholds ready storage");
        assert!(
            owner.ready_limits().is_none(),
            "an interrupted owner exposes no ready snapshot"
        );
        let graph = owner.scope_graph().expect("retained storage for diagnostic inspection");
        assert_eq!(
            snapshot(graph),
            if before {
                old_tuple
            } else {
                (
                    Some(50),
                    Some(50),
                    Some(20),
                    LimitSource::Explicit,
                    BindingSource::Policy,
                    Some(20),
                )
            },
            "publication changes one complete tuple at its boundary"
        );
    }
}

#[test]
fn public_later_deposit_refusal_is_interrupted() {
    let mut owner = GraphOwner::new(sparse_deposit_fixture());
    let before = owner.ready().expect("ready fixture").structural_mutation_counts().evictions;
    assert_eq!(
        owner.set_policy_limit(Some(policy(2))),
        Err(OwnerMutationError::Interrupted(RepairFailure::Arithmetic(
            "absorption deposit is not representable"
        )))
    );
    assert!(
        owner.ready().is_none(),
        "earlier committed removals retain degraded ownership"
    );
    assert!(owner.ready_limits().is_none());
    let graph = owner.scope_graph().expect("retained storage for diagnostic inspection");
    assert_eq!(graph.structural_mutation_counts().evictions, before + 2);
    assert_eq!(graph.gnodes.count(), 3);
    assert_eq!(graph.committed_limits.effective().map(NodeBudget::ceiling), Some(11));
    assert_eq!(graph.committed_limits.policy().map(PolicyLimit::value), Some(5));
}

#[test]
fn later_deposit_refusal_keeps_old_limits_and_prior_removals() {
    let mut graph = sparse_deposit_fixture();
    let before = graph.structural_mutation_counts().evictions;

    assert_eq!(
        graph.try_change_checked_limits(LimitRequest::SetPolicy(Some(policy(2)))),
        Ok(Err(RepairFailure::Arithmetic("absorption deposit is not representable"))),
        "a refusal after removals is a committed repair failure"
    );
    assert_eq!(
        graph.structural_mutation_counts().evictions,
        before + 2,
        "two children were removed before refusal"
    );
    assert_eq!(graph.gnodes.count(), 3, "the refusing third candidate remains live");
    let limits = &graph.committed_limits;
    assert_eq!(limits.effective().map(NodeBudget::ceiling), Some(11));
    assert_eq!(limits.policy().map(PolicyLimit::value), Some(5));
    assert_eq!(graph.commit_state, CommitState::Interrupted);
}

#[test]
fn first_deposit_refusal_keeps_ready_graph_unchanged() {
    let mut graph = sparse_deposit_fixture();
    assert_eq!(
        graph.try_change_checked_limits(LimitRequest::SetPolicy(Some(policy(3)))),
        Ok(Ok(true)),
        "remove the two zero children before testing the first deposit"
    );
    assert_eq!(graph.gnodes.count(), 3);
    crate::invariants::assert_invariants(&graph);
    let before = format!("{graph:?}");
    let before_evictions = graph.structural_mutation_counts().evictions;
    assert_eq!(
        graph.try_change_checked_limits(LimitRequest::SetPolicy(Some(policy(2)))),
        Ok(Err(RepairFailure::Arithmetic("absorption deposit is not representable")))
    );
    assert_eq!(graph.commit_state, CommitState::Ready);
    assert_eq!(graph.structural_mutation_counts().evictions, before_evictions);
    assert_eq!(format!("{graph:?}"), before, "first-deposit refusal writes no graph state");
}
