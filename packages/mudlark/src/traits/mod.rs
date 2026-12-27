// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Chemistry contracts and instrument traits for [`GvGraph`](crate::GvGraph).
//!
//! # Summary
//!
//! This module is **Surface 2 — Film** in the three-surface visibility
//! model ([ADR-M-032]).  It defines the trait bounds that constrain what
//! coordinate spaces (`C`), intensity types (`V`), and observation
//! types are compatible with `GvGraph<C, V, N>`.
//!
//! The declarations below describe the current API. [`NonnegativeOrder`],
//! [`ExactRealisedAddition`], [`ExactDifference`] and [`BoundedShare`] are available as optional
//! refinements of existing operations; declaring a property does not change
//! an operation's base contract. Numerical consistency policy controls
//! evidence and diagnostics, while sampling uses its own weight capability.
//! Overlap arithmetic providers and public ready/degraded ownership are
//! available through the checked owner surface.
//!
//! Built-in unsigned integers and primitive floats implement the operation
//! capabilities listed here; `SignedF32` and `SignedF64` omit [`Weighable`].
//! Optional arithmetic properties are separate assertions with
//! per-type implementations. Unsigned built-ins assert [`NonnegativeOrder`],
//! [`ExactRealisedAddition`], [`ExactDifference`] and [`BoundedShare`]; this does not imply that floats
//! or signed wrappers assert them.
//!
//! # Analogy
//!
//! The trait organisation mirrors the physics of **silver halide
//! film** that is continuously exposed and regressing — never
//! developed, never fixed (see [ADR-M-032] for the full analogy and its
//! explicit limits).
//!
//! The analogy is **load-bearing** for understanding *why* some types
//! are public and others are not.  [`GvGraph`](crate::GvGraph) is the
//! unfixed negative — opaque, actively changing.  Users cannot reach
//! into the emulsion directly; they interact only through
//! **chemistry contracts** (what emulsion and photon types are
//! compatible) and **instruments** (the metering and exposure tools
//! loaded alongside the film).  Everything behind the camera back —
//! arenas, tree nodes, rebalancing — is the emulsion (Surface 3,
//! `pub(crate)`).
//!
//! # Chemistry contracts
//!
//! These traits define what goes *into* the negative and how it
//! combines:
//!
//! | Trait | Silver halide analog | Purpose |
//! |-------|---------------------|---------|
//! | [`Coordinate`] | Film plane geometry | Position type for the spatial domain `[0, 2^N)` |
//! | [`Accumulator`] | Emulsion chemistry (`AgBr`, `AgCl`, `AgI`) | Intensity type: `zero` + `add` + `sub` — different crystals, different combination rules |
//! | [`Attenuatable`] | Thermal sensitivity | How a crystal's latent image responds to scaling — regression, intensification, or annihilation |
//! | [`Weighable`] | Developability measure | Scalar weight projection (`f64`) for proportional sampling |
//! | [`Proratable`] | Partial-grain densitometry | Fractional subdivision for range-query overlap |
//! | [`NonnegativeOrder`] | Ordered nonnegative chemistry | Mathematical order and realised comparison laws |
//! | [`ExactRealisedAddition`] | Exact combination | Represented addition under cancellative mathematical addition |
//! | [`ExactDifference`] | Exact material difference | Represented subtraction under exact addition |
//! | [`BoundedShare`] | Bounded portion | Nonamplifying pro-ration and scaling |
//! | [`ExactOverlapCarrier`] | Exact overlap developer | Query-local signed contour arithmetic |
//! | [`RoundedOverlapCarrier`] | Rounded overlap developer | Query-local floating contour arithmetic |
//! | [`Inspectable`] | Lab densitometer calibration | Diagnostic `f64` projection for logging and synthesis |
//! | [`Observation`] | Photon characteristics (wavelength, energy) | How a single event affects the accumulator |
//! | [`ScalableObservation`] | Photon attenuation characteristics | How an observation can scale (multiply) the accumulator — cross-type only |
//! | [`Rng`] | Developer diffusion — thermal Brownian motion | Randomness source for proportional sampling |
//!
//! # Instruments
//!
//! Four traits partition the [`GvGraph`](crate::GvGraph) API by
//! permission level — the metering and exposure tools the user holds:
//!
//! | Trait | Silver halide analog | Permission | Methods |
//! |-------|---------------------|------------|---------|
//! | [`SpatialRead`] | Densitometer | `&self` | `plateaus()`, `get()` |
//! | [`SpatialWrite`] | Incident light (exposure) | `&mut self` | `observe()` |
//! | [`TemporalDecay`] | Thermal regressor | `&mut self` | `decay()` |
//! | [`WeightedSampler`] | Random grain probe | `&self` | `sample()` |
//!
//! # Accumulator capability tree
//!
//! [`Accumulator`] is the core bound on `V`.  Sub-traits extend it
//! with independent, opt-in capabilities — each unlocks specific
//! [`GvGraph`](crate::GvGraph) operations (§IDEA M-8.8):
//!
//! ```text
//! Accumulator (core: zero + add + sub)
//! ├── Attenuatable  → decay()
//! ├── Weighable     → sample(), Transition::snr()
//! ├── Proratable    → range_sum(), Pewei::reconstruct()
//! └── Inspectable   → observe(), extract(), layers()
//! ```
//!
//! > **Note (implementation stricture):** The spec (§IDEA M-8.8.1)
//! > considers `sub` an independent opt-in capability — the core
//! > observation/split/rebalance cycle needs only `zero` + `add`.
//! > This implementation bundles `sub` into `Accumulator` for
//! > ergonomics: PEWEI refinement and range queries use subtraction
//! > pervasively, and splitting it out would force an additional
//! > bound on most public API methods with little practical benefit
//! > (every built-in type supports it).  Custom accumulator types
//! > that cannot subtract can provide a panicking stub.
//!
//! # Which traits do I need?
//!
//! Built-in unsigned integers and primitive floats implement the operation
//! sub-traits, so they provide the listed operations. `SignedF32` and
//! `SignedF64` implement all of them except [`Weighable`]. The optional arithmetic properties
//! are separate assertions; unsigned built-ins declare the two exact laws and
//! directly implement the nonnegative and bounded-share properties. For
//! **custom accumulator types**, implement only what you need:
//!
//! | I want to…                                       | Required bounds on `V`                    |
//! |--------------------------------------------------|-------------------------------------------|
//! | `observe()` + `get()` + `extract()` + `layers()` | [`Inspectable`] (implies [`Accumulator`]) |
//! | …plus `decay()`                                  | + [`Attenuatable`]                        |
//! | …plus `sample()`                                 | + [`Weighable`]                           |
//! | …plus `range_sum()` / `reconstruct()`            | + [`Proratable`]                          |
//! | All operations                                   | All four (unsigned integers and primitive floats) |
//!
//! [`Rng`], [`Observation`] and the optional arithmetic-property traits
//! support user extensions. The addition and difference traits are derived
//! from [`Accumulator`] law associations and cannot be implemented by hand;
//! [`NonnegativeOrder`] and [`BoundedShare`] remain direct assertions. None
//! changes the underlying operation contract.
//!
//! # Examples
//!
//! A single workflow exercising every instrument trait — observe,
//! read, sample, decay, range query, and extract:
//!
//! ```
//! use torrust_mudlark::{AddressableCapacity, CheckedConfig, CreationDepth, GraphOwner, NodeBudget, Rng, SplitThreshold};
//!
//! let hard = NodeBudget::explicit(128, AddressableCapacity::for_graph::<u64, u64>()).unwrap().budget();
//! let config = CheckedConfig::<u64, u64, 16>::new(SplitThreshold::new(10u64).unwrap(), CreationDepth::new(2), Some(hard), None).unwrap();
//! let mut g = GraphOwner::<u64, u64, 16>::from_checked(config);
//!
//! // SpatialWrite::observe — photon strike on the emulsion.
//! g.observe(100, 5u64).unwrap();
//! g.observe(200, 3u64).unwrap();
//!
//! // SpatialRead::get — spot densitometer reading.
//! let cell = g.ready().unwrap().get(100);
//! assert!(cell.intensity >= 5);
//!
//! // SpatialRead::plateaus — isodensity contour map.
//! let plateaus = g.ready().unwrap().plateaus();
//! assert!(!plateaus.is_empty());
//!
//! // Proratable: range_sum over the full domain.
//! let total = g.ready().unwrap().range_sum(..);
//! assert_eq!(total, 8);
//!
//! // WeightedSampler::sample — random grain probe.
//! struct DemoRng(u64);
//! impl Rng for DemoRng {
//!     fn next_f64(&mut self) -> f64 {
//!         self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
//!         (self.0 >> 11) as f64 / (1u64 << 53) as f64
//!     }
//! }
//! let mut rng = DemoRng(42);
//! let sampled = g.ready().unwrap().sample(&mut rng).unwrap();
//! assert!(sampled.intensity > 0);
//!
//! // TemporalDecay::decay — thermal regression at 50%.
//! let root = g.ready().unwrap().g_root();
//! g.decay(root, 0.5, 0.0).unwrap();
//! assert!(g.ready().unwrap().total_sum() < 8);
//!
//! // Inspectable powers extract() — contact print from the negative.
//! let pewei = g.ready().unwrap().extract();
//! assert!(pewei.layer_count() > 0);
//! ```
//!
//! # References
//!
//! - [ADR-M-032] — Three-surface visibility model
//!
//! [ADR-M-032]: https://github.com/torrust/torrust-index/blob/develop/packages/mudlark/adr/032-three-surface-model.md

// ── Chemistry contracts ─────────────────────────────────────────────

mod coordinate;
pub use coordinate::Coordinate;

mod accumulator;
pub use accumulator::Accumulator;

mod laws;
#[cfg(any(test, feature = "dynamic-contour-tracking"))]
pub use laws::checked_replacement;
pub use laws::{
    AdditionLaw, DifferenceLaw, ExactCancellativeAddition, ExactRepresentedDifference, Unspecified, exact_addition_declared,
    exact_difference_declared,
};

pub mod consistency;
pub use consistency::{ConsistencyPolicy, Exact, IeeeF32, IeeeF64, Opaque, ValueDomain};

mod signed;
pub use signed::{SignedF32, SignedF64};

mod attenuatable;
pub use attenuatable::Attenuatable;

mod weighable;
pub use weighable::Weighable;

mod proratable;
pub use proratable::Proratable;

mod properties;
pub use properties::{BoundedShare, ExactDifference, ExactRealisedAddition, NonnegativeOrder};

mod overlap;
pub use overlap::{ExactOverlapCarrier, F64Overlap, I128Overlap, RoundedOverlapCarrier};

mod inspectable;
pub use inspectable::Inspectable;

mod observation;
pub use observation::{Observation, ScalableObservation};

mod rng;
pub use rng::Rng;

// ── Instruments ─────────────────────────────────────────────────────

mod spatial_read;
pub use spatial_read::SpatialRead;

mod spatial_write;
pub use spatial_write::SpatialWrite;

mod temporal_decay;
pub use temporal_decay::TemporalDecay;

mod weighted_sampler;
pub use weighted_sampler::WeightedSampler;

#[cfg(test)]
mod tests {}
