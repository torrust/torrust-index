// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Library-owned declarations about represented arithmetic (ADR-M-046, DC-046-6).

use super::Accumulator;

mod private {
    use super::Accumulator;

    pub trait AdditionReplacement {
        const EXACT: bool;

        fn checked_replacement<V: Accumulator<Addition = Self>>(prior: V, old: V, new: V) -> Option<V>
        where
            Self: Sized;
    }

    pub trait DifferenceReplacement {
        const EXACT: bool;

        fn checked_replacement<V: Accumulator<Difference = Self>>(prior: V, old: V, new: V) -> Option<V>
        where
            Self: Sized;
    }
}

/// No optional arithmetic assertion is made.
///
/// A custom carrier can declare neither law, one law, or both, independently
/// of its numerical consistency policy:
///
/// ```
/// use torrust_mudlark::{Accumulator, ExactCancellativeAddition,
///     ExactDifference, ExactRealisedAddition, ExactRepresentedDifference, Opaque, Unspecified, ValueDomain};
/// macro_rules! carrier {
///     ($name:ident, $addition:ty, $difference:ty) => {
///         #[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
///         struct $name(u8);
///         impl Accumulator for $name {
///             type Consistency = Opaque;
///             type Addition = $addition;
///             type Difference = $difference;
///             const DOMAIN: ValueDomain = ValueDomain::NonNegative;
///             fn zero() -> Self { Self(0) }
///             fn add(self, rhs: Self) -> Self { Self(self.0.checked_add(rhs.0).unwrap()) }
///             fn checked_add(self, rhs: Self) -> Option<Self> { self.0.checked_add(rhs.0).map(Self) }
///             fn sub(self, rhs: Self) -> Self { Self(self.0.checked_sub(rhs.0).unwrap()) }
///             fn checked_sub(self, rhs: Self) -> Option<Self> { self.0.checked_sub(rhs.0).map(Self) }
///         }
///     };
/// }
/// carrier!(General, Unspecified, Unspecified);
/// carrier!(AdditionOnly, ExactCancellativeAddition, Unspecified);
/// carrier!(Qualified, ExactCancellativeAddition, ExactRepresentedDifference);
/// fn exact<T: ExactRealisedAddition + ExactDifference>() {}
/// exact::<Qualified>();
/// assert_eq!(General::zero().add(General(2)), General(2));
/// assert_eq!(AdditionOnly::zero().add(AdditionOnly(2)), AdditionOnly(2));
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Unspecified;

/// Addition is exact whenever its mathematical result is representable.
///
/// The mathematical operation is associative and commutative, has
/// [`Accumulator::zero`] as an identity, and is cancellative even for
/// mathematical values outside the represented set. Checked addition refuses
/// unrepresentable results rather than rounding, saturating or wrapping them.
/// Finite folds may be regrouped when every required intermediate is
/// representable. A successful replacement under both exact laws establishes
/// the mathematical current sum even when a different refold order cannot
/// represent an intermediate. This declaration says nothing about represented closure,
/// sign, order, subtraction, sharing or the currency of stored aggregates.
///
/// # Examples
///
/// ```
/// use torrust_mudlark::{Accumulator, ExactCancellativeAddition};
/// fn has_exact_addition<V: Accumulator<Addition = ExactCancellativeAddition>>() {}
/// has_exact_addition::<u64>();
/// ```
#[derive(Clone, Copy, Debug)]
pub struct ExactCancellativeAddition;

/// Represented subtraction satisfies [`ExactDifference`](super::ExactDifference).
///
/// This declaration does not imply exact addition. A checked replacement
/// requires both law declarations. Its fallback fold may still refuse when an
/// intermediate is unrepresentable.
///
/// # Examples
///
/// ```
/// use torrust_mudlark::{Accumulator, ExactRepresentedDifference};
/// fn has_exact_difference<V: Accumulator<Difference = ExactRepresentedDifference>>() {}
/// has_exact_difference::<u64>();
/// ```
#[derive(Clone, Copy, Debug)]
pub struct ExactRepresentedDifference;

/// Sealed choices for the addition law of an [`Accumulator`].
///
/// Implementors choose a library type; they cannot add a law type.
///
/// # Examples
///
/// ```
/// use torrust_mudlark::{AdditionLaw, ExactCancellativeAddition, Unspecified};
/// fn accepted<L: AdditionLaw>() {}
/// accepted::<Unspecified>();
/// accepted::<ExactCancellativeAddition>();
/// ```
///
/// A library law type must be used for the association:
///
/// ```compile_fail,E0277
/// use torrust_mudlark::{Accumulator, Opaque, Unspecified, ValueDomain};
/// #[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
/// struct Local(u8);
/// impl Accumulator for Local {
///     type Consistency = Opaque;
///     type Addition = u8; // E0277: u8 is not an AdditionLaw.
///     type Difference = Unspecified;
///     const DOMAIN: ValueDomain = ValueDomain::NonNegative;
///     fn zero() -> Self { Self(0) }
///     fn add(self, rhs: Self) -> Self { Self(self.0 + rhs.0) }
///     fn checked_add(self, rhs: Self) -> Option<Self> { self.0.checked_add(rhs.0).map(Self) }
///     fn sub(self, rhs: Self) -> Self { Self(self.0 - rhs.0) }
///     fn checked_sub(self, rhs: Self) -> Option<Self> { self.0.checked_sub(rhs.0).map(Self) }
/// }
/// # fn main() {}
/// ```
pub trait AdditionLaw: private::AdditionReplacement {}

/// Sealed choices for the represented-difference law of an [`Accumulator`].
///
/// # Examples
///
/// ```
/// use torrust_mudlark::{DifferenceLaw, ExactRepresentedDifference, Unspecified};
/// fn accepted<L: DifferenceLaw>() {}
/// accepted::<Unspecified>();
/// accepted::<ExactRepresentedDifference>();
/// ```
pub trait DifferenceLaw: private::DifferenceReplacement {}

impl private::AdditionReplacement for Unspecified {
    const EXACT: bool = false;

    fn checked_replacement<V: Accumulator<Addition = Self>>(_: V, _: V, _: V) -> Option<V> {
        None
    }
}

impl private::AdditionReplacement for ExactCancellativeAddition {
    const EXACT: bool = true;

    fn checked_replacement<V: Accumulator<Addition = Self>>(prior: V, old: V, new: V) -> Option<V> {
        <V::Difference as private::DifferenceReplacement>::checked_replacement(prior, old, new)
    }
}

impl private::DifferenceReplacement for Unspecified {
    const EXACT: bool = false;

    fn checked_replacement<V: Accumulator<Difference = Self>>(_: V, _: V, _: V) -> Option<V> {
        None
    }
}

impl private::DifferenceReplacement for ExactRepresentedDifference {
    const EXACT: bool = true;

    fn checked_replacement<V: Accumulator<Difference = Self>>(prior: V, old: V, new: V) -> Option<V> {
        prior.checked_sub(old)?.checked_add(new)
    }
}

impl AdditionLaw for Unspecified {}
impl AdditionLaw for ExactCancellativeAddition {}
impl DifferenceLaw for Unspecified {}
impl DifferenceLaw for ExactRepresentedDifference {}

/// Whether the carrier declares exact realised addition. Numerical consistency
/// policy does not supply this arithmetic premise.
pub const fn exact_addition_declared<V: Accumulator>() -> bool {
    <V::Addition as private::AdditionReplacement>::EXACT
}

/// Whether checked subtraction declares the represented exact-difference law.
pub const fn exact_difference_declared<V: Accumulator>() -> bool {
    <V::Difference as private::DifferenceReplacement>::EXACT
}

/// Attempt an exact stored replacement when both laws are declared.
///
/// `None` also covers unrepresentable intermediate arithmetic; callers then
/// fold authoritative current parts instead of inferring a scalar change.
#[cfg(any(test, feature = "dynamic-contour-tracking"))]
pub fn checked_replacement<V: Accumulator>(prior: V, old: V, new: V) -> Option<V> {
    <V::Addition as private::AdditionReplacement>::checked_replacement(prior, old, new)
}
