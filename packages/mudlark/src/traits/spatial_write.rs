// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

use super::{Accumulator, Coordinate, Observation};

/// Exposure instrument for recording observations.
///
/// # Summary
///
/// A retained owner writes while its ready graph supplies reads.
/// [`observe()`](Self::observe) routes a value delta to the correct
/// spatial leaf and triggers the structural adaptation that follows
/// — splits (§IDEA M-10), V-Tree rebalances (§IDEA M-11), and
/// budget-driven evictions (§IDEA M-12).  Temporal scaling lives in
/// the separate [`TemporalDecay`](super::TemporalDecay) trait,
/// which carries a stricter `V: Attenuatable` bound (ADR-M-009
/// Addendum 3).
///
/// # Analogy
///
/// In the silver halide model ([ADR-M-032]), photons strike grains to
/// form latent image centers.  `SpatialWrite` is that exposure
/// source — a controlled beam that deposits energy at a specific
/// position on the film plane.
///
/// # Contract
///
/// ## Object safety
///
/// `SpatialWrite` is **not** object-safe due to
/// `O: Observation<Self::Accum>` on `observe()`.  This is by
/// design — the trait is for static dispatch and capability
/// bounding, not for trait objects.
///
/// # Implementations
///
/// [`GraphOwner<C, V, N>`](crate::GraphOwner) is the primary implementor.
///
/// # Examples
///
/// Accept any writable spatial structure via a trait bound:
///
/// ```
/// use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, OwnerMutationError, SpatialWrite, SplitThreshold};
///
/// fn inject<S: SpatialWrite<Coord = u64, Accum = u64>>(
///     s: &mut S,
///     coord: u64,
///     value: u64,
/// ) -> Result<(), OwnerMutationError> {
///     s.observe(coord, value)
/// }
///
/// let cfg = CheckedConfig::<u64, u64, 8>::new(
///     SplitThreshold::new(5).unwrap(), CreationDepth::new(3), None, None,
/// ).unwrap();
/// let mut owner = GraphOwner::from_checked(cfg);
/// inject(&mut owner, 42, 3).unwrap();
/// assert_eq!(owner.ready().unwrap().get(42).intensity, 3);
/// ```
///
/// # References
///
/// - [ADR-M-032] — Three-surface visibility model
///
/// [ADR-M-032]: https://github.com/torrust/torrust-index/blob/develop/packages/mudlark/adr/032-three-surface-model.md
pub trait SpatialWrite {
    /// Coordinate type accepted by this mutation instrument.
    type Coord: Coordinate;
    /// Stored accumulator type produced by its observations.
    type Accum: Accumulator;

    /// Record an observation of `delta` at `coord` — photon strike.
    ///
    /// Routes through the G-Tree to the leaf covering `coord`,
    /// accumulates `delta`, and triggers structural adaptation:
    /// splits (§IDEA M-10), V-Tree rebalances (§IDEA M-11),
    /// budget-driven evictions (§IDEA M-12).
    ///
    /// The observation type `O` is typically the same as `V`
    /// (same-type blanket impl), but cross-type deltas (e.g. `f32`
    /// into a `u32` accumulator) are also supported via
    /// [`Observation`](super::Observation).
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SpatialWrite, SplitThreshold};
    /// let cfg = CheckedConfig::<u64, u64, 8>::new(
    ///     SplitThreshold::new(5).unwrap(), CreationDepth::new(3), None, None,
    /// ).unwrap();
    /// let mut owner = GraphOwner::from_checked(cfg);
    /// SpatialWrite::observe(&mut owner, 100, 3u64).unwrap();
    /// assert_eq!(owner.ready().unwrap().get(100).intensity, 3);
    /// ```
    /// A normal refusal returns with ready ownership if no write began, or
    /// interrupted ownership after a write. Successful return has finished
    /// required repair and maintenance. An actual unwind returns no result.
    ///
    /// # Errors
    ///
    /// Returns the owning mutation outcome for validation or required work.
    ///
    /// # Panics
    ///
    /// Built-in float observations on unsigned integer storage panic on NaN
    /// before conversion. Other observation implementations may also panic.
    fn observe<O: Observation<Self::Accum>>(
        &mut self,
        coord: Self::Coord,
        delta: O,
    ) -> Result<(), crate::graph_owner::OwnerMutationError>;
}
