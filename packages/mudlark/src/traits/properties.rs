// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Optional semantic properties of existing accumulator operations.
//!
//! Properties assert laws without changing the base contract of any
//! operation. Addition and difference properties are derived from accumulator
//! law associations; the other properties remain direct implementations.
//! Graph operations do not yet require these traits (ADR-M-046, DC-046-6).

use super::{Accumulator, ExactCancellativeAddition, ExactRepresentedDifference, Proratable};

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

/// Asserts exact realised addition on represented values.
///
/// Mathematical addition is associative, commutative and cancellative, and
/// [`Accumulator::zero`] is its identity. Realised addition gives the exact
/// mathematical result when representable; checked addition refuses other
/// results. Successful replacement under this and the represented-difference
/// law establishes the mathematical current sum; another refold order may
/// still encounter an unrepresentable intermediate. This does not imply represented closure, nonnegativity, a usable
/// difference, exact sharing or current stored aggregates.
///
/// The trait is derived from [`Accumulator::Addition`]; it cannot be
/// implemented independently.
///
/// # Examples
///
/// ```
/// use torrust_mudlark::ExactRealisedAddition;
/// fn accepts_exact_addition<V: ExactRealisedAddition>() {}
/// accepts_exact_addition::<u64>();
/// ```
pub trait ExactRealisedAddition: Accumulator<Addition = ExactCancellativeAddition> {}

impl<T: Accumulator<Addition = ExactCancellativeAddition>> ExactRealisedAddition for T {}

/// Asserts exact represented difference under an exact-addition premise.
///
/// For represented `a` and `b`, if a represented `d` satisfying `a + d = b`
/// exists, `b.checked_sub(a)` returns that unique `d`; otherwise it returns
/// `None`. The premise is exact realised addition on represented values.
/// This assertion adds no subtraction method and does not change
/// [`Accumulator::checked_sub`]. It is derived from the difference-law
/// association, and the type must separately declare exact addition before
/// a stored replacement can use the two laws together.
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
///
/// A custom type cannot implement the derived trait by hand. This complete
/// carrier already receives the implementation from its law declaration:
///
/// ```compile_fail,E0119
/// use torrust_mudlark::{Accumulator, ExactDifference, ExactCancellativeAddition,
///     ExactRepresentedDifference, Opaque, ValueDomain};
/// #[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
/// struct Local(u8);
/// impl Accumulator for Local {
///     type Consistency = Opaque;
///     type Addition = ExactCancellativeAddition;
///     type Difference = ExactRepresentedDifference;
///     const DOMAIN: ValueDomain = ValueDomain::NonNegative;
///     fn zero() -> Self { Self(0) }
///     fn add(self, rhs: Self) -> Self { Self(self.0 + rhs.0) }
///     fn checked_add(self, rhs: Self) -> Option<Self> { self.0.checked_add(rhs.0).map(Self) }
///     fn sub(self, rhs: Self) -> Self { Self(self.0 - rhs.0) }
///     fn checked_sub(self, rhs: Self) -> Option<Self> { self.0.checked_sub(rhs.0).map(Self) }
/// }
/// impl ExactDifference for Local {} // E0119: blanket implementation conflicts.
/// ```
///
/// An unspecified declaration cannot claim the derived trait either:
///
/// ```compile_fail,E0271
/// use torrust_mudlark::{Accumulator, ExactDifference, Opaque, Unspecified, ValueDomain};
/// #[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
/// struct Local(u8);
/// impl Accumulator for Local {
///     type Consistency = Opaque;
///     type Addition = Unspecified;
///     type Difference = Unspecified;
///     const DOMAIN: ValueDomain = ValueDomain::NonNegative;
///     fn zero() -> Self { Self(0) }
///     fn add(self, rhs: Self) -> Self { Self(self.0 + rhs.0) }
///     fn checked_add(self, rhs: Self) -> Option<Self> { self.0.checked_add(rhs.0).map(Self) }
///     fn sub(self, rhs: Self) -> Self { Self(self.0 - rhs.0) }
///     fn checked_sub(self, rhs: Self) -> Option<Self> { self.0.checked_sub(rhs.0).map(Self) }
/// }
/// impl ExactDifference for Local {} // E0271: difference law does not satisfy the bound.
/// ```
///
/// Selecting an exact consistency policy does not supply an arithmetic law:
///
/// ```compile_fail,E0271
/// use torrust_mudlark::{Accumulator, Exact, ExactDifference, Unspecified, ValueDomain};
/// #[derive(Clone, Copy, Debug, Default, Eq, PartialEq, PartialOrd)]
/// struct Local(u8);
/// impl Accumulator for Local {
///     type Consistency = Exact;
///     type Addition = Unspecified;
///     type Difference = Unspecified;
///     const DOMAIN: ValueDomain = ValueDomain::NonNegative;
///     fn zero() -> Self { Self(0) }
///     fn add(self, rhs: Self) -> Self { Self(self.0 + rhs.0) }
///     fn checked_add(self, rhs: Self) -> Option<Self> { self.0.checked_add(rhs.0).map(Self) }
///     fn sub(self, rhs: Self) -> Self { Self(self.0 - rhs.0) }
///     fn checked_sub(self, rhs: Self) -> Option<Self> { self.0.checked_sub(rhs.0).map(Self) }
/// }
/// fn needs_difference<T: ExactDifference>() {}
/// needs_difference::<Local>();
/// ```
pub trait ExactDifference: Accumulator<Difference = ExactRepresentedDifference> {}

impl<T: Accumulator<Difference = ExactRepresentedDifference>> ExactDifference for T {}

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
            impl BoundedShare for $ty {}
        )+
    };
}

impl_unsigned_properties!(u8, u16, u32, u64, u128);
