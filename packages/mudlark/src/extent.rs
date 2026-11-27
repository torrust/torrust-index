// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

/// The exact width of an interval in a coordinate domain.
///
/// `Full` is the width of the entire unsigned coordinate domain.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Extent<C> {
    /// A width representable as a coordinate.
    Value(C),
    /// The full width of an unsigned coordinate domain.
    Full,
}

impl<C: Eq> Eq for Extent<C> {}

impl<C> Extent<C> {
    /// Returns the representable width, if there is one.
    pub fn value(self) -> Option<C> {
        match self {
            Self::Value(value) => Some(value),
            Self::Full => None,
        }
    }
}
