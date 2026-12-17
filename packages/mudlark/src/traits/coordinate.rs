// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

use std::fmt::Debug;

/// Position type for the spatial domain `[0, 2^N)`.
///
/// # Summary
///
/// The `C` parameter in [`GvGraph<C, V, N>`](crate::GvGraph).
/// It supplies exact dyadic cell geometry and domain bounds. `Send + Sync`
/// permits a graph to be shared across threads.
///
/// # Analogy
///
/// In the silver halide model, `Coordinate` defines where a grain sits on
/// the film plane: the addressing scheme used to route observations.
///
/// # Contract
///
/// A cell is identified by an aligned `lo` and `depth` in a domain of
/// resolution `n <= BITS`. `midpoint` splits every nonfinal cell into
/// two exact halves; `cell_end` returns its exclusive boundary; and
/// `width` measures ordered boundaries. Every child has depth one above
/// its parent, the left child starts at `lo`, and the right child starts
/// at the midpoint. At `depth == n`, `midpoint` returns `None`.
/// The root starts at zero and ends at `domain_end(n)`. Invalid resolution,
/// depth, start, alignment, or interval order panics in every build profile.
/// NaN is never a valid coordinate or boundary.
/// A conforming coordinate may be unordered only when it is NaN.
/// Every pair of non-NaN values must have a successful partial comparison.
///
/// | Property | Unsigned integer | Floating point |
/// |----------|------------------|----------------|
/// | `BITS` | Storage width | Exact integer precision: 24 for `f32`, 53 for `f64` |
/// | Domain end | `Value(2^n)` when narrow; `AboveMax` at full width | Finite `Value(2^n)` |
/// | Midpoint | `lo + 2^(n-depth-1)` | The same exactly represented dyadic value |
/// | Finality | `depth == n`, a unit cell | `depth == n`, a unit cell; sub-unit refinement is unavailable |
/// | Successor | Next representable coordinate or `AboveMax` | Panics |
/// | Ordering | Native order | IEEE total order for map keys; NaN rejected at boundaries |
///
/// Built-in implementations are `u8`, `u16`, `u32`, `u64`, `u128`,
/// `f32`, and `f64`. A custom implementation must preserve these laws.
///
/// # Panics
///
/// Geometry operations panic on invalid identities or bounds as stated
/// above; float `next_value` always panics.
///
/// # Examples
///
/// ```
/// use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
/// use torrust_mudlark::{CheckedConfig, GvGraph};
/// let mut graph = GraphOwner::<u64, u64, 8>::from_checked(CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5).unwrap(), CreationDepth::new(3), None, None).unwrap());
/// graph.observe(42, 10).unwrap();
/// assert!(graph.ready().unwrap().get(42).end.contains_from(graph.ready().unwrap().get(42).start, 42));
/// ```
///
/// ```
/// use torrust_mudlark::{Coordinate, Endpoint, Extent};
/// let mid = <u64 as Coordinate>::midpoint(0, 0, 8);
/// assert_eq!(mid, Some(128));
/// assert_eq!(<u64 as Coordinate>::cell_end(0, 0, 8), Endpoint::Value(256));
/// assert_eq!(<u64 as Coordinate>::width(0, Endpoint::Value(256)), Extent::Value(256));
/// assert_eq!(<u64 as Coordinate>::domain_end(64), Endpoint::AboveMax);
/// ```
///
/// A float graph cannot request more levels than its exact dyadic
/// resolution. Checked construction refuses both requests:
///
/// ```
/// use torrust_mudlark::{CheckedConfig, ConfigError, CreationDepth, SplitThreshold};
/// let threshold = SplitThreshold::new(5u64).unwrap();
/// assert!(matches!(
///     CheckedConfig::<f32, u64, 25>::new(threshold, CreationDepth::new(3), None, None),
///     Err(ConfigError::GeometryDepthOutOfRange)
/// ));
/// assert!(matches!(
///     CheckedConfig::<f64, u64, 54>::new(threshold, CreationDepth::new(3), None, None),
///     Err(ConfigError::GeometryDepthOutOfRange)
/// ));
/// ```
pub trait Coordinate: Copy + PartialOrd + Debug + Default + Send + Sync + 'static {
    /// Maximum exact dyadic resolution admitted for this coordinate.
    const BITS: u32;

    /// The domain origin.
    fn zero() -> Self;

    /// The exclusive upper boundary of `[0, 2^n)`.
    ///
    /// # Panics
    ///
    /// Panics if `n > BITS`.
    #[must_use]
    fn domain_end(n: u32) -> crate::Endpoint<Self> {
        Self::cell_end(Self::zero(), 0, n)
    }

    /// Midpoint of a valid cell, absent at final depth.
    ///
    /// # Panics
    ///
    /// Panics for invalid resolution, depth, start, or alignment.
    fn midpoint(lo: Self, depth: u32, n: u32) -> Option<Self>;

    /// Exclusive boundary of a valid cell.
    ///
    /// # Panics
    ///
    /// Panics for invalid resolution, depth, start, or alignment.
    fn cell_end(lo: Self, depth: u32, n: u32) -> crate::Endpoint<Self>;

    /// Exact distance between valid ordered boundaries.
    ///
    /// # Panics
    ///
    /// Panics for reversed boundaries or invalid float endpoints.
    fn width(start: Self, end: crate::Endpoint<Self>) -> crate::Extent<Self>;

    /// Successor boundary. Float implementations panic.
    ///
    /// # Panics
    ///
    /// Float implementations always panic.
    fn next_value(self) -> crate::Endpoint<Self>;

    /// Converts an integer counter to a coordinate.
    fn from_u64(v: u64) -> Self;

    /// Projects a coordinate to `f64` for numerical arithmetic.
    fn to_f64(self) -> f64;

    /// Reports whether this coordinate is NaN.
    fn is_nan(self) -> bool;

    /// Total ordering for map keys.
    fn total_cmp(&self, other: &Self) -> std::cmp::Ordering;
}

// ── Integer implementations ─────────────────────────────────────────

macro_rules! impl_coordinate_uint {
    ($($ty:ty),+) => {$(
        impl Coordinate for $ty {
            const BITS: u32 = <$ty>::BITS;

            #[inline]
            fn zero() -> Self { 0 }

            #[inline]
            fn midpoint(lo: Self, depth: u32, n: u32) -> Option<Self> {
                let shift = validate_integer_cell(lo, depth, n, Self::BITS);
                if depth == n { None } else {
                    Some(lo + (1 << (shift - 1)))
                }
            }

            #[inline]
            fn cell_end(lo: Self, depth: u32, n: u32) -> crate::Endpoint<Self> {
                let shift = validate_integer_cell(lo, depth, n, Self::BITS);
                if shift == Self::BITS {
                    crate::Endpoint::AboveMax
                } else {
                    match lo.checked_add(1 << shift) {
                        Some(end) => crate::Endpoint::Value(end),
                        None => crate::Endpoint::AboveMax,
                    }
                }
            }

            #[inline]
            fn width(start: Self, end: crate::Endpoint<Self>) -> crate::Extent<Self> {
                match end {
                    crate::Endpoint::Value(end) => {
                        assert!(end >= start, "interval boundaries are reversed");
                        crate::Extent::Value(end - start)
                    }
                    crate::Endpoint::AboveMax if start == 0 => crate::Extent::Full,
                    crate::Endpoint::AboveMax => crate::Extent::Value((<$ty>::MAX - start) + 1),
                }
            }

            #[inline]
            fn from_u64(v: u64) -> Self {
                num_traits::AsPrimitive::<Self>::as_(v)
            }

            #[inline]
            fn next_value(self) -> crate::Endpoint<Self> {
                self.checked_add(1).map_or(crate::Endpoint::AboveMax, crate::Endpoint::Value)
            }

            #[inline]
            fn to_f64(self) -> f64 {
                num_traits::AsPrimitive::<f64>::as_(self)
            }

            #[inline]
            fn is_nan(self) -> bool {
                false
            }

            #[inline]
            fn total_cmp(&self, other: &Self) -> std::cmp::Ordering {
                Ord::cmp(self, other)
            }
        }
    )+};
}

/// Checks the integer cell identity before deriving any boundary.
fn validate_integer_cell<C>(lo: C, depth: u32, n: u32, bits: u32) -> u32
where
    C: Copy
        + PartialEq
        + PartialOrd
        + std::ops::BitAnd<Output = C>
        + std::ops::Sub<Output = C>
        + From<u8>
        + std::ops::Shl<u32, Output = C>,
{
    assert!(n <= bits && depth <= n, "invalid cell resolution or depth");
    let shift = n - depth;
    if shift == bits {
        assert!(lo == C::from(0), "full-width root must start at zero");
    } else {
        let width = C::from(1) << shift;
        let mask = width - C::from(1);
        assert!(lo & mask == C::from(0), "cell start is not aligned");
        if n < bits {
            let domain_end = C::from(1) << n;
            assert!(lo < domain_end, "cell start is outside the domain");
        }
    }
    shift
}

impl_coordinate_uint!(u8, u16, u32, u64, u128);

// ── Floating-point implementations ──────────────────────────────────

macro_rules! impl_coordinate_float {
    ($ty:ty, $bits:expr) => {
        impl Coordinate for $ty {
            const BITS: u32 = $bits;

            #[inline]
            fn zero() -> Self {
                0.0
            }

            #[inline]
            fn midpoint(lo: Self, depth: u32, n: u32) -> Option<Self> {
                let width = validate_float_cell(lo, depth, n, <Self as Coordinate>::BITS);
                if depth == n { None } else { Some(lo + width / 2.0) }
            }

            #[inline]
            fn cell_end(lo: Self, depth: u32, n: u32) -> crate::Endpoint<Self> {
                let width = validate_float_cell(lo, depth, n, <Self as Coordinate>::BITS);
                crate::Endpoint::Value(lo + width)
            }

            #[inline]
            fn width(start: Self, end: crate::Endpoint<Self>) -> crate::Extent<Self> {
                let crate::Endpoint::Value(end) = end else {
                    panic!("float endpoint cannot be AboveMax")
                };
                assert!(
                    start.is_finite() && end.is_finite() && end >= start,
                    "invalid float interval"
                );
                crate::Extent::Value(end - start)
            }

            #[inline]
            fn next_value(self) -> crate::Endpoint<Self> {
                panic!("next_value is not supported for {}", stringify!($ty))
            }

            #[inline]
            fn from_u64(v: u64) -> Self {
                num_traits::cast(v).expect("unsigned integer converts to finite float")
            }
            #[inline]
            fn to_f64(self) -> f64 {
                f64::from(self)
            }
            #[inline]
            fn is_nan(self) -> bool {
                self.is_nan()
            }
            #[inline]
            fn total_cmp(&self, other: &Self) -> std::cmp::Ordering {
                Self::total_cmp(self, other)
            }
        }
    };
}

/// Panics unless `n <= BITS`, `depth <= n`, and `lo` is a positive-sign finite
/// value in `[0, 2^n)` that is an integer multiple of `2^(n-depth)`.
/// Positive zero is valid; negative zero, negatives, non-finite values,
/// subnormals, starts at or beyond the domain end, and off-grid starts are
/// invalid. Float graph resolutions stop at 24 (`f32`) or 53 (`f64`), so
/// every width is at least one and every valid start and boundary is exact.
#[inline]
fn validate_float_cell<C>(lo: C, depth: u32, n: u32, bits: u32) -> C
where
    C: FloatCell,
{
    assert!(n <= bits && depth <= n, "invalid cell resolution or depth");
    let shift = n - depth;
    assert!(valid_float_start(lo, shift, n), "invalid float cell start");
    C::power_of_two(shift)
}

#[inline]
fn valid_float_start<C: FloatCell>(lo: C, shift: u32, n: u32) -> bool {
    let bits = lo.to_bits();
    let sign = 1_u64 << (C::MANTISSA_BITS + C::EXPONENT_BITS);
    let exponent_mask = (1_u64 << C::EXPONENT_BITS) - 1;
    let exponent = (bits >> C::MANTISSA_BITS) & exponent_mask;
    if bits & sign != 0 || exponent >= u64::from(C::EXPONENT_BIAS + n) {
        return false;
    }
    if bits == 0 {
        return true;
    }
    if exponent == 0 {
        return false;
    }
    let significand = (bits & ((1_u64 << C::MANTISSA_BITS) - 1)) | (1_u64 << C::MANTISSA_BITS);
    let threshold = u64::from(shift + C::MANTISSA_BITS + C::EXPONENT_BIAS);
    exponent >= threshold || u64::from(significand.trailing_zeros()) >= threshold - exponent
}

trait FloatCell: Copy {
    const MANTISSA_BITS: u32;
    const EXPONENT_BITS: u32;
    const EXPONENT_BIAS: u32;
    fn to_bits(self) -> u64;
    fn from_bits(bits: u64) -> Self;

    #[inline]
    fn power_of_two(exponent: u32) -> Self {
        Self::from_bits((u64::from(exponent) + u64::from(Self::EXPONENT_BIAS)) << Self::MANTISSA_BITS)
    }
}

impl FloatCell for f32 {
    const MANTISSA_BITS: u32 = 23;
    const EXPONENT_BITS: u32 = 8;
    const EXPONENT_BIAS: u32 = 127;

    #[inline]
    fn to_bits(self) -> u64 {
        u64::from(self.to_bits())
    }
    #[inline]
    fn from_bits(bits: u64) -> Self {
        Self::from_bits(u32::try_from(bits).expect("f32 bits fit"))
    }
}

impl FloatCell for f64 {
    const MANTISSA_BITS: u32 = 52;
    const EXPONENT_BITS: u32 = 11;
    const EXPONENT_BIAS: u32 = 1023;

    #[inline]
    fn to_bits(self) -> u64 {
        self.to_bits()
    }
    #[inline]
    fn from_bits(bits: u64) -> Self {
        Self::from_bits(bits)
    }
}

impl_coordinate_float!(f32, 24);
impl_coordinate_float!(f64, 53);

#[cfg(test)]
mod tests {
    //! The remainder definition is the oracle for bit-level cell validation.
    //!
    //! # Test index
    //!
    //! | Test | Focus |
    //! |------|-------|
    //! | [`float_cell_bits_match_remainder_definition`] | every resolution, depth, and exponent boundary, with seeded samples |
    //! | [`invalid_resolution_precedes_float_bit_construction`] | invalid resolution fails before float bit construction |

    use super::{FloatCell, valid_float_start, validate_float_cell};

    #[test]
    fn float_cell_bits_match_remainder_definition() {
        macro_rules! compare {
            ($ty:ty, $max_n:expr, $samples:expr) => {{
                let mut cases = 0_u64;
                let samples = $samples;
                for n in 0..=$max_n {
                    let end = (2.0 as $ty).powi(i32::try_from(n).expect("resolution fits i32"));
                    assert_eq!(<$ty as FloatCell>::power_of_two(n), end);
                    for depth in 0..=n {
                        let shift = n - depth;
                        let width = (2.0 as $ty).powi(i32::try_from(shift).expect("cell width exponent fits i32"));
                        let mut check = |lo: $ty| {
                            let expected = lo.is_finite() && lo.is_sign_positive() && lo >= 0.0 && lo < end && lo % width == 0.0;
                            assert_eq!(
                                valid_float_start(lo, shift, n),
                                expected,
                                "n={n}, depth={depth}, bits={:x}",
                                lo.to_bits()
                            );
                            cases += 1;
                        };
                        for lo in [
                            0.0,
                            -0.0,
                            1.0,
                            -1.0,
                            width,
                            -width,
                            end,
                            -end,
                            <$ty>::INFINITY,
                            <$ty>::NEG_INFINITY,
                            <$ty>::NAN,
                            -<$ty>::NAN,
                            <$ty as FloatCell>::from_bits(1),
                            <$ty as FloatCell>::from_bits((1 << <$ty as FloatCell>::MANTISSA_BITS) - 1),
                            <$ty as FloatCell>::from_bits(1 << <$ty as FloatCell>::MANTISSA_BITS),
                            <$ty as FloatCell>::from_bits(u64::from(end.to_bits()) - 1),
                            <$ty as FloatCell>::from_bits(u64::from(end.to_bits()) + 1),
                            <$ty as FloatCell>::from_bits(u64::from(width.to_bits()) - 1),
                            <$ty as FloatCell>::from_bits(u64::from(width.to_bits()) + 1),
                        ] {
                            check(lo);
                        }
                        for exponent in shift..n {
                            let mantissa_bits = <$ty as FloatCell>::MANTISSA_BITS;
                            let required_zeros = shift + mantissa_bits - exponent;
                            let exponent_bits =
                                (u64::from(exponent) + u64::from(<$ty as FloatCell>::EXPONENT_BIAS)) << mantissa_bits;
                            check(<$ty as FloatCell>::from_bits(exponent_bits));
                            if required_zeros > 0 {
                                check(<$ty as FloatCell>::from_bits(
                                    exponent_bits | (1_u64 << (required_zeros - 1)),
                                ));
                            }
                            if required_zeros < mantissa_bits {
                                check(<$ty as FloatCell>::from_bits(exponent_bits | (1_u64 << required_zeros)));
                            }
                        }
                        for &fraction in &samples {
                            let mask = (1_u64 << <$ty as FloatCell>::MANTISSA_BITS) - 1;
                            let high = fraction << (<$ty as FloatCell>::MANTISSA_BITS - 12);
                            for field in [fraction, high] {
                                for exponent in [shift, n.saturating_sub(1), n] {
                                    let raw = ((u64::from(exponent) + u64::from(<$ty as FloatCell>::EXPONENT_BIAS))
                                        << <$ty as FloatCell>::MANTISSA_BITS)
                                        | (field & mask);
                                    let lo = <$ty as FloatCell>::from_bits(raw);
                                    check(lo);
                                    check(-lo);
                                }
                            }
                        }
                    }
                }
                cases
            }};
        }

        let f32_cases = compare!(f32, 24, (0..4096_u64).collect::<Vec<_>>());
        let mut state = 0x4d59_5df4_d0f3_3173_u64;
        let f64_samples = (0..256)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                state & 4095
            })
            .collect::<Vec<_>>();
        let f64_cases = compare!(f64, 53, f64_samples);
        assert_eq!(f32_cases, 325 * (19 + 4096 * 12) + 7499);
        assert_eq!(f64_cases, 1485 * (19 + 256 * 12) + 77273);
    }

    #[test]
    fn invalid_resolution_precedes_float_bit_construction() {
        let panic = std::panic::catch_unwind(|| validate_float_cell(0.0_f32, 0, u32::MAX, 24))
            .expect_err("invalid resolution must panic");
        assert_eq!(panic.downcast_ref::<&str>(), Some(&"invalid cell resolution or depth"));
    }
}
