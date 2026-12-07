// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Optional semantic properties of existing accumulator operations.
//!
//! Implementing a property asserts its laws; it does not change the base
//! contract of any operation. Graph operations do not require these traits.

use super::{Accumulator, Proratable};

/// Asserts a nonnegative mathematical domain with a compatible total order.
///
/// The mathematical domain has a total order compatible with addition and
/// satisfies P0, P2, P4 and P5 of §§IDEA M-2.2–2.3: addition is closed and
/// commutative, zero is least and is an identity, and addition is associative.
/// Every admitted represented value is nonnegative, and realised comparison
/// agrees with the mathematical order on represented values. The represented
/// set need not be closed under addition.
///
/// This is an assertion by the implementing type, independent of its
/// numerical consistency policy.
///
/// # Examples
///
/// ```
/// use torrust_mudlark::NonnegativeOrder;
/// fn admits_nonnegative_order<T: NonnegativeOrder>(value: T) -> T { value }
/// assert_eq!(admits_nonnegative_order(3u64), 3);
/// ```
pub trait NonnegativeOrder: Accumulator {}

/// Asserts exact represented difference when realised addition is exact.
///
/// For represented `a` and `b`, if a represented `d` satisfying `a + d = b`
/// exists, `b.checked_sub(a)` returns that unique `d`; otherwise it returns
/// `None`. The premise is exact realised addition on represented values.
/// This assertion adds no subtraction method and does not change
/// [`Accumulator::checked_sub`].
///
/// # Examples
///
/// ```
/// use torrust_mudlark::{Accumulator, ExactDifference};
/// fn difference<T: ExactDifference>(a: T, b: T) -> Option<T> {
///     <T as Accumulator>::checked_sub(b, a)
/// }
/// assert_eq!(difference(2u64, 5u64), Some(3));
/// assert_eq!(difference(5u64, 2u64), None);
/// ```
pub trait ExactDifference: Accumulator {}

/// Asserts that nonamplifying shares stay between zero and their input.
///
/// Under [`NonnegativeOrder`], a finite nonnegative `x` and `0 <= p <= t`
/// with `t > 0` yield a realised `x.prorate(p, t)` between zero and `x`.
/// The same bound holds for `x.scale_by(r)` when `r` is in `[0, 1]`.
/// This assertion adds no operation and leaves [`Proratable`] unchanged.
///
/// # Examples
///
/// ```
/// use torrust_mudlark::{BoundedShare, Proratable};
/// fn half<T: BoundedShare>(value: T) -> T { value.prorate(1, 2) }
/// assert_eq!(half(8u64), 4);
/// ```
pub trait BoundedShare: Proratable + NonnegativeOrder {}

macro_rules! impl_unsigned_properties {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl NonnegativeOrder for $ty {}
            impl ExactDifference for $ty {}
            impl BoundedShare for $ty {}
        )+
    };
}

impl_unsigned_properties!(u8, u16, u32, u64, u128);
