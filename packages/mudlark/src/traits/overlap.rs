// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Query-local arithmetic providers for contour overlap quantities.
//!
//! A provider is selected for a query, not stored in a graph. Ledger energy
//! remains in `V`; plateau and cross-plateau energies use its carrier.

use std::fmt::Debug;

use super::{Accumulator, ExactRealisedAddition, SignedF32, SignedF64};

/// Exact arithmetic for contour overlap quantities of a ledger value type.
///
/// The ledger declares exact realised addition. `Carrier` has a commutative
/// group as its mathematical domain and represents every admitted plateau
/// energy and cross-plateau energy of every coherent graph used with this
/// provider. For a signed ledger, that sufficiency rests on an absolute-mass
/// bound; a net ledger total is not a capacity bound. The carrier itself need
/// not implement [`Accumulator`], carry graph evidence, or be `Copy`.
///
/// [`zero`](Self::zero) is the carrier's additive identity.
/// [`embed`](Self::embed) is injective, preserves represented ledger values,
/// and preserves represented ledger sums. Addition and subtraction return the
/// exact mathematical result when represented and `None` otherwise; they
/// never round, wrap, or saturate. A refusal from a supposedly sufficient
/// provider signals insufficient capacity or a broken contract.
///
/// Repeating an operation on the same operands gives the same result. Provider
/// state must not change arithmetic meaning between production and replay.
/// Native equality on defined carrier values expresses represented-value
/// equality; a diagnostic projection is not a comparator. Ordinary
/// nonrepresentability is returned as `None`, without a panic. Arbitrary
/// contract-breaking user code is outside that guarantee.
pub trait ExactOverlapCarrier<V: ExactRealisedAddition> {
    /// The signed, sufficient overlap value type.
    type Carrier: Clone + Debug + PartialEq;

    /// The carrier's additive identity.
    fn zero(&self) -> Self::Carrier;

    /// Embed a represented ledger value without changing its value.
    fn embed(&self, value: V) -> Option<Self::Carrier>;

    /// Add in the carrier, refusing an unrepresentable result.
    fn checked_add(&self, left: &Self::Carrier, right: &Self::Carrier) -> Option<Self::Carrier>;

    /// Subtract in the carrier, refusing an unrepresentable result.
    fn checked_sub(&self, left: &Self::Carrier, right: &Self::Carrier) -> Option<Self::Carrier>;
}

/// Rounded binary floating arithmetic for contour overlap quantities.
///
/// Ledger values are binary floating values. `Carrier` is a signed binary
/// floating type that represents each ledger value exactly on entry.
/// [`zero`](Self::zero) is its additive identity, and
/// [`embed`](Self::embed) introduces no conversion error. Addition and
/// subtraction perform the documented binary floating operations. Infinity
/// is a valid result. Undefined arithmetic is represented by NaN or `None`,
/// never by a fabricated finite result or invalid stored-graph state.
///
/// Repeating the same operation on the same operands gives the same result;
/// provider state cannot alter arithmetic meaning between production and
/// replay. Native equality on defined values expresses represented-value
/// equality; NaN is an undefined result, not a value to certify by equality.
/// Every defined carrier value equals itself. If an operation returns `Some`
/// for undefined arithmetic, that value is NaN and unequal to itself, so
/// replay can recognise it.
/// A diagnostic projection is not a comparator. Ordinary unavailable
/// arithmetic returns `None` without panicking; arbitrary contract-breaking
/// user code is outside that guarantee.
pub trait RoundedOverlapCarrier<V: Accumulator> {
    /// The signed binary floating overlap value type.
    type Carrier: Clone + Debug + PartialEq;

    /// The carrier's additive identity.
    fn zero(&self) -> Self::Carrier;

    /// Embed a represented ledger value without entry conversion error.
    fn embed(&self, value: V) -> Option<Self::Carrier>;

    /// Perform carrier addition, returning NaN or `None` if undefined.
    fn checked_add(&self, left: &Self::Carrier, right: &Self::Carrier) -> Option<Self::Carrier>;

    /// Perform carrier subtraction, returning NaN or `None` if undefined.
    fn checked_sub(&self, left: &Self::Carrier, right: &Self::Carrier) -> Option<Self::Carrier>;
}

/// Exact `i128` overlap arithmetic for unsigned ledgers through `u64`.
///
/// The conservative width bound is `w + ceil(log2(N + 1)) + 1` for ledger
/// width `w` and resolution `N`. Even the full `u32` resolution parameter
/// gives at most 97 bits for `u64`, below the 128 signed bits available here.
/// This convenience does not cover unrestricted `u128` ledgers.
#[derive(Clone, Copy, Debug, Default)]
pub struct I128Overlap;

macro_rules! exact_unsigned_overlap {
    ($($ledger:ty),+ $(,)?) => {
        $(
            impl ExactOverlapCarrier<$ledger> for I128Overlap {
                type Carrier = i128;

                fn zero(&self) -> Self::Carrier {
                    0
                }

                fn embed(&self, value: $ledger) -> Option<Self::Carrier> {
                    Some(i128::from(value))
                }

                fn checked_add(&self, left: &Self::Carrier, right: &Self::Carrier) -> Option<Self::Carrier> {
                    left.checked_add(*right)
                }

                fn checked_sub(&self, left: &Self::Carrier, right: &Self::Carrier) -> Option<Self::Carrier> {
                    left.checked_sub(*right)
                }
            }
        )+
    };
}

exact_unsigned_overlap!(u8, u16, u32, u64);

/// Rounded `f64` overlap arithmetic for built-in and signed-wrapper floats.
///
/// Binary32 and binary64 values embed exactly in binary64. Undefined
/// operations yield NaN; infinity remains a valid result.
#[derive(Clone, Copy, Debug, Default)]
pub struct F64Overlap;

macro_rules! rounded_float_overlap {
    ($ledger:ty, $value:expr) => {
        impl RoundedOverlapCarrier<$ledger> for F64Overlap {
            type Carrier = f64;

            fn zero(&self) -> Self::Carrier {
                0.0
            }

            fn embed(&self, value: $ledger) -> Option<Self::Carrier> {
                Some(($value)(value))
            }

            fn checked_add(&self, left: &Self::Carrier, right: &Self::Carrier) -> Option<Self::Carrier> {
                Some(left + right)
            }

            fn checked_sub(&self, left: &Self::Carrier, right: &Self::Carrier) -> Option<Self::Carrier> {
                Some(left - right)
            }
        }
    };
}

rounded_float_overlap!(f32, f64::from);
rounded_float_overlap!(f64, |value: f64| value);
rounded_float_overlap!(SignedF32, |value: SignedF32| f64::from(value.0));
rounded_float_overlap!(SignedF64, |value: SignedF64| value.0);
