// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

use crate::Coordinate;

/// The exact width of an interval in a coordinate domain.
///
/// `Full` is the width of the entire unsigned coordinate domain.
///
/// # Examples
///
/// ```
/// use torrust_mudlark::{Coordinate, Extent};
/// assert_eq!(<u8 as Coordinate>::width(0, torrust_mudlark::Endpoint::AboveMax), Extent::Full);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Extent<C> {
    /// A width representable as a coordinate.
    Value(C),
    /// The full width of an unsigned coordinate domain.
    Full,
}

impl<C: Eq> Eq for Extent<C> {}

impl<C: std::fmt::Display> std::fmt::Display for Extent<C> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Value(value) => write!(formatter, "Value({value})"),
            Self::Full => formatter.write_str("Full"),
        }
    }
}

impl<C> Extent<C> {
    /// Returns the representable width, if there is one.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::Extent;
    /// assert_eq!(Extent::Value(4u8).value(), Some(4));
    /// assert_eq!(Extent::<u8>::Full.value(), None);
    /// ```
    pub fn value(self) -> Option<C> {
        match self {
            Self::Value(value) => Some(value),
            Self::Full => None,
        }
    }
}

impl<C: Coordinate> Extent<C> {
    /// Projects an exact width to `f64` for numerical calculations.
    ///
    /// The projection may round wide integer distances.
    ///
    /// # Panics
    ///
    /// Panics if the coordinate resolution exceeds the exponent range of `i32`.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::Extent;
    /// assert_eq!(Extent::<u8>::Full.to_f64(), 256.0);
    /// assert_eq!(Extent::Value(4u8).to_f64(), 4.0);
    /// ```
    pub fn to_f64(self) -> f64 {
        match self {
            Self::Value(value) => value.to_f64(),
            Self::Full => 2.0_f64.powi(i32::try_from(C::BITS).expect("coordinate resolution exceeds i32")),
        }
    }
}
