// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! PEWEI extraction snapshot types.
//!
//! A [`Pewei`] is an owned, serialisable **V-depth-ordered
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
//! | [`Layer`]      | One dye-coupler layer at a V-Tree depth.              |
//! | [`Transition`] | Crystal-aggregate boundary (macro → micro density).   |
//! | [`Terminal`]   | Fully resolved grain — single crystal, single density.|
//!
//! ## Structure
//!
//! The snapshot is a sequence of **layers** ordered by increasing
//! V-Tree depth. The layer index does not rank value or spatial detail.
//! Within each layer, two populations appear:
//!
//! | Type           | Description                                          |
//! |----------------|------------------------------------------------------|
//! | [`Pewei`]      | Top-level snapshot: domain bounds + layers.           |
//! | [`Layer`]      | One V-Tree depth-level of the image.                   |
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
//! // Make a contact print — extract the layered snapshot.
//! let pewei = g.ready().unwrap().extract();
//!
//! // Walk the V-depth layers.
//! for layer in &pewei.layers {
//!     for tr in &layer.transitions {
//!         // Regions with confirmed sub-structure.
//!         let _ = (tr.start, tr.end, tr.baseline, tr.children_total);
//!     }
//!     for t in &layer.terminals {
//!         // Leaf regions — finest-resolution measurements.
//!         let _ = (t.start, t.end, t.intensity);
//!     }
//! }
//!
//! // Reconstruct a signal estimate from all layers.
//! let spans = pewei.reconstruct(pewei.layer_count().saturating_sub(1), torrust_mudlark::ValidationAcceptance::AcceptValidOrIndeterminate);
//! assert_eq!(spans.first().unwrap().start, 0);
//! assert_eq!(spans.last().unwrap().end, torrust_mudlark::Endpoint::Value(256));
//!
//! // Truncate to layer 0 only for a coarser, more compact view.
//! let coarse = pewei.reconstruct(0, torrust_mudlark::ValidationAcceptance::AcceptValidOrIndeterminate);
//! assert!(coarse.len() <= spans.len());
//! ```
//!
//! ## Removed validation call patterns
//!
//! discarded status:
//!
//! ```compile_fail,E0599
//! use torrust_mudlark::{GeometryError, Pewei};
//! fn old(image: &Pewei<u64, u64>) {
//!     let _: usize = std::mem::size_of::<GeometryError>();
//!     let _ = image.validate().is_ok();
//! }
//! ```
//!
//! expect:
//!
//! ```compile_fail,E0599
//! use torrust_mudlark::{GeometryError, Pewei};
//! fn old(image: &Pewei<u64, u64>) {
//!     let _: usize = std::mem::size_of::<GeometryError>();
//!     image.validate().expect("valid image");
//! }
//! ```
//!
//! unwrap:
//!
//! ```compile_fail,E0599
//! use torrust_mudlark::{GeometryError, Pewei};
//! fn old(image: &Pewei<u64, u64>) {
//!     let _: usize = std::mem::size_of::<GeometryError>();
//!     image.validate().unwrap();
//! }
//! ```
//!
//! bare call:
//!
//! ```compile_fail,E0599
//! use torrust_mudlark::{GeometryError, Pewei};
//! fn old(image: &Pewei<u64, u64>) {
//!     let _: usize = std::mem::size_of::<GeometryError>();
//!     image.validate();
//! }
//! ```
//!
//! discarded result:
//!
//! ```compile_fail,E0599
//! use torrust_mudlark::{GeometryError, Pewei};
//! fn old(image: &Pewei<u64, u64>) {
//!     let _: usize = std::mem::size_of::<GeometryError>();
//!     let _ = image.validate();
//! }
//! ```
//!
//! drop:
//!
//! ```compile_fail,E0599
//! use torrust_mudlark::{GeometryError, Pewei};
//! fn old(image: &Pewei<u64, u64>) {
//!     let _: usize = std::mem::size_of::<GeometryError>();
//!     drop(image.validate());
//! }
//! ```
//!
//! typed result:
//!
//! ```compile_fail,E0599
//! use torrust_mudlark::{GeometryError, Pewei};
//! fn old(image: &Pewei<u64, u64>) {
//!     let _: Result<(), GeometryError> = image.validate();
//! }
//! ```
//!
//! associated function:
//!
//! ```compile_fail,E0599
//! use torrust_mudlark::{GeometryError, Pewei};
//! fn old(image: &Pewei<u64, u64>) {
//!     let _: usize = std::mem::size_of::<GeometryError>();
//!     let _ = Pewei::validate(image);
//! }
//! ```
//!
//! Question-mark propagation:
//!
//! ```compile_fail,E0599
//! use torrust_mudlark::{GeometryError, Pewei};
//! fn old(image: &Pewei<u64, u64>) -> Result<(), GeometryError> {
//!     image.validate()?;
//!     Ok(())
//! }
//! ```
//!
//! Old reconstruction arities also fail:
//!
//! ```compile_fail,E0061
//! use torrust_mudlark::Pewei;
//! fn old(image: &Pewei<u64, u64>) { let _ = image.reconstruct(0); }
//! ```
//!
//! ```compile_fail,E0061
//! use torrust_mudlark::Pewei;
//! fn old(image: &Pewei<u64, u64>) { let _ = image.try_reconstruct(0); }
//! ```
//!
//! ```compile_fail,E0061
//! use torrust_mudlark::GvGraph;
//! fn old(graph: &GvGraph<u64, u64, 8>) { let _ = graph.try_reconstruct(0); }
//! ```
//!
//! An assessment is not a two-outcome result:
//!
//! ```compile_fail,E0599
//! use torrust_mudlark::Pewei;
//! fn old(image: &Pewei<u64, u64>) { let _ = image.assess_validity().is_ok(); }
//! ```
//!
//! ```compile_fail,E0599
//! use torrust_mudlark::Pewei;
//! fn old(image: &Pewei<u64, u64>) { image.assess_validity().expect("valid"); }
//! ```
//!
//! ```compile_fail,E0599
//! use torrust_mudlark::Pewei;
//! fn old(image: &Pewei<u64, u64>) { image.assess_validity().unwrap(); }
//! ```
//!
//! ```compile_fail,E0277
//! use torrust_mudlark::{GeometryError, Pewei};
//! fn old(image: &Pewei<u64, u64>) -> Result<(), GeometryError> {
//!     image.assess_validity()?;
//!     Ok(())
//! }
//! ```
//!
//! ```compile_fail,E0308
//! use torrust_mudlark::{GeometryError, Pewei};
//! fn old(image: &Pewei<u64, u64>) {
//!     let _: Result<(), GeometryError> = image.assess_validity();
//! }
//! ```
//!
//! Explicit acceptance compiles:
//!
//! ```
//! use torrust_mudlark::{GeometryError, ImageValidation, ImageValidationError, Pewei};
//! fn strict(image: &Pewei<u64, u64>) -> Result<(), ImageValidationError> {
//!     image.assess_validity().require_valid()?;
//!     Ok(())
//! }
//! fn permissive(image: &Pewei<u64, u64>) -> Result<(), GeometryError> {
//!     image.assess_validity().accept_valid_or_indeterminate()?;
//!     Ok(())
//! }
//! fn inspect(image: &Pewei<u64, u64>) {
//!     match image.assess_validity() {
//!         ImageValidation::Valid(_) | ImageValidation::Indeterminate(_) => {},
//!         ImageValidation::Invalid(_) => {},
//!     }
//! }
//! fn reconstruct(image: &Pewei<u64, u64>, graph: &torrust_mudlark::GvGraph<u64, u64, 8>) {
//!     use torrust_mudlark::ValidationAcceptance;
//!     let _ = image.try_reconstruct(0, ValidationAcceptance::RequireValid);
//!     let _ = image.reconstruct(0, ValidationAcceptance::AcceptValidOrIndeterminate);
//!     let _ = graph.try_reconstruct(0, ValidationAcceptance::RequireValid);
//! }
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

use crate::invariants::{ConsistencyFinding, ConsistencyOutcome, ValidationStatus};
use crate::traits::consistency::{RelationKind, RepresentedLeaf, Tracked, domain_certified, exact_reconstruction, image_bits};
use crate::traits::{Accumulator, Coordinate, Proratable, ValueDomain, Weighable};
use crate::view::Span;
use crate::{Endpoint, Extent, GeometryError};

type Evidence<V> = <<V as Accumulator>::Consistency as crate::traits::consistency::private::SealedPolicy<V>>::Evidence;
type BoundEvidence<'a, V> = (&'a [BoundLayer<V>], &'a Evidence<V>, Tracked<V>);

/// Assessment of the obligations requested by a progressive image.
#[derive(Debug)]
pub enum ImageValidation {
    /// Every requested obligation was established.
    Valid(crate::InvariantReport),
    /// At least one obligation was disproved.
    Invalid(GeometryError),
    /// No obligation was disproved, but one could not be established.
    Indeterminate(crate::InvariantReport),
}

/// Refusal from requiring a particular validation outcome.
#[derive(Debug)]
pub enum ImageValidationError {
    /// The image disproves a required relation.
    Invalid(GeometryError),
    /// The available evidence does not establish a required relation.
    Indeterminate(crate::InvariantReport),
}

impl std::fmt::Display for ImageValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(error) => write!(f, "invalid progressive image: {error}"),
            Self::Indeterminate(report) => write!(f, "indeterminate progressive image: {report:?}"),
        }
    }
}

impl std::error::Error for ImageValidationError {}

impl ImageValidation {
    fn accept(self, acceptance: ValidationAcceptance) -> Result<crate::InvariantReport, ReconstructionError> {
        match acceptance {
            ValidationAcceptance::RequireValid => self.require_valid().map_err(|error| match error {
                ImageValidationError::Invalid(error) => ReconstructionError::InvalidGeometry(error),
                ImageValidationError::Indeterminate(report) => {
                    ReconstructionError::IndeterminateValidation(format!("{report:?}"))
                }
            }),
            ValidationAcceptance::AcceptValidOrIndeterminate => self
                .accept_valid_or_indeterminate()
                .map_err(ReconstructionError::InvalidGeometry),
        }
    }
    /// Require every requested obligation to have been established.
    ///
    /// # Errors
    ///
    /// Returns an error when the image is invalid or its evidence is indeterminate.
    pub fn require_valid(self) -> Result<crate::InvariantReport, ImageValidationError> {
        match self {
            Self::Valid(report) => Ok(report),
            Self::Invalid(error) => Err(ImageValidationError::Invalid(error)),
            Self::Indeterminate(report) => Err(ImageValidationError::Indeterminate(report)),
        }
    }

    /// Accept established or unresolved relations, but never a disproved one.
    ///
    /// # Errors
    ///
    /// Returns the disproved image relation.
    pub fn accept_valid_or_indeterminate(self) -> Result<crate::InvariantReport, GeometryError> {
        match self {
            Self::Valid(report) | Self::Indeterminate(report) => Ok(report),
            Self::Invalid(error) => Err(error),
        }
    }
}

/// The assessment outcome a reconstruction caller accepts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValidationAcceptance {
    /// Refuse if any requested relation remains indeterminate.
    RequireValid,
    /// Accept uncertainty, while still refusing a known failure.
    AcceptValidOrIndeterminate,
}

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
    /// Strict validation could not establish a required numerical relation.
    IndeterminateValidation(String),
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
            Self::IndeterminateValidation(reason) => write!(f, "indeterminate PEWEI validation: {reason}"),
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
    root_binding: (C, Endpoint<C>, u32, u32, Option<u32>, V),
    root_pair: Option<Tracked<V>>,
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
                            bits: [
                                image_bits(item.baseline),
                                image_bits(item.total),
                                image_bits(item.children_total),
                            ],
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
            image.root_total,
        );
        Self {
            image,
            layers,
            evidence,
            binding,
            root_binding,
            root_pair: None,
        }
    }

    pub(crate) const fn with_root_pair(mut self, pair: Tracked<V>) -> Self {
        self.root_pair = Some(pair);
        self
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
            || !same_value(self.image.root_total, self.root_binding.5)
            || self
                .root_pair
                .is_some_and(|pair| !same_value(self.image.root_total, pair.parts().0))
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
                                && [
                                    image_bits(item.baseline),
                                    image_bits(item.total),
                                    image_bits(item.children_total),
                                ] == key.bits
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

    fn assess_validity(&self) -> Result<ImageValidation, ReconstructionError> {
        if !self.binding_matches() {
            return Err(ReconstructionError::InvalidEvidenceBinding);
        }
        let operands = self
            .evidence
            .as_ref()
            .zip(self.root_pair)
            .map(|(evidence, root_pair)| (self.layers.as_slice(), evidence, root_pair));
        Ok(self.image.assess_validity_internal(operands))
    }
}

impl<C: Coordinate, V: Accumulator + Proratable> BoundSnapshot<C, V> {
    pub(crate) fn try_reconstruct(
        &self,
        max_layer: usize,
        acceptance: ValidationAcceptance,
    ) -> Result<Vec<Span<C, V>>, ReconstructionError> {
        let _accepted_report = self.assess_validity()?.accept(acceptance)?;
        self.image.reconstruct_internal(
            max_layer,
            Some((&self.layers, self.evidence.as_ref().is_some_and(domain_certified::<V>))),
            self.root_pair,
        )
    }
}

// ── Pewei ────────────────────────────────────────────────────────────

/// Progressive Entropic-Wavelet Exposure Image — the extracted
/// V-depth-ordered snapshot of a [`GvGraph`](crate::graph::GvGraph)
///
/// A PEWEI captures the graph's spatial intensity model as an
/// immutable, portable value. Layers follow V-Tree depth; this order
/// does not rank entries by value or guarantee spatial refinement.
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
    /// Whole-domain total, independent of visible layers. Extraction copies
    /// the graph's stored spatial-root total here.
    pub root_total: V,
    /// `None` = full extraction (all V-Tree layers present).
    /// `Some(k)` = extraction was limited to V-Tree BFS depth ≤ k.
    pub v_depth_limit: Option<u32>,
    /// Layers in V-Tree BFS depth order (depth 0 first).
    pub layers: Vec<Layer<C, V>>,
}

#[cfg(feature = "serde")]
#[derive(serde::Deserialize)]
#[serde(bound(deserialize = "C: serde::Deserialize<'de>, V: serde::Deserialize<'de>"))]
struct PeweiWire<C: Coordinate, V: Accumulator> {
    domain_start: C,
    domain_end: Endpoint<C>,
    domain_bits: u32,
    geometry_version: u32,
    root_total: V,
    v_depth_limit: Option<u32>,
    layers: Vec<Layer<C, V>>,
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
            root_total: wire.root_total,
            v_depth_limit: wire.v_depth_limit,
            layers: wire.layers,
        };
        let _accepted_report = image
            .assess_validity()
            .accept_valid_or_indeterminate()
            .map_err(serde::de::Error::custom)?;
        Ok(image)
    }
}

#[derive(Clone, Copy)]
struct ImageEntry<C, V> {
    depth: u32,
    start: C,
    baseline: Option<V>,
    children_total: Option<V>,
    total: V,
}

fn find_image_entry_index<C: Coordinate, V>(entries: &[ImageEntry<C, V>], depth: u32, start: C) -> Option<usize> {
    entries
        .binary_search_by(|entry| entry.depth.cmp(&depth).then_with(|| entry.start.total_cmp(&start)))
        .ok()
}

fn find_image_entry<C: Coordinate, V>(entries: &[ImageEntry<C, V>], depth: u32, start: C) -> Option<&ImageEntry<C, V>> {
    find_image_entry_index(entries, depth, start).map(|index| &entries[index])
}

fn assess_native_relation<V: Accumulator>(
    site: &'static str,
    context: impl FnOnce() -> String,
    observed: Option<V>,
    limit: V,
    equality: bool,
    report: &mut crate::InvariantReport,
) {
    let outcome = match observed.and_then(|value| value.partial_cmp(&limit)) {
        Some(std::cmp::Ordering::Equal) => ConsistencyOutcome::Equal,
        Some(std::cmp::Ordering::Less) if !equality => ConsistencyOutcome::Equal,
        Some(_) => ConsistencyOutcome::Mismatch,
        None => ConsistencyOutcome::Indeterminate("checked fold unavailable or values unordered".to_string()),
    };
    if !matches!(outcome, ConsistencyOutcome::Equal) {
        report.assessments.push(ConsistencyFinding {
            site,
            context: context(),
            outcome,
        });
    }
}

fn assessed_sum<V: Accumulator>(values: impl Iterator<Item = V> + Clone, limit: V, equality: bool) -> ConsistencyOutcome {
    use std::cmp::Ordering::{Equal, Greater, Less};

    let zero = V::zero();
    let prefix_is_lower_bound = crate::traits::exact_addition_declared::<V>()
        && V::DOMAIN == ValueDomain::NonNegative
        && matches!(limit.partial_cmp(&zero), Some(Equal | Greater))
        && values
            .clone()
            .all(|value| matches!(value.partial_cmp(&zero), Some(Equal | Greater)));
    let mut prefix = zero;
    for value in values {
        if prefix_is_lower_bound
            && crate::traits::exact_difference_declared::<V>()
            && let Some(allowance) = limit.checked_sub(prefix)
        {
            match value.partial_cmp(&allowance) {
                Some(Greater) => return ConsistencyOutcome::Mismatch,
                None => return ConsistencyOutcome::Indeterminate("remaining-allowance comparison unavailable".to_string()),
                Some(Equal | Less) => {}
            }
        }
        let Some(next) = prefix.checked_add(value) else {
            // A refused assessed sum or an unseen later operand is not a
            // disproof. The required both-visible parent fold is checked
            // separately as geometry; this diagnostic is never valid.
            return ConsistencyOutcome::Indeterminate("checked fold unavailable".to_string());
        };
        prefix = next;
        if prefix_is_lower_bound {
            match prefix.partial_cmp(&limit) {
                Some(Greater) => return ConsistencyOutcome::Mismatch,
                None => return ConsistencyOutcome::Indeterminate("prefix comparison unavailable".to_string()),
                Some(Equal | Less) => {}
            }
        }
    }
    match prefix.partial_cmp(&limit) {
        Some(Equal | Less) if !equality => ConsistencyOutcome::Equal,
        Some(Equal) => ConsistencyOutcome::Equal,
        Some(_) => ConsistencyOutcome::Mismatch,
        None => ConsistencyOutcome::Indeterminate("fold comparison unavailable".to_string()),
    }
}

fn assess_sum_relation<V: Accumulator>(
    site: &'static str,
    context: impl FnOnce() -> String,
    values: impl Iterator<Item = V> + Clone,
    limit: V,
    equality: bool,
    report: &mut crate::InvariantReport,
) {
    let outcome = assessed_sum(values, limit, equality);
    if !matches!(outcome, ConsistencyOutcome::Equal) {
        report.assessments.push(ConsistencyFinding {
            site,
            context: context(),
            outcome,
        });
    }
}

impl<C: Coordinate, V: Accumulator> Pewei<C, V> {
    /// Validate stored image geometry before numerical assessment.
    fn validate_entries(&self) -> Result<Vec<ImageEntry<C, V>>, GeometryError> {
        self.validate_image_header()?;

        let mut seen: Vec<ImageEntry<C, V>> = Vec::new();
        for (index, layer) in self.layers.iter().enumerate() {
            let layer_depth = u32::try_from(index).map_err(|_| GeometryError::new("too many image layers"))?;
            if self.v_depth_limit.is_some_and(|limit| layer_depth > limit) {
                return Err(GeometryError::new("image layer exceeds extraction depth limit"));
            }
            for terminal in &layer.terminals {
                if terminal.v_depth != layer_depth {
                    return Err(GeometryError::new("terminal V depth differs from its layer"));
                }
                self.validate_entry(terminal.start, terminal.end, terminal.depth)?;
                seen.push(ImageEntry {
                    depth: terminal.depth,
                    start: terminal.start,
                    baseline: None,
                    children_total: None,
                    total: terminal.intensity,
                });
            }
            for transition in &layer.transitions {
                if transition.v_depth != layer_depth {
                    return Err(GeometryError::new("transition V depth differs from its layer"));
                }
                if transition.depth == self.domain_bits {
                    return Err(GeometryError::new("transition is at final depth"));
                }
                self.validate_entry(transition.start, transition.end, transition.depth)?;
                seen.push(ImageEntry {
                    depth: transition.depth,
                    start: transition.start,
                    baseline: Some(transition.baseline),
                    children_total: Some(transition.children_total),
                    total: transition.total,
                });
            }
        }
        self.validate_collected_entries(&mut seen)?;
        Ok(seen)
    }

    fn validate_image_header(&self) -> Result<(), GeometryError> {
        if self.geometry_version != 2 {
            return Err(GeometryError::new("unsupported geometry version"));
        }
        if V::DOMAIN == ValueDomain::NonNegative && self.root_total.partial_cmp(&V::zero()).is_none() {
            return Err(GeometryError::new("root total is unordered in a nonnegative domain"));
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
        Ok(())
    }

    fn validate_collected_entries(&self, seen: &mut [ImageEntry<C, V>]) -> Result<(), GeometryError> {
        seen.sort_by(|left, right| left.depth.cmp(&right.depth).then_with(|| left.start.total_cmp(&right.start)));
        for pair in seen.windows(2) {
            if pair[0].depth == pair[1].depth && pair[0].start.total_cmp(&pair[1].start).is_eq() {
                return Err(GeometryError::new("duplicate cell identity"));
            }
        }
        if self.v_depth_limit.is_none() && seen.is_empty() && self.root_total != V::zero() {
            return Err(GeometryError::new("complete empty image has a nonzero root total"));
        }
        let root = find_image_entry(seen, 0, C::zero());
        if self.v_depth_limit.is_none() && !seen.is_empty() && root.is_none() {
            return Err(GeometryError::new("complete image has no root record"));
        }
        if let Some(root) = root
            && !same_value(root.total, self.root_total)
        {
            return Err(GeometryError::new("root record differs from root total"));
        }
        for entry in seen.iter() {
            if V::DOMAIN == ValueDomain::NonNegative
                && [Some(entry.total), entry.baseline, entry.children_total]
                    .into_iter()
                    .flatten()
                    .any(|value| value.partial_cmp(&V::zero()).is_none())
            {
                return Err(GeometryError::new("record value is unordered in a nonnegative domain"));
            }
            let mut ancestor_start = C::zero();
            for ancestor_depth in 0..entry.depth {
                match find_image_entry(seen, ancestor_depth, ancestor_start) {
                    Some(ancestor) if ancestor.baseline.is_none() => {
                        return Err(GeometryError::new("entry lies inside a terminal"));
                    }
                    None if self.v_depth_limit.is_none() => {
                        return Err(GeometryError::new("complete image has a missing spatial parent"));
                    }
                    Some(_) | None => {}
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
                let left = find_image_entry(seen, entry.depth + 1, entry.start);
                let right = find_image_entry(seen, entry.depth + 1, midpoint);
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

    /// Assess the complete stored image's geometry and numerical relations.
    ///
    /// Invalid geometry, a refused required subtraction or both-visible exact
    /// parent fold, and a disproved numerical relation return
    /// [`ImageValidation::Invalid`]. An unavailable diagnostic fold instead
    /// yields [`ImageValidation::Indeterminate`] unless another check disproves
    /// the relation. Declared exact nonnegative carriers check
    /// represented prefixes before an overflowing fold can hide an excess;
    /// partial images also check visible frontier bounds. Exact-addition
    /// carriers check local transition relations; complete exact images also
    /// check total conservation. Assessment sorts
    /// all stored entries and takes O(E log E) for E records at the fixed
    /// supported coordinate widths, even when a later reconstruction
    /// requests a shallow cutoff. IEEE float subtraction, including infinity
    /// and NaN results, remains representable and is not by itself invalid.
    ///
    /// # Panics
    ///
    /// Panics only if a custom `Coordinate` violates the validated dyadic
    /// cell contract while deriving an ancestor midpoint.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SplitThreshold};
    /// let config = CheckedConfig::<u8, u64, 8>::new(
    ///     SplitThreshold::new(5).unwrap(), CreationDepth::new(3), None, None
    /// ).unwrap();
    /// let graph = GraphOwner::<u8, u64, 8>::from_checked(config);
    /// let image = graph.ready().unwrap().extract();
    /// assert!(image.assess_validity().require_valid().is_ok());
    /// ```
    #[must_use]
    pub fn assess_validity(&self) -> ImageValidation {
        self.assess_validity_internal(None)
    }

    fn assess_validity_internal(&self, bounds: Option<BoundEvidence<'_, V>>) -> ImageValidation {
        let entries = match self.validate_entries() {
            Ok(entries) => entries,
            Err(error) => return ImageValidation::Invalid(error),
        };
        let mut report = crate::InvariantReport::default();
        self.assess_exact_relations(&entries, &mut report);
        if self.v_depth_limit.is_none() {
            if crate::traits::exact_addition_declared::<V>() || exact_reconstruction::<V>() {
                let values = self.layers.iter().flat_map(|layer| {
                    layer
                        .transitions
                        .iter()
                        .map(|entry| entry.baseline)
                        .chain(layer.terminals.iter().map(|entry| entry.intensity))
                });
                let outcome = assessed_sum(values, self.root_total, true);
                report.assessments.push(ConsistencyFinding {
                    site: "C16",
                    context: format!("visible image against root_total={:?}", self.root_total),
                    outcome,
                });
            } else if let Some((bound_layers, evidence, root_pair)) = bounds {
                let mut values = Vec::new();
                for (layer, bound_layer) in self.layers.iter().zip(bound_layers) {
                    values.extend(layer.transitions.iter().map(|transition| {
                        Tracked::from_leaf(RepresentedLeaf::from_detached_baseline(&DetachedBaseline::new(
                            transition.baseline,
                        )))
                    }));
                    values.extend(bound_layer.terminals.iter().copied());
                }
                crate::invariants::assess_tracked_fold("C16", values, root_pair, evidence, RelationKind::Sum, &mut report);
            } else {
                report.assessments.push(ConsistencyFinding {
                    site: "C16",
                    context: format!("visible image against root_total={:?}", self.root_total),
                    outcome: ConsistencyOutcome::Indeterminate("scalar image has no private sum evidence".to_string()),
                });
            }
        }
        match report.status() {
            ValidationStatus::Valid => ImageValidation::Valid(report),
            ValidationStatus::Indeterminate => ImageValidation::Indeterminate(report),
            ValidationStatus::Invalid => {
                let failed = report
                    .assessments
                    .iter()
                    .find(|finding| matches!(finding.outcome, ConsistencyOutcome::Mismatch));
                ImageValidation::Invalid(GeometryError::new(format!("image relation failed: {failed:?}")))
            }
        }
    }

    fn assess_exact_relations(&self, entries: &[ImageEntry<C, V>], report: &mut crate::InvariantReport) {
        if !crate::traits::exact_addition_declared::<V>() {
            return;
        }
        let nonnegative = V::DOMAIN == ValueDomain::NonNegative;
        let mut checked_local_relation = nonnegative;
        if nonnegative {
            assess_native_relation(
                "C17",
                || "root total is nonnegative".to_string(),
                Some(V::zero()),
                self.root_total,
                false,
                report,
            );
        }
        for entry in entries {
            if nonnegative {
                for (name, value) in [
                    ("record total", entry.total),
                    ("baseline", entry.baseline.unwrap_or_else(V::zero)),
                    ("children total", entry.children_total.unwrap_or_else(V::zero)),
                ] {
                    assess_native_relation(
                        "C17",
                        || format!("{name} at {:?}", entry.start),
                        Some(V::zero()),
                        value,
                        false,
                        report,
                    );
                }
            }
            let Some(baseline) = entry.baseline else { continue };
            checked_local_relation = true;
            let children_total = entry.children_total.expect("transition has child aggregate");
            assess_sum_relation(
                "C17",
                || format!("transition total at {:?}", entry.start),
                [baseline, children_total].into_iter(),
                entry.total,
                true,
                report,
            );
            let midpoint = C::midpoint(entry.start, entry.depth, self.domain_bits).expect("transition has children");
            let left = find_image_entry(entries, entry.depth + 1, entry.start);
            let right = find_image_entry(entries, entry.depth + 1, midpoint);
            if (left.is_some() && right.is_some()) || (nonnegative && (left.is_some() || right.is_some())) {
                let immediate = [left, right].into_iter().flatten().map(|child| child.total);
                assess_sum_relation(
                    "C17",
                    || format!("immediate child fold at {:?}", entry.start),
                    immediate,
                    children_total,
                    left.is_some() && right.is_some(),
                    report,
                );
            }
        }
        if checked_local_relation && !report.assessments.iter().any(|finding| finding.site == "C17") {
            report.assessments.push(ConsistencyFinding {
                site: "C17",
                context: "represented local relations".to_string(),
                outcome: ConsistencyOutcome::Equal,
            });
        }
        if nonnegative && self.v_depth_limit.is_some() {
            self.assess_exact_frontiers(entries, report);
        }
    }

    fn assess_exact_frontiers(&self, entries: &[ImageEntry<C, V>], report: &mut crate::InvariantReport) {
        // A visible record belongs to its nearest visible ancestor. Each
        // group's records are disjoint frontier cells, including across gaps.
        let mut frontiers: Vec<Vec<(C, V)>> = vec![Vec::new(); entries.len() + 1];
        for entry in entries {
            let mut start = C::zero();
            let mut nearest = None;
            for depth in 0..entry.depth {
                if let Some(index) = find_image_entry_index(entries, depth, start) {
                    nearest = Some(index);
                }
                let midpoint = C::midpoint(start, depth, self.domain_bits).expect("valid ancestor has a midpoint");
                if entry.start >= midpoint {
                    start = midpoint;
                }
            }
            frontiers[nearest.map_or(0, |index| index + 1)].push((entry.start, entry.total));
        }
        let mut checked_frontier = false;
        for (index, frontier) in frontiers.iter_mut().enumerate() {
            if frontier.is_empty() {
                continue;
            }
            frontier.sort_by(|left, right| left.0.total_cmp(&right.0));
            let limit = if index == 0 {
                self.root_total
            } else if let Some(value) = entries[index - 1].children_total {
                value
            } else {
                continue;
            };
            checked_frontier = true;
            assess_sum_relation(
                "C18",
                || format!("visible frontier under index {index}"),
                frontier.iter().map(|(_, value)| *value),
                limit,
                false,
                report,
            );
        }
        if checked_frontier && !report.assessments.iter().any(|finding| finding.site == "C18") {
            report.assessments.push(ConsistencyFinding {
                site: "C18",
                context: "represented frontiers".to_string(),
                outcome: ConsistencyOutcome::Equal,
            });
        }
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

    /// Checked fold of the transition baselines and terminal totals stored
    /// in this image. This is a visible-payload diagnostic, not the domain's
    /// independent [`root_total`](Self::root_total). Records behind a missing
    /// spatial parent are included even though reconstruction leaves them
    /// unplaced. An empty set of layers folds to `V::zero()`.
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
    /// assert_eq!(pewei.try_visible_energy(), Ok(15));
    /// ```
    /// The fold returns the first unrepresentable addition.
    ///
    /// # Errors
    ///
    /// Returns [`ReconstructionError::UnrepresentableAddition`] when a
    /// performed addition has no represented result.
    pub fn try_visible_energy(&self) -> Result<V, ReconstructionError> {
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
    /// nonnegative span has a negative intensity that cannot be certified as rounding noise,
    /// or strict acceptance cannot establish a required relation. A scalar image carries no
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
    /// let spans = pewei.reconstruct(pewei.layer_count().saturating_sub(1), torrust_mudlark::ValidationAcceptance::AcceptValidOrIndeterminate);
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
    /// assert_eq!(sum, pewei.root_total);
    /// ```
    #[must_use]
    pub fn reconstruct(&self, max_layer: usize, acceptance: ValidationAcceptance) -> Vec<Span<C, V>> {
        self.try_reconstruct(max_layer, acceptance)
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
    /// addition, subtraction or partition, a negative nonnegative-domain span
    /// without a usable certificate (or beyond that certificate), or an
    /// indeterminate assessment when strict validity is required.
    pub fn try_reconstruct(
        &self,
        max_layer: usize,
        acceptance: ValidationAcceptance,
    ) -> Result<Vec<Span<C, V>>, ReconstructionError> {
        let _accepted_report = self.assess_validity().accept(acceptance)?;
        self.reconstruct_internal(max_layer, None, None)
    }

    fn reconstruct_internal(
        &self,
        max_layer: usize,
        bounds: Option<(&[BoundLayer<V>], bool)>,
        root_pair: Option<Tracked<V>>,
    ) -> Result<Vec<Span<C, V>>, ReconstructionError> {
        let background = if bounds.is_some() {
            DetachedValue::represented_leaf(crate::traits::consistency::RepresentedLeaf::zero())
        } else {
            DetachedValue::scalar(V::zero())
        };
        let assigned = root_pair.map_or_else(|| DetachedValue::scalar(self.root_total), DetachedValue::stored);
        if self.layers.is_empty() {
            return Ok(vec![unrecorded_span(
                (self.domain_start, self.domain_end),
                0,
                background,
                assigned,
                bounds.is_some_and(|(_, certified)| certified),
            )?]);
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
            background,
            assigned,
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
    assigned: DetachedValue<V>,
    output: &mut Vec<Span<C, V>>,
) -> Result<(), ReconstructionError> {
    let layers = context.layers;
    let bounds = context.bounds;
    let domain_bits = context.domain_bits;
    let (start, end) = region;
    let certified = bounds.is_some_and(|(_, valid)| valid);
    match context.lookup.get(start, g_depth) {
        None => output.push(unrecorded_span(region, g_depth, accumulated, assigned, certified)?),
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
            let left_ref = context.lookup.get(start, child_depth);
            let right_ref = context.lookup.get(mid, child_depth);
            match (left_ref, right_ref) {
                (Some(left_nr), Some(right_nr)) => {
                    let (left_bg, right_bg) = accumulated.add(baseline)?.checked_partition_half()?;
                    descend(
                        context,
                        (start, Endpoint::Value(mid)),
                        child_depth,
                        left_bg,
                        node_total(layers, bounds, left_nr),
                        output,
                    )?;
                    descend(
                        context,
                        (mid, end),
                        child_depth,
                        right_bg,
                        node_total(layers, bounds, right_nr),
                        output,
                    )?;
                }
                (Some(left_nr), None) => {
                    let (left_bg, right_bg) = accumulated.add(baseline)?.checked_partition_half()?;
                    descend(
                        context,
                        (start, Endpoint::Value(mid)),
                        child_depth,
                        left_bg,
                        node_total(layers, bounds, left_nr),
                        output,
                    )?;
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
                    descend(
                        context,
                        (mid, end),
                        child_depth,
                        right_bg,
                        node_total(layers, bounds, right_nr),
                        output,
                    )?;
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

fn unrecorded_span<C: Coordinate, V: Accumulator>(
    region: (C, Endpoint<C>),
    depth: usize,
    accumulated: DetachedValue<V>,
    assigned: DetachedValue<V>,
    certified: bool,
) -> Result<Span<C, V>, ReconstructionError> {
    Ok(Span {
        start: region.0,
        end: region.1,
        intensity: accumulated.add(assigned)?.emit(certified)?,
        depth: u32::try_from(depth)
            .map_err(|_| ReconstructionError::InvalidGeometry(GeometryError::new("depth exceeds image range")))?,
    })
}

// ── Layer ────────────────────────────────────────────────────────────

/// One depth-level of the V-Tree image
///
/// Layers follow increasing V-Tree depth. An early layer need not hold
/// more value or a coarser spatial region than a later layer.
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
///   and `children_total` (the stored fold of current child sums).
/// - **`terminals`**: leaf regions with no further subdivision —
///   the finest-resolution measurements available.
///
/// Nodes within a layer are ordered by BFS encounter order.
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
/// // Layers are ordered by V-Tree depth.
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
/// mathematical difference, `total - baseline`, measures how much
/// energy the finer scales contributed. The graph extractor folds actual child
/// sums for `children_total`, so rounded scalar bits can differ from subtraction.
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
/// micro-structure (`children_total`).*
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
///     assert_eq!(tr.children_total, tr.total - tr.baseline);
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
    /// Folded child energy. Graph extraction folds the current child sums;
    /// rounded bits may differ from `total - baseline`. Stored for convenience
    /// (DC-021-2 Option C).
    pub children_total: V,
    /// G-Tree depth of this node.
    pub depth: u32,
    /// V-Tree depth at extraction time (= BFS depth).
    pub v_depth: u32,
}

impl<C: Coordinate, V: Accumulator + Weighable> Transition<C, V> {
    /// Local signal-to-noise ratio: `children_total / baseline`
    ///
    /// Measures confidence that the sub-scale structure in this
    /// region is meaningful. A high ratio indicates strong spatial
    /// variation relative to the background; a low ratio means the
    /// child contribution is small compared to the pre-subdivision energy.
    ///
    /// Returns `None` unless the baseline weight is positive, since the
    /// ratio has no signal-to-noise meaning at a zero or negative baseline.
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
        if !matches!(b.partial_cmp(&0.0), Some(std::cmp::Ordering::Greater)) {
            return None;
        }
        Some(self.children_total.weight() / b)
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
/// In a [`Pewei`], a terminal's layer is its V-Tree depth. It does not
/// rank the terminal's value or spatial resolution.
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
/// let _v_depth = t.v_depth;            // V-Tree depth (layer ordering)
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Terminal<C: Coordinate, V: Accumulator> {
    /// Lower bound of the dyadic range (inclusive).
    pub start: C,
    /// Upper bound of the dyadic range (exclusive).
    pub end: Endpoint<C>,
    /// Intensity copied from the terminal's stored `g.sum`.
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
    //! | `bound_regrouping_accepts_complete_image` | a complete rounded image uses count or radius evidence |
    //! | `bound_regrouping_rejects_changed_binding_fields` | changing bound root or image fields rejects retained evidence |
    //! | `rootless_negative_header_uses_emission_guard` | empty image layers and a single empty layer apply the same negative-span refusal |

    use super::{
        BoundLayer, BoundSnapshot, DetachedValue, ImageValidation, Layer, Pewei, ReconstructionError, Terminal, Transition,
    };
    use crate::traits::consistency::{Tracked, fresh_float_evidence, unavailable_radius};
    use crate::{ConsistencyOutcome, Endpoint, ValidationStatus};

    #[test]
    fn rootless_negative_header_uses_emission_guard() {
        use super::ValidationAcceptance;

        for layer_count in [0, 1] {
            let image = Pewei::<u64, f64> {
                domain_start: 0,
                domain_end: Endpoint::Value(2),
                domain_bits: 1,
                geometry_version: 2,
                root_total: -5.0,
                v_depth_limit: Some(0),
                layers: (0..layer_count)
                    .map(|_| Layer {
                        transitions: vec![],
                        terminals: vec![],
                    })
                    .collect(),
            };
            assert!(matches!(image.assess_validity(), ImageValidation::Valid(_)));
            for acceptance in [
                ValidationAcceptance::RequireValid,
                ValidationAcceptance::AcceptValidOrIndeterminate,
            ] {
                assert_eq!(
                    image.try_reconstruct(0, acceptance),
                    Err(ReconstructionError::NegativeWithoutEvidence),
                    "layer count {layer_count}"
                );
            }
            let bound_layers = (0..layer_count)
                .map(|_| BoundLayer {
                    transitions: vec![],
                    terminals: vec![],
                })
                .collect();
            let bound = BoundSnapshot::new(image, bound_layers, Some(fresh_float_evidence()))
                .with_root_pair(Tracked::leaf_for_test(-5.0));
            assert_eq!(
                bound.try_reconstruct(0, ValidationAcceptance::RequireValid),
                Err(ReconstructionError::NegativeBeyondBound),
                "bound layer count {layer_count}"
            );
        }
    }

    fn regrouped_bound(count: Option<u64>, radii_available: bool) -> (BoundSnapshot<u64, f64>, Tracked<f64>) {
        let large = 2f64.powi(53);
        let one = Tracked::leaf_for_test(1.0);
        let root_pair = Tracked::leaf_for_test(large).add(one.add(one));
        assert_eq!(root_pair.parts().0, large + 2.0);
        let image = Pewei::<u64, f64> {
            domain_start: 0,
            domain_end: Endpoint::Value(2),
            domain_bits: 1,
            geometry_version: 2,
            root_total: large + 2.0,
            v_depth_limit: None,
            layers: vec![
                Layer {
                    transitions: vec![Transition {
                        start: 0,
                        end: Endpoint::Value(2),
                        baseline: large,
                        total: large + 2.0,
                        children_total: 2.0,
                        depth: 0,
                        v_depth: 0,
                    }],
                    terminals: vec![],
                },
                Layer {
                    transitions: vec![],
                    terminals: vec![
                        Terminal {
                            start: 0,
                            end: Endpoint::Value(1),
                            intensity: 1.0,
                            depth: 1,
                            v_depth: 1,
                        },
                        Terminal {
                            start: 1,
                            end: Endpoint::Value(2),
                            intensity: 1.0,
                            depth: 1,
                            v_depth: 1,
                        },
                    ],
                },
            ],
        };
        let mut evidence = fresh_float_evidence();
        evidence.count = count;
        let root = if radii_available {
            root_pair
        } else {
            root_pair.with_radius_for_test(unavailable_radius::<f64>())
        };
        let terminal = if radii_available {
            one
        } else {
            one.with_radius_for_test(unavailable_radius::<f64>())
        };
        let bound = BoundSnapshot::new(
            image,
            vec![
                BoundLayer {
                    transitions: vec![root],
                    terminals: vec![],
                },
                BoundLayer {
                    transitions: vec![],
                    terminals: vec![terminal, terminal],
                },
            ],
            Some(evidence),
        )
        .with_root_pair(root);
        (bound, root_pair)
    }

    #[test]
    fn bound_regrouping_accepts_complete_image() {
        let (bound, _) = regrouped_bound(Some(2), true);
        assert_eq!(bound.image.try_visible_energy(), Ok(2f64.powi(53)));
        assert!(matches!(bound.image.assess_validity(), ImageValidation::Indeterminate(_)));
        for (count, radii_available) in [(Some(2), true), (None, true), (Some(2), false)] {
            let (bound, _) = regrouped_bound(count, radii_available);
            let ImageValidation::Valid(report) = bound.assess_validity().expect("binding holds") else {
                panic!("retained evidence should settle regrouping with count {count:?} and radii {radii_available}");
            };
            assert_eq!(report.status(), ValidationStatus::Valid);
            assert!(
                report
                    .assessments
                    .iter()
                    .any(|finding| { finding.site == "C16" && matches!(finding.outcome, ConsistencyOutcome::WithinBound) })
            );
        }
        let (unavailable, _) = regrouped_bound(None, false);
        assert!(matches!(unavailable.assess_validity(), Ok(ImageValidation::Indeterminate(_))));
    }

    #[test]
    fn bound_regrouping_rejects_changed_binding_fields() {
        let large = 2f64.powi(53);
        let (mut bound, root_pair) = regrouped_bound(Some(2), true);
        bound.root_pair = Some(root_pair.with_center_for_test(large));
        assert!(matches!(
            bound.assess_validity(),
            Err(ReconstructionError::InvalidEvidenceBinding)
        ));
        bound.root_pair = Some(root_pair);
        bound.image.root_total = large;
        assert!(matches!(
            bound.assess_validity(),
            Err(ReconstructionError::InvalidEvidenceBinding)
        ));
        bound.image.root_total = large + 2.0;
        bound.image.layers[0].transitions[0].baseline = large + 2.0;
        assert!(matches!(
            bound.assess_validity(),
            Err(ReconstructionError::InvalidEvidenceBinding)
        ));
        bound.image.layers[0].transitions[0].baseline = large;
        bound.image.layers[0].transitions[0].children_total = 3.0;
        assert!(matches!(
            bound.assess_validity(),
            Err(ReconstructionError::InvalidEvidenceBinding)
        ));
        bound.image.layers[0].transitions[0].children_total = 2.0;
        bound.image.layers[1].terminals[0].intensity = 2.0;
        assert!(matches!(
            bound.assess_validity(),
            Err(ReconstructionError::InvalidEvidenceBinding)
        ));
        bound.image.layers[1].terminals[0].intensity = 1.0;
        bound.image.layers[0].transitions[0].total = large;
        assert!(matches!(
            bound.assess_validity(),
            Err(ReconstructionError::InvalidEvidenceBinding)
        ));
        bound.image.layers[0].transitions[0].total = large + 2.0;
        bound.image.layers[1].terminals[0].start = 1;
        assert!(matches!(
            bound.assess_validity(),
            Err(ReconstructionError::InvalidEvidenceBinding)
        ));
    }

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
