// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

use std::cmp::Ordering;

/// An exclusive boundary in a coordinate domain.
///
/// `AboveMax` is the finite boundary immediately beyond the largest
/// unsigned coordinate. It is distinct from `Value(C::MAX)`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Endpoint<C> {
    /// A boundary representable as a coordinate.
    Value(C),
    /// The boundary beyond the maximum unsigned coordinate.
    AboveMax,
}

impl<C: Eq> Eq for Endpoint<C> {}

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
    pub fn value(self) -> Option<C> {
        match self {
            Self::Value(value) => Some(value),
            Self::AboveMax => None,
        }
    }
}
