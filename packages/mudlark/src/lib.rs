// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

#![forbid(unsafe_code)]

//! # Mudlark
//!
//! (Named after an Australian informal name for the Magpie-lark,
//! a small bird whose mated pairs like to duet together.)
//!
//! A Dual-Tree Value-Stratified Index
//! (φ-Bounded Geometric-Value Graph, or [`GvGraph`]), where φ is the
//! split-threshold parameter that governs when a spatial region earns
//! finer resolution. The index provides adaptive-resolution spatial
//! queries and entropy-optimal proportional sampling.
//!
//! The structure consists of two trees sharing a common set of G-nodes:
//!
//! - **G-Tree (Geometric Tree):** A binary tree over dyadic intervals that
//!   answers spatial queries and tracks accumulated values.
//!
//! - **V-Tree (Value Tree):** A dynamic tournament bracket (branching factor
//!   2 or 3) governed by the max-uncle constraint, ensuring high-intensity
//!   entries reside near the root for efficient proportional sampling.
//!
//! The two trees protect each other: the V-Tree decides what earns spatial
//! resolution, while the G-Tree's routing controls which entries receive
//! observations. Together they provide entropy-optimal proportional sampling
//! within factor 1.44 of Shannon entropy (see §IDEA M-7 for the proof
//! sketch).
//!
//! The value type `V` (implementing [`Accumulator`]) declares its sign
//! domain and starts from an additive identity. Nonnegative values admit
//! the Standard governance premises; signed values have narrower guarantees.
//!
//! The formal spec defines a general importance interface with a menu
//! of algebraic properties that a value type *may* satisfy (see
//! §IDEA M-1.6). Different property profiles enable different
//! features — for example, a signed type could power governance but
//! would lose proportional sampling, and a type whose "empty" value
//! isn't zero would need extra work after every split.
//!
//! Built-in unsigned integers and floats provide the operation capabilities
//! used by [`GvGraph`]. Optional [`NonnegativeOrder`],
//! [`ExactRealisedAddition`], [`ExactDifference`] and [`BoundedShare`] refine
//! those operations with additional laws. The two exact traits are derived
//! from required law associations; unsigned built-ins declare both exact
//! laws, while floats and signed wrappers leave them unspecified. The other
//! properties remain direct assertions. These laws are independent of numerical
//! consistency policy and sampling capability. Exact nonnegative arithmetic
//! supports the Standard configuration's ordering and depth arguments;
//! IEEE rounding does not establish exact associativity. Signed integer
//! primitives (`i8`–`i128`) have no built-in `Accumulator` implementation.
//!
//! The **P**rogressive **E**ntropic-**W**avelet **E**xposure **I**mage
//! ([`Pewei`]) is the extracted significance-ordered snapshot of the
//! dynamic [`GvGraph`].
//!
//! # Three-surface visibility model (ADR-M-032)
//!
//! Every public symbol belongs to exactly one of three surfaces.
//! The compiler enforces the boundary: Surface 3 modules are
//! `pub(crate)`, so downstream crates cannot depend on internal
//! machinery.
//!
//! - **Surface 1 — Prints:** Lightweight view types users hold and
//!   inspect. `Copy` spot-readings (`Cell`, `Span`, `Node`, `GState`,
//!   `BasisEdge`, `Plateau`, `Transition`, `Terminal`), contour range
//!   decomposition types (`BasisElement`, `ContourRange`,
//!   `ContourRangeEnergy`), and
//!   owned extraction snapshots (`Pewei`, `Layer`).
//! - **Surface 2 — Film:** Opaque operational types users interact
//!   with (`GvGraph`, `Config`, traits).
//! - **Surface 3 — Emulsion:** `pub(crate)` internal machinery
//!   (arenas, tree nodes, routing, rebalance, split, evict, …).
//!
//! Exception: the `invariants` and `testing` modules are `pub`
//! + `#[doc(hidden)]` as testing affordances — downstream
//!   integration tests may call `assert_invariants()` and reuse
//!   shared test infrastructure (config presets, plan runner, etc.).

/// Maximum structural headroom implied by the fixed depth buffer.
const fn structural_headroom(depth_buffer: u32) -> usize {
    // Saturating rather than wrapping: an unrepresentable ceiling leaves no
    // representable budget that could clear it, so the saturated figure
    // carries that verdict into the configuration guard.
    match 3usize.checked_pow(depth_buffer.saturating_add(1)) {
        Some(headroom) => headroom,
        None => usize::MAX,
    }
}

/// Maximum of the structural ceiling and twice the remaining convergence steps.
fn required_headroom(structural_headroom: usize, convergence_steps: usize) -> usize {
    // The convergence term follows the structural term's saturation rule: an
    // unrepresentable requirement cannot be cleared by a representable budget.
    structural_headroom.max(convergence_steps.saturating_mul(2))
}

// ── Surface 1 — Prints (view types users hold and inspect) ──────
//
// Modules are private; types are re-exported flat from the crate
// root so there is exactly one canonical path per public type.
pub(crate) mod contour_range;
mod endpoint;
mod extent;
mod geometry_error;
pub(crate) mod gnode; // also hosts GNode (Surface 3) — see module header
pub(crate) mod handle;
pub(crate) mod pewei;
pub(crate) mod plateau;
pub(crate) mod view;

// ── Surface 2 — Film (opaque operational types) ─────────────────
// Checked limits compile with their private construction tests until graph
// mutation consumes them in ordinary builds.
#[cfg(test)]
pub(crate) mod config;
pub(crate) mod degraded;
pub(crate) mod graph;
pub(crate) mod graph_owner;
// Physical storage encoding is compiled with its tests until archive ownership consumes it.
#[cfg(test)]
mod persistence;
pub(crate) mod traits;

// ── Surface 3 — Emulsion (internal machinery) ───────────────────
//
// Crate-private. No downstream crate can import from these.
// All external access goes through the flat re-exports below
// and the public methods on GvGraph.
pub(crate) mod arena;
pub(crate) mod decay;
pub(crate) mod diagnostic;
pub(crate) mod evict;
pub(crate) mod exact_reference;
pub(crate) mod graph_budget;
pub(crate) mod graph_extract;
pub(crate) mod graph_plateau;
pub(crate) mod graph_query;
pub(crate) mod graph_traits;
pub(crate) mod gtree;
pub(crate) mod observe;
pub(crate) mod rebalance;
pub(crate) mod split;
pub(crate) mod vnode;
pub(crate) mod vtree;

// Testing affordance (1 of 2, ADR-M-032): invariant checkers
// remain pub so integration tests can call assert_invariants().
// (The other exception is `testing` below.)
#[doc(hidden)]
pub mod invariants;
mod rounding_count;
pub use invariants::{ConsistencyFinding, ConsistencyOutcome, InvariantReport};

// Testing affordance (2 of 2, ADR-M-032 §E2): shared test
// infrastructure (config presets, plan runner, fluent builder,
// RNG stubs). Public so both crate and integration tests use
// the same helpers.
#[doc(hidden)]
pub mod testing;

#[cfg(test)]
mod tests;

// README doc-tests: compile and run every code block in the README
// as part of `cargo test --doc`.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod _readme {}

// ── Public re-exports (ADR-M-032) ──────────────────────────────────
//
// One canonical path per public type. Downstream code should
// `use torrust_mudlark::{GvGraph, Config, Cell, …}` — never reach
// into sub-modules.
//
// Surface 1 — Prints (ADR-M-032 §S1, view types):
//   contour_range: BasisElement, ContourRange, ContourRangeEnergy
//             (contour range decomposition, ADR-M-037)
//   gnode:    GState           (node state enum)
//   graph:    GNodeChildren    (#[doc(hidden)] — child linkage, ADR-M-036)
//   handle:   GNodeId               (opaque generational arena handle, ADR-M-040)
//   pewei:    Pewei, Layer     (extraction snapshots, Clone-only)
//             Transition, Terminal (Copy leaf/phase nodes)
//   plateau:  BasisEdge, Plateau  (contour map)
//   view:     Cell, Node, Span    (spot readings)
//
// Shared boundary and error types:
//   endpoint: Endpoint      (tagged exclusive interval boundary)
//   extent:   Extent        (tagged exact interval width)
//   geometry_error: GeometryError (detached image validation error)
//   pewei:    ReconstructionError (fallible reconstruction error)
//
// Surface 2 — Film (ADR-M-032 §S2, operational types):
//   degraded: DegradationCause, DegradedGraph
//   graph:    Config, GvGraph, StructuralMutationCounts
//   graph_owner: GraphOwner, GraphOwnership
//   traits:   Accumulator, AdditionLaw, Attenuatable, BoundedShare, Coordinate,
//             DifferenceLaw, ExactDifference, ExactRealisedAddition,
//             ExactCancellativeAddition, ExactRepresentedDifference,
//             Inspectable, NonnegativeOrder, Unspecified,
//             Observation, Proratable, Rng, SpatialRead,
//             SpatialWrite, TemporalDecay, Weighable,
//             WeightedSampler
pub use contour_range::{BasisElement, ContourRange, ContourRangeEnergy};
pub use degraded::{DegradationCause, DegradedGraph};
pub use endpoint::Endpoint;
pub use extent::Extent;
pub use geometry_error::GeometryError;
pub use gnode::GState;
#[doc(hidden)]
pub use graph::GNodeChildren;
pub use graph::{Config, GvGraph, StructuralMutationCounts};
pub use graph_owner::{GraphOwner, GraphOwnership};
pub use handle::GNodeId;
pub use pewei::{Layer, Pewei, ReconstructionError, Terminal, Transition};
pub use plateau::{BasisEdge, Plateau};
pub use traits::{
    Accumulator, AdditionLaw, Attenuatable, BoundedShare, ConsistencyPolicy, Coordinate, DifferenceLaw, Exact,
    ExactCancellativeAddition, ExactDifference, ExactOverlapCarrier, ExactRealisedAddition, ExactRepresentedDifference,
    F64Overlap, I128Overlap, IeeeF32, IeeeF64, Inspectable, NonnegativeOrder, Observation, Opaque, Proratable, Rng,
    RoundedOverlapCarrier, ScalableObservation, SignedF32, SignedF64, SpatialRead, SpatialWrite, TemporalDecay, Unspecified,
    ValueDomain, Weighable, WeightedSampler,
};
pub use view::{Cell, Node, Span};
