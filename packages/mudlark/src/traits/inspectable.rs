// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

use super::Accumulator;

/// Approximate `f64` projection for display, logging and value synthesis.
///
/// # Summary
///
/// Sub-trait of [`Accumulator`] that projects values to `f64` for
/// human consumption.  Required by most core
/// [`GvGraph`](crate::GvGraph) operations:
/// [`observe`](crate::GraphOwner::observe),
/// [`extract`](crate::GvGraph::extract),
/// [`layers`](crate::GvGraph::layers),
/// [`maintain`](crate::GraphOwner::maintain),
/// [`contour_range`](crate::GvGraph::contour_range), and
/// [`contour_range_energy`](crate::GvGraph::contour_range_energy).
/// In practice, any useful `V` type should implement this — it is
/// the most commonly needed sub-trait.
///
/// Semantically distinct from
/// [`Weighable::weight`](super::Weighable::weight) — this is for
/// human-readable output and value synthesis, not
/// correctness-critical sampling weights or numerical identity checks.
///
/// # Analogy
///
/// In the silver halide model ([ADR-M-032]), a lab densitometer
/// converts crystal measurements to a standard numeric scale for
/// display and logging. `Inspectable` is that
/// calibration step — it says "this accumulator type can be
/// projected to an approximate `f64` for human consumption."
///
/// # Contract
///
/// > **Note (spec divergence — `observe()` requires
/// > `Inspectable`):** §IDEA M-8.8.1 defines observation as a
/// > core operation needing only `zero` + `add`.  This
/// > implementation requires `Inspectable` on `observe()` because
/// > the internal split and eviction machinery triggered during
/// > observation still uses diagnostic projections for logging. This is an
/// > implementation-level restriction, not a spec-level one — a
/// > future refactoring could decouple them.
///
/// # Implementations
///
/// All built-in accumulator types (`u8`–`u128`, `f32`, `f64`)
/// implement `Inspectable`.
///
/// # Examples
///
/// ```
/// use torrust_mudlark::Inspectable;
///
/// // Round-trip through f64 for diagnostic display.
/// let v = 42u64;
/// let approx = v.to_f64_approx();
/// assert_eq!(approx, 42.0);
///
/// // Reconstruct from f64.
/// let restored = u64::from_f64(approx);
/// assert_eq!(restored, 42);
///
/// // Floats are identity.
/// assert_eq!(3.14f64.to_f64_approx(), 3.14);
/// assert_eq!(f64::from_f64(3.14), 3.14);
/// ```
///
/// In context — `Inspectable` gates
/// [`observe()`](crate::GraphOwner::observe),
/// [`extract()`](crate::GvGraph::extract), and
/// [`layers()`](crate::GvGraph::layers):
///
/// ```
/// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
/// # use torrust_mudlark::{CheckedConfig, GvGraph};
/// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
/// g.observe(42, 10u64).unwrap();
/// g.observe(100, 20u64).unwrap();
///
/// // Contact print from the negative.
/// let pewei = g.ready().unwrap().extract();
/// assert!(pewei.layer_count() > 0);
///
/// // Stream V-Tree layers in breadth-first order by depth.
/// let nodes: Vec<_> = g.ready().unwrap().layers().collect();
/// assert!(!nodes.is_empty());
/// ```
///
/// # References
///
/// - [ADR-M-032] — Three-surface visibility model
///
/// [ADR-M-032]: https://github.com/torrust/torrust-index/blob/develop/packages/mudlark/adr/032-three-surface-model.md
pub trait Inspectable: Accumulator {
    /// Return an approximate `f64` representation for display purposes.
    ///
    /// May be lossy (e.g. `u128` values > 2^53 lose precision).
    fn to_f64_approx(self) -> f64;

    /// Construct a value from an `f64`. This undoes [`to_f64_approx`](Self::to_f64_approx)
    /// only where that projection was exact; built-in integer types truncate and saturate.
    ///
    /// Used by test harnesses and diagnostic code that needs to
    /// synthesize accumulator values from floating-point quantities.
    fn from_f64(v: f64) -> Self;
}

// ── Unsigned integer implementations ────────────────────────────────

macro_rules! impl_inspectable_uint {
    ($($ty:ty),+) => {$(
        impl Inspectable for $ty {
            #[inline]
            #[allow(clippy::cast_precision_loss, clippy::cast_lossless)]
            fn to_f64_approx(self) -> f64 {
                self as f64
            }

            #[inline]
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_lossless)]
            fn from_f64(v: f64) -> Self {
                v as Self
            }
        }
    )+};
}

impl_inspectable_uint!(u8, u16, u32, u64, u128);

// ── Floating-point implementations ──────────────────────────────────

impl Inspectable for f32 {
    #[inline]
    fn to_f64_approx(self) -> f64 {
        f64::from(self)
    }

    #[inline]
    #[allow(clippy::cast_possible_truncation)]
    fn from_f64(v: f64) -> Self {
        v as Self
    }
}

impl Inspectable for f64 {
    #[inline]
    fn to_f64_approx(self) -> f64 {
        self
    }

    #[inline]
    fn from_f64(v: f64) -> Self {
        v
    }
}
