// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! PEWEI extraction snapshot types.
//!
//! A [`Pewei`] is an owned, serialisable **significance-ordered
//! snapshot** of a [`GvGraph`](crate::graph::GvGraph). Calling
//! [`GvGraph::extract()`](crate::graph::GvGraph::extract) captures
//! the graph's spatial intensity model as a portable, self-contained
//! value — no lifetimes, no arena handles, ready for inspection or
//! serialisation.
//!
//! ## Mental model
//!
//! The crate uses a silver halide film analogy
//! ([ADR-M-032](https://github.com/torrust/torrust-index/blob/develop/packages/mudlark/adr/032-three-surface-model.md)):
//! a [`GvGraph`](crate::graph::GvGraph) is **undeveloped film** —
//! continuously exposed and regressing, never fixed. A `Pewei` is
//! the **contact print**: a stable, detached developed image made
//! from that negative at a point in time. The negative keeps
//! changing; the print does not.
//!
//! The four types in this module map to the print:
//!
//! | Type           | Print analogy                                        |
//! |----------------|------------------------------------------------------|
//! | [`Pewei`]      | The contact print itself — complete developed image.  |
//! | [`Layer`]      | One dye-coupler layer (coarse → fine detail).         |
//! | [`Transition`] | Crystal-aggregate boundary (macro → micro density).   |
//! | [`Terminal`]   | Fully resolved grain — single crystal, single density.|
//!
//! ## Structure
//!
//! The snapshot is a sequence of **layers** ordered from most to
//! least significant. Layer 0 holds the dominant energy structures;
//! each subsequent layer adds progressively finer spatial detail.
//! Within each layer, two populations appear:
//!
//! | Type           | Description                                          |
//! |----------------|------------------------------------------------------|
//! | [`Pewei`]      | Top-level snapshot: domain bounds + layers.           |
//! | [`Layer`]      | One depth-level of the significance hierarchy.        |
//! | [`Transition`] | Region where sub-scale structure was confirmed.       |
//! | [`Terminal`]   | Leaf region: finest-resolution measurement.           |
//!
//! ## Usage
//!
//! ```
//! # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
//! # use torrust_mudlark::{CheckedConfig, GvGraph};
//! # let mut g = GraphOwner::<u64, u64, 8>::from_checked(CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap());
//! // Expose the film — accumulate spatial observations.
//! g.observe(42, 10u64).unwrap();
//! g.observe(200, 5u64).unwrap();
//!
//! // Make a contact print — extract the significance snapshot.
//! let pewei = g.ready().unwrap().extract();
//!
//! // Walk the significance hierarchy layer by layer.
//! for layer in &pewei.layers {
//!     for tr in &layer.transitions {
//!         // Regions with confirmed sub-structure.
//!         let _ = (tr.start, tr.end, tr.baseline, tr.refinement);
//!     }
//!     for t in &layer.terminals {
//!         // Leaf regions — finest-resolution measurements.
//!         let _ = (t.start, t.end, t.intensity);
//!     }
//! }
//!
//! // Reconstruct a signal estimate from all layers.
//! let spans = pewei.reconstruct(pewei.layer_count().saturating_sub(1));
//! assert_eq!(spans.first().unwrap().start, 0);
//! assert_eq!(spans.last().unwrap().end, torrust_mudlark::Endpoint::Value(256));
//!
//! // Truncate to layer 0 only for a coarser, more compact view.
//! let coarse = pewei.reconstruct(0);
//! assert!(coarse.len() <= spans.len());
//! ```
//!
//! ## Reconstruction
//!
//! [`Pewei::reconstruct()`] produces a `Vec<Span<C, V>>` partitioning
//! the domain into non-overlapping intervals, each carrying the
//! fully-summed intensity at that region (all ancestral baselines
//! pro-rated and folded in). See ADR-M-023 for the algorithm and
//! additive accounting argument. Rounded values retain the numerical
//! qualifications of the selected consistency policy.
//!
//! ## Stored images
//!
//! A host that stores a positional payload must put a format version in an
//! outer envelope and dispatch on that version before deserialising `Pewei`.
//! The required `geometry_version` inside a 2.0 image checks its geometry;
//! it cannot identify an older positional payload whose fields have different
//! meanings. Refuse an older envelope unless the host has an explicit,
//! validated adapter. A detached image is a scalar reading, not an exact
//! continuation of the graph. Hosts needing a certified rounded residual
//! reconstruct from the live graph through `GvGraph::try_reconstruct`.
//!
//! ### Implementation notes
//!
//! The internal lookup table uses a Structure-of-Arrays (`SoA`) layout:
//! each depth bucket stores `starts` and `nodes` as separate parallel
//! arrays. Binary search runs on the `starts` array only — at 8 bytes
//! per element for `u64`, the search working set is ~3× smaller than
//! an interleaved `(start, NodeRef)` layout, reducing bandwidth
//! consumed during the ~19 comparison steps that dominate at GB-scale
//! PEWEIs (each step is a likely cache miss). The `nodes` array is
//! touched exactly once, after the search lands.
//!
//! Introduced in Phase 4, Steps 3–4 (ADR-M-021, ADR-M-022, ADR-M-023).

use crate::traits::consistency::{Tracked, domain_certified, exact_reconstruction, image_bits};
use crate::traits::{Accumulator, Coordinate, Proratable, ValueDomain, Weighable};
use crate::view::Span;
use crate::{Endpoint, Extent, GeometryError};

/// A fallible reconstruction could not yield a valid span.
///
/// More variants may be added as reconstruction validation evolves.
///
/// # Examples
///
/// ```
/// use torrust_mudlark::ReconstructionError;
/// let error = ReconstructionError::NegativeWithoutEvidence;
/// assert!(matches!(error, ReconstructionError::NegativeWithoutEvidence));
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReconstructionError {
    /// The graph's last mutation was interrupted. The name is retained for
    /// compatibility; no reuse revalidation operation is available.
    GraphNeedsRevalidation,
    /// The scalar image has invalid geometry or an invalid subtraction path.
    InvalidGeometry(GeometryError),
    /// A detached subtraction was not representable. Geometry validation
    /// normally catches this first; this remains a defensive error for
    /// inconsistent custom arithmetic.
    UnrepresentableSubtraction,
    /// The selected spatial subdivision could not represent both parts.
    UnrepresentablePartition,
    /// An addition performed while reconstructing or totaling a detached
    /// image was not representable.
    UnrepresentableAddition,
    /// An exact value produced a negative span in a nonnegative domain.
    NegativeExact,
    /// A rounded negative span lies wholly below its certified interval.
    NegativeBeyondBound,
    /// A negative span has no usable arithmetic certificate.
    NegativeWithoutEvidence,
    /// The private image and its companion no longer describe the same values.
    /// Public callers cannot construct this mismatch; it guards internal binding.
    InvalidEvidenceBinding,
}

impl std::fmt::Display for ReconstructionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::GraphNeedsRevalidation => f.write_str("graph is interrupted; reconstruction is unavailable"),
            Self::InvalidGeometry(error) => write!(f, "invalid PEWEI geometry: {error}"),
            Self::UnrepresentableSubtraction => f.write_str("unrepresentable detached subtraction"),
            Self::UnrepresentableAddition => f.write_str("unrepresentable detached addition"),
            Self::UnrepresentablePartition => f.write_str("unrepresentable detached partition"),
            Self::NegativeExact => f.write_str("negative exact intensity in a nonnegative domain"),
            Self::NegativeBeyondBound => f.write_str("negative intensity beyond its certified bound"),
            Self::NegativeWithoutEvidence => f.write_str("negative intensity without a usable certificate"),
            Self::InvalidEvidenceBinding => f.write_str("image and detached evidence do not describe the same values"),
        }
    }
}

impl std::error::Error for ReconstructionError {}

/// Private image and evidence are built together and consumed immutably.
pub struct BoundSnapshot<C: Coordinate, V: Accumulator> {
    pub(crate) image: Pewei<C, V>,
    pub(crate) layers: Vec<BoundLayer<V>>,
    evidence: Option<<<V as Accumulator>::Consistency as crate::traits::consistency::private::SealedPolicy<V>>::Evidence>,
    binding: Vec<BoundLayerBinding<C>>,
    root_binding: (C, Endpoint<C>, u32, u32, Option<u32>),
}

pub struct BoundLayer<V: Accumulator> {
    pub(crate) transitions: Vec<Tracked<V>>,
    pub(crate) terminals: Vec<Tracked<V>>,
}

struct BoundLayerBinding<C: Coordinate> {
    transitions: Vec<BoundItemBinding<C>>,
    terminals: Vec<BoundItemBinding<C>>,
}

struct BoundItemBinding<C: Coordinate> {
    start: C,
    end: Endpoint<C>,
    depth: u32,
    v_depth: u32,
    bits: [Option<u64>; 3],
}

fn same_endpoint<C: Coordinate>(left: Endpoint<C>, right: Endpoint<C>) -> bool {
    match (left, right) {
        (Endpoint::Value(left), Endpoint::Value(right)) => left.total_cmp(&right).is_eq(),
        (Endpoint::AboveMax, Endpoint::AboveMax) => true,
        _ => false,
    }
}

fn same_value<V: Accumulator>(left: V, right: V) -> bool {
    match (image_bits(left), image_bits(right)) {
        (Some(left), Some(right)) => left == right,
        (None, None) => left == right,
        _ => false,
    }
}

impl<C: Coordinate, V: Accumulator> BoundSnapshot<C, V> {
    pub(crate) fn new(
        image: Pewei<C, V>,
        layers: Vec<BoundLayer<V>>,
        evidence: Option<<<V as Accumulator>::Consistency as crate::traits::consistency::private::SealedPolicy<V>>::Evidence>,
    ) -> Self {
        let with_bounds = evidence.is_some();
        let binding = if with_bounds {
            image
                .layers
                .iter()
                .map(|layer| BoundLayerBinding {
                    transitions: layer
                        .transitions
                        .iter()
                        .map(|item| BoundItemBinding {
                            start: item.start,
                            end: item.end,
                            depth: item.depth,
                            v_depth: item.v_depth,
                            bits: [image_bits(item.baseline), image_bits(item.total), image_bits(item.refinement)],
                        })
                        .collect(),
                    terminals: layer
                        .terminals
                        .iter()
                        .map(|item| BoundItemBinding {
                            start: item.start,
                            end: item.end,
                            depth: item.depth,
                            v_depth: item.v_depth,
                            bits: [image_bits(item.intensity), None, None],
                        })
                        .collect(),
                })
                .collect()
        } else {
            Vec::new()
        };
        let root_binding = (
            image.domain_start,
            image.domain_end,
            image.domain_bits,
            image.geometry_version,
            image.v_depth_limit,
        );
        Self {
            image,
            layers,
            evidence,
            binding,
            root_binding,
        }
    }

    pub(crate) fn into_image(self) -> Pewei<C, V> {
        self.image
    }

    fn binding_matches(&self) -> bool {
        if !self.image.domain_start.total_cmp(&self.root_binding.0).is_eq()
            || !same_endpoint(self.image.domain_end, self.root_binding.1)
            || self.image.domain_bits != self.root_binding.2
            || self.image.geometry_version != self.root_binding.3
            || self.image.v_depth_limit != self.root_binding.4
            || self.binding.len() != self.image.layers.len()
            || self.layers.len() != self.image.layers.len()
        {
            return false;
        }
        self.image
            .layers
            .iter()
            .zip(&self.layers)
            .zip(&self.binding)
            .all(|((layer, bounds), binding)| {
                layer.transitions.len() == bounds.transitions.len()
                    && layer.terminals.len() == bounds.terminals.len()
                    && layer.transitions.len() == binding.transitions.len()
                    && layer.terminals.len() == binding.terminals.len()
                    && layer
                        .transitions
                        .iter()
                        .zip(&bounds.transitions)
                        .zip(&binding.transitions)
                        .all(|((item, bound), key)| {
                            item.start.total_cmp(&key.start).is_eq()
                                && same_endpoint(item.end, key.end)
                                && item.depth == key.depth
                                && item.v_depth == key.v_depth
                                && [image_bits(item.baseline), image_bits(item.total), image_bits(item.refinement)] == key.bits
                                && same_value(item.total, bound.parts().0)
                        })
                    && layer
                        .terminals
                        .iter()
                        .zip(&bounds.terminals)
                        .zip(&binding.terminals)
                        .all(|((item, bound), key)| {
                            item.start.total_cmp(&key.start).is_eq()
                                && same_endpoint(item.end, key.end)
                                && item.depth == key.depth
                                && item.v_depth == key.v_depth
                                && [image_bits(item.intensity), None, None] == key.bits
                                && same_value(item.intensity, bound.parts().0)
                        })
            })
    }
}

impl<C: Coordinate, V: Accumulator + Proratable> BoundSnapshot<C, V> {
    pub(crate) fn try_reconstruct(&self, max_layer: usize) -> Result<Vec<Span<C, V>>, ReconstructionError> {
        if !self.binding_matches() {
            return Err(ReconstructionError::InvalidEvidenceBinding);
        }
        self.image.reconstruct_internal(
            max_layer,
            Some((&self.layers, self.evidence.as_ref().is_some_and(domain_certified::<V>))),
        )
    }
}

// ── Pewei ────────────────────────────────────────────────────────────

/// Progressive Entropic-Wavelet Exposure Image — the extracted
/// significance-ordered snapshot of a [`GvGraph`](crate::graph::GvGraph)
///
/// A PEWEI captures the graph's spatial intensity model as an
/// immutable, portable value. The layers are ordered by decreasing
/// significance: layer 0 holds the dominant energy structures,
/// deeper layers add progressively finer spatial detail.
///
/// *Photographic analogy:* the **contact print** — a complete,
/// self-describing image made from the ever-changing negative
/// ([`GvGraph`](crate::GvGraph)). The negative keeps accumulating
/// and decaying; the print is a stable, detached record.
///
/// Typical usage:
/// - **Inspect layers** to understand where energy is concentrated
///   and at what spatial resolution.
/// - **Reconstruct** a signal estimate via
///   [`reconstruct()`](Self::reconstruct), truncating at any layer
///   for progressive detail.
/// - **Serialize** (with the `serde` feature) for storage or
///   network transfer.
///
/// Produced by [`GvGraph::extract()`](crate::graph::GvGraph::extract).
/// The snapshot is self-contained: no references to the original
/// graph, no lifetimes, no arena handles. `domain_start` and
/// `domain_end` are stored so that reconstruction and serialisation
/// do not require the original `GvGraph` or its `N` const generic.
///
/// *In the [three-surface model](https://github.com/torrust/torrust-index/blob/develop/packages/mudlark/adr/032-three-surface-model.md),
/// a `Pewei` is the **contact print** — a complete developed image
/// detached from the negative. Like a real contact print, it can be
/// inspected, copied, and stored independently of the original film.*
///
/// # Examples
///
/// ```
/// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
/// # use torrust_mudlark::{CheckedConfig, GvGraph, Pewei};
/// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
/// g.observe(42, 10u64).unwrap();
/// g.observe(200, 5u64).unwrap();
/// let pewei: Pewei<u64, u64> = g.ready().unwrap().extract();
/// assert_eq!(pewei.domain_start, 0);
/// assert_eq!(pewei.domain_end, torrust_mudlark::Endpoint::Value(256));
/// assert!(!pewei.layers.is_empty());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Pewei<C: Coordinate, V: Accumulator> {
    /// Lower bound of the domain (inclusive). Always `C::zero()`.
    pub domain_start: C,
    /// Upper bound of the domain (exclusive). Always `C::domain_end(N)`.
    pub domain_end: Endpoint<C>,
    /// Resolution of the extracted graph.
    pub domain_bits: u32,
    /// Geometry format version.
    pub geometry_version: u32,
    /// Layers in decreasing significance order (BFS depth 0 first).
    pub layers: Vec<Layer<C, V>>,
    /// `None` = full extraction (all V-Tree layers present).
    /// `Some(k)` = extraction was limited to V-Tree BFS depth ≤ k.
    pub v_depth_limit: Option<u32>,
}

#[cfg(feature = "serde")]
#[derive(serde::Deserialize)]
#[serde(bound(deserialize = "C: serde::Deserialize<'de>, V: serde::Deserialize<'de>"))]
struct PeweiWire<C: Coordinate, V: Accumulator> {
    domain_start: C,
    domain_end: Endpoint<C>,
    domain_bits: u32,
    geometry_version: u32,
    layers: Vec<Layer<C, V>>,
    v_depth_limit: Option<u32>,
}

#[cfg(feature = "serde")]
impl<'de, C, V> serde::Deserialize<'de> for Pewei<C, V>
where
    C: Coordinate + serde::Deserialize<'de>,
    V: Accumulator + serde::Deserialize<'de>,
{
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = <PeweiWire<C, V> as serde::Deserialize>::deserialize(deserializer)?;
        let image = Self {
            domain_start: wire.domain_start,
            domain_end: wire.domain_end,
            domain_bits: wire.domain_bits,
            geometry_version: wire.geometry_version,
            layers: wire.layers,
            v_depth_limit: wire.v_depth_limit,
        };
        image.validate().map_err(serde::de::Error::custom)?;
        Ok(image)
    }
}

#[derive(Clone, Copy)]
struct ImageEntry<C, V> {
    depth: u32,
    start: C,
    baseline: Option<V>,
    total: V,
}

fn find_image_entry<C: Coordinate, V>(entries: &[ImageEntry<C, V>], depth: u32, start: C) -> Option<&ImageEntry<C, V>> {
    entries
        .binary_search_by(|entry| entry.depth.cmp(&depth).then_with(|| entry.start.total_cmp(&start)))
        .ok()
        .map(|index| &entries[index])
}

impl<C: Coordinate, V: Accumulator> Pewei<C, V> {
    /// Validates the complete detached geometry before reading it.
    ///
    /// # Errors
    ///
    /// Returns an error for unsupported metadata, inconsistent cell identities,
    /// terminal descendants, or an unavailable required transition subtraction.
    /// For carriers declaring exact realised addition, a transition with both
    /// children present must also have a representable contribution sum equal
    /// to its stored total. Other carriers receive no exact-total certificate.
    /// IEEE float subtraction, including infinity and NaN results, remains
    /// representable and does not cause a validation error.
    /// Validation takes O(E log E) for E entries at the supported fixed
    /// coordinate widths.
    ///
    /// # Panics
    ///
    /// Panics only if a custom `Coordinate` implementation violates the
    /// validated dyadic-cell contract while deriving an ancestor midpoint.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// use torrust_mudlark::{CheckedConfig, GvGraph};
    /// let graph = GraphOwner::<u8, u64, 8>::from_checked(CheckedConfig::<u8, u64, 8>::new(SplitThreshold::new(5).unwrap(), CreationDepth::new(3), None, None).unwrap());
    /// let image = graph.ready().unwrap().extract();
    /// assert!(image.validate().is_ok());
    /// ```
    pub fn validate(&self) -> Result<(), GeometryError> {
        if self.geometry_version != 2 {
            return Err(GeometryError::new("unsupported geometry version"));
        }
        if self.domain_bits > C::BITS {
            return Err(GeometryError::new("domain resolution exceeds coordinate resolution"));
        }
        if self.domain_start.is_nan() || !self.domain_start.total_cmp(&C::zero()).is_eq() {
            return Err(GeometryError::new("invalid domain start"));
        }
        if self.domain_end != C::domain_end(self.domain_bits) {
            return Err(GeometryError::new("invalid domain end"));
        }

        let mut seen: Vec<ImageEntry<C, V>> = Vec::new();
        for layer in &self.layers {
            for terminal in &layer.terminals {
                self.validate_entry(terminal.start, terminal.end, terminal.depth)?;
                seen.push(ImageEntry {
                    depth: terminal.depth,
                    start: terminal.start,
                    baseline: None,
                    total: terminal.intensity,
                });
            }
            for transition in &layer.transitions {
                if transition.depth == self.domain_bits {
                    return Err(GeometryError::new("transition is at final depth"));
                }
                self.validate_entry(transition.start, transition.end, transition.depth)?;
                seen.push(ImageEntry {
                    depth: transition.depth,
                    start: transition.start,
                    baseline: Some(transition.baseline),
                    total: transition.total,
                });
            }
        }
        seen.sort_by(|left, right| left.depth.cmp(&right.depth).then_with(|| left.start.total_cmp(&right.start)));
        for pair in seen.windows(2) {
            if pair[0].depth == pair[1].depth && pair[0].start.total_cmp(&pair[1].start).is_eq() {
                return Err(GeometryError::new("duplicate cell identity"));
            }
        }
        for entry in &seen {
            let mut ancestor_start = C::zero();
            for ancestor_depth in 0..entry.depth {
                if let Some(ancestor) = find_image_entry(&seen, ancestor_depth, ancestor_start)
                    && ancestor.baseline.is_none()
                {
                    return Err(GeometryError::new("entry lies inside a terminal"));
                }
                let midpoint =
                    C::midpoint(ancestor_start, ancestor_depth, self.domain_bits).expect("valid ancestor has a midpoint");
                if entry.start >= midpoint {
                    ancestor_start = midpoint;
                }
            }
            if let Some(baseline) = entry.baseline {
                let remainder = entry
                    .total
                    .checked_sub(baseline)
                    .ok_or_else(|| GeometryError::new("transition total cannot subtract baseline"))?;
                let midpoint = C::midpoint(entry.start, entry.depth, self.domain_bits).expect("transition has children");
                let left = find_image_entry(&seen, entry.depth + 1, entry.start);
                let right = find_image_entry(&seen, entry.depth + 1, midpoint);
                for (side, child) in [("left", left), ("right", right)] {
                    if let Some(child) = child {
                        remainder.checked_sub(child.total).ok_or_else(|| {
                            GeometryError::new(format!("transition total cannot subtract {side} visible child energy"))
                        })?;
                    }
                }
                let mut remaining = remainder;
                for child in [left, right].into_iter().flatten() {
                    remaining = remaining
                        .checked_sub(child.total)
                        .ok_or_else(|| GeometryError::new("transition total cannot subtract visible child energy"))?;
                }
                if let (Some(left), Some(right)) = (left, right)
                    && crate::traits::exact_addition_declared::<V>()
                {
                    let contributions = left
                        .total
                        .checked_add(right.total)
                        .and_then(|children| baseline.checked_add(children))
                        .ok_or_else(|| GeometryError::new("transition contributions cannot be added for validation"))?;
                    if contributions != entry.total {
                        return Err(GeometryError::new(
                            "transition total differs from baseline plus child energies",
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    fn validate_entry(&self, start: C, end: Endpoint<C>, depth: u32) -> Result<(), GeometryError> {
        if depth > self.domain_bits
            || start.is_nan()
            || start.total_cmp(&C::zero()).is_lt()
            || Endpoint::Value(start) >= self.domain_end
        {
            return Err(GeometryError::new("invalid cell start or depth"));
        }
        if let Endpoint::Value(value) = end
            && value.is_nan()
        {
            return Err(GeometryError::new("invalid cell end"));
        }
        let mut lo = C::zero();
        for level in 0..depth {
            let mid = C::midpoint(lo, level, self.domain_bits).expect("valid ancestor has a midpoint");
            if start >= mid {
                lo = mid;
            }
        }
        if lo != start || C::cell_end(lo, depth, self.domain_bits) != end {
            return Err(GeometryError::new("misaligned cell or incorrect end"));
        }
        Ok(())
    }

    /// Number of layers.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// # use torrust_mudlark::{CheckedConfig, GvGraph};
    /// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// # g.observe(42, 10u64).unwrap();
    /// let pewei = g.ready().unwrap().extract();
    /// assert!(pewei.layer_count() >= 1);
    /// ```
    #[inline]
    #[must_use]
    pub const fn layer_count(&self) -> usize {
        self.layers.len()
    }

    /// Total number of nodes (transitions + terminals) across all layers.
    ///
    /// This walks all layers — $O(L)$ where $L$ is `layer_count()`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// # use torrust_mudlark::{CheckedConfig, GvGraph};
    /// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// # g.observe(42, 10u64).unwrap();
    /// let pewei = g.ready().unwrap().extract();
    /// assert!(pewei.node_count() >= 1);
    /// ```
    #[must_use]
    pub fn node_count(&self) -> usize {
        self.layers.iter().map(|l| l.transitions.len() + l.terminals.len()).sum()
    }

    /// Checked total energy: sum of all terminal intensities plus all
    /// transition baselines. Equals the G-root sum when extracted
    /// from a consistent, fully-extracted tree. For a depth-limited
    /// extraction (`v_depth_limit.is_some()`), returns only the energy
    /// of the visible layers. Returns `V::zero()` for an empty
    /// snapshot.
    ///
    /// This walks all layers — $O(n)$ where $n$ is `node_count()`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// # use torrust_mudlark::{CheckedConfig, GvGraph};
    /// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// g.observe(42, 10u64).unwrap();
    /// g.observe(200, 5u64).unwrap();
    /// let pewei = g.ready().unwrap().extract();
    /// assert_eq!(pewei.try_total_energy(), Ok(15));
    /// ```
    /// The fold returns the first unrepresentable addition.
    ///
    /// # Errors
    ///
    /// Returns [`ReconstructionError::UnrepresentableAddition`] when a
    /// performed addition has no represented result.
    pub fn try_total_energy(&self) -> Result<V, ReconstructionError> {
        let mut acc = V::zero();
        for layer in &self.layers {
            for t in &layer.transitions {
                acc = acc
                    .checked_add(t.baseline)
                    .ok_or(ReconstructionError::UnrepresentableAddition)?;
            }
            for t in &layer.terminals {
                acc = acc
                    .checked_add(t.intensity)
                    .ok_or(ReconstructionError::UnrepresentableAddition)?;
            }
        }
        Ok(acc)
    }

    /// Sum image energy, panicking if the detached fold is not representable.
    ///
    /// # Panics
    ///
    /// Panics when a transition baseline or terminal intensity cannot be
    /// added to the accumulated image total.
    #[must_use]
    pub fn total_energy(&self) -> V {
        self.try_total_energy()
            .unwrap_or_else(|_| panic!("Pewei::total_energy(): unrepresentable detached addition"))
    }
}

impl<C: Coordinate, V: Accumulator + Proratable> Pewei<C, V> {
    /// Reconstruct a signal estimate from the first `max_layer + 1`
    /// layers of this PEWEI.
    ///
    /// Returns a `Vec<Span<C, V>>` that partitions
    /// `[domain_start, domain_end)` with no gaps and no overlaps.
    /// Each span's intensity includes all ancestral baselines,
    /// pro-rated to the span's width (ADR-M-023, DC-023-2).
    ///
    /// # Energy conservation
    ///
    /// For additive-consistent nonnegative integer images with representable
    /// totals, successful reconstruction conserves represented mass. Validation
    /// checks both-visible totals for declared exact addition; rounded and
    /// undeclared carriers receive no exact-total certificate.
    /// Floating operations can round at each addition, subtraction and
    /// pro-rating step. A certified clamp increases represented output
    /// energy by only the magnitude replaced by zero; other roundoff is
    /// separate from that clamp amount.
    ///
    /// # Integer rounding
    ///
    /// Built-in unsigned values partition an expanded background into
    /// complementary left and right contributions: 11 becomes 5 and 6.
    /// The odd unit belongs to the geometric right half regardless of
    /// which child is visible. A cell not expanded is not partitioned.
    ///
    /// # Panics
    ///
    /// Panics with a reconstruction error if geometry is invalid, a performed
    /// addition, subtraction or partition is unrepresentable, or a
    /// nonnegative span has a negative intensity that cannot be certified as rounding noise. A scalar image carries no
    /// certificate: a nonnegative float span that rounds negative can panic
    /// here even on an untouched in-memory extraction. Use
    /// [`try_reconstruct`](Self::try_reconstruct) to handle refusal or
    /// [`GvGraph::try_reconstruct`](crate::GvGraph::try_reconstruct) to retain
    /// the graph's private bound. Integer halves are complementary and floating
    /// arithmetic can round independently of any certified clamp.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// # use torrust_mudlark::{CheckedConfig, GvGraph, Span};
    /// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// g.observe(42, 10u64).unwrap();
    /// g.observe(200, 5u64).unwrap();
    /// let pewei = g.ready().unwrap().extract();
    /// let spans = pewei.reconstruct(pewei.layer_count().saturating_sub(1));
    ///
    /// // Spans partition the full domain with no gaps.
    /// assert_eq!(spans.first().unwrap().start, 0);
    /// assert_eq!(spans.last().unwrap().end, torrust_mudlark::Endpoint::Value(256));
    /// for w in spans.windows(2) {
    ///     assert_eq!(w[0].end, torrust_mudlark::Endpoint::Value(w[1].start));
    /// }
    ///
    /// // Energy conservation: span intensities sum to total energy.
    /// let sum: u64 = spans.iter().map(|s| s.intensity).sum();
    /// assert_eq!(sum, pewei.total_energy());
    /// ```
    #[must_use]
    pub fn reconstruct(&self, max_layer: usize) -> Vec<Span<C, V>> {
        self.try_reconstruct(max_layer)
            .expect("PEWEI reconstruction refused an invalid or uncertified span")
    }

    /// Reconstruct with explicit geometry, arithmetic and residual errors.
    /// A scalar image has no arithmetic history, including an untouched
    /// in-memory extraction or a serde round trip. IEEE-derived non-finite
    /// results are returned as computed.
    ///
    /// # Errors
    ///
    /// Returns [`ReconstructionError`] for malformed geometry, unrepresentable
    /// addition, subtraction or partition, or a negative nonnegative-domain span without a usable
    /// certificate (or beyond that certificate).
    pub fn try_reconstruct(&self, max_layer: usize) -> Result<Vec<Span<C, V>>, ReconstructionError> {
        self.reconstruct_internal(max_layer, None)
    }

    fn reconstruct_internal(
        &self,
        max_layer: usize,
        bounds: Option<(&[BoundLayer<V>], bool)>,
    ) -> Result<Vec<Span<C, V>>, ReconstructionError> {
        self.validate().map_err(ReconstructionError::InvalidGeometry)?;
        if self.layers.is_empty() {
            return Ok(vec![Span {
                start: self.domain_start,
                end: self.domain_end,
                intensity: V::zero(),
                depth: 0,
            }]);
        }
        let max_layer = max_layer.min(self.layers.len() - 1);
        let visible = &self.layers[..=max_layer];
        let lookup = RegionLookup::build(visible);
        let estimated = visible.iter().map(|l| l.terminals.len() + l.transitions.len()).sum::<usize>() + 1;
        let mut output = Vec::with_capacity(estimated);
        let context = DescentContext {
            lookup: &lookup,
            layers: visible,
            bounds,
            domain_bits: self.domain_bits,
        };
        descend(
            &context,
            (self.domain_start, self.domain_end),
            0,
            if bounds.is_some() {
                DetachedValue::represented_leaf(crate::traits::consistency::RepresentedLeaf::zero())
            } else {
                DetachedValue::scalar(V::zero())
            },
            &mut output,
        )?;
        Ok(output)
    }
}

// ── RegionLookup (private) ───────────────────────────────────────────

/// A reference into the `layers` slice — either a transition or a
/// terminal, identified by `(layer_index, item_index)`.
///
/// Stored in a parallel `nodes` array, only touched once after the
/// binary search on the `starts` array has landed.
#[derive(Debug, Clone, Copy)]
enum NodeRef {
    Transition { layer: u32, idx: u32 },
    Terminal { layer: u32, idx: u32 },
}

/// Structure-of-Arrays depth bucket for bandwidth-efficient lookup.
///
/// Binary search runs on `starts` only (8 bytes per element for
/// `u64`). The `nodes` array is parallel and indexed by the search
/// result — touched exactly once, after the search lands.
///
/// At GB-scale PEWEIs the search working set is ~3× smaller than
/// an interleaved `(start, NodeRef)` layout, keeping more of the
/// searched data in cache.
struct DepthBucket<C: Coordinate> {
    starts: Vec<C>,
    nodes: Vec<NodeRef>,
}

/// Depth-bucketed lookup table for PEWEI reconstruction.
///
/// Indexed by G-Tree depth. Each bucket's `starts` array is sorted,
/// enabling binary search. Within a given G-depth, `start` is unique
/// (dyadic intervals at the same scale never share a start position),
/// so `(depth, start)` is a unique key.
///
/// Entries are index-based references into the original `layers`
/// slice — no field values are copied into the table.
struct RegionLookup<C: Coordinate> {
    by_depth: Vec<DepthBucket<C>>,
}

impl<C: Coordinate> RegionLookup<C> {
    /// Build the lookup from visible layers.
    ///
    /// Cost: $O(n \log n)$ — one pass to collect, then sort each
    /// depth bucket.
    fn build<V: Accumulator>(layers: &[Layer<C, V>]) -> Self {
        let max_depth = layers
            .iter()
            .flat_map(|l| {
                l.transitions
                    .iter()
                    .map(|t| t.depth)
                    .chain(l.terminals.iter().map(|t| t.depth))
            })
            .max()
            .unwrap_or(0) as usize;

        // Collect (start, NodeRef) pairs per depth, then split into
        // parallel arrays after sorting.
        let mut pairs: Vec<Vec<(C, NodeRef)>> = (0..=max_depth).map(|_| Vec::new()).collect();

        #[allow(clippy::cast_possible_truncation)] // layer/item indices ≤ u32::MAX for any realistic PEWEI
        for (li, layer) in layers.iter().enumerate() {
            for (ti, t) in layer.transitions.iter().enumerate() {
                pairs[t.depth as usize].push((
                    t.start,
                    NodeRef::Transition {
                        layer: li as u32,
                        idx: ti as u32,
                    },
                ));
            }
            for (ti, t) in layer.terminals.iter().enumerate() {
                pairs[t.depth as usize].push((
                    t.start,
                    NodeRef::Terminal {
                        layer: li as u32,
                        idx: ti as u32,
                    },
                ));
            }
        }

        // Sort each bucket by `start`, then split into SoA.
        // Safety: coordinates from `extract()` are dyadic arithmetic
        // on valid inputs — NaN is structurally unreachable.
        let by_depth = pairs
            .into_iter()
            .map(|mut bucket| {
                bucket.sort_by(|a, b| a.0.total_cmp(&b.0));
                let (starts, nodes) = bucket.into_iter().unzip();
                DepthBucket { starts, nodes }
            })
            .collect();

        Self { by_depth }
    }

    /// Look up the node reference at `(g_depth, start)`.
    ///
    /// Binary search touches only the `starts` array. The `nodes`
    /// entry is read once at the final index.
    ///
    /// Returns `None` if no PEWEI node exists at that position
    /// (gap region — background only).
    fn get(&self, start: C, g_depth: usize) -> Option<NodeRef> {
        let bucket = self.by_depth.get(g_depth)?;
        // Safety: same NaN argument as `build()`.
        let idx = bucket.starts.binary_search_by(|s| s.total_cmp(&start)).ok()?;
        Some(bucket.nodes[idx])
    }
}

// ── descend (private) ────────────────────────────────────────────────

/// A scalar and its optional enclosure of the represented reference.
#[derive(Clone, Copy)]
struct DetachedValue<V: Accumulator> {
    center: V,
    tracked: Option<Tracked<V>>,
}

/// A validated detached transition baseline at the reconstruction boundary.
pub struct DetachedBaseline<V: Accumulator>(V);

impl<V: Accumulator> DetachedBaseline<V> {
    const fn new(center: V) -> Self {
        Self(center)
    }

    pub(crate) const fn center(&self) -> V {
        self.0
    }
}

impl<V: Accumulator> DetachedValue<V> {
    const fn scalar(center: V) -> Self {
        Self { center, tracked: None }
    }

    fn represented_leaf(leaf: crate::traits::consistency::RepresentedLeaf<V>) -> Self {
        Self {
            center: leaf.center(),
            tracked: Some(Tracked::from_leaf(leaf)),
        }
    }

    const fn stored(tracked: Tracked<V>) -> Self {
        Self {
            center: tracked.parts().0,
            tracked: Some(tracked),
        }
    }

    fn add(self, right: Self) -> Result<Self, ReconstructionError> {
        match self.tracked.zip(right.tracked) {
            Some((a, b)) => a
                .checked_add(b)
                .map(Self::stored)
                .ok_or(ReconstructionError::UnrepresentableAddition),
            None => self
                .center
                .checked_add(right.center)
                .map(|center| Self { center, tracked: None })
                .ok_or(ReconstructionError::UnrepresentableAddition),
        }
    }

    fn sub(self, right: Self) -> Result<Self, ReconstructionError> {
        match self.tracked.zip(right.tracked) {
            Some((a, b)) => a
                .checked_sub(b)
                .map(Self::stored)
                .ok_or(ReconstructionError::UnrepresentableSubtraction),
            None => self
                .center
                .checked_sub(right.center)
                .map(|center| Self { center, tracked: None })
                .ok_or(ReconstructionError::UnrepresentableSubtraction),
        }
    }

    fn emit(self, domain_certified: bool) -> Result<V, ReconstructionError> {
        if V::DOMAIN == ValueDomain::Signed {
            return Ok(self.center);
        }
        match self.center.partial_cmp(&V::zero()) {
            Some(std::cmp::Ordering::Less) => {
                if exact_reconstruction::<V>() {
                    return Err(ReconstructionError::NegativeExact);
                }
                if !domain_certified {
                    return Err(ReconstructionError::NegativeWithoutEvidence);
                }
                match self.tracked.and_then(Tracked::negative_within_bound) {
                    Some(true) => Ok(V::zero()),
                    Some(false) => Err(ReconstructionError::NegativeBeyondBound),
                    None => Err(ReconstructionError::NegativeWithoutEvidence),
                }
            }
            _ => Ok(self.center),
        }
    }
}

impl<V: Accumulator + Proratable> DetachedValue<V> {
    fn checked_partition_half(self) -> Result<(Self, Self), ReconstructionError> {
        self.tracked
            .map_or_else(
                || {
                    self.center
                        .checked_partition_half()
                        .map(|(left, right)| (Self::scalar(left), Self::scalar(right)))
                },
                |value| {
                    value
                        .checked_partition_half()
                        .map(|(left, right)| (Self::stored(left), Self::stored(right)))
                },
            )
            .ok_or(ReconstructionError::UnrepresentablePartition)
    }
}

fn node_total<C: Coordinate, V: Accumulator>(
    layers: &[Layer<C, V>],
    bounds: Option<(&[BoundLayer<V>], bool)>,
    nr: NodeRef,
) -> DetachedValue<V> {
    match nr {
        NodeRef::Terminal { layer, idx } => {
            let center = layers[layer as usize].terminals[idx as usize].intensity;
            bounds.map_or_else(
                || DetachedValue::scalar(center),
                |(items, _)| DetachedValue::stored(items[layer as usize].terminals[idx as usize]),
            )
        }
        NodeRef::Transition { layer, idx } => {
            let center = layers[layer as usize].transitions[idx as usize].total;
            bounds.map_or_else(
                || DetachedValue::scalar(center),
                |(items, _)| DetachedValue::stored(items[layer as usize].transitions[idx as usize]),
            )
        }
    }
}

struct DescentContext<'a, C: Coordinate, V: Accumulator> {
    lookup: &'a RegionLookup<C>,
    layers: &'a [Layer<C, V>],
    bounds: Option<(&'a [BoundLayer<V>], bool)>,
    domain_bits: u32,
}

fn descend<C: Coordinate, V: Accumulator + Proratable>(
    context: &DescentContext<'_, C, V>,
    region: (C, Endpoint<C>),
    g_depth: usize,
    accumulated: DetachedValue<V>,
    output: &mut Vec<Span<C, V>>,
) -> Result<(), ReconstructionError> {
    let lookup = context.lookup;
    let layers = context.layers;
    let bounds = context.bounds;
    let domain_bits = context.domain_bits;
    let (start, end) = region;
    let certified = bounds.is_some_and(|(_, valid)| valid);
    match lookup.get(start, g_depth) {
        None => output.push(Span {
            start,
            end,
            intensity: accumulated.emit(certified)?,
            depth: u32::try_from(g_depth)
                .map_err(|_| ReconstructionError::InvalidGeometry(GeometryError::new("depth exceeds image range")))?,
        }),
        Some(nr @ NodeRef::Terminal { layer, idx }) => {
            let t = &layers[layer as usize].terminals[idx as usize];
            let value = accumulated.add(node_total(layers, bounds, nr))?;
            output.push(Span {
                start,
                end,
                intensity: value.emit(certified)?,
                depth: t.depth,
            });
        }
        Some(NodeRef::Transition { layer, idx }) => {
            let tr = &layers[layer as usize].transitions[idx as usize];
            let baseline = if bounds.is_some() {
                let baseline = DetachedBaseline::new(tr.baseline);
                DetachedValue::represented_leaf(crate::traits::consistency::RepresentedLeaf::from_detached_baseline(&baseline))
            } else {
                DetachedValue::scalar(tr.baseline)
            };
            // Validation covers both single-child subtractions and the
            // combined path. Descent still checks each performed operation.
            let total = node_total(layers, bounds, NodeRef::Transition { layer, idx });
            let mid = C::midpoint(start, tr.depth, domain_bits).expect("transition must have children");
            let child_depth = g_depth + 1;
            let left_ref = lookup.get(start, child_depth);
            let right_ref = lookup.get(mid, child_depth);
            match (left_ref, right_ref) {
                (Some(_), Some(_)) => {
                    let (left_bg, right_bg) = accumulated.add(baseline)?.checked_partition_half()?;
                    descend(context, (start, Endpoint::Value(mid)), child_depth, left_bg, output)?;
                    descend(context, (mid, end), child_depth, right_bg, output)?;
                }
                (Some(left_nr), None) => {
                    let (left_bg, right_bg) = accumulated.add(baseline)?.checked_partition_half()?;
                    descend(context, (start, Endpoint::Value(mid)), child_depth, left_bg, output)?;
                    let remainder = total.sub(baseline)?.sub(node_total(layers, bounds, left_nr))?;
                    output.push(Span {
                        start: mid,
                        end,
                        intensity: right_bg.add(remainder)?.emit(certified)?,
                        depth: tr.depth + 1,
                    });
                }
                (None, Some(right_nr)) => {
                    let (left_bg, right_bg) = accumulated.add(baseline)?.checked_partition_half()?;
                    let remainder = total.sub(baseline)?.sub(node_total(layers, bounds, right_nr))?;
                    output.push(Span {
                        start,
                        end: Endpoint::Value(mid),
                        intensity: left_bg.add(remainder)?.emit(certified)?,
                        depth: tr.depth + 1,
                    });
                    descend(context, (mid, end), child_depth, right_bg, output)?;
                }
                (None, None) => output.push(Span {
                    start,
                    end,
                    intensity: accumulated.add(total)?.emit(certified)?,
                    depth: tr.depth,
                }),
            }
        }
    }
    Ok(())
}

// ── Layer ────────────────────────────────────────────────────────────

/// One depth-level of the significance hierarchy
///
/// Layer 0 contains the dominant energy structures — the most
/// significant regions the index has identified. Each subsequent
/// layer adds finer spatial detail that was validated against the
/// layers above.
///
/// *Photographic analogy:* a **dye-coupler layer** — coarse
/// densities first, fine detail overlaid progressively
/// (cf. Kodachrome's multi-layer process).
///
/// Within each layer, two populations appear:
///
/// - **`transitions`**: regions where sub-scale structure was
///   confirmed — the index found meaningful spatial variation
///   inside. Each carries a `baseline` (pre-subdivision energy)
///   and `refinement` (energy from finer scales).
/// - **`terminals`**: leaf regions with no further subdivision —
///   the finest-resolution measurements available.
///
/// Nodes within a layer are ordered by BFS encounter order,
/// mirroring the V-Tree's competitive ranking.
///
/// # Examples
///
/// ```
/// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
/// # use torrust_mudlark::{CheckedConfig, GvGraph, Layer};
/// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
/// # g.observe(42, 10u64).unwrap();
/// let pewei = g.ready().unwrap().extract();
///
/// // Layers are ordered by significance (most significant first).
/// assert!(!pewei.layers.is_empty());
///
/// // Each layer has two populations: transitions and terminals.
/// for layer in &pewei.layers {
///     // Transitions: regions where the index found structure inside.
///     for tr in &layer.transitions {
///         assert!(tr.total >= tr.baseline);
///     }
///     // Terminals: leaf regions with no further subdivision.
///     for t in &layer.terminals {
///         assert!(t.end.contains_from(t.start, t.start));
///     }
/// }
///
/// // At least one terminal exists across all layers.
/// assert!(pewei.layers.iter().any(|l| !l.terminals.is_empty()));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Layer<C: Coordinate, V: Accumulator> {
    /// Phase-transition nodes at this V-Tree depth.
    pub transitions: Vec<Transition<C, V>>,
    /// Terminal (leaf) nodes at this V-Tree depth.
    pub terminals: Vec<Terminal<C, V>>,
}

// ── Transition ───────────────────────────────────────────────────────

/// A region where the index confirmed sub-scale spatial structure
///
/// *Photographic analogy:* the **crystal-aggregate boundary** —
/// where macro-density gives way to resolved micro-structure.
///
/// When accumulated observations in a region exceed the split
/// threshold, the index subdivides and creates child nodes to
/// capture finer detail. The transition node records both the
/// **baseline** (energy accumulated before subdivision) and the
/// **total** (baseline + all descendant contributions). The
/// mathematical difference, `refinement = total - baseline`, measures how much
/// energy the finer scales contributed. The graph extractor folds actual child
/// sums for this field, so rounded scalar bits can differ from subtraction.
///
/// During [`Pewei::reconstruct()`], the baseline is pro-rated as
/// uniform background across the region while children layer
/// finer structure on top.
///
/// Regions where only one half has been further subdivided
/// (semi-internal) are also classified as transitions: one half
/// is covered by a child while the other remains on this node.
///
/// *Analogy: a **crystal-aggregate boundary** — the edge within the
/// emulsion where macro-density (`baseline`) gives way to resolved
/// micro-structure (`refinement`).*
///
/// # Examples
///
/// ```
/// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
/// # use torrust_mudlark::{CheckedConfig, GvGraph, Transition};
/// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
/// // Concentrate enough energy to trigger splits and create transitions.
/// for _ in 0..20 {
///     g.observe(42, 10u64).unwrap();
/// }
/// let pewei = g.ready().unwrap().extract();
/// let transitions: Vec<&Transition<u64, u64>> =
///     pewei.layers.iter().flat_map(|l| &l.transitions).collect();
/// if let Some(tr) = transitions.first() {
///     assert!(tr.end.contains_from(tr.start, tr.start));
///     assert!(tr.total >= tr.baseline);
///     assert_eq!(tr.refinement, tr.total - tr.baseline);
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Transition<C: Coordinate, V: Accumulator> {
    /// Lower bound of the dyadic range (inclusive).
    pub start: C,
    /// Upper bound of the dyadic range (exclusive).
    pub end: Endpoint<C>,
    /// Baseline energy: `g.own` — energy before structure was confirmed.
    pub baseline: V,
    /// Total energy: `g.sum` — baseline + all descendant contributions.
    pub total: V,
    /// Refinement energy. Graph extraction folds the current child sums;
    /// rounded bits may differ from `total - baseline`. Stored for convenience
    /// (DC-021-2 Option C).
    pub refinement: V,
    /// G-Tree depth of this node.
    pub depth: u32,
    /// V-Tree depth at extraction time (= BFS depth).
    pub v_depth: u32,
}

impl<C: Coordinate, V: Accumulator + Weighable> Transition<C, V> {
    /// Local signal-to-noise ratio: `refinement / baseline`
    ///
    /// Measures confidence that the sub-scale structure in this
    /// region is meaningful. A high ratio indicates strong spatial
    /// variation relative to the background; a low ratio means the
    /// refinement is small compared to the pre-subdivision energy.
    ///
    /// Returns `None` when baseline is zero (no direct accumulation
    /// at this node, so the ratio is undefined).
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// # use torrust_mudlark::{CheckedConfig, GvGraph};
    /// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// # for _ in 0..20 { g.observe(42, 10u64).unwrap(); }
    /// let pewei = g.ready().unwrap().extract();
    /// for tr in pewei.layers.iter().flat_map(|l| &l.transitions) {
    ///     match tr.snr() {
    ///         Some(ratio) => assert!(ratio >= 0.0),
    ///         None => { /* baseline is zero */ }
    ///     }
    /// }
    /// ```
    #[must_use]
    pub fn snr(&self) -> Option<f64> {
        let b = self.baseline.weight();
        if b == 0.0 {
            return None;
        }
        Some(self.refinement.weight() / b)
    }
}

impl<C: Coordinate, V: Accumulator> Transition<C, V> {
    /// Width of this node's interval: `end - start`.
    ///
    /// # Panics
    ///
    /// Panics if the end lies below the start or, for float coordinates, if a
    /// boundary is not finite or the end is `AboveMax`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// # use torrust_mudlark::{CheckedConfig, GvGraph};
    /// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// # for _ in 0..20 { g.observe(42, 10u64).unwrap(); }
    /// let pewei = g.ready().unwrap().extract();
    /// for tr in pewei.layers.iter().flat_map(|l| &l.transitions) {
    ///     assert_eq!(tr.width(), torrust_mudlark::Extent::Value(tr.end.value().unwrap() - tr.start));
    /// }
    /// ```
    #[inline]
    #[must_use]
    pub fn width(&self) -> Extent<C> {
        C::width(self.start, self.end)
    }
}

// ── Terminal ─────────────────────────────────────────────────────────

/// A terminal (leaf) node: a region at the finest resolution the
/// index has resolved
///
/// *Photographic analogy:* a **fully resolved grain** — the
/// smallest developable unit with no internal structure.
///
/// Terminals represent the leaf-level measurements of the spatial
/// index — regions with no further subdivision. Each terminal's
/// `intensity` is the total accumulated energy from all observations
/// routed to this region.
///
/// In a [`Pewei`], terminals in early layers carry the most
/// significant leaf measurements; terminals in deeper layers
/// represent progressively finer or less significant regions.
///
/// *Analogy: a **fully resolved grain** — the smallest developable
/// unit in the emulsion. No internal structure; a single crystal,
/// a single density reading.*
///
/// # Examples
///
/// ```
/// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
/// # use torrust_mudlark::{CheckedConfig, GvGraph, Terminal};
/// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
/// # g.observe(42, 10u64).unwrap();
/// let pewei = g.ready().unwrap().extract();
/// let terminals: Vec<&Terminal<u64, u64>> =
///     pewei.layers.iter().flat_map(|l| &l.terminals).collect();
/// assert!(!terminals.is_empty());
///
/// let t = terminals[0];
/// assert!(t.end.contains_from(t.start, t.start));
/// // Each terminal carries its spatial extent and accumulated energy.
/// let _range = (t.start, t.end);      // dyadic half-open interval
/// let _energy = t.intensity;           // total routed energy (zero is valid)
/// let _resolution = t.depth;           // G-Tree depth (spatial resolution)
/// let _significance = t.v_depth;       // V-Tree depth (layer ordering)
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Terminal<C: Coordinate, V: Accumulator> {
    /// Lower bound of the dyadic range (inclusive).
    pub start: C,
    /// Upper bound of the dyadic range (exclusive).
    pub end: Endpoint<C>,
    /// Intensity: `g.own` (= `g.sum` for terminals).
    pub intensity: V,
    /// G-Tree depth of this node.
    pub depth: u32,
    /// V-Tree depth at extraction time (= BFS depth).
    pub v_depth: u32,
}

impl<C: Coordinate, V: Accumulator> Terminal<C, V> {
    /// Width of this node's interval: `end - start`.
    ///
    /// # Panics
    ///
    /// Panics if the end lies below the start or, for float coordinates, if a
    /// boundary is not finite or the end is `AboveMax`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// # use torrust_mudlark::{CheckedConfig, GvGraph};
    /// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// # g.observe(42, 10u64).unwrap();
    /// let pewei = g.ready().unwrap().extract();
    /// for t in pewei.layers.iter().flat_map(|l| &l.terminals) {
    ///     assert_eq!(t.width(), torrust_mudlark::Extent::Value(t.end.value().unwrap() - t.start));
    /// }
    /// ```
    #[inline]
    #[must_use]
    pub fn width(&self) -> Extent<C> {
        C::width(self.start, self.end)
    }
}

#[cfg(test)]
mod tests {
    //! | Test | Focus |
    //! | --- | --- |
    //! | `detached_hidden_remainder_refuses_unrepresentable_subtraction` | checked hidden-part subtraction reports its error |

    use super::{DetachedValue, ReconstructionError};

    #[test]
    fn detached_hidden_remainder_refuses_unrepresentable_subtraction() {
        let total = DetachedValue::<u8>::scalar(0);
        let hidden_part = DetachedValue::<u8>::scalar(1);
        assert_eq!(
            total.sub(hidden_part).map(|value| value.center),
            Err(ReconstructionError::UnrepresentableSubtraction)
        );
    }
}
