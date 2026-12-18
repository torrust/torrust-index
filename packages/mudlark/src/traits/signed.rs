// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Signed floating value carriers for graphs.

use super::{Accumulator, Attenuatable, IeeeF32, IeeeF64, Inspectable, Proratable, Unspecified, ValueDomain};

/// A binary32 graph value admitting negative own values.
///
/// Does not implement [`Weighable`](crate::Weighable); proportional sampling and
/// `Transition::snr()` are unavailable.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SignedF32(pub f32);

/// A binary64 graph value admitting negative own values.
///
/// Does not implement [`Weighable`](crate::Weighable); proportional sampling and
/// `Transition::snr()` are unavailable.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SignedF64(pub f64);

macro_rules! signed_float {
    ($wrapper:ident, $inner:ty, $policy:ty) => {
        impl std::fmt::Display for $wrapper {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                std::fmt::Display::fmt(&self.0, formatter)
            }
        }

        impl Accumulator for $wrapper {
            type Consistency = $policy;
            type Addition = Unspecified;
            type Difference = Unspecified;
            const DOMAIN: ValueDomain = ValueDomain::Signed;

            fn zero() -> Self {
                Self(0.0)
            }
            fn add(self, other: Self) -> Self {
                crate::rounding_count::stage();
                Self(self.0 + other.0)
            }
            fn checked_add(self, other: Self) -> Option<Self> {
                Some(Self(self.0 + other.0))
            }
            fn sub(self, other: Self) -> Self {
                Self(self.0 - other.0)
            }
            fn checked_sub(self, other: Self) -> Option<Self> {
                Some(self.sub(other))
            }
        }

        impl Inspectable for $wrapper {
            fn to_f64_approx(self) -> f64 {
                <$inner as Inspectable>::to_f64_approx(self.0)
            }
            fn from_f64(value: f64) -> Self {
                Self(<$inner as Inspectable>::from_f64(value))
            }
        }

        impl Attenuatable for $wrapper {
            fn attenuate(self, factor: f64) -> Self {
                Self(<$inner as Attenuatable>::attenuate(self.0, factor))
            }
        }

        impl Proratable for $wrapper {
            fn checked_partition_half(self) -> Option<(Self, Self)> {
                let (left, right) = <$inner as Proratable>::checked_partition_half(self.0)?;
                Some((Self(left), Self(right)))
            }
            fn prorate(self, portion: u64, total: u64) -> Self {
                Self(<$inner as Proratable>::prorate(self.0, portion, total))
            }
            fn scale_by(self, ratio: f64) -> Self {
                Self(<$inner as Proratable>::scale_by(self.0, ratio))
            }
        }
    };
}

signed_float!(SignedF32, f32, IeeeF32);
signed_float!(SignedF64, f64, IeeeF64);
