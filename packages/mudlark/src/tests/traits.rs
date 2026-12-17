// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Crate-level tests for the **public trait contracts** defined in
//! the `traits` module (Surface 2 — Film).
//!
//! Each trait (`Coordinate`, `Accumulator`, `Inspectable`, `Proratable`,
//! `Attenuatable`, `Weighable`, `Rng`, `Observation`, `ScalableObservation`)
//! is exercised across every concrete type that implements it (`u8`,
//! `u16`, `u64`, `u128`, `f32`, `f64`).  The tests verify identity
//! elements, boundary conditions, round-trip consistency, expected
//! panics on overflow / unsupported operations, and cross-type
//! accumulation / scaling introduced by the `Observation` blanket
//! impls.
//!
//! # Test index
//!
//! ## Coordinate
//!
//! | Test | Focus |
//! |------|-------|
//! | [`u64_zero`] | `zero()` returns 0 for `u64` and `u8` |
//! | [`u64_domain_end`] | tagged domain end for `u64` |
//! | [`u128_domain_end_full`] | full-width `u128` boundary |
//! | [`tagged_boundaries_are_hash_keys`] | integer endpoint and extent tags remain distinct in hash sets |
//! | [`u64_midpoint`] | integer midpoint and final depth |
//! | [`f64_midpoint`] | floating-point midpoint |
//! | [`f32_midpoint`] | `f32` midpoint |
//! | [`u64_width`] | `width(lo, hi)` for unsigned intervals |
//! | [`f64_width`] | `width(lo, hi)` for `f64` |
//! | [`u64_final_midpoint_absent`] | integer finality |
//! | [`f64_final_midpoint_absent`] | float finality |
//! | [`f32_final_midpoint_absent`] | float finality |
//! | [`u64_from_u64`] | `from_u64` identity for `u64` and narrowing for `u8` |
//! | [`f64_from_u64`] | `from_u64` conversion to `f64` |
//! | [`u64_next_value`] | `next_value` increments by 1 |
//! | [`f64_next_value_panics`] | `next_value` panics for `f64` (unsupported) |
//! | [`f32_next_value_panics`] | `next_value` panics for `f32` (unsupported) |
//! | [`u64_to_f64`] | `to_f64` exact conversion from `u64` |
//! | [`f64_to_f64`] | `to_f64` identity for `f64` |
//! | [`u64_is_nan`] | integers are never NaN |
//! | [`f64_is_nan`] | `f64::NAN` detected, normal values not |
//! | [`u64_total_cmp`] | total ordering for `u64` |
//! | [`f64_total_cmp`] | total ordering for `f64`, NaN sorts after +∞ |
//!
//! ## Accumulator
//!
//! | Test | Focus |
//! |------|-------|
//! | [`u64_accumulator_zero_add`] | `zero()` identity and `add` for `u64` |
//! | [`f64_accumulator_zero_add`] | `add` and `zero` identity for `f64` |
//! | [`signed_values_display_in_budget_runner`] | signed wrappers satisfy diagnostic runner formatting |
//! | [`u64_sub`] | basic unsigned subtraction |
//! | [`u8_sub`] | `u8` subtraction |
//! | [`f64_sub`] | floating-point subtraction |
//! | [`f32_sub`] | `f32` subtraction |
//! | [`sub_mirrors_add`] | `sub(add(a, b), b) == a` round-trip |
//! | [`checked_sub_reports_integer_underflow_and_float_nan`] | checked subtraction matches each type's arithmetic |
//! | [`u64_sub_underflow_panics`] | underflow panics in debug builds |
//! | [`u64_add_overflow_panics`] | overflow panics in debug builds |
//! | [`unsigned_arithmetic_properties`] | optional property bounds and checked difference on unsigned types |
//! | [`declared_arithmetic_laws_select_replacement`] | Qualified, addition-only, difference-only and unspecified declarations select checked replacement or fresh folding under ADR-M-046 DC-046-6 |
//! | [`sparse_exact_remainder_requires_a_current_fold`] | A qualified sparse carrier can refuse a missing intermediate while the ordered new fold succeeds |
//!
//! ## Inspectable
//!
//! | Test | Focus |
//! |------|-------|
//! | [`u64_to_f64_approx`] | approximate `f64` conversion for `u64` |
//! | [`f64_to_f64_approx`] | identity approximation for `f64` |
//! | [`f32_to_f64_approx`] | `f32` → `f64` widening |
//! | [`u64_from_f64_round_trip`] | `from_f64` with truncation semantics |
//! | [`f64_from_f64_identity`] | `from_f64` identity for `f64` |
//!
//! ## Proratable
//!
//! | Test | Focus |
//! |------|-------|
//! | [`u64_prorate`] | proportional split including zero-portion and zero-total edges |
//! | [`f64_prorate`] | floating-point proportional split |
//! | [`checked_partition_half_preserves_integer_mass_and_float_halves`] | exact odd shares and rounded IEEE halves, including infinities |
//! | [`u64_scale_by`] | `scale_by` with factors 0.0, 0.25, and 1.0 |
//! | [`f64_scale_by`] | `f64::scale_by` identity and quarter |
//!
//! ## Attenuatable
//!
//! | Test | Focus |
//! |------|-------|
//! | [`u64_attenuate_four_regimes`] | annihilation / attenuation / identity / amplification |
//! | [`f64_attenuate_four_regimes`] | same four regimes for `f64` |
//! | [`f32_attenuate_zero_guard`] | `0 × ∞` and `v × 0` both return 0.0 (no NaN) |
//!
//! ## Weighable
//!
//! | Test | Focus |
//! |------|-------|
//! | [`u64_weight`] | `weight()` converts `u64` to `f64` |
//! | [`f64_weight`] | `weight()` identity for `f64` |
//! | [`f32_weight`] | `weight()` widens `f32` to `f64` |
//!
//! ## Rng
//!
//! | Test | Focus |
//! |------|-------|
//! | [`fixed_rng_returns_value`] | `FixedRng` always returns the same value |
//! | [`seq_rng_cycles`] | `SeqRng` cycles through its sequence |
//! | [`test_lcg_rng_in_range`] | LCG output stays within `[0, 1)` over 100 draws |
//!
//! ## Observation / `ScalableObservation`
//!
//! | Test | Focus |
//! |------|-------|
//! | [`same_type_accumulate`] | blanket `Observation<V> for V` accumulate |
//! | [`cross_type_f64_to_u16`] | `f64 → u16` accumulate (truncation) and scale |
//! | [`cross_type_f64_to_u64`] | `f64 → u64` accumulate and scale |
//! | [`cross_type_f32_to_u16`] | `f32 → u16` accumulate and scale |
//! | [`cross_type_f64_to_f32`] | `f64 → f32` accumulate and scale |
//! | [`observation_total_zero_edge`] | accumulate on zero, scale by zero |

use crate::testing::{FixedRng, Plan, SeqRng, TestLcgRng, run_budget_checked};
use crate::traits::Coordinate;
use crate::{
    Accumulator, Attenuatable, BoundedShare, Config, Endpoint, ExactCancellativeAddition, ExactDifference, ExactRealisedAddition,
    ExactRepresentedDifference, Extent, Inspectable, NonnegativeOrder, Observation, Opaque, Proratable, Rng, ScalableObservation,
    SignedF32, SignedF64, Unspecified, ValueDomain, Weighable,
};

#[test]
fn unsigned_arithmetic_properties() {
    fn check<T: NonnegativeOrder + ExactRealisedAddition + ExactDifference + BoundedShare>(
        zero: T,
        low: T,
        high: T,
        difference: T,
    ) {
        assert_eq!(<T as Accumulator>::checked_sub(high, low), Some(difference));
        assert_eq!(<T as Accumulator>::checked_sub(low, low), Some(zero));
        assert_eq!(<T as Accumulator>::checked_sub(low, high), None);
    }

    check(0u8, 2, 5, 3);
    check(0u16, 2, 5, 3);
    check(0u32, 2, 5, 3);
    check(0u64, 2, 5, 3);
    check(0u128, 2, 5, 3);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
struct Qualified(u8);

impl Accumulator for Qualified {
    type Consistency = Opaque;
    type Addition = ExactCancellativeAddition;
    type Difference = ExactRepresentedDifference;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;

    fn zero() -> Self {
        Self(0)
    }
    fn add(self, other: Self) -> Self {
        Self(self.0.checked_add(other.0).expect("test addition is representable"))
    }
    fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }
    fn sub(self, other: Self) -> Self {
        Self(self.0.checked_sub(other.0).expect("test subtraction is representable"))
    }
    fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
struct AdditionOnly(u8);

impl Accumulator for AdditionOnly {
    type Consistency = Opaque;
    type Addition = ExactCancellativeAddition;
    type Difference = Unspecified;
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

#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
struct DifferenceOnly(u8);

impl Accumulator for DifferenceOnly {
    type Consistency = Opaque;
    type Addition = Unspecified;
    type Difference = ExactRepresentedDifference;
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

#[test]
fn declared_arithmetic_laws_select_replacement() {
    fn qualified<T: ExactRealisedAddition + ExactDifference>() {}
    qualified::<Qualified>();
    assert_eq!(
        crate::traits::checked_replacement(Qualified(10), Qualified(3), Qualified(5)),
        Some(Qualified(12))
    );
    assert_eq!(
        crate::traits::checked_replacement(Qualified(255), Qualified(3), Qualified(5)),
        None
    );
    assert_eq!(
        crate::traits::checked_replacement(AdditionOnly(10), AdditionOnly(3), AdditionOnly(5)),
        None
    );
    assert_eq!(
        crate::traits::checked_replacement(DifferenceOnly(10), DifferenceOnly(3), DifferenceOnly(5)),
        None
    );
    assert_eq!(crate::traits::checked_replacement(10.0f64, 3.0, 5.0), None);
    assert_eq!(<Qualified as Accumulator>::zero().add(Qualified(8)), Qualified(8));
    assert_eq!(Qualified(2).add(Qualified(5)), Qualified(5).add(Qualified(2)));
    assert_eq!(
        Qualified(7).add(Qualified(8)).add(Qualified(9)),
        Qualified(7).add(Qualified(8).add(Qualified(9)))
    );
    assert_eq!(Qualified(8).checked_sub(Qualified(3)), Some(Qualified(5)));
    assert_eq!(Qualified(3).checked_sub(Qualified(8)), None);
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, PartialOrd)]
pub(super) struct SparseExact(pub(super) u8);

fn sparse_represented(value: u8) -> bool {
    matches!(value, 0 | 1 | 2 | 3 | 4 | 5 | 7 | 8 | 11)
}

impl Accumulator for SparseExact {
    type Consistency = crate::Exact;
    type Addition = ExactCancellativeAddition;
    type Difference = ExactRepresentedDifference;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;

    fn zero() -> Self {
        Self(0)
    }
    fn add(self, other: Self) -> Self {
        self.checked_add(other).expect("test sum is represented")
    }
    fn checked_add(self, other: Self) -> Option<Self> {
        self.0
            .checked_add(other.0)
            .filter(|&value| sparse_represented(value))
            .map(Self)
    }
    fn sub(self, other: Self) -> Self {
        self.checked_sub(other).expect("test difference is represented")
    }
    fn checked_sub(self, other: Self) -> Option<Self> {
        self.0
            .checked_sub(other.0)
            .filter(|&value| sparse_represented(value))
            .map(Self)
    }
}

impl Inspectable for SparseExact {
    fn to_f64_approx(self) -> f64 {
        f64::from(self.0)
    }

    fn from_f64(value: f64) -> Self {
        [0u8, 1, 2, 3, 4, 5, 7, 8, 11]
            .into_iter()
            .find(|&candidate| f64::from(candidate).to_bits() == value.to_bits())
            .map(Self)
            .expect("test value has a sparse representation")
    }
}

#[test]
fn sparse_exact_remainder_requires_a_current_fold() {
    let old = [SparseExact(1), SparseExact(3), SparseExact(3)]
        .into_iter()
        .fold(SparseExact::zero(), Accumulator::add);
    let new = [SparseExact(5), SparseExact(3), SparseExact(3)]
        .into_iter()
        .fold(SparseExact::zero(), Accumulator::add);
    assert_eq!(old, SparseExact(7));
    assert_eq!(new, SparseExact(11));
    assert_eq!(crate::traits::checked_replacement(old, SparseExact(1), SparseExact(5)), None);
    assert_eq!(
        crate::traits::consistency::checked_fold([SparseExact(1), SparseExact(3), SparseExact(3)])
            .unwrap()
            .0,
        old
    );
    assert!(crate::traits::consistency::checked_fold([SparseExact(3), SparseExact(3), SparseExact(1)]).is_err());
    assert_eq!(
        crate::traits::consistency::checked_fold([SparseExact(5), SparseExact(3), SparseExact(3)])
            .unwrap()
            .0,
        new
    );
    assert!(crate::traits::consistency::checked_fold([SparseExact(3), SparseExact(3), SparseExact(5)]).is_err());
}

// ── Coordinate tests ────────────────────────────────────────

#[test]
fn u64_zero() {
    assert_eq!(<u64 as Coordinate>::zero(), 0);
    assert_eq!(<u8 as Coordinate>::zero(), 0);
}

#[test]
fn u64_domain_end() {
    assert_eq!(<u64 as Coordinate>::domain_end(32), Endpoint::Value(1u64 << 32));
    assert_eq!(<u64 as Coordinate>::domain_end(64), Endpoint::AboveMax);
}

#[test]
fn u128_domain_end_full() {
    assert_eq!(<u128 as Coordinate>::domain_end(128), Endpoint::AboveMax);
    assert_eq!(<u128 as Coordinate>::domain_end(64), Endpoint::Value(1u128 << 64));
}

#[test]
fn tagged_boundaries_are_hash_keys() {
    let endpoints = std::collections::HashSet::from([Endpoint::Value(u8::MAX), Endpoint::AboveMax]);
    assert_eq!(endpoints.len(), 2);
    assert!(endpoints.contains(&Endpoint::AboveMax));
    let extents = std::collections::HashSet::from([Extent::Value(u8::MAX), Extent::Full]);
    assert_eq!(extents.len(), 2);
    assert!(extents.contains(&Extent::Full));
}

#[test]
fn signed_values_display_in_budget_runner() {
    assert_eq!(SignedF32(1.5).to_string(), "1.5");
    assert_eq!(SignedF64(-2.25).to_string(), "-2.25");
    let config32 = Config {
        split_threshold: SignedF32(5.0),
        depth_create: 3,
        depth_evict: 6,
        budget: None,
        alpha_relax: 0.75,
        bounded_eviction: true,
    };
    let plan32 = Plan::new().observe(42u64, SignedF32(1.0));
    let _graph32 = run_budget_checked::<u64, SignedF32, 8>(config32, &plan32, 10, 1);
    let config64 = Config {
        split_threshold: SignedF64(5.0),
        depth_create: 3,
        depth_evict: 6,
        budget: None,
        alpha_relax: 0.75,
        bounded_eviction: true,
    };
    let plan64 = Plan::new().observe(42u64, SignedF64(1.0));
    let _graph64 = run_budget_checked::<u64, SignedF64, 8>(config64, &plan64, 10, 1);
}

#[test]
fn u64_midpoint() {
    assert_eq!(<u64 as Coordinate>::midpoint(0, 0, 3), Some(4));
    assert_eq!(<u64 as Coordinate>::midpoint(4, 1, 3), Some(6));
    assert_eq!(<u64 as Coordinate>::midpoint(0, 3, 3), None);
}

#[test]
fn f64_midpoint() {
    assert_eq!(<f64 as Coordinate>::midpoint(0.0, 0, 3), Some(4.0));
}

#[test]
fn f32_midpoint() {
    assert_eq!(<f32 as Coordinate>::midpoint(0.0, 0, 3), Some(4.0));
}

#[test]
fn u64_width() {
    assert_eq!(<u64 as Coordinate>::width(10, Endpoint::Value(42)), Extent::Value(32));
    assert_eq!(<u64 as Coordinate>::width(0, Endpoint::AboveMax), Extent::Full);
}

#[test]
fn f64_width() {
    assert_eq!(<f64 as Coordinate>::width(1.0, Endpoint::Value(5.0)), Extent::Value(4.0));
}

#[test]
fn u64_final_midpoint_absent() {
    assert_eq!(<u64 as Coordinate>::midpoint(3, 4, 4), None);
}

#[test]
fn f64_final_midpoint_absent() {
    assert_eq!(<f64 as Coordinate>::midpoint(0.0, 52, 52), None);
}

#[test]
fn f32_final_midpoint_absent() {
    assert_eq!(<f32 as Coordinate>::midpoint(0.0, 23, 23), None);
}

#[test]
fn u64_from_u64() {
    assert_eq!(u64::from_u64(42), 42u64);
    assert_eq!(u8::from_u64(255), 255u8);
}

#[test]
fn f64_from_u64() {
    assert!((f64::from_u64(100) - 100.0).abs() < f64::EPSILON);
}

#[test]
fn u64_next_value() {
    assert_eq!(0u64.next_value(), Endpoint::Value(1));
    assert_eq!(41u64.next_value(), Endpoint::Value(42));
}

#[test]
#[should_panic(expected = "not supported for f64")]
fn f64_next_value_panics() {
    let _ = 1.0f64.next_value();
}

#[test]
#[should_panic(expected = "not supported for f32")]
fn f32_next_value_panics() {
    let _ = 1.0f32.next_value();
}

#[test]
fn u64_to_f64() {
    assert!((42u64.to_f64() - 42.0).abs() < f64::EPSILON);
}

#[test]
#[allow(clippy::approx_constant)]
fn f64_to_f64() {
    assert!((3.14f64.to_f64() - 3.14).abs() < f64::EPSILON);
}

#[test]
fn u64_is_nan() {
    assert!(!0u64.is_nan());
    assert!(!u64::MAX.is_nan());
}

#[test]
fn f64_is_nan() {
    assert!(!0.0f64.is_nan());
    assert!(f64::NAN.is_nan());
}

#[test]
fn u64_total_cmp() {
    assert_eq!(5u64.total_cmp(&10), std::cmp::Ordering::Less);
    assert_eq!(10u64.total_cmp(&10), std::cmp::Ordering::Equal);
    assert_eq!(10u64.total_cmp(&5), std::cmp::Ordering::Greater);
}

#[test]
fn f64_total_cmp() {
    assert_eq!(1.0f64.total_cmp(&2.0), std::cmp::Ordering::Less);
    assert_eq!(1.0f64.total_cmp(&1.0), std::cmp::Ordering::Equal);
    // NaN sorts after +∞.
    assert_eq!(f64::NAN.total_cmp(&f64::INFINITY), std::cmp::Ordering::Greater);
}

// ── Accumulator tests ───────────────────────────────────────

#[test]
fn u64_accumulator_zero_add() {
    assert_eq!(<u64 as Accumulator>::zero(), 0);
    assert_eq!(u64::add(3, 5), 8);
    // Identity: add(a, zero) == a.
    assert_eq!(u64::add(42, 0), 42);
}

#[test]
fn f64_accumulator_zero_add() {
    assert!((f64::add(1.5, 2.5) - 4.0).abs() < f64::EPSILON);
    assert!((f64::add(42.0, 0.0) - 42.0).abs() < f64::EPSILON);
}

#[test]
fn u64_sub() {
    assert_eq!(u64::sub(10, 3), 7);
    assert_eq!(u64::sub(5, 5), 0);
}

#[test]
fn u8_sub() {
    assert_eq!(u8::sub(200, 55), 145);
}

#[test]
fn f64_sub() {
    assert!((f64::sub(4.5, 1.5) - 3.0).abs() < f64::EPSILON);
    assert!((f64::sub(1.0, 1.0)).abs() < f64::EPSILON);
}

#[test]
fn f32_sub() {
    assert!((f32::sub(10.0, 3.5) - 6.5).abs() < f32::EPSILON);
}

#[test]
fn sub_mirrors_add() {
    // For all types: add then sub recovers original.
    assert_eq!(u64::sub(u64::add(42, 8), 8), 42);
    assert!((f64::sub(f64::add(3.125, 2.0), 2.0) - 3.125).abs() < f64::EPSILON);
}

#[test]
fn checked_sub_reports_integer_underflow_and_float_nan() {
    assert_eq!(<u64 as Accumulator>::checked_sub(10, 3), Some(7));
    assert_eq!(<u64 as Accumulator>::checked_sub(3, 10), None);
    assert!(
        <f64 as Accumulator>::checked_sub(f64::INFINITY, f64::INFINITY)
            .expect("float subtraction is representable")
            .is_nan()
    );
}

#[test]
#[should_panic(expected = "attempt to subtract with overflow")]
fn u64_sub_underflow_panics() {
    let _ = u64::sub(3, 10);
}

#[test]
#[should_panic(expected = "attempt to add with overflow")]
fn u64_add_overflow_panics() {
    let _ = u64::add(u64::MAX, 1);
}

// ── Inspectable tests ───────────────────────────────────────

#[test]
fn u64_to_f64_approx() {
    assert!((42u64.to_f64_approx() - 42.0).abs() < f64::EPSILON);
    assert!((0u64.to_f64_approx()).abs() < f64::EPSILON);
}

#[test]
#[allow(clippy::approx_constant)]
fn f64_to_f64_approx() {
    assert!((3.14f64.to_f64_approx() - 3.14).abs() < f64::EPSILON);
}

#[test]
fn f32_to_f64_approx() {
    assert!((1.5f32.to_f64_approx() - 1.5).abs() < f64::EPSILON);
}

#[test]
fn u64_from_f64_round_trip() {
    assert_eq!(u64::from_f64(42.0), 42);
    // Truncation: fractional part dropped.
    assert_eq!(u64::from_f64(99.9), 99);
}

#[test]
#[allow(clippy::approx_constant)]
fn f64_from_f64_identity() {
    assert!((f64::from_f64(3.14) - 3.14).abs() < f64::EPSILON);
}

// ── Proratable tests ────────────────────────────────────────

#[test]
fn u64_prorate() {
    // 100 × (3/4) = 75.
    assert_eq!(u64::prorate(100, 3, 4), 75);
    // 100 × (1/3) = 33 (truncated).
    assert_eq!(u64::prorate(100, 1, 3), 33);
    // Full portion returns original.
    assert_eq!(u64::prorate(100, 4, 4), 100);
    // Zero portion returns zero.
    assert_eq!(u64::prorate(100, 0, 4), 0);
    // Edge: total = 0.
    assert_eq!(u64::prorate(100, 5, 0), 0);
}

#[test]
fn f64_prorate() {
    let p = f64::prorate(100.0, 3, 4);
    assert!((p - 75.0).abs() < 1e-10);
    assert!((f64::prorate(100.0, 0, 4)).abs() < f64::EPSILON);
    assert!((f64::prorate(100.0, 5, 0)).abs() < f64::EPSILON);
}

#[test]
fn checked_partition_half_preserves_integer_mass_and_float_halves() {
    assert_eq!(11u64.checked_partition_half(), Some((5, 6)));
    let wide = u128::MAX;
    let (left, right) = wide.checked_partition_half().unwrap();
    assert_eq!((left, right), (wide / 2, wide - wide / 2));
    assert_eq!(left + right, wide);
    for value in [11.0f32, f32::INFINITY] {
        let (left, right) = value.checked_partition_half().unwrap();
        assert_eq!(left, value.prorate(1, 2));
        assert_eq!(right, left);
        let (signed_left, signed_right) = SignedF32(value).checked_partition_half().unwrap();
        assert_eq!((signed_left.0, signed_right.0), (left, right));
    }
    for value in [f32::NEG_INFINITY, -0.0f32] {
        let expected = value.prorate(1, 2).to_bits();
        let (left, right) = value.checked_partition_half().unwrap();
        assert_eq!((left.to_bits(), right.to_bits()), (expected, expected));
        let (signed_left, signed_right) = SignedF32(value).checked_partition_half().unwrap();
        assert_eq!((signed_left.0.to_bits(), signed_right.0.to_bits()), (expected, expected));
    }
    let (left, right) = f32::NAN.checked_partition_half().unwrap();
    assert!(left.is_nan() && right.is_nan(), "binary32 NaN remains a rounded half");
    let (signed_left, signed_right) = SignedF32(f32::NAN).checked_partition_half().unwrap();
    assert!(
        signed_left.0.is_nan() && signed_right.0.is_nan(),
        "signed binary32 NaN remains a rounded half"
    );

    for value in [11.0f64, f64::INFINITY] {
        let (left, right) = value.checked_partition_half().unwrap();
        assert_eq!(left, value.prorate(1, 2));
        assert_eq!(right, left);
        let (signed_left, signed_right) = SignedF64(value).checked_partition_half().unwrap();
        assert_eq!((signed_left.0, signed_right.0), (left, right));
    }
    for value in [f64::NEG_INFINITY, -0.0f64] {
        let expected = value.prorate(1, 2).to_bits();
        let (left, right) = value.checked_partition_half().unwrap();
        assert_eq!((left.to_bits(), right.to_bits()), (expected, expected));
        let (signed_left, signed_right) = SignedF64(value).checked_partition_half().unwrap();
        assert_eq!((signed_left.0.to_bits(), signed_right.0.to_bits()), (expected, expected));
    }
    let (left, right) = f64::NAN.checked_partition_half().unwrap();
    assert!(left.is_nan() && right.is_nan(), "binary64 NaN remains a rounded half");
    let (signed_left, signed_right) = SignedF64(f64::NAN).checked_partition_half().unwrap();
    assert!(
        signed_left.0.is_nan() && signed_right.0.is_nan(),
        "signed binary64 NaN remains a rounded half"
    );
}

#[test]
fn u64_scale_by() {
    assert_eq!(100u64.scale_by(0.25), 25);
    assert_eq!(100u64.scale_by(1.0), 100);
    assert_eq!(100u64.scale_by(0.0), 0);
}

#[test]
fn f64_scale_by() {
    assert!((100.0f64.scale_by(0.25) - 25.0).abs() < f64::EPSILON);
    assert!((100.0f64.scale_by(1.0) - 100.0).abs() < f64::EPSILON);
}

// ── Attenuatable tests ──────────────────────────────────────

#[test]
fn u64_attenuate_four_regimes() {
    // Annihilation: factor = 0.
    assert_eq!(100u64.attenuate(0.0), 0);
    // Attenuation: factor in (0, 1).
    assert_eq!(100u64.attenuate(0.5), 50);
    // Identity: factor = 1.
    assert_eq!(100u64.attenuate(1.0), 100);
    // Amplification: factor > 1.
    assert_eq!(100u64.attenuate(2.0), 200);
}

#[test]
fn f64_attenuate_four_regimes() {
    assert!((100.0f64.attenuate(0.0)).abs() < f64::EPSILON);
    assert!((100.0f64.attenuate(0.5) - 50.0).abs() < f64::EPSILON);
    assert!((100.0f64.attenuate(1.0) - 100.0).abs() < f64::EPSILON);
    assert!((100.0f64.attenuate(2.0) - 200.0).abs() < f64::EPSILON);
}

#[test]
fn f32_attenuate_zero_guard() {
    // Both the zero-self and zero-factor guards return 0.0 (not NaN).
    assert!((0.0f32.attenuate(f64::INFINITY)).abs() < f32::EPSILON);
    assert!((100.0f32.attenuate(0.0)).abs() < f32::EPSILON);
}

// ── Weighable tests ─────────────────────────────────────────

#[test]
fn u64_weight() {
    assert!((42u64.weight() - 42.0).abs() < f64::EPSILON);
    assert!((0u64.weight()).abs() < f64::EPSILON);
}

#[test]
#[allow(clippy::approx_constant)]
fn f64_weight() {
    assert!((3.14f64.weight() - 3.14).abs() < f64::EPSILON);
}

#[test]
fn f32_weight() {
    assert!((1.5f32.weight() - 1.5).abs() < f64::EPSILON);
}

// ── Rng trait tests ─────────────────────────────────────────

#[test]
fn fixed_rng_returns_value() {
    let mut rng = FixedRng(0.42);
    assert!((rng.next_f64() - 0.42).abs() < f64::EPSILON);
    // Deterministic: same value again.
    assert!((rng.next_f64() - 0.42).abs() < f64::EPSILON);
}

#[test]
fn seq_rng_cycles() {
    let mut rng = SeqRng::new(vec![0.1, 0.9]);
    assert!((rng.next_f64() - 0.1).abs() < f64::EPSILON);
    assert!((rng.next_f64() - 0.9).abs() < f64::EPSILON);
    // Wraps around.
    assert!((rng.next_f64() - 0.1).abs() < f64::EPSILON);
}

#[test]
fn test_lcg_rng_in_range() {
    let mut rng = TestLcgRng(12345);
    for _ in 0..100 {
        let v = rng.next_f64();
        assert!((0.0..1.0).contains(&v), "LCG produced {v} outside [0, 1)");
    }
}

// ── Observation tests ───────────────────────────────────────

#[test]
fn same_type_accumulate() {
    // Blanket impl: V is Observation<V>.
    assert_eq!(<u64 as Observation<u64>>::accumulate(10, 5), 15);
    let r = <f64 as Observation<f64>>::accumulate(1.5, 2.5);
    assert!((r - 4.0).abs() < f64::EPSILON);
}

// Same-type `scale` no longer exists on `Observation` — factored
// into `ScalableObservation` (ADR-M-032 surface assignment test).
// The blanket `Observation<V> for V` does not impl
// `ScalableObservation` because `decay()` uses
// `Attenuatable::attenuate` directly (ADR-M-024).

#[test]
fn cross_type_f64_to_u16() {
    // 100 + 3.7 = 103.7 → truncates to 103.
    assert_eq!(<f64 as Observation<u16>>::accumulate(100, 3.7), 103);
    // 100 × 0.5 = 50.0 → 50.
    assert_eq!(<f64 as ScalableObservation<u16>>::scale(100, 0.5), 50);
}

#[test]
fn cross_type_f64_to_u64() {
    assert_eq!(<f64 as Observation<u64>>::accumulate(10, 5.9), 15);
    assert_eq!(<f64 as ScalableObservation<u64>>::scale(100, 0.75), 75);
}

#[test]
fn cross_type_f32_to_u16() {
    assert_eq!(<f32 as Observation<u16>>::accumulate(10, 3.2_f32), 13);
    assert_eq!(<f32 as ScalableObservation<u16>>::scale(100, 0.5_f32), 50);
}

#[test]
fn cross_type_f64_to_f32() {
    let result = <f64 as Observation<f32>>::accumulate(1.0_f32, 0.5_f64);
    assert!((result - 1.5_f32).abs() < f32::EPSILON);
    let scaled = <f64 as ScalableObservation<f32>>::scale(10.0_f32, 0.25_f64);
    assert!((scaled - 2.5_f32).abs() < f32::EPSILON);
}

#[test]
fn observation_total_zero_edge() {
    // f64 accumulate on zero.
    assert_eq!(<f64 as Observation<u64>>::accumulate(0, 5.0), 5);
    // Scale by zero.
    assert_eq!(<f64 as ScalableObservation<u64>>::scale(100, 0.0), 0);
}
