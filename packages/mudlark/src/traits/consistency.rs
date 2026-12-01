// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Library-selected value consistency policies and sign domains.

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
pub trait ConsistencyPolicy<V: Accumulator>: private::SealedPolicy<V> {}

/// Native, checked equality for an exact accumulator.
#[derive(Clone, Copy, Debug, Default)]
pub struct Exact;

/// Count-based IEEE binary32 assessment.
#[derive(Clone, Copy, Debug, Default)]
pub struct IeeeF32;

/// Count-based IEEE binary64 assessment.
#[derive(Clone, Copy, Debug, Default)]
pub struct IeeeF64;

/// Copy checks without sum certification.
#[derive(Clone, Copy, Debug, Default)]
pub struct Opaque;

/// Internal scope of a numerical relation.
#[derive(Clone, Copy, Debug)]
pub enum RelationKind {
    Sum,
    Plateau,
    Copy,
    CachedSumCopy,
    Replay,
}

/// Lifetime evidence for an IEEE graph.
#[derive(Clone, Debug)]
pub struct FloatEvidence {
    pub count: Option<u64>,
    pub domain_ok: bool,
    pub plateau_history_ok: bool,
}

impl Default for FloatEvidence {
    fn default() -> Self {
        Self {
            count: Some(0),
            domain_ok: true,
            plateau_history_ok: true,
        }
    }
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

pub mod private {
    use super::{
        Accumulator, Exact, FloatEvidence, IeeeF32, IeeeF64, Opaque, RelationKind, effective_count, ieee_assess, interval,
    };
    use crate::invariants::ConsistencyOutcome;
    use crate::traits::{SignedF32, SignedF64};

    pub trait SealedPolicy<V: Accumulator> {
        type Evidence: Clone + std::fmt::Debug + Default;
        const NEEDS_RESTORATION_SCAN: bool;
        fn assess(expected: V, actual: V, evidence: &Self::Evidence, stages: u64, kind: RelationKind) -> ConsistencyOutcome;
        fn bound_context(_: V, _: V, _: &Self::Evidence, _: u64, _: RelationKind) -> String {
            String::new()
        }
        fn record(evidence: &mut Self::Evidence, stages: Option<u64>);
        fn own(evidence: &mut Self::Evidence, value: V);
        fn observation(evidence: &mut Self::Evidence, stages: Option<u32>, increment: V);
        fn restore_plateau(evidence: &mut Self::Evidence, all_finite_nonnegative: bool);
    }

    impl<V: Accumulator + Eq> SealedPolicy<V> for Exact {
        type Evidence = ();
        const NEEDS_RESTORATION_SCAN: bool = false;
        fn assess(expected: V, actual: V, _evidence: &(), _: u64, _: RelationKind) -> ConsistencyOutcome {
            if expected == actual {
                ConsistencyOutcome::Equal
            } else {
                ConsistencyOutcome::Mismatch
            }
        }
        fn record(_evidence: &mut (), _: Option<u64>) {}
        fn own(_evidence: &mut (), _: V) {}
        fn observation(_evidence: &mut (), _: Option<u32>, _: V) {}
        fn restore_plateau(_evidence: &mut (), _: bool) {}
    }

    impl<V: Accumulator> SealedPolicy<V> for Opaque {
        type Evidence = ();
        const NEEDS_RESTORATION_SCAN: bool = false;
        fn assess(expected: V, actual: V, _evidence: &(), _: u64, kind: RelationKind) -> ConsistencyOutcome {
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
        fn record(_evidence: &mut (), _: Option<u64>) {}
        fn own(_evidence: &mut (), _: V) {}
        fn observation(_evidence: &mut (), _: Option<u32>, _: V) {}
        fn restore_plateau(_evidence: &mut (), _: bool) {}
    }

    macro_rules! ieee_policy {
        ($policy:ty, $value:ty, $unit:expr, $eta:expr, $scalar:expr) => {
            impl SealedPolicy<$value> for $policy {
                type Evidence = FloatEvidence;
                const NEEDS_RESTORATION_SCAN: bool = true;
                fn assess(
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
                fn bound_context(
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
                fn record(evidence: &mut FloatEvidence, stages: Option<u64>) {
                    evidence.count = evidence
                        .count
                        .zip(stages)
                        .and_then(|(count, stages)| count.checked_add(stages));
                }
                fn own(evidence: &mut FloatEvidence, value: $value) {
                    let value = ($scalar)(value);
                    if !value.is_finite() || value < 0.0 {
                        evidence.domain_ok = false;
                    }
                }
                fn observation(evidence: &mut FloatEvidence, stages: Option<u32>, increment: $value) {
                    let increment = ($scalar)(increment);
                    if stages.is_none() || !increment.is_finite() || increment < 0.0 {
                        evidence.plateau_history_ok = false;
                    }
                }
                fn restore_plateau(evidence: &mut FloatEvidence, all_finite_nonnegative: bool) {
                    if evidence.domain_ok && all_finite_nonnegative {
                        evidence.plateau_history_ok = true;
                    }
                }
            }
        };
    }

    ieee_policy!(IeeeF32, f32, 2f64.powi(-24), f64::from(f32::from_bits(1)), f64::from);
    ieee_policy!(
        IeeeF32,
        SignedF32,
        2f64.powi(-24),
        f64::from(f32::from_bits(1)),
        |value: SignedF32| f64::from(value.0)
    );
    ieee_policy!(IeeeF64, f64, 2f64.powi(-53), f64::from_bits(1), |value: f64| value);
    ieee_policy!(IeeeF64, SignedF64, 2f64.powi(-53), f64::from_bits(1), |value: SignedF64| {
        value.0
    });
}

impl ConsistencyPolicy<f32> for IeeeF32 {}
impl ConsistencyPolicy<super::SignedF32> for IeeeF32 {}
impl ConsistencyPolicy<f64> for IeeeF64 {}
impl ConsistencyPolicy<super::SignedF64> for IeeeF64 {}
