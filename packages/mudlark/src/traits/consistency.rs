// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Library-selected value consistency policies and sign domains.
//! Derived pairs can be assembled from raw parts only inside this evidence
//! owner. A represented leaf comes from an owning G slot or a detached
//! baseline; checked derived operations and cache copies keep evidence bound
//! to its scalar center. Uncertified projections retain unavailable evidence.
//!
//! A downstream crate cannot construct or read the detached plateau radius
//! association through a public policy bound.
//!
//! ```compile_fail
//! use torrust_mudlark::{ConsistencyPolicy, Coordinate};
//! fn detached_map<P: ConsistencyPolicy<f64>, C: Coordinate>() {
//!     let _: P::PlateauRadii<C> = Default::default();
//! }
//! ```
//!
//! ```compile_fail
//! use torrust_mudlark::{ConsistencyPolicy, IeeeF64};
//! fn make_default<P: ConsistencyPolicy<f64>>() -> P::PlateauRadii<u64>
//! where P::PlateauRadii<u64>: Default
//! {
//!     Default::default()
//! }
//! let _ = make_default::<IeeeF64>();
//! ```
//!
//! ```compile_fail
//! use torrust_mudlark::{BasisEdge, ConsistencyPolicy, Coordinate};
//! fn read_map<P: ConsistencyPolicy<f64>, C: Coordinate>(map: &P::PlateauRadii<C>, key: &BasisEdge<C>) {
//!     let _ = map.get_radius(torrust_mudlark::RadiusPermit(()), key);
//! }
//! ```
//!
//! ```compile_fail
//! use torrust_mudlark::ConsistencyPolicy;
//! fn detached_evidence<P: ConsistencyPolicy<f64>>() {
//!     let _: P::Evidence = Default::default();
//! }
//! ```
//!
//! ```compile_fail
//! use torrust_mudlark::ConsistencyPolicy;
//! fn change_evidence<P: ConsistencyPolicy<f64>>(evidence: &mut P::Evidence) {
//!     P::record(torrust_mudlark::PolicyPermit(()), evidence, Some(1));
//! }
//! ```
//!
//! ```compile_fail
//! use torrust_mudlark::ConsistencyPolicy;
//! fn detached_radius<P: ConsistencyPolicy<f64>>() {
//!     let _: P::Radius = Default::default();
//! }
//! ```
//!
//! ```compile_fail
//! use torrust_mudlark::GvGraph;
//! fn graph_evidence(graph: &GvGraph<u64, f64, 8>) {
//!     let _ = &graph.consistency_evidence;
//! }
//! ```
//!
//! ```compile_fail
//! use torrust_mudlark::GvGraph;
//! fn graph_radius(graph: &GvGraph<u64, f64, 8>) {
//!     let _ = &graph.vnodes;
//! }
//! ```
//!
//! ```compile_fail
//! use torrust_mudlark::GvGraph;
//! fn graph_plateau_radius(graph: &GvGraph<u64, f64, 8>) {
//!     let _ = &graph.plateau_radii;
//! }
//! ```

use super::Accumulator;
use crate::invariants::ConsistencyOutcome;

/// Admissible sign of a graph's stored own values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValueDomain {
    /// Own values must be ordered and at least zero.
    NonNegative,
    /// Negative own values are admitted.
    Signed,
}

/// A library-selected policy for checking graph value relations.
///
/// This trait is sealed: values choose one of the four supplied policies.
/// Its sealed associations hold internal storage, not interface values;
/// downstream crates cannot construct or obtain them from a graph.
pub trait ConsistencyPolicy<V: Accumulator>: private::SealedPolicy<V> {}

/// Native, checked equality for an exact accumulator.
#[derive(Clone, Copy, Debug, Default)]
pub struct Exact;

/// IEEE binary32 assessment with internal radii and companion count evidence.
#[derive(Clone, Copy, Debug, Default)]
pub struct IeeeF32;

/// IEEE binary64 assessment with internal radii and companion count evidence.
#[derive(Clone, Copy, Debug, Default)]
pub struct IeeeF64;

/// Copy checks without sum certification.
#[derive(Clone, Copy, Debug, Default)]
pub struct Opaque;

/// Internal scope of a numerical relation.
#[derive(Clone, Copy, Debug)]
pub enum RelationKind {
    Sum,
    Absorption,
    Plateau,
    Copy,
    CachedSumCopy,
    Replay,
}

/// Lifetime evidence for an IEEE graph.
#[derive(Debug)]
pub struct FloatEvidence {
    pub count: Option<u64>,
    pub domain_ok: bool,
    pub plateau_history_ok: bool,
    pub(crate) nonfinite_entries: Option<u64>,
    pub(crate) governance: std::sync::Arc<std::sync::atomic::AtomicU8>,
}

/// Stored floating fields without the shared atomic owner.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PhysicalEvidence {
    pub(crate) count: Option<u64>,
    pub(crate) domain_ok: bool,
    pub(crate) plateau_history_ok: bool,
    pub(crate) nonfinite_entries: Option<u64>,
    pub(crate) governance: u8,
}

/// Internal construction keeps detached evidence out of the public policy bound.
pub struct PolicyPermit(());

pub const fn policy_permit() -> PolicyPermit {
    PolicyPermit(())
}

const UNESTABLISHED: u8 = 0;
const TRACKED_PENDING: u8 = 1;
const ESTABLISHED: u8 = 2;
const INELIGIBLE: u8 = 3;

impl Clone for FloatEvidence {
    fn clone(&self) -> Self {
        Self {
            count: self.count,
            domain_ok: self.domain_ok,
            plateau_history_ok: self.plateau_history_ok,
            nonfinite_entries: self.nonfinite_entries,
            governance: std::sync::Arc::new(std::sync::atomic::AtomicU8::new(
                self.governance.load(std::sync::atomic::Ordering::Relaxed),
            )),
        }
    }
}

/// Invalidates nonnegative IEEE numerical certification on unfinished mutation.
/// This guard grants no graph ownership or recovery authority; common readiness
/// is tracked separately by the graph's exclusive mutation scope.
pub struct GovernanceGuard {
    governance: Option<std::sync::Arc<std::sync::atomic::AtomicU8>>,
}

impl GovernanceGuard {
    pub(crate) fn complete(mut self, eligible: bool) {
        if let Some(governance) = self.governance.take() {
            governance.store(
                if eligible { ESTABLISHED } else { INELIGIBLE },
                std::sync::atomic::Ordering::Relaxed,
            );
        }
    }
}

impl Drop for GovernanceGuard {
    fn drop(&mut self) {
        if let Some(governance) = &self.governance {
            governance.store(UNESTABLISHED, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

impl FloatEvidence {
    #[cfg(test)]
    pub(crate) fn from_physical_for_test(
        count: Option<u64>,
        domain_ok: bool,
        plateau_history_ok: bool,
        nonfinite_entries: Option<u64>,
        governance: u8,
    ) -> Self {
        Self {
            count,
            domain_ok,
            plateau_history_ok,
            nonfinite_entries,
            governance: std::sync::Arc::new(std::sync::atomic::AtomicU8::new(governance)),
        }
    }

    /// Read stored evidence without cloning its atomic owner or assessing it.
    #[cfg(test)]
    pub(crate) fn physical_fields(&self) -> PhysicalEvidence {
        PhysicalEvidence {
            count: self.count,
            domain_ok: self.domain_ok,
            plateau_history_ok: self.plateau_history_ok,
            nonfinite_entries: self.nonfinite_entries,
            governance: self.governance.load(std::sync::atomic::Ordering::Relaxed),
        }
    }

    fn new() -> Self {
        Self {
            count: Some(0),
            domain_ok: true,
            plateau_history_ok: true,
            nonfinite_entries: Some(0),
            governance: std::sync::Arc::new(std::sync::atomic::AtomicU8::new(UNESTABLISHED)),
        }
    }

    fn begin_mutation(&self) -> GovernanceGuard {
        if self.governance.load(std::sync::atomic::Ordering::Relaxed) == ESTABLISHED {
            self.governance.store(TRACKED_PENDING, std::sync::atomic::Ordering::Relaxed);
        }
        GovernanceGuard {
            governance: Some(self.governance.clone()),
        }
    }

    fn entry_change(&mut self, old_finite: Option<bool>, new_finite: Option<bool>) {
        self.nonfinite_entries = self.nonfinite_entries.and_then(|count| {
            let count = if old_finite == Some(false) {
                count.checked_sub(1)?
            } else {
                count
            };
            if new_finite == Some(false) {
                count.checked_add(1)
            } else {
                Some(count)
            }
        });
    }

    pub(crate) fn eligible(&self) -> bool {
        self.nonfinite_entries == Some(0)
    }

    pub(crate) fn needs_establishment(&self) -> bool {
        self.governance.load(std::sync::atomic::Ordering::Relaxed) == UNESTABLISHED
    }
}

#[cfg(test)]
mod governance_tests {
    use std::sync::atomic::Ordering;

    use super::{ESTABLISHED, FloatEvidence, UNESTABLISHED};

    #[test]
    fn caught_unwind_poisons_certification() {
        let evidence = FloatEvidence::new();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = evidence.begin_mutation();
            panic!("interrupted mutation");
        }));
        assert!(result.is_err());
        assert_eq!(evidence.governance.load(Ordering::Relaxed), UNESTABLISHED);

        let clone = evidence.clone();
        let guard = evidence.begin_mutation();
        guard.complete(true);
        assert_eq!(evidence.governance.load(Ordering::Relaxed), ESTABLISHED);
        assert_eq!(clone.governance.load(Ordering::Relaxed), UNESTABLISHED);
    }

    #[test]
    fn count_and_state_transition_preserve_evidence() {
        let repetitions = 100_000;
        let mut prior_count = Some(0u64);
        for _ in 0..repetitions {
            prior_count = std::hint::black_box(prior_count.and_then(|count| count.checked_add(1)));
        }

        let mut evidence = FloatEvidence::new();
        evidence.begin_mutation().complete(true);
        for _ in 0..repetitions {
            let guard = std::hint::black_box(evidence.begin_mutation());
            evidence.count = std::hint::black_box(evidence.count.and_then(|count| count.checked_add(1)));
            guard.complete(true);
        }
        assert_eq!(prior_count, evidence.count);
        assert_eq!(evidence.governance.load(Ordering::Relaxed), ESTABLISHED);
    }
}

/// Internal radius for a derived IEEE value. Infinity means unavailable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloatRadius(f64);

#[cfg(test)]
impl FloatRadius {
    pub(crate) const fn from_bits_for_test(bits: u64) -> Self {
        Self(f64::from_bits(bits))
    }
}

#[cfg(test)]
pub fn radius_covers_reference(center: f32, radius: FloatRadius, exact: f64) -> bool {
    let center = f64::from(center);
    radius.0.is_finite() && next_down(center - radius.0) <= exact && exact <= next_up(center + radius.0)
}

/// Internal owner for floating plateau certificates. Construction requires
/// the library permit through `RadiusMap::empty`.
#[doc(hidden)]
#[derive(Clone, Debug)]
pub struct FloatPlateauRadii<C: crate::Coordinate>(std::collections::BTreeMap<crate::plateau::BasisEdge<C>, FloatRadius>);

#[cfg(all(test, feature = "dynamic-contour-tracking"))]
impl<C: crate::Coordinate> FloatPlateauRadii<C> {
    pub(crate) fn set_bits_for_test(&mut self, key: crate::plateau::BasisEdge<C>, bits: u64) {
        self.0.insert(key, FloatRadius::from_bits_for_test(bits));
    }
}

/// Arithmetic available only to the internal radius association.
pub struct RadiusPermit(());

/// Zero-sized storage for policies without float evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Erased(());

pub const fn erased() -> Erased {
    Erased(())
}

#[cfg(feature = "dynamic-contour-tracking")]
pub const fn radius_permit() -> RadiusPermit {
    RadiusPermit(())
}

/// A float graph stores plateau evidence; static policies erase it.
pub trait RadiusMap<C: crate::Coordinate, V: Accumulator, R: RadiusOps<V>>: Clone + std::fmt::Debug {
    fn empty(_: RadiusPermit) -> Self;
    fn get_radius(&self, _: RadiusPermit, key: &crate::plateau::BasisEdge<C>) -> R;
    fn contains_radius(&self, _: RadiusPermit, key: &crate::plateau::BasisEdge<C>) -> bool;
    fn radius_len(&self, _: RadiusPermit) -> Option<usize>;
    fn put_radius(&mut self, _: RadiusPermit, key: crate::plateau::BasisEdge<C>, radius: R);
    fn remove_radius(&mut self, _: RadiusPermit, key: &crate::plateau::BasisEdge<C>);
}

impl<C: crate::Coordinate, V: Accumulator> RadiusMap<C, V, Self> for Erased {
    fn empty(_: RadiusPermit) -> Self {
        erased()
    }
    fn get_radius(&self, _: RadiusPermit, _: &crate::plateau::BasisEdge<C>) -> Self {
        erased()
    }
    fn contains_radius(&self, _: RadiusPermit, _: &crate::plateau::BasisEdge<C>) -> bool {
        true
    }
    fn radius_len(&self, _: RadiusPermit) -> Option<usize> {
        None
    }
    fn put_radius(&mut self, _: RadiusPermit, _: crate::plateau::BasisEdge<C>, _: Self) {}
    fn remove_radius(&mut self, _: RadiusPermit, _: &crate::plateau::BasisEdge<C>) {}
}

impl<C: crate::Coordinate, V: Accumulator> RadiusMap<C, V, FloatRadius> for FloatPlateauRadii<C>
where
    FloatRadius: RadiusOps<V>,
{
    fn empty(_: RadiusPermit) -> Self {
        Self(std::collections::BTreeMap::new())
    }
    fn get_radius(&self, _: RadiusPermit, key: &crate::plateau::BasisEdge<C>) -> FloatRadius {
        self.0.get(key).copied().unwrap_or(FloatRadius(f64::INFINITY))
    }
    fn contains_radius(&self, _: RadiusPermit, key: &crate::plateau::BasisEdge<C>) -> bool {
        self.0.contains_key(key)
    }
    fn radius_len(&self, _: RadiusPermit) -> Option<usize> {
        Some(self.0.len())
    }
    fn put_radius(&mut self, _: RadiusPermit, key: crate::plateau::BasisEdge<C>, radius: FloatRadius) {
        self.0.insert(key, radius);
    }
    fn remove_radius(&mut self, _: RadiusPermit, key: &crate::plateau::BasisEdge<C>) {
        self.0.remove(key);
    }
}

/// A policy operation requires a permit that external code cannot construct.
pub trait RadiusOps<V: Accumulator>: Copy {
    fn leaf(_: RadiusPermit, value: V) -> Self;
    fn unavailable(_: RadiusPermit) -> Self;
    fn add(_: RadiusPermit, left: V, left_radius: Self, right: V, right_radius: Self, result: V) -> Self;
    fn after_absorption(_: RadiusPermit, old_radius: Self, old_own: V, child_sum: V, child_radius: Self, new_own: V) -> Self;
    fn sub(_: RadiusPermit, left: V, left_radius: Self, right: V, right_radius: Self, result: V) -> Self;
    fn prorate_half(_: RadiusPermit, value: V, radius: Self, result: V) -> Self;
    fn negative_within_bound(_: RadiusPermit, value: V, radius: Self) -> Option<bool>;
    fn exact_leaf(_: RadiusPermit, value: V) -> Option<f64>;
    fn compare(_: RadiusPermit, left: V, left_radius: Self, right: V, right_radius: Self) -> Option<std::cmp::Ordering>;
    fn assess(_: RadiusPermit, expected: V, expected_radius: Self, actual: V, actual_radius: Self) -> Option<ConsistencyOutcome>;
}

impl<V: Accumulator> RadiusOps<V> for Erased {
    fn leaf(_: RadiusPermit, _: V) -> Self {
        erased()
    }
    fn unavailable(_: RadiusPermit) -> Self {
        erased()
    }
    fn add(_: RadiusPermit, _: V, _: Self, _: V, _: Self, _: V) -> Self {
        erased()
    }
    fn after_absorption(_: RadiusPermit, _: Self, _: V, _: V, _: Self, _: V) -> Self {
        erased()
    }
    fn sub(_: RadiusPermit, _: V, _: Self, _: V, _: Self, _: V) -> Self {
        erased()
    }
    fn prorate_half(_: RadiusPermit, _: V, _: Self, _: V) -> Self {
        erased()
    }
    fn negative_within_bound(_: RadiusPermit, _: V, _: Self) -> Option<bool> {
        None
    }
    fn exact_leaf(_: RadiusPermit, _: V) -> Option<f64> {
        None
    }
    fn compare(_: RadiusPermit, _: V, _: Self, _: V, _: Self) -> Option<std::cmp::Ordering> {
        None
    }
    fn assess(_: RadiusPermit, _: V, _: Self, _: V, _: Self) -> Option<ConsistencyOutcome> {
        None
    }
}

fn float_radius_assess(
    expected: f64,
    expected_radius: FloatRadius,
    actual: f64,
    actual_radius: FloatRadius,
) -> Option<ConsistencyOutcome> {
    if !expected.is_finite()
        || !actual.is_finite()
        || !expected_radius.0.is_finite()
        || !actual_radius.0.is_finite()
        || expected_radius.0 < 0.0
        || actual_radius.0 < 0.0
    {
        return None;
    }
    let expected_lo = next_down(expected - expected_radius.0);
    let expected_hi = next_up(expected + expected_radius.0);
    let actual_lo = next_down(actual - actual_radius.0);
    let actual_hi = next_up(actual + actual_radius.0);
    if expected_hi < actual_lo || actual_hi < expected_lo {
        Some(ConsistencyOutcome::Mismatch)
    } else if expected.partial_cmp(&actual) == Some(std::cmp::Ordering::Equal) {
        Some(ConsistencyOutcome::Equal)
    } else {
        Some(ConsistencyOutcome::WithinBound)
    }
}

fn float_radius_compare(
    left: f64,
    left_radius: FloatRadius,
    right: f64,
    right_radius: FloatRadius,
) -> Option<std::cmp::Ordering> {
    if !left.is_finite()
        || !right.is_finite()
        || left < 0.0
        || right < 0.0
        || !left_radius.0.is_finite()
        || !right_radius.0.is_finite()
        || left_radius.0 < 0.0
        || right_radius.0 < 0.0
    {
        return None;
    }
    if left_radius.0 == 0.0 && right_radius.0 == 0.0 {
        return left.partial_cmp(&right);
    }
    let lower = |center: f64, radius: f64| if radius == 0.0 { center } else { next_down(center - radius) };
    let upper = |center: f64, radius: f64| if radius == 0.0 { center } else { next_up(center + radius) };
    if lower(left, left_radius.0) > upper(right, right_radius.0) {
        Some(std::cmp::Ordering::Greater)
    } else if upper(left, left_radius.0) < lower(right, right_radius.0) {
        Some(std::cmp::Ordering::Less)
    } else {
        None
    }
}

#[cfg(test)]
mod radius_comparison_tests {
    use std::cmp::Ordering;

    use super::{FloatRadius, float_radius_compare};

    #[test]
    fn singleton_tie_and_separated_intervals() {
        assert_eq!(
            float_radius_compare(1.0, FloatRadius(0.0), 1.0, FloatRadius(0.0)),
            Some(Ordering::Equal)
        );
        assert_eq!(
            float_radius_compare(3.0, FloatRadius(0.25), 1.0, FloatRadius(0.25)),
            Some(Ordering::Greater)
        );
        assert_eq!(
            float_radius_compare(1.0, FloatRadius(0.25), 3.0, FloatRadius(0.25)),
            Some(Ordering::Less)
        );
        assert_eq!(float_radius_compare(1.0, FloatRadius(0.5), 1.5, FloatRadius(0.5)), None);
        assert_eq!(
            float_radius_compare(f64::INFINITY, FloatRadius(0.0), 1.0, FloatRadius(0.0)),
            None
        );
    }

    #[test]
    fn absorption_radius_covers_represented_reference_shift() {
        let large = 2f64.powi(53);
        let old = super::Tracked::<f64>::stored(large, super::FloatRadius(0.0));
        let child = super::Tracked::<f64>::stored(1.0, super::FloatRadius(0.0));
        let shifted = old.after_absorption(large, child, large + 1.0);
        assert!(shifted.parts().1.0 >= 1.0);
    }

    #[test]
    fn count_and_radius_intersection_uses_tighter_certificate() {
        let mut evidence = super::FloatEvidence::new();
        evidence
            .governance
            .store(super::ESTABLISHED, std::sync::atomic::Ordering::Relaxed);
        evidence.count = Some(1_000_000);
        let narrow = super::intersect_float_certificates(
            (100.0, FloatRadius(0.001)),
            (101.0, FloatRadius(0.001)),
            &evidence,
            0,
            super::RelationKind::Sum,
            (2f64.powi(-24), f64::from(f32::from_bits(1))),
        );
        assert_eq!(narrow, Some(crate::invariants::ConsistencyOutcome::Mismatch));

        evidence.count = Some(1);
        let count = super::intersect_float_certificates(
            (100.0, FloatRadius(2.0)),
            (101.0, FloatRadius(2.0)),
            &evidence,
            0,
            super::RelationKind::Sum,
            (2f64.powi(-24), f64::from(f32::from_bits(1))),
        );
        assert_eq!(count, Some(crate::invariants::ConsistencyOutcome::Mismatch));
    }

    #[test]
    fn negative_radius_boundary_is_closed() {
        let at_bound = super::Tracked::<f64>::stored(-1.0, FloatRadius(1.0));
        assert_eq!(at_bound.negative_within_bound(), Some(true));
        let below_zero = super::Tracked::<f64>::stored(-f64::from_bits(1), FloatRadius(0.0));
        assert_eq!(below_zero.negative_within_bound(), Some(false));
        let at_bound_f32 = super::Tracked::<f32>::stored(-1.0, FloatRadius(1.0));
        assert_eq!(at_bound_f32.negative_within_bound(), Some(true));
        let below_zero_f32 = super::Tracked::<f32>::stored(-f32::from_bits(1), FloatRadius(0.0));
        assert_eq!(below_zero_f32.negative_within_bound(), Some(false));
    }

    #[test]
    fn zero_center_keeps_both_operand_radii() {
        let radius = super::float_add_radius(
            0.0,
            super::FloatRadius(2.0),
            1.0,
            super::FloatRadius(3.0),
            1.0,
            2f64.powi(-53),
            f64::MIN_POSITIVE,
        );
        assert!(radius.0 >= 5.0);
    }
}

fn float_add_radius(
    left: f64,
    left_radius: FloatRadius,
    right: f64,
    right_radius: FloatRadius,
    result: f64,
    unit: f64,
    min_normal: f64,
) -> FloatRadius {
    if !left.is_finite()
        || !right.is_finite()
        || !result.is_finite()
        || !left_radius.0.is_finite()
        || !right_radius.0.is_finite()
        || left_radius.0 < 0.0
        || right_radius.0 < 0.0
    {
        return FloatRadius(f64::INFINITY);
    }
    if left == 0.0 || right == 0.0 {
        let inherited = left_radius.0 + right_radius.0;
        return if inherited.is_finite() {
            FloatRadius(if inherited == 0.0 { 0.0 } else { next_up(inherited) })
        } else {
            FloatRadius(f64::INFINITY)
        };
    }
    let local = if result.abs() < min_normal {
        0.0
    } else {
        let denominator = next_down(1.0 - unit);
        next_up(next_up(unit / denominator) * result.abs())
    };
    let radius = next_up(next_up(left_radius.0 + right_radius.0) + local);
    if radius.is_finite() {
        FloatRadius(radius)
    } else {
        FloatRadius(f64::INFINITY)
    }
}

macro_rules! float_radius_ops {
    ($value:ty, $scalar:expr, $unit:expr, $min_normal:expr, $min_subnormal:expr) => {
        impl RadiusOps<$value> for FloatRadius {
            fn leaf(_: RadiusPermit, value: $value) -> Self {
                if ($scalar)(value).is_finite() {
                    Self(0.0)
                } else {
                    Self(f64::INFINITY)
                }
            }
            fn unavailable(_: RadiusPermit) -> Self {
                Self(f64::INFINITY)
            }
            fn add(_: RadiusPermit, left: $value, left_radius: Self, right: $value, right_radius: Self, result: $value) -> Self {
                float_add_radius(
                    ($scalar)(left),
                    left_radius,
                    ($scalar)(right),
                    right_radius,
                    ($scalar)(result),
                    $unit,
                    $min_normal,
                )
            }
            fn after_absorption(
                _: RadiusPermit,
                old_radius: Self,
                old_own: $value,
                child_sum: $value,
                child_radius: Self,
                new_own: $value,
            ) -> Self {
                let local = float_add_radius(
                    ($scalar)(old_own),
                    FloatRadius(0.0),
                    ($scalar)(child_sum),
                    FloatRadius(0.0),
                    ($scalar)(new_own),
                    $unit,
                    $min_normal,
                );
                let shifted = next_up(next_up(old_radius.0 + child_radius.0) + local.0);
                if shifted.is_finite() && shifted >= 0.0 {
                    FloatRadius(shifted)
                } else {
                    FloatRadius(f64::INFINITY)
                }
            }
            fn sub(_: RadiusPermit, left: $value, left_radius: Self, right: $value, right_radius: Self, result: $value) -> Self {
                float_add_radius(
                    ($scalar)(left),
                    left_radius,
                    -($scalar)(right),
                    right_radius,
                    ($scalar)(result),
                    $unit,
                    $min_normal,
                )
            }
            fn exact_leaf(_: RadiusPermit, value: $value) -> Option<f64> {
                let value = ($scalar)(value);
                (value.is_finite() && value >= 0.0).then_some(value)
            }
            fn prorate_half(_: RadiusPermit, value: $value, radius: Self, result: $value) -> Self {
                let value = ($scalar)(value);
                let result = ($scalar)(result);
                if !value.is_finite() || !result.is_finite() || !radius.0.is_finite() || radius.0 < 0.0 {
                    return FloatRadius(f64::INFINITY);
                }
                let inherited = if radius.0 == 0.0 { 0.0 } else { next_up(radius.0 * 0.5) };
                let local = if result.abs() < $min_normal {
                    // A half of a subnormal may round to zero.
                    if value == 0.0 { 0.0 } else { $min_subnormal }
                } else {
                    let denominator = next_down(1.0 - $unit);
                    next_up(next_up($unit / denominator) * result.abs())
                };
                let bound = if inherited == 0.0 && local == 0.0 {
                    0.0
                } else {
                    next_up(inherited + local)
                };
                if bound.is_finite() {
                    FloatRadius(bound)
                } else {
                    FloatRadius(f64::INFINITY)
                }
            }
            fn negative_within_bound(_: RadiusPermit, value: $value, radius: Self) -> Option<bool> {
                let center = ($scalar)(value);
                if !center.is_finite() || !radius.0.is_finite() || radius.0 < 0.0 {
                    None
                } else {
                    Some(radius.0 >= -center)
                }
            }
            fn compare(
                _: RadiusPermit,
                left: $value,
                left_radius: Self,
                right: $value,
                right_radius: Self,
            ) -> Option<std::cmp::Ordering> {
                float_radius_compare(($scalar)(left), left_radius, ($scalar)(right), right_radius)
            }
            fn assess(
                _: RadiusPermit,
                expected: $value,
                expected_radius: Self,
                actual: $value,
                actual_radius: Self,
            ) -> Option<ConsistencyOutcome> {
                float_radius_assess(($scalar)(expected), expected_radius, ($scalar)(actual), actual_radius)
            }
        }
    };
}

float_radius_ops!(
    f32,
    f64::from,
    2f64.powi(-24),
    f64::from(f32::MIN_POSITIVE),
    f64::from(f32::from_bits(1))
);
float_radius_ops!(f64, |value: f64| value, 2f64.powi(-53), f64::MIN_POSITIVE, f64::from_bits(1));
float_radius_ops!(
    super::SignedF32,
    |value: super::SignedF32| f64::from(value.0),
    2f64.powi(-24),
    f64::from(f32::MIN_POSITIVE),
    f64::from(f32::from_bits(1))
);
float_radius_ops!(
    super::SignedF64,
    |value: super::SignedF64| value.0,
    2f64.powi(-53),
    f64::MIN_POSITIVE,
    f64::from_bits(1)
);

/// A center and its evidence travel together through derived arithmetic.
#[derive(Clone, Copy, Debug)]
pub struct Tracked<V: Accumulator> {
    center: V,
    radius: <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius,
}

/// Authority for a scalar that is a currently represented leaf.
///
/// Only an owning own slot or a detached transition baseline supplies a
/// nonzero value. The additive identity is independently a represented leaf.
#[derive(Clone, Copy)]
pub struct RepresentedLeaf<V: Accumulator>(V);

impl<V: Accumulator> RepresentedLeaf<V> {
    pub(crate) const fn center(&self) -> V {
        self.0
    }
    pub(crate) fn zero() -> Self {
        Self(V::zero())
    }

    pub(crate) const fn from_own_slot<C>(node: &crate::gnode::GNode<C, V>) -> Self {
        Self(node.own_value())
    }

    pub(crate) const fn from_detached_baseline(baseline: &crate::pewei::DetachedBaseline<V>) -> Self {
        Self(baseline.center())
    }
}

impl<V: Accumulator> Tracked<V> {
    fn leaf(center: V) -> Self {
        Self {
            center,
            radius: <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius::leaf(RadiusPermit(()), center),
        }
    }

    pub(crate) fn zero() -> Self {
        Self::from_leaf(RepresentedLeaf::zero())
    }

    pub(crate) fn from_leaf(leaf: RepresentedLeaf<V>) -> Self {
        Self::leaf(leaf.0)
    }

    #[cfg(test)]
    pub(crate) fn leaf_for_test(center: V) -> Self {
        Self::leaf(center)
    }

    const fn stored(center: V, radius: <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius) -> Self {
        Self { center, radius }
    }

    /// A dead arena slot has no represented reference.
    pub(crate) fn dead() -> Self {
        Self::stored(V::default(), unavailable_radius::<V>())
    }

    /// An unpublished structural copy has no stored enclosure until its refold.
    pub(crate) fn unpublished_copy(self) -> Self {
        Self::stored(self.center, unavailable_radius::<V>())
    }

    /// A partial own projection has no certified represented-leaf enclosure.
    pub(crate) fn projected_own(self, ratio: f64) -> Self
    where
        V: crate::traits::Proratable,
    {
        let projected = self.center.scale_by(ratio);
        let center = if V::DOMAIN == crate::traits::ValueDomain::NonNegative && projected > self.center {
            self.center
        } else {
            projected
        };
        Self::stored(center, unavailable_radius::<V>())
    }

    /// Reassemble a cached copy from the cache owner's value and evidence arrays.
    pub(crate) const fn from_cached_child(children: &crate::vnode::PackedChildren<V>, index: usize) -> Self {
        let (center, radius) = children.cached_parts(index);
        Self::stored(center, radius)
    }

    /// Read a maintained plateau from its value and evidence owners.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn from_plateau_maps<C: crate::Coordinate>(
        plateaus: &std::collections::BTreeMap<crate::plateau::BasisEdge<C>, crate::plateau::Plateau<C, V>>,
        radii: &<<V as Accumulator>::Consistency as private::SealedPolicy<V>>::PlateauRadii<C>,
        key: crate::plateau::BasisEdge<C>,
    ) -> Self {
        Self::stored(plateaus[&key].sum, radii.get_radius(RadiusPermit(()), &key))
    }

    /// Attach an unavailable enclosure to a diagnostic plateau scalar.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn uncertified_plateau<C: crate::Coordinate>(plateau: &crate::plateau::Plateau<C, V>) -> Self {
        Self::stored(plateau.sum, unavailable_radius::<V>())
    }

    /// Keep exact plateau evidence paired with a checked replacement center.
    ///
    /// The caller obtains the center only through both declared arithmetic
    /// laws. Such carriers have no floating radius to update.
    ///
    /// # Panics (debug)
    ///
    /// Panics if a radius-bearing carrier declares both exact laws, which the
    /// sealed IEEE carriers do not do.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) fn checked_plateau_replacement(self, old: V, new: V) -> Option<Self> {
        let center = crate::traits::checked_replacement(self.center, old, new)?;
        debug_assert!(
            !<V::Consistency as private::SealedPolicy<V>>::needs_restoration_scan(PolicyPermit(())),
            "checked plateau replacement requires radius-free evidence"
        );
        Some(Self::stored(center, self.radius))
    }

    #[cfg(test)]
    pub(crate) const fn stored_for_test(
        center: V,
        radius: <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius,
    ) -> Self {
        Self::stored(center, radius)
    }

    #[cfg(test)]
    pub(crate) const fn with_center_for_test(self, center: V) -> Self {
        Self::stored(center, self.radius)
    }

    #[cfg(test)]
    pub(crate) const fn with_radius_for_test(
        self,
        radius: <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius,
    ) -> Self {
        Self::stored(self.center, radius)
    }

    pub(crate) fn after_absorption(self, old_own: V, child: Self, new_own: V) -> Self {
        let radius = <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius::after_absorption(
            RadiusPermit(()),
            self.radius,
            old_own,
            child.center,
            child.radius,
            new_own,
        );
        Self {
            center: self.center,
            radius,
        }
    }

    pub(crate) fn add(self, right: Self) -> Self {
        let center = V::add(self.center, right.center);
        let radius = <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius::add(
            RadiusPermit(()),
            self.center,
            self.radius,
            right.center,
            right.radius,
            center,
        );
        Self { center, radius }
    }

    pub(crate) fn checked_add(self, right: Self) -> Option<Self> {
        let center = self.center.checked_add(right.center)?;
        let radius = <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius::add(
            RadiusPermit(()),
            self.center,
            self.radius,
            right.center,
            right.radius,
            center,
        );
        Some(Self { center, radius })
    }

    /// Complete a required mutation fold with its matching radius and count.
    /// Independent reference folds use `checked_add` and do not record history.
    pub(crate) fn checked_production_add(self, right: Self) -> Option<Self> {
        let pair = self.checked_add(right)?;
        <V::Consistency as private::SealedPolicy<V>>::record_production_add(PolicyPermit(()));
        Some(pair)
    }

    pub(crate) fn checked_sub(self, right: Self) -> Option<Self> {
        let center = V::checked_sub(self.center, right.center)?;
        let radius = <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius::sub(
            RadiusPermit(()),
            self.center,
            self.radius,
            right.center,
            right.radius,
            center,
        );
        Some(Self { center, radius })
    }

    pub(crate) fn checked_partition_half(self) -> Option<(Self, Self)>
    where
        V: crate::traits::Proratable,
    {
        let (left, right) = self.center.checked_partition_half()?;
        let radius_for = |center| {
            <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius::prorate_half(
                RadiusPermit(()),
                self.center,
                self.radius,
                center,
            )
        };
        Some((
            Self {
                center: left,
                radius: radius_for(left),
            },
            Self {
                center: right,
                radius: radius_for(right),
            },
        ))
    }

    pub(crate) fn negative_within_bound(self) -> Option<bool> {
        <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius::negative_within_bound(
            RadiusPermit(()),
            self.center,
            self.radius,
        )
    }

    pub(crate) const fn parts(self) -> (V, <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius) {
        (self.center, self.radius)
    }
}

/// Read the stored radius bits without invoking a numerical assessment.
#[cfg(test)]
pub fn physical_radius_bits<V: Accumulator>(
    radius: <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius,
) -> Option<u64> {
    <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::physical_radius_bits(PolicyPermit(()), radius)
}

/// Read policy evidence as stored fields without consulting certification.
#[cfg(test)]
pub fn physical_evidence<V: Accumulator>(
    evidence: &<<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Evidence,
) -> Option<PhysicalEvidence> {
    <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::physical_evidence(PolicyPermit(()), evidence)
}

/// Visit each physically stored plateau radius without a key lookup.
#[cfg(all(test, feature = "dynamic-contour-tracking"))]
pub fn try_visit_physical_plateau_radii<C: crate::Coordinate, V: Accumulator, F, E>(
    radii: &<<V as Accumulator>::Consistency as private::SealedPolicy<V>>::PlateauRadii<C>,
    visit: F,
) -> Result<(), E>
where
    F: FnMut(crate::plateau::BasisEdge<C>, u64) -> Result<(), E>,
{
    <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::try_visit_physical_plateau_radii(
        PolicyPermit(()),
        radii,
        visit,
    )
}

pub fn image_bits<V: Accumulator>(value: V) -> Option<u64> {
    <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::image_bits(PolicyPermit(()), value)
}

pub fn exact_reconstruction<V: Accumulator>() -> bool {
    <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::exact_reconstruction(PolicyPermit(()))
}

pub fn domain_certified<V: Accumulator>(
    evidence: &<<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Evidence,
) -> bool {
    <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::domain_certified(PolicyPermit(()), evidence)
}

#[cfg(test)]
pub fn leaf_radius<V: Accumulator>(value: V) -> <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius {
    Tracked::<V>::leaf(value).parts().1
}

pub fn unavailable_radius<V: Accumulator>() -> <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius {
    <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius::unavailable(RadiusPermit(()))
}

pub fn exact_leaf<V: Accumulator>(value: V) -> Option<f64> {
    <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius::exact_leaf(RadiusPermit(()), value)
}

pub fn compare_radius<V: Accumulator>(
    left: V,
    left_radius: <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius,
    right: V,
    right_radius: <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius,
) -> Option<std::cmp::Ordering> {
    <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius::compare(
        RadiusPermit(()),
        left,
        left_radius,
        right,
        right_radius,
    )
}

pub fn assess_radius<V: Accumulator>(
    expected: V,
    expected_radius: <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius,
    actual: V,
    actual_radius: <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius,
) -> Option<ConsistencyOutcome> {
    <<V as Accumulator>::Consistency as private::SealedPolicy<V>>::Radius::assess(
        RadiusPermit(()),
        expected,
        expected_radius,
        actual,
        actual_radius,
    )
}

fn intersect_float_certificates(
    expected: (f64, FloatRadius),
    actual: (f64, FloatRadius),
    evidence: &FloatEvidence,
    stages: u64,
    kind: RelationKind,
    format: (f64, f64),
) -> Option<ConsistencyOutcome> {
    if !matches!(kind, RelationKind::Sum | RelationKind::Plateau)
        || !evidence.domain_ok
        || (matches!(kind, RelationKind::Plateau) && !evidence.plateau_history_ok)
    {
        return None;
    }
    let count = effective_count(evidence, stages)?;
    let (unit, eta) = format;
    let count_expected = interval(expected.0, count, unit, eta)?;
    let count_actual = interval(actual.0, count, unit, eta)?;
    let radius_interval = |(center, radius): (f64, FloatRadius)| {
        if !center.is_finite() || !radius.0.is_finite() || radius.0 < 0.0 {
            None
        } else {
            Some((next_down(center - radius.0).max(0.0), next_up(center + radius.0)))
        }
    };
    let radius_expected = radius_interval(expected)?;
    let radius_actual = radius_interval(actual)?;
    let overlap = |count: (f64, f64), radius: (f64, f64)| (count.0.max(radius.0), count.1.min(radius.1));
    let expected_intersection = overlap(count_expected, radius_expected);
    let actual_intersection = overlap(count_actual, radius_actual);
    // Both certificates for a side contain the same finite nonnegative
    // center, so their intersection cannot be empty.
    debug_assert!(expected_intersection.0 <= expected_intersection.1);
    debug_assert!(actual_intersection.0 <= actual_intersection.1);
    if expected_intersection.1 < actual_intersection.0 || actual_intersection.1 < expected_intersection.0 {
        Some(ConsistencyOutcome::Mismatch)
    } else if expected.0.partial_cmp(&actual.0) == Some(std::cmp::Ordering::Equal) {
        Some(ConsistencyOutcome::Equal)
    } else {
        Some(ConsistencyOutcome::WithinBound)
    }
}

#[cfg(test)]
pub fn fresh_float_evidence() -> FloatEvidence {
    let evidence = FloatEvidence::new();
    evidence.governance.store(ESTABLISHED, std::sync::atomic::Ordering::Relaxed);
    evidence
}

pub fn checked_fold<V: Accumulator>(values: impl IntoIterator<Item = V>) -> Result<(V, u64), String> {
    let mut result = V::zero();
    let mut stages = 0u64;
    for value in values {
        result = result
            .checked_add(value)
            .ok_or_else(|| "checked addition is not representable".to_string())?;
        stages = stages
            .checked_add(1)
            .ok_or_else(|| "checker stage count overflow".to_string())?;
    }
    Ok((result, stages))
}

fn next_up(value: f64) -> f64 {
    if value.is_nan() || value == f64::INFINITY {
        return value;
    }
    if value == 0.0 {
        return f64::from_bits(1);
    }
    let bits = value.to_bits();
    f64::from_bits(if value > 0.0 { bits + 1 } else { bits - 1 })
}

fn next_down(value: f64) -> f64 {
    -next_up(-value)
}

fn count_f64(count: u64) -> f64 {
    let high = u32::try_from(count >> 32).expect("high count fits u32");
    let low = u32::try_from(count & u64::from(u32::MAX)).expect("low count fits u32");
    f64::mul_add(f64::from(high), 4_294_967_296.0, f64::from(low))
}

fn interval(value: f64, count: u64, unit: f64, eta: f64) -> Option<(f64, f64)> {
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    let count_bound = next_up(count_f64(count));
    let ku = next_up(count_bound * unit);
    if ku >= 1.0 {
        return None;
    }
    let denominator = next_down(1.0 - ku);
    if denominator <= 0.0 {
        return None;
    }
    let gamma = next_up(ku / denominator);
    let allowance = next_up(next_up(count_bound * eta) / denominator);
    let lower = next_down(next_down(value - allowance) / next_up(1.0 + gamma)).max(0.0);
    let upper = next_up(next_up(value + allowance) / denominator);
    if lower.is_finite() && upper.is_finite() {
        Some((lower, upper))
    } else {
        None
    }
}

fn ieee_assess(
    expected: f64,
    actual: f64,
    evidence: &FloatEvidence,
    extra_stages: u64,
    kind: RelationKind,
    unit: f64,
    eta: f64,
) -> ConsistencyOutcome {
    if matches!(kind, RelationKind::Copy | RelationKind::CachedSumCopy) {
        if matches!(kind, RelationKind::CachedSumCopy) && expected.is_nan() && actual.is_nan() {
            return ConsistencyOutcome::Indeterminate("NaN stored aggregate".to_string());
        }
        return if expected.partial_cmp(&actual) == Some(std::cmp::Ordering::Equal) {
            ConsistencyOutcome::Equal
        } else {
            ConsistencyOutcome::Mismatch
        };
    }
    if expected.is_nan() || actual.is_nan() {
        return ConsistencyOutcome::Indeterminate("NaN operand or stored sum".to_string());
    }
    if !expected.is_finite() || !actual.is_finite() {
        return ConsistencyOutcome::Indeterminate("infinite operand or result".to_string());
    }
    if matches!(kind, RelationKind::Replay) {
        return if expected.partial_cmp(&actual) == Some(std::cmp::Ordering::Equal) {
            ConsistencyOutcome::Equal
        } else {
            ConsistencyOutcome::Mismatch
        };
    }
    if matches!(kind, RelationKind::Absorption) {
        return ConsistencyOutcome::Indeterminate("absorption changes the represented reference".to_string());
    }
    if actual < 0.0 && (!matches!(kind, RelationKind::Plateau) || evidence.plateau_history_ok) {
        return ConsistencyOutcome::Mismatch;
    }
    if !evidence.domain_ok {
        return ConsistencyOutcome::Indeterminate("signed or nonfinite own history".to_string());
    }
    if matches!(kind, RelationKind::Plateau) && !evidence.plateau_history_ok {
        return ConsistencyOutcome::Indeterminate("unsupported plateau history".to_string());
    }
    let Some(count) = effective_count(evidence, extra_stages) else {
        return ConsistencyOutcome::Indeterminate("operation count overflow".to_string());
    };
    let (Some((expected_lo, expected_hi)), Some((actual_lo, actual_hi))) =
        (interval(expected, count, unit, eta), interval(actual, count, unit, eta))
    else {
        return ConsistencyOutcome::Indeterminate(format!("numerical bound exhausted at {count} stages"));
    };
    if expected_hi < actual_lo || actual_hi < expected_lo {
        ConsistencyOutcome::Mismatch
    } else if expected.partial_cmp(&actual) == Some(std::cmp::Ordering::Equal) {
        ConsistencyOutcome::Equal
    } else {
        ConsistencyOutcome::WithinBound
    }
}

fn effective_count(evidence: &FloatEvidence, extra_stages: u64) -> Option<u64> {
    if evidence.needs_establishment() {
        return None;
    }
    let count = evidence.count?;
    let count = match crate::rounding_count::pending() {
        crate::rounding_count::PendingCount::Inactive => count,
        crate::rounding_count::PendingCount::Count(pending) => count.checked_add(pending)?,
        crate::rounding_count::PendingCount::Overflow => return None,
    };
    count.checked_add(extra_stages)
}

impl<V: Accumulator + Eq> ConsistencyPolicy<V> for Exact {}
impl<V: Accumulator> ConsistencyPolicy<V> for Opaque {}

#[doc(hidden)]
pub mod private {
    use super::{
        Accumulator, Erased, Exact, FloatEvidence, IeeeF32, IeeeF64, Opaque, RelationKind, effective_count, ieee_assess, interval,
    };
    use crate::invariants::ConsistencyOutcome;
    use crate::traits::{SignedF32, SignedF64};

    pub trait SealedPolicy<V: Accumulator> {
        #[doc(hidden)]
        type Evidence: Clone + std::fmt::Debug;
        #[doc(hidden)]
        type Radius: super::RadiusOps<V> + Clone + Copy + std::fmt::Debug + PartialEq;
        #[cfg(test)]
        fn physical_radius_bits(_: super::PolicyPermit, _: Self::Radius) -> Option<u64>;
        #[cfg(test)]
        fn physical_evidence(_: super::PolicyPermit, _: &Self::Evidence) -> Option<super::PhysicalEvidence>;
        #[cfg(all(test, feature = "dynamic-contour-tracking"))]
        fn try_visit_physical_plateau_radii<C: crate::Coordinate, F, E>(
            _: super::PolicyPermit,
            _: &Self::PlateauRadii<C>,
            _: F,
        ) -> Result<(), E>
        where
            F: FnMut(crate::plateau::BasisEdge<C>, u64) -> Result<(), E>;
        #[doc(hidden)]
        type PlateauRadii<C: crate::Coordinate>: super::RadiusMap<C, V, Self::Radius>;
        fn needs_restoration_scan(_: super::PolicyPermit) -> bool;
        fn exact_reconstruction(_: super::PolicyPermit) -> bool {
            false
        }
        fn image_bits(_: super::PolicyPermit, _: V) -> Option<u64> {
            None
        }
        fn domain_certified(_: super::PolicyPermit, _: &Self::Evidence) -> bool {
            true
        }
        fn new_evidence(_: super::PolicyPermit) -> Self::Evidence;
        fn radius_assess_allowed(_: super::PolicyPermit, _: &Self::Evidence, _: RelationKind) -> bool {
            false
        }
        fn overlap_replay_certified(_: super::PolicyPermit) -> bool {
            true
        }
        fn assess(
            _: super::PolicyPermit,
            expected: V,
            actual: V,
            evidence: &Self::Evidence,
            stages: u64,
            kind: RelationKind,
        ) -> ConsistencyOutcome;
        fn intersect_certificates(
            _: super::PolicyPermit,
            _: (V, Self::Radius),
            _: (V, Self::Radius),
            _: &Self::Evidence,
            _: u64,
            _: RelationKind,
        ) -> Option<ConsistencyOutcome> {
            None
        }
        fn bound_context(_: super::PolicyPermit, _: V, _: V, _: &Self::Evidence, _: u64, _: RelationKind) -> String {
            String::new()
        }
        fn record(_: super::PolicyPermit, evidence: &mut Self::Evidence, stages: Option<u64>);
        fn record_production_add(_: super::PolicyPermit) {}
        fn own(_: super::PolicyPermit, evidence: &mut Self::Evidence, value: V);
        fn observation(_: super::PolicyPermit, evidence: &mut Self::Evidence, stages: Option<u32>, increment: V);
        fn restore_plateau(_: super::PolicyPermit, evidence: &mut Self::Evidence, all_finite_nonnegative: bool);
        fn begin_mutation(_: super::PolicyPermit, _: &Self::Evidence) -> Option<super::GovernanceGuard> {
            None
        }
        fn entry_change(_: super::PolicyPermit, _: &mut Self::Evidence, _: Option<V>, _: Option<V>) {}
        fn governance_eligible(_: super::PolicyPermit, _: &Self::Evidence) -> bool {
            false
        }
        fn nonfinite_entries(_: super::PolicyPermit, _: &Self::Evidence) -> Option<u64> {
            None
        }
        fn withdraw_count(_: super::PolicyPermit, _: &mut Self::Evidence) {}
        fn finite_entry(_: super::PolicyPermit, _: V) -> bool {
            false
        }
        fn initialize_governance(_: super::PolicyPermit, _: &mut Self::Evidence) {}
    }

    impl<V: Accumulator + Eq> SealedPolicy<V> for Exact {
        #[cfg(test)]
        fn physical_radius_bits(_: super::PolicyPermit, _: Self::Radius) -> Option<u64> {
            None
        }
        #[cfg(test)]
        fn physical_evidence(_: super::PolicyPermit, _: &Self::Evidence) -> Option<super::PhysicalEvidence> {
            None
        }
        #[cfg(all(test, feature = "dynamic-contour-tracking"))]
        fn try_visit_physical_plateau_radii<C: crate::Coordinate, F, E>(
            _: super::PolicyPermit,
            _: &Self::PlateauRadii<C>,
            _: F,
        ) -> Result<(), E>
        where
            F: FnMut(crate::plateau::BasisEdge<C>, u64) -> Result<(), E>,
        {
            Ok(())
        }
        fn exact_reconstruction(_: super::PolicyPermit) -> bool {
            true
        }
        type Evidence = Erased;
        type Radius = Erased;
        type PlateauRadii<C: crate::Coordinate> = Erased;
        fn needs_restoration_scan(_: super::PolicyPermit) -> bool {
            false
        }
        fn new_evidence(_: super::PolicyPermit) -> Self::Evidence {
            super::erased()
        }
        fn assess(
            _: super::PolicyPermit,
            expected: V,
            actual: V,
            _evidence: &Erased,
            _: u64,
            _: RelationKind,
        ) -> ConsistencyOutcome {
            if expected == actual {
                ConsistencyOutcome::Equal
            } else {
                ConsistencyOutcome::Mismatch
            }
        }
        fn record(_: super::PolicyPermit, _evidence: &mut Erased, _: Option<u64>) {}
        fn own(_: super::PolicyPermit, _evidence: &mut Erased, _: V) {}
        fn observation(_: super::PolicyPermit, _evidence: &mut Erased, _: Option<u32>, _: V) {}
        fn restore_plateau(_: super::PolicyPermit, _evidence: &mut Erased, _: bool) {}
    }

    impl<V: Accumulator> SealedPolicy<V> for Opaque {
        #[cfg(test)]
        fn physical_radius_bits(_: super::PolicyPermit, _: Self::Radius) -> Option<u64> {
            None
        }
        #[cfg(test)]
        fn physical_evidence(_: super::PolicyPermit, _: &Self::Evidence) -> Option<super::PhysicalEvidence> {
            None
        }
        #[cfg(all(test, feature = "dynamic-contour-tracking"))]
        fn try_visit_physical_plateau_radii<C: crate::Coordinate, F, E>(
            _: super::PolicyPermit,
            _: &Self::PlateauRadii<C>,
            _: F,
        ) -> Result<(), E>
        where
            F: FnMut(crate::plateau::BasisEdge<C>, u64) -> Result<(), E>,
        {
            Ok(())
        }
        type Evidence = Erased;
        type Radius = Erased;
        type PlateauRadii<C: crate::Coordinate> = Erased;
        fn needs_restoration_scan(_: super::PolicyPermit) -> bool {
            false
        }
        fn overlap_replay_certified(_: super::PolicyPermit) -> bool {
            false
        }
        fn new_evidence(_: super::PolicyPermit) -> Self::Evidence {
            super::erased()
        }
        fn assess(
            _: super::PolicyPermit,
            expected: V,
            actual: V,
            _evidence: &Erased,
            _: u64,
            kind: RelationKind,
        ) -> ConsistencyOutcome {
            if matches!(kind, RelationKind::Copy | RelationKind::CachedSumCopy) {
                if expected.partial_cmp(&expected).is_none() || actual.partial_cmp(&actual).is_none() {
                    ConsistencyOutcome::Indeterminate("unordered copy value".to_string())
                } else if expected == actual {
                    ConsistencyOutcome::Equal
                } else {
                    ConsistencyOutcome::Mismatch
                }
            } else {
                ConsistencyOutcome::Indeterminate("opaque sum relation".to_string())
            }
        }
        fn record(_: super::PolicyPermit, _evidence: &mut Erased, _: Option<u64>) {}
        fn own(_: super::PolicyPermit, _evidence: &mut Erased, _: V) {}
        fn observation(_: super::PolicyPermit, _evidence: &mut Erased, _: Option<u32>, _: V) {}
        fn restore_plateau(_: super::PolicyPermit, _evidence: &mut Erased, _: bool) {}
    }

    macro_rules! ieee_policy {
        ($policy:ty, $value:ty, $unit:expr, $eta:expr, $scalar:expr, $bits:expr) => {
            impl SealedPolicy<$value> for $policy {
                type Evidence = FloatEvidence;
                type Radius = super::FloatRadius;
                #[cfg(test)]
                fn physical_radius_bits(_: super::PolicyPermit, radius: Self::Radius) -> Option<u64> {
                    Some(radius.0.to_bits())
                }
                #[cfg(test)]
                fn physical_evidence(_: super::PolicyPermit, evidence: &Self::Evidence) -> Option<super::PhysicalEvidence> {
                    Some(evidence.physical_fields())
                }
                #[cfg(all(test, feature = "dynamic-contour-tracking"))]
                fn try_visit_physical_plateau_radii<C: crate::Coordinate, F, E>(
                    _: super::PolicyPermit,
                    radii: &Self::PlateauRadii<C>,
                    mut visit: F,
                ) -> Result<(), E>
                where
                    F: FnMut(crate::plateau::BasisEdge<C>, u64) -> Result<(), E>,
                {
                    for (&key, radius) in &radii.0 {
                        visit(key, radius.0.to_bits())?;
                    }
                    Ok(())
                }
                type PlateauRadii<C: crate::Coordinate> = super::FloatPlateauRadii<C>;
                fn needs_restoration_scan(_: super::PolicyPermit) -> bool {
                    true
                }
                fn new_evidence(_: super::PolicyPermit) -> Self::Evidence {
                    FloatEvidence::new()
                }
                fn domain_certified(_: super::PolicyPermit, evidence: &Self::Evidence) -> bool {
                    evidence.domain_ok
                }
                fn image_bits(_: super::PolicyPermit, value: $value) -> Option<u64> {
                    Some(($bits)(value))
                }
                fn radius_assess_allowed(_: super::PolicyPermit, _: &FloatEvidence, _: RelationKind) -> bool {
                    <$value as Accumulator>::DOMAIN == crate::traits::ValueDomain::NonNegative
                }
                fn assess(
                    _: super::PolicyPermit,
                    expected: $value,
                    actual: $value,
                    evidence: &FloatEvidence,
                    stages: u64,
                    kind: RelationKind,
                ) -> ConsistencyOutcome {
                    if <$value as Accumulator>::DOMAIN == crate::traits::ValueDomain::Signed
                        && matches!(kind, RelationKind::Sum | RelationKind::Plateau)
                    {
                        return ConsistencyOutcome::Indeterminate("signed graph has no sum magnitude bound".to_string());
                    }
                    ieee_assess(
                        ($scalar)(expected),
                        ($scalar)(actual),
                        evidence,
                        stages,
                        kind,
                        $unit,
                        $eta,
                    )
                }
                fn intersect_certificates(
                    _: super::PolicyPermit,
                    expected: ($value, Self::Radius),
                    actual: ($value, Self::Radius),
                    evidence: &FloatEvidence,
                    stages: u64,
                    kind: RelationKind,
                ) -> Option<ConsistencyOutcome> {
                    if <$value as Accumulator>::DOMAIN == crate::traits::ValueDomain::NonNegative {
                        super::intersect_float_certificates(
                            (($scalar)(expected.0), expected.1),
                            (($scalar)(actual.0), actual.1),
                            evidence,
                            stages,
                            kind,
                            ($unit, $eta),
                        )
                    } else {
                        None
                    }
                }
                fn bound_context(
                    _: super::PolicyPermit,
                    expected: $value,
                    actual: $value,
                    evidence: &FloatEvidence,
                    stages: u64,
                    _: RelationKind,
                ) -> String {
                    let Some(count) = effective_count(evidence, stages) else {
                        return "count=overflow".to_string();
                    };
                    let expected_interval = interval(($scalar)(expected), count, $unit, $eta);
                    let actual_interval = interval(($scalar)(actual), count, $unit, $eta);
                    format!("count={count}, expected_interval={expected_interval:?}, actual_interval={actual_interval:?}")
                }
                fn record(_: super::PolicyPermit, evidence: &mut FloatEvidence, stages: Option<u64>) {
                    evidence.count = evidence
                        .count
                        .zip(stages)
                        .and_then(|(count, stages)| count.checked_add(stages));
                }
                fn record_production_add(_: super::PolicyPermit) {
                    crate::rounding_count::stage();
                }
                fn own(_: super::PolicyPermit, evidence: &mut FloatEvidence, value: $value) {
                    let value = ($scalar)(value);
                    if !value.is_finite() || value < 0.0 {
                        evidence.domain_ok = false;
                    }
                }
                fn observation(_: super::PolicyPermit, evidence: &mut FloatEvidence, stages: Option<u32>, increment: $value) {
                    let increment = ($scalar)(increment);
                    if stages.is_none() || !increment.is_finite() || increment < 0.0 {
                        evidence.plateau_history_ok = false;
                    }
                }
                fn restore_plateau(_: super::PolicyPermit, evidence: &mut FloatEvidence, all_finite_nonnegative: bool) {
                    if evidence.domain_ok && all_finite_nonnegative {
                        evidence.plateau_history_ok = true;
                    }
                }
                fn begin_mutation(_: super::PolicyPermit, evidence: &FloatEvidence) -> Option<super::GovernanceGuard> {
                    (<$value as Accumulator>::DOMAIN == crate::traits::ValueDomain::NonNegative)
                        .then(|| evidence.begin_mutation())
                }
                fn entry_change(_: super::PolicyPermit, evidence: &mut FloatEvidence, old: Option<$value>, new: Option<$value>) {
                    evidence.entry_change(
                        old.map(|value| ($scalar)(value).is_finite()),
                        new.map(|value| ($scalar)(value).is_finite()),
                    );
                }
                fn governance_eligible(_: super::PolicyPermit, evidence: &FloatEvidence) -> bool {
                    evidence.eligible()
                }
                fn nonfinite_entries(_: super::PolicyPermit, evidence: &FloatEvidence) -> Option<u64> {
                    evidence.nonfinite_entries
                }
                fn withdraw_count(_: super::PolicyPermit, evidence: &mut FloatEvidence) {
                    evidence.count = None;
                }
                fn finite_entry(_: super::PolicyPermit, value: $value) -> bool {
                    ($scalar)(value).is_finite()
                }
                fn initialize_governance(_: super::PolicyPermit, evidence: &mut FloatEvidence) {
                    if <$value as Accumulator>::DOMAIN == crate::traits::ValueDomain::NonNegative {
                        evidence
                            .governance
                            .store(super::ESTABLISHED, std::sync::atomic::Ordering::Relaxed);
                    } else {
                        evidence
                            .governance
                            .store(super::INELIGIBLE, std::sync::atomic::Ordering::Relaxed);
                    }
                }
            }
        };
    }

    ieee_policy!(
        IeeeF32,
        f32,
        2f64.powi(-24),
        f64::from(f32::from_bits(1)),
        f64::from,
        |value: f32| u64::from(value.to_bits())
    );
    ieee_policy!(
        IeeeF32,
        SignedF32,
        2f64.powi(-24),
        f64::from(f32::from_bits(1)),
        |value: SignedF32| f64::from(value.0),
        |value: SignedF32| u64::from(value.0.to_bits())
    );
    ieee_policy!(
        IeeeF64,
        f64,
        2f64.powi(-53),
        f64::from_bits(1),
        |value: f64| value,
        |value: f64| value.to_bits()
    );
    ieee_policy!(
        IeeeF64,
        SignedF64,
        2f64.powi(-53),
        f64::from_bits(1),
        |value: SignedF64| { value.0 },
        |value: SignedF64| value.0.to_bits()
    );
}

impl ConsistencyPolicy<f32> for IeeeF32 {}
impl ConsistencyPolicy<super::SignedF32> for IeeeF32 {}
impl ConsistencyPolicy<f64> for IeeeF64 {}
impl ConsistencyPolicy<super::SignedF64> for IeeeF64 {}
