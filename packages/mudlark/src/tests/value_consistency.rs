// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Value policy witnesses.
//!
//! # Test index
//!
//! | Test | Focus |
//! |------|-------|
//! | [`exact_fraction_and_large_integer`] | Native exact folds avoid projection loss |
//! | [`float_bound_and_exhaustion`] | Finite bound and binary32 exhaustion |
//! | [`real_f32_count_history_prefix`] | Real observations advance the count while a bounded prefix stays coherent |
//! | [`real_f32_count_history_sizing_prefix`] | Explicit audited prefix uses the full history's fixed leaves and zero observations |
//! | [`real_f32_count_exhaustion_history`] | Explicit full history crosses the binary32 count boundary and retains radius checking |
//! | [`opaque_zero_transfer_skips_added_refolds`] | Exact-zero transfer skips added G and contour refolds; an armed replay remains pending |
//! | [`entry_radius_copy_is_checked_independently`] | G-entry radius copy |
//! | [`cached_radius_copy_is_checked_independently`] | V-cache radius copy |
//! | [`copy_failures_remain_visible_after_interruption`] | Entry and cache findings survive the common refusal |
//! | [`caught_graph_mutation_refuses_later_observation`] | A committed interruption refuses later observation |
//! | [`interrupted_mutation_retains_count_without_certification`] | Retained count is unavailable to checker snapshots |
//! | [`interrupted_mutation_refuses_reuse_without_refolding`] | Interrupted folds cannot authorize reuse |
//! | [`eviction_refuses_interrupted_graph_without_eligible_tip`] | Eviction refuses even without an eligible tip |
//! | [`ineligible_graph_mutations_complete_without_numerical_governance`] | Signed and nonfinite mutations complete under common readiness; zero decay scans every V node before finite governance |
//! | [`signed_opposite_infinities_keep_cache_copying`] | NaN sums remain copyable after opposite signed infinities meet |
//! | [`opaque_signed_nan_sum_keeps_cache_copying`] | An unordered custom scalar does not make cache copying panic |
//! | [`signed_opposite_infinities_keep_native_residuals_diagnostic`] | Signed native residuals remain diagnostic through observation and eviction |
//! | [`coherence_partition_separates_numerical_findings_from_storage_failures`] | Numerical findings do not erase storage checks |
//! | [`queue_oracle_covers_observation_raise_and_lower`] | Candidate coverage across local entry changes |
//! | [`fixed_topology_dependencies_native`] | Value-only path and nephew dependencies for exact values |
//! | [`fixed_topology_dependencies_opaque`] | Value-only path and nephew dependencies for opaque values |
//! | [`fixed_topology_dependencies_rounded`] | Value-only path and nephew dependencies for rounded values |
//! | [`observation_scheduler_visits_only_dependencies`] | One visit per path or nephew node |
//! | [`observation_queues_value_dependency_before_drain`] | A public value-only observation covers a violation before repair starts |
//! | [`queue_oracle_covers_absorption_and_removal`] | Candidate coverage across entry replacement and removal |
//! | [`queue_oracle_covers_parent_contraction`] | A live violation remains covered through a separate terminal removal and repair |
//! | [`queue_oracle_covers_repair_regrouping`] | Candidate coverage across repair topology changes |
//! | [`queue_oracle_covers_bootstrap_split_and_decay`] | Zero insertion without a split, bootstrap split and bulk replacement |
//! | [`queue_oracle_covers_legacy_promotion`] | One scoped split, absorption and drained violated-entry repair reaches legacy promotion |
//! | [`queue_oracle_covers_clone`] | Pending key repair survives a graph clone |
//! | [`pending_queue_drains_without_eligible_tip`] | Pending key work drains within one active scope even with no removable tip |
//! | [`missing_plateau_radius_owner_is_reported`] | Plateau evidence map coherence |
//! | [`opaque_copy_and_sum`] | Copy mismatch without sum certification |
//! | [`nan_copy_is_mismatch`] | NaN cannot establish copy coherence |
//! | [`signed_indeterminacy_does_not_panic`] | Assertions print uncertainty without panic |
//! | [`unknown_observation_keeps_g_v_checks`] | Unknown count history does not erase a fresh plateau radius |
//! | [`cross_type_large_integer_uses_stored_change`] | A rounded large integer replacement follows the stored own value |
//! | [`cross_type_negative_fraction_uses_stored_change`] | Fractional decrease follows the stored integer own value |
//! | [`negative_increment_and_decay_restoration`] | No-op preserves and rebuild restores plateau evidence |
//! | [`cancellation_refold_keeps_radius_after_count_history_expires`] | Cancellation refolds current bases while count history remains unavailable |
//! | [`opaque_graph_reports_copy_and_unknown_sums`] | Graph copy mismatch with opaque sums |
//! | [`observation_commits_own_to_entry`] | Validated own/entry copy coherence |
//! | [`count_is_monotonic_and_clone_preserves_it`] | Lifetime count and no-op decay |
//! | [`decay_validates_whole_buffer_once`] | Uniform and selective attenuation are evaluated once and refused before any write |
//! | [`exact_evidence_has_no_layout_cost`] | Exact evidence and 64-bit node layouts |
//! | [`exact_evidence_fits_32_bit_layout`] | Exact evidence and 32-bit node bounds |
//! | [`node_layout_rows_cover_scalar_representations`] | 64-bit node and cache layouts across scalar representations |
//! | [`g_node_layout_crosses_coordinate_and_value_carriers`] | 64-bit G-node layouts across built-in scalar pairings |
//! | [`evidence_and_graph_headers_keep_separate_layout_budgets`] | Exact erasure, IEEE radius words and graph-level metadata are distinguished |
//! | [`physical_arena_capacity_includes_free_and_retired_slots`] | Physical arrays exceed live entries after reuse and retirement |
//! | [`graph_arena_capacity_covers_live_nodes`] | G/V backing-array requests account for every live node |
//! | [`profile_idle_harness`] | Isolated allocation-profile control without graph storage |
//! | [`profile_exact_live_storage`] | Isolated exact graph growth without invariant formatting |
//! | [`profile_exact_extraction`] | Isolated exact extraction and reconstruction scratch |
//! | [`profile_exact_bound_reconstruction`] | Graph-backed exact reconstruction with private bound scratch |
//! | [`profile_float_live_storage`] | Isolated rounded graph growth without invariant formatting |
//! | [`profile_float_extraction`] | Isolated rounded extraction and reconstruction scratch |
//! | [`profile_float_bound_reconstruction`] | Graph-backed rounded reconstruction with private evidence scratch |
//! | [`plateau_value_and_evidence_keys_survive_refolds`] | Multi-key normalization restores a missing value and evidence key before refolding |
//! | [`diagnostic_folds_do_not_advance_mutation_count`] | Check arithmetic is excluded from mutation history |
//! | [`sparse_reference_unavailability_is_indeterminate`] | Explicit fold orders separate unavailable checking from a completed mismatch |
//! | [`scalar_reference_unavailability_is_indeterminate`] | The scalar checker also reports an unavailable reference without claiming corruption |
//! | [`signed_replacement_survives_unavailable_reference_order`] | A valid signed replacement can coexist with an unavailable independent reference order |
//! | [`unavailable_plateau_refold_interrupts_without_publication`] | A required unrepresentable fold reports its payload and retains an interrupted owner without publishing the key |
//! | [`unavailable_g_fold_refuses_without_publishing_parent`] | A required G fold refuses with its declared payload and leaves an interrupted graph |
//! | [`unavailable_v_fold_refuses_without_publishing_parent`] | A required V fold refuses without publishing the parent pair or child cache |
//! | [`structural_regrouping_uses_addition_declaration`] | Addition alone retains exact enclosing sums; unspecified addition refolds from live children |
//! | [`opaque_contraction_refolds_current_children`] | A regrouping-sensitive carrier publishes the new child grouping and cache pair |
//! | [`opaque_regrouping_preserves_new_repair_candidate`] | A changed uncle sum queues a newly violated neighboring entry |
//! | [`opaque_contraction_visits_heaviest_children`] | A negative merge changes the heaviest sibling's children's uncle |
//! | [`rounded_contraction_visits_evidence_refold`] | A center-preserving refold still visits its radius dependencies |
//! | [`checked_v_production_counts_each_performed_add`] | A required V fold records each IEEE addition once and copies complete child pairs |
//! | [`plateau_reference_rebuild_reports_unavailable_fold`] | The independent plateau merge refuses an unavailable ordered prefix without calling unchecked addition |
//! | [`mirror_check_reports_unavailable_reference_without_violation`] | The mirror check reports an unavailable reference as indeterminate without declaring corruption |
//! | [`decay_plateau_refold_refuses_unavailable_sum`] | A decay fold refuses an unrepresented prefix without publishing its key |
//! | [`normalization_refuses_unavailable_sweep`] | A temporary normalization sweep refuses before replacing the maintained maps |
//! | [`nested_observation_preserves_outer_count`] | A callback's second graph keeps its own count frame |
//! | [`nested_count_scope_restores_after_unwind`] | Unwinding restores an enclosing frame |
//! | [`nested_count_scope_restores_after_completion`] | Completed inner work stays in its own frame |
//! | [`eviction_rebuilds_every_affected_plateau_reference`] | Distinct path keys enclose represented leaves after eviction |
//! | [`prewrite_refusal_preserves_ready_owner`] | Validation and user arithmetic can fail before the first graph write |
//! | [`interrupted_mutation_retains_degraded_owner`] | Exact, IEEE, signed and opaque graphs refuse reuse after a commit interruption |
//! | [`nested_split_keeps_outer_interruption`] | A completed split cannot publish readiness before its enclosing observation, including with an ineligible IEEE numerical guard |
//! | [`abandoned_scope_and_earlier_clone_are_independent`] | Forgotten and unfinished scopes refuse reuse while an earlier clone remains ready |
//! | [`signed_nonready_snapshot_withdraws_count`] | Signed IEEE checker snapshots lose count certification after unwind and forgotten scope |
//! | [`bulk_prewrite_refusal_preserves_ready_owner`] | First-item validation and user arithmetic failures leave bulk ownership ready |
//! | [`bulk_later_refusal_retains_interruption`] | A committed prefix leaves bulk ownership interrupted after later refusal |
//! | [`bulk_iterator_failures_follow_commit_boundary`] | Iterator and destructor panics depend on whether an inner item committed |
//! | [`bulk_inner_work_finishes_before_next_item`] | The next iterator request sees completed inner folds and a non-ready outer boundary |
//! | [`observation_plateaus_dispatch_on_declared_laws`] | Qualified opaque values replace stored parts, including decreases; unspecified, mixed and floating values refold |
//! | [`checked_removal_does_not_accumulate_against_zero`] | An exact checked removal uses its stored own value only |
//! | [`checked_float_removal_without_stages_does_not_accumulate_against_zero`] | An unstaged IEEE removal uses its stored own value only |
//! | [`narrowed_negative_zero_clears_plateau_history`] | A negative narrowed increment clears rounded plateau history |
//! | [`qualified_observation_replaces_multi_member_basis`] | A qualified replacement avoids scanning its affected multi-member basis and leaves another key alone |
//! | [`observation_reestablishes_after_custom_finite_transition`] | A multi-cell finite transition scans every V node, retains pending candidates and establishes governance |
//! | [`floating_observation_refolds_multi_member_basis`] | A rounded plateau center follows its current multi-member basis rather than the old center plus the increment |
//! | [`repair_ceiling_preserves_unfinished_work_by_regime`] | Defensive nonnegative refusal, signed diagnostic stop and theorem-backed completion keep candidate ownership |
//! | [`repair_ceiling_refusal_keeps_common_owner_interrupted`] | A failed drain cannot publish a ready graph |
//! | [`stale_repair_candidates_do_not_refuse_at_ceiling`] | Dead and satisfied queue hints are discarded before a defensive refusal |
//! | [`missing_grandparent_after_contraction_is_structural_failure`] | A broken resolver link has a distinct failure outcome |
//! | [`resolver_return_requeues_live_residual`] | A still-violated candidate is returned to its queue after a resolver return |
//! | [`declined_split_retains_queued_receiver`] | A declined split keeps its previously queued receiver |
//! | [`split_depth_decline_after_preprocessing_has_one_candidate`] | A depth refusal retains only the contraction scheduler's violated merge |
//! | [`split_admission_decline_after_preprocessing_has_one_candidate`] | Prior in-flight growth reaches the ceiling before a preprocessing split |
//! | [`catalytic_split_after_preprocessing_uses_reparented_receiver`] | The post-contraction parent supplies the catalytic scheduler's new entries |
//! | [`catalytic_split_after_preprocessing_keeps_isolated_receiver`] | The isolated receiver uses the merged sibling after preprocessing |
//! | [`absorption_refuses_unrepresented_deposit_before_write`] | A sparse exact deposit refuses without changing a ready graph |
//! | [`exact_absorption_retains_unavailable_reference_order`] | A checked transfer retains exact ancestors while an independent order is indeterminate |
//! | [`absorption_counts_deposit_and_production_folds`] | A rounded deposit and required folds count their performed additions, while C07 adds none |
//! | [`opaque_absorption_refolds_current_paths`] | A regrouping-sensitive carrier refreshes G ancestors, V copies and plateau bases |
//! | [`signed_absorption_queues_distant_receiving_nephew`] | A negative deposit weakens an uncle beyond the removal capture |
//! | [`signed_split_queues_newborn_structural_violation`] | A catalytic split queues a new structural key violated by a negative uncle before repair |
//! | [`rounded_split_visits_refold_path_and_nephews`] | A center-preserving split revisits radius dependencies |
//! | [`opaque_split_visits_refold_path_and_nephews`] | An unqualified carrier revisits the same dependency groups |
//! | [`catalytic_split_visits_structural_sibling_children`] | The changed uncle context reaches both children of a structural sibling |
//! | [`signed_removal_queues_raised_path_node_without_capture`] | A negative leaf removal raises a path key without the eviction capture |
//! | [`signed_collapse_queues_survivor_without_capture`] | A reparented survivor is reconsidered against its new uncles |
//! | [`signed_ternary_removal_queues_raised_path_node_without_capture`] | A three-to-two shrink raises a signed path key |
//! | [`rounded_removal_visits_changed_path_evidence_without_capture`] | A rounded removal revisits a path whose center is unchanged |
//! | [`zero_child_removal_visits_path_without_capture`] | A zero withdrawal still schedules its structural path |
//! | [`rounded_absorption_visits_evidence_nephew`] | A rounded nonzero deposit can leave a center unchanged while evidence is revisited |
//! | [`absorption_refold_refuses_unavailable_current_grouping`] | An unqualified rounded carrier reports the required G fold failure after transfer |
//! | [`float_c12_undefined_return_is_mismatch`] | A corrupted NaN return differs from a defined carrier replay |
//! | [`float_c12_undefined_reference_is_indeterminate`] | Undefined rounded reference arithmetic retains a reason without a violation |
//! | [`opaque_c12_replay_is_indeterminate`] | An opaque ledger declines carrier sum certification |

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::GvGraph;
use crate::config::{AddressableCapacity, CheckedConfig, CreationDepth, NodeBudget, SplitThreshold};
use crate::traits::Coordinate;

fn checked_fixture<C: Coordinate, V: Accumulator, const N: u32>(threshold: V, depth: u32, hard: Option<u64>) -> GvGraph<C, V, N> {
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

use crate::invariants::{ConsistencyOutcome, InvariantReport, assert_invariants, assess};
#[cfg(debug_assertions)]
use crate::traits::RoundedOverlapCarrier;
use crate::traits::consistency::private::SealedPolicy;
use crate::traits::consistency::{FloatEvidence, RelationKind, checked_fold, policy_permit};
use crate::traits::{Accumulator, Attenuatable, Exact, Inspectable, Observation, Opaque, SignedF64, ValueDomain};

fn panic_text(payload: &(dyn std::any::Any + Send)) -> &str {
    payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .expect("panic has a string payload")
}

fn assert_commit_refusal(f: impl FnOnce()) {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    let payload = result.expect_err("interrupted graph must refuse mutation");
    assert_eq!(panic_text(&*payload), "graph mutation refused: interrupted commit");
}

fn counted_evict_tip<V: Accumulator + Inspectable, const N: u32>(
    scope: &mut crate::graph::MutationScope<'_, u64, V, N>,
    entry: crate::handle::VSlotPointer,
) {
    let count_scope = crate::rounding_count::Scope::begin();
    crate::evict::evict_tip(scope, entry);
    <V::Consistency as SealedPolicy<V>>::record(policy_permit(), &mut scope.consistency_evidence, count_scope.finish());
}

fn sparse_absorption_graph() -> GvGraph<u64, crate::tests::traits::SparseExact, 8> {
    use crate::tests::traits::SparseExact;

    let mut graph = checked_fixture(SparseExact(1), 3, None);
    graph.observe(42, SparseExact(3));
    graph.observe(200, SparseExact(2));
    graph.observe(42, SparseExact(2));
    graph.observe(10, SparseExact(1));
    graph
}

#[test]
fn absorption_refuses_unrepresented_deposit_before_write() {
    use crate::tests::traits::SparseExact;

    let mut graph: GvGraph<u64, SparseExact, 8> = checked_fixture(SparseExact(2), 3, None);
    graph.observe(42, SparseExact(3));
    graph.split_threshold = SparseExact(11);
    graph.observe(200, SparseExact(1));
    graph.observe(42, SparseExact(3));
    let root = graph.g_root;
    let child = graph.gnodes.get(root.index()).left.expect("left child");
    let entry = graph.gnodes.get(child.index()).entry.expect("left entry");
    let before = (
        graph.gnodes.get(root.index()).own_value(),
        graph.gnodes.get(root.index()).sum_value(),
        graph.node_count(),
    );
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        graph.with_test_mutation(|scope| counted_evict_tip(scope, entry));
    }));
    let payload = outcome.expect_err("unrepresented deposit must refuse");
    assert_eq!(
        panic_text(&*payload),
        "graph repair refused: absorption deposit is not representable"
    );
    assert_eq!(graph.commit_state, crate::graph::CommitState::Ready);
    assert_eq!(
        (
            graph.gnodes.get(root.index()).own_value(),
            graph.gnodes.get(root.index()).sum_value(),
            graph.node_count(),
        ),
        before
    );
    assert!(graph.gnodes.is_occupied(child.index()));
}

#[test]
fn exact_absorption_retains_unavailable_reference_order() {
    use crate::tests::traits::SparseExact;

    let mut graph = sparse_absorption_graph();
    let root = graph.g_root;
    let parent = graph.gnodes.get(root.index()).left.expect("left branch");
    let child = graph.gnodes.get(parent.index()).left.expect("left terminal");
    let entry = graph.gnodes.get(child.index()).entry.expect("left entry");
    let expected_own = graph
        .gnodes
        .get(parent.index())
        .own_value()
        .checked_add(graph.gnodes.get(child.index()).sum_value())
        .expect("represented transfer");
    assert_eq!(graph.gnodes.get(root.index()).sum_value(), SparseExact(8));
    crate::gtree::take_refold_visits();
    graph.with_test_mutation(|scope| counted_evict_tip(scope, entry));
    assert_eq!(crate::gtree::take_refold_visits(), 0, "exact transfer needs no G refold");
    assert_eq!(graph.gnodes.get(root.index()).sum_value(), SparseExact(8));
    assert_eq!(graph.gnodes.get(parent.index()).sum_value(), SparseExact(3));
    assert_eq!(graph.gnodes.get(parent.index()).own_value(), expected_own);
    let report = crate::invariants::check_all_invariants(&graph);
    assert!(report.violations.is_empty(), "lawful transfer has no violation: {report:?}");
    assert!(
        report
            .assessments
            .iter()
            .any(|finding| { finding.site == "C01" && matches!(finding.outcome, ConsistencyOutcome::Indeterminate(_)) }),
        "independent root order must remain unavailable: {report:?}"
    );
}

#[test]
fn absorption_counts_deposit_and_production_folds() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    graph.observe(3, 10.0);
    graph.observe(0, 1.0);
    let root = graph.g_root;
    let child = graph.gnodes.get(root.index()).left.expect("bootstrap left child");
    let entry = graph.gnodes.get(child.index()).entry.expect("left entry");
    assert_eq!(graph.gnodes.get(child.index()).sum_value(), 1.0);
    let before = graph.consistency_evidence.count.expect("count is available");
    graph.with_test_mutation(|scope| counted_evict_tip(scope, entry));
    let after = graph.consistency_evidence.count.expect("count remains available");
    assert_eq!(
        after - before,
        7,
        "deposit and production folds count once; C07 is diagnostic"
    );
}

thread_local! {
    static NESTED_GRAPH: RefCell<Option<GvGraph<u64, u64, 8>>> = const { RefCell::new(None) };
    static NEST_ONCE: Cell<bool> = const { Cell::new(false) };
    static FIRST_ACCUMULATION_SEEN: Cell<bool> = const { Cell::new(false) };
}

#[derive(Clone, Copy, Debug)]
struct NestedObservation;

#[derive(Clone, Copy, Debug)]
struct PanickingObservation;

impl Observation<f64> for PanickingObservation {
    const ROUNDING_STAGES: Option<u32> = Some(1);

    fn accumulate(_: f64, _: Self) -> f64 {
        panic!("preparation arithmetic interrupted")
    }
}

impl Observation<f64> for NestedObservation {
    const ROUNDING_STAGES: Option<u32> = Some(1);

    fn accumulate(current: f64, _: Self) -> f64 {
        if NEST_ONCE.with(Cell::get) && FIRST_ACCUMULATION_SEEN.with(|seen| seen.replace(true)) {
            NEST_ONCE.with(|flag| flag.set(false));
            NESTED_GRAPH.with(|graph| {
                let mut graph = graph.borrow_mut();
                let graph = graph.as_mut().expect("nested graph");
                graph.observe(7, 1u64);
                assert_eq!(graph.commit_state, crate::graph::CommitState::Ready);
            });
        }
        current + 1.0
    }
}

#[test]
fn nested_observation_preserves_outer_count() {
    let config = (5.0, 3, None);
    let mut baseline: GvGraph<u64, f64, 8> = checked_fixture(config.0, config.1, config.2);
    baseline.observe(42, NestedObservation);
    let expected = baseline.consistency_evidence.count;
    NESTED_GRAPH.with(|slot| *slot.borrow_mut() = Some(checked_fixture(5, 3, None)));
    let mut outer: GvGraph<u64, f64, 8> = checked_fixture(config.0, config.1, config.2);
    FIRST_ACCUMULATION_SEEN.with(|seen| seen.set(false));
    NEST_ONCE.with(|flag| flag.set(true));
    outer.observe(42, NestedObservation);
    assert_eq!(outer.consistency_evidence.count, expected);
    NESTED_GRAPH.with(|slot| {
        let nested = slot.borrow_mut().take().expect("nested graph");
        assert_eq!(nested.total_sum(), 1);
    });
}

#[test]
fn nested_count_scope_restores_after_unwind() {
    let outer = crate::rounding_count::Scope::begin();
    crate::rounding_count::stage();
    let interrupted = std::panic::catch_unwind(|| {
        let _inner = crate::rounding_count::Scope::begin();
        crate::rounding_count::stage();
        panic!("interrupted nested count");
    });
    assert!(interrupted.is_err());
    assert!(matches!(
        crate::rounding_count::pending(),
        crate::rounding_count::PendingCount::Count(1)
    ));
    crate::rounding_count::stage();
    assert_eq!(outer.finish(), Some(2));
}

#[test]
fn nested_count_scope_restores_after_completion() {
    let outer = crate::rounding_count::Scope::begin();
    crate::rounding_count::stage();
    let inner = crate::rounding_count::Scope::begin();
    crate::rounding_count::stage();
    crate::rounding_count::stage();
    assert_eq!(inner.finish(), Some(2));
    assert!(matches!(
        crate::rounding_count::pending(),
        crate::rounding_count::PendingCount::Count(1)
    ));
    crate::rounding_count::stage();
    assert_eq!(outer.finish(), Some(2));
}

#[test]
fn diagnostic_folds_do_not_advance_mutation_count() {
    let scope = crate::rounding_count::Scope::begin();
    let evidence = crate::traits::consistency::fresh_float_evidence();
    let values = [
        crate::traits::consistency::Tracked::leaf_for_test(1.0f64),
        crate::traits::consistency::Tracked::leaf_for_test(2.0f64),
    ];
    let mut report = InvariantReport::default();
    crate::invariants::assess_tracked_fold(
        "diagnostic fold",
        values,
        crate::traits::consistency::Tracked::leaf_for_test(3.0f64),
        &evidence,
        RelationKind::Sum,
        &mut report,
    );
    assert_eq!(scope.finish(), Some(0));
}

#[test]
fn sparse_reference_unavailability_is_indeterminate() {
    use crate::tests::traits::SparseExact;
    use crate::traits::consistency::{Tracked, erased};

    let check = |parts: [SparseExact; 3], actual: SparseExact| {
        let mut report = InvariantReport::default();
        crate::invariants::assess_tracked_fold(
            "sparse reference",
            parts.map(Tracked::leaf_for_test),
            Tracked::leaf_for_test(actual),
            &erased(),
            RelationKind::Sum,
            &mut report,
        );
        report
    };
    let complete = check([SparseExact(1), SparseExact(3), SparseExact(3)], SparseExact(7));
    assert_eq!(complete.assessments[0].outcome, ConsistencyOutcome::Equal);

    let unavailable = check([SparseExact(3), SparseExact(3), SparseExact(1)], SparseExact(7));
    assert_eq!(unavailable.violations, Vec::<String>::new());
    assert!(matches!(
        &unavailable.assessments[0].outcome,
        ConsistencyOutcome::Indeterminate(reason) if reason == "checked addition is not representable"
    ));
    assert_eq!(unavailable.assessments[0].site, "sparse reference");

    let mismatch = check([SparseExact(1), SparseExact(3), SparseExact(3)], SparseExact(8));
    assert_eq!(mismatch.assessments[0].outcome, ConsistencyOutcome::Mismatch);
    assert!(mismatch.violations[0].starts_with("sparse reference:"));
}

#[cfg(debug_assertions)]
#[test]
fn scalar_reference_unavailability_is_indeterminate() {
    use crate::tests::traits::SparseExact;

    let mut report = InvariantReport::default();
    crate::invariants::assess_fold(
        "scalar sparse reference",
        [SparseExact(3), SparseExact(3), SparseExact(1)],
        SparseExact(7),
        &crate::traits::consistency::erased(),
        RelationKind::Sum,
        &mut report,
    );
    assert_eq!(report.violations, Vec::<String>::new());
    assert!(matches!(
        &report.assessments[0].outcome,
        ConsistencyOutcome::Indeterminate(reason) if reason == "checked addition is not representable"
    ));
}

#[test]
fn signed_replacement_survives_unavailable_reference_order() {
    assert_eq!(
        checked_fold([Thirds(0), Thirds(i64::MAX), Thirds(-i64::MAX)]).unwrap().0,
        Thirds(0)
    );
    let current = crate::traits::checked_replacement(Thirds(0), Thirds(0), Thirds(1));
    assert_eq!(current, Some(Thirds(1)));
    assert_eq!(
        checked_fold([Thirds(1), Thirds(-i64::MAX), Thirds(i64::MAX)]).unwrap().0,
        current.unwrap()
    );
    assert_eq!(
        checked_fold([Thirds(1), Thirds(i64::MAX), Thirds(-i64::MAX)]),
        Err("checked addition is not representable".to_string())
    );

    let mut report = InvariantReport::default();
    crate::invariants::assess_tracked_fold(
        "signed reference",
        [Thirds(1), Thirds(i64::MAX), Thirds(-i64::MAX)].map(crate::traits::consistency::Tracked::leaf_for_test),
        crate::traits::consistency::Tracked::leaf_for_test(current.unwrap()),
        &crate::traits::consistency::erased(),
        RelationKind::Sum,
        &mut report,
    );
    assert_eq!(report.violations, Vec::<String>::new());
    assert!(matches!(
        &report.assessments[0].outcome,
        ConsistencyOutcome::Indeterminate(reason) if reason == "checked addition is not representable"
    ));
}

#[cfg(feature = "dynamic-contour-tracking")]
#[test]
fn unavailable_plateau_refold_interrupts_without_publication() {
    use crate::tests::traits::SparseExact;

    let mut graph: GvGraph<u64, SparseExact, 8> = checked_fixture(SparseExact(2), 3, None);
    graph.observe(42, SparseExact(3));
    let key = *graph.plateaus.keys().next().expect("plateau key");
    let before = graph.plateau_sum_pair(key).parts();
    let before_geometry = *graph.plateaus.get(&key).expect("plateau");
    let root = graph.gnodes.get(graph.g_root.index());
    let left = root.left.expect("split left child");
    let right = root.right.expect("split right child");
    assert_eq!(graph.commit_state, crate::graph::CommitState::Ready);

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        graph.with_test_mutation(|scope| {
            scope.arm();
            scope.gnodes.get_mut(left.index()).set_sum_center_for_test(SparseExact(2));
            scope.gnodes.get_mut(right.index()).set_sum_center_for_test(SparseExact(4));
            scope.plateau_basis = crate::plateau::PlateauBasis::new();
            scope.plateau_basis.insert(key, left);
            scope.plateau_basis.insert(key, right);
            scope.recompute_plateau(&key);
            scope.complete_borrowed();
        });
    }));
    let payload = result.expect_err("unrepresentable required fold must refuse");
    assert_eq!(
        panic_text(&*payload),
        "recompute_plateau: required current-basis fold is not representable"
    );
    assert_eq!(graph.commit_state, crate::graph::CommitState::Interrupted);
    assert_eq!(graph.plateau_sum_pair(key).parts(), before);
    assert_eq!(*graph.plateaus.get(&key).expect("plateau"), before_geometry);
}

#[test]
fn unavailable_g_fold_refuses_without_publishing_parent() {
    use crate::tests::traits::SparseExact;

    let mut graph: GvGraph<u64, SparseExact, 8> = checked_fixture(SparseExact(2), 3, None);
    graph.observe(42, SparseExact(3));
    let root = graph.g_root;
    let node = graph.gnodes.get(root.index());
    let left = node.left.expect("split left child");
    let right = node.right.expect("split right child");
    let parent_before = node.sum_pair().parts();
    assert_eq!(graph.commit_state, crate::graph::CommitState::Ready);

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        graph.with_test_mutation(|scope| {
            scope.arm();
            scope.gnodes.get_mut(left.index()).set_sum_center_for_test(SparseExact(2));
            scope.gnodes.get_mut(right.index()).set_sum_center_for_test(SparseExact(4));
            crate::gtree::recompute_g_sums(&mut scope.gnodes, root).unwrap_or_else(|error| error.panic_legacy());
            scope.complete_borrowed();
        });
    }));
    let payload = result.expect_err("unrepresentable G fold must refuse");
    assert_eq!(
        panic_text(&*payload),
        "graph repair refused: required G fold is not representable"
    );
    assert_eq!(graph.gnodes.get(root.index()).sum_pair().parts(), parent_before);
    assert_eq!(graph.commit_state, crate::graph::CommitState::Interrupted);
}

#[test]
fn unavailable_v_fold_refuses_without_publishing_parent() {
    use crate::tests::traits::SparseExact;
    use crate::vnode::VKind;

    let mut graph: GvGraph<u64, SparseExact, 8> = checked_fixture(SparseExact(2), 3, None);
    graph.observe(42, SparseExact(3));
    let root = graph.v_root.expect("split creates a structural root");
    let VKind::Structural { children, .. } = &graph.vnodes.get(root.index()).kind else {
        panic!("split root must be structural");
    };
    let target = (0..children.len())
        .map(|index| children.get(index).0)
        .find(|&id| matches!(graph.vnodes.get(id.index()).kind, VKind::Structural { .. }))
        .expect("split creates a child structural node");
    let VKind::Structural { children, .. } = &graph.vnodes.get(target.index()).kind else {
        unreachable!("selected child is structural");
    };
    let left = children.get(0).0;
    let right = children.get(1).0;
    let before = graph.vnodes.get(target.index()).intensity_pair().parts();
    let cached_before = [children.intensity_pair(0).parts(), children.intensity_pair(1).parts()];

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        graph.with_test_mutation(|scope| {
            scope.arm();
            scope
                .vnodes
                .get_mut(left.index())
                .set_intensity_pair(crate::traits::consistency::Tracked::leaf_for_test(SparseExact(3)));
            scope
                .vnodes
                .get_mut(right.index())
                .set_intensity_pair(crate::traits::consistency::Tracked::leaf_for_test(SparseExact(3)));
            crate::vtree::recompute_structural_intensity(&mut scope.vnodes, target);
            scope.complete_borrowed();
        });
    }));
    let payload = result.expect_err("unrepresentable V fold must refuse");
    assert_eq!(
        panic_text(&*payload),
        "graph repair refused: required V fold is not representable"
    );
    let node = graph.vnodes.get(target.index());
    assert_eq!(node.intensity_pair().parts(), before);
    let VKind::Structural { children, .. } = &node.kind else {
        unreachable!("target remains structural");
    };
    assert_eq!(
        [children.intensity_pair(0).parts(), children.intensity_pair(1).parts()],
        cached_before
    );
    assert_eq!(graph.commit_state, crate::graph::CommitState::Interrupted);
}

#[test]
fn checked_v_production_counts_each_performed_add() {
    use crate::vnode::VKind;

    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    graph.observe(42, 10.0);
    let root = graph.v_root.expect("split creates a structural root");
    let VKind::Structural { children, .. } = &graph.vnodes.get(root.index()).kind else {
        panic!("split root must be structural");
    };
    let target = (0..children.len())
        .map(|index| children.get(index).0)
        .find(|&id| matches!(graph.vnodes.get(id.index()).kind, VKind::Structural { .. }))
        .expect("split creates a child structural node");
    let count_scope = crate::rounding_count::Scope::begin();
    crate::vtree::recompute_structural_intensity(&mut graph.vnodes, target);
    assert_eq!(count_scope.finish(), Some(2));
    let VKind::Structural { children, .. } = &graph.vnodes.get(target.index()).kind else {
        unreachable!("target remains structural");
    };
    for index in 0..children.len() {
        assert_eq!(
            children.intensity_pair(index).parts(),
            graph.vnodes.get(children.get(index).0.index()).intensity_pair().parts()
        );
    }
}

thread_local! {
    static STRUCTURAL_CHECKED_ADDS: Cell<u32> = const { Cell::new(0) };
}

macro_rules! structural_probe {
    ($name:ident, $addition:ty, $difference:ty) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
        struct $name(u64);

        impl Accumulator for $name {
            type Consistency = Opaque;
            type Addition = $addition;
            type Difference = $difference;
            const DOMAIN: ValueDomain = ValueDomain::NonNegative;

            fn zero() -> Self {
                Self(0)
            }
            fn add(self, right: Self) -> Self {
                Self(self.0.checked_add(right.0).expect("test sum fits"))
            }
            fn checked_add(self, right: Self) -> Option<Self> {
                STRUCTURAL_CHECKED_ADDS.with(|count| count.set(count.get() + 1));
                self.0.checked_add(right.0).map(Self)
            }
            fn sub(self, right: Self) -> Self {
                Self(self.0.checked_sub(right.0).expect("test difference fits"))
            }
            fn checked_sub(self, right: Self) -> Option<Self> {
                self.0.checked_sub(right.0).map(Self)
            }
        }
    };
}

structural_probe!(
    FullyQualifiedStructural,
    crate::ExactCancellativeAddition,
    crate::ExactRepresentedDifference
);
structural_probe!(AdditionOnlyStructural, crate::ExactCancellativeAddition, crate::Unspecified);
structural_probe!(
    DifferenceOnlyStructural,
    crate::Unspecified,
    crate::ExactRepresentedDifference
);
structural_probe!(UnqualifiedStructural, crate::Unspecified, crate::Unspecified);

fn assert_structural_regrouping<V: Accumulator>(first: V, second: V, total: V, expected_adds: u32) {
    use std::sync::atomic::AtomicU32;

    use crate::arena::Arena;
    use crate::handle::{GSlotPointer, VSlotPointer};
    use crate::traits::consistency::Tracked;
    use crate::vnode::{PackedChildren, VKind, VNode};

    let mut nodes = Arena::new();
    let make_entry = |nodes: &mut Arena<VNode<V>>, value: V| {
        VSlotPointer::from_index(
            nodes
                .alloc(VNode {
                    intensity: Tracked::leaf_for_test(value),
                    parent: None,
                    cached_depth: AtomicU32::new(1),
                    kind: VKind::Entry {
                        gnode: GSlotPointer::from_index(0),
                        is_exposed: true,
                        is_evictable: true,
                    },
                })
                .0,
        )
    };
    let first_id = make_entry(&mut nodes, first);
    let second_id = make_entry(&mut nodes, second);
    let root = VSlotPointer::from_index(
        nodes
            .alloc(VNode {
                intensity: Tracked::leaf_for_test(total),
                parent: None,
                cached_depth: AtomicU32::new(0),
                kind: VKind::Structural {
                    children: PackedChildren::new_2_pairs(
                        (first_id, nodes.get(first_id.index()).intensity_pair()),
                        (second_id, nodes.get(second_id.index()).intensity_pair()),
                    ),
                    has_evictable: true,
                },
            })
            .0,
    );
    nodes.get_mut(first_id.index()).parent = Some(root);
    nodes.get_mut(second_id.index()).parent = Some(root);

    STRUCTURAL_CHECKED_ADDS.with(|count| count.set(0));
    crate::vtree::refold_to_root(&mut nodes, root);
    assert_eq!(nodes.get(root.index()).intensity_value(), total);
    assert_eq!(STRUCTURAL_CHECKED_ADDS.with(Cell::get), expected_adds);
}

#[test]
fn structural_regrouping_uses_addition_declaration() {
    assert_structural_regrouping(
        FullyQualifiedStructural(1),
        FullyQualifiedStructural(2),
        FullyQualifiedStructural(3),
        0,
    );
    assert_structural_regrouping(
        AdditionOnlyStructural(1),
        AdditionOnlyStructural(2),
        AdditionOnlyStructural(3),
        0,
    );
    assert_structural_regrouping(
        DifferenceOnlyStructural(1),
        DifferenceOnlyStructural(2),
        DifferenceOnlyStructural(3),
        2,
    );
    assert_structural_regrouping(
        UnqualifiedStructural(1),
        UnqualifiedStructural(2),
        UnqualifiedStructural(3),
        2,
    );
}

#[test]
fn plateau_reference_rebuild_reports_unavailable_fold() {
    use crate::tests::traits::SparseExact;
    use crate::{BasisEdge, Endpoint};

    let entries = [
        (BasisEdge(Endpoint::Value(0_u64)), 1, 0, Endpoint::Value(1), SparseExact(3)),
        (BasisEdge(Endpoint::Value(1_u64)), 1, 1, Endpoint::Value(2), SparseExact(3)),
        (BasisEdge(Endpoint::Value(2_u64)), 1, 2, Endpoint::Value(3), SparseExact(1)),
    ];
    let (rebuilt, unavailable) = GvGraph::<u64, SparseExact, 8>::merge_plateau_entries(entries.to_vec());
    let key = BasisEdge(Endpoint::Value(0));
    assert_eq!(unavailable.into_iter().collect::<Vec<_>>(), vec![key]);
    let plateau = rebuilt.get(&key).expect("reference geometry survives an unavailable sum");
    assert_eq!(plateau.start, 0);
    assert_eq!(plateau.end, Endpoint::Value(3));
}

#[cfg(all(debug_assertions, feature = "dynamic-contour-tracking"))]
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
struct HoleExactOpaque(u64);

#[cfg(all(debug_assertions, feature = "dynamic-contour-tracking"))]
impl Accumulator for HoleExactOpaque {
    type Consistency = Opaque;
    type Addition = crate::ExactCancellativeAddition;
    type Difference = crate::ExactRepresentedDifference;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;

    fn zero() -> Self {
        Self(0)
    }
    fn add(self, other: Self) -> Self {
        self.checked_add(other).expect("test sum is represented")
    }
    fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).filter(|&value| value != 6).map(Self)
    }
    fn sub(self, other: Self) -> Self {
        self.checked_sub(other).expect("test difference is represented")
    }
    fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).filter(|&value| value != 6).map(Self)
    }
}

#[cfg(all(debug_assertions, feature = "dynamic-contour-tracking"))]
impl Inspectable for HoleExactOpaque {
    fn to_f64_approx(self) -> f64 {
        <u64 as Inspectable>::to_f64_approx(self.0)
    }
    fn from_f64(value: f64) -> Self {
        Self(<u64 as Inspectable>::from_f64(value))
    }
}

#[cfg(all(debug_assertions, feature = "dynamic-contour-tracking"))]
#[test]
fn mirror_check_reports_unavailable_reference_without_violation() {
    let mut graph: GvGraph<u64, HoleExactOpaque, 16> = checked_fixture(HoleExactOpaque(25), 8, None);
    for coord in 0..512_u64 {
        graph.observe(coord, HoleExactOpaque(30));
    }
    for index in 0..128_u64 {
        graph.observe((index * 3) % 512, HoleExactOpaque(30));
    }
    let key = crate::plateau::BasisEdge(crate::Endpoint::Value(18));
    let mut members: Vec<_> = graph.plateau_basis.basis_elements(&key).iter().copied().collect();
    members.sort_by_key(|id| graph.gnodes.get(id.index()).lo);
    assert_eq!(members.len(), 3);
    for (&id, sum) in members.iter().zip([3, 3, 1]) {
        graph.gnodes.get_mut(id.index()).set_sum_center_for_test(HoleExactOpaque(sum));
    }

    let report = graph.inspect_plateau_mirror_for_test();
    assert!(report.violations.is_empty(), "{report:?}");
    assert!(report.assessments.iter().any(|finding| {
        finding.site == "C13"
            && finding.context.contains("Value(18)")
            && matches!(
                &finding.outcome,
                ConsistencyOutcome::Indeterminate(reason) if reason == "checked addition is not representable"
            )
    }));
}

#[cfg(feature = "dynamic-contour-tracking")]
#[test]
fn decay_plateau_refold_refuses_unavailable_sum() {
    use crate::tests::traits::SparseExact;

    let mut graph: GvGraph<u64, SparseExact, 8> = checked_fixture(SparseExact(2), 3, None);
    graph.observe(42, SparseExact(3));
    let key = *graph.plateaus.keys().next().expect("plateau key");
    let before = graph.plateau_sum_pair(key).parts();
    let root = graph.gnodes.get(graph.g_root.index());
    let left = root.left.expect("split left child");
    let right = root.right.expect("split right child");

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        graph.with_test_mutation(|scope| {
            scope.arm();
            scope.gnodes.get_mut(left.index()).set_sum_center_for_test(SparseExact(2));
            scope.gnodes.get_mut(right.index()).set_sum_center_for_test(SparseExact(4));
            scope.plateau_basis = crate::plateau::PlateauBasis::new();
            scope.plateau_basis.insert(key, left);
            scope.plateau_basis.insert(key, right);
            scope.plateau_recompute_sums("sparse decay fold");
            scope.complete_borrowed();
        });
    }));
    let payload = result.expect_err("unrepresentable decay fold must refuse");
    assert_eq!(
        panic_text(&*payload),
        "plateau_recompute_sums: required plateau fold is not representable"
    );
    assert_eq!(graph.commit_state, crate::graph::CommitState::Interrupted);
    assert_eq!(graph.plateau_sum_pair(key).parts(), before);
}

#[cfg(feature = "dynamic-contour-tracking")]
#[test]
fn normalization_refuses_unavailable_sweep() {
    use crate::tests::traits::SparseExact;

    let mut graph: GvGraph<u64, SparseExact, 8> = checked_fixture(SparseExact(2), 3, None);
    graph.observe(42, SparseExact(3));
    let key = *graph.plateaus.keys().next().expect("plateau key");
    let before = graph.plateau_sum_pair(key).parts();
    let root = graph.gnodes.get(graph.g_root.index());
    let left = root.left.expect("split left child");
    let right = root.right.expect("split right child");

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        graph.with_test_mutation(|scope| {
            scope.arm();
            scope.gnodes.get_mut(left.index()).set_sum_center_for_test(SparseExact(2));
            scope.gnodes.get_mut(right.index()).set_sum_center_for_test(SparseExact(4));
            scope.plateau_basis = crate::plateau::PlateauBasis::new();
            scope.plateau_basis.insert(key, left);
            scope.plateau_basis.insert(key, right);
            scope.plateaus_dirty = true;
            scope.normalize_plateaus();
            scope.complete_borrowed();
        });
    }));
    let payload = result.expect_err("unrepresentable normalization must refuse");
    assert_eq!(
        panic_text(&*payload),
        "normalize_plateaus: required plateau fold is not representable"
    );
    assert_eq!(graph.commit_state, crate::graph::CommitState::Interrupted);
    assert_eq!(graph.plateau_sum_pair(key).parts(), before);
}

// Preserve the exact graph storage fields for the footprint assertion.
struct ExactGraphStorage<C: crate::Coordinate, V: Accumulator, E> {
    _commit_state: crate::graph::CommitState,
    _consistency_evidence: E,
    _gnodes: crate::arena::Arena<crate::gnode::GNode<C, V>>,
    _vnodes: crate::arena::Arena<crate::vnode::VNode<V>>,
    _g_root: crate::handle::GSlotPointer,
    _v_root: Option<crate::handle::VSlotPointer>,
    _committed_limits: std::sync::Arc<crate::config::LimitState>,
    _split_threshold: V,
    _violations: Vec<crate::handle::VSlotPointer>,
    _node_count: u32,
    _terminal_count: u32,
    _mutation_diagnostics: crate::graph::MutationDiagnosticsState,
    _live_depth_create: u32,
    #[cfg(feature = "dynamic-contour-tracking")]
    _plateaus: std::collections::BTreeMap<crate::BasisEdge<C>, crate::Plateau<C, V>>,
    #[cfg(feature = "dynamic-contour-tracking")]
    _pending_p_i4: Vec<(crate::handle::GSlotPointer, crate::BasisEdge<C>)>,
    #[cfg(feature = "dynamic-contour-tracking")]
    _plateau_basis: crate::plateau::PlateauBasis<C>,
    #[cfg(feature = "dynamic-contour-tracking")]
    _plateaus_dirty: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, PartialOrd, Ord)]
struct Thirds(i64);

impl Accumulator for Thirds {
    type Consistency = Exact;
    type Addition = crate::ExactCancellativeAddition;
    type Difference = crate::ExactRepresentedDifference;
    const DOMAIN: ValueDomain = ValueDomain::Signed;
    fn zero() -> Self {
        Self(0)
    }
    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
    fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }
    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }
    fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
struct Approx(u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
struct OpaqueFloat(f64);

impl Accumulator for OpaqueFloat {
    type Consistency = Opaque;
    type Addition = crate::Unspecified;
    type Difference = crate::Unspecified;
    const DOMAIN: ValueDomain = ValueDomain::Signed;

    fn zero() -> Self {
        Self(0.0)
    }

    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }

    fn checked_add(self, other: Self) -> Option<Self> {
        Some(self.add(other))
    }

    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }

    fn checked_sub(self, other: Self) -> Option<Self> {
        Some(self.sub(other))
    }
}

impl Inspectable for OpaqueFloat {
    fn to_f64_approx(self) -> f64 {
        self.0
    }

    fn from_f64(value: f64) -> Self {
        Self(value)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, PartialOrd)]
struct RoundedGap(u8);

impl Accumulator for RoundedGap {
    type Consistency = Opaque;
    type Addition = crate::Unspecified;
    type Difference = crate::Unspecified;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;

    fn zero() -> Self {
        Self(0)
    }

    fn add(self, other: Self) -> Self {
        self.checked_add(other).expect("test sum is represented")
    }

    fn checked_add(self, other: Self) -> Option<Self> {
        if (self.0, other.0) == (4, 1) || (self.0, other.0) == (1, 4) {
            Some(Self(4))
        } else {
            self.0.checked_add(other.0).filter(|sum| *sum <= 7).map(Self)
        }
    }

    fn sub(self, other: Self) -> Self {
        self.checked_sub(other).expect("test difference is represented")
    }

    fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }
}

impl Inspectable for RoundedGap {
    fn to_f64_approx(self) -> f64 {
        f64::from(self.0)
    }

    fn from_f64(value: f64) -> Self {
        (0u8..=7)
            .find(|&integer| f64::from(integer).to_bits() == value.to_bits())
            .map(Self)
            .expect("test value has a rounded representation")
    }
}

#[test]
fn absorption_refold_refuses_unavailable_current_grouping() {
    let mut graph: GvGraph<u64, RoundedGap, 8> = checked_fixture(RoundedGap(1), 3, None);
    graph.observe(42, RoundedGap(3));
    graph.split_threshold = RoundedGap(7);
    graph.observe(200, RoundedGap(1));
    graph.observe(42, RoundedGap(4));
    let root = graph.g_root;
    let child = graph.gnodes.get(root.index()).left.expect("left child");
    let entry = graph.gnodes.get(child.index()).entry.expect("left entry");
    let prior = graph.gnodes.get(root.index()).sum_pair();
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        graph.with_test_mutation(|scope| counted_evict_tip(scope, entry));
    }));
    let payload = outcome.expect_err("current G grouping must refuse");
    assert_eq!(
        panic_text(&*payload),
        "graph repair refused: required G fold is not representable"
    );
    assert_eq!(graph.commit_state, crate::graph::CommitState::Interrupted);
    assert_eq!(graph.gnodes.get(root.index()).sum_pair().parts(), prior.parts());
}

fn check_opaque_absorption_path(deposit: f64, receiving_changes: bool) {
    let mut graph: GvGraph<u64, OpaqueFloat, 8> = checked_fixture(OpaqueFloat(5.0), 3, None);
    graph.observe(200, OpaqueFloat(10.0));
    graph.observe(42, OpaqueFloat(1e16));
    graph.split_threshold = OpaqueFloat(1e20);
    graph.observe(10, OpaqueFloat(deposit));
    graph.observe(100, OpaqueFloat(1.0));

    let root = graph.g_root;
    let parent = graph.gnodes.get(root.index()).left.expect("left branch");
    let child = graph.gnodes.get(parent.index()).left.expect("left terminal");
    let entry = graph.gnodes.get(child.index()).entry.expect("left entry");
    let parent_entry = graph.gnodes.get(parent.index()).entry.expect("receiving entry");
    let receiving_before = graph.vnodes.get(parent_entry.index()).intensity_value();
    let root_before = graph.gnodes.get(root.index()).sum_value();
    let mut previous_v_path = Vec::new();
    let mut cursor = Some(parent_entry);
    while let Some(id) = cursor {
        let node = graph.vnodes.get(id.index());
        previous_v_path.push((id, node.intensity_value()));
        cursor = node.parent;
    }
    graph.with_test_mutation(|scope| counted_evict_tip(scope, entry));

    let current_fold = |id: crate::handle::GSlotPointer| {
        let node = graph.gnodes.get(id.index());
        let child_sum = |id: Option<crate::handle::GSlotPointer>| {
            id.map_or_else(OpaqueFloat::zero, |id| graph.gnodes.get(id.index()).sum_value())
        };
        node.own_value().add(child_sum(node.left).add(child_sum(node.right)))
    };
    assert_eq!(graph.gnodes.get(parent.index()).sum_value(), current_fold(parent));
    assert_eq!(graph.gnodes.get(root.index()).sum_value(), current_fold(root));
    if !receiving_changes {
        assert_ne!(
            graph.gnodes.get(root.index()).sum_value(),
            root_before,
            "ancestor must follow its current operands"
        );
    }
    assert_eq!(
        graph.vnodes.get(parent_entry.index()).intensity_value(),
        graph.gnodes.get(parent.index()).own_value()
    );
    if receiving_changes {
        assert_ne!(
            graph.vnodes.get(parent_entry.index()).intensity_value(),
            receiving_before,
            "the receiving V entry must publish its deposited value"
        );
    }
    let mut changed_v_ancestor = false;
    let mut cursor = Some(parent_entry);
    while let Some(id) = cursor {
        let node = graph.vnodes.get(id.index());
        if let crate::vnode::VKind::Structural { children, .. } = &node.kind {
            let mut current = OpaqueFloat::zero();
            for index in 0..children.len() {
                let child = children.get(index).0;
                let authoritative = graph.vnodes.get(child.index()).intensity_pair();
                assert_eq!(
                    children.intensity_pair(index).parts(),
                    authoritative.parts(),
                    "V cache copies its current child"
                );
                current = current.add(authoritative.parts().0);
            }
            assert_eq!(node.intensity_value(), current, "V ancestor follows its current children");
            changed_v_ancestor |= previous_v_path
                .iter()
                .any(|&(prior_id, prior)| prior_id == id && prior != current);
        }
        cursor = node.parent;
    }
    if !receiving_changes {
        assert!(changed_v_ancestor, "at least one surviving V ancestor must change");
    }
    #[cfg(feature = "dynamic-contour-tracking")]
    for (&key, plateau) in &graph.plateaus {
        let expected = graph
            .plateau_basis
            .basis_elements(&key)
            .iter()
            .fold(OpaqueFloat::zero(), |sum, &id| {
                sum.add(graph.gnodes.get(id.index()).sum_value())
            });
        assert_eq!(plateau.sum, expected, "plateau must follow its current basis");
    }
}

#[test]
fn opaque_absorption_refolds_current_paths() {
    check_opaque_absorption_path(1.0, false);
    check_opaque_absorption_path(4.0, true);
}

struct SignedAbsorptionFixture {
    graph: GvGraph<u64, SignedF64, 8>,
    receiver_g: crate::handle::GSlotPointer,
    receiver: crate::handle::VSlotPointer,
    departing: crate::handle::VSlotPointer,
    nephew: crate::handle::VSlotPointer,
    root: crate::handle::VSlotPointer,
}

fn signed_absorption_gnodes<const M: usize>(
    values: &[f64; M],
) -> (
    crate::arena::Arena<crate::gnode::GNode<u64, SignedF64>>,
    Vec<crate::handle::GSlotPointer>,
) {
    use crate::arena::Arena;
    use crate::gnode::{GNode, OwnSlot};
    use crate::handle::GSlotPointer;
    use crate::traits::consistency::Tracked;

    let mut gnodes = Arena::new();
    let mut gids = Vec::new();
    for (depth, &own) in values.iter().enumerate() {
        let total: f64 = values[depth..].iter().sum();
        let id = GSlotPointer::from_index(
            gnodes
                .alloc(GNode {
                    lo: 0_u64,
                    depth: u32::try_from(depth).expect("fixed spatial depth fits"),
                    sum: Tracked::leaf_for_test(SignedF64(total)),
                    own: OwnSlot::zero(),
                    left: None,
                    right: None,
                    parent: gids.last().copied(),
                    entry: None,
                })
                .0,
        );
        gnodes.get_mut(id.index()).set_own_value(SignedF64(own));
        if let Some(&prior) = gids.last() {
            gnodes.get_mut(prior.index()).left = Some(id);
        }
        gids.push(id);
    }
    (gnodes, gids)
}

struct SignedVLayout {
    vnodes: crate::arena::Arena<crate::vnode::VNode<SignedF64>>,
    receiver: crate::handle::VSlotPointer,
    departing: crate::handle::VSlotPointer,
    nephew: crate::handle::VSlotPointer,
    root: crate::handle::VSlotPointer,
}

fn signed_absorption_vnodes(
    gnodes: &mut crate::arena::Arena<crate::gnode::GNode<u64, SignedF64>>,
    gids: &[crate::handle::GSlotPointer],
    values: &[f64; 9],
) -> SignedVLayout {
    use std::sync::atomic::{AtomicU32, Ordering};

    use crate::arena::Arena;
    use crate::handle::VSlotPointer;
    use crate::traits::consistency::Tracked;
    use crate::vnode::{PackedChildren, VKind, VNode};

    let mut vnodes = Arena::new();
    let mut entries = Vec::new();
    for (&gnode, &value) in gids.iter().zip(values.iter()) {
        let entry = VSlotPointer::from_index(
            vnodes
                .alloc(VNode {
                    intensity: Tracked::leaf_for_test(SignedF64(value)),
                    parent: None,
                    cached_depth: AtomicU32::new(0),
                    kind: VKind::Entry {
                        gnode,
                        is_exposed: true,
                        is_evictable: gnodes.get(gnode.index()).is_terminal(),
                    },
                })
                .0,
        );
        gnodes.get_mut(gnode.index()).entry = Some(entry);
        entries.push(entry);
    }
    let mut pair = |left: VSlotPointer, right: VSlotPointer| {
        let left_pair = vnodes.get(left.index()).intensity_pair();
        let right_pair = vnodes.get(right.index()).intensity_pair();
        let is_evictable = |id: VSlotPointer| match &vnodes.get(id.index()).kind {
            VKind::Entry { is_evictable, .. } => *is_evictable,
            VKind::Structural { has_evictable, .. } => *has_evictable,
        };
        let has_evictable = is_evictable(left) || is_evictable(right);
        let parent = VSlotPointer::from_index(
            vnodes
                .alloc(VNode {
                    intensity: left_pair.add(right_pair),
                    parent: None,
                    cached_depth: AtomicU32::new(0),
                    kind: VKind::Structural {
                        children: PackedChildren::new_2_pairs((left, left_pair), (right, right_pair)),
                        has_evictable,
                    },
                })
                .0,
        );
        vnodes.get_mut(left.index()).parent = Some(parent);
        vnodes.get_mut(right.index()).parent = Some(parent);
        parent
    };
    let terminal_sibling = entries[0];
    let e40 = entries[1];
    let e20 = entries[2];
    let e10 = entries[3];
    let e5 = entries[4];
    let nephew = entries[5];
    let nephew_sibling = entries[6];
    let receiver = entries[7];
    let departing = entries[8];
    let nephew_parent = pair(nephew, nephew_sibling);
    let receiving_sibling = pair(receiver, nephew_parent);
    let w4 = pair(receiving_sibling, e5);
    let w3 = pair(w4, e10);
    let w2 = pair(w3, e20);
    let receiving_branch = pair(w2, e40);
    let departing_branch = pair(departing, terminal_sibling);
    let root = pair(departing_branch, receiving_branch);
    let mut stack = vec![(root, 0)];
    while let Some((id, depth)) = stack.pop() {
        vnodes.get(id.index()).cached_depth.store(depth, Ordering::Relaxed);
        if let VKind::Structural { children, .. } = &vnodes.get(id.index()).kind {
            stack.extend(children.iter().map(|(child, _)| (child, depth + 1)));
        }
    }
    SignedVLayout {
        vnodes,
        receiver,
        departing,
        nephew,
        root,
    }
}

fn signed_absorption_fixture(values: [f64; 9]) -> SignedAbsorptionFixture {
    let (mut gnodes, gids) = signed_absorption_gnodes(&values);

    let SignedVLayout {
        vnodes,
        receiver,
        departing,
        nephew,
        root,
    } = signed_absorption_vnodes(&mut gnodes, &gids, &values);
    let mut graph: GvGraph<u64, SignedF64, 8> = checked_fixture(SignedF64(1.0), 3, None);
    graph.gnodes = gnodes;
    graph.vnodes = vnodes;
    graph.g_root = gids[0];
    graph.v_root = Some(root);
    graph.node_count = u32::try_from(gids.len()).expect("fixed spatial population fits");
    graph.terminal_count = 1;
    #[cfg(feature = "dynamic-contour-tracking")]
    {
        use crate::plateau::{BasisEdge, PlateauBasis, basis_edge_of};

        let plateaus = graph.build_plateaus();
        graph.replace_plateau_values_for_test(plateaus);
        graph.plateau_basis = PlateauBasis::new();
        let keys: Vec<_> = graph.plateaus.keys().copied().collect();
        for &gid in &gids {
            let gnode = graph.gnodes.get(gid.index());
            let edge = if gnode.is_terminal() {
                BasisEdge(crate::Endpoint::Value(gnode.lo))
            } else {
                basis_edge_of(gnode, 8)
            };
            let key = keys
                .iter()
                .rev()
                .find(|&&key| key <= edge)
                .copied()
                .expect("plateau covers basis edge");
            graph.plateau_basis.insert(key, gid);
        }
    }
    graph.violations = crate::rebalance::find_violated_nodes(&graph.vnodes);
    let (numerical, structural) = crate::invariants::check_coherence_parts(&graph);
    assert!(structural.is_empty(), "the G and V links are coherent: {structural:?}");
    assert!(
        numerical.violations.is_empty(),
        "the stored values are coherent: {numerical:?}"
    );

    SignedAbsorptionFixture {
        graph,
        receiver_g: gids[7],
        receiver,
        departing,
        nephew,
        root,
    }
}

fn signed_removal_vnodes<const M: usize>(
    gnodes: &mut crate::arena::Arena<crate::gnode::GNode<u64, SignedF64>>,
    gids: &[crate::handle::GSlotPointer],
    values: &[f64; M],
    collapse_survivor: bool,
) -> (
    crate::arena::Arena<crate::vnode::VNode<SignedF64>>,
    crate::handle::VSlotPointer,
    crate::handle::VSlotPointer,
    crate::handle::VSlotPointer,
) {
    use std::sync::atomic::{AtomicU32, Ordering};

    use crate::arena::Arena;
    use crate::handle::VSlotPointer;
    use crate::traits::consistency::Tracked;
    use crate::vnode::{PackedChildren, VKind, VNode};

    assert_eq!(M, if collapse_survivor { 4 } else { 5 });
    let mut vnodes = Arena::new();
    let mut entries = Vec::new();
    for (&gnode, &value) in gids.iter().zip(values.iter()) {
        let entry = VSlotPointer::from_index(
            vnodes
                .alloc(VNode {
                    intensity: Tracked::leaf_for_test(SignedF64(value)),
                    parent: None,
                    cached_depth: AtomicU32::new(0),
                    kind: VKind::Entry {
                        gnode,
                        is_exposed: true,
                        is_evictable: gnodes.get(gnode.index()).is_terminal(),
                    },
                })
                .0,
        );
        gnodes.get_mut(gnode.index()).entry = Some(entry);
        entries.push(entry);
    }
    let mut pair = |left: VSlotPointer, right: VSlotPointer| {
        let left_pair = vnodes.get(left.index()).intensity_pair();
        let right_pair = vnodes.get(right.index()).intensity_pair();
        let parent = VSlotPointer::from_index(
            vnodes
                .alloc(VNode {
                    intensity: left_pair.add(right_pair),
                    parent: None,
                    cached_depth: AtomicU32::new(0),
                    kind: VKind::Structural {
                        children: PackedChildren::new_2_pairs((left, left_pair), (right, right_pair)),
                        has_evictable: true,
                    },
                })
                .0,
        );
        vnodes.get_mut(left.index()).parent = Some(parent);
        vnodes.get_mut(right.index()).parent = Some(parent);
        parent
    };
    let victim = entries[M - 1];
    let (root, candidate) = if collapse_survivor {
        let sole = entries[1];
        let p = pair(victim, sole);
        let g = pair(p, entries[2]);
        (pair(g, entries[0]), sole)
    } else {
        let c = pair(victim, entries[2]);
        let p = pair(c, entries[1]);
        let g = pair(p, entries[3]);
        (pair(g, entries[0]), p)
    };
    let mut stack = vec![(root, 0)];
    while let Some((id, depth)) = stack.pop() {
        vnodes.get(id.index()).cached_depth.store(depth, Ordering::Relaxed);
        if let VKind::Structural { children, .. } = &vnodes.get(id.index()).kind {
            stack.extend(children.iter().map(|(child, _)| (child, depth + 1)));
        }
    }
    (vnodes, root, victim, candidate)
}

fn signed_removal_fixture<const M: usize>(
    values: [f64; M],
    collapse_survivor: bool,
) -> (
    GvGraph<u64, SignedF64, 8>,
    crate::handle::VSlotPointer,
    crate::handle::VSlotPointer,
) {
    let (mut gnodes, gids) = signed_absorption_gnodes(&values);
    let (vnodes, root, victim, candidate) = signed_removal_vnodes(&mut gnodes, &gids, &values, collapse_survivor);
    let mut graph: GvGraph<u64, SignedF64, 8> = checked_fixture(SignedF64(1.0), 3, None);
    graph.gnodes = gnodes;
    graph.vnodes = vnodes;
    graph.g_root = gids[0];
    graph.v_root = Some(root);
    graph.node_count = u32::try_from(gids.len()).expect("fixed spatial population fits");
    graph.terminal_count = 1;
    #[cfg(feature = "dynamic-contour-tracking")]
    {
        use crate::plateau::{BasisEdge, PlateauBasis, basis_edge_of};

        let plateaus = graph.build_plateaus();
        graph.replace_plateau_values_for_test(plateaus);
        graph.plateau_basis = PlateauBasis::new();
        let keys: Vec<_> = graph.plateaus.keys().copied().collect();
        for &gid in &gids {
            let gnode = graph.gnodes.get(gid.index());
            let edge = if gnode.is_terminal() {
                BasisEdge(crate::Endpoint::Value(gnode.lo))
            } else {
                basis_edge_of(gnode, 8)
            };
            let key = keys
                .iter()
                .rev()
                .find(|&&key| key <= edge)
                .copied()
                .expect("plateau covers basis edge");
            graph.plateau_basis.insert(key, gid);
        }
    }
    graph.violations = crate::rebalance::find_violated_nodes(&graph.vnodes);
    let (numerical, structural) = crate::invariants::check_coherence_parts(&graph);
    assert!(structural.is_empty(), "the G and V links are coherent: {structural:?}");
    assert!(
        numerical.violations.is_empty(),
        "the stored values are coherent: {numerical:?}"
    );
    (graph, victim, candidate)
}

fn signed_split_fixture() -> (
    GvGraph<u64, SignedF64, 8>,
    crate::handle::GSlotPointer,
    crate::handle::VSlotPointer,
) {
    use std::sync::atomic::{AtomicU32, Ordering};

    use crate::arena::Arena;
    use crate::handle::VSlotPointer;
    use crate::traits::consistency::Tracked;
    use crate::vnode::{PackedChildren, VKind, VNode};

    let (mut gnodes, gids) = signed_absorption_gnodes(&[-1.0, 6.0, -8.0]);
    gnodes.get_mut(gids[0].index()).right = Some(gids[2]);
    gnodes.get_mut(gids[1].index()).left = None;
    gnodes.get_mut(gids[1].index()).set_sum_center_for_test(SignedF64(6.0));
    gnodes.get_mut(gids[2].index()).parent = Some(gids[0]);
    gnodes.get_mut(gids[2].index()).lo = 128;
    gnodes.get_mut(gids[2].index()).depth = 1;

    let mut vnodes = Arena::new();
    let mut entries = Vec::new();
    for (&gnode, value) in gids.iter().zip([-1.0, 6.0, -8.0]) {
        let id = VSlotPointer::from_index(
            vnodes
                .alloc(VNode {
                    intensity: Tracked::leaf_for_test(SignedF64(value)),
                    parent: None,
                    cached_depth: AtomicU32::new(0),
                    kind: VKind::Entry {
                        gnode,
                        is_exposed: gnode != gids[0],
                        is_evictable: gnode != gids[0],
                    },
                })
                .0,
        );
        gnodes.get_mut(gnode.index()).entry = Some(id);
        entries.push(id);
    }
    let mut pair = |left: VSlotPointer, right: VSlotPointer| {
        let left_pair = vnodes.get(left.index()).intensity_pair();
        let right_pair = vnodes.get(right.index()).intensity_pair();
        let parent = VSlotPointer::from_index(
            vnodes
                .alloc(VNode {
                    intensity: left_pair.add(right_pair),
                    parent: None,
                    cached_depth: AtomicU32::new(0),
                    kind: VKind::Structural {
                        children: PackedChildren::new_2_pairs((left, left_pair), (right, right_pair)),
                        has_evictable: true,
                    },
                })
                .0,
        );
        vnodes.get_mut(left.index()).parent = Some(parent);
        vnodes.get_mut(right.index()).parent = Some(parent);
        parent
    };
    let p = pair(entries[1], entries[2]);
    let root = pair(entries[0], p);
    let mut stack = vec![(root, 0)];
    while let Some((id, depth)) = stack.pop() {
        vnodes.get(id.index()).cached_depth.store(depth, Ordering::Relaxed);
        if let VKind::Structural { children, .. } = &vnodes.get(id.index()).kind {
            stack.extend(children.iter().map(|(child, _)| (child, depth + 1)));
        }
    }
    let mut graph: GvGraph<u64, SignedF64, 8> = checked_fixture(SignedF64(1.0), 3, None);
    graph.gnodes = gnodes;
    graph.vnodes = vnodes;
    graph.g_root = gids[0];
    graph.v_root = Some(root);
    graph.node_count = 3;
    graph.terminal_count = 2;
    #[cfg(feature = "dynamic-contour-tracking")]
    {
        use crate::plateau::PlateauBasis;

        let plateaus = graph.build_plateaus();
        graph.replace_plateau_values_for_test(plateaus);
        graph.plateau_basis = PlateauBasis::new();
        let keys: Vec<_> = graph.plateaus.keys().copied().collect();
        for key in keys {
            graph.plateau_basis.insert(key, gids[0]);
        }
    }
    let (numerical, structural) = crate::invariants::check_coherence_parts(&graph);
    assert!(
        numerical.violations.is_empty(),
        "signed split stores coherent values: {numerical:?}"
    );
    assert!(structural.is_empty(), "signed split stores coherent links: {structural:?}");
    (graph, gids[1], entries[1])
}

#[test]
fn signed_split_queues_newborn_structural_violation() {
    let (mut graph, target, receiving_entry) = signed_split_fixture();
    let old_len = graph.vnodes.slot_len();
    graph.violations = crate::rebalance::find_violated_nodes(&graph.vnodes);
    assert!(
        graph.violations.contains(&receiving_entry),
        "receiving entry is queued before splitting"
    );
    {
        crate::rebalance::with_queue_oracle(|| {
            graph.with_test_mutation(|scope| {
                crate::split::attempt_split(scope, target);
                let graph = &mut **scope;
                let new_entries = graph.gnodes.get(target.index());
                let left = new_entries.left.expect("split creates left child");
                let newborn = graph
                    .vnodes
                    .get(graph.gnodes.get(left.index()).entry.expect("child has an entry").index())
                    .parent
                    .expect("new entries have a structural parent");
                assert!(newborn.index() >= old_len, "newborn did not occupy a prior queued slot");
                assert!(
                    crate::rebalance::is_violated(&graph.vnodes, newborn),
                    "newborn structural node violates its negative uncle"
                );
                assert!(
                    graph.violations.contains(&newborn),
                    "newborn structural violation is queued before drain"
                );
                scope.complete_borrowed();
            });
        });
    }
}

struct SplitDependencyFixture<V: Accumulator + Inspectable> {
    graph: GvGraph<u64, V, 8>,
    target: crate::handle::GSlotPointer,
    parent: crate::handle::VSlotPointer,
    ancestor: crate::handle::VSlotPointer,
    nephews: [crate::handle::VSlotPointer; 2],
    sibling_children: [crate::handle::VSlotPointer; 2],
}

const SPLIT_DEPENDENCY_VALUES: [f64; 7] = [0.0, 0.0, 0.0, 6.0, 4.0, 5.0, 6.0];

fn split_dependency_gnodes<V: Accumulator + Inspectable>() -> (
    crate::arena::Arena<crate::gnode::GNode<u64, V>>,
    Vec<crate::handle::GSlotPointer>,
) {
    use crate::arena::Arena;
    use crate::gnode::{GNode, OwnSlot};
    use crate::handle::GSlotPointer;
    use crate::traits::consistency::Tracked;

    let mut gnodes = Arena::new();
    let mut gids = Vec::new();
    for ((lo, depth, parent), own) in [
        (0, 0, None),
        (0, 1, Some(0)),
        (128, 1, Some(0)),
        (0, 2, Some(1)),
        (64, 2, Some(1)),
        (128, 2, Some(2)),
        (192, 2, Some(2)),
    ]
    .into_iter()
    .zip(SPLIT_DEPENDENCY_VALUES)
    {
        let id = GSlotPointer::from_index(
            gnodes
                .alloc(GNode {
                    lo,
                    depth,
                    sum: Tracked::leaf_for_test(V::from_f64(own)),
                    own: OwnSlot::zero(),
                    left: None,
                    right: None,
                    parent: parent.map(|index| gids[index]),
                    entry: None,
                })
                .0,
        );
        gnodes.get_mut(id.index()).set_own_value(V::from_f64(own));
        gids.push(id);
    }
    for (parent, left, right, sum) in [(0, 1, 2, 21.0), (1, 3, 4, 10.0), (2, 5, 6, 11.0)] {
        let node = gnodes.get_mut(gids[parent].index());
        node.left = Some(gids[left]);
        node.right = Some(gids[right]);
        node.set_sum_center_for_test(V::from_f64(sum));
    }
    (gnodes, gids)
}

fn split_dependency_fixture<V: Accumulator + Inspectable>() -> SplitDependencyFixture<V> {
    use std::sync::atomic::{AtomicU32, Ordering};

    use crate::arena::Arena;
    use crate::handle::VSlotPointer;
    use crate::traits::consistency::Tracked;
    use crate::vnode::{PackedChildren, VKind, VNode};

    let mut graph: GvGraph<u64, V, 8> = checked_fixture(V::from_f64(1.0), 8, None);
    let (mut gnodes, gids) = split_dependency_gnodes::<V>();

    let mut vnodes = Arena::new();
    let mut entries = Vec::new();
    for (index, &gnode) in gids.iter().enumerate() {
        let id = VSlotPointer::from_index(
            vnodes
                .alloc(VNode {
                    intensity: Tracked::leaf_for_test(V::from_f64(SPLIT_DEPENDENCY_VALUES[index])),
                    parent: None,
                    cached_depth: AtomicU32::new(0),
                    kind: VKind::Entry {
                        gnode,
                        is_exposed: index >= 3,
                        is_evictable: index >= 3,
                    },
                })
                .0,
        );
        gnodes.get_mut(gnode.index()).entry = Some(id);
        entries.push(id);
    }
    let mut pair = |left: VSlotPointer, right: VSlotPointer| {
        let left_pair = vnodes.get(left.index()).intensity_pair();
        let right_pair = vnodes.get(right.index()).intensity_pair();
        let evictable = |id: VSlotPointer| match &vnodes.get(id.index()).kind {
            VKind::Entry { is_evictable, .. } => *is_evictable,
            VKind::Structural { has_evictable, .. } => *has_evictable,
        };
        let id = VSlotPointer::from_index(
            vnodes
                .alloc(VNode {
                    intensity: left_pair.add(right_pair),
                    parent: None,
                    cached_depth: AtomicU32::new(0),
                    kind: VKind::Structural {
                        children: PackedChildren::new_2_pairs((left, left_pair), (right, right_pair)),
                        has_evictable: evictable(left) || evictable(right),
                    },
                })
                .0,
        );
        vnodes.get_mut(left.index()).parent = Some(id);
        vnodes.get_mut(right.index()).parent = Some(id);
        id
    };
    let sibling = pair(entries[2], entries[4]);
    let parent = pair(entries[3], sibling);
    let uncle = pair(entries[5], entries[6]);
    let ancestor = pair(parent, uncle);
    let quiet = pair(entries[0], entries[1]);
    let root = pair(quiet, ancestor);
    let mut stack = vec![(root, 0)];
    while let Some((id, depth)) = stack.pop() {
        vnodes.get(id.index()).cached_depth.store(depth, Ordering::Relaxed);
        if let VKind::Structural { children, .. } = &vnodes.get(id.index()).kind {
            stack.extend(children.iter().map(|(child, _)| (child, depth + 1)));
        }
    }
    graph.gnodes = gnodes;
    graph.vnodes = vnodes;
    graph.g_root = gids[0];
    graph.v_root = Some(root);
    graph.node_count = 7;
    graph.terminal_count = 4;
    #[cfg(feature = "dynamic-contour-tracking")]
    {
        use crate::plateau::PlateauBasis;

        let plateaus = graph.build_plateaus();
        graph.replace_plateau_values_for_test(plateaus);
        graph.plateau_basis = PlateauBasis::new();
        let keys: Vec<_> = graph.plateaus.keys().copied().collect();
        for key in keys {
            graph.plateau_basis.insert(key, gids[0]);
        }
    }
    let (numerical, structural) = crate::invariants::check_coherence_parts(&graph);
    assert!(
        numerical.violations.is_empty(),
        "split fixture stores coherent values: {numerical:?}"
    );
    assert!(structural.is_empty(), "split fixture stores coherent links: {structural:?}");
    graph.violations = crate::rebalance::find_violated_nodes(&graph.vnodes);
    SplitDependencyFixture {
        graph,
        target: gids[3],
        parent,
        ancestor,
        nephews: [entries[5], entries[6]],
        sibling_children: [entries[2], entries[4]],
    }
}

fn split_with_oracle<V: Accumulator + Inspectable>(fixture: &mut SplitDependencyFixture<V>) {
    {
        crate::rebalance::with_queue_oracle(|| {
            fixture.graph.with_test_mutation(|scope| {
                crate::split::attempt_split(scope, fixture.target);
                scope.complete_borrowed();
            });
        });
    }
}

#[test]
fn rounded_split_visits_refold_path_and_nephews() {
    let mut fixture = split_dependency_fixture::<f64>();
    let before = fixture.graph.vnodes.get(fixture.parent.index()).intensity_pair().parts();
    crate::rebalance::take_repair_refold_visits();
    split_with_oracle(&mut fixture);
    let after = fixture.graph.vnodes.get(fixture.parent.index()).intensity_pair().parts();
    assert_eq!(before.0, after.0, "split keeps the enclosing center");
    assert_ne!(before.1, after.1, "zero addition widens the enclosing radius");
    let visits = crate::rebalance::take_repair_refold_visits();
    assert!(visits.contains(&fixture.parent), "split revisits the changed parent evidence");
    assert!(
        visits.contains(&fixture.ancestor),
        "split revisits the enclosing path evidence"
    );
    for nephew in fixture.nephews {
        assert!(visits.contains(&nephew), "split revisits each off-path nephew");
    }
    let (numerical, structural) = crate::invariants::check_coherence_parts(&fixture.graph);
    assert!(
        numerical.violations.is_empty(),
        "split copies completed numerical pairs: {numerical:?}"
    );
    assert!(structural.is_empty(), "split retains coherent links: {structural:?}");
}

#[test]
fn opaque_split_visits_refold_path_and_nephews() {
    let mut fixture = split_dependency_fixture::<OpaqueFloat>();
    crate::rebalance::take_repair_refold_visits();
    split_with_oracle(&mut fixture);
    let visits = crate::rebalance::take_repair_refold_visits();
    assert!(visits.contains(&fixture.parent), "opaque split revisits its parent");
    assert!(visits.contains(&fixture.ancestor), "opaque split revisits its enclosing path");
    for nephew in fixture.nephews {
        assert!(visits.contains(&nephew), "opaque split revisits each off-path nephew");
    }
}

#[test]
fn catalytic_split_visits_structural_sibling_children() {
    let mut fixture = split_dependency_fixture::<f64>();
    crate::rebalance::take_current_candidate_visits();
    split_with_oracle(&mut fixture);
    let visits = crate::rebalance::take_current_candidate_visits();
    for child in fixture.sibling_children {
        assert!(visits.contains(&child), "split revisits each structural sibling child");
    }
}

fn signed_ternary_removal_fixture() -> (
    GvGraph<u64, SignedF64, 8>,
    crate::handle::VSlotPointer,
    crate::handle::VSlotPointer,
) {
    use std::sync::atomic::Ordering;

    use crate::vnode::{PackedChildren, VKind};

    let (mut graph, victim, path_node) = signed_removal_fixture([15.0, 0.0, 20.0, 0.0, -10.0], false);
    let (former_child, sibling) = match &graph.vnodes.get(path_node.index()).kind {
        VKind::Structural { children, .. } => (children.get(0).0, children.get(1).0),
        VKind::Entry { .. } => panic!("path node must be structural"),
    };
    let other = match &graph.vnodes.get(former_child.index()).kind {
        VKind::Structural { children, .. } => children.get(1).0,
        VKind::Entry { .. } => panic!("former child must be structural"),
    };
    let pair = |id: crate::handle::VSlotPointer| graph.vnodes.get(id.index()).intensity_pair();
    let children = PackedChildren::new_3_pairs((victim, pair(victim)), (other, pair(other)), (sibling, pair(sibling)));
    if let VKind::Structural { children: stored, .. } = &mut graph.vnodes.get_mut(path_node.index()).kind {
        *stored = children;
    }
    for id in [victim, other] {
        let node = graph.vnodes.get_mut(id.index());
        node.parent = Some(path_node);
        node.cached_depth.store(3, Ordering::Relaxed);
    }
    graph
        .vnodes
        .try_dealloc(former_child.index())
        .expect("removed structural slot is occupied");
    graph.violations = crate::rebalance::find_violated_nodes(&graph.vnodes);
    let (numerical, structural) = crate::invariants::check_coherence_parts(&graph);
    assert!(structural.is_empty(), "the three-child links are coherent: {structural:?}");
    assert!(
        numerical.violations.is_empty(),
        "the three-child values are coherent: {numerical:?}"
    );
    (graph, victim, path_node)
}

#[test]
fn signed_removal_queues_raised_path_node_without_capture() {
    let (mut graph, victim, path_node) = signed_removal_fixture([15.0, 0.0, 20.0, 0.0, -10.0], false);
    assert!(!crate::rebalance::is_violated(&graph.vnodes, path_node));
    crate::rebalance::with_queue_oracle(|| graph.with_test_mutation(|scope| counted_evict_tip(scope, victim)));
    assert!(crate::rebalance::is_violated(&graph.vnodes, path_node));
    assert!(graph.violations.contains(&path_node), "the raised path node must be queued");
}

#[test]
fn signed_collapse_queues_survivor_without_capture() {
    let (mut graph, victim, survivor) = signed_removal_fixture([5.0, 20.0, 25.0, -1.0], true);
    assert!(!crate::rebalance::is_violated(&graph.vnodes, survivor));
    crate::rebalance::with_queue_oracle(|| graph.with_test_mutation(|scope| counted_evict_tip(scope, victim)));
    assert!(crate::rebalance::is_violated(&graph.vnodes, survivor));
    assert!(graph.violations.contains(&survivor), "the reparented survivor must be queued");
}

#[test]
fn signed_ternary_removal_queues_raised_path_node_without_capture() {
    let (mut graph, victim, path_node) = signed_ternary_removal_fixture();
    assert!(!crate::rebalance::is_violated(&graph.vnodes, path_node));
    crate::rebalance::with_queue_oracle(|| graph.with_test_mutation(|scope| counted_evict_tip(scope, victim)));
    assert!(crate::rebalance::is_violated(&graph.vnodes, path_node));
    assert!(
        graph.violations.contains(&path_node),
        "the three-to-two path node must be queued"
    );
    assert!(crate::rebalance::queue_oracle_events().contains(&"three-to-two removal"));
}

#[test]
fn rounded_removal_visits_changed_path_evidence_without_capture() {
    let (mut graph, victim, path_node) = signed_removal_fixture([25.0, 0.0, 20.0, 0.0, 1e-16], false);
    let before = graph.vnodes.get(path_node.index()).intensity_pair().parts();
    crate::rebalance::take_repair_refold_visits();
    crate::rebalance::with_queue_oracle(|| graph.with_test_mutation(|scope| counted_evict_tip(scope, victim)));
    let after = graph.vnodes.get(path_node.index()).intensity_pair().parts();
    assert_eq!(before.0, after.0, "the rounded removal keeps the path center");
    assert_ne!(before.1, after.1, "the path evidence changes");
    assert!(
        crate::rebalance::take_repair_refold_visits().contains(&path_node),
        "removal must revisit the path evidence"
    );
}

#[test]
fn zero_child_removal_visits_path_without_capture() {
    let (mut graph, victim, path_node) = signed_removal_fixture([25.0, 0.0, 20.0, 0.0, 0.0], false);
    crate::rebalance::take_repair_refold_visits();
    crate::rebalance::with_queue_oracle(|| graph.with_test_mutation(|scope| counted_evict_tip(scope, victim)));
    assert!(crate::rebalance::queue_oracle_events().contains(&"zero absorption"));
    assert!(
        crate::rebalance::take_repair_refold_visits().contains(&path_node),
        "zero transfer still needs its removal path visit"
    );
}

#[test]
fn signed_absorption_queues_distant_receiving_nephew() {
    let SignedAbsorptionFixture {
        mut graph,
        receiver_g,
        departing,
        nephew,
        root,
        ..
    } = signed_absorption_fixture([42.0, 40.0, 20.0, 10.0, 5.0, 2.0, 0.0, 3.0, -2.0]);
    assert!(!graph.violations.contains(&nephew), "the distant nephew starts satisfied");
    assert_eq!(graph.vnodes.get(root.index()).intensity_value(), SignedF64(120.0));

    crate::rebalance::with_queue_oracle(|| {
        graph.with_test_mutation(|scope| counted_evict_tip(scope, departing));
    });
    assert_eq!(graph.gnodes.get(receiver_g.index()).own_value(), SignedF64(1.0));
    assert!(crate::rebalance::is_violated(&graph.vnodes, nephew));
    assert!(
        graph.violations.contains(&nephew),
        "absorption must queue the distant receiving nephew"
    );
}

#[test]
fn rounded_absorption_visits_evidence_nephew() {
    let SignedAbsorptionFixture {
        mut graph,
        receiver_g,
        receiver,
        departing,
        nephew,
        root,
    } = signed_absorption_fixture([42.0, 40.0, 20.0, 10.0, 5.0, 2.0, 0.0, 3.0, 1e-16]);
    let before_receiver = graph.vnodes.get(receiver.index()).intensity_pair().parts();
    let before_root = graph.vnodes.get(root.index()).intensity_pair().parts();
    crate::rebalance::take_repair_refold_visits();
    crate::rebalance::with_queue_oracle(|| {
        graph.with_test_mutation(|scope| counted_evict_tip(scope, departing));
    });
    let after_receiver = graph.vnodes.get(receiver.index()).intensity_pair().parts();
    let after_root = graph
        .vnodes
        .get(graph.v_root.expect("surviving root").index())
        .intensity_pair()
        .parts();
    assert_eq!(
        before_receiver.0, after_receiver.0,
        "the rounded deposit keeps the receiving center"
    );
    assert_eq!(graph.gnodes.get(receiver_g.index()).own_value(), SignedF64(3.0));
    assert_eq!(before_root.0, after_root.0, "the rounded deposit keeps the total center");
    assert_ne!(before_root.1, after_root.1, "the retained evidence changes");
    assert!(
        crate::rebalance::take_repair_refold_visits().contains(&nephew),
        "a rounded receiving refold visits its off-path nephew"
    );
}

#[test]
fn opaque_contraction_refolds_current_children() {
    use std::sync::atomic::AtomicU32;

    use crate::arena::Arena;
    use crate::handle::{GSlotPointer, VSlotPointer};
    use crate::traits::consistency::Tracked;
    use crate::vnode::{PackedChildren, VKind, VNode};

    let mut nodes = Arena::new();
    let make_entry = |nodes: &mut Arena<VNode<OpaqueFloat>>, value: f64| {
        VSlotPointer::from_index(
            nodes
                .alloc(VNode {
                    intensity: Tracked::leaf_for_test(OpaqueFloat(value)),
                    parent: None,
                    cached_depth: AtomicU32::new(1),
                    kind: VKind::Entry {
                        gnode: GSlotPointer::from_index(0),
                        is_exposed: true,
                        is_evictable: true,
                    },
                })
                .0,
        )
    };
    let first = make_entry(&mut nodes, 1e16);
    let second = make_entry(&mut nodes, -1e16);
    let third = make_entry(&mut nodes, 1.0);
    let root = VSlotPointer::from_index(
        nodes
            .alloc(VNode {
                intensity: Tracked::leaf_for_test(OpaqueFloat(1.0)),
                parent: None,
                cached_depth: AtomicU32::new(0),
                kind: VKind::Structural {
                    children: PackedChildren::new_3_pairs(
                        (first, nodes.get(first.index()).intensity_pair()),
                        (second, nodes.get(second.index()).intensity_pair()),
                        (third, nodes.get(third.index()).intensity_pair()),
                    ),
                    has_evictable: true,
                },
            })
            .0,
    );
    for id in [first, second, third] {
        nodes.get_mut(id.index()).parent = Some(root);
    }

    let merged = crate::rebalance::contract(&mut nodes, root);
    let VKind::Structural { children, .. } = &nodes.get(root.index()).kind else {
        unreachable!("contraction preserves a structural root");
    };
    let merged_index = children.find_index(merged).expect("new structural child is cached");
    assert_eq!(
        children.intensity_pair(merged_index).parts(),
        nodes.get(merged.index()).intensity_pair().parts()
    );
    assert_eq!(nodes.get(merged.index()).intensity_value(), OpaqueFloat(-1e16));
    assert_eq!(nodes.get(root.index()).intensity_value(), OpaqueFloat(0.0));
}

#[test]
fn opaque_regrouping_preserves_new_repair_candidate() {
    use std::sync::atomic::AtomicU32;

    use crate::arena::Arena;
    use crate::handle::{GSlotPointer, VSlotPointer};
    use crate::traits::consistency::Tracked;
    use crate::vnode::{PackedChildren, VKind, VNode};

    let mut nodes = Arena::new();
    let entry = |nodes: &mut Arena<VNode<OpaqueFloat>>, value: f64| {
        VSlotPointer::from_index(
            nodes
                .alloc(VNode {
                    intensity: Tracked::leaf_for_test(OpaqueFloat(value)),
                    parent: None,
                    cached_depth: AtomicU32::new(2),
                    kind: VKind::Entry {
                        gnode: GSlotPointer::from_index(0),
                        is_exposed: true,
                        is_evictable: true,
                    },
                })
                .0,
        )
    };
    let threatened = entry(&mut nodes, 0.5);
    let quiet = entry(&mut nodes, 0.0);
    let large = entry(&mut nodes, 1e16);
    let negative = entry(&mut nodes, -1e16);
    let small = entry(&mut nodes, 1.0);

    let structural = |nodes: &mut Arena<VNode<OpaqueFloat>>, children: PackedChildren<OpaqueFloat>, total: f64| {
        VSlotPointer::from_index(
            nodes
                .alloc(VNode {
                    intensity: Tracked::leaf_for_test(OpaqueFloat(total)),
                    parent: None,
                    cached_depth: AtomicU32::new(1),
                    kind: VKind::Structural {
                        children,
                        has_evictable: true,
                    },
                })
                .0,
        )
    };
    let shielded_children = PackedChildren::new_2_pairs(
        (threatened, nodes.get(threatened.index()).intensity_pair()),
        (quiet, nodes.get(quiet.index()).intensity_pair()),
    );
    let shielded = structural(&mut nodes, shielded_children, 0.5);
    let changing_children = PackedChildren::new_3_pairs(
        (large, nodes.get(large.index()).intensity_pair()),
        (negative, nodes.get(negative.index()).intensity_pair()),
        (small, nodes.get(small.index()).intensity_pair()),
    );
    let changing = structural(&mut nodes, changing_children, 1.0);
    let root = VSlotPointer::from_index(
        nodes
            .alloc(VNode {
                intensity: Tracked::leaf_for_test(OpaqueFloat(1.5)),
                parent: None,
                cached_depth: AtomicU32::new(0),
                kind: VKind::Structural {
                    children: PackedChildren::new_2_pairs(
                        (shielded, nodes.get(shielded.index()).intensity_pair()),
                        (changing, nodes.get(changing.index()).intensity_pair()),
                    ),
                    has_evictable: true,
                },
            })
            .0,
    );
    for id in [threatened, quiet] {
        nodes.get_mut(id.index()).parent = Some(shielded);
    }
    for id in [large, negative, small] {
        nodes.get_mut(id.index()).parent = Some(changing);
    }
    nodes.get_mut(shielded.index()).parent = Some(root);
    nodes.get_mut(changing.index()).parent = Some(root);

    assert!(!crate::rebalance::is_violated(&nodes, threatened));
    let mut pending = crate::rebalance::find_violated_nodes(&nodes);
    assert!(!pending.contains(&threatened), "the off-path nephew starts satisfied");
    crate::rebalance::try_contract_and_schedule(&mut nodes, changing, &mut pending).expect("contraction is addressable");
    assert!(crate::rebalance::is_violated(&nodes, threatened));
    assert!(pending.contains(&threatened), "refolded uncle must queue the off-path nephew");
    crate::rebalance::with_queue_oracle(|| crate::rebalance::assert_producer_queue_coverage(&nodes, &pending));
}

#[test]
fn opaque_contraction_visits_heaviest_children() {
    use std::sync::atomic::AtomicU32;

    use crate::arena::Arena;
    use crate::handle::{GSlotPointer, VSlotPointer};
    use crate::traits::consistency::Tracked;
    use crate::vnode::{PackedChildren, VKind, VNode};

    let mut nodes = Arena::new();
    let entry = |nodes: &mut Arena<VNode<OpaqueFloat>>, value: f64| {
        VSlotPointer::from_index(
            nodes
                .alloc(VNode {
                    intensity: Tracked::leaf_for_test(OpaqueFloat(value)),
                    parent: None,
                    cached_depth: AtomicU32::new(2),
                    kind: VKind::Entry {
                        gnode: GSlotPointer::from_index(0),
                        is_exposed: true,
                        is_evictable: true,
                    },
                })
                .0,
        )
    };
    let threatened = entry(&mut nodes, 3.0);
    let quiet = entry(&mut nodes, 2.0);
    let positive = entry(&mut nodes, 4.0);
    let negative = entry(&mut nodes, -10.0);
    let heaviest = VSlotPointer::from_index(
        nodes
            .alloc(VNode {
                intensity: Tracked::leaf_for_test(OpaqueFloat(5.0)),
                parent: None,
                cached_depth: AtomicU32::new(1),
                kind: VKind::Structural {
                    children: PackedChildren::new_2_pairs(
                        (threatened, nodes.get(threatened.index()).intensity_pair()),
                        (quiet, nodes.get(quiet.index()).intensity_pair()),
                    ),
                    has_evictable: true,
                },
            })
            .0,
    );
    for id in [threatened, quiet] {
        nodes.get_mut(id.index()).parent = Some(heaviest);
    }
    let parent = VSlotPointer::from_index(
        nodes
            .alloc(VNode {
                intensity: Tracked::leaf_for_test(OpaqueFloat(0.0)),
                parent: None,
                cached_depth: AtomicU32::new(0),
                kind: VKind::Structural {
                    children: PackedChildren::new_3_pairs(
                        (heaviest, nodes.get(heaviest.index()).intensity_pair()),
                        (positive, nodes.get(positive.index()).intensity_pair()),
                        (negative, nodes.get(negative.index()).intensity_pair()),
                    ),
                    has_evictable: true,
                },
            })
            .0,
    );
    for id in [heaviest, positive, negative] {
        nodes.get_mut(id.index()).parent = Some(parent);
    }
    assert!(!crate::rebalance::is_violated(&nodes, threatened));

    let mut pending = crate::rebalance::find_violated_nodes(&nodes);
    let merged =
        crate::rebalance::try_contract_and_schedule(&mut nodes, parent, &mut pending).expect("contraction is addressable");
    assert_eq!(nodes.get(merged.index()).intensity_value(), OpaqueFloat(-6.0));
    assert!(crate::rebalance::is_violated(&nodes, threatened));
    assert!(
        pending.contains(&threatened),
        "contraction must visit the heaviest child's child"
    );
    crate::rebalance::with_queue_oracle(|| crate::rebalance::assert_producer_queue_coverage(&nodes, &pending));
}

#[test]
fn rounded_contraction_visits_evidence_refold() {
    use std::sync::atomic::AtomicU32;

    use crate::arena::Arena;
    use crate::handle::{GSlotPointer, VSlotPointer};
    use crate::traits::consistency::Tracked;
    use crate::vnode::{PackedChildren, VKind, VNode};

    let mut nodes = Arena::new();
    let mut leaves = Vec::new();
    for value in [1.0, 2.0, 3.0] {
        leaves.push(VSlotPointer::from_index(
            nodes
                .alloc(VNode {
                    intensity: Tracked::leaf_for_test(value),
                    parent: None,
                    cached_depth: AtomicU32::new(1),
                    kind: VKind::Entry {
                        gnode: GSlotPointer::from_index(0),
                        is_exposed: true,
                        is_evictable: true,
                    },
                })
                .0,
        ));
    }
    let parent = VSlotPointer::from_index(
        nodes
            .alloc(VNode {
                intensity: Tracked::leaf_for_test(6.0),
                parent: None,
                cached_depth: AtomicU32::new(0),
                kind: VKind::Structural {
                    children: PackedChildren::new_3_pairs(
                        (leaves[0], nodes.get(leaves[0].index()).intensity_pair()),
                        (leaves[1], nodes.get(leaves[1].index()).intensity_pair()),
                        (leaves[2], nodes.get(leaves[2].index()).intensity_pair()),
                    ),
                    has_evictable: true,
                },
            })
            .0,
    );
    for leaf in leaves {
        nodes.get_mut(leaf.index()).parent = Some(parent);
    }
    let before = nodes.get(parent.index()).intensity_pair().parts();
    crate::rebalance::take_repair_refold_visits();
    crate::rebalance::try_contract_and_schedule(&mut nodes, parent, &mut Vec::new()).expect("contraction is addressable");
    let after = nodes.get(parent.index()).intensity_pair().parts();
    assert_eq!(before.0, after.0, "the refold keeps the center");
    assert_ne!(before.1, after.1, "the refold changes radius evidence");
    assert!(
        crate::rebalance::take_repair_refold_visits().contains(&parent),
        "a radius-only refold visits its changed path"
    );
}

impl Accumulator for Approx {
    type Consistency = Opaque;
    type Addition = crate::Unspecified;
    type Difference = crate::Unspecified;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;
    fn zero() -> Self {
        Self(0)
    }
    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
    fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }
    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }
    fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }
}

impl Inspectable for Approx {
    fn to_f64_approx(self) -> f64 {
        <u64 as Inspectable>::to_f64_approx(self.0)
    }
    fn from_f64(value: f64) -> Self {
        Self(<u64 as Inspectable>::from_f64(value))
    }
}

#[cfg(feature = "dynamic-contour-tracking")]
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
struct QualifiedOpaque(u64);

#[cfg(feature = "dynamic-contour-tracking")]
impl Accumulator for QualifiedOpaque {
    type Consistency = Opaque;
    type Addition = crate::ExactCancellativeAddition;
    type Difference = crate::ExactRepresentedDifference;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;

    fn zero() -> Self {
        Self(0)
    }
    fn add(self, other: Self) -> Self {
        Self(self.0.checked_add(other.0).expect("test sum fits"))
    }
    fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }
    fn sub(self, other: Self) -> Self {
        Self(self.0.checked_sub(other.0).expect("test difference fits"))
    }
    fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }
}

#[cfg(feature = "dynamic-contour-tracking")]
impl Inspectable for QualifiedOpaque {
    fn to_f64_approx(self) -> f64 {
        <u64 as Inspectable>::to_f64_approx(self.0)
    }
    fn from_f64(value: f64) -> Self {
        Self(<u64 as Inspectable>::from_f64(value))
    }
}

#[cfg(feature = "dynamic-contour-tracking")]
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
struct AdditionOnlyOpaque(QualifiedOpaque);

#[cfg(feature = "dynamic-contour-tracking")]
impl Accumulator for AdditionOnlyOpaque {
    type Consistency = Opaque;
    type Addition = crate::ExactCancellativeAddition;
    type Difference = crate::Unspecified;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;

    fn zero() -> Self {
        Self(QualifiedOpaque::zero())
    }
    fn add(self, other: Self) -> Self {
        Self(self.0.add(other.0))
    }
    fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }
    fn sub(self, other: Self) -> Self {
        Self(self.0.sub(other.0))
    }
    fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }
}

#[cfg(feature = "dynamic-contour-tracking")]
impl Inspectable for AdditionOnlyOpaque {
    fn to_f64_approx(self) -> f64 {
        self.0.to_f64_approx()
    }
    fn from_f64(value: f64) -> Self {
        Self(QualifiedOpaque::from_f64(value))
    }
}

#[cfg(feature = "dynamic-contour-tracking")]
#[derive(Clone, Copy, Debug)]
struct LowerOpaque(u64);

#[cfg(feature = "dynamic-contour-tracking")]
impl Observation<QualifiedOpaque> for LowerOpaque {
    fn accumulate(current: QualifiedOpaque, delta: Self) -> QualifiedOpaque {
        QualifiedOpaque(current.0.checked_sub(delta.0).expect("test difference fits"))
    }
}

#[derive(Clone, Copy, Debug)]
struct CheckedRemoval(u64);

impl Observation<u64> for CheckedRemoval {
    const ROUNDING_STAGES: Option<u32> = Some(1);

    fn accumulate(current: u64, delta: Self) -> u64 {
        current.checked_sub(delta.0).expect("removal fits the stored value")
    }
}

#[derive(Clone, Copy, Debug)]
struct CheckedFloatRemoval(f64);

impl Observation<f64> for CheckedFloatRemoval {
    fn accumulate(current: f64, delta: Self) -> f64 {
        assert!(current >= delta.0, "removal fits the stored value");
        current - delta.0
    }
}

#[test]
fn checked_float_removal_without_stages_does_not_accumulate_against_zero() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(100.0, 3, None);
    graph.observe(42, 10.0f64);
    let completed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        graph.observe(42, CheckedFloatRemoval(3.0));
    }));
    assert!(
        completed.is_ok(),
        "unstaged float removal must complete without zero accumulation"
    );
    assert_eq!(graph.gnodes.get(graph.g_root.index()).sum_value(), 7.0);
}

#[test]
fn checked_removal_does_not_accumulate_against_zero() {
    let mut graph: GvGraph<u64, u64, 8> = checked_fixture(100, 3, None);
    graph.observe(42, 10u64);
    let completed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        graph.observe(42, CheckedRemoval(3));
    }));
    assert!(
        completed.is_ok(),
        "valid checked removal must complete without zero accumulation"
    );
    assert_eq!(graph.gnodes.get(graph.g_root.index()).sum_value(), 7);
}

#[test]
fn narrowed_negative_zero_clears_plateau_history() {
    let mut graph: GvGraph<u64, f32, 8> = checked_fixture(100.0, 3, None);
    let least_positive = f64::from(f32::from_bits(1));
    graph.observe(42, least_positive);
    assert!(graph.consistency_evidence.plateau_history_ok);
    graph.observe(42, -least_positive / 2.0);
    assert_eq!(graph.gnodes.get(graph.g_root.index()).sum_value(), 0.0);
    assert!(!graph.consistency_evidence.plateau_history_ok);
}

#[cfg(feature = "dynamic-contour-tracking")]
#[test]
fn observation_plateaus_dispatch_on_declared_laws() {
    let mut exact: GvGraph<u64, QualifiedOpaque, 8> = checked_fixture(QualifiedOpaque(100), 3, None);
    exact.observe(42, QualifiedOpaque(5));
    crate::graph_plateau::take_observation_paths();
    exact.observe(42, QualifiedOpaque(3));
    assert_eq!(crate::graph_plateau::take_observation_paths(), (1, 0));
    assert_eq!(exact.plateaus().values().next().expect("plateau").sum, QualifiedOpaque(8));
    exact.observe(42, LowerOpaque(3));
    assert_eq!(crate::graph_plateau::take_observation_paths(), (1, 0));
    assert_eq!(exact.plateaus().values().next().expect("plateau").sum, QualifiedOpaque(5));

    let mut general: GvGraph<u64, Approx, 8> = checked_fixture(Approx(100), 3, None);
    general.observe(42, Approx(5));
    crate::graph_plateau::take_observation_paths();
    general.observe(42, Approx(3));
    assert_eq!(crate::graph_plateau::take_observation_paths(), (0, 1));
    assert_eq!(general.plateaus().values().next().expect("plateau").sum, Approx(8));

    let mut mixed: GvGraph<u64, AdditionOnlyOpaque, 8> = checked_fixture(AdditionOnlyOpaque(QualifiedOpaque(100)), 3, None);
    mixed.observe(42, AdditionOnlyOpaque(QualifiedOpaque(5)));
    crate::graph_plateau::take_observation_paths();
    mixed.observe(42, AdditionOnlyOpaque(QualifiedOpaque(3)));
    assert_eq!(crate::graph_plateau::take_observation_paths(), (0, 1));
    assert_eq!(
        mixed.plateaus().values().next().expect("plateau").sum,
        AdditionOnlyOpaque(QualifiedOpaque(8))
    );

    let mut rounded: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    rounded.observe(42, 2.0);
    crate::graph_plateau::take_observation_paths();
    rounded.observe(42, 1.0);
    assert_eq!(crate::graph_plateau::take_observation_paths(), (0, 1));
    assert_eq!(rounded.plateaus().values().next().expect("plateau").sum, 3.0);
}

#[cfg(feature = "dynamic-contour-tracking")]
#[test]
fn qualified_observation_replaces_multi_member_basis() {
    let mut graph: GvGraph<u64, QualifiedOpaque, 16> = checked_fixture(QualifiedOpaque(25), 8, None);
    for coord in 0..512_u64 {
        graph.observe(coord, QualifiedOpaque(30));
    }
    for index in 0..128_u64 {
        graph.observe((index * 3) % 512, QualifiedOpaque(30));
    }

    let key = crate::plateau::BasisEdge(crate::Endpoint::Value(18));
    let mut members: Vec<_> = graph.plateau_basis.basis_elements(&key).iter().copied().collect();
    members.sort_by_key(|id| graph.gnodes.get(id.index()).lo);
    assert_eq!(members.len(), 3);
    let unaffected = *graph
        .plateaus
        .keys()
        .find(|key| matches!(key.0, crate::Endpoint::Value(coord) if coord > 256))
        .expect("distant plateau");
    let unaffected_before = graph.plateaus[&unaffected].sum;
    let coord = graph.gnodes.get(members[1].index()).lo;
    let before_nodes = graph.node_count();
    graph.split_threshold = QualifiedOpaque(u64::MAX);

    for lower in [false, true] {
        crate::graph_plateau::take_observation_paths();
        crate::graph_plateau::take_basis_refold_visits();
        if lower {
            graph.observe(coord, LowerOpaque(3));
        } else {
            graph.observe(coord, QualifiedOpaque(3));
        }
        assert_eq!(crate::graph_plateau::take_observation_paths(), (1, 0));
        assert_eq!(crate::graph_plateau::take_basis_refold_visits(), 0);
        assert_eq!(graph.node_count(), before_nodes);
        assert_eq!(graph.plateaus[&unaffected].sum, unaffected_before);
        let current = graph
            .plateau_basis
            .basis_elements(&key)
            .iter()
            .fold(QualifiedOpaque::zero(), |sum, &id| {
                sum.add(graph.gnodes.get(id.index()).sum_value())
            });
        assert_eq!(graph.plateaus[&key].sum, current);
    }
}

#[cfg(feature = "dynamic-contour-tracking")]
#[test]
fn floating_observation_refolds_multi_member_basis() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    graph.observe(42, 10.0);
    graph.decay(graph.g_root(), 0.0, 0.0);
    graph.split_threshold = f64::INFINITY;
    let root = graph.gnodes.get(graph.g_root.index());
    let left = root.left.expect("split left child");
    let right = root.right.expect("split right child");
    let key = *graph.plateaus.keys().next().expect("plateau");
    // Expand the zero-own root's equivalent single basis expression into
    // both child contributions. This exercises an ordered multi-member fold;
    // the expansion is intentionally not the canonical minimal basis.
    graph.plateau_basis = crate::plateau::PlateauBasis::new();
    graph.plateau_basis.insert(key, left);
    graph.plateau_basis.insert(key, right);
    graph.recompute_plateau(&key);
    let members: Vec<_> = graph.plateau_basis.basis_elements(&key).iter().copied().collect();
    assert_eq!(members.len(), 2);
    assert!(
        members
            .iter()
            .all(|&id| graph.gnodes.get(id.index()).state() == crate::gnode::GState::Terminal)
    );
    let coords: Vec<_> = members.iter().take(2).map(|&id| graph.gnodes.get(id.index()).lo).collect();
    for (&id, &coord) in members.iter().zip(&coords).take(2) {
        assert_eq!(crate::gtree::route_to_receiver(&graph.gnodes, graph.g_root, coord, 8), id);
    }
    graph.observe(coords[0], 2f64.powi(53));
    graph.observe(coords[1], 1.0);
    let prior = graph.plateaus[&key].sum;
    assert_eq!(prior.to_bits(), 2f64.powi(53).to_bits());
    crate::graph_plateau::take_observation_paths();
    graph.observe(coords[1], 2.0);
    assert!(crate::graph_plateau::take_observation_paths().1 > 0);
    let expected = graph
        .plateau_basis
        .basis_elements(&key)
        .iter()
        .fold(0.0, |sum, id| sum + graph.gnodes.get(id.index()).sum_value());
    assert_eq!(graph.plateaus[&key].sum.to_bits(), expected.to_bits());
    assert_eq!(expected.to_bits(), (2f64.powi(53) + 4.0).to_bits());
    assert_ne!(expected.to_bits(), (prior + 2.0).to_bits());
    graph.consistency_evidence.count = None;
    let report = crate::invariants::check_all_invariants(&graph);
    assert!(
        !report.violations.iter().any(|violation| violation.contains("C14")),
        "{report:?}"
    );
    assert!(report.assessments.iter().any(|assessment| {
        assessment.site == "C06"
            && matches!(
                assessment.outcome,
                ConsistencyOutcome::Equal | ConsistencyOutcome::WithinBound
            )
    }));
}

#[derive(Clone, Copy, Debug)]
struct UnknownDelta(f64);

impl Observation<f64> for UnknownDelta {
    fn accumulate(current: f64, delta: Self) -> f64 {
        current + delta.0
    }
}

#[derive(Clone, Copy, Debug)]
struct FiniteFromInfinity;

impl Observation<f64> for FiniteFromInfinity {
    fn accumulate(current: f64, _: Self) -> f64 {
        if current.is_infinite() { 5.0 } else { current }
    }
}

#[test]
fn observation_reestablishes_after_custom_finite_transition() {
    let config = (5.0, 3, None);
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(config.0, config.1, config.2);
    for coord in [20, 70, 140, 220] {
        graph.observe(coord, 10.0);
    }
    assert!(graph.vnodes.iter_occupied().count() > 1);
    graph.split_threshold = f64::INFINITY;
    graph.observe(20, f64::INFINITY);
    assert!(!graph.entries_finite());
    let expected_scan: Vec<_> = graph
        .vnodes
        .iter_occupied()
        .map(|(index, _)| crate::handle::VSlotPointer::from_index(index))
        .collect();
    let retained = graph.v_root().expect("V root");
    assert!(!graph.violations.contains(&retained));
    graph.violations.push(retained);
    crate::observe::ESTABLISHMENT_SCANS.with(|count| count.set(0));
    graph.observe(20, FiniteFromInfinity);
    assert!(graph.entries_finite());
    assert_eq!(crate::observe::ESTABLISHMENT_SCANS.with(Cell::get), 1);
    assert_eq!(crate::rebalance::take_repair_scan_visits(), expected_scan);
    assert!(crate::observe::ESTABLISHMENT_MERGED_QUEUE.with(|queue| queue.borrow().contains(&retained)));
    assert_eq!(graph.violations, Vec::new());
    assert_eq!(crate::rebalance::find_violated_nodes_for_repair(&graph.vnodes), Vec::new());
    let mut reference: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    reference.observe(42, 1.0);
    assert_eq!(
        graph.consistency_evidence.governance.load(Ordering::Relaxed),
        reference.consistency_evidence.governance.load(Ordering::Relaxed)
    );
    assert_eq!(graph.commit_state, crate::graph::CommitState::Ready);
}

static ATTENUATION_CALLS: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static ATTENUATION_REFUSE: Cell<bool> = const { Cell::new(true) };
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, PartialOrd, Ord)]
struct Metered(i64);

impl Accumulator for Metered {
    type Consistency = Exact;
    type Addition = crate::Unspecified;
    type Difference = crate::Unspecified;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;
    fn zero() -> Self {
        Self(0)
    }
    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
    fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }
    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }
    fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }
}

impl Inspectable for Metered {
    fn to_f64_approx(self) -> f64 {
        f64::from(i32::try_from(self.0).expect("test value fits i32"))
    }
    fn from_f64(_: f64) -> Self {
        panic!("test does not synthesize Metered values")
    }
}

impl Attenuatable for Metered {
    fn attenuate(self, _factor: f64) -> Self {
        ATTENUATION_CALLS.fetch_add(1, Ordering::SeqCst);
        if ATTENUATION_REFUSE.with(Cell::get) && self.0 == 3 {
            Self(-1)
        } else if self.0 > 0 {
            Self(self.0 + 1)
        } else {
            self
        }
    }
}

#[test]
fn exact_fraction_and_large_integer() {
    let own = Thirds(3 * (1 << 23) + 1);
    let (sum, stages) = checked_fold([own, Thirds(1), Thirds(1)]).unwrap();
    let projected = (f64::from(1 << 23) + 1.0 / 3.0) + 1.0 / 3.0 + 1.0 / 3.0;
    assert!((projected - f64::from((1 << 23) + 1)).abs() > 1e-9);
    let mut report = InvariantReport::default();
    assess(
        "fraction",
        sum,
        Thirds(3 * ((1 << 23) + 1)),
        &crate::traits::consistency::erased(),
        stages,
        RelationKind::Sum,
        &mut report,
    );
    assert_eq!(report.assessments[0].outcome, ConsistencyOutcome::Equal);

    let high = 1u64 << 53;
    let projected_high = <u64 as Inspectable>::to_f64_approx(high);
    let projected_next = <u64 as Inspectable>::to_f64_approx(high + 1);
    assert_eq!(projected_high.to_bits(), projected_next.to_bits());
    let mut report = InvariantReport::default();
    assess(
        "high integer",
        high,
        high + 1,
        &crate::traits::consistency::erased(),
        0,
        RelationKind::Sum,
        &mut report,
    );
    assert_eq!(report.assessments[0].outcome, ConsistencyOutcome::Mismatch);
}

#[test]
fn float_bound_and_exhaustion() {
    let evidence = FloatEvidence {
        count: Some(10),
        ..crate::traits::consistency::fresh_float_evidence()
    };
    let close =
        <crate::IeeeF64 as SealedPolicy<f64>>::assess(policy_permit(), 1e12, 1e12 + 0.001, &evidence, 2, RelationKind::Sum);
    assert!(matches!(close, ConsistencyOutcome::WithinBound));
    let far = <crate::IeeeF64 as SealedPolicy<f64>>::assess(policy_permit(), 1e12, 1e12 + 10.0, &evidence, 2, RelationKind::Sum);
    assert_eq!(far, ConsistencyOutcome::Mismatch);
    let close32 =
        <crate::IeeeF32 as SealedPolicy<f32>>::assess(policy_permit(), 1e6, 1e6 + 0.125, &evidence, 2, RelationKind::Sum);
    assert_eq!(close32, ConsistencyOutcome::WithinBound);

    let exhausted = FloatEvidence {
        count: Some(1 << 24),
        ..crate::traits::consistency::fresh_float_evidence()
    };
    let outcome = <crate::IeeeF32 as SealedPolicy<f32>>::assess(policy_permit(), 1.0, 1.0, &exhausted, 0, RelationKind::Sum);
    assert!(matches!(outcome, ConsistencyOutcome::Indeterminate(_)));

    let config = (5.0_f32, 3, None);
    let mut graph: GvGraph<u64, f32, 8> = checked_fixture(config.0, config.1, config.2);
    graph.consistency_evidence.count = Some(1 << 24);
    let report = crate::invariants::check_all_invariants(&graph);
    // The global count is exhausted, but the root's independent radius
    // still certifies this exact zero relation.
    assert!(report.assessments.iter().any(|finding| {
        finding.site == "C01"
            && finding.outcome == ConsistencyOutcome::Equal
            && finding.context.contains("expected_interval=None")
            && finding.context.contains("radius_outcome=Some(Equal)")
    }));
}

fn f32_count_history_prefix(observations: usize, audit_every: usize) -> u64 {
    let mut graph: GvGraph<u64, f32, 8> = checked_fixture(f32::INFINITY, 3, None);
    let initial = graph.consistency_evidence.count.expect("fresh count is available");
    for operation in 1..=observations {
        graph.observe(42, 1.0_f32);
        if operation % audit_every == 0 {
            let report = crate::invariants::check_all_invariants(&graph);
            assert!(report.violations.is_empty(), "coherent observation prefix: {report:?}");
        }
    }
    let counted_stages = graph.consistency_evidence.count.expect("finite history keeps its count");
    let stages_per_observation = if cfg!(feature = "dynamic-contour-tracking") { 5 } else { 4 };
    assert_eq!(
        counted_stages - initial,
        (observations as u64) * stages_per_observation,
        "every observation must account for all recorded stages"
    );
    assert!(counted_stages < 1 << 24, "bounded prefix precedes exhaustion");
    counted_stages
}

#[test]
fn real_f32_count_history_prefix() {
    let operations = 64;
    let counted_stages = f32_count_history_prefix(operations, 16);
    assert_eq!(
        counted_stages,
        if cfg!(feature = "dynamic-contour-tracking") {
            320
        } else {
            256
        }
    );
}

/// Build the fixed-leaf graph used by both the sizing prefix and full history.
fn f32_count_fixed_leaf_graph() -> GvGraph<u64, f32, 8> {
    let mut graph: GvGraph<u64, f32, 8> = checked_fixture(5.0, 3, None);
    graph.observe(200, 16_777_216.0);
    graph.observe(42, 1.0);
    graph.observe(10, 4.0);
    let root = graph.g_root.index();
    assert!(graph.gnodes.get(root).left.is_some(), "the history needs fixed child leaves");
    graph.split_threshold = f32::INFINITY;
    graph
}

/// The fixed topology makes a measured prefix predictive of the full history.
#[test]
#[ignore = "explicit audited sizing prefix"]
fn real_f32_count_history_sizing_prefix() {
    let mut graph = f32_count_fixed_leaf_graph();
    let initial = graph.consistency_evidence.count.expect("fixed leaves have a finite count");
    assert_eq!(initial, if cfg!(feature = "dynamic-contour-tracking") { 37 } else { 34 });
    let fixed_nodes = graph.node_count();
    let stages_per_observation = if cfg!(feature = "dynamic-contour-tracking") { 11 } else { 10 };
    let operations = 131_072_u64;
    for operation in 1..=operations {
        graph.observe(42, 0.0_f32);
        if operation.is_multiple_of(16_384) {
            let report = crate::invariants::check_all_invariants(&graph);
            assert!(report.violations.is_empty(), "coherent fixed-leaf prefix: {report:?}");
        }
    }
    let counted_stages = graph.consistency_evidence.count.expect("sizing prefix keeps its count");
    assert_eq!(graph.node_count(), fixed_nodes, "sizing leaves stay fixed");
    assert_eq!(
        counted_stages - initial,
        operations * stages_per_observation,
        "the sizing prefix measures the full history's stage rate"
    );
    assert!(counted_stages < 1 << 24, "sizing prefix precedes exhaustion");
}

/// A count-only comparison must identify exhaustion, not a different kind of indeterminacy.
fn assert_f32_count_exhausted(graph: &GvGraph<u64, f32, 8>, fixed_sum: f32, counted_stages: u64) {
    assert!(matches!(
        <crate::traits::IeeeF32 as SealedPolicy<f32>>::assess(
            policy_permit(),
            fixed_sum,
            fixed_sum,
            &graph.consistency_evidence,
            0,
            RelationKind::Sum,
        ),
        ConsistencyOutcome::Indeterminate(reason)
            if reason == format!("numerical bound exhausted at {counted_stages} stages")
    ));
}

/// A separately invoked history exercises the count boundary through real observations.
#[test]
#[ignore = "explicit full binary32 history and timing"]
fn real_f32_count_exhaustion_history() {
    let mut graph = f32_count_fixed_leaf_graph();
    let root = graph.g_root.index();
    let fixed_nodes = graph.node_count();
    let fixed_sum = graph.gnodes.get(root).sum_value();
    let start_count = graph.consistency_evidence.count.expect("fixed leaves have a finite count");
    assert_eq!(start_count, if cfg!(feature = "dynamic-contour-tracking") { 37 } else { 34 });
    let radius = f64::from_bits(
        crate::traits::consistency::physical_radius_bits::<f32>(graph.gnodes.get(root).sum_pair().parts().1)
            .expect("binary32 sum has a stored radius"),
    );
    assert!(radius.is_finite() && radius > 0.0, "fixed leaves need a useful finite radius");
    graph.observe(42, 0.0_f32);
    let after_first = graph
        .consistency_evidence
        .count
        .expect("first zero observation records its stages");
    let stages_per_observation = after_first - start_count;
    assert_eq!(
        stages_per_observation,
        if cfg!(feature = "dynamic-contour-tracking") { 11 } else { 10 },
        "the fixed-leaf operation records its performed additions"
    );
    let mut operations = 1usize;
    // The topology is fixed and each zero observation records at least two
    // stages, so the 2^23 guard cannot fire before the count reaches 2^24.
    while graph.consistency_evidence.count.expect("finite count is available") < 1 << 24 {
        assert!(operations < 1 << 23, "the history must reach the count boundary");
        graph.observe(42, 0.0_f32);
        operations += 1;
        if operations.is_multiple_of(262_144) {
            let report = crate::invariants::check_all_invariants(&graph);
            assert!(report.violations.is_empty(), "coherent history: {report:?}");
        }
    }
    let counted_stages = graph.consistency_evidence.count.expect("full history keeps its count");
    assert_eq!(
        counted_stages - start_count,
        (operations as u64) * stages_per_observation,
        "every fixed-leaf observation must record its measured stages"
    );
    let report = crate::invariants::check_all_invariants(&graph);
    assert!(report.violations.is_empty(), "the intact history must remain coherent");
    assert_eq!(
        graph.node_count(),
        fixed_nodes,
        "zero observations must keep the topology fixed"
    );
    assert_eq!(
        graph.gnodes.get(root).sum_value(),
        fixed_sum,
        "zero observations must keep the leaves fixed"
    );
    let node = graph.gnodes.get(root);
    let actual_radius = f64::from_bits(
        crate::traits::consistency::physical_radius_bits::<f32>(node.sum_pair().parts().1)
            .expect("binary32 sum has a stored radius"),
    );
    let mut expected = crate::traits::consistency::Tracked::<f32>::zero().add(node.own_pair());
    for child in [node.left, node.right].into_iter().flatten() {
        expected = expected.add(graph.gnodes.get(child.index()).sum_pair());
    }
    let expected_radius = f64::from_bits(
        crate::traits::consistency::physical_radius_bits::<f32>(expected.parts().1)
            .expect("binary32 reference fold has a radius"),
    );
    let paired_radius = expected_radius + actual_radius;
    assert!(
        paired_radius.is_finite() && (2.0..200.0).contains(&paired_radius),
        "the two C01 radii cover one binary32 step: expected={expected_radius}, actual={actual_radius}"
    );
    assert_f32_count_exhausted(&graph, fixed_sum, counted_stages);
    assert!(report.assessments.iter().any(|finding| {
        finding.site == "C01"
            && finding.outcome == ConsistencyOutcome::Equal
            && finding.context.contains("expected_interval=None")
            && finding.context.contains("radius_outcome=Some(Equal)")
    }));
    let original = graph.gnodes.get(root).sum_value();
    graph.gnodes.get_mut(root).set_sum_center_for_test(original + 2.0);
    let bounded = crate::invariants::check_all_invariants(&graph);
    assert!(bounded.assessments.iter().any(|finding| {
        finding.site == "C01"
            && finding.outcome == ConsistencyOutcome::WithinBound
            && finding.context.contains("expected_interval=None")
            && finding.context.contains("radius_outcome=Some(WithinBound)")
    }));
    graph.gnodes.get_mut(root).set_sum_center_for_test(original + 100.0);
    let corrupt = crate::invariants::check_all_invariants(&graph);
    assert!(
        corrupt
            .assessments
            .iter()
            .any(|finding| { finding.site == "C01" && finding.outcome == ConsistencyOutcome::Mismatch })
    );
}

#[test]
fn opaque_zero_transfer_skips_added_refolds() {
    let mut zero: GvGraph<u64, Approx, 4> = checked_fixture(Approx(5), 3, None);
    zero.observe(3, Approx(10));
    zero.observe(7, Approx(1));
    zero.observe(14, Approx(10));
    zero.observe(10, Approx(100));
    let root = zero.g_root;
    let mut pending = vec![root];
    let mut source = None;
    while let Some(id) = pending.pop() {
        let node = zero.gnodes.get(id.index());
        if id != root && node.is_terminal() && node.own_value() == Approx(0) && node.sum_value() == Approx(0) {
            source = node.entry;
            if source.is_some() {
                break;
            }
        }
        pending.extend(node.left);
        pending.extend(node.right);
    }
    let source = source.expect("split zero child with an entry");
    #[cfg(feature = "dynamic-contour-tracking")]
    assert!(!zero.plateaus.is_empty(), "the zero-transfer fixture needs a plateau");
    let root_before = zero.gnodes.get(root.index()).sum_pair();
    crate::gtree::take_refold_visits();
    #[cfg(all(feature = "dynamic-contour-tracking", debug_assertions))]
    crate::graph_plateau::inject_consistency_fault(15);
    zero.with_test_mutation(|scope| crate::evict::evict_tip(scope, source));
    assert_invariants(&zero);
    #[cfg(feature = "dynamic-contour-tracking")]
    assert!(
        zero.plateaus.values().any(|plateau| plateau.sum != Approx(0)),
        "the replay control needs a surviving nonzero plateau: {:?}",
        zero.plateaus
    );
    #[cfg(all(feature = "dynamic-contour-tracking", debug_assertions))]
    {
        let prior: Vec<_> = zero.plateaus.iter().map(|(&key, plateau)| (key, plateau.sum)).collect();
        zero.plateau_recompute_sums("zero-transfer control");
        assert!(
            prior
                .iter()
                .any(|(key, value)| *value != Approx(0) && zero.plateaus[key].sum == Approx(0)),
            "the armed fault must remain pending until the explicit replay"
        );
    }
    assert_eq!(zero.gnodes.get(root.index()).sum_pair().parts(), root_before.parts());
    assert_eq!(crate::gtree::take_refold_visits(), 0);

    let mut nonzero: GvGraph<u64, Approx, 4> = checked_fixture(Approx(5), 3, None);
    nonzero.observe(3, Approx(10));
    nonzero.observe(7, Approx(1));
    nonzero.observe(14, Approx(10));
    nonzero.observe(10, Approx(100));
    let mut pending = vec![nonzero.g_root];
    let mut source = None;
    while let Some(id) = pending.pop() {
        let node = nonzero.gnodes.get(id.index());
        if id != nonzero.g_root && node.is_terminal() && node.own_value() != Approx(0) && node.sum_value() != Approx(0) {
            source = node.entry;
            if source.is_some() {
                break;
            }
        }
        pending.extend(node.left);
        pending.extend(node.right);
    }
    let source = source.expect("split nonzero child with an entry");
    crate::gtree::take_refold_visits();
    #[cfg(all(feature = "dynamic-contour-tracking", debug_assertions))]
    crate::graph_plateau::inject_consistency_fault(15);
    nonzero.with_test_mutation(|scope| crate::evict::evict_tip(scope, source));
    assert!(crate::gtree::take_refold_visits() > 0);
    #[cfg(all(feature = "dynamic-contour-tracking", debug_assertions))]
    {
        let prior: Vec<_> = nonzero.plateaus.iter().map(|(&key, plateau)| (key, plateau.sum)).collect();
        assert!(
            prior.iter().any(|(_, value)| *value != Approx(0)),
            "a nonzero plateau must survive eviction"
        );
        nonzero.plateau_recompute_sums("nonzero-transfer control");
        assert!(
            prior
                .iter()
                .filter(|(_, value)| *value != Approx(0))
                .all(|(key, _)| nonzero.plateaus[key].sum != Approx(0)),
            "nonzero transfer left the armed plateau replay pending"
        );
    }
}

#[test]
fn float_graph_history_assesses_stored_sum() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    graph.observe(42, 1e12);
    assert!(graph.consistency_evidence.count.expect("count is available") > 0);
    let root = graph.g_root.index();
    let original = graph.gnodes.get(root).sum_value();
    graph.gnodes.get_mut(root).set_sum_center_for_test(original + 0.001);
    let close = crate::invariants::check_all_invariants(&graph);
    // A close scalar perturbation fits the historical count allowance,
    // but falls outside the stored local radius.
    assert!(
        close
            .assessments
            .iter()
            .any(|finding| { finding.site == "C01" && finding.outcome == ConsistencyOutcome::Mismatch })
    );
    graph.gnodes.get_mut(root).set_sum_center_for_test(original + 10.0);
    let far = crate::invariants::check_all_invariants(&graph);
    assert!(
        far.assessments
            .iter()
            .any(|finding| finding.site == "C01" && finding.outcome == ConsistencyOutcome::Mismatch)
    );
}

#[test]
fn entry_radius_copy_is_checked_independently() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    graph.observe(42, 10.0);
    let entry = graph.gnodes.get(graph.g_root.index()).entry.expect("root entry");
    graph
        .vnodes
        .get_mut(entry.index())
        .set_intensity_radius_for_test(crate::traits::consistency::unavailable_radius::<f64>());
    let report = crate::invariants::check_all_invariants(&graph);
    assert!(
        report
            .violations
            .iter()
            .any(|message| message.contains("C02") && message.contains("radius"))
    );
    assert!(
        report
            .assessments
            .iter()
            .any(|finding| finding.site == "C02" && finding.outcome == ConsistencyOutcome::Equal)
    );
}

#[test]
fn cached_radius_copy_is_checked_independently() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    graph.observe(42, 10.0);
    let node = graph
        .vnodes
        .iter_occupied()
        .find_map(|(index, node)| matches!(node.kind, crate::vnode::VKind::Structural { .. }).then_some(index))
        .expect("structural node");
    if let crate::vnode::VKind::Structural { children, .. } = &mut graph.vnodes.get_mut(node).kind {
        children.set_intensity_radius_for_test(0, crate::traits::consistency::unavailable_radius::<f64>());
    }
    let report = crate::invariants::check_all_invariants(&graph);
    assert!(
        report
            .violations
            .iter()
            .any(|message| message.contains("C03") && message.contains("radius"))
    );
    assert!(
        report
            .assessments
            .iter()
            .any(|finding| finding.site == "C03" && finding.outcome == ConsistencyOutcome::Equal)
    );
}

#[test]
fn queue_oracle_covers_observation_raise_and_lower() {
    crate::rebalance::with_queue_oracle(|| {
        let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
        graph.observe(42, 10.0);
        graph.observe(200, 20.0);
        graph.observe(42, 1.0);
        graph.observe(42, -0.5);
        graph.observe(200, 1.0);
        graph.observe(200, -0.5);
    });
    let events = crate::rebalance::queue_oracle_events();
    for event in ["ordinary raise", "ordinary lower"] {
        assert!(events.contains(&event), "missing {event}: {events:?}");
    }
    assert!(
        crate::rebalance::queue_oracle_saw_violations(),
        "the sequence must exercise an actual repair dependency"
    );
}

fn fixed_topology_dependencies<V: Accumulator + Inspectable>() {
    use crate::vnode::VKind;
    let two = V::from_f64(2.0);
    let four = V::from_f64(4.0);
    let zero = V::zero();
    let pair =
        |value| crate::traits::consistency::Tracked::stored_for_test(value, crate::traits::consistency::leaf_radius(value));
    let build = || {
        let (vnodes, root, initial) = crate::tests::spiked_vtree::SpikedVTree::<V>::balanced(2)
            .spike(four, 4, 0)
            .build();
        assert!(initial.is_empty(), "the initial topology must be satisfied");
        let VKind::Structural { children, .. } = &vnodes.get(root.index()).kind else {
            panic!("structural root")
        };
        let left = children.get(0).0;
        let right = children.get(1).0;
        let VKind::Structural { children, .. } = &vnodes.get(left.index()).kind else {
            panic!("left branch")
        };
        let changed = children.get(0).0;
        let VKind::Structural { children, .. } = &vnodes.get(right.index()).kind else {
            panic!("right branch")
        };
        let nephew = children.get(0).0;
        (vnodes, root, changed, nephew)
    };

    // The threshold is absent from this raw V fixture: no G split path runs.
    let (mut path_nodes, path_root, changed, _) = build();
    assert!(
        !crate::rebalance::is_violated(&path_nodes, changed),
        "path target starts satisfied"
    );
    path_nodes.get_mut(changed.index()).set_intensity_pair(pair(four));
    crate::vtree::update_parent_cached_intensity(&mut path_nodes, changed, four);
    crate::vtree::propagate_v_sums(&mut path_nodes, changed);
    assert!(
        crate::rebalance::is_violated(&path_nodes, changed),
        "raise creates the path violation"
    );
    let mut path_queue = Vec::new();
    crate::rebalance::push_changed_path_violations(&path_nodes, changed, &mut path_queue);
    assert!(
        path_queue.contains(&changed),
        "changed path candidate must be queued before drain"
    );
    crate::rebalance::with_queue_oracle(|| crate::rebalance::assert_producer_queue_coverage(&path_nodes, &path_queue));
    assert_eq!(path_nodes.get(path_root.index()).parent, None, "topology remains fixed");

    let (mut nephew_nodes, nephew_root, changed, nephew) = build();
    nephew_nodes.get_mut(changed.index()).set_intensity_pair(pair(two));
    nephew_nodes.get_mut(nephew.index()).set_intensity_pair(pair(two));
    crate::vtree::recompute_all_v_intensities(&mut nephew_nodes, nephew_root);
    assert!(
        !crate::rebalance::is_violated(&nephew_nodes, nephew),
        "nephew starts satisfied"
    );
    nephew_nodes.get_mut(changed.index()).set_intensity_pair(pair(zero));
    crate::vtree::update_parent_cached_intensity(&mut nephew_nodes, changed, zero);
    crate::vtree::propagate_v_sums(&mut nephew_nodes, changed);
    assert!(
        crate::rebalance::is_violated(&nephew_nodes, nephew),
        "lowering weakens the nephew's uncle"
    );
    let mut nephew_queue = Vec::new();
    crate::rebalance::push_changed_path_violations(&nephew_nodes, changed, &mut nephew_queue);
    assert!(nephew_queue.contains(&nephew), "off-path nephew must be queued before drain");
    crate::rebalance::with_queue_oracle(|| crate::rebalance::assert_producer_queue_coverage(&nephew_nodes, &nephew_queue));
}

#[test]
fn fixed_topology_dependencies_native() {
    fixed_topology_dependencies::<u64>();
}

#[test]
fn fixed_topology_dependencies_opaque() {
    fixed_topology_dependencies::<Approx>();
}

#[test]
fn fixed_topology_dependencies_rounded() {
    fixed_topology_dependencies::<f64>();
}

#[test]
fn observation_scheduler_visits_only_dependencies() {
    use std::collections::HashSet;

    use crate::vnode::VKind;

    let mut graph: GvGraph<u64, u64, 8> = checked_fixture(5, 3, None);
    graph.observe(42, 10);
    graph.observe(200, 10);
    graph.split_threshold = 1_000;
    let receiver = crate::gtree::route_to_receiver(&graph.gnodes, graph.g_root, 42, 8);
    let entry = graph.gnodes.get(receiver.index()).entry.expect("receiver entry");
    let mut expected = HashSet::new();
    let mut expected_nephews = HashSet::new();
    let mut cursor = Some(entry);
    let mut height = 0;
    while let Some(node) = cursor {
        height += 1;
        expected.insert(node);
        let parent = graph.vnodes.get(node.index()).parent;
        if let Some(parent_id) = parent
            && let VKind::Structural { children, .. } = &graph.vnodes.get(parent_id.index()).kind
        {
            for (sibling, _) in children.iter().filter(|(sibling, _)| *sibling != node) {
                if let VKind::Structural { children: nephews, .. } = &graph.vnodes.get(sibling.index()).kind {
                    for (id, _) in nephews.iter() {
                        expected.insert(id);
                        expected_nephews.insert(id);
                    }
                }
            }
        }
        cursor = parent;
    }
    crate::rebalance::take_observation_visits();
    graph.observe(42, 0);
    let visits = crate::rebalance::take_observation_visits();
    let unique: HashSet<_> = visits.iter().copied().collect();
    assert!(!visits.is_empty(), "the value phase must visit its path");
    assert_eq!(
        unique.len(),
        visits.len(),
        "the value scheduler must visit each identity once"
    );
    assert!(unique.is_subset(&expected), "only path and nephew identities may be visited");
    assert!(
        !expected_nephews.is_empty(),
        "the fixture must contain an off-path structural sibling"
    );
    assert!(
        expected_nephews.iter().any(|id| unique.contains(id)),
        "the scheduler must visit a nephew"
    );
    assert!(visits.len() <= 7 * height, "bounded fanout limits dependency visits");
}

#[test]
fn observation_queues_value_dependency_before_drain() {
    let mut graph: GvGraph<u64, u64, 8> = checked_fixture(5, 3, None);
    graph.observe(42, 10);
    graph.observe(200, 10);
    graph.split_threshold = 1_000;
    let nodes_before = graph.node_count;
    crate::rebalance::with_queue_oracle(|| graph.observe(200, 50));
    assert_eq!(graph.node_count, nodes_before, "the value-only fixture must not split");
    assert!(
        crate::rebalance::queue_oracle_saw_violations(),
        "the drain-entry oracle must see a value dependency"
    );
}

#[test]
fn prewrite_refusal_preserves_ready_owner() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    let root = graph.g_root.index();
    let entry = graph.gnodes.get(root).entry.expect("root entry");
    let before_own = graph.gnodes.get(root).own_value();
    let before_entry = graph.vnodes.get(entry.index()).intensity_value();
    let before_count = graph.consistency_evidence.count;
    let before_governance = graph.consistency_evidence.governance.load(Ordering::Relaxed);
    let before_queue = graph.violations.clone();
    let before_cache = graph.vnodes.get(entry.index()).cached_depth.load(Ordering::Relaxed);

    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.observe(42, -1.0)));
    let payload = refused.expect_err("negative own value must be refused");
    assert_eq!(panic_text(&*payload), "stored own value is outside the declared domain: -1.0");
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.observe(42, PanickingObservation)));
    let payload = interrupted.expect_err("custom arithmetic must interrupt preparation");
    assert_eq!(panic_text(&*payload), "preparation arithmetic interrupted");

    assert_eq!(graph.commit_state, crate::graph::CommitState::Ready);
    assert_eq!(graph.gnodes.get(root).own_value(), before_own);
    assert_eq!(graph.vnodes.get(entry.index()).intensity_value(), before_entry);
    assert_eq!(graph.consistency_evidence.count, before_count);
    assert_eq!(
        graph.consistency_evidence.governance.load(Ordering::Relaxed),
        before_governance
    );
    assert_eq!(graph.violations, before_queue);
    assert_eq!(
        graph.vnodes.get(entry.index()).cached_depth.load(Ordering::Relaxed),
        before_cache
    );
    graph.observe(42, 1.0);
    assert_eq!(graph.commit_state, crate::graph::CommitState::Ready);
}

#[test]
fn interrupted_mutation_retains_degraded_owner() {
    fn exercise<V: Accumulator + Inspectable>(threshold: V, value: V) {
        let config = (threshold, 3, None);
        let mut graph: GvGraph<u64, V, 8> = checked_fixture(config.0, config.1, config.2);
        crate::graph_budget::PANIC_BEFORE_V_PROPAGATION.with(|flag| flag.set(true));
        let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.observe(42, value)));
        let payload = interrupted.expect_err("injected interruption");
        assert_eq!(panic_text(&*payload), "interrupted before V propagation");
        assert_eq!(graph.commit_state, crate::graph::CommitState::Interrupted);
        assert_commit_refusal(|| graph.observe(200, value));
    }

    exercise(5u64, 10u64);
    exercise(5.0f64, 10.0f64);
    exercise(SignedF64(5.0), SignedF64(10.0));
    exercise(Approx(5), Approx(10));

    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    crate::graph_budget::PANIC_BEFORE_REBALANCE.with(|flag| flag.set(true));
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.observe(42, 10.0)));
    let payload = interrupted.expect_err("injected interruption");
    assert_eq!(panic_text(&*payload), "interrupted before rebalance");
    let root = graph.g_root();
    assert_commit_refusal(|| graph.decay(root, 1.0, 0.0));
}

#[test]
fn nested_split_keeps_outer_interruption() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    let baseline = graph.structural_mutation_counts().splits;
    crate::observe::SPLIT_HOOK_CAPTURE.with(|capture| capture.set(None));
    crate::graph_budget::PANIC_BEFORE_REBALANCE.with(|flag| flag.set(true));
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.observe(42, 10.0)));
    let payload = interrupted.expect_err("injected interruption");
    assert_eq!(panic_text(&*payload), "interrupted before rebalance");
    let (state, completed_splits) = crate::observe::SPLIT_HOOK_CAPTURE.with(|capture| capture.take().expect("hook capture"));
    assert_eq!(state, crate::graph::CommitState::Interrupted);
    assert!(completed_splits > baseline);
    assert_eq!(graph.commit_state, crate::graph::CommitState::Interrupted);
    assert_commit_refusal(|| graph.observe(200, 1.0));

    let mut ineligible: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    ineligible.observe(0, f64::INFINITY);
    let baseline = ineligible.structural_mutation_counts().splits;
    crate::observe::SPLIT_HOOK_CAPTURE.with(|capture| capture.set(None));
    crate::graph_budget::PANIC_BEFORE_REBALANCE.with(|flag| flag.set(true));
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ineligible.observe(200, 10.0)));
    let payload = interrupted.expect_err("injected interruption with nonfinite entry");
    assert_eq!(panic_text(&*payload), "interrupted before rebalance");
    let (state, completed_splits) = crate::observe::SPLIT_HOOK_CAPTURE.with(|capture| capture.take().expect("hook capture"));
    assert_eq!(state, crate::graph::CommitState::Interrupted);
    assert!(completed_splits > baseline);
    assert_commit_refusal(|| ineligible.observe(100, 1.0));
}

#[test]
fn abandoned_scope_and_earlier_clone_are_independent() {
    let mut graph: GvGraph<u64, u64, 8> = checked_fixture(5, 3, None);
    graph.observe(42, 10);
    let mut earlier = graph.clone();
    let image = graph.extract();
    let detached_before = image.reconstruct(8, crate::ValidationAcceptance::AcceptValidOrIndeterminate);
    crate::graph_budget::PANIC_BEFORE_REBALANCE.with(|flag| flag.set(true));
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.observe(42, 1)));
    let payload = interrupted.expect_err("injected interruption");
    assert_eq!(panic_text(&*payload), "interrupted before rebalance");
    earlier.observe(200, 1);
    assert_eq!(earlier.commit_state, crate::graph::CommitState::Ready);
    assert_eq!(
        image.reconstruct(8, crate::ValidationAcceptance::AcceptValidOrIndeterminate),
        detached_before
    );
    assert_commit_refusal(|| graph.observe(200, 1));

    let mut abandoned: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    let mut scope = crate::graph::MutationScope::new(&mut abandoned);
    scope.arm();
    assert_eq!(scope.consistency_snapshot().count, None);
    std::mem::forget(scope);
    assert_eq!(abandoned.consistency_snapshot().count, None);
    assert_commit_refusal(|| abandoned.observe(42, 1.0));

    let mut unfinished: GvGraph<u64, u64, 8> = checked_fixture(5, 3, None);
    unfinished.with_test_mutation(|scope| {
        scope.arm();
        assert_eq!(scope.commit_state, crate::graph::CommitState::Interrupted);
    });
    assert_commit_refusal(|| unfinished.observe(42, 1));
    let mut unarmed: GvGraph<u64, u64, 8> = checked_fixture(5, 3, None);
    unarmed.with_test_mutation(|_| {});
    unarmed.observe(42, 1);
}

#[test]
fn signed_nonready_snapshot_withdraws_count() {
    let config = (SignedF64(5.0), 3, None);
    let mut unwound: GvGraph<u64, SignedF64, 8> = checked_fixture(config.0, config.1, config.2);
    crate::graph_budget::PANIC_BEFORE_V_PROPAGATION.with(|flag| flag.set(true));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unwound.observe(42, SignedF64(1.0))));
    let payload = result.expect_err("injected signed interruption");
    assert_eq!(panic_text(&*payload), "interrupted before V propagation");
    assert!(unwound.consistency_evidence.count.is_some());
    assert_eq!(unwound.consistency_snapshot().count, None);

    let mut forgotten: GvGraph<u64, SignedF64, 8> = checked_fixture(config.0, config.1, config.2);
    let mut scope = crate::graph::MutationScope::new(&mut forgotten);
    scope.arm();
    assert_eq!(scope.consistency_snapshot().count, None);
    std::mem::forget(scope);
    assert!(forgotten.consistency_evidence.count.is_some());
    assert_eq!(forgotten.consistency_snapshot().count, None);
    assert_commit_refusal(|| forgotten.observe(42, SignedF64(1.0)));
}

#[test]
fn bulk_prewrite_refusal_preserves_ready_owner() {
    let graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    let before_count = graph.consistency_evidence.count;
    let before_governance = graph.consistency_evidence.governance.load(Ordering::Relaxed);
    let before_queue = graph.violations.clone();
    let mut owner = crate::GraphOwner::new(graph);
    assert_eq!(
        owner.extend_observations([(42, -1.0)]),
        Err(crate::OwnerMutationError::Refused(crate::RepairFailure::InvalidOwn))
    );
    let arithmetic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        owner.extend_observations([(42, PanickingObservation)])
    }));
    let payload = arithmetic.expect_err("first item preparation must interrupt");
    assert_eq!(panic_text(&*payload), "preparation arithmetic interrupted");
    let graph = owner.ready().expect("pre-write failures preserve ready ownership");
    assert_eq!(graph.commit_state, crate::graph::CommitState::Ready);
    assert_eq!(graph.total_sum(), 0.0);
    assert_eq!(graph.consistency_evidence.count, before_count);
    assert_eq!(
        graph.consistency_evidence.governance.load(Ordering::Relaxed),
        before_governance
    );
    assert_eq!(graph.violations, before_queue);
    owner.extend_observations(std::iter::empty::<(u64, f64)>()).unwrap();
    assert!(owner.ready().is_some());
    owner.observe(42, 1.0).unwrap();
}

#[test]
fn bulk_later_refusal_retains_interruption() {
    struct ConversionPanic;
    impl IntoIterator for ConversionPanic {
        type Item = (u64, f64);
        type IntoIter = std::iter::Empty<Self::Item>;
        fn into_iter(self) -> Self::IntoIter {
            panic!("iterator conversion reached")
        }
    }

    let graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    let mut owner = crate::GraphOwner::new(graph);
    // Both items reach the unsplit root; the second would leave own at -1.
    assert_eq!(
        owner.extend_observations([(42, 1.0), (200, -2.0)]),
        Err(crate::OwnerMutationError::Interrupted(crate::RepairFailure::InvalidOwn))
    );
    assert!(owner.ready().is_none());
    assert!(owner.degraded().is_some());
    assert_eq!(owner.observe(42, 1.0), Err(crate::OwnerMutationError::AlreadyDegraded));
    assert_eq!(
        owner.extend_observations(std::iter::empty::<(u64, f64)>()),
        Err(crate::OwnerMutationError::AlreadyDegraded)
    );
    assert_eq!(
        owner.extend_observations(ConversionPanic),
        Err(crate::OwnerMutationError::AlreadyDegraded)
    );
}

#[test]
fn bulk_iterator_failures_follow_commit_boundary() {
    struct DropPanicIter {
        item: Option<(u64, f64)>,
    }
    impl Iterator for DropPanicIter {
        type Item = (u64, f64);
        fn next(&mut self) -> Option<Self::Item> {
            self.item.take()
        }
    }
    impl Drop for DropPanicIter {
        fn drop(&mut self) {
            panic!("bulk iterator drop interrupted")
        }
    }

    for (panic_after, interrupted) in [(0, false), (1, true)] {
        let graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
        let mut owner = crate::GraphOwner::new(graph);
        let mut requested = 0;
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            owner.extend_observations(std::iter::from_fn(|| {
                assert!(requested != panic_after, "bulk iterator next interrupted");
                requested += 1;
                Some((42, 1.0))
            }))
        }));
        let payload = outcome.expect_err("iterator must interrupt");
        assert_eq!(panic_text(&*payload), "bulk iterator next interrupted");
        if interrupted {
            assert!(owner.ready().is_none());
            assert!(owner.degraded().is_some());
            assert_eq!(owner.observe(42, 1.0), Err(crate::OwnerMutationError::AlreadyDegraded));
        } else {
            assert!(owner.ready().is_some());
            owner.observe(42, 1.0).unwrap();
        }
    }

    for (item, interrupted) in [(None, false), (Some((42, 1.0)), true)] {
        let graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
        let mut owner = crate::GraphOwner::new(graph);
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            owner.extend_observations(DropPanicIter { item })
        }));
        let payload = outcome.expect_err("iterator destructor must interrupt");
        assert_eq!(panic_text(&*payload), "bulk iterator drop interrupted");
        if interrupted {
            assert!(owner.ready().is_none());
            assert!(owner.degraded().is_some());
            assert_eq!(owner.observe(42, 1.0), Err(crate::OwnerMutationError::AlreadyDegraded));
        } else {
            assert!(owner.ready().is_some());
            owner.observe(42, 1.0).unwrap();
        }
    }
}

#[test]
fn bulk_inner_work_finishes_before_next_item() {
    struct Probe {
        requested: u8,
        saw_completion: std::rc::Rc<Cell<bool>>,
    }
    impl Iterator for Probe {
        type Item = (u64, f64);
        fn next(&mut self) -> Option<Self::Item> {
            match self.requested {
                0 => {
                    self.requested = 1;
                    Some((20, 100.0))
                }
                1 => {
                    let snapshot = crate::graph_extract::BULK_ITEM_SNAPSHOT
                        .with(|capture| capture.take().expect("first item completion snapshot"));
                    assert_eq!(snapshot.state, crate::graph::CommitState::Interrupted);
                    assert!(snapshot.folds_coherent, "G and V totals are folded before the next request");
                    assert!(snapshot.queue_empty, "the inner queue is drained before the next request");
                    self.saw_completion.set(true);
                    self.requested = 2;
                    Some((200, 1.0))
                }
                _ => None,
            }
        }
    }
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    for coordinate in [20, 70, 140, 220] {
        graph.observe(coordinate, 10.0);
    }
    graph.split_threshold = f64::MAX;
    let mut premise = graph.clone();
    crate::graph_budget::PANIC_BEFORE_REBALANCE.with(|flag| flag.set(true));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| premise.observe(20, 100.0)));
    let payload = result.expect_err("raised first item must reach pending repair");
    assert_eq!(panic_text(&*payload), "interrupted before rebalance");
    assert_ne!(premise.violations, [], "the first item must queue repair work");
    let mut owner = crate::GraphOwner::new(graph);
    let saw_completion = std::rc::Rc::new(Cell::new(false));
    crate::graph_extract::BULK_ITEM_SNAPSHOT.with(|capture| capture.set(None));
    crate::graph_extract::CAPTURE_BULK_ITEM.with(|capture| capture.set(true));
    owner
        .extend_observations(Probe {
            requested: 0,
            saw_completion: saw_completion.clone(),
        })
        .expect("bulk observations complete");
    crate::graph_extract::CAPTURE_BULK_ITEM.with(|capture| capture.set(false));
    assert!(saw_completion.get());
    let graph = owner.ready().expect("bulk completion publishes ready storage");
    assert_eq!(graph.commit_state, crate::graph::CommitState::Ready);
    assert_eq!(graph.total_sum(), 141.0);
}

#[test]
fn caught_graph_mutation_refuses_later_observation() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    for coordinate in [20, 70, 140, 220] {
        graph.observe(coordinate, 10.0);
    }
    graph.split_threshold = f64::MAX;
    crate::graph_budget::PANIC_BEFORE_REBALANCE.with(|flag| flag.set(true));
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.observe(20, 100.0)));
    let payload = interrupted.expect_err("injected interruption");
    assert_eq!(panic_text(&*payload), "interrupted before rebalance");
    assert_ne!(crate::rebalance::find_violated_nodes(&graph.vnodes), []);
    assert_eq!(graph.commit_state, crate::graph::CommitState::Interrupted);
    assert_commit_refusal(|| graph.observe(220, 0.0));
}

#[test]
fn interrupted_mutation_retains_count_without_certification() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    for coordinate in [20, 70, 140, 220] {
        graph.observe(coordinate, 10.0);
    }
    graph.split_threshold = f64::MAX;
    let retained = graph.consistency_evidence.count;
    crate::graph_budget::PANIC_BEFORE_REBALANCE.with(|flag| flag.set(true));
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.observe(20, 100.0)));
    let payload = interrupted.expect_err("injected interruption");
    assert_eq!(panic_text(&*payload), "interrupted before rebalance");
    assert_eq!(graph.consistency_evidence.count, retained);
    assert_eq!(graph.consistency_snapshot().count, None);
    assert_commit_refusal(|| graph.observe(220, 0.0));
}

#[test]
fn interrupted_mutation_refuses_reuse_without_refolding() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    for coordinate in [20, 70, 140, 220] {
        graph.observe(coordinate, 10.0);
    }
    graph.split_threshold = f64::MAX;
    crate::graph_budget::PANIC_BEFORE_V_PROPAGATION.with(|flag| flag.set(true));
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.observe(20, 100.0)));
    let payload = interrupted.expect_err("injected interruption");
    assert_eq!(panic_text(&*payload), "interrupted before V propagation");
    assert_eq!(graph.commit_state, crate::graph::CommitState::Interrupted);
    assert_commit_refusal(|| graph.observe(220, 0.0));
}

#[test]
fn eviction_refuses_interrupted_graph_without_eligible_tip() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    for coordinate in [20, 70, 140, 220] {
        graph.observe(coordinate, 10.0);
    }
    graph.split_threshold = f64::MAX;
    crate::graph_budget::PANIC_BEFORE_REBALANCE.with(|flag| flag.set(true));
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.observe(20, 100.0)));
    let payload = interrupted.expect_err("injected interruption");
    assert_eq!(panic_text(&*payload), "interrupted before rebalance");
    assert_eq!(graph.committed_limits.explicit(), None);
    let mut owner = crate::GraphOwner::new(graph);
    assert!(matches!(owner.maintain(), Err(crate::OwnerMutationError::AlreadyDegraded)));
}

#[test]
fn ineligible_graph_mutations_complete_without_numerical_governance() {
    let signed_config = (SignedF64(5.0), 3, None);
    let mut signed: GvGraph<u64, SignedF64, 8> = checked_fixture(signed_config.0, signed_config.1, signed_config.2);
    signed.observe(42, SignedF64(10.0));
    signed.observe(200, SignedF64(1.0));
    signed.decay(signed.g_root(), 0.9, 0.0);
    assert_eq!(signed.commit_state, crate::graph::CommitState::Ready);

    let mut config = (5.0, 3, None);
    config.0 = f64::MAX;
    let mut infinite: GvGraph<u64, f64, 8> = checked_fixture(config.0, config.1, config.2);
    infinite.observe(42, f64::INFINITY);
    infinite.observe(200, 1.0);
    infinite.observe(220, 1.0);
    assert!(infinite.node_count() > 1, "zero attenuation needs several cells");
    infinite.decay(infinite.g_root(), 0.9, 0.0);
    assert_eq!(infinite.commit_state, crate::graph::CommitState::Ready);
    let finite_reference: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    let established_state = finite_reference.consistency_evidence.governance.load(Ordering::Relaxed);
    let expected_scan: Vec<_> = infinite
        .vnodes
        .iter_occupied()
        .map(|(index, _)| crate::handle::VSlotPointer::from_index(index))
        .collect();
    drop(crate::rebalance::take_repair_scan_visits());
    infinite.decay(infinite.g_root(), 0.0, 0.0);
    assert_eq!(crate::rebalance::take_repair_scan_visits(), expected_scan);
    assert!(infinite.entries_finite());
    assert_eq!(infinite.violations, []);
    assert_eq!(crate::rebalance::find_violated_nodes_for_repair(&infinite.vnodes), []);
    #[cfg(feature = "dynamic-contour-tracking")]
    {
        assert!(infinite.plateaus.values().all(|plateau| plateau.sum == 0.0));
        let report = crate::invariants::check_all_invariants(&infinite);
        assert!(
            !report.violations.iter().any(|violation| violation.contains("C06")),
            "{report:?}"
        );
    }
    assert_eq!(
        infinite.consistency_evidence.governance.load(Ordering::Relaxed),
        established_state
    );
    assert_eq!(infinite.commit_state, crate::graph::CommitState::Ready);
}

#[test]
fn signed_opposite_infinities_keep_cache_copying() {
    let config = (SignedF64(5.0), 3, None);
    let mut graph: GvGraph<u64, SignedF64, 8> = checked_fixture(config.0, config.1, config.2);
    graph.observe(42, SignedF64(10.0));
    let root = graph.gnodes.get(graph.g_root.index());
    let left = root.left.expect("split has a left child");
    let right = root.right.expect("split has a right child");
    let left_entry = graph.gnodes.get(left.index()).entry.expect("left V entry");
    let right_entry = graph.gnodes.get(right.index()).entry.expect("right V entry");

    // Change only V-entry copies so the fixture isolates cache propagation
    // from the graph's separate ordering repair.
    graph
        .vnodes
        .get_mut(left_entry.index())
        .set_intensity_center_for_test(SignedF64(f64::INFINITY));
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, left_entry, SignedF64(f64::INFINITY));
    graph
        .vnodes
        .get_mut(right_entry.index())
        .set_intensity_center_for_test(SignedF64(f64::NEG_INFINITY));
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, right_entry, SignedF64(f64::NEG_INFINITY));
    crate::vtree::propagate_v_sums(&mut graph.vnodes, left_entry);
    assert!(
        graph
            .vnodes
            .get(graph.v_root.expect("V root").index())
            .intensity_value()
            .0
            .is_nan()
    );
}

#[test]
fn opaque_signed_nan_sum_keeps_cache_copying() {
    let config = (OpaqueFloat(5.0), 3, None);
    let mut graph: GvGraph<u64, OpaqueFloat, 8> = checked_fixture(config.0, config.1, config.2);
    graph.observe(42, OpaqueFloat(10.0));
    let root = graph.gnodes.get(graph.g_root.index());
    let left = root.left.expect("split has a left child");
    let right = root.right.expect("split has a right child");
    let left_entry = graph.gnodes.get(left.index()).entry.expect("left V entry");
    let right_entry = graph.gnodes.get(right.index()).entry.expect("right V entry");
    graph
        .vnodes
        .get_mut(left_entry.index())
        .set_intensity_center_for_test(OpaqueFloat(f64::INFINITY));
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, left_entry, OpaqueFloat(f64::INFINITY));
    graph
        .vnodes
        .get_mut(right_entry.index())
        .set_intensity_center_for_test(OpaqueFloat(f64::NEG_INFINITY));
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, right_entry, OpaqueFloat(f64::NEG_INFINITY));
    crate::vtree::propagate_v_sums(&mut graph.vnodes, left_entry);
    assert!(
        graph
            .vnodes
            .get(graph.v_root.expect("V root").index())
            .intensity_value()
            .0
            .is_nan()
    );
}

#[test]
fn signed_opposite_infinities_keep_native_residuals_diagnostic() {
    let config = (SignedF64(5.0), 3, None);
    let mut graph: GvGraph<u64, SignedF64, 8> = checked_fixture(config.0, config.1, config.2);
    graph.observe(42, SignedF64(10.0));
    graph.observe(42, SignedF64(f64::INFINITY));
    graph.observe(200, SignedF64(f64::NEG_INFINITY));
    assert!(graph.gnodes.get(graph.g_root.index()).sum_value().0.is_nan());
    assert_eq!(graph.commit_state, crate::graph::CommitState::Ready);
    let mut scope = crate::graph::MutationScope::new(&mut graph);
    let removed = scope.try_maintain_to(3, true).expect("signed maintenance completes");
    scope.complete();
    assert!(removed > 0);
    assert_eq!(graph.commit_state, crate::graph::CommitState::Ready);
}

#[test]
fn coherence_partition_separates_numerical_findings_from_storage_failures() {
    let mut graph = float_consumer_graph();
    let root = graph.g_root.index();
    let changed = graph.gnodes.get(root).sum_value() + 1e-14;
    graph.gnodes.get_mut(root).set_sum_center_for_test(changed);
    let (report, structural) = crate::invariants::check_coherence_parts(&graph);
    assert_eq!(structural, Vec::<String>::new());
    assert!(report.violations.iter().any(|finding| finding.starts_with("C05:")));
}

#[test]
fn copy_failures_remain_visible_after_interruption() {
    let nonzero_radius = crate::traits::consistency::Tracked::leaf_for_test(1.0)
        .add(crate::traits::consistency::Tracked::leaf_for_test(1.0))
        .parts()
        .1;
    let assert_copy_failure = |graph: &GvGraph<u64, f64, 8>, site: &str| {
        let (_, structural) = crate::invariants::check_coherence_parts(graph);
        assert!(
            structural.iter().any(|finding| finding.starts_with(site)),
            "missing {site}: {structural:?}"
        );
    };

    let mut entry_value = float_consumer_graph();
    let root = entry_value.g_root.index();
    let own = entry_value.gnodes.get(root).own_value();
    entry_value
        .gnodes
        .get_mut(root)
        .set_own_value(next_representable_positive(own));
    assert_copy_failure(&entry_value, "C02:");

    let mut entry_radius = float_consumer_graph();
    let entry = entry_radius
        .gnodes
        .get(entry_radius.g_root.index())
        .entry
        .expect("root entry");
    entry_radius
        .vnodes
        .get_mut(entry.index())
        .set_intensity_radius_for_test(nonzero_radius);
    assert_copy_failure(&entry_radius, "C02:");

    let mut cache_value = float_consumer_graph();
    let v_root = cache_value.v_root.expect("V root");
    let crate::vnode::VKind::Structural { children, .. } = &mut cache_value.vnodes.get_mut(v_root.index()).kind else {
        panic!("structural V root");
    };
    children.set_intensity_center_for_test(0, next_representable_positive(children.intensity_value(0)));
    assert_copy_failure(&cache_value, "C03:");

    let mut cache_radius = float_consumer_graph();
    let v_root = cache_radius.v_root.expect("V root");
    let crate::vnode::VKind::Structural { children, .. } = &mut cache_radius.vnodes.get_mut(v_root.index()).kind else {
        panic!("structural V root");
    };
    let changed_radius = if children.intensity_pair(0).parts().1 == nonzero_radius {
        crate::traits::consistency::leaf_radius(0.0)
    } else {
        nonzero_radius
    };
    children.set_intensity_radius_for_test(0, changed_radius);
    assert_copy_failure(&cache_radius, "C03:");

    let mut interrupted = float_consumer_graph();
    crate::graph_budget::PANIC_BEFORE_REBALANCE.with(|flag| flag.set(true));
    let first = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| interrupted.observe(42, 100.0)));
    let payload = first.expect_err("injected interruption");
    assert_eq!(panic_text(&*payload), "interrupted before rebalance");
    let entry = interrupted.gnodes.get(interrupted.g_root.index()).entry.expect("root entry");
    interrupted
        .vnodes
        .get_mut(entry.index())
        .set_intensity_radius_for_test(nonzero_radius);
    assert_copy_failure(&interrupted, "C02:");
    assert_commit_refusal(|| interrupted.observe(220, 0.0));
}

#[test]
fn queue_oracle_covers_clone() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    for coordinate in [20, 70, 140, 220] {
        graph.observe(coordinate, 10.0);
    }
    let receiver = crate::gtree::route_to_receiver(&graph.gnodes, graph.g_root, 20, 8);
    let entry = graph.gnodes.get(receiver.index()).entry.expect("receiver entry");
    let raised = graph.gnodes.get(receiver.index()).own_value() + 100.0;
    graph.gnodes.get_mut(receiver.index()).set_own_value(raised);
    graph.vnodes.get_mut(entry.index()).set_intensity_center_for_test(raised);
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, entry, raised);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, entry);
    crate::gtree::recompute_g_sums(&mut graph.gnodes, receiver).unwrap();
    graph.violations = crate::rebalance::find_violated_nodes(&graph.vnodes);
    assert_ne!(graph.violations, []);
    let mut copy = graph.clone();
    assert!(!std::sync::Arc::ptr_eq(
        &graph.consistency_evidence.governance,
        &copy.consistency_evidence.governance
    ));
    assert_eq!(graph.violations, copy.violations);
    crate::rebalance::with_queue_oracle(|| {
        copy.with_test_mutation(|scope| {
            scope.arm();
            let graph = &mut **scope;
            crate::rebalance::rebalance(&mut graph.vnodes, &mut graph.gnodes, &mut graph.violations, 0, 8);
        });
    });
    assert!(crate::rebalance::queue_oracle_saw_violations());
    assert_eq!(crate::rebalance::find_violated_nodes(&copy.vnodes), Vec::new());
    assert_ne!(graph.violations, []);
}

#[test]
fn pending_queue_drains_without_eligible_tip() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    for coordinate in [20, 70, 140, 220] {
        graph.observe(coordinate, 10.0);
    }
    let receiver = crate::gtree::route_to_receiver(&graph.gnodes, graph.g_root, 20, 8);
    let entry = graph.gnodes.get(receiver.index()).entry.expect("receiver entry");
    let raised = graph.gnodes.get(receiver.index()).own_value() + 100.0;
    graph.gnodes.get_mut(receiver.index()).set_own_value(raised);
    graph.vnodes.get_mut(entry.index()).set_intensity_center_for_test(raised);
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, entry, raised);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, entry);
    crate::gtree::recompute_g_sums(&mut graph.gnodes, receiver).unwrap();
    #[cfg(feature = "dynamic-contour-tracking")]
    {
        let keys: Vec<_> = graph.plateaus.keys().copied().collect();
        for key in keys {
            graph.recompute_plateau(&key);
        }
    }
    graph.violations = crate::rebalance::find_violated_nodes(&graph.vnodes);
    assert_ne!(graph.violations, []);
    crate::rebalance::with_queue_oracle(|| {
        graph.with_test_mutation(|scope| {
            let count = scope.gnodes.count();
            assert_eq!(scope.try_maintain_to(count, true).expect("pending repair completes"), 0);
            assert_eq!(scope.violations, []);
            assert_eq!(crate::rebalance::find_violated_nodes(&scope.vnodes), []);
        });
    });
    assert!(crate::rebalance::queue_oracle_saw_violations());
    assert_eq!(graph.commit_state, crate::graph::CommitState::Interrupted);
}

#[test]
fn queue_oracle_covers_absorption_and_removal() {
    crate::rebalance::with_queue_oracle(|| {
        let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
        graph.observe(42, 10.0);
        graph.observe(42, 1.0);
        graph.with_test_mutation(|scope| {
            let root = scope.gnodes.get(scope.g_root.index());
            let child = [root.left, root.right]
                .into_iter()
                .flatten()
                .find(|id| scope.gnodes.get(id.index()).sum_value() > 0.0)
                .expect("nonzero terminal child");
            let entry = scope.gnodes.get(child.index()).entry.expect("child entry");
            counted_evict_tip(scope, entry);
            let graph = &mut **scope;
            crate::rebalance::rebalance(&mut graph.vnodes, &mut graph.gnodes, &mut graph.violations, 0, 8);

            let root = scope.gnodes.get(scope.g_root.index());
            let remaining = [root.left, root.right]
                .into_iter()
                .flatten()
                .next()
                .expect("remaining terminal child");
            let entry = scope.gnodes.get(remaining.index()).entry.expect("remaining child entry");
            let parent = scope.vnodes.get(entry.index()).parent.expect("V parent");
            let crate::vnode::VKind::Structural { children, .. } = &scope.vnodes.get(parent.index()).kind else {
                panic!("V parent must be structural");
            };
            assert_eq!(children.len(), 2, "second removal should collapse a two-child V parent");
            counted_evict_tip(scope, entry);
            let graph = &mut **scope;
            crate::rebalance::rebalance(&mut graph.vnodes, &mut graph.gnodes, &mut graph.violations, 0, 8);
        });
    });
    let events = crate::rebalance::queue_oracle_events();
    for event in ["nonzero absorption", "two-child collapse"] {
        assert!(events.contains(&event), "missing {event}: {events:?}");
    }
}

#[test]
fn queue_oracle_covers_three_to_two_removal() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    graph.observe(42, 10.0);
    graph.split_threshold = 100.0;
    graph.observe(42, 10.0);
    graph.split_threshold = 5.0;
    let left = graph.gnodes.get(graph.g_root.index()).left.expect("bootstrap left child");
    crate::rebalance::with_queue_oracle(|| {
        graph.with_test_mutation(|scope| {
            crate::split::attempt_split(scope, left);
            let entry = scope
                .gnodes
                .iter_occupied()
                .find_map(|(_, node)| {
                    let entry = node.entry?;
                    let parent = scope.vnodes.get(entry.index()).parent?;
                    if !node.is_terminal() {
                        return None;
                    }
                    match &scope.vnodes.get(parent.index()).kind {
                        crate::vnode::VKind::Structural { children, .. } if children.len() == 3 => Some(entry),
                        _ => None,
                    }
                })
                .expect("terminal entry under a three-child V parent");
            counted_evict_tip(scope, entry);
            let graph = &mut **scope;
            crate::rebalance::rebalance(&mut graph.vnodes, &mut graph.gnodes, &mut graph.violations, 0, 8);
        });
    });
    let events = crate::rebalance::queue_oracle_events();
    assert!(
        events.contains(&"three-to-two removal"),
        "missing three-to-two removal: {events:?}"
    );
}

#[test]
fn queue_oracle_covers_repair_regrouping() {
    let (mut vnodes, _, mut violations) = crate::tests::spiked_vtree::SpikedVTree::<f64>::balanced(4)
        .base(1.0)
        .spike(100.0, 4, 1)
        .build();
    assert!(!violations.is_empty(), "spiked tree must need repair");
    let mut gnodes = crate::arena::Arena::new();
    gnodes.alloc(crate::gnode::GNode::<u64, f64>::default());
    crate::rebalance::with_queue_oracle(|| {
        crate::rebalance::rebalance(&mut vnodes, &mut gnodes, &mut violations, u32::MAX, 8);
    });
    assert!(crate::rebalance::queue_oracle_saw_violations());
    assert_eq!(crate::rebalance::find_violated_nodes(&vnodes), Vec::new());
}

fn drain_spike_at_ceiling<V: Accumulator + Inspectable>() -> (
    Result<crate::rebalance::DrainOutcome, crate::rebalance::RepairFailure>,
    usize,
    usize,
) {
    let (mut vnodes, _, mut violations) = crate::tests::spiked_vtree::SpikedVTree::<V>::balanced(4)
        .base(V::from_f64(1.0))
        .spike(V::from_f64(100.0), 4, 1)
        .build();
    assert!(!violations.is_empty(), "spike must queue repair");
    let mut gnodes = crate::arena::Arena::new();
    gnodes.alloc(crate::gnode::GNode::<u64, V>::default());
    let result = crate::rebalance::with_repair_ceiling(0, || {
        crate::rebalance::rebalance_with_entry_state(&mut vnodes, &mut gnodes, &mut violations, u32::MAX, 8, true)
    });
    (result, violations.len(), crate::rebalance::find_violated_nodes(&vnodes).len())
}

#[test]
fn repair_ceiling_preserves_unfinished_work_by_regime() {
    let (opaque, pending, violated) = drain_spike_at_ceiling::<Approx>();
    assert!(matches!(opaque, Err(crate::rebalance::RepairFailure::IncompleteNonnegative)));
    assert!(pending > 0);
    assert!(violated > 0);

    let (signed, pending, violated) = drain_spike_at_ceiling::<OpaqueFloat>();
    assert!(matches!(signed, Ok(crate::rebalance::DrainOutcome::SignedDiagnostic(_))));
    assert!(pending > 0);
    assert!(violated > 0);

    let (exact, pending, violated) = drain_spike_at_ceiling::<u64>();
    assert!(matches!(exact, Ok(crate::rebalance::DrainOutcome::Complete(_))));
    assert_eq!(pending, 0);
    assert_eq!(violated, 0);

    #[cfg(feature = "dynamic-contour-tracking")]
    {
        let (qualified, pending, violated) = drain_spike_at_ceiling::<QualifiedOpaque>();
        assert!(matches!(qualified, Ok(crate::rebalance::DrainOutcome::Complete(_))));
        assert_eq!(pending, 0);
        assert_eq!(violated, 0);
    }

    let (finite, pending, violated) = drain_spike_at_ceiling::<f64>();
    assert!(matches!(finite, Ok(crate::rebalance::DrainOutcome::Complete(_))));
    assert_eq!(pending, 0);
    assert_eq!(violated, 0);
}

#[test]
fn repair_ceiling_refusal_keeps_common_owner_interrupted() {
    let mut graph: GvGraph<u64, Approx, 8> = checked_fixture(Approx(100), 3, None);
    let (vnodes, root, violations) = crate::tests::spiked_vtree::SpikedVTree::<Approx>::balanced(4)
        .base(Approx(1))
        .spike(Approx(100), 4, 1)
        .build();
    let pending = *violations.last().expect("spike must queue a live candidate");
    graph.vnodes = vnodes;
    graph.v_root = Some(root);
    graph.violations = violations;
    let refusal = crate::rebalance::with_repair_ceiling(0, || {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            graph.with_test_mutation(|scope| {
                let count = scope.gnodes.count();
                if let Err(failure) = scope.try_maintain_to(count, true) {
                    scope.panic_legacy_failure(failure);
                }
            });
        }))
    });
    let payload = refusal.expect_err("maintenance must refuse unfinished repair");
    assert_eq!(panic_text(&*payload), "graph repair refused: incomplete nonnegative repair");
    assert_eq!(graph.commit_state, crate::graph::CommitState::Interrupted);
    assert_eq!(graph.violations.last(), Some(&pending));
}

#[test]
fn stale_repair_candidates_do_not_refuse_at_ceiling() {
    let (mut vnodes, root, mut violations) = crate::tests::spiked_vtree::SpikedVTree::<Approx>::balanced(2)
        .spike(Approx(1), 4, 0)
        .build();
    assert_eq!(violations, Vec::new());
    let dead = crate::handle::VSlotPointer::from_index(999);
    assert!(!vnodes.is_occupied(dead.index()));
    violations.push(dead);
    violations.push(root);
    let mut gnodes = crate::arena::Arena::new();
    gnodes.alloc(crate::gnode::GNode::<u64, Approx>::default());
    let result = crate::rebalance::with_repair_ceiling(0, || {
        crate::rebalance::rebalance_with_entry_state(&mut vnodes, &mut gnodes, &mut violations, u32::MAX, 8, true)
    });
    assert!(matches!(result, Ok(crate::rebalance::DrainOutcome::Complete(_))));
    assert_eq!(violations, Vec::new());
}

#[test]
fn resolver_return_requeues_live_residual() {
    let (vnodes, _, mut violations) = crate::tests::spiked_vtree::SpikedVTree::<u64>::balanced(4)
        .base(1)
        .spike(100, 4, 1)
        .build();
    let candidate = violations.pop().expect("spike must queue repair");
    assert!(crate::rebalance::is_violated(&vnodes, candidate));
    crate::rebalance::requeue_residual(&vnodes, candidate, vnodes.generation(candidate.index()), &mut violations, 1);
    assert_eq!(violations.last(), Some(&candidate));
}

#[test]
fn declined_split_retains_queued_receiver() {
    let mut graph: GvGraph<u64, u64, 8> = checked_fixture(5, 3, None);
    graph.observe(42, 10);
    graph.split_threshold = 100;
    graph.observe(42, 10);
    graph.split_threshold = 5;
    let root = graph.g_root;
    let left = graph.gnodes.get(root.index()).left.expect("bootstrap left child");
    graph.with_test_mutation(|scope| {
        crate::split::attempt_split(scope, left);
        let graph = &mut **scope;
        let new_gnodes = crate::rebalance::rebalance(&mut graph.vnodes, &mut graph.gnodes, &mut graph.violations, 0, 8);
        graph.handle_legacy_promotes(&new_gnodes);
        scope.complete_borrowed();
    });
    let right = graph.gnodes.get(root.index()).right.expect("bootstrap right child");
    let entry = graph.gnodes.get(right.index()).entry.expect("right entry");
    let parent = graph.vnodes.get(entry.index()).parent.expect("V parent");
    let crate::vnode::VKind::Structural { children, .. } = &graph.vnodes.get(parent.index()).kind else {
        panic!("V parent must be structural");
    };
    assert_eq!(children.len(), 3, "preprocessing requires a ternary parent");
    graph.gnodes.get_mut(right.index()).set_own_value(1000);
    crate::gtree::recompute_g_sums(&mut graph.gnodes, right).expect("represented fixture fold");
    graph.vnodes.get_mut(entry.index()).set_intensity_center_for_test(1000);
    crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, entry, 1000);
    crate::vtree::propagate_v_sums(&mut graph.vnodes, entry);
    graph.live_depth_create = 0;
    graph.violations = crate::rebalance::find_violated_nodes(&graph.vnodes);
    assert!(
        graph.violations.contains(&entry),
        "the manually raised receiver starts queued"
    );
    {
        graph.with_test_mutation(|scope| {
            crate::split::attempt_split(scope, right);
            assert_eq!(scope.node_count(), 5, "the post-contraction depth gate declines creation");
            assert!(crate::rebalance::is_violated(&scope.vnodes, entry));
            crate::rebalance::with_queue_oracle(|| {
                crate::rebalance::assert_producer_queue_coverage(&scope.vnodes, &scope.violations);
            });
            assert!(
                scope.violations.contains(&entry),
                "the declined split retains its current candidate"
            );
        });
    }
    assert_eq!(graph.commit_state, crate::graph::CommitState::Interrupted);
}

fn split_decline_triple<V: Accumulator>(
    vnodes: &mut crate::arena::Arena<crate::vnode::VNode<V>>,
    children: [crate::handle::VSlotPointer; 3],
) -> crate::handle::VSlotPointer {
    use std::sync::atomic::AtomicU32;

    use crate::handle::VSlotPointer;
    use crate::vnode::{PackedChildren, VKind, VNode};

    let pairs = children.map(|id| vnodes.get(id.index()).intensity_pair());
    let parent = VSlotPointer::from_index(
        vnodes
            .alloc(VNode {
                intensity: pairs[0].add(pairs[1]).add(pairs[2]),
                parent: None,
                cached_depth: AtomicU32::new(0),
                kind: VKind::Structural {
                    children: PackedChildren::new_3_pairs(
                        (children[0], pairs[0]),
                        (children[1], pairs[1]),
                        (children[2], pairs[2]),
                    ),
                    has_evictable: true,
                },
            })
            .0,
    );
    for id in children {
        vnodes.get_mut(id.index()).parent = Some(parent);
    }
    parent
}

fn split_decline_pair<V: Accumulator>(
    vnodes: &mut crate::arena::Arena<crate::vnode::VNode<V>>,
    children: [crate::handle::VSlotPointer; 2],
) -> crate::handle::VSlotPointer {
    use std::sync::atomic::AtomicU32;

    use crate::handle::VSlotPointer;
    use crate::vnode::{PackedChildren, VKind, VNode};

    let pairs = children.map(|id| vnodes.get(id.index()).intensity_pair());
    let parent = VSlotPointer::from_index(
        vnodes
            .alloc(VNode {
                intensity: pairs[0].add(pairs[1]),
                parent: None,
                cached_depth: AtomicU32::new(0),
                kind: VKind::Structural {
                    children: PackedChildren::new_2_pairs((children[0], pairs[0]), (children[1], pairs[1])),
                    has_evictable: true,
                },
            })
            .0,
    );
    for id in children {
        vnodes.get_mut(id.index()).parent = Some(parent);
    }
    parent
}

fn split_decline_fixture<V: Accumulator + Inspectable>(
    depth: u32,
    hard: Option<u64>,
    isolated_receiver: bool,
) -> (GvGraph<u64, V, 8>, crate::handle::GSlotPointer) {
    use std::sync::atomic::{AtomicU32, Ordering};

    use crate::arena::Arena;
    use crate::handle::VSlotPointer;
    use crate::traits::consistency::Tracked;
    use crate::vnode::{VKind, VNode};

    let mut graph: GvGraph<u64, V, 8> = checked_fixture(V::from_f64(5.0), depth, hard);
    let (mut gnodes, gids) = split_dependency_gnodes::<V>();
    let values = if hard.is_some() {
        [50, 50, 0, 20, 19, 6, 6]
    } else if isolated_receiver {
        [10, 6, 0, 10, 5, 0, 0]
    } else {
        [10, 10, 0, 6, 5, 0, 0]
    };
    for (id, value) in gids.iter().zip(values) {
        let node = gnodes.get_mut(id.index());
        node.set_own_value(V::from_f64(f64::from(value)));
        node.set_sum_center_for_test(V::from_f64(f64::from(value)));
    }
    let sums = if hard.is_some() {
        [(0, 151), (1, 89), (2, 12)]
    } else {
        [(0, 31), (1, 21), (2, 0)]
    };
    for (index, sum) in sums {
        gnodes
            .get_mut(gids[index].index())
            .set_sum_center_for_test(V::from_f64(f64::from(sum)));
    }
    let mut vnodes = Arena::new();
    let mut entries = Vec::new();
    for (index, (&gnode, value)) in gids.iter().zip(values).enumerate() {
        let id = VSlotPointer::from_index(
            vnodes
                .alloc(VNode {
                    intensity: Tracked::leaf_for_test(V::from_f64(f64::from(value))),
                    parent: None,
                    cached_depth: AtomicU32::new(0),
                    kind: VKind::Entry {
                        gnode,
                        is_exposed: index >= 3,
                        is_evictable: index >= 3,
                    },
                })
                .0,
        );
        gnodes.get_mut(gnode.index()).entry = Some(id);
        entries.push(id);
    }
    let structural_sibling = split_decline_pair(&mut vnodes, [entries[4], entries[5]]);
    let p = split_decline_triple(&mut vnodes, [entries[1], entries[3], structural_sibling]);
    let q = split_decline_pair(&mut vnodes, [entries[2], entries[6]]);
    let root = split_decline_triple(&mut vnodes, [entries[0], p, q]);
    let mut stack = vec![(root, 0)];
    while let Some((id, depth)) = stack.pop() {
        vnodes.get(id.index()).cached_depth.store(depth, Ordering::Relaxed);
        if let VKind::Structural { children, .. } = &vnodes.get(id.index()).kind {
            stack.extend(children.iter().map(|(child, _)| (child, depth + 1)));
        }
    }
    graph.gnodes = gnodes;
    graph.vnodes = vnodes;
    graph.g_root = gids[0];
    graph.v_root = Some(root);
    graph.node_count = 7;
    graph.terminal_count = 4;
    #[cfg(feature = "dynamic-contour-tracking")]
    {
        use crate::plateau::PlateauBasis;

        let plateaus = graph.build_plateaus();
        graph.replace_plateau_values_for_test(plateaus);
        graph.plateau_basis = PlateauBasis::new();
        let keys: Vec<_> = graph.plateaus.keys().copied().collect();
        for key in keys {
            graph.plateau_basis.insert(key, gids[0]);
        }
    }
    let (numerical, structural) = crate::invariants::check_coherence_parts(&graph);
    assert!(
        numerical.violations.is_empty(),
        "decline fixture stores coherent values: {numerical:?}"
    );
    assert!(structural.is_empty(), "decline fixture stores coherent links: {structural:?}");
    graph.violations = crate::rebalance::find_violated_nodes(&graph.vnodes);
    assert!(
        graph.violations.is_empty(),
        "decline fixture starts without pending violations"
    );
    (graph, gids[3])
}

fn check_decline_after_preprocessing(depth: u32, hard: Option<u64>, route: &'static str) {
    let (mut graph, target) = split_decline_fixture::<u64>(depth, hard, false);
    let entry = graph.gnodes.get(target.index()).entry.expect("target has an entry");
    let former_parent = graph.vnodes.get(entry.index()).parent.expect("target has a parent");
    {
        crate::rebalance::with_queue_oracle(|| {
            graph.with_test_mutation(|scope| {
                crate::split::attempt_split(scope, target);
                assert_eq!(scope.node_count(), 7, "later gate declines child creation");
                let merged = scope
                    .vnodes
                    .get(entry.index())
                    .parent
                    .expect("contraction reparents the receiver");
                assert_ne!(merged, former_parent, "preprocessing changes the receiver's parent");
                assert!(
                    crate::rebalance::is_violated(&scope.vnodes, merged),
                    "merged node exceeds its uncle"
                );
                assert_eq!(scope.violations, [merged], "only the merged node is queued by contraction");
            });
        });
    }
    let events = crate::rebalance::queue_oracle_events();
    assert!(events.contains(&"split preprocessing"), "contraction route is recorded");
    assert!(events.contains(&route), "the expected decline route is recorded");
}

#[test]
fn split_depth_decline_after_preprocessing_has_one_candidate() {
    check_decline_after_preprocessing(2, None, "split depth decline after preprocessing");
}

#[test]
fn split_admission_decline_after_preprocessing_has_one_candidate() {
    let (mut graph, target) = split_decline_fixture::<u64>(8, Some(15), false);
    let root = graph.g_root;
    let right = graph.gnodes.get(root.index()).right.expect("right G branch");
    let first = graph.gnodes.get(right.index()).left.expect("first right leaf");
    let second = graph.gnodes.get(right.index()).right.expect("second right leaf");
    graph.with_test_mutation(|scope| {
        crate::split::attempt_split(scope, first);
        assert_eq!(scope.node_count(), 9, "first prior split grows G storage");
        crate::split::attempt_split(scope, second);
        assert_eq!(scope.node_count(), 11, "second prior split grows G storage");
        let third = scope
            .gnodes
            .get(first.index())
            .left
            .expect("first split created a left child");
        let third_entry = scope.gnodes.get(third.index()).entry.expect("left child has a V entry");
        scope.gnodes.get_mut(third.index()).set_own_value(6);
        crate::gtree::recompute_g_sums(&mut scope.gnodes, third).expect("represented fixture fold");
        scope.vnodes.get_mut(third_entry.index()).set_intensity_center_for_test(6);
        crate::vtree::update_parent_cached_intensity(&mut scope.vnodes, third_entry, 6);
        crate::vtree::propagate_v_sums(&mut scope.vnodes, third_entry);
        crate::split::attempt_split(scope, third);
        assert_eq!(scope.node_count(), 13, "third prior split grows G storage");
        let fourth = scope
            .gnodes
            .get(second.index())
            .left
            .expect("second split created a left child");
        let fourth_entry = scope.gnodes.get(fourth.index()).entry.expect("left child has a V entry");
        scope.gnodes.get_mut(fourth.index()).set_own_value(6);
        crate::gtree::recompute_g_sums(&mut scope.gnodes, fourth).expect("represented fixture fold");
        scope.vnodes.get_mut(fourth_entry.index()).set_intensity_center_for_test(6);
        crate::vtree::update_parent_cached_intensity(&mut scope.vnodes, fourth_entry, 6);
        crate::vtree::propagate_v_sums(&mut scope.vnodes, fourth_entry);
        crate::split::attempt_split(scope, fourth);
        assert_eq!(scope.node_count(), 15, "four prior splits reach the hard ceiling");
        let (numerical, structural) = crate::invariants::check_coherence_parts(scope);
        assert!(
            numerical.violations.is_empty(),
            "in-flight setup retains represented values: {numerical:?}"
        );
        assert!(structural.is_empty(), "in-flight setup retains links: {structural:?}");
        let existing = crate::rebalance::find_violated_nodes(&scope.vnodes);
        assert!(
            existing.is_empty(),
            "the target starts without an unrelated violation: {existing:?}"
        );
        assert!(scope.violations.is_empty(), "admission setup leaves no stale candidates");
        let entry = scope.gnodes.get(target.index()).entry.expect("target has a V entry");
        let former_parent = scope.vnodes.get(entry.index()).parent.expect("target has a V parent");
        crate::rebalance::with_queue_oracle(|| crate::split::attempt_split(scope, target));
        assert_eq!(scope.node_count(), 15, "admission declines two more G children");
        let merged = scope
            .vnodes
            .get(entry.index())
            .parent
            .expect("contraction reparents receiver");
        assert_ne!(merged, former_parent, "preprocessing changes the receiver's parent");
        assert_eq!(
            scope.violations,
            [merged],
            "only the contraction scheduler queues the merged node"
        );
    });
    let events = crate::rebalance::queue_oracle_events();
    assert!(events.contains(&"split preprocessing"), "contraction route is recorded");
    assert!(
        events.contains(&"split admission decline after preprocessing"),
        "admission route is recorded"
    );
}

#[test]
fn catalytic_split_after_preprocessing_uses_reparented_receiver() {
    check_catalytic_split_after_preprocessing(false);
}

#[test]
fn catalytic_split_after_preprocessing_keeps_isolated_receiver() {
    check_catalytic_split_after_preprocessing(true);
}

fn check_catalytic_split_after_preprocessing(isolated_receiver: bool) {
    let (mut graph, target) = split_decline_fixture::<f64>(3, None, isolated_receiver);
    let entry = graph.gnodes.get(target.index()).entry.expect("target has an entry");
    let former_parent = graph.vnodes.get(entry.index()).parent.expect("target has a parent");
    let crate::vnode::VKind::Structural {
        children: former_children,
        ..
    } = &graph.vnodes.get(former_parent.index()).kind
    else {
        panic!("the receiver has a structural parent");
    };
    let sibling = former_children
        .iter()
        .map(|(id, _)| id)
        .find(|id| matches!(&graph.vnodes.get(id.index()).kind, crate::vnode::VKind::Structural { .. }))
        .expect("receiver has a structural sibling");
    let crate::vnode::VKind::Structural {
        children: sibling_children,
        ..
    } = &graph.vnodes.get(sibling.index()).kind
    else {
        panic!("the sibling is structural");
    };
    assert_eq!(sibling_children.len(), 2, "structural sibling starts binary");
    crate::rebalance::take_current_candidate_visits();
    crate::rebalance::take_repair_refold_visits();
    {
        crate::rebalance::with_queue_oracle(|| {
            graph.with_test_mutation(|scope| {
                crate::split::attempt_split(scope, target);
                assert_eq!(
                    scope.node_count(),
                    9,
                    "post-contraction catalytic split creates two G children"
                );
                let parent = scope.vnodes.get(entry.index()).parent.expect("receiver remains linked");
                assert_eq!(
                    parent == former_parent,
                    isolated_receiver,
                    "preprocessing keeps only the heaviest receiver under the old parent"
                );
                assert_catalytic_completed_roles(scope, target, sibling, isolated_receiver);
            });
        });
    }
    let events = crate::rebalance::queue_oracle_events();
    assert!(events.contains(&"split preprocessing"), "preprocessing route is recorded");
    assert!(
        events.contains(&"catalytic split with preprocessing"),
        "post-contraction catalytic route is recorded"
    );
    let receiver_route = if isolated_receiver {
        "catalytic split with preprocessing isolated receiver"
    } else {
        "catalytic split with preprocessing moved receiver"
    };
    assert!(
        events.contains(&receiver_route),
        "the completed receiver position is recorded"
    );
}

fn assert_catalytic_completed_roles(
    graph: &GvGraph<u64, f64, 8>,
    target: crate::handle::GSlotPointer,
    sibling: crate::handle::VSlotPointer,
    isolated_receiver: bool,
) {
    let target_gnode = graph.gnodes.get(target.index());
    let entry = target_gnode.entry.expect("receiver has an entry");
    let parent = graph.vnodes.get(entry.index()).parent.expect("receiver remains linked");
    let crate::vnode::VKind::Structural { children, .. } = &graph.vnodes.get(parent.index()).kind else {
        panic!("the receiver has a structural parent");
    };
    let first_gchild = target_gnode.left.expect("split creates left G child");
    let second_gchild = target_gnode.right.expect("split creates right G child");
    let new_entries =
        [first_gchild, second_gchild].map(|id| graph.gnodes.get(id.index()).entry.expect("split child has an entry"));
    let newborn = graph
        .vnodes
        .get(new_entries[0].index())
        .parent
        .expect("new entry has a parent");
    assert_eq!(
        graph.vnodes.get(new_entries[1].index()).parent,
        Some(newborn),
        "both new entries share the newborn structural node"
    );
    assert_eq!(
        graph.vnodes.get(newborn.index()).parent,
        Some(parent),
        "newborn is below the receiver's parent"
    );
    let current_sibling = children
        .iter()
        .map(|(id, _)| id)
        .find(|id| *id != entry && *id != newborn)
        .expect("newborn has a structural sibling");
    assert_eq!(
        current_sibling == sibling,
        !isolated_receiver,
        "the sibling is read from the completed contraction"
    );
    let crate::vnode::VKind::Structural {
        children: current_sibling_children,
        ..
    } = &graph.vnodes.get(current_sibling.index()).kind
    else {
        panic!("current sibling is structural");
    };
    let current_sibling_children: Vec<_> = current_sibling_children.iter().map(|(id, _)| id).collect();
    assert_eq!(current_sibling_children.len(), 2, "current sibling is binary");
    let visits = crate::rebalance::take_current_candidate_visits();
    let start = visits
        .iter()
        .position(|visited| *visited == newborn)
        .expect("newborn structural node is visited");
    let expected = [
        newborn,
        new_entries[0],
        new_entries[1],
        current_sibling_children[0],
        current_sibling_children[1],
    ];
    assert_eq!(
        visits.get(start..start + expected.len()),
        Some(expected.as_slice()),
        "catalytic scheduler visits the newborn and current sibling roles in order"
    );
    let refold_visits = crate::rebalance::take_repair_refold_visits();
    assert!(
        refold_visits.contains(&parent),
        "post-contraction parent enters the rounded refold walk"
    );
}

#[test]
fn queue_oracle_covers_spike_variants() {
    let mut exercised = 0;
    let mut events = std::collections::BTreeSet::new();
    for (depth, every, count) in [(3, 4, 1), (4, 4, 1), (4, 8, 1), (5, 8, 1), (5, 8, 3)] {
        let (mut vnodes, _, mut violations) = crate::tests::spiked_vtree::SpikedVTree::<f64>::balanced(depth)
            .base(1.0)
            .spike(100.0, every, count)
            .build();
        if violations.is_empty() {
            continue;
        }
        exercised += 1;
        let mut gnodes = crate::arena::Arena::new();
        gnodes.alloc(crate::gnode::GNode::<u64, f64>::default());
        crate::rebalance::with_queue_oracle(|| {
            crate::rebalance::rebalance(&mut vnodes, &mut gnodes, &mut violations, u32::MAX, 8);
        });
        assert!(crate::rebalance::queue_oracle_saw_violations());
        events.extend(crate::rebalance::queue_oracle_events());
        assert_eq!(crate::rebalance::find_violated_nodes(&vnodes), Vec::new());
    }
    assert!(exercised >= 3, "at least three spike shapes should need repair");
    for event in ["standard promotion", "skip promotion"] {
        assert!(events.contains(event), "missing {event}: {events:?}");
    }
}

#[test]
fn queue_oracle_covers_parent_contraction() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    graph.observe(42, 10.0);
    graph.split_threshold = 100.0;
    graph.observe(42, 10.0);
    graph.split_threshold = 5.0;
    let root = graph.g_root;
    let left = graph.gnodes.get(root.index()).left.expect("bootstrap left child");
    let right = graph.gnodes.get(root.index()).right.expect("bootstrap right child");
    crate::rebalance::with_queue_oracle(|| {
        graph.with_test_mutation(|scope| {
            crate::split::attempt_split(scope, left);
            let entry = scope.gnodes.get(right.index()).entry.expect("right entry");
            let parent = scope.vnodes.get(entry.index()).parent.expect("V parent");
            let crate::vnode::VKind::Structural { children, .. } = &scope.vnodes.get(parent.index()).kind else {
                panic!("V parent must be structural");
            };
            assert_eq!(children.len(), 3);

            let graph = &mut **scope;
            graph.gnodes.get_mut(right.index()).set_own_value(1000.0);
            crate::gtree::recompute_g_sums(&mut graph.gnodes, right).unwrap();
            graph.vnodes.get_mut(entry.index()).set_intensity_center_for_test(1000.0);
            graph
                .vnodes
                .get_mut(entry.index())
                .set_intensity_radius_for_test(crate::traits::consistency::leaf_radius(1000.0));
            crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, entry, 1000.0);
            crate::vtree::propagate_v_sums(&mut graph.vnodes, entry);
            #[cfg(feature = "dynamic-contour-tracking")]
            {
                let keys: Vec<_> = graph.plateaus.keys().copied().collect();
                for key in keys {
                    graph.recompute_plateau(&key);
                }
            }
            graph.violations = crate::rebalance::find_violated_nodes(&graph.vnodes);
            assert_ne!(graph.violations, Vec::new());
            let removable = graph.gnodes.get(left.index()).left.expect("split left child");
            let removable_entry = graph.gnodes.get(removable.index()).entry.expect("terminal entry");
            counted_evict_tip(scope, removable_entry);
            assert_ne!(crate::rebalance::find_violated_nodes(&scope.vnodes), []);
            let graph = &mut **scope;
            crate::rebalance::rebalance(&mut graph.vnodes, &mut graph.gnodes, &mut graph.violations, 0, 8);
        });
    });
    assert!(crate::rebalance::queue_oracle_saw_violations());
    let events = crate::rebalance::queue_oracle_events();
    assert!(
        events.contains(&"parent contraction"),
        "missing parent contraction: {events:?}"
    );
}

#[test]
fn queue_oracle_covers_grandparent_contraction() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    graph.observe(42, 10.0);
    graph.split_threshold = 100.0;
    graph.observe(42, 10.0);
    graph.split_threshold = 5.0;
    let left = graph.gnodes.get(graph.g_root.index()).left.expect("bootstrap left child");
    crate::rebalance::with_queue_oracle(|| {
        graph.with_test_mutation(|scope| {
            crate::split::attempt_split(scope, left);
            let grandchild = scope.gnodes.get(left.index()).left.expect("catalytic left child");
            let entry = scope.gnodes.get(grandchild.index()).entry.expect("grandchild entry");
            let parent = scope.vnodes.get(entry.index()).parent.expect("V parent");
            let grandparent = scope.vnodes.get(parent.index()).parent.expect("V grandparent");
            let crate::vnode::VKind::Structural { children, .. } = &scope.vnodes.get(grandparent.index()).kind else {
                panic!("V grandparent must be structural");
            };
            assert_eq!(children.len(), 3);

            let graph = &mut **scope;
            graph.gnodes.get_mut(grandchild.index()).set_own_value(1000.0);
            crate::gtree::recompute_g_sums(&mut graph.gnodes, grandchild).unwrap();
            graph.vnodes.get_mut(entry.index()).set_intensity_center_for_test(1000.0);
            graph
                .vnodes
                .get_mut(entry.index())
                .set_intensity_radius_for_test(crate::traits::consistency::leaf_radius(1000.0));
            crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, entry, 1000.0);
            crate::vtree::propagate_v_sums(&mut graph.vnodes, entry);
            graph.violations = crate::rebalance::find_violated_nodes(&graph.vnodes);
            assert!(crate::rebalance::is_violated(&graph.vnodes, entry));
            graph.violations.retain(|candidate| *candidate != entry);
            graph.violations.push(entry);
            crate::rebalance::rebalance(&mut graph.vnodes, &mut graph.gnodes, &mut graph.violations, 0, 8);
        });
    });
    assert!(crate::rebalance::queue_oracle_saw_violations());
    let events = crate::rebalance::queue_oracle_events();
    assert!(
        events.contains(&"grandparent contraction"),
        "missing grandparent contraction: {events:?}"
    );
}

#[test]
fn missing_grandparent_after_contraction_is_structural_failure() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    graph.observe(42, 10.0);
    graph.split_threshold = 100.0;
    graph.observe(42, 10.0);
    graph.split_threshold = 5.0;
    let left = graph.gnodes.get(graph.g_root.index()).left.expect("bootstrap left child");
    let expected_entry = Cell::new(None);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        graph.with_test_mutation(|scope| {
            crate::split::attempt_split(scope, left);
            let grandchild = scope.gnodes.get(left.index()).left.expect("catalytic left child");
            let entry = scope.gnodes.get(grandchild.index()).entry.expect("grandchild entry");
            expected_entry.set(Some(entry));
            let graph = &mut **scope;
            graph.gnodes.get_mut(grandchild.index()).set_own_value(1000.0);
            crate::gtree::recompute_g_sums(&mut graph.gnodes, grandchild).unwrap();
            graph.vnodes.get_mut(entry.index()).set_intensity_center_for_test(1000.0);
            graph
                .vnodes
                .get_mut(entry.index())
                .set_intensity_radius_for_test(crate::traits::consistency::leaf_radius(1000.0));
            crate::vtree::update_parent_cached_intensity(&mut graph.vnodes, entry, 1000.0);
            crate::vtree::propagate_v_sums(&mut graph.vnodes, entry);
            graph.violations = crate::rebalance::find_violated_nodes(&graph.vnodes);
            assert!(crate::rebalance::is_violated(&graph.vnodes, entry));
            graph.violations.retain(|candidate| *candidate != entry);
            graph.violations.push(entry);
            crate::rebalance::force_missing_grandparent_after_contraction();
            crate::rebalance::rebalance(&mut graph.vnodes, &mut graph.gnodes, &mut graph.violations, 0, 8)
        })
    }));
    let payload = result.expect_err("broken contraction ancestry must refuse repair");
    assert_eq!(
        panic_text(&*payload),
        "graph repair refused: structural failure: no grandparent after g-contraction"
    );
    assert_eq!(graph.commit_state, crate::graph::CommitState::Interrupted);
    assert_eq!(graph.violations.last().copied(), expected_entry.get());
}

#[test]
fn queue_oracle_covers_bootstrap_split_and_decay() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    crate::rebalance::with_queue_oracle(|| {
        graph.observe(42, 0.0);
        assert_eq!(graph.structural_mutation_counts().splits, 0);
        graph.observe(42, 10.0);
    });
    assert!(graph.structural_mutation_counts().splits > 0);
    let events = crate::rebalance::queue_oracle_events();
    assert!(events.contains(&"bootstrap split"), "missing bootstrap split: {events:?}");

    crate::rebalance::with_queue_oracle(|| graph.decay(graph.g_root(), 0.5, 0.0));
}

#[test]
fn queue_oracle_covers_zero_absorption() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    crate::rebalance::with_queue_oracle(|| {
        graph.observe(42, 10.0);
        let root = graph.gnodes.get(graph.g_root.index());
        let child = root.left.expect("bootstrap left child");
        assert_eq!(graph.gnodes.get(child.index()).own_value(), 0.0);
        let entry = graph.gnodes.get(child.index()).entry.expect("zero child entry");
        graph.with_test_mutation(|scope| counted_evict_tip(scope, entry));
        crate::rebalance::rebalance(&mut graph.vnodes, &mut graph.gnodes, &mut graph.violations, 0, 8);
    });
    let events = crate::rebalance::queue_oracle_events();
    assert!(events.contains(&"zero absorption"), "missing zero absorption: {events:?}");
}

#[test]
fn queue_oracle_covers_catalytic_split() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    crate::rebalance::with_queue_oracle(|| {
        for _ in 0..5 {
            graph.observe(42, 10.0);
        }
    });
    assert!(graph.structural_mutation_counts().splits > 1);
    let events = crate::rebalance::queue_oracle_events();
    assert!(events.contains(&"catalytic split"), "missing catalytic split: {events:?}");
    assert!(
        events.contains(&"catalytic split without preprocessing"),
        "missing direct catalytic route: {events:?}"
    );
}

#[test]
fn queue_oracle_covers_selective_decay() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    graph.observe(42, 10.0);
    graph.observe(200, 20.0);
    crate::rebalance::with_queue_oracle(|| graph.decay(graph.g_root(), 0.5, 0.5));
}

#[test]
fn mixed_binary32_history_keeps_queue_and_values_coherent() {
    let config = (5.0f32, 5, Some(48));
    let mut graph: GvGraph<u64, f32, 8> = checked_fixture(config.0, config.1, config.2);
    let mut lowers = 0;
    crate::rebalance::with_queue_oracle(|| {
        for step in 0..400u64 {
            let coord = (step * 73) % 256;
            graph.observe(coord, 1.1f32);
            let receiver = crate::gtree::route_to_receiver(&graph.gnodes, graph.g_root, coord, 8);
            if step % 3 == 0 && graph.gnodes.get(receiver.index()).own_value() >= 0.3 {
                graph.observe(coord, -0.3f32);
                lowers += 1;
            }
            if step % 37 == 0 {
                graph.decay(graph.g_root(), 0.9, if step % 2 == 0 { 0.0 } else { 0.7 });
            }
            if step % 61 == 0 {
                graph = graph.clone();
            }
            if step % 25 == 0 {
                let report = crate::invariants::check_all_invariants(&graph);
                assert!(report.violations.is_empty(), "step {step}: {report:?}");
            }
        }
    });
    assert!(lowers > 0);
}

#[test]
fn mixed_binary64_history_keeps_queue_and_values_coherent() {
    let mut config = (5.0, 3, None);
    config.1 = 5;
    config.2 = Some(48);
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(config.0, config.1, config.2);
    let mut lowers = 0;
    crate::rebalance::with_queue_oracle(|| {
        for step in 0..400u64 {
            let coord = (step * 73) % 256;
            graph.observe(coord, 1.1f64);
            let receiver = crate::gtree::route_to_receiver(&graph.gnodes, graph.g_root, coord, 8);
            if step % 3 == 0 && graph.gnodes.get(receiver.index()).own_value() >= 0.3 {
                graph.observe(coord, -0.3f64);
                lowers += 1;
            }
            if step % 37 == 0 {
                graph.decay(graph.g_root(), 0.9, if step % 2 == 0 { 0.0 } else { 0.7 });
            }
            if step % 61 == 0 {
                graph = graph.clone();
            }
            if step % 25 == 0 {
                let report = crate::invariants::check_all_invariants(&graph);
                assert!(report.violations.is_empty(), "step {step}: {report:?}");
            }
        }
    });
    assert!(lowers > 0);
}

#[test]
fn queue_oracle_covers_legacy_promotion() {
    let mut graph: GvGraph<u64, f64, 4> = checked_fixture(5.0, 3, None);
    graph.observe(3, 10.0);
    let parent = graph.gnodes.get(graph.g_root.index()).left.expect("bootstrap child");
    let parent_entry = graph.gnodes.get(parent.index()).entry.expect("parent entry");
    crate::rebalance::with_queue_oracle(|| {
        graph.with_test_mutation(|scope| {
            scope.arm();
            scope.gnodes.get_mut(parent.index()).set_own_value(10.0);
            crate::gtree::recompute_g_sums(&mut scope.gnodes, parent).unwrap();
            scope.vnodes.get_mut(parent_entry.index()).set_intensity_center_for_test(10.0);
            scope
                .vnodes
                .get_mut(parent_entry.index())
                .set_intensity_radius_for_test(crate::traits::consistency::leaf_radius(10.0));
            crate::vtree::update_parent_cached_intensity(&mut scope.vnodes, parent_entry, 10.0);
            crate::vtree::propagate_v_sums(&mut scope.vnodes, parent_entry);
            crate::split::attempt_split(scope, parent);
            let child = scope.gnodes.get(parent.index()).left.expect("nested child");
            let child_entry = scope.gnodes.get(child.index()).entry.expect("child entry");
            counted_evict_tip(scope, child_entry);
            scope.gnodes.get_mut(parent.index()).set_own_value(1000.0);
            crate::gtree::recompute_g_sums(&mut scope.gnodes, parent).unwrap();
            scope
                .vnodes
                .get_mut(parent_entry.index())
                .set_intensity_center_for_test(1000.0);
            scope
                .vnodes
                .get_mut(parent_entry.index())
                .set_intensity_radius_for_test(crate::traits::consistency::leaf_radius(1000.0));
            crate::vtree::update_parent_cached_intensity(&mut scope.vnodes, parent_entry, 1000.0);
            crate::vtree::propagate_v_sums(&mut scope.vnodes, parent_entry);
            scope.violations = crate::rebalance::find_violated_nodes(&scope.vnodes);
            assert!(
                scope.violations.contains(&parent_entry),
                "semi-internal entry must violate the key"
            );
            {
                let graph = &mut **scope;
                crate::rebalance::rebalance(&mut graph.vnodes, &mut graph.gnodes, &mut graph.violations, 0, 4);
                #[cfg(feature = "dynamic-contour-tracking")]
                {
                    let keys: Vec<_> = graph.plateaus.keys().copied().collect();
                    for key in keys {
                        graph.recompute_plateau(&key);
                    }
                }
                assert!(graph.violations.is_empty(), "the primitive sequence must finish its repair");
            }
            scope.complete_borrowed();
        });
    });
    let events = crate::rebalance::queue_oracle_events();
    assert!(events.contains(&"legacy promotion"), "missing legacy promotion: {events:?}");
}

#[cfg(feature = "dynamic-contour-tracking")]
#[test]
fn missing_plateau_radius_owner_is_reported() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    graph.observe(42, 10.0);
    let key = *graph.plateaus.keys().next().expect("plateau");
    graph.remove_plateau_radius_for_test(key);
    let report = crate::invariants::check_all_invariants(&graph);
    assert!(
        report
            .violations
            .iter()
            .any(|message| message.contains("Plateau radii: missing evidence"))
    );
}

#[cfg(feature = "dynamic-contour-tracking")]
#[test]
fn eviction_rebuilds_every_affected_plateau_reference() {
    type Graph = GvGraph<u64, f32, 8>;
    fn leaf_sum(graph: &Graph, id: crate::handle::GSlotPointer) -> f64 {
        let node = graph.gnodes.get(id.index());
        // These same-scale binary32 leaves share a power-of-two unit. Their
        // bounded total fits in binary64 without rounding.
        f64::from(node.own_value())
            + node.left.map_or(0.0, |child| leaf_sum(graph, child))
            + node.right.map_or(0.0, |child| leaf_sum(graph, child))
    }
    fn check_plateaus(graph: &Graph) {
        for (&key, plateau) in &graph.plateaus {
            let reference = graph
                .plateau_basis
                .basis_elements(&key)
                .iter()
                .map(|&id| leaf_sum(graph, id))
                .sum();
            let (center, radius) = graph.plateau_sum_pair(key).parts();
            assert!(
                crate::traits::consistency::radius_covers_reference(center, radius, reference),
                "plateau {key:?} misses its represented leaves"
            );
            assert_eq!(center, plateau.sum);
        }
    }

    let config = (5.0f32, 5, None);
    let mut graph: Graph = checked_fixture(config.0, config.1, config.2);
    for coord in 0..256 {
        graph.observe(coord, 6.1f32);
    }
    check_plateaus(&graph);

    let find_candidate = |graph: &Graph| {
        graph.gnodes.iter_occupied().find_map(|(index, node)| {
            if !node.is_terminal() || node.sum_value() <= 0.0 {
                return None;
            }
            let mut keys = std::collections::BTreeSet::new();
            let mut cursor = node.parent;
            while let Some(id) = cursor {
                if let Some(key) = graph.plateau_basis.plateau_key(id) {
                    keys.insert(key);
                }
                cursor = graph.gnodes.get(id.index()).parent;
            }
            (keys.len() >= 2).then_some(crate::handle::GSlotPointer::from_index(index))
        })
    };
    let child = graph
        .gnodes
        .iter_occupied()
        .filter(|(_, node)| node.is_terminal() && node.parent.is_some() && node.sum_value() > 0.0)
        .max_by_key(|(_, node)| (node.depth, node.lo))
        .map(|(index, _)| index)
        .map(crate::handle::GSlotPointer::from_index)
        .expect("nonroot terminal");
    graph.with_test_mutation(|scope| {
        for _ in 0..128 {
            if find_candidate(scope).is_some() {
                break;
            }
            let disposable = scope
                .gnodes
                .iter_occupied()
                .filter(|(index, node)| {
                    *index != child.index() && node.is_terminal() && node.parent.is_some() && node.sum_value() > 0.0
                })
                .max_by_key(|(_, node)| node.depth)
                .map(|(_, node)| node.entry.expect("terminal entry"));
            let Some(disposable) = disposable else {
                break;
            };
            counted_evict_tip(scope, disposable);
            check_plateaus(scope);
        }
        let child = find_candidate(scope).expect("eviction below distinct plateau keys");
        let entry = scope.gnodes.get(child.index()).entry.expect("terminal entry");
        crate::graph_plateau::take_absorption_translations();
        counted_evict_tip(scope, entry);
        check_plateaus(scope);
        assert!(crate::graph_plateau::take_absorption_translations() > 0);
    });
}

fn float_consumer_graph() -> GvGraph<u64, f64, 8> {
    let mut graph = checked_fixture(5.0, 3, None);
    graph.observe(42, 10.0);
    graph
}

fn assert_float_consumer_mismatch(graph: &GvGraph<u64, f64, 8>, site: &str) {
    let report = crate::invariants::check_all_invariants(graph);
    assert!(
        report
            .assessments
            .iter()
            .any(|finding| finding.site == site && finding.outcome == ConsistencyOutcome::Mismatch),
        "{site} did not report its corruption: {report:?}"
    );
}

fn assert_count_covers_small_change(graph: &GvGraph<u64, f64, 8>, before: f64, after: f64, kind: RelationKind) {
    let outcome = <<f64 as Accumulator>::Consistency as SealedPolicy<f64>>::assess(
        policy_permit(),
        before,
        after,
        &graph.consistency_evidence,
        0,
        kind,
    );
    assert!(
        matches!(outcome, ConsistencyOutcome::Equal | ConsistencyOutcome::WithinBound),
        "{outcome:?}"
    );
}

fn next_representable_positive(value: f64) -> f64 {
    f64::from_bits(value.to_bits() + 1)
}

#[test]
fn float_c01_detects_one_corrupted_g_sum() {
    let mut graph = float_consumer_graph();
    graph.observe(43, 1.0);
    let child = [
        graph.gnodes.get(graph.g_root.index()).left,
        graph.gnodes.get(graph.g_root.index()).right,
    ]
    .into_iter()
    .flatten()
    .find(|id| graph.gnodes.get(id.index()).sum_value() > 0.0)
    .expect("positive split child");
    let before = graph.gnodes.get(child.index()).sum_value();
    let changed = graph.gnodes.get(child.index()).sum_value() + 1e-15;
    graph.gnodes.get_mut(child.index()).set_sum_center_for_test(changed);
    assert_count_covers_small_change(&graph, before, graph.gnodes.get(child.index()).sum_value(), RelationKind::Sum);
    assert_float_consumer_mismatch(&graph, "C01");
}

#[test]
fn float_c02_detects_one_corrupted_own_copy() {
    let mut graph = float_consumer_graph();
    let own = graph.gnodes.get(graph.g_root.index()).own_value();
    graph
        .gnodes
        .get_mut(graph.g_root.index())
        .set_own_value(next_representable_positive(own));
    assert_float_consumer_mismatch(&graph, "C02");
}

#[test]
fn float_c03_detects_one_corrupted_v_cache() {
    let mut graph = float_consumer_graph();
    let root = graph.v_root.expect("V root");
    let crate::vnode::VKind::Structural { children, .. } = &mut graph.vnodes.get_mut(root.index()).kind else {
        panic!("structural V root");
    };
    children.set_intensity_center_for_test(0, next_representable_positive(children.intensity_value(0)));
    assert_float_consumer_mismatch(&graph, "C03");
}

#[test]
fn float_c04_detects_one_corrupted_v_sum() {
    let mut graph = float_consumer_graph();
    let root = graph.v_root.expect("V root");
    let before = graph.vnodes.get(root.index()).intensity_value();
    let changed = graph.vnodes.get(root.index()).intensity_value() + 1e-14;
    graph.vnodes.get_mut(root.index()).set_intensity_center_for_test(changed);
    assert_count_covers_small_change(
        &graph,
        before,
        graph.vnodes.get(root.index()).intensity_value(),
        RelationKind::Sum,
    );
    assert_float_consumer_mismatch(&graph, "C04");
}

#[test]
fn float_c05_detects_one_corrupted_root_total() {
    let mut graph = float_consumer_graph();
    let before = graph.gnodes.get(graph.g_root.index()).sum_value();
    let root = graph.g_root.index();
    let changed = graph.gnodes.get(root).sum_value() + 1e-14;
    graph.gnodes.get_mut(root).set_sum_center_for_test(changed);
    assert_count_covers_small_change(
        &graph,
        before,
        graph.gnodes.get(graph.g_root.index()).sum_value(),
        RelationKind::Sum,
    );
    assert_float_consumer_mismatch(&graph, "C05");
}

#[cfg(feature = "dynamic-contour-tracking")]
#[test]
fn float_c06_detects_one_corrupted_plateau_sum() {
    let mut graph = float_consumer_graph();
    let key = *graph.plateaus.keys().next().expect("plateau");
    let before = graph.plateaus[&key].sum;
    let after = before + 1e-14;
    graph.set_plateau_center_for_test(key, after);
    assert_count_covers_small_change(&graph, before, after, RelationKind::Plateau);
    assert_float_consumer_mismatch(&graph, "C06");
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "C07")]
fn float_c07_detects_one_corrupted_pre_eviction_sum() {
    let mut graph = float_consumer_graph();
    graph.observe(42, 1.0);
    let root = graph.g_root;
    let child = [graph.gnodes.get(root.index()).left, graph.gnodes.get(root.index()).right]
        .into_iter()
        .flatten()
        .find(|id| graph.gnodes.get(id.index()).sum_value() > 0.0)
        .expect("nonzero terminal child");
    let entry = graph.gnodes.get(child.index()).entry.expect("child entry");
    let changed = graph.gnodes.get(root.index()).sum_value() + 1e-14;
    graph.gnodes.get_mut(root.index()).set_sum_center_for_test(changed);
    graph.with_test_mutation(|scope| counted_evict_tip(scope, entry));
}

#[cfg(all(feature = "dynamic-contour-tracking", debug_assertions))]
#[test]
#[should_panic(expected = "C08")]
fn float_c08_detects_one_corrupted_normalization_key_sum() {
    let mut graph = float_consumer_graph();
    graph.plateaus_dirty = true;
    graph.normalize_plateaus();
    graph.plateaus_dirty = true;
    crate::graph_plateau::inject_consistency_fault(8);
    graph.normalize_plateaus();
}

#[cfg(all(feature = "dynamic-contour-tracking", debug_assertions))]
#[test]
#[should_panic(expected = "C10")]
fn float_c10_detects_one_corrupted_plateau_scan() {
    let mut graph = float_consumer_graph();
    let key = *graph.plateaus.keys().next().expect("plateau");
    let before = graph.plateaus[&key].sum;
    let after = before + 1e-14;
    graph.set_plateau_center_for_test(key, after);
    assert_count_covers_small_change(&graph, before, after, RelationKind::Plateau);
    graph.debug_check_plateau_sums("corrupted plateau");
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "C11")]
fn float_c11_detects_one_corrupted_contour_energy() {
    let graph = float_consumer_graph();
    let first = *graph.plateaus().keys().next().expect("plateau");
    let end = crate::BasisEdge(crate::Endpoint::Value(256u64));
    let mut contour = graph.contour_range(first, end).expect("contour");
    contour.energy += 1e-14;
    crate::contour_range::debug_assert_contour_range_invariants(&contour);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "C12")]
fn float_c12_detects_one_corrupted_cross_energy() {
    let graph = float_consumer_graph();
    let first = *graph.plateaus().keys().next().expect("plateau");
    let end = crate::BasisEdge(crate::Endpoint::Value(256u64));
    let provider = crate::F64Overlap;
    let mut contour = graph.contour_range_with_rounded(first, end, &provider).expect("contour");
    contour.cross_plateau_energy += 1e-14;
    let report = crate::contour_range::assess_contour_overlap(
        &contour,
        |value| provider.embed(value),
        |left, right| <crate::F64Overlap as RoundedOverlapCarrier<f64>>::checked_sub(&provider, left, right),
    );
    crate::invariants::emit_mutation_report(&report, "contour overlap");
}

#[cfg(debug_assertions)]
#[test]
fn float_c12_unavailable_reference_is_indeterminate() {
    let graph = float_consumer_graph();
    let first = *graph.plateaus().keys().next().expect("plateau");
    let end = crate::BasisEdge(crate::Endpoint::Value(256u64));
    let contour = graph
        .contour_range_with_rounded(first, end, &crate::F64Overlap)
        .expect("contour");
    let report = crate::contour_range::assess_contour_overlap(&contour, Some, |_, _| None);
    assert_eq!(report.violations, Vec::<String>::new());
    assert!(matches!(
        &report.assessments[0].outcome,
        ConsistencyOutcome::Indeterminate(reason) if reason == "cross overlap subtraction is not representable"
    ));
}

#[cfg(debug_assertions)]
#[test]
fn float_c12_undefined_return_is_mismatch() {
    let graph = float_consumer_graph();
    let first = *graph.plateaus().keys().next().expect("plateau");
    let end = crate::BasisEdge(crate::Endpoint::Value(256u64));
    let provider = crate::F64Overlap;
    let mut contour = graph.contour_range_with_rounded(first, end, &provider).expect("contour");
    contour.cross_plateau_energy = f64::NAN;
    let report = crate::contour_range::assess_contour_overlap(
        &contour,
        |value| provider.embed(value),
        |left, right| <crate::F64Overlap as RoundedOverlapCarrier<f64>>::checked_sub(&provider, left, right),
    );
    assert_eq!(report.assessments[0].outcome, ConsistencyOutcome::Mismatch);
    assert_eq!(report.violations.len(), 1);
}

#[cfg(debug_assertions)]
#[test]
fn float_c12_undefined_reference_is_indeterminate() {
    let contour = crate::ContourRange::<u64, f64, f64> {
        start: 0,
        end: crate::Endpoint::Value(16),
        basis: Vec::new(),
        energy: f64::INFINITY,
        exact_energy: f64::INFINITY,
        plateau_energy: f64::INFINITY,
        cross_plateau_energy: f64::NAN,
        plateau_count: 0,
    };
    let report = crate::contour_range::assess_contour_overlap(&contour, Some, |left, right| Some(left - right));
    assert_eq!(report.violations, Vec::<String>::new());
    assert_eq!(
        report.assessments[0].outcome,
        ConsistencyOutcome::Indeterminate("undefined rounded overlap reference".to_string())
    );
}

#[cfg(debug_assertions)]
#[test]
fn opaque_c12_replay_is_indeterminate() {
    let contour = crate::ContourRange::<u64, OpaqueFloat, f64> {
        start: 0,
        end: crate::Endpoint::Value(16),
        basis: Vec::new(),
        energy: OpaqueFloat(2.0),
        exact_energy: OpaqueFloat(2.0),
        plateau_energy: 1.0,
        cross_plateau_energy: 1.0,
        plateau_count: 0,
    };
    let report = crate::contour_range::assess_contour_overlap(&contour, |value| Some(value.0), |left, right| Some(left - right));
    assert_eq!(report.violations, Vec::<String>::new());
    assert_eq!(
        report.assessments[0].outcome,
        ConsistencyOutcome::Indeterminate("opaque sum relation".to_string())
    );
}

#[cfg(all(feature = "dynamic-contour-tracking", debug_assertions))]
#[test]
#[should_panic(expected = "C13")]
fn float_c13_detects_one_corrupted_plateau_mirror() {
    let mut graph = float_consumer_graph();
    let key = *graph.plateaus.keys().next().expect("plateau");
    let before = graph.plateaus[&key].sum;
    let after = before + 1e-14;
    graph.set_plateau_center_for_test(key, after);
    assert_count_covers_small_change(&graph, before, after, RelationKind::Plateau);
    graph.debug_assert_plateau_mirror_consistency("corrupted mirror");
}

#[cfg(all(feature = "dynamic-contour-tracking", debug_assertions))]
#[test]
#[should_panic(expected = "C14")]
fn float_c14_detects_one_corrupted_post_observe_plateau() {
    let mut graph = float_consumer_graph();
    let key = *graph.plateaus.keys().next().expect("plateau");
    let basis = *graph.plateau_basis.basis_elements(&key).iter().next().expect("basis element");
    let prior = graph.snapshot_observation_plateaus(basis);
    crate::graph_plateau::inject_consistency_fault(14);
    graph.plateau_after_observe(basis, prior);
}

#[cfg(all(feature = "dynamic-contour-tracking", debug_assertions))]
#[test]
#[should_panic(expected = "C15")]
fn float_c15_detects_one_corrupted_post_decay_replay() {
    let mut graph = float_consumer_graph();
    graph.decay(graph.g_root(), 0.5, 0.0);
    crate::graph_plateau::inject_consistency_fault(15);
    graph.plateau_recompute_sums("corrupted replay");
}

#[test]
fn nonnegative_negative_sum_and_nan_own_are_violations() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    graph.observe(42, 1.0);
    let root = graph.g_root.index();
    graph.gnodes.get_mut(root).set_sum_center_for_test(-1.0);
    let negative = crate::invariants::check_all_invariants(&graph);
    assert!(
        negative
            .assessments
            .iter()
            .any(|finding| finding.site == "C01" && finding.outcome == ConsistencyOutcome::Mismatch)
    );
    graph.consistency_evidence.domain_ok = false;
    let lost_history = crate::invariants::check_all_invariants(&graph);
    assert!(
        lost_history
            .assessments
            .iter()
            .any(|finding| finding.site == "C01" && finding.outcome == ConsistencyOutcome::Mismatch)
    );
    graph.gnodes.get_mut(root).set_sum_center_for_test(1.0);
    graph.gnodes.get_mut(root).set_own_value(f64::NAN);
    let nan = crate::invariants::check_all_invariants(&graph);
    assert!(
        nan.violations
            .iter()
            .any(|violation| violation.contains("stored own value") && violation.contains("domain"))
    );
}

#[cfg(all(feature = "dynamic-contour-tracking", debug_assertions))]
#[test]
fn cross_type_large_integer_uses_stored_change() {
    let config = (u64::MAX, 3, None);
    let mut graph: GvGraph<u64, u64, 8> = checked_fixture(config.0, config.1, config.2);
    graph.observe(42, (1u64 << 53) + 1);
    graph.observe(42, 1.0_f64);
    assert_eq!(graph.total_sum(), 1u64 << 53);
    assert_eq!(graph.plateaus.values().next().expect("plateau").sum, graph.total_sum());
    assert_eq!(
        crate::invariants::check_all_invariants(&graph).violations,
        Vec::<String>::new()
    );
}

#[cfg(all(feature = "dynamic-contour-tracking", debug_assertions))]
#[test]
fn cross_type_negative_fraction_uses_stored_change() {
    let config = (u64::MAX, 3, None);
    let mut graph: GvGraph<u64, u64, 8> = checked_fixture(config.0, config.1, config.2);
    graph.observe(42, 10u64);
    graph.observe(42, -2.7_f64);
    assert_eq!(graph.total_sum(), 7);
    assert_eq!(graph.plateaus.values().next().expect("plateau").sum, 7);
    assert_eq!(
        crate::invariants::check_all_invariants(&graph).violations,
        Vec::<String>::new()
    );
}

#[test]
fn opaque_copy_and_sum() {
    let copy = <Opaque as SealedPolicy<Approx>>::assess(
        policy_permit(),
        Approx(1),
        Approx(2),
        &crate::traits::consistency::erased(),
        0,
        RelationKind::Copy,
    );
    assert_eq!(copy, ConsistencyOutcome::Mismatch);
    let sum = <Opaque as SealedPolicy<Approx>>::assess(
        policy_permit(),
        Approx(1),
        Approx(1),
        &crate::traits::consistency::erased(),
        0,
        RelationKind::Sum,
    );
    assert!(matches!(sum, ConsistencyOutcome::Indeterminate(_)));
}

#[test]
fn nan_copy_is_mismatch() {
    let evidence = crate::traits::consistency::fresh_float_evidence();
    let value = SignedF64(f64::NAN);
    let outcome =
        <crate::IeeeF64 as SealedPolicy<SignedF64>>::assess(policy_permit(), value, value, &evidence, 0, RelationKind::Copy);
    assert_eq!(outcome, ConsistencyOutcome::Mismatch);
    let finite = SignedF64(1.0);
    assert_eq!(
        <crate::IeeeF64 as SealedPolicy<SignedF64>>::assess(policy_permit(), value, finite, &evidence, 0, RelationKind::Copy),
        ConsistencyOutcome::Mismatch
    );
    assert!(matches!(
        <crate::IeeeF64 as SealedPolicy<SignedF64>>::assess(policy_permit(), value, finite, &evidence, 0, RelationKind::Sum),
        ConsistencyOutcome::Indeterminate(_)
    ));
    assert!(matches!(
        <crate::IeeeF64 as SealedPolicy<SignedF64>>::assess(
            policy_permit(),
            value,
            value,
            &evidence,
            0,
            RelationKind::CachedSumCopy
        ),
        ConsistencyOutcome::Indeterminate(_)
    ));
    assert_eq!(
        <crate::IeeeF64 as SealedPolicy<SignedF64>>::assess(
            policy_permit(),
            value,
            finite,
            &evidence,
            0,
            RelationKind::CachedSumCopy
        ),
        ConsistencyOutcome::Mismatch
    );
}

#[test]
fn signed_indeterminacy_does_not_panic() {
    let config = (SignedF64(5.0), 3, None);
    let graph: GvGraph<u64, SignedF64, 8> = checked_fixture(config.0, config.1, config.2);
    let report = crate::invariants::check_all_invariants(&graph);
    assert_eq!(report.violations, Vec::<String>::new());
    assert!(
        report
            .assessments
            .iter()
            .any(|finding| matches!(finding.outcome, ConsistencyOutcome::Indeterminate(_)))
    );
    assert_invariants(&graph);
}

#[test]
fn signed_cancellation_keeps_count_indeterminacy() {
    let rounded = [SignedF64(1e16), SignedF64(1.0), SignedF64(-1e16)]
        .into_iter()
        .fold(SignedF64(0.0), Accumulator::add);
    assert_eq!(rounded.0.to_bits(), 0.0f64.to_bits());

    let mut report = crate::invariants::InvariantReport::default();
    crate::invariants::assess_tracked(
        "signed cancellation",
        crate::traits::consistency::Tracked::leaf_for_test(SignedF64(1.0)),
        crate::traits::consistency::Tracked::leaf_for_test(rounded),
        &crate::traits::consistency::fresh_float_evidence(),
        3,
        RelationKind::Sum,
        &mut report,
    );
    assert!(matches!(report.assessments[0].outcome, ConsistencyOutcome::Indeterminate(_)));
    assert_eq!(report.violations, Vec::<String>::new());
}

#[test]
fn unknown_observation_keeps_g_v_checks() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    graph.observe(42, UnknownDelta(1.0));
    let report = crate::invariants::check_all_invariants(&graph);
    assert!(report.assessments.iter().any(|finding| matches!(finding.site, "C01" | "C05")));
    assert!(
        report
            .assessments
            .iter()
            .filter(|finding| matches!(finding.site, "C01" | "C05"))
            .all(|finding| matches!(finding.outcome, ConsistencyOutcome::Equal | ConsistencyOutcome::WithinBound))
    );
    #[cfg(feature = "dynamic-contour-tracking")]
    {
        assert!(!graph.consistency_evidence.plateau_history_ok);
        assert!(report.assessments.iter().any(|assessment| {
            assessment.site == "C06"
                && matches!(
                    assessment.outcome,
                    ConsistencyOutcome::Equal | ConsistencyOutcome::WithinBound
                )
        }));
    }
}

#[test]
fn negative_increment_and_decay_restoration() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    graph.observe(42, 4.0);
    graph.observe(42, -3.0);
    let before = crate::invariants::check_all_invariants(&graph);
    assert!(before.assessments.iter().any(|finding| matches!(finding.site, "C01" | "C05")));
    assert!(
        before
            .assessments
            .iter()
            .filter(|finding| matches!(finding.site, "C01" | "C05"))
            .all(|finding| !matches!(finding.outcome, ConsistencyOutcome::Indeterminate(_)))
    );
    #[cfg(feature = "dynamic-contour-tracking")]
    assert!(
        before
            .assessments
            .iter()
            .any(|finding| finding.site == "C06" && !matches!(finding.outcome, ConsistencyOutcome::Indeterminate(_)))
    );
    graph.decay(graph.g_root(), 1.0, 0.0);
    #[cfg(feature = "dynamic-contour-tracking")]
    assert!(
        crate::invariants::check_all_invariants(&graph)
            .assessments
            .iter()
            .any(|finding| finding.site == "C06" && !matches!(finding.outcome, ConsistencyOutcome::Indeterminate(_)))
    );
    graph.decay(graph.g_root(), 0.5, 0.0);
    #[cfg(feature = "dynamic-contour-tracking")]
    assert!(
        crate::invariants::check_all_invariants(&graph)
            .assessments
            .iter()
            .any(|finding| finding.site == "C06")
    );
    #[cfg(feature = "dynamic-contour-tracking")]
    assert!(
        crate::invariants::check_all_invariants(&graph)
            .assessments
            .iter()
            .filter(|finding| finding.site == "C06")
            .all(|finding| !matches!(finding.outcome, ConsistencyOutcome::Indeterminate(_)))
    );
}

#[cfg(feature = "dynamic-contour-tracking")]
#[test]
fn cancellation_refold_keeps_radius_after_count_history_expires() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    graph.observe(10, 10.0);
    graph.decay(graph.g_root(), 0.0, 0.0);
    let root = graph.gnodes.get(graph.g_root.index());
    let left = root.left.expect("split left child survives decay");
    let right = root.right.expect("split right child survives decay");
    assert_eq!(root.own_value(), 0.0);
    assert_eq!(graph.gnodes.get(left.index()).own_value(), 0.0);
    assert_eq!(graph.gnodes.get(right.index()).own_value(), 0.0);
    graph.split_threshold = f64::INFINITY;
    graph.observe(10, 1e16);
    graph.observe(200, 1.0);
    graph.observe(10, -1e16);
    graph.observe(200, -1.0);

    let report = crate::invariants::check_all_invariants(&graph);
    assert!(report.assessments.iter().any(|finding| {
        matches!(finding.site, "C06" | "C10")
            && matches!(finding.outcome, ConsistencyOutcome::Equal | ConsistencyOutcome::WithinBound)
    }));
    assert!(
        !report
            .violations
            .iter()
            .any(|violation| violation.contains("C06") || violation.contains("C10"))
    );
    assert!(!graph.consistency_evidence.plateau_history_ok);
    for (key, plateau) in &graph.plateaus {
        let folded = graph
            .plateau_basis
            .basis_elements(key)
            .iter()
            .fold(0.0, |sum, id| sum + graph.gnodes.get(id.index()).sum_value());
        assert_eq!(plateau.sum.to_bits(), folded.to_bits());
    }
}

#[test]
fn opaque_graph_reports_copy_and_unknown_sums() {
    let config = (Approx(5), 3, None);
    let mut graph: GvGraph<u64, Approx, 8> = checked_fixture(config.0, config.1, config.2);
    graph.observe(42, Approx(1));
    let root = graph.g_root.index();
    let entry = graph.gnodes.get(root).entry.expect("root entry");
    graph.vnodes.get_mut(entry.index()).set_intensity_center_for_test(Approx(2));
    let report = crate::invariants::check_all_invariants(&graph);
    assert!(
        report
            .assessments
            .iter()
            .any(|finding| finding.site == "C02" && finding.outcome == ConsistencyOutcome::Mismatch)
    );
    assert!(
        report
            .assessments
            .iter()
            .any(|finding| finding.site == "C01" && matches!(finding.outcome, ConsistencyOutcome::Indeterminate(_)))
    );
}

#[test]
fn observation_commits_own_to_entry() {
    let config = (100.0f32, 3, None);
    let mut graph: GvGraph<u64, f32, 8> = checked_fixture(config.0, config.1, config.2);
    graph.observe(42, 4.0f32);
    let root = graph.g_root.index();
    let entry = graph.gnodes.get(root).entry.expect("root entry");
    graph.vnodes.get_mut(entry.index()).set_intensity_center_for_test(1.0);
    let corrupt = crate::invariants::check_all_invariants(&graph);
    assert!(
        corrupt
            .assessments
            .iter()
            .any(|finding| finding.site == "C02" && finding.outcome == ConsistencyOutcome::Mismatch)
    );

    graph.observe(42, 2.0f32);

    let own = graph.gnodes.get(root).own_value();
    assert_eq!(own, 6.0);
    assert_eq!(graph.vnodes.get(entry.index()).intensity_value(), own);
    let report = crate::invariants::check_all_invariants(&graph);
    assert!(
        !report
            .assessments
            .iter()
            .any(|finding| finding.site == "C02" && finding.outcome == ConsistencyOutcome::Mismatch)
    );
}

#[test]
fn count_is_monotonic_and_clone_preserves_it() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    assert_eq!(graph.consistency_evidence.count, Some(0));
    graph.observe(42, 1.0);
    let observed = graph.consistency_evidence.count.expect("count is available");
    assert!(observed > 0);
    graph.decay(graph.g_root(), 1.0, 0.0);
    assert_eq!(graph.consistency_evidence.count, Some(observed));
    let clone = graph.clone();
    assert_eq!(clone.consistency_evidence.count, Some(observed));
    graph.decay(graph.g_root(), 0.5, 0.0);
    assert!(graph.consistency_evidence.count.expect("count is available") > observed);
}

#[test]
fn decay_validates_whole_buffer_once() {
    let config = (Metered(1), 3, None);
    for q in [0.0, 0.5] {
        let mut graph: GvGraph<u64, Metered, 8> = checked_fixture(config.0, config.1, config.2);
        graph.observe(42, Metered(2));
        graph.observe(200, Metered(3));
        let before_own: Vec<_> = graph
            .gnodes
            .iter_occupied()
            .map(|(index, node)| (index, node.own_value()))
            .collect();
        let valid = before_own
            .iter()
            .position(|(_, own)| *own == Metered(2))
            .expect("changed node");
        let refusing = before_own
            .iter()
            .position(|(_, own)| *own == Metered(3))
            .expect("refusing node");
        // The changed node is the G-root, so it precedes the refusing child
        // in both arena order and the decay traversal.
        assert!(valid < refusing, "a changed node precedes the refusing node");
        let before_v: Vec<_> = graph
            .vnodes
            .iter_occupied()
            .map(|(index, node)| (index, node.intensity_value()))
            .collect();
        #[cfg(feature = "dynamic-contour-tracking")]
        let before_plateaus = graph.plateaus.clone();
        ATTENUATION_CALLS.store(0, Ordering::SeqCst);
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.decay(graph.g_root(), 0.5, q)));
        let panic = outcome.expect_err("negative own value must be refused");
        let message = panic.downcast_ref::<String>().expect("domain refusal has a string payload");
        assert!(
            message.contains("stored own value is outside the declared domain"),
            "{message}"
        );
        assert_eq!(ATTENUATION_CALLS.load(Ordering::SeqCst), before_own.len());
        assert_eq!(
            graph
                .gnodes
                .iter_occupied()
                .map(|(index, node)| (index, node.own_value()))
                .collect::<Vec<_>>(),
            before_own
        );
        assert_eq!(
            graph
                .vnodes
                .iter_occupied()
                .map(|(index, node)| (index, node.intensity_value()))
                .collect::<Vec<_>>(),
            before_v
        );
        #[cfg(feature = "dynamic-contour-tracking")]
        assert_eq!(graph.plateaus, before_plateaus);
        ATTENUATION_REFUSE.with(|flag| flag.set(false));
        ATTENUATION_CALLS.store(0, Ordering::SeqCst);
        graph.decay(graph.g_root(), 0.5, q);
        assert_eq!(ATTENUATION_CALLS.load(Ordering::SeqCst), before_own.len());
        assert_eq!(graph.commit_state, crate::graph::CommitState::Ready);
        ATTENUATION_REFUSE.with(|flag| flag.set(true));
    }
}

#[test]
#[cfg(target_pointer_width = "64")]
fn exact_evidence_has_no_layout_cost() {
    assert_eq!(std::mem::size_of::<crate::gnode::GNode<u64, u64>>(), 48);
    assert_eq!(std::mem::size_of::<crate::vnode::VNode<u64>>(), 64);
    assert_eq!(std::mem::size_of::<crate::vnode::PackedChildren<u64>>(), 40);
    assert_eq!(std::mem::align_of::<crate::gnode::GNode<u64, u64>>(), 8);
    assert_eq!(std::mem::align_of::<crate::vnode::VNode<u64>>(), 8);
    assert_eq!(std::mem::align_of::<crate::vnode::PackedChildren<u64>>(), 8);
    assert_eq!(std::mem::size_of::<crate::traits::consistency::Erased>(), 0);
    assert_eq!(
        std::mem::size_of::<GvGraph<u64, u64, 8>>(),
        std::mem::size_of::<ExactGraphStorage<u64, u64, ()>>()
    );
}

#[test]
#[cfg(target_pointer_width = "32")]
fn exact_evidence_fits_32_bit_layout() {
    assert_eq!(
        std::mem::size_of::<crate::gnode::GNode<u64, u64>>(),
        if std::mem::align_of::<u64>() == 8 { 48 } else { 44 }
    );
    assert_eq!(
        std::mem::size_of::<crate::vnode::VNode<u64>>(),
        if std::mem::align_of::<u64>() == 8 { 64 } else { 60 }
    );
    assert!(std::mem::size_of::<crate::vnode::PackedChildren<u64>>() <= 40);
    assert_eq!(std::mem::size_of::<crate::traits::consistency::Erased>(), 0);
    assert_eq!(
        std::mem::size_of::<GvGraph<u64, u64, 8>>(),
        std::mem::size_of::<ExactGraphStorage<u64, u64, ()>>()
    );
}

#[test]
#[cfg(target_pointer_width = "64")]
fn node_layout_rows_cover_scalar_representations() {
    macro_rules! coordinate_row {
        ($name:literal, $coordinate:ty) => {
            (
                $name,
                (
                    std::mem::size_of::<crate::gnode::GNode<$coordinate, u64>>(),
                    std::mem::align_of::<crate::gnode::GNode<$coordinate, u64>>(),
                ),
            )
        };
    }
    macro_rules! value_row {
        ($name:literal, $value:ty) => {
            (
                $name,
                (
                    std::mem::size_of::<crate::gnode::GNode<u64, $value>>(),
                    std::mem::align_of::<crate::gnode::GNode<u64, $value>>(),
                ),
                (
                    std::mem::size_of::<crate::vnode::VNode<$value>>(),
                    std::mem::align_of::<crate::vnode::VNode<$value>>(),
                ),
                (
                    std::mem::size_of::<crate::vnode::PackedChildren<$value>>(),
                    std::mem::align_of::<crate::vnode::PackedChildren<$value>>(),
                ),
            )
        };
    }

    // Exact u64 evidence is erased; coordinate variation changes only the G node.
    let coordinates = [
        coordinate_row!("u8", u8),
        coordinate_row!("u16", u16),
        coordinate_row!("u32", u32),
        coordinate_row!("u64", u64),
        coordinate_row!("u128", u128),
        coordinate_row!("f32", f32),
        coordinate_row!("f64", f64),
    ];
    assert_eq!(
        coordinates,
        [
            ("u8", (40, 8)),
            ("u16", (40, 8)),
            ("u32", (40, 8)),
            ("u64", (48, 8)),
            ("u128", (64, 16)),
            ("f32", (40, 8)),
            ("f64", (48, 8)),
        ],
        "exact G-node coordinate layouts changed"
    );

    // Exact node and cache layouts may not grow under the selected budget.
    let exact = [
        value_row!("u8", u8),
        value_row!("u16", u16),
        value_row!("u32", u32),
        value_row!("u64", u64),
        value_row!("u128", u128),
    ];
    assert_eq!(
        exact,
        [
            ("u8", (32, 8), (32, 4), (16, 4)),
            ("u16", (32, 8), (36, 4), (20, 4)),
            ("u32", (40, 8), (44, 4), (28, 4)),
            ("u64", (48, 8), (64, 8), (40, 8)),
            ("u128", (64, 16), (112, 16), (64, 16)),
        ],
        "exact node and cache layouts changed"
    );

    // IEEE rows are observations to assess against the radius payload and padding budget.
    let ieee = [
        value_row!("f32", f32),
        value_row!("f64", f64),
        value_row!("SignedF32", crate::SignedF32),
        value_row!("SignedF64", crate::SignedF64),
    ];
    assert_eq!(
        ieee,
        [
            ("f32", (48, 8), (88, 8), (56, 8)),
            ("f64", (56, 8), (96, 8), (64, 8)),
            ("SignedF32", (48, 8), (88, 8), (56, 8)),
            ("SignedF64", (56, 8), (96, 8), (64, 8)),
        ],
        "IEEE node and cache layout observations changed"
    );

    assert_eq!(
        (
            std::mem::size_of::<crate::traits::consistency::Erased>(),
            std::mem::align_of::<crate::traits::consistency::Erased>()
        ),
        (0, 1),
        "erased evidence gained storage or alignment"
    );
}

#[test]
#[cfg(target_pointer_width = "64")]
fn g_node_layout_crosses_coordinate_and_value_carriers() {
    macro_rules! row {
        ($coordinate:ty) => {
            [
                layout::<$coordinate, u8>(),
                layout::<$coordinate, u16>(),
                layout::<$coordinate, u32>(),
                layout::<$coordinate, u64>(),
                layout::<$coordinate, u128>(),
                layout::<$coordinate, f32>(),
                layout::<$coordinate, f64>(),
                layout::<$coordinate, crate::SignedF32>(),
                layout::<$coordinate, crate::SignedF64>(),
            ]
        };
    }
    fn layout<C: crate::Coordinate, V: Accumulator>() -> (usize, usize) {
        (
            std::mem::size_of::<crate::gnode::GNode<C, V>>(),
            std::mem::align_of::<crate::gnode::GNode<C, V>>(),
        )
    }
    const SMALL: [(usize, usize); 9] = [
        (24, 4),
        (28, 4),
        (32, 4),
        (40, 8),
        (64, 16),
        (48, 8),
        (48, 8),
        (48, 8),
        (48, 8),
    ];
    const MEDIUM: [(usize, usize); 9] = [
        (28, 4),
        (28, 4),
        (32, 4),
        (40, 8),
        (64, 16),
        (48, 8),
        (48, 8),
        (48, 8),
        (48, 8),
    ];
    const LARGE: [(usize, usize); 9] = [
        (32, 8),
        (32, 8),
        (40, 8),
        (48, 8),
        (64, 16),
        (48, 8),
        (56, 8),
        (48, 8),
        (56, 8),
    ];
    const WIDE: [(usize, usize); 9] = [
        (48, 16),
        (48, 16),
        (48, 16),
        (64, 16),
        (80, 16),
        (64, 16),
        (64, 16),
        (64, 16),
        (64, 16),
    ];
    assert_eq!(row!(u8), SMALL);
    assert_eq!(row!(u16), SMALL);
    assert_eq!(row!(u32), MEDIUM);
    assert_eq!(row!(u64), LARGE);
    assert_eq!(row!(u128), WIDE);
    assert_eq!(row!(f32), MEDIUM);
    assert_eq!(row!(f64), LARGE);
}

#[cfg(target_pointer_width = "64")]
#[test]
fn evidence_and_graph_headers_keep_separate_layout_budgets() {
    use crate::traits::consistency::{Erased, FloatEvidence, FloatPlateauRadii, Tracked};

    assert_eq!((std::mem::size_of::<Erased>(), std::mem::align_of::<Erased>()), (0, 1));
    assert_eq!(
        (std::mem::size_of::<Tracked<u32>>(), std::mem::size_of::<Tracked<f32>>()),
        (4, 16)
    );
    assert_eq!(
        (std::mem::size_of::<Tracked<u64>>(), std::mem::size_of::<Tracked<f64>>()),
        (8, 16)
    );
    assert_eq!(std::mem::size_of::<FloatEvidence>(), 48);
    assert_eq!(std::mem::size_of::<FloatPlateauRadii<u64>>(), 24);

    let exact = std::mem::size_of::<GvGraph<u64, u64, 8>>();
    let rounded = std::mem::size_of::<GvGraph<u64, f64, 8>>();
    assert_eq!(
        exact,
        if cfg!(feature = "dynamic-contour-tracking") {
            488
        } else {
            368
        }
    );
    assert_eq!(
        rounded,
        if cfg!(feature = "dynamic-contour-tracking") {
            560
        } else {
            416
        }
    );
    assert_eq!(
        rounded - exact,
        if cfg!(feature = "dynamic-contour-tracking") { 72 } else { 48 }
    );
    assert_eq!(std::mem::size_of::<GvGraph<u64, f32, 8>>(), rounded);
    assert_eq!(std::mem::size_of::<GvGraph<u64, crate::SignedF32, 8>>(), rounded);
    assert_eq!(std::mem::size_of::<GvGraph<u64, crate::SignedF64, 8>>(), rounded);
}

#[test]
fn physical_arena_capacity_includes_free_and_retired_slots() {
    let mut arena = crate::arena::Arena::<u64>::with_public_handles();
    let (live, _) = arena.alloc(1);
    let (free, _) = arena.alloc(2);
    let (retired, _) = arena.alloc(3);
    arena.set_generation_for_test(retired, u32::MAX);
    assert_eq!(arena.dealloc(free), 2);
    assert_eq!(arena.dealloc(retired), 3);
    let physical = arena.physical();
    assert_eq!(physical.count, 1);
    assert_eq!(physical.slots.len(), 3);
    assert_eq!(physical.free, &[u32::try_from(free).expect("fixture index fits")]);
    assert_eq!(physical.slots.len() - physical.count as usize - physical.free.len(), 1);
    assert!(physical.retire_exhausted);
    assert_eq!(physical.generations.len(), physical.slots.len());
    assert_eq!(physical.occupied.len(), 1);
    let (slot_capacity, occupied_capacity, free_capacity, generation_capacity) = arena.capacities_for_test();
    assert!(slot_capacity >= physical.slots.len());
    assert!(generation_capacity >= physical.generations.len());
    assert!(occupied_capacity >= physical.occupied.len());
    assert!(free_capacity >= physical.free.len());
    let requested_bytes = slot_capacity * std::mem::size_of::<u64>()
        + generation_capacity * std::mem::size_of::<u32>()
        + occupied_capacity * std::mem::size_of::<u64>()
        + free_capacity * std::mem::size_of::<u32>();
    assert!(requested_bytes > physical.count as usize * std::mem::size_of::<u64>());
    assert_eq!(arena.generation(live), 0);
}

#[test]
fn graph_arena_capacity_covers_live_nodes() {
    fn accounted<T: Default>(arena: &crate::arena::Arena<T>) -> (usize, usize, usize) {
        let physical = arena.physical();
        let (slots, occupied, free, generations) = arena.capacities_for_test();
        assert!(slots >= physical.slots.len());
        assert!(occupied >= physical.occupied.len());
        assert!(free >= physical.free.len());
        assert!(generations >= physical.generations.len());
        assert_eq!(physical.generations.len(), physical.slots.len());
        let live = physical.count as usize * std::mem::size_of::<T>();
        let capacity_bytes = slots * std::mem::size_of::<T>()
            + occupied * std::mem::size_of::<u64>()
            + free * std::mem::size_of::<u32>()
            + generations * std::mem::size_of::<u32>();
        (
            live,
            capacity_bytes,
            physical.slots.len() - physical.count as usize - physical.free.len(),
        )
    }

    let mut graph: GvGraph<u64, u64, 8> = checked_fixture(5, 3, None);
    for step in 0..64 {
        graph.observe(step % 16, 6);
    }
    let (g_live, g_capacity_bytes, g_retired) = accounted(&graph.gnodes);
    let (v_live, v_capacity_bytes, v_retired) = accounted(&graph.vnodes);
    assert_eq!(graph.gnodes.count(), graph.node_count());
    assert!(g_live > 0 && v_live > 0);
    assert!(g_capacity_bytes >= g_live && v_capacity_bytes >= v_live);
    assert_eq!(g_retired + v_retired, 0, "ordinary growth does not retire public identities");
    let mut rounded: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    for step in 0..64 {
        rounded.observe(step % 16, 6.0);
    }
    let rounded_spatial = accounted(&rounded.gnodes);
    let rounded_value_tree = accounted(&rounded.vnodes);
    assert_eq!(rounded.gnodes.count(), rounded.node_count());
    assert!(rounded_spatial.0 > 0 && rounded_value_tree.0 > 0);
    assert!(rounded_spatial.1 >= rounded_spatial.0 && rounded_value_tree.1 >= rounded_value_tree.0);
    assert_eq!(rounded_spatial.2 + rounded_value_tree.2, 0);
}

// These ignored fixtures are selected one at a time by an external allocation
// profiler. Their graph and extraction work is deliberately free of checker
// formatting, so the resulting allocation stacks describe peaks during
// growth in the named phase rather than only storage retained at its end.
#[test]
#[ignore = "external allocation profile control"]
fn profile_idle_harness() {
    std::hint::black_box(());
}

#[test]
#[ignore = "external exact storage allocation profile"]
fn profile_exact_live_storage() {
    let mut owner = crate::GraphOwner::new(checked_fixture::<u64, u64, 8>(5, 3, None));
    for step in 0..2_048_u64 {
        owner.observe(step % 256, 6).expect("profile observation");
    }
    std::hint::black_box(owner);
}

#[test]
#[ignore = "external exact extraction allocation profile"]
fn profile_exact_extraction() {
    let mut owner = crate::GraphOwner::new(checked_fixture::<u64, u64, 8>(5, 3, None));
    for step in 0..2_048_u64 {
        owner.observe(step % 256, 6).expect("profile observation");
    }
    let image = owner.ready().expect("ready profile graph").extract();
    let reconstructed = image.reconstruct(8, crate::ValidationAcceptance::AcceptValidOrIndeterminate);
    std::hint::black_box((owner, image, reconstructed));
}

#[test]
#[ignore = "external exact bound reconstruction allocation profile"]
fn profile_exact_bound_reconstruction() {
    let mut owner = crate::GraphOwner::new(checked_fixture::<u64, u64, 8>(5, 3, None));
    for step in 0..2_048_u64 {
        owner.observe(step % 256, 6).expect("profile observation");
    }
    let reconstructed = owner
        .ready()
        .expect("ready profile graph")
        .try_reconstruct(8, crate::ValidationAcceptance::AcceptValidOrIndeterminate)
        .expect("profile reconstruction");
    std::hint::black_box((owner, reconstructed));
}

#[test]
#[ignore = "external rounded storage allocation profile"]
fn profile_float_live_storage() {
    let mut owner = crate::GraphOwner::new(checked_fixture::<u64, f64, 8>(5.0, 3, None));
    for step in 0..2_048_u64 {
        owner.observe(step % 256, 6.0).expect("profile observation");
    }
    std::hint::black_box(owner);
}

#[test]
#[ignore = "external rounded extraction allocation profile"]
fn profile_float_extraction() {
    let mut owner = crate::GraphOwner::new(checked_fixture::<u64, f64, 8>(5.0, 3, None));
    for step in 0..2_048_u64 {
        owner.observe(step % 256, 6.0).expect("profile observation");
    }
    let image = owner.ready().expect("ready profile graph").extract();
    let reconstructed = image.reconstruct(8, crate::ValidationAcceptance::AcceptValidOrIndeterminate);
    std::hint::black_box((owner, image, reconstructed));
}

#[test]
#[ignore = "external rounded bound reconstruction allocation profile"]
fn profile_float_bound_reconstruction() {
    let mut owner = crate::GraphOwner::new(checked_fixture::<u64, f64, 8>(5.0, 3, None));
    for step in 0..2_048_u64 {
        owner.observe(step % 256, 6.0).expect("profile observation");
    }
    let reconstructed = owner
        .ready()
        .expect("ready profile graph")
        .try_reconstruct(8, crate::ValidationAcceptance::AcceptValidOrIndeterminate)
        .expect("profile reconstruction");
    std::hint::black_box((owner, reconstructed));
}

#[cfg(feature = "dynamic-contour-tracking")]
#[test]
fn plateau_value_and_evidence_keys_survive_refolds() {
    let mut graph: GvGraph<u64, f64, 8> = checked_fixture(5.0, 3, None);
    for coord in 0..64 {
        graph.observe(coord, 6.1);
    }
    assert!(graph.plateaus.len() > 1, "fixture needs distinct plateau keys");
    let missing_key = *graph.plateaus.keys().nth(1).expect("second plateau");
    graph.remove_plateau_pair(missing_key);
    assert!(!graph.plateaus.contains_key(&missing_key));
    graph.plateaus_dirty = true;
    graph.normalize_plateaus();
    assert!(graph.plateaus.contains_key(&missing_key));
    assert!(graph.plateau_evidence_keys_match_for_test());
    graph.plateau_recompute_sums("plateau key ownership");
    assert!(graph.plateau_evidence_keys_match_for_test());
}
