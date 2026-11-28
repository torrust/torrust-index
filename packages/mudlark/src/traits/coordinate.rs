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
/// use torrust_mudlark::{Config, GvGraph};
/// let mut graph = GvGraph::<u64, u64, 8>::new(Config {
///     split_threshold: 5, depth_create: 3, depth_evict: 6,
///     budget: None, alpha_relax: 0.75, bounded_eviction: true,
/// });
/// graph.observe(42, 10);
/// assert!(graph.get(42).end.contains_from(graph.get(42).start, 42));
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
/// resolution. These examples must fail during code generation:
///
/// ```compile_fail
/// use torrust_mudlark::{Config, GvGraph};
/// let config = Config {
///     split_threshold: 5u64, depth_create: 3, depth_evict: 6,
///     budget: None, alpha_relax: 0.75, bounded_eviction: true,
/// };
/// let _graph = GvGraph::<f32, u64, 25>::new(config);
/// ```
///
/// ```compile_fail
/// use torrust_mudlark::{Config, GvGraph};
/// let config = Config {
///     split_threshold: 5u64, depth_create: 3, depth_evict: 6,
///     budget: None, alpha_relax: 0.75, bounded_eviction: true,
/// };
/// let _graph = GvGraph::<f64, u64, 54>::new(config);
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

            fn zero() -> Self {
                0.0
            }

            fn midpoint(lo: Self, depth: u32, n: u32) -> Option<Self> {
                let width = validate_float_cell(lo, depth, n, <Self as Coordinate>::BITS);
                if depth == n { None } else { Some(lo + width / 2.0) }
            }

            fn cell_end(lo: Self, depth: u32, n: u32) -> crate::Endpoint<Self> {
                let width = validate_float_cell(lo, depth, n, <Self as Coordinate>::BITS);
                crate::Endpoint::Value(lo + width)
            }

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

            fn next_value(self) -> crate::Endpoint<Self> {
                panic!("next_value is not supported for {}", stringify!($ty))
            }

            fn from_u64(v: u64) -> Self {
                num_traits::cast(v).expect("unsigned integer converts to finite float")
            }
            fn to_f64(self) -> f64 {
                f64::from(self)
            }
            fn is_nan(self) -> bool {
                self.is_nan()
            }
            fn total_cmp(&self, other: &Self) -> std::cmp::Ordering {
                Self::total_cmp(self, other)
            }
        }
    };
}

fn validate_float_cell<C>(lo: C, depth: u32, n: u32, bits: u32) -> C
where
    C: FloatCell,
{
    assert!(n <= bits && depth <= n, "invalid cell resolution or depth");
    let width = C::power_of_two(n - depth);
    let end = C::power_of_two(n);
    assert!(
        lo.is_finite() && lo.is_sign_positive() && lo >= C::zero() && lo < end && lo.remainder(width) == C::zero(),
        "invalid float cell start"
    );
    width
}

trait FloatCell: Copy + PartialOrd {
    fn zero() -> Self;
    fn power_of_two(exponent: u32) -> Self;
    fn is_finite(self) -> bool;
    fn is_sign_positive(self) -> bool;
    fn remainder(self, rhs: Self) -> Self;
}

impl FloatCell for f32 {
    fn zero() -> Self {
        0.0
    }
    fn power_of_two(exponent: u32) -> Self {
        2.0_f32.powi(i32::try_from(exponent).expect("float exponent exceeds i32"))
    }
    fn is_finite(self) -> bool {
        self.is_finite()
    }
    fn is_sign_positive(self) -> bool {
        self.is_sign_positive()
    }
    fn remainder(self, rhs: Self) -> Self {
        self % rhs
    }
}

impl FloatCell for f64 {
    fn zero() -> Self {
        0.0
    }
    fn power_of_two(exponent: u32) -> Self {
        2.0_f64.powi(i32::try_from(exponent).expect("float exponent exceeds i32"))
    }
    fn is_finite(self) -> bool {
        self.is_finite()
    }
    fn is_sign_positive(self) -> bool {
        self.is_sign_positive()
    }
    fn remainder(self, rhs: Self) -> Self {
        self % rhs
    }
}

impl_coordinate_float!(f32, 24);
impl_coordinate_float!(f64, 53);
