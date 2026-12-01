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
//! | [`opaque_copy_and_sum`] | Copy mismatch without sum certification |
//! | [`nan_copy_is_mismatch`] | NaN cannot establish copy coherence |
//! | [`signed_indeterminacy_does_not_panic`] | Assertions print uncertainty without panic |
//! | [`unknown_observation_keeps_g_v_checks`] | Unknown work invalidates plateau history only |
//! | [`negative_increment_and_decay_restoration`] | No-op preserves and rebuild restores plateau evidence |
//! | [`negative_plateau_rounding_remains_indeterminate`] | Cancellation can round a plateau below zero after signed increments |
//! | [`opaque_graph_reports_copy_and_unknown_sums`] | Graph copy mismatch with opaque sums |
//! | [`count_is_monotonic_and_clone_preserves_it`] | Lifetime count and no-op decay |
//! | [`decay_validates_whole_buffer_once`] | Custom attenuation is evaluated once before any write |
//! | [`exact_evidence_has_no_layout_cost`] | Evidence and node layouts |

use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::invariants::{ConsistencyOutcome, InvariantReport, assert_invariants, assess};
use crate::traits::consistency::private::SealedPolicy;
use crate::traits::consistency::{FloatEvidence, RelationKind, checked_fold};
use crate::traits::{Accumulator, Attenuatable, Exact, Inspectable, Observation, Opaque, SignedF64, ValueDomain};
use crate::{Config, GvGraph};

// Reproduce the seed graph's field types and order to measure its
// representation with the current compiler beside the changed graph.
struct PriorGraphLayout<C: crate::Coordinate, V: Accumulator> {
    _gnodes: crate::arena::Arena<crate::gnode::GNode<C, V>>,
    _vnodes: crate::arena::Arena<crate::vnode::VNode<V>>,
    _g_root: crate::handle::GSlotPointer,
    _v_root: Option<crate::handle::VSlotPointer>,
    _config: Config<V>,
    _violations: Vec<crate::handle::VSlotPointer>,
    _node_count: u32,
    _terminal_count: u32,
    _structural_mutation_counts: crate::StructuralMutationCounts,
    _live_depth_evict: u32,
    _live_depth_create: u32,
    _depth_buffer: u32,
    _headroom: usize,
    _soft_limit: Option<usize>,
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

impl Accumulator for Approx {
    type Consistency = Opaque;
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

#[derive(Clone, Copy, Debug)]
struct UnknownDelta(f64);

impl Observation<f64> for UnknownDelta {
    fn accumulate(current: f64, delta: Self) -> f64 {
        current + delta.0
    }
}

static ATTENUATION_CALLS: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, PartialOrd, Ord)]
struct Metered(i64);

impl Accumulator for Metered {
    type Consistency = Exact;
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
        if self.0 > 0 { Self(-1) } else { self }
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
        &(),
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
    assess("high integer", high, high + 1, &(), 0, RelationKind::Sum, &mut report);
    assert_eq!(report.assessments[0].outcome, ConsistencyOutcome::Mismatch);
}

#[test]
fn float_bound_and_exhaustion() {
    let evidence = FloatEvidence {
        count: Some(10),
        ..FloatEvidence::default()
    };
    let close = <crate::IeeeF64 as SealedPolicy<f64>>::assess(1e12, 1e12 + 0.001, &evidence, 2, RelationKind::Sum);
    assert!(matches!(close, ConsistencyOutcome::WithinBound));
    let far = <crate::IeeeF64 as SealedPolicy<f64>>::assess(1e12, 1e12 + 10.0, &evidence, 2, RelationKind::Sum);
    assert_eq!(far, ConsistencyOutcome::Mismatch);
    let close32 = <crate::IeeeF32 as SealedPolicy<f32>>::assess(1e6, 1e6 + 0.125, &evidence, 2, RelationKind::Sum);
    assert_eq!(close32, ConsistencyOutcome::WithinBound);

    let exhausted = FloatEvidence {
        count: Some(1 << 24),
        ..FloatEvidence::default()
    };
    let outcome = <crate::IeeeF32 as SealedPolicy<f32>>::assess(1.0, 1.0, &exhausted, 0, RelationKind::Sum);
    assert!(matches!(outcome, ConsistencyOutcome::Indeterminate(_)));

    let config = Config {
        split_threshold: 5.0_f32,
        depth_create: 3,
        depth_evict: 6,
        budget: None,
        alpha_relax: 0.75,
        bounded_eviction: true,
    };
    let mut graph: GvGraph<u64, f32, 8> = GvGraph::new(config);
    graph.consistency_evidence.count = Some(1 << 24);
    let report = crate::invariants::check_all_invariants(&graph);
    assert!(
        report
            .assessments
            .iter()
            .any(|finding| finding.site == "C01" && matches!(finding.outcome, ConsistencyOutcome::Indeterminate(_)))
    );
}

#[test]
fn float_graph_history_assesses_stored_sum() {
    let mut graph: GvGraph<u64, f64, 8> = GvGraph::new(crate::testing::f64_default_config());
    graph.observe(42, 1e12);
    assert!(graph.consistency_evidence.count.expect("count is available") > 0);
    let root = graph.g_root.index();
    let original = graph.gnodes.get(root).sum;
    graph.gnodes.get_mut(root).sum = original + 0.001;
    let close = crate::invariants::check_all_invariants(&graph);
    assert!(
        close
            .assessments
            .iter()
            .any(|finding| finding.site == "C01" && finding.outcome == ConsistencyOutcome::WithinBound)
    );
    graph.gnodes.get_mut(root).sum = original + 10.0;
    let far = crate::invariants::check_all_invariants(&graph);
    assert!(
        far.assessments
            .iter()
            .any(|finding| finding.site == "C01" && finding.outcome == ConsistencyOutcome::Mismatch)
    );
}

#[test]
fn nonnegative_negative_sum_and_nan_own_are_violations() {
    let mut graph: GvGraph<u64, f64, 8> = GvGraph::new(crate::testing::f64_default_config());
    graph.observe(42, 1.0);
    let root = graph.g_root.index();
    graph.gnodes.get_mut(root).sum = -1.0;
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
    graph.gnodes.get_mut(root).sum = 1.0;
    graph.gnodes.get_mut(root).own = f64::NAN;
    let nan = crate::invariants::check_all_invariants(&graph);
    assert!(
        nan.violations
            .iter()
            .any(|violation| violation.contains("stored own value") && violation.contains("domain"))
    );
}

#[cfg(all(feature = "dynamic-contour-tracking", debug_assertions))]
#[test]
#[should_panic(expected = "C14")]
fn cross_type_large_integer_loss_is_reported() {
    let config = Config {
        split_threshold: u64::MAX,
        depth_create: 3,
        depth_evict: 6,
        budget: None,
        alpha_relax: 0.75,
        bounded_eviction: true,
    };
    let mut graph: GvGraph<u64, u64, 8> = GvGraph::new(config);
    graph.observe(42, (1u64 << 53) + 1);
    graph.observe(42, 1.0_f64);
}

#[cfg(all(feature = "dynamic-contour-tracking", debug_assertions))]
#[test]
#[should_panic(expected = "C14")]
fn cross_type_negative_fraction_loss_is_reported() {
    let config = Config {
        split_threshold: u64::MAX,
        depth_create: 3,
        depth_evict: 6,
        budget: None,
        alpha_relax: 0.75,
        bounded_eviction: true,
    };
    let mut graph: GvGraph<u64, u64, 8> = GvGraph::new(config);
    graph.observe(42, 10u64);
    graph.observe(42, -2.7_f64);
}

#[test]
fn opaque_copy_and_sum() {
    let copy = <Opaque as SealedPolicy<Approx>>::assess(Approx(1), Approx(2), &(), 0, RelationKind::Copy);
    assert_eq!(copy, ConsistencyOutcome::Mismatch);
    let sum = <Opaque as SealedPolicy<Approx>>::assess(Approx(1), Approx(1), &(), 0, RelationKind::Sum);
    assert!(matches!(sum, ConsistencyOutcome::Indeterminate(_)));
}

#[test]
fn nan_copy_is_mismatch() {
    let evidence = FloatEvidence::default();
    let value = SignedF64(f64::NAN);
    let outcome = <crate::IeeeF64 as SealedPolicy<SignedF64>>::assess(value, value, &evidence, 0, RelationKind::Copy);
    assert_eq!(outcome, ConsistencyOutcome::Mismatch);
    let finite = SignedF64(1.0);
    assert_eq!(
        <crate::IeeeF64 as SealedPolicy<SignedF64>>::assess(value, finite, &evidence, 0, RelationKind::Copy),
        ConsistencyOutcome::Mismatch
    );
    assert!(matches!(
        <crate::IeeeF64 as SealedPolicy<SignedF64>>::assess(value, finite, &evidence, 0, RelationKind::Sum),
        ConsistencyOutcome::Indeterminate(_)
    ));
    assert!(matches!(
        <crate::IeeeF64 as SealedPolicy<SignedF64>>::assess(value, value, &evidence, 0, RelationKind::CachedSumCopy),
        ConsistencyOutcome::Indeterminate(_)
    ));
    assert_eq!(
        <crate::IeeeF64 as SealedPolicy<SignedF64>>::assess(value, finite, &evidence, 0, RelationKind::CachedSumCopy),
        ConsistencyOutcome::Mismatch
    );
}

#[test]
fn signed_indeterminacy_does_not_panic() {
    let config = Config {
        split_threshold: SignedF64(5.0),
        depth_create: 3,
        depth_evict: 6,
        budget: None,
        alpha_relax: 0.75,
        bounded_eviction: true,
    };
    let graph: GvGraph<u64, SignedF64, 8> = GvGraph::new(config);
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
fn unknown_observation_keeps_g_v_checks() {
    let mut graph: GvGraph<u64, f64, 8> = GvGraph::new(crate::testing::f64_default_config());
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
    assert!(
        report
            .assessments
            .iter()
            .any(|finding| finding.site == "C06" && matches!(finding.outcome, ConsistencyOutcome::Indeterminate(_)))
    );
}

#[test]
fn negative_increment_and_decay_restoration() {
    let mut graph: GvGraph<u64, f64, 8> = GvGraph::new(crate::testing::f64_default_config());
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
            .any(|finding| finding.site == "C06" && matches!(finding.outcome, ConsistencyOutcome::Indeterminate(_)))
    );
    graph.decay(graph.g_root(), 1.0, 0.0);
    #[cfg(feature = "dynamic-contour-tracking")]
    assert!(
        crate::invariants::check_all_invariants(&graph)
            .assessments
            .iter()
            .any(|finding| finding.site == "C06" && matches!(finding.outcome, ConsistencyOutcome::Indeterminate(_)))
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
fn negative_plateau_rounding_remains_indeterminate() {
    let mut config = crate::testing::f64_default_config();
    config.split_threshold = -1.0;
    let mut graph: GvGraph<u64, f64, 8> = GvGraph::new(config);
    graph.observe(10, 0.0);
    graph.config.split_threshold = f64::INFINITY;
    graph.observe(10, 1e16);
    graph.observe(200, 1.0);
    graph.observe(10, -1e16);
    graph.observe(200, -1.0);

    let report = crate::invariants::check_all_invariants(&graph);
    assert!(report.assessments.iter().any(|finding| {
        matches!(finding.site, "C06" | "C10")
            && matches!(&finding.outcome, ConsistencyOutcome::Indeterminate(reason) if reason == "unsupported plateau history")
    }));
    assert!(
        !report
            .violations
            .iter()
            .any(|violation| violation.contains("C06") || violation.contains("C10"))
    );
    assert!(
        graph.plateaus.values().any(|plateau| plateau.sum < 0.0),
        "expected a rounded negative plateau sum"
    );
}

#[test]
fn opaque_graph_reports_copy_and_unknown_sums() {
    let config = Config {
        split_threshold: Approx(5),
        depth_create: 3,
        depth_evict: 6,
        budget: None,
        alpha_relax: 0.75,
        bounded_eviction: true,
    };
    let mut graph: GvGraph<u64, Approx, 8> = GvGraph::new(config);
    graph.observe(42, Approx(1));
    let root = graph.g_root.index();
    let entry = graph.gnodes.get(root).entry.expect("root entry");
    graph.vnodes.get_mut(entry.index()).intensity = Approx(2);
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
fn count_is_monotonic_and_clone_preserves_it() {
    let mut graph: GvGraph<u64, f64, 8> = GvGraph::new(crate::testing::f64_default_config());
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
    let config = Config {
        split_threshold: Metered(1),
        depth_create: 3,
        depth_evict: 6,
        budget: None,
        alpha_relax: 0.75,
        bounded_eviction: true,
    };
    let mut graph: GvGraph<u64, Metered, 8> = GvGraph::new(config);
    graph.observe(42, Metered(1));
    graph.observe(200, Metered(2));
    let before_own: Vec<_> = graph.gnodes.iter_occupied().map(|(index, node)| (index, node.own)).collect();
    let before_v: Vec<_> = graph
        .vnodes
        .iter_occupied()
        .map(|(index, node)| (index, node.intensity))
        .collect();
    #[cfg(feature = "dynamic-contour-tracking")]
    let before_plateaus = graph.plateaus.clone();
    ATTENUATION_CALLS.store(0, Ordering::SeqCst);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.decay(graph.g_root(), 0.5, 0.0)));
    assert!(outcome.is_err());
    assert_eq!(ATTENUATION_CALLS.load(Ordering::SeqCst), before_own.len());
    assert_eq!(
        graph
            .gnodes
            .iter_occupied()
            .map(|(index, node)| (index, node.own))
            .collect::<Vec<_>>(),
        before_own
    );
    assert_eq!(
        graph
            .vnodes
            .iter_occupied()
            .map(|(index, node)| (index, node.intensity))
            .collect::<Vec<_>>(),
        before_v
    );
    #[cfg(feature = "dynamic-contour-tracking")]
    assert_eq!(graph.plateaus, before_plateaus);
}

#[test]
fn exact_evidence_has_no_layout_cost() {
    assert_eq!(
        std::mem::size_of::<GvGraph<u64, u64, 8>>(),
        std::mem::size_of::<PriorGraphLayout<u64, u64>>()
    );
    writeln!(
        std::io::stdout().lock(),
        "layouts: prior/current u64 graph={}/{}, f64 graph={}/{}, f32 graph={}/{}, u64 node={}, f64 node={}, f32 node={}",
        std::mem::size_of::<PriorGraphLayout<u64, u64>>(),
        std::mem::size_of::<GvGraph<u64, u64, 8>>(),
        std::mem::size_of::<PriorGraphLayout<u64, f64>>(),
        std::mem::size_of::<GvGraph<u64, f64, 8>>(),
        std::mem::size_of::<PriorGraphLayout<u64, f32>>(),
        std::mem::size_of::<GvGraph<u64, f32, 8>>(),
        std::mem::size_of::<crate::vnode::VNode<u64>>(),
        std::mem::size_of::<crate::vnode::VNode<f64>>(),
        std::mem::size_of::<crate::vnode::VNode<f32>>(),
    )
    .expect("write layout measurement");
}
