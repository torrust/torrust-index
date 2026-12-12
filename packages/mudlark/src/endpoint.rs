// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

use std::cmp::Ordering;

use crate::Coordinate;

/// An exclusive boundary in a coordinate domain.
///
/// `AboveMax` is the finite boundary immediately beyond the largest
/// unsigned coordinate. It is distinct from `Value(C::MAX)`.
///
/// # Examples
///
/// ```
/// use torrust_mudlark::Endpoint;
/// assert!(Endpoint::AboveMax > Endpoint::Value(u8::MAX));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Endpoint<C> {
    /// A boundary representable as a coordinate.
    Value(C),
    /// The boundary beyond the maximum unsigned coordinate.
    AboveMax,
}

impl<C: Eq> Eq for Endpoint<C> {}

impl<C: Ord> Ord for Endpoint<C> {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Value(left), Self::Value(right)) => left.cmp(right),
            (Self::Value(_), Self::AboveMax) => Ordering::Less,
            (Self::AboveMax, Self::Value(_)) => Ordering::Greater,
            (Self::AboveMax, Self::AboveMax) => Ordering::Equal,
        }
    }
}

impl<C: std::fmt::Display> std::fmt::Display for Endpoint<C> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Value(value) => write!(formatter, "Value({value})"),
            Self::AboveMax => formatter.write_str("AboveMax"),
        }
    }
}

impl<C: PartialOrd> PartialOrd for Endpoint<C> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        match (self, other) {
            (Self::Value(left), Self::Value(right)) => left.partial_cmp(right),
            (Self::Value(_), Self::AboveMax) => Some(Ordering::Less),
            (Self::AboveMax, Self::Value(_)) => Some(Ordering::Greater),
            (Self::AboveMax, Self::AboveMax) => Some(Ordering::Equal),
        }
    }
}

impl<C> Endpoint<C> {
    /// Returns the representable boundary, if there is one.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::Endpoint;
    /// assert_eq!(Endpoint::Value(8u8).value(), Some(8));
    /// assert_eq!(Endpoint::<u8>::AboveMax.value(), None);
    /// ```
    pub fn value(self) -> Option<C> {
        match self {
            Self::Value(value) => Some(value),
            Self::AboveMax => None,
        }
    }
}

impl<C: Coordinate> Endpoint<C> {
    /// Tests membership in the half-open interval beginning at `start`.
    ///
    /// NaN never belongs to an interval.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::Endpoint;
    /// assert!(Endpoint::AboveMax.contains_from(254u8, 255));
    /// assert!(!Endpoint::Value(128u8).contains_from(0, 128));
    /// ```
    pub fn contains_from(self, start: C, x: C) -> bool {
        if start.is_nan() || x.is_nan() || !matches!(x.partial_cmp(&start), Some(Ordering::Equal | Ordering::Greater)) {
            return false;
        }
        match self {
            Self::Value(end) => !end.is_nan() && x < end,
            Self::AboveMax => true,
        }
    }
}

impl<C: Coordinate> Endpoint<C> {
    /// Approximate numerical projection for diagnostics only.
    pub(crate) fn to_f64(self) -> f64 {
        match self {
            Self::Value(value) => value.to_f64(),
            Self::AboveMax => 2.0_f64.powi(i32::try_from(C::BITS).expect("coordinate resolution exceeds i32")),
        }
    }

    /// Total order used internally for validated contour boundaries.
    pub(crate) fn total_cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Value(left), Self::Value(right)) => left.total_cmp(right),
            (Self::Value(_), Self::AboveMax) => Ordering::Less,
            (Self::AboveMax, Self::Value(_)) => Ordering::Greater,
            (Self::AboveMax, Self::AboveMax) => Ordering::Equal,
        }
    }
}
