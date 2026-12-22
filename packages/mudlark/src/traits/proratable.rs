// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

use super::Accumulator;

/// Fractional subdivision for range queries and wavelet reconstruction.
///
/// # Summary
///
/// Sub-trait of [`Accumulator`] that adds proportional scaling.
/// Required by [`GvGraph::range_sum`](crate::GvGraph::range_sum) for
/// partial-overlap pro-rating (§IDEA M-5.5.2) and by
/// [`Pewei::reconstruct`](crate::Pewei::reconstruct) for
/// energy-conserving wavelet reconstruction.  Without this bound,
/// those methods are compile errors.
///
/// # Analogy
///
/// In the silver halide model ([ADR-M-032]), when a densitometer
/// aperture partially overlaps a grain, the measured density is
/// pro-rated by the overlap fraction.  `Proratable` encodes this
/// capability: given a total value and a fractional portion, compute
/// the proportional contribution.
///
/// # Contract
///
/// [`prorate`](Self::prorate) returns [`zero()`](Accumulator::zero)
/// when `total == 0`. Integer impls truncate toward zero; the `u128`
/// impl decomposes a nonamplifying ratio before multiplication so a
/// representable result does not require a wider intermediate. Float
/// impls use native arithmetic.
///
/// Unsigned [`scale_by`](Self::scale_by) results are capped at the
/// input when the ratio is between zero and one, inclusive. The cap
/// prevents float conversion from amplifying a nonamplifying share;
/// it does not make the share exact.
///
/// # Implementations
///
/// All built-in types (`u8`–`u128`, `f32`, `f64`) implement
/// `Proratable`.
///
/// # Examples
///
/// ```
/// use torrust_mudlark::Proratable;
///
/// // Pro-rate: 100 × (3 / 4) = 75 for integers (truncating).
/// assert_eq!(100u64.prorate(3, 4), 75);
///
/// // Full portion returns the original value.
/// assert_eq!(100u64.prorate(4, 4), 100);
///
/// // Zero portion returns zero.
/// assert_eq!(100u64.prorate(0, 4), 0);
///
/// // scale_by with a floating-point ratio.
/// assert_eq!(100u64.scale_by(0.25), 25);
/// ```
///
/// In context — `Proratable` enables range queries on a `GvGraph`:
///
/// ```
/// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
/// # use torrust_mudlark::{CheckedConfig, GvGraph};
/// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
/// g.observe(50, 10u64).unwrap();
/// g.observe(150, 20u64).unwrap();
///
/// let total = g.ready().unwrap().range_sum(..);
/// assert_eq!(total, 30);
///
/// // Sub-range containing only the first observation's region.
/// let partial = g.ready().unwrap().range_sum(0..128);
/// assert!(partial > 0);
/// ```
///
/// # References
///
/// - [ADR-M-032] — Three-surface visibility model
///
/// [ADR-M-032]: https://github.com/torrust/torrust-index/blob/develop/packages/mudlark/adr/032-three-surface-model.md
pub trait Proratable: Accumulator {
    /// Pro-rate: `self × (portion / total)`.
    ///
    /// Integer impls truncate toward zero, using `u128` intermediates
    /// or quotient and remainder for `u128` nonamplifying ratios. Float
    /// impls use native arithmetic.
    /// Callers must keep `portion <= total`; larger portions can overflow
    /// an integer implementation and are outside the proportional-share contract.
    /// Returns `zero()` when `total == 0`.
    #[must_use]
    fn prorate(self, portion: u64, total: u64) -> Self;

    /// Partition a background into geometric left and right contributions.
    ///
    /// The provided implementation takes the existing half-share and obtains
    /// the right contribution by checked subtraction. Built-in unsigned
    /// values therefore place an odd unit on the right. Built-in floats
    /// override this method to return two copies of their rounded half,
    /// including for infinite values.
    ///
    /// `None` means this chosen operation cannot represent both parts; it
    /// does not establish that no other mathematical partition exists.
    /// Exact custom implementations returning a pair must realise
    /// `left + right = self`, with nonnegative parts in a nonnegative domain.
    /// Rounded implementations document their subdivision. An overriding
    /// implementation returns the geometric left part first. A custom rounded
    /// carrier retaining this default can obtain an undefined right part for
    /// an infinite input and should override it if its prior halving needs
    /// preservation. This operation adds no optional arithmetic-property
    /// requirement and does not infer a property from consistency policy.
    /// User arithmetic panics are not caught.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::Proratable;
    /// assert_eq!(11u64.checked_partition_half(), Some((5, 6)));
    /// assert_eq!(f64::INFINITY.checked_partition_half(), Some((f64::INFINITY, f64::INFINITY)));
    /// ```
    #[must_use]
    fn checked_partition_half(self) -> Option<(Self, Self)> {
        let left = self.prorate(1, 2);
        let right = self.checked_sub(left)?;
        Some((left, right))
    }

    /// Scale by a floating-point ratio.
    ///
    /// Used by range-query overlap calculation where the overlap
    /// fraction is already computed as `f64`.
    #[must_use]
    fn scale_by(self, ratio: f64) -> Self;
}

// ── Unsigned integer implementations ────────────────────────────────

macro_rules! impl_proratable_uint {
    ($($ty:ty),+) => {$(
        impl Proratable for $ty {
            #[inline]
            #[allow(clippy::cast_possible_truncation, clippy::cast_lossless)]
            fn prorate(self, portion: u64, total: u64) -> Self {
                if total == 0 { return <Self as Accumulator>::zero(); }
                if Self::BITS == u128::BITS && portion <= total {
                    // self = q * total + r. Each product fits u128 when
                    // portion <= total, even if self * portion does not.
                    let value = self as u128;
                    let portion = u128::from(portion);
                    let total = u128::from(total);
                    let (q, r) = (value / total, value % total);
                    return (q * portion + r * portion / total) as Self;
                }
                ((self as u128) * (portion as u128) / (total as u128)) as Self
            }

            #[inline]
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_lossless, clippy::cast_precision_loss)]
            fn scale_by(self, ratio: f64) -> Self {
                let scaled = (self as f64 * ratio) as Self;
                if (0.0..=1.0).contains(&ratio) {
                    scaled.min(self)
                } else {
                    scaled
                }
            }
        }
    )+};
}

impl_proratable_uint!(u8, u16, u32, u64, u128);

// ── Floating-point implementations ──────────────────────────────────

impl Proratable for f32 {
    #[inline]
    fn checked_partition_half(self) -> Option<(Self, Self)> {
        let half = self.prorate(1, 2);
        Some((half, half))
    }

    #[inline]
    #[allow(clippy::cast_precision_loss)]
    fn prorate(self, portion: u64, total: u64) -> Self {
        if total == 0 {
            return <Self as Accumulator>::zero();
        }
        self * (portion as Self / total as Self)
    }

    #[inline]
    #[allow(clippy::cast_possible_truncation)]
    fn scale_by(self, ratio: f64) -> Self {
        (f64::from(self) * ratio) as Self
    }
}

impl Proratable for f64 {
    #[inline]
    fn checked_partition_half(self) -> Option<(Self, Self)> {
        let half = self.prorate(1, 2);
        Some((half, half))
    }

    #[inline]
    #[allow(clippy::cast_precision_loss)]
    fn prorate(self, portion: u64, total: u64) -> Self {
        if total == 0 {
            return <Self as Accumulator>::zero();
        }
        self * (portion as Self / total as Self)
    }

    #[inline]
    fn scale_by(self, ratio: f64) -> Self {
        self * ratio
    }
}
