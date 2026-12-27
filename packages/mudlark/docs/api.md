# Mudlark — Public API Reference

Mudlark 2.0 supports 32-bit and 64-bit targets. The addressable slot ceiling
depends on pointer width and node size; use the reported effective ceiling
rather than a fixed cross-target figure. Package suites and doctests passed
on native x86-64 GNU/Linux and an i686 GNU/Linux container with GNU C Library 2.44,
in all-feature and featureless selections. Other targets have not been tested.

**Current 2.0 surface.** `CheckedConfig<C, V, N>` validates the split threshold, creation depth and optional hard and policy inputs. `GraphOwner::from_checked` installs that configuration and owns the ready graph. Observation, decay, ordered bulk insertion, maintenance, hard-limit changes and policy-limit changes mutate through `GraphOwner`; `ready()` grants only an immutable graph borrow. `ready_limits()` and `ready_diagnostics()` report coherent committed values at a ready boundary. `degrade()` consumes the owner and retains storage without ready graph capabilities.

A refusal before the first graph write leaves the owner ready. Once the common scope begins committing, a returned failure or unwind leaves it degraded; no graph read, mutation or recovery operation is available on that state. Bulk insertion has one outer boundary while each item completes its repair and maintenance before the next item is read. An unavailable required G fold returns a typed refusal before the first graph write or an interrupted error afterward; required V and plateau folds can panic with declared payloads and return no result. Earlier committed writes are not rolled back. An on-demand plateau rebuild can also panic with its declared payload without mutating ready storage.

`NodeBudget::explicit` reports its requested and effective hard ceilings and any addressability clamp before installation. A policy input $Q$ without an explicit hard input derives $H=2Q+1$ and target $L=Q$. The ready snapshot distinguishes explicit and derived sources even when the numeric ceilings agree. A meaningful hard move validates both binding predicates and performs no eviction. A lower policy target completes current-terminal maintenance under the old committed tuple before the new tuple is published. Terminal removal has no depth floor; V-depth ranks current candidates.

The immutable ready graph supplies point, range, contour, sampling and extraction queries. Query-local `ExactOverlapCarrier` and `RoundedOverlapCarrier` providers compute contour overlap fields without changing ledger energy. Integer reconstruction conserves represented mass for additive-consistent images with representable totals by assigning an odd remainder to the geometric right half. Validation checks both-visible total identity under declared exact addition; other carriers receive no exact-total certificate. Degraded ownership can encode its retained records and decode a supported archive within explicit resource limits. Decoding grants no ready graph capability.

`NonnegativeOrder`, `ExactRealisedAddition`, `ExactDifference` and `BoundedShare` refine existing value operations without changing their base contracts. Addition and difference properties derive from sealed law associations; unsigned built-ins declare both exact laws. Observation plateau replacement requires both exact declarations, while retaining unchanged enclosing structural sums requires exact addition alone. The sealed consistency policy controls numerical evidence, and sampling depends on weight capability separately.

The definitive specification for the public surface of the `torrust-mudlark` crate.
Everything listed here is intentionally public. Everything else is
`pub(crate)` or private — implementation detail, subject to change
without notice.

Modelled on `std::collections` conventions where reasonable.

---

## 1. Design principles

1. **Familiar to Rust users.** Naming, method signatures, and iterator
   patterns mirror `std::collections::{BTreeMap, HashMap, BinaryHeap}`.
2. **Zero-cost abstractions.** Lightweight `Copy` snapshot view types,
   not cloned graphs.
3. **Minimal surface.** Expose the spec's operations; hide the
   dual-tree internals.
4. **Composable queries.** The plateau `BTreeMap` exposes standard
   `BTreeMap` iteration and range methods via `std`.
5. **No `Default` where it lies.** `CheckedConfig<C, V, N>` and `GvGraph`
   have no default: the split threshold and creation depth require a domain choice.

---

## 2. Three-surface visibility model

> See [ADR-M-032](../adr/032-three-surface-model.md) for the governing
> rationale and the silver halide analogy.

The crate's API is organised into three **surfaces**. All modules
are `pub(crate)` — types are re-exported flat from the crate root,
giving each public type exactly one canonical path.

| Surface | Name     | Rust visibility | Role                                             |
| ------- | -------- | --------------- | ------------------------------------------------ |
| 1       | Prints   | `pub(crate)`    | Lightweight view types users hold and inspect.   |
| 2       | Film     | `pub(crate)`    | Opaque operational types users interact through. |
| 3       | Emulsion | `pub(crate)`    | Internal machinery. Not part of the public API.  |

### Crossing rules

1. **Print → Film.** Film methods _return_ Prints. A Print never holds
   a `&mut` back into the Film.
2. **Film → Emulsion.** Every Film method is a thin façade that
   delegates to Emulsion functions. Public signatures may use Prints,
   Film types, and the shared boundary and error types of §4.7;
   Emulsion types stay private.
3. **Emulsion → Print.** Emulsion code _constructs_ Prints internally
   via struct literals (`pub` fields). The `parent` field is read from
   the G-node's immutable parent pointer, set once at split time.
4. **Emulsion ⇛ Film fields.** Emulsion code accesses `GvGraph` fields
   directly (`pub(crate)`), never through the public trait interface.

---

## 3. Crate root re-exports

```rust
// Surface 1 — Prints (view types users hold and inspect).
pub use contour_range::{BasisElement, ContourRange, ContourRangeEnergy};
pub use gnode::GState;
pub use handle::GNodeId;
pub use pewei::{ImageValidation, ImageValidationError, Layer, Pewei,
                Terminal, Transition, ValidationAcceptance};
pub use plateau::{BasisEdge, Plateau};
pub use view::{Cell, Node, Span};

// Shared boundary and error types.
pub use endpoint::Endpoint;
pub use extent::Extent;
pub use geometry_error::GeometryError;
pub use pewei::ReconstructionError;
pub use invariants::{InvariantReport, ValidationStatus};

// Surface 2 — Film (opaque operational types).
pub use config::{AddressableCapacity, BindingSource, CapacitySource, CheckedConfig,
                 CheckedNodeCeiling, ClampReport, ConfigError, CreationDepth, LimitSource,
                 NodeBudget, PolicyLimit, SplitThreshold};
pub use graph::{GvGraph, StructuralMutationCounts};
pub use degraded::{DegradationCause, DegradedGraph};
pub use persistence::{CodecAllowance, CodecError, CodecLimits};
pub use graph_owner::{GraphOwner, LimitChangeReport, MutationDiagnostics,
                      OwnerMutationError, ReadyLimitSnapshot};
pub use rebalance::RepairFailure;
pub use traits::{Accumulator, AdditionLaw, Attenuatable, BoundedShare, Coordinate,
                 DifferenceLaw, ExactCancellativeAddition, ExactDifference,
                 ExactOverlapCarrier, ExactRealisedAddition, ExactRepresentedDifference,
                 F64Overlap, I128Overlap, IeeeF32, IeeeF64, Inspectable, NonnegativeOrder,
                 Observation, Opaque, Proratable, Rng, RoundedOverlapCarrier,
                 ScalableObservation, SignedF32, SignedF64, SpatialRead, SpatialWrite,
                 TemporalDecay, Unspecified, ValueDomain, Weighable, WeightedSampler};
pub use invariants::{ConsistencyFinding, ConsistencyOutcome};

// #[doc(hidden)] — available but not part of the primary API surface.
// pub use graph::GNodeChildren;
```

---

## 4. Surface 1 — Prints

Lightweight, read-only **view types** — stable, self-contained records
detached from the negative. None borrow the graph. Most are `Copy`;
`Pewei`, `Layer`, and `ContourRange` are `Clone`-only because they own
`Vec`s. All carry `Debug`. The boundary and error types in §4.7 are
shared support types, not Prints.

### 4.1 Spot readings

Single-region measurements from the negative.

#### `Span<C, V>` — `Copy`

Owned interval + single intensity. A cell-derived span is dyadic;
clipped queries and plateau conversions can describe a larger or
partial interval with their backing depth. No node identity or tree
state is carried.

```rust
pub struct Span<C: Coordinate, V: Accumulator> {
    pub start: C,       // [start, end)
    pub end: Endpoint<C>,
    pub intensity: V,
    pub depth: u32,
}
```

Methods: `width() -> Extent<C>`.

#### `Cell<C, V>` — `Copy`

Snapshot of a single G-node's directly-accumulated energy.
Returned by `get()` and `sample()`.

The typical case is a **contour cell** — a terminal G-node or the
uncovered half of a semi-internal G-node. However, `sample()` can
also land on an **internal** G-node whose V-entry still carries
frozen pre-split intensity (see [ADR-M-019] and §IDEA M-6.5).

| G-node state   | Interval                | `intensity`        |
| -------------- | ----------------------- | ------------------ |
| Terminal       | full `[lo, hi)`         | `g.own` (= `g.sum`) |
| Semi-internal  | uncovered half only     | `g.own`            |
| Internal       | full `[lo, hi)`         | `g.own` (frozen)   |

For semi-internals the interval is narrowed to the uncovered half
and `intensity` is the node's direct accumulation (pre-split +
absorbed + post-eviction observations routed to the vacated half;
see §IDEA M-5.5.1). For internals, both halves have children so
no narrowing occurs; `intensity` is the frozen baseline from before
the split.

`get()` routes through the G-Tree, so it always reaches a terminal
or semi-internal node — never an internal one. `sample()` walks
the V-Tree, where an internal G-node's V-entry persists with
its frozen `g.own` weight.

[ADR-M-019]: ../adr/019-sampling-semantics.md

```rust
pub struct Cell<C: Coordinate, V: Accumulator> {
    pub start: C,
    pub end: Endpoint<C>,
    pub intensity: V,  // g.own
    pub depth: u32,
}
```

> **Thatching vs. sampling — no double-counting.** Plateau thatching
> (§IDEA M-5.6.3) multi-counts energy across overlapping plateaus
> via `g.sum`. `Cell` carries `g.own`, not `g.sum`. The V-Tree's
> importance accounting propagates `g.own` values with clean
> summation (V-I1) — no thatching overlap enters the sampling
> distribution. A `Cell` from `sample()` or `get()` reports the
> contour cell's direct accumulation, not the plateau's thatched
> energy.

Methods: `to_span() -> Span`, `width() -> Extent<C>`, `is_final(n: u32) -> bool`.

> **Naming seam: `Cell.intensity` vs `Node.own` / `Node.sum`.**
>
> The recommendation to add cross-referencing doc comments at the
> `Cell.intensity` ↔ `Node.own`/`Node.sum` boundary (rather than
> renaming fields or adding `sum` to `Cell`) is the right call, but
> deserves a more thorough defence than "the naming divergence is the
> abstraction boundary working as intended." Here is the full picture.
>
> **Three vocabularies, not two.** Surface 1 types actually use
> _three_ naming conventions for the same underlying G-node accumulators:
>
> | Vocabulary        | Types using it             | `g.own` name | `g.sum` name      |
> | ----------------- | -------------------------- | ------------ | ----------------- |
> | Measurement       | `Cell`, `Span`, `Terminal` | `intensity`  | (absent or equal) |
> | Tree-accounting   | `Node`, `BasisElement`     | `own`        | `sum`             |
> | Signal-processing | `Transition`               | `baseline`   | `total`           |
>
> Each vocabulary serves its consumer. A `Cell` from `get()` or
> `sample()` is a _reading_ — you point at a spot and get back a
> number; "intensity" is the natural name. A `Node` from `layers()`
> is a _ledger entry_ — you see the full double-entry bookkeeping of
> a tree node; `own`/`sum` are the natural names. A `Transition`
> from `extract()` is a _phase boundary_ in the significance
> hierarchy — "baseline" (pre-subdivision energy) and "total"
> (inclusive of refinement) describe the spectral decomposition.
> These are not inconsistencies; they are domain-appropriate names
> at three different abstraction levels.
>
> **Why the doc-comment-only approach is correct.**
>
> 1. _Adding `sum` to `Cell` would be spatially misleading._ For
>    terminal cells, `sum == own == intensity` — the field is
>    redundant. For semi-internal contour cells (the uncovered half),
>    `g.sum` covers `[g.lo, g.hi)` — the _full_ node range including
>    the surviving child's territory — while `Cell.start..Cell.end`
>    covers only the uncovered half. Exposing `sum` on a struct whose
>    spatial extent doesn't match what `sum` aggregates would be a
>    footgun disguised as helpfulness. The existing `Transition` type
>    gets away with carrying `total` (= `g.sum`) because its
>    `start..end` _is_ the full `[g.lo, g.hi)` and its entire purpose
>    is to describe the full-node energy decomposition.
> 2. _Renaming `intensity` → `own` would infect measurement types
>    with tree internals._ `Cell`, `Span`, and `Terminal` are
>    "prints" — lightweight, detached measurements that don't know
>    about the tree. The name `own` implies a complementary `sum`
>    (a partnership the type cannot fulfil), and would make
>    `Cell::to_span()` a semantic no-op that just renames `own` back
>    to `intensity` — a signal to API consumers that the naming is
>    incoherent, not that they're crossing an abstraction boundary.
> 3. _A shared vocabulary would flatten two useful levels._ The
>    `Cell` ↔ `Node` boundary is the Surface 1 ↔ Surface 1 analogue
>    of the Print ↔ Emulsion boundary — both expose fields of the
>    same underlying G-node, but one is a user-facing measurement and
>    the other is a tree-aware diagnostic snapshot. Forcing them into
>    one naming convention would either make measurements speak
>    tree-internal language (bad for `get()`/`sample()` consumers who
>    don't care about the tree) or strip the accounting distinction
>    from `Node` (bad for `layers()` consumers who need `own`/`sum`
>    decomposition).
> 4. _Adding `gnode_id` to `Cell` violates its design._ `Cell` is a
>    handle-free, graph-detached measurement. Adding an arena handle
>    would couple it back to the graph — defeating the "no borrow,
>    no identity" guarantee that makes `Cell` safe to store, send,
>    and serialize without worrying about graph lifetime.
>
> **What the doc comments should actually say.** The proposal's three
> comments are good but could be tightened:
>
> - `Cell.intensity`: cross-reference to `Node::own` is important,
>   but should also note the Pewei parallel (`Terminal::intensity`
>   and `Transition::baseline` are the same underlying value at
>   different abstraction levels). The existing comment already
>   mentions `g.own` and `g.sum` — the gap is the inter-type
>   cross-reference, not the raw explanation.
> - `Node::to_cell()`: the existing rustdoc and this api.md spec
>   already explain the `Terminal`-only restriction and the
>   semi-internal trimming gap (see the paragraph below the `Node`
>   methods list). The proposed doc comment is a _tightening_ that
>   brings the inline rustdoc up to the level of this spec document —
>   worth doing, since the rustdoc is the first thing a consumer reads.
> - `Node::to_span()`: the warning about divergent `Span.intensity`
>   values between the `Cell` and `Node` paths is genuinely missing
>   from both the rustdoc and this spec. This is the highest-value
>   change of the three — it catches the most likely misunderstanding
>   (assuming `cell.to_span().intensity == node.to_span().intensity`
>   for the same G-node, which is only true for terminals).
>
> **One concern with the proposal.** The recommended `Cell.intensity`
> comment says "for semi-internal contour cells, `Node::sum` includes
> the surviving child's energy over a wider interval than this cell
> covers." This is accurate but buries the lede. The _primary_
> consumer confusion isn't "what does `Node::sum` cover?" (since
> `Node::sum` describes itself on `Node`); it's "I called `get(42)`
> and got `intensity = 7`, then found the same G-node via `layers()`
> with `own = 7` and `sum = 42` — which is the 'real' answer?" The
> doc comment should lead with the equivalence (`intensity` = `own`)
> and then explain _why_ `sum` is deliberately absent — which the
> existing code comment already does but without naming `Node`.
>
> **Bottom line.** Three doc comments, zero API changes is the right
> answer. The naming divergence is load-bearing — it encodes three
> distinct perspectives on the same underlying data. The only real
> gap is navigability: a consumer reading `Cell.intensity` gets no
> signpost to `Node.own`, and a consumer comparing `to_span()` on
> both types gets no warning that "intensity" means different things
> on the two paths. The proposed comments close exactly that gap.
> Implement all three changes; the `Node::to_span()` divergence
> warning is the highest-priority one.

#### `Node<C, V>` — `Copy`

Snapshot of any G-node — carries `own`, `sum`, `state`, and lineage.

```rust
pub struct Node<C: Coordinate, V: Accumulator> {
    pub start: C,
    pub end: Endpoint<C>,
    pub own: V,
    pub sum: V,
    pub depth: u32,
    pub state: GState,
    pub gnode_id: GNodeId,   // ADR-M-036 D1, ADR-M-040
    pub parent: Option<GNodeId>,  // stable provenance (ADR-M-032)
}
```

Methods: `to_span() -> Span` (uses `sum`), `to_cell() -> Option<Cell>`,
`is_terminal() -> bool`, `residual_refinement() -> V` (`sum - own`), `width() -> Extent<C>`,
`is_root() -> bool` (`parent.is_none()`).

`to_cell()` returns `Some` only for `Terminal` nodes; `SemiInternal`
and `Internal` nodes return `None`. (Semi-internal cells are produced
by `get()` and `sample()`, which trim the interval to the uncovered
half — `Node::to_cell()` does not perform that trimming.)

The `gnode_id` field lets callers use nodes as map keys
(`BTreeMap<GNodeId, CellState>`) and pass them to
`GvGraph::gnode_info()` or `GvGraph::is_ancestor_of()`.

The `parent` field is **stable provenance** — it records which G-node
was split to produce this one. `None` at the root. Determined at
creation; immutable for the node's lifetime. Shield 3 (structural
immunity) guarantees the parent outlives the child. Callers use it
for upward traversal, decay scoping, and lineage queries.

#### `GState` — `Copy`

```rust
pub enum GState {
    Terminal,       // zero G-children
    SemiInternal,   // one G-child
    Internal,       // two G-children
}
```

Derived from child pointers — no stored field, zero storage overhead.

### 4.2 Contact print

The full developed image, detached from the negative.

#### `Pewei<C, V>` — `Clone`

V-depth-ordered extraction. Self-contained: no references
back to the graph.

```rust
pub struct Pewei<C: Coordinate, V: Accumulator> {
    pub domain_start: C,
    pub domain_end: Endpoint<C>,
    pub domain_bits: u32,
    pub geometry_version: u32,
    pub root_total: V,
    /// `None` = full extraction; `Some(k)` = depth-limited to BFS depth ≤ k.
    pub v_depth_limit: Option<u32>,
    pub layers: Vec<Layer<C, V>>,
}
```

Methods: `layer_count() -> usize` ($O(1)$),
`node_count() -> usize` ($O(L)$ where $L$ = `layer_count()`),
`try_visible_energy() -> Result<V, ReconstructionError>` checks the fold of
stored visible payloads, including entries without visible spatial parents.
The independent `root_total` field holds the extracted G-root total even when
no layer is visible. An unordered `root_total` or record value in a
nonnegative domain is invalid geometry, including for a rootless partial
image. Signed-domain headers are not checked for order here; an ordered
negative header reaches reconstruction's domain-specific emission rule.
`assess_validity() -> ImageValidation` checks geometry and
the available numerical relations, returning Valid, Invalid or Indeterminate.
`ImageValidationError` distinguishes invalid from indeterminate acceptance
failures; a strict reconstruction reports the latter as
`ReconstructionError::IndeterminateValidation`. An `InvariantReport` exposes
its `ValidationStatus` and the numerical findings. C16 checks complete-image
conservation, C17 checks exact local relations, and C18 checks represented
nonnegative frontiers against their limits. An unavailable comparison remains
indeterminate unless an independent exact prefix already disproves the limit.
Geometry version 2 requires `root_total`; images missing it fail loading.
Call `require_valid()` on that result for strict acceptance or
`accept_valid_or_indeterminate()` to accept numerical uncertainty explicitly.
Loading an image makes the latter choice and does not recreate private
arithmetic evidence.

Methods (require `V: Proratable`):
`try_reconstruct(max_layer: usize, acceptance: ValidationAcceptance) -> Result<Vec<Span<C, V>>, ReconstructionError>`;
`reconstruct(max_layer: usize, acceptance: ValidationAcceptance) -> Vec<Span<C, V>>` delegates and panics
on refusal. A scalar image has no arithmetic certificate, so a negative
nonnegative-domain rounded residual is refused. `GvGraph::try_reconstruct(max_layer, acceptance)`
builds an internal bound snapshot and applies the same layer truncation.
The internal graph-backed reconstruction check retains `GraphNeedsRevalidation` for an interrupted graph, before extraction or traversal. The compatibility name does not provide a recovery operation. Public callers can borrow a `GvGraph` only while its owner is ready; degraded ownership exposes no graph-backed reconstruction method or 2.0 restoration transition.
It silently clamps a negative residual only within its certified bound
and refuses one beyond that bound; exact nonnegative values are never
clamped. Signed residuals remain computed, including negative values,
even without numerical evidence. Integer subdivision uses complementary
geometric halves; floating subdivision retains rounded halves and private
evidence. A failed selected partition reports `UnrepresentablePartition`.
Performed image totals, reconstruction additions and extraction child folds
use checked arithmetic. Floating arithmetic may round at each step.
Reconstruction partitions the domain. Assessment reads the full stored image
before applying `max_layer`; its cost depends on all stored entries, while
descent depends on the entries visible at the requested cutoff and the output
span count. Assessment independently checks subtraction of
each visible child from the post-baseline remainder, as well as both
children together. An unavailable step refuses the image through
`GeometryError`. For declared exact addition, assessment also compares
checked baseline and child contributions with each both-visible stored
total; an unavailable required local fold refuses assessment. Other carriers receive no
exact-total certificate. An `Exact` comparison policy with undeclared
addition still compares the designated complete layer fold with `root_total`
natively. A mismatch is invalid even when it comes only from fold order;
a carrier whose sums depend on grouping should select `Opaque`. Assessment
does not certify arithmetic history.
A serde round trip preserves
the scalar fields but cannot recreate the graph's private certificate.
JSON can change the last digit of a float and cannot carry a nonfinite value.
Hosts storing positional payloads dispatch on an outer format version
before decoding `Pewei`; `geometry_version = 2` is required within the
new payload. There is no exact graph continuation image API.
Graph geometry checking confirms root and child occupancy and canonical
start, depth, and parent identity before deriving midpoints or traversing
descendants. Rejected geometry returns findings plus an explicit
withheld-check marker. All later structural and numerical checks are skipped;
absent assessments do not certify sums. Float `Coordinate::midpoint` and `cell_end` reject
negative-zero cell starts in every profile, including final cells, while
generated starts use canonical positive zero.

> **Reconstruction is additive, not replacement.** Each output
> `Span` carries the **fully-summed** intensity at that region:
> all ancestral baselines pro-rated and folded in, plus the node's
> own contribution. When a transition node is expanded (its children
> are visible at the truncation depth), the parent's `baseline`
> persists as a uniform background beneath the children's
> refinements — it is _supplemented_, not _overwritten_.
>
> A consumer that stamps the parent's `total` and then overwrites
> with children's values loses the baseline energy. Reconstruction handles
> the additive bookkeeping internally. Each span's `intensity` is
> the final answer for that region — just read and use it.
>
> See §PEWEI M-10 and [ADR-M-023](../adr/023-pewei-reconstruction.md)
> for the full argument.

#### `Layer<C, V>` — `Clone`

One BFS depth-level of the V-Tree.

```rust
pub struct Layer<C: Coordinate, V: Accumulator> {
    pub transitions: Vec<Transition<C, V>>,
    pub terminals: Vec<Terminal<C, V>>,
}
```

#### `Transition<C, V>` — `Copy`

Phase-transition node — a region with confirmed finer spatial structure.

```rust
pub struct Transition<C: Coordinate, V: Accumulator> {
    pub start: C,
    pub end: Endpoint<C>,
    pub baseline: V,     // g.own
    pub total: V,        // g.sum
    pub children_total: V, // folded current child contribution in a graph extraction
    pub depth: u32,      // G-Tree depth
    pub v_depth: u32,    // V-Tree depth at extraction time
}
```

Methods: `width() -> Extent<C>`, available for every `V: Accumulator`, and
`snr() -> Option<f64>` (`children_total / baseline`, `None` unless the baseline weight is positive),
which requires `V: Weighable`.

> **`Transition.children_total` — stored child fold (§THEORY M-8.2).**
>
> In exact arithmetic, the child contribution is $R=S-B$.
> The struct stores it as a field (DC-021-2 Option C). Graph extraction
> folds the current child sums for `children_total`. The image does
> not carry that fold's evidence. Rounded `total − baseline` can have
> different scalar bits.
>
> **`baseline` and `total` are authoritative.** The PEWEI reconstruction
> code (`descend`) reads those two fields to form spans; it does not use
> `children_total` as a span intensity. Assessment also reads
> `children_total`: for declared exact addition, an incorrect child fold
> can refuse the image before reconstruction. The ratio reader `snr()`
> uses the stored child fold.
>
> **Consistency is checked on use.** The struct has all-`pub`
> fields, so a caller can construct an inconsistent value via a struct
> literal. Deserialization and reconstruction assess the image; numerical
> uncertainty remains explicit. The library cannot infer the original child
> fold from `baseline` and `total` alone. Public fields retain three useful
> properties:
>
> 1. `Transition` is `Copy` — once constructed it cannot be mutated
>    field-by-field, so inconsistency can only arise at creation time,
>    never by incremental drift.
> 2. The graph extraction site computes the field from authoritative
>    current child sums, without reconstructing missing operands by subtraction.
> 3. Adding a private-fields-plus-constructor pattern would sacrifice
>    destructuring, pattern matching, and the lightweight data-record
>    ergonomics that make the PEWEI output pleasant to consume.
>
> Compare the detached `Node::residual_refinement()` method: its value holds
> only `own` and `sum`, so it still subtracts them. The rounded result
> can differ from a graph-extracted transition's child fold.
>
> **Practical guidance for downstream code.** If you construct
> `Transition` values by hand (tests, synthetic benchmarks, custom
> deserialisation), set `children_total` to the intended child contribution.
> When only `total` and `baseline` are known, subtraction is a detached
> approximation and can be unrepresentable for a custom carrier.

#### `Terminal<C, V>` — `Copy`

Leaf node — no further subdivision exists.

```rust
pub struct Terminal<C: Coordinate, V: Accumulator> {
    pub start: C,
    pub end: Endpoint<C>,
    pub intensity: V,
    pub depth: u32,
    pub v_depth: u32,
}
```

Methods: `width() -> Extent<C>`.

### 4.3 Densitometry

Isodensity zones across the G-Tree bottom contour, and the
structural decomposition of lattice-aligned strip queries through
those zones.

#### `BasisEdge<C>` — `Copy`

```rust
pub struct BasisEdge<C: Coordinate>(pub Endpoint<C>);
```

`Ord`-providing newtype for `BTreeMap` keys. Finite values delegate to
`Coordinate::total_cmp`; `AboveMax` sorts after them. This is the
domain-end sentinel for a full-width unsigned plateau map.

#### `Plateau<C, V>` — `Copy`

One plateau — a contiguous region of uniform contour depth.

```rust
pub struct Plateau<C: Coordinate, V: Accumulator> {
    pub basis_edge: BasisEdge<C>,
    pub start: C,       // thatched range start
    pub end: Endpoint<C>,         // thatched range end
    pub depth: u32,     // contour depth
    pub sum: V,         // Σ R.sum over basis elements
}
```

Methods: `width() -> Extent<C>`, `to_span() -> Span` (uses `sum` as intensity).

> **Duplicate `BasisEdge` in `Plateau`.**
> The `basis_edge` field always equals the `BTreeMap` key it is stored
> under (enforced by the key-consistency invariant in
> `check_plateau_btreemap_key_consistency`). The redundancy is
> deliberate: `Plateau` is a Surface 1 _Print_ — a `Copy`, detachable
> record that may be pulled out of the map via `.values()`, passed
> across API boundaries, or round-tripped through `serde` without its
> key. Embedding `basis_edge` keeps the value self-describing in every
> context, consistent with how `Node` carries its own `gnode_id` and
> `parent`. In practice `BasisEdge` is a single-field newtype wrapping
> `C`, so the overhead is one `C` per plateau — negligible relative
> to the BTree node cost.

A strip query through these zones decomposes into a **basis set**
(ADR-M-037, §CR.2–§CR.6):

#### `BasisElement<C, V>` — `Copy`

One element of the minimal G-node cover of a contour range.
At most two elements per range are boundary thatching semi-internals,
flagged by `is_boundary_thatch`.

```rust
pub struct BasisElement<C: Coordinate, V: Accumulator> {
    pub gnode_id: GNodeId,
    pub start: C,
    pub end: Endpoint<C>,
    pub own: V,
    pub sum: V,
    pub depth: u32,
    pub is_boundary_thatch: bool,
}
```

#### `ContourRange<C, V, E = ()>` — conditional `Clone`

Full basis-set decomposition of a lattice-aligned half-open interval,
plus pre-computed energy fields (§CR.6, §CR.10.4, §CR.13).

```rust
pub struct ContourRange<C: Coordinate, V: Accumulator, E = ()> {
    pub start: C,
    pub end: Endpoint<C>,
    pub basis: Vec<BasisElement<C, V>>,
    pub energy: V,
    pub exact_energy: V,
    pub plateau_energy: E,
    pub cross_plateau_energy: E,
    pub plateau_count: usize,
}
```

| Field                  | Definition                                                                                                                                                                                                                                                                                                           |
| ---------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `start`                | Range start (inclusive), on the endpoint lattice                                                                                                                                                                                                                                                                     |
| `end`                  | Range end (exclusive), on the endpoint lattice                                                                                                                                                                                                                                                                       |
| `basis`                | Basis set: minimal G-node cover of `[start, end)` (§CR.2)                                                                                                                                                                                                                                                            |
| `energy`               | Contour range energy (§CR.6): `Σ basis[i].sum`. Includes boundary thatching; does not double-count interior thatching (resolved by basis consolidation)                                                                                                                                                              |
| `exact_energy`         | Exact energy (§CR.13): `range_sum(start..end)`. Pro-rates boundary G-nodes under the uniform-within-cell assumption. Not generally ordered relative to `energy` (§CR.13.6)                                                                                                                                           |
| `plateau_energy`       | With a provider: sum of each selected plateau's energy after embedding into `E`. Without one: `()`, meaning not computed. A plateau's `.sum` is computed from its own leaf-level basis, independently of neighbours. |
| `cross_plateau_energy` | With a provider: carrier subtraction `embed(energy) − plateau_energy`; this can be negative or undefined. Without one: `()`, meaning not computed. |
| `plateau_count`        | Number of plateaus whose basis edge lies in `[start, end)` — i.e. `plateaus.range(start..end).count()`. Every plateau fully contained in the range is counted; boundary semantics follow the half-open interval (start-inclusive, end-exclusive)                                                                     |

`cross_plateau_energy` is computed by subtraction in the selected carrier from embedded `energy`.
The corresponding additive identity is exact only where the value
arithmetic supports it; IEEE rounding and nonfinite values can prevent
native scalar equality. The name `exact_energy` refers to the requested
spatial interval rather than exact arithmetic: boundary pro-rating can
truncate or round.

#### `ContourRangeEnergy<V, E = ()>` — conditional `Copy`

Energy-only result — lightweight alternative to `ContourRange` that
carries only the scalar energy fields, no basis set.

```rust
pub struct ContourRangeEnergy<V: Accumulator, E = ()> {
    pub energy: V,
    pub exact_energy: V,
    pub plateau_energy: E,
    pub cross_plateau_energy: E,
    pub plateau_count: usize,
}
```

Field semantics are identical to `ContourRange` — see the table above. `Clone`, `Copy`, equality and serde implementations require the corresponding capabilities on the carrier; a custom provider need not offer them to perform a query.

### 4.4 Structural snapshot

`gnode_info()` returns the same `Node<C, V>` type used by `layers()`,
containing spatial extent, accumulation, depth, state, the
`gnode_id` handle, and the stable `parent` handle. The mutable
refinement topology — which children currently exist below a node —
is available through the `#[doc(hidden)]` method `gnode_children()`
returning a `GNodeChildren`.

#### `GNodeChildren` — `Copy`, `#[doc(hidden)]`

```rust
pub struct GNodeChildren {
    pub left: Option<GNodeId>,
    pub right: Option<GNodeId>,
}
```

`Debug`, `Clone`, `Copy`, `PartialEq`, `Eq`.

These fields reflect the graph's **current refinement state** and
may change after any mutation (split, eviction, legacy promotion).
They are `#[doc(hidden)]` because they fail the snapshot test:
mutable topology, not stable provenance.

### 4.5 Handles

Opaque references back into the graph.

```rust
pub struct GNodeId {
    index: NonZeroU32,       // 1-indexed arena slot
    generation: u32,         // slot iteration count at creation time
}
```

Opaque generational handle (ADR-M-040). Used by `decay()` (`root`
parameter), `g_root()`, `gnode_info()`, `gnode_children()`,
`is_ancestor_of()`. Also appears in `Node.gnode_id`, `Node.parent`,
and `BasisElement.gnode_id`.

The generation counter detects stale handles after arena slot reuse.
The public G-node arena retires a slot after its final generation is removed,
so no previously issued slot generation recurs. The internal V-node arena
continues to reuse slots. An out-of-range public slot follows the consuming
method's non-live-handle result without consulting a fabricated generation.
Any consuming method panics with a diagnostic message if the
generation does not match the slot's current generation.

**Size:** 8 bytes. `Option<GNodeId>` is also 8 bytes, using the
`NonZeroU32` index niche. The internal hot paths use the
4-byte `GSlotPointer` (`pub(crate)`) — `GNodeId` exists only at
the API boundary.

`GNodeId`: `Clone`, `Copy`, `Debug`, `PartialEq`, `Eq`, `PartialOrd`,
`Ord`, `Hash`.

`GNodeId` carries
`#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]`.

`from_parts(index, generation)`, `index()`, and `generation()` are
`#[doc(hidden)]` — available for serialization and diagnostics but
not part of the primary API surface.

`VSlotPointer` is `pub(crate)` — it has no public consuming method
(ADR-M-032 handle test). `v_root()` is likewise `pub(crate)`.
Neither is re-exported from the crate root.

> **Serde on handles — resolution of §4.5 vs §4.6/§7.3.**
>
> The code agrees with §4.5: both `GNodeId` and `VSlotPointer` carry the
> conditional serde derives. §4.6 ("all Surface 1 types _except
> handles_") and §7.3 ("except opaque handles") were wrong and have
> been corrected.
>
> Handles _should_ have serde. The safety concern — that deserializing
> an arbitrary index could mint a handle that bypasses validation — is
> real but already mitigated: every consuming method (`gnode_info`,
> `is_ancestor_of`, `decay`) validates the handle against the arena's
> generation counter and occupancy bitmap, panicking on a stale generation
> while following each consuming method's non-live-handle contract for an
> unknown slot. The handle is an opaque index + generation, not
> a capability token. Refusing to serialize it would force callers to
> use the `#[doc(hidden)]` `from_parts()`/`index()`/`generation()`
> triple manually — strictly worse ergonomics for the same trust
> boundary.
>
> Additionally, `GNodeId` appears as a field inside `Node` and
> `BasisElement`, both of which are serde-enabled. Excluding the
> handle from serde would break serialization of those types entirely
> (the derive would fail to compile because a field's type would not
> implement `Serialize`/`Deserialize`).
>
> The appropriate mental model: handles serialize their opaque index
> and generation, not a meaningful identity. A deserialized `GNodeId`
> is only valid against the graph instance that produced it — the
> same constraint that applies to handles obtained at runtime. Serde
> adds no new attack surface beyond what `from_parts()` already permits.

### 4.6 Invariants

Every Print is `Debug` and carries no mutable reference into the
graph. Most are `Copy`; `Pewei`, `Layer`, and `ContourRange` are
`Clone`-only because they own `Vec`s. All Prints — including handles — carry
`#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]`.
Handles serialize their opaque arena index; a deserialized handle
is only valid against the graph instance that produced it (see
§4.5 resolution note). The shared `Endpoint` and `Extent` also have
conditional serde derives; `GeometryError` and `ReconstructionError`
do not.

### 4.7 Tagged boundaries and reconstruction errors

#### `Endpoint<C>`

`Endpoint<C>` is an exclusive boundary: `Value(C)` stores a representable
coordinate and `AboveMax` lies just beyond the largest unsigned coordinate.
`value(self) -> Option<C>` returns `None` for `AboveMax`.
`contains_from(self, start: C, x: C) -> bool` requires `C: Coordinate`
and tests `start <= x < end`;
an incomparable coordinate is outside the interval. `AboveMax` is not a
valid float-domain end. `Endpoint<C>` is `Copy`, `Clone`, `Debug` and
`PartialEq` when `C` supports the corresponding trait; it supports
`Eq`, `Ord` and `Hash` when `C` supports the corresponding trait,
`PartialOrd` when `C: PartialOrd`, and `Display`
when `C: Display`. The `serde` feature enables serialization.

#### `Extent<C>`

`Extent<C>` is an exact width: `Value(C)` stores a representable width
and `Full` denotes the entire unsigned coordinate domain.
`value(self) -> Option<C>` returns `None` for `Full`.
`to_f64(self) -> f64` projects the width and may round wide integers;
it panics if `C::BITS` exceeds the exponent range of `i32`.
`Extent<C>` is `Copy`, `Clone`, `Debug` and `PartialEq` when `C` supports
each trait; it supports `Eq` and `Hash` when `C` does, and `Display` when `C: Display`.
The `serde` feature enables serialization.

#### `GeometryError`

`GeometryError` is the opaque error carried by an invalid image assessment and the
payload of `ReconstructionError::InvalidGeometry`. It has no
public constructor or fields. It implements `Debug`, `Clone`, `PartialEq`,
`Eq`, `Display` and `std::error::Error`; its text is diagnostic, not a
format to parse.

#### `ReconstructionError`

`ReconstructionError` is the non-exhaustive error from fallible
reconstruction. `GraphNeedsRevalidation` refuses graph-backed reconstruction for an interrupted graph under every policy. Its compatibility name does not imply a recovery operation or authorize inspection of the selected degraded owner.
`InvalidGeometry(GeometryError)` carries image validation
failure or an internal reconstructed span depth that cannot fit `u32`;
`UnrepresentableSubtraction` denotes a checked subtraction that
cannot be represented; `UnrepresentablePartition` denotes an unavailable
selected half-partition; `UnrepresentableAddition` denotes a performed
detached addition that cannot be represented. `IndeterminateValidation`
refuses strict reconstruction when the assessment cannot establish validity. `NegativeExact`, `NegativeBeyondBound` and
`NegativeWithoutEvidence` distinguish the three nonnegative-domain
refusals; `InvalidEvidenceBinding` guards the private graph-backed image
against a mismatched snapshot. Match with a wildcard arm for future
variants. The enum implements `Debug`, `Clone`, `PartialEq`, `Eq`,
`Display` and `std::error::Error`. Its text is diagnostic.

---

## 5. Surface 2 — Film

The **opaque operational types** through which users expose, measure,
and attenuate the medium.

### 5.1 Checked construction and committed limits

`CheckedConfig<C, V, N>` holds a `SplitThreshold<V>` above neutral importance, a validated `CreationDepth`, and optional checked `NodeBudget` and `PolicyLimit` inputs. `GraphOwner::from_checked(config)` constructs the ready graph. There is no public configuration struct literal, default graph constructor or mutable graph constructor.

`NodeBudget::explicit(requested, capacity)` returns a clamp report containing the requested and effective hard ceiling. A present ceiling is at least three. `PolicyLimit::new(q)` requires a positive target. A policy without an explicit ceiling derives $H=2q+1$ and $L=q$; an explicit ceiling with a policy derives `L = min(q, (H - 1) / 2)`. The ready snapshot names the effective ceiling, its source, the binding relation, the target and the live G-node count.

Only `GraphOwner` changes limits. A meaningful explicit hard move validates the complete prospective pair and both binding predicates before writing, performs no eviction and publishes one new tuple. A policy contraction removes current terminals under the old committed tuple, finishes repair, then publishes the new tuple. A request that changes nothing performs no evidence write. A refusal before the first write leaves ready ownership; a failure after an earlier removal leaves degraded storage.

### 5.2 `GvGraph<C, V, N>` and owning mutation

`GvGraph` is available only as an immutable ready borrow from `GraphOwner`. It provides graph queries and snapshots; it has no public construction or mutation route. `GraphOwner` supplies `observe`, `decay`, `extend_observations`, `maintain`, `set_hard_limit` and `set_policy_limit`. A degraded owner exposes neither ready queries nor mutation. The read methods below are called through an immutable ready borrow; mutation remains on `GraphOwner`.

`DegradedGraph::encode_bytes(CodecLimits)` borrows retained storage and returns owned archive bytes or `CodecError`. `DegradedGraph::decode_bytes(bytes, CodecLimits)` validates a supported archive and returns degraded storage only. `CodecLimits::new(bytes, records, nesting, allocation)` supplies four independent allowances with no preset; zero is a valid allowance that refuses an operation needing that resource. This format needs a nesting allowance of at least 3. A decoder needs byte allowance at least its input length and allocation allowance approximately its input length plus the fixed section inventory; counted items cannot exceed one per four input bytes. `CodecError::ResourceLimit { allowance }` names the exhausted `CodecAllowance` so a caller can raise that allowance. The decoder accepts stored contour shape independently of local contour tracking and preserves it on re-encoding. Stored graph links, counts, numerical evidence and limit relations remain unverified. Supported scalar encodings are the built-in unsigned integers and floating values, with signed floating values in the value role; a custom coordinate or value carrier returns `UnsupportedEncoding`. This archive is separate from detached snapshot Serde and cannot resume mutation or produce a ready graph.

```rust
pub struct GvGraph<C: Coordinate, V: Accumulator, const N: u32> { /* opaque */ }
```

- `C` — coordinate type (`u8`..`u128`, `f32`, `f64`).
- `V` — accumulation / intensity type (`u8`..`u128`, `f32`, `f64`).
- `N` — domain bit-width. The domain is `[0, 2^N)`.

All fields are `pub(crate)`. The struct is opaque to external consumers.

**Method index** — `GraphOwner` owns writes and `GvGraph` supplies immutable ready reads.

| Receiver and method | Bound | Category | Description |
| --- | --- | --- | --- |
| `GraphOwner::from_checked` | `Accumulator` | Construction | Install checked inputs and create a ready root |
| `GraphOwner::observe` | `Inspectable` | Mutation | Route, accumulate, split, repair and maintain |
| `GraphOwner::extend_observations` | `Inspectable` | Bulk mutation | Ordered observations under one outer boundary |
| `GraphOwner::decay` | `Attenuatable + Inspectable` | Mutation | Scale a subtree and finish repair and maintenance |
| `GraphOwner::maintain` | `Inspectable` | Maintenance | Remove current terminal candidates to the committed target |
| `GraphOwner::set_hard_limit`, `set_policy_limit` | `Inspectable` | Limits | Validate and publish one committed tuple |
| `GraphOwner::ready_limits`, `ready_diagnostics` | `Accumulator` | Readout | Coherent committed limits and mutation diagnostics |
| `GvGraph::get`, `gnode_info`, `is_ancestor_of` | `Accumulator` | Read | Point and handle queries |
| `GvGraph::plateaus`, `select_plateaus` | `Inspectable` | Projection | Contour basis access |
| `GvGraph::range_sum` | `Proratable` | Projection | Pro-rated sum over an arbitrary range |
| `GvGraph::contour_range`, `contour_range_energy` | `Proratable + Inspectable` | Projection | Ledger decomposition without overlap fields |
| `GvGraph::contour_range_with_exact`, `contour_range_with_rounded` and energy counterparts | `Proratable + Inspectable` | Projection | Query-selected overlap carrier |
| `GvGraph::sample` | `Weighable` | Sampling | Weighted random cell |
| `GvGraph::extract`, `layers` | `Inspectable` | Snapshot | Detached image and lazy layer walk |
| `GvGraph::node_count`, `terminal_count`, `semi_internal_count`, `structural_mutation_counts`, `total_sum`, `g_root` | `Accumulator` | Readout | Ready graph population, history, aggregate and root |

Observation cost includes routing, propagation, actual repair work and plateau maintenance. A contraction also charges each current-terminal selection and removal; candidate selection can scan the current tree after every removal, so no height-only or fixed-work claim follows from the target. `semi_internal_count` scans occupied arena slots; retired public-handle slots can make physical storage larger than live population. Other listed scalar accessors read maintained state. Without live contour tracking, `plateaus()` rebuilds the contour on demand.

#### Construction

```rust
use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SplitThreshold};
let checked = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
let mut owner = GraphOwner::from_checked(checked);
owner.observe(42, 1u64).unwrap();
```

Construction validates the coordinate domain, threshold and prospective limit relation before installing the graph. The ready graph begins with one root covering the full domain. There is no public graph constructor or mutable graph accessor. Explicit hard inputs are built with `NodeBudget::explicit`, which returns a clamp report.

#### Observation (owning mutation)

`GraphOwner::observe(coord, delta) -> Result<(), OwnerMutationError>` routes and accumulates one observation, then completes split, repair, plateau work and current-target maintenance before ready publication. A typed pre-write refusal returns `Refused`; a typed failure after arming returns `Interrupted` and retains degraded storage. A required V or plateau fold, or user arithmetic, can panic and unwind without a result; the same first-write ownership boundary applies. Cost includes routing, propagation, actual repair-drain work and plateau maintenance; a new required current-basis fold can add work proportional to the affected basis population.

`GraphOwner::extend_observations(iter)` applies observations in order under one outer interruption boundary. Each inner item finishes repair and maintenance before the next item is read; the iterator is destroyed before ready ownership returns. A later refusal or iterator panic after a committed prefix retains degraded storage.

#### Point query

```rust
pub fn get(&self, coord: C) -> Cell<C, V>;
```

Infallible. Routes to the terminal or semi-internal receiver.
Out-of-domain coordinates are clamped. NaN panics. For semi-internal
nodes, the returned `Cell` interval is the **uncovered half** — the
sub-interval where the missing child would be, not the child's half.
The `intensity` is the node's `g.own`: all energy that was ever
accumulated directly on this node (pre-split observations spanning
the full interval + post-eviction observations routed to the
vacated half; see §IDEA M-5.5.1).

_Example._ A semi-internal node covers `[4, 8)` with a left child
occupying `[4, 6)`. The right half `[6, 8)` has no child —
`get(7)` returns `Cell { start: 6, end: 8, intensity: g.own, .. }`.
Conversely, `get(5)` routes through the left child and never stops
at this node.

Cost: $O(\text{depth})$ — equivalently $O(d_{\text{geo}})$, at most $O(N)$.

> **Routing vs. plateau point queries.** The theory document
> (§IDEA M-5.6.7, §IDEA M-18.9) defines two complementary point
> queries. `get()` is the **routing point query**: a G-Tree descent
> returning a `Cell` — observation-level truth at $O(d_{\text{geo}})$.
> The **plateau point query** is a floor-key lookup on the `BTreeMap`
> returned by `plateaus()`:
> `plateaus.range(..=BasisEdge(Endpoint::Value(coord))).next_back()` — structural
> truth returning a `Plateau` at $O(\log P)$. The two have different
> costs, return types, and semantics; see §IDEA M-5.6.7 for the full
> distinction.

#### Plateau projection

Available when `V: Inspectable`.

```rust
pub fn plateaus(&self) -> Cow<'_, BTreeMap<BasisEdge<C>, Plateau<C, V>>>;
```

Returns the live `BTreeMap` mirror of the G-Tree's bottom contour.
With `dynamic-contour-tracking` (default): `Cow::Borrowed` — $O(1)$
when its consistency check is inactive. Debug builds and release builds
with DEBUG tracing rebuild the reference before returning the borrow.
Without: `Cow::Owned` — $O(G)$ rebuild.

The standard `BTreeMap` query surface is available directly:

- **Range query:** `plateaus.range(a..b)`
- **Iteration:** `for (_, p) in &*plateaus`
- **Length:** `plateaus.len()`
- **Floor-key lookup:** `plateaus.range(..=BasisEdge(Endpoint::Value(coord))).next_back()`

#### Range sum

Available when `V: Proratable`.

```rust
pub fn range_sum<R: RangeBounds<C>>(&self, range: R) -> V;
```

Recursive G-Tree descent with pro-rated `g.own` at partial overlaps.
For nonnegative values, a partial contribution is capped at `g.own`
when floating conversion would round it above the stored value.
Accepts `a..b`, `a..=b`, `..b`, `a..`, `..`. Out-of-domain bounds are
clamped. Empty ranges return `V::zero()`. NaN bounds panic.
For float coordinates, an included end (`a..=b`, `..=b`) or excluded start
panics because floats have no successor boundary (ADR-M-020); use `a..b`,
`a..`, `..b` or `..`.
A required partial-range addition that is unavailable panics in every profile with
`range_sum(): unrepresentable query addition`. This is a read failure and
does not change graph readiness.

Cost: $O(N)$.

#### Contour range decomposition

Available when `V: Proratable + Inspectable`.

Builds on the plateau projection — endpoints must lie on the
endpoint lattice (the set of plateau basis edges plus the domain
sentinel $2^N$).

$0$ is **always** in the endpoint lattice. The G-root covers
$[0, 2^N)$ and can never be evicted; the leftmost basis element in
the DFS therefore always has `BasisEdge(Endpoint::Value(0))`. A freshly constructed
graph has a single root plateau at `BasisEdge(Endpoint::Value(0))`, and no sequence
of splits or evictions can remove it: splits only add children (whose
leftmost terminal still starts at $0$), and the merge pass in
`build_plateaus` preserves `BasisEdge(Endpoint::Value(0))` as the first key since
there is never a left neighbour to absorb it into. Consequently,
`contour_range(BasisEdge(Endpoint::Value(0)), BasisEdge(Coordinate::domain_end(N)))` always
succeeds (full-domain query).

```rust
pub fn contour_range(
    &self,
    start: BasisEdge<C>,
    end: BasisEdge<C>,
) -> Option<ContourRange<C, V>>;
```

Full basis-set decomposition of a lattice-aligned half-open interval
`[start, end)` (§CR.2–§CR.6). Endpoints must lie on the endpoint
lattice — the set of plateau basis edges plus the domain sentinel
`2^N`. Returns `None` if either endpoint is not in the lattice or
`start >= end`.

The result contains the basis set (§CR.2), ledger contour energy
(§CR.6, `Σ basis.sum`) and ledger exact energy (§CR.13, `range_sum`).
Its overlap fields are `()` because no provider was selected. See the
`ContourRange` field table above for their provider-enabled meanings.

The ledger basis fold uses checked addition and panics in every profile
with `contour_range(): unrepresentable basis addition` if a required
intermediate is unavailable. The exact-energy `range_sum` pass can also
panic with `range_sum(): unrepresentable query addition`. Without dynamic
contour tracking, acquiring plateaus can independently refuse an
unrepresentable on-demand fold. These are read failures; they do not
change graph readiness. A carrier-free call performs no overlap embedding,
addition or subtraction.

Cost: $O(N + P)$ for the depth-bounded decomposition and the selected
plateau range of $P$ entries, plus on-demand plateau rebuild when tracking
is disabled.

Provider-enabled full calls have these signatures:

```rust
pub fn contour_range_with_exact<P: ExactOverlapCarrier<V>>(
    &self, start: BasisEdge<C>, end: BasisEdge<C>, provider: &P,
) -> Option<ContourRange<C, V, P::Carrier>>
where V: ExactRealisedAddition;
pub fn contour_range_with_rounded<P: RoundedOverlapCarrier<V>>(
    &self, start: BasisEdge<C>, end: BasisEdge<C>, provider: &P,
) -> Option<ContourRange<C, V, P::Carrier>>;
```

They embed every selected plateau sum before checked carrier addition,
then embed the completed ledger energy and subtract in the carrier.
An unavailable required step panics respectively with
`contour_range(): unrepresentable overlap embedding`,
`contour_range(): unrepresentable plateau overlap addition`, or
`contour_range(): unrepresentable cross overlap subtraction`.
These are read refusals and leave graph readiness unchanged. `I128Overlap`
supports unsigned ledgers through `u64`; `F64Overlap` supports built-in
and signed-wrapper floats. Rounded `F64Overlap` returns NaN for an undefined
derived result, including infinity minus infinity. A custom rounded provider
may report unavailability through the same declared failure path. Neither
an undefined overlap nor an unavailable independent replay implies corrupt
stored graph state.

```rust
pub fn contour_range_energy(
    &self,
    start: BasisEdge<C>,
    end: BasisEdge<C>,
) -> Option<ContourRangeEnergy<V>>;
```

Energy-only variant — same lattice-endpoint requirement, same $O(N + P)$
cost and delegated arithmetic refusal. Returns only the scalar energy fields; the basis set is
computed but not exposed. (A dedicated fast path that skips the
allocation is a natural future optimisation.)

Cost: $O(N + P)$, plus on-demand plateau rebuild when tracking is disabled.

The corresponding `contour_range_energy_with_exact` and
`contour_range_energy_with_rounded` methods accept the same provider
reference and return `Option<ContourRangeEnergy<V, P::Carrier>>`.
Each delegates to its provider-enabled full call and has the same arithmetic
failure and undefined-result behavior.

#### Plateau selection

Available when `V: Inspectable`.

```rust
pub fn select_plateaus(&self, lo: C, hi: Endpoint<C>) -> Option<(BasisEdge<C>, BasisEdge<C>)>;
```

Given arbitrary dyadic coordinates `[lo, hi)`, snaps outward to the
nearest lattice-aligned endpoints that span all overlapping plateaus
(§CR.12). The returned pair is valid for `contour_range()` and
`contour_range_energy()`.

Returns `None` if the plateau map is empty, `lo >= hi`, no plateau overlaps
`[lo, hi)`, or a float `lo` is negative, including negative zero. Unlike
`get()` and `range_sum()`, this selection does not clamp its start.

Cost: $O(\log P)$ — two `BTreeMap` lookups.

#### Proportional sampling

Available when `V: Weighable`. This capability promises a nonnegative,
non-NaN proportional weight for admitted graph values. The primitive floats
provide it on their declared nonnegative domain; `SignedF32` and `SignedF64`
do not. Consistency policy and arithmetic-law declarations do not grant it.
A custom carrier with a signed declared domain may implement `Weighable` only
if its projection is nonnegative and non-NaN throughout that admitted domain.

```rust
pub fn sample(&self, rng: &mut impl Rng) -> Option<Cell<C, V>>;
```

Weighted random walk from the V-Tree root. Returns `None` if total
intensity is zero.
With the standard random adapter, each local draw lies on a finite
binary64 grid and is compared strictly with rounded cumulative weights.
The positive unit sibling of a child weighted `2^53` has no draw interval;
positive support and small relative error are not guaranteed. Infinite
cached child weights share selection among themselves and exclude finite
siblings. A custom RNG supplies its own draw law.

The landing V-entry is typically a terminal G-node, but may be
semi-internal or internal (with frozen pre-split intensity — see
[ADR-M-019](../adr/019-sampling-semantics.md) and §IDEA M-6.5).

- **Terminal:** `Cell` covers the full `[lo, hi)` range;
  `intensity = g.own = g.sum`.
- **Semi-internal:** `Cell` is narrowed to the uncovered half with
  `intensity = g.own`, exactly as `get()` would return. There is a
  deliberate spatial mismatch between the entry's competitive weight
  (which spans the full node range) and the output interval (uncovered
  half only) — see [ADR-M-016](../adr/016-semi-internal-state.md) and
  §IDEA M-5.5.1 for the rationale.
- **Internal:** `Cell` covers the full `[lo, hi)` range;
  `intensity = g.own` (frozen baseline from before the split).
  Both halves have children, so no narrowing occurs.

Under exact nonnegative proportional weights and the V-tree uncle
constraint, expected node visits are $\leq H/\log_2\varphi + O(1)$,
where $H$ is the Shannon entropy of the weight distribution. Rounded weight conversion and floating-point selection need their own error accounts. See §THEORY M-4.3 for
the bound and §IDEA M-18.1 for the Fibonacci overhead analysis.

#### PEWEI extraction

Available when `V: Inspectable`.

```rust
pub fn extract(&self) -> Pewei<C, V>;
pub fn extract_to(&self, max_v_depth: u32) -> Pewei<C, V>;
```

BFS walk of the V-Tree producing a V-depth-ordered, layered
snapshot. V-entries backed by terminals become `Terminal` values;
entries backed by internal or semi-internal G-nodes become
`Transition` values. V-structural nodes are scaffolding and are not
emitted.

`extract()` captures all layers (delegates to `extract_to(u32::MAX)`).
`extract_to(K)` limits the BFS to V-Tree depths `0..=K` — layers
beyond `K` are absent. The resulting `Pewei` carries
`v_depth_limit: Some(K)` when truncation occurred, `None` otherwise.
(ADR-M-041, DC-041-1/DC-041-2.) An unavailable transition-child fold
panics with `GvGraph::extract_to(): unrepresentable detached addition`
through either scalar extraction method.

Cost: $O(L_K + S_K)$ where $L_K$ and $S_K$ are V-entries and
V-structural nodes at depths $\leq K$. For `extract()`,
$L_K = L$, $S_K = S$.

#### Layer iteration

Available when `V: Inspectable`.

```rust
pub fn layers(&self) -> impl Iterator<Item = (usize, Node<C, V>)> + '_;
pub fn layers_to(&self, max_v_depth: usize) -> impl Iterator<Item = (usize, Node<C, V>)> + '_;
```

Lazy V-Tree BFS yielding `(layer_index, Node)`. Streaming counterpart
to `extract()` / `extract_to()` — same traversal order, same node
classification, but yields `Node` view types without allocating the
full `Pewei` snapshot. `layers()` delegates to `layers_to(usize::MAX)`.
`layers_to(K)` respects the depth limit in the BFS queue, avoiding
wasted structural expansion below the cutoff (ADR-M-041, DC-041-3).

Cost: $O(L_K + S_K)$ total, amortised across `next()` calls.

#### Temporal decay and maintenance

`GraphOwner::decay(root, attenuation, q) -> Result<(), OwnerMutationError>` applies subband-adaptive decay to a live G-subtree. `attenuation` is nonnegative, including infinity; `q` is in `[0, 1]`. At zero attenuation, the per-depth factor follows the $0^0 = 1$ convention: with `q = 1`, the subtree root survives while finer values are zeroed (§THEORY M-7.3). The owner completes repair and current-target maintenance before publishing readiness. An invalid parameter returns a typed pre-write refusal; a stale root remains a programmer-error panic before writing (ADR-M-040 D4). An unavailable required G fold after arming returns an interrupted error; required V and plateau folds can panic instead, and an unwind after arming leaves the owner degraded. The ready graph can be read through `owner.ready()` before choosing a root handle.

`GraphOwner::maintain() -> Result<u32, OwnerMutationError>` removes current terminal candidates until the committed operating target holds, returning the removal count. Each candidate is selected from the current tree after the preceding removal and repair. Absorption removes its terminal V leaf before depositing its checked value in the G parent; an interruption after a committed removal retains degraded storage. Candidate selection may scan the current tree for every removal, so no fixed-work bound follows from the target. §THEORY M-A.7 leaves the linear-cascade hypothesis open.

#### G-node introspection (ADR-M-036)

Available always (only requires `V: Accumulator`).

```rust
pub fn gnode_info(&self, id: GNodeId) -> Option<Node<C, V>>;
```

Returns a `Node` snapshot of the specified G-node, or `None` if its
slot was never allocated or is retired and the handle has its final generation.
An evicted handle panics on a generation mismatch (ADR-M-040). All fields are captured at
call time — the result does not borrow the graph. The `parent` field
is the node's stable provenance; for mutable child linkage, see
`gnode_children()`.

Cost: $O(1)$ — single arena lookup plus depth computation.

```rust
#[doc(hidden)]
pub fn gnode_children(&self, id: GNodeId) -> Option<GNodeChildren>;
```

Returns the current child handles of the specified G-node, or `None`
for a never-allocated slot or its final retired generation. An evicted
handle panics as in `gnode_info()`. The returned values reflect the graph's
refinement state at call time and may be invalidated by any subsequent
mutation.

Cost: $O(1)$ — single arena lookup.

```rust
pub fn is_ancestor_of(&self, ancestor: GNodeId, descendant: GNodeId) -> bool;
```

Whether `ancestor` is a **proper** ancestor of `descendant` in the
G-Tree (strict interval containment; a node is not its own ancestor).
Returns `false` for a never-allocated slot or its final retired generation.
An evicted handle in either position panics as in `gnode_info()`.

Cost: $O(1)$ — two arena lookups plus interval comparison.

#### Plateau rebuild (`#[doc(hidden)]`)

Available when `V: Inspectable`.

```rust
#[doc(hidden)]
pub fn build_plateaus(&self) -> BTreeMap<BasisEdge<C>, Plateau<C, V>>;
```

Rebuilds the full plateau map from scratch via a DFS walk of the
G-Tree. Returns an owned `BTreeMap`. This is the fallback used by
`plateaus()` when `dynamic-contour-tracking` is disabled, and is
also useful for diagnostics and invariant checking against the live
mirror. An unrepresentable required fold panics with the plateau-build
payload; the on-demand read does not change graph state. With live
tracking, an unavailable independent mirror sum is indeterminate;
independently detected key and geometry mismatches remain violations.

Cost: $O(G + B \log B)$ where $G$ = total G-nodes, $B$ = basis size.

```rust
#[doc(hidden)]
#[cfg(feature = "dynamic-contour-tracking")]
pub fn debug_plateau_basis(
    &self,
) -> Vec<(BasisEdge<C>, Vec<(usize, C, C, &'static str, u32)>)>;
```

Exposes the internal per-plateau basis bookkeeping for integration
tests that need to diagnose plateau invariant violations.
Only available with `dynamic-contour-tracking`.

#### Accessors

```rust
// Ready population — maintained counters.
pub const fn node_count(&self) -> u32;         // total G-nodes
pub const fn terminal_count(&self) -> u32;     // leaf cells only
pub fn total_sum(&self) -> V;                  // G-root sum (aggregate of all observations)

// Population by G-node state — scanned, not maintained.
pub fn semi_internal_count(&self) -> u32;      // nodes carrying exactly one G-child

// Structural history — monotonic totals since construction.
pub const fn structural_mutation_counts(&self) -> StructuralMutationCounts;

// Tree handles.
pub fn g_root(&self) -> GNodeId;
```

Committed hard and policy inputs, their effective ceiling, source, binding and current target are read through `GraphOwner::ready_limits()`. It returns `None` when the owner is degraded. The creation depth is validated by `CheckedConfig` before construction and does not change afterward.

`semi_internal_count` returns the number of G-nodes carrying exactly one G-child. These are the half-subdivided cells of the observation-receiving contour: the half that was never subdivided still accumulates locally, so the node is a cell in its own right as well as an ancestor. The scan visits every physical G-node slot and filters on occupancy. Reusable slots remain on a free list; retired public-handle slots remain physical and may make the arena's slot length exceed the high-water mark of the live node count. A live-node ceiling alone cannot bound cumulative retirement.

`structural_mutation_counts` returns the monotonic totals specified immediately below. A fresh graph starts at zero, so replacing a graph opens a new counter epoch — callers that report interval deltas snapshot the value right after construction or replacement, otherwise the replacement itself reads as a collapse to zero.

#### `StructuralMutationCounts` — `Copy`

```rust
pub struct StructuralMutationCounts {
    pub splits: u64,
    pub evictions: u64,
    pub restorations: u64,
}
```

`Debug`, `Clone`, `Copy`, `Default`, `PartialEq`, `Eq`.

| Field          | Counts                             | Incremented by                                                                    |
| -------------- | ---------------------------------- | --------------------------------------------------------------------------------- |
| `splits`       | child G-nodes created by bisection | every bootstrap or catalytic split, two per bisection                             |
| `evictions`    | terminal child G-nodes removed     | every terminal removal, including current-target maintenance |
| `restorations` | missing child G-nodes recreated    | every legacy promotion performed during rebalance, one per recreated child        |

A split is counted per child created rather than per parent bisection, so a bisection that creates both children adds two. Counting the individual structural changes is what makes the totals composable across operations: a caller can add the effect of two calls without reconstructing events from node-state deltas. Restoration is not a bisection — legacy promotion recreates a single missing child and adds one restoration, leaving `splits` untouched.

Each total saturates at `u64::MAX` rather than wrapping, so none ever decreases during a graph's lifetime. `Default` is the all-zero value a fresh graph starts from, which makes `StructuralMutationCounts::default()` the comparison for "no structural mutation has happened yet".

#### Three deterministic read decompositions

`extract()`, `plateaus()`, and `contour_range()` are orthogonal
read projections of the same dual-tree (distinct from the
theory-derived triple in §THEORY M-14.2 / ADR-M-032, which lists
plateaus, PEWEI, and proportional sampling — a stochastic operation
that doesn't fit a structural-decomposition table):

|              | `extract()` / PEWEI          | `plateaus()` / BTreeMap         | `contour_range()` / decomposition |
| ------------ | ---------------------------- | ------------------------------- | --------------------------------- |
| **Tree**     | V-Tree (significance)        | G-Tree (spatial)                | G-Tree (spatial)                  |
| **Ordering** | Significance (V-depth BFS)   | Spatial (left-to-right contour) | Spatial (segment-tree descent)    |
| **Question** | What's important?            | What shape did adaptation take? | What's the energy breakdown here? |
| **Cost**     | $O(n)$, allocates            | $O(1)$ borrow when its reference check is inactive | $O(N)$, allocates                 |
| **Path**     | Cold (checkpointing, export) | Hot (per-query)                 | Warm (analytical strip queries)   |

No single projection subsumes the others. Together they form the
complete read surface of the dual-tree.

### 5.3 Chemistry contracts

Trait bounds that constrain what coordinate spaces, intensity types,
and observation types are compatible.

#### `Coordinate`

```rust
pub trait Coordinate: Copy + PartialOrd + Debug + Default + Send + Sync + 'static {
    const BITS: u32;
    fn zero() -> Self;
    fn domain_end(n: u32) -> Endpoint<Self>;
    fn midpoint(lo: Self, depth: u32, n: u32) -> Option<Self>;
    fn cell_end(lo: Self, depth: u32, n: u32) -> Endpoint<Self>;
    fn width(start: Self, end: Endpoint<Self>) -> Extent<Self>;
    fn from_u64(v: u64) -> Self;
    fn next_value(self) -> Endpoint<Self>;
    fn to_f64(self) -> f64;
    fn is_nan(self) -> bool;
    fn total_cmp(&self, other: &Self) -> std::cmp::Ordering;
}
```

Provided for `u8`, `u16`, `u32`, `u64`, `u128`, `f32`, `f64`.
`BITS` is storage width for unsigned types and exact dyadic resolution
for floats (24 for `f32`, 53 for `f64`). A cell is identified by its
aligned start and geometric depth; finality is `depth == n` for both
families. `Endpoint::AboveMax` represents the finite exclusive boundary
above an unsigned maximum, and `Extent::Full` represents its full-domain
width. Neither tag is valid for a float domain. A full-width unsigned
graph therefore includes `MAX` as an ordinary coordinate; it is not an
end sentinel. Float graphs stop at unit cells, even where finer
floating subdivision would be representable.

#### `Accumulator`

The core bound on `GvGraph<C, V, N>`. The [Standard property
profile](idea.md#27-recommended-configurations) (P0–P5, ADR-M-033)
applies when its nonnegative and exact mathematical premises hold; the
base trait does not assert those optional laws. IEEE addition is not exactly associative.
Signed float wrappers admit negative own values; they do not implement
`Weighable`, so proportional sampling is unavailable, and they do not inherit
the nonnegative governance guarantees.

```rust
pub trait Accumulator: Copy + PartialOrd + Debug + Default + Send + Sync + 'static {
    type Consistency: ConsistencyPolicy<Self>;
    type Addition: AdditionLaw;
    type Difference: DifferenceLaw;
    const DOMAIN: ValueDomain;
    fn zero() -> Self;
    fn add(self, other: Self) -> Self;
    fn checked_add(self, other: Self) -> Option<Self>;
    fn sub(self, other: Self) -> Self;
    fn checked_sub(self, other: Self) -> Option<Self>;
}
```

Provided for `u8`..`u128`, `f32`, `f64`, `SignedF32` and `SignedF64`.
Unsigned values select `Exact` and both exact arithmetic laws; primitive floats select their IEEE
policy and `NonNegative`; signed wrappers select their IEEE policy and
`Signed`. Both floating families declare `Unspecified` for addition and difference. A custom `Eq` value may select `Exact`; a rounded custom
value without `Eq` may select `Opaque`, which checks copies but does
not certify sums. `checked_add` and `checked_sub` must agree with their
ordinary counterparts whenever they return a value. Cross-type
arithmetic is handled by `Observation<V>`.

Every carrier must make equality at zero compatible with addition: whenever a represented `x == V::zero()`, adding `x` to a represented `a` compares equal to `a` when that sum is representable. Terminal eviction uses that equality for its zero-child shortcut. A custom equality that groups a non-identity value with zero violates this value-trait contract.

Every custom accumulator names `Addition` and `Difference` separately. `Unspecified` makes no optional assertion; `ExactCancellativeAddition` asserts the exact-addition law, and `ExactRepresentedDifference` asserts represented difference under that law's premise. `AdditionLaw` and `DifferenceLaw` are sealed library traits; callers choose the provided law types rather than implementing new ones. A carrier may declare exact addition and leave difference unspecified, or make neither declaration. A difference declaration alone does not qualify a stored replacement. Unchanged enclosing structural aggregates may retain their current value under exact addition alone; new aggregates and changed parts require checked current-child folds. Observation plateaus use checked replacement from captured old and current contributions when both laws are declared and all required arithmetic succeeds; otherwise each affected key is freshly folded from its current basis. A successful replacement establishes the mathematical current aggregate even if a different fold order has an unrepresentable intermediate. A required fallback fold can itself refuse and cannot publish a partial aggregate. Numerical consistency policy owns comparison and certificates, not this arithmetic selection.

| Custom carrier | `Consistency` | `Addition` | `Difference` | Present property bounds |
|---|---|---|---|---|
| General rounded carrier | `Opaque` | `Unspecified` | `Unspecified` | Neither exact property |
| Exact addition only | `Opaque` | `ExactCancellativeAddition` | `Unspecified` | `ExactRealisedAddition` only |
| Exact represented arithmetic | `Opaque` | `ExactCancellativeAddition` | `ExactRepresentedDifference` | Both derived exact properties |

These are independent declarations: choosing `Opaque` does not prevent an exact arithmetic law, and choosing `Exact` as a consistency policy does not supply one. A custom type must justify the full mathematical law it declares, including behavior at its finite boundary.

`ConsistencyPolicy<V>` is sealed and has no public methods. `Exact`,
`IeeeF32`, `IeeeF64` and `Opaque` are its library selections.
`ValueDomain` is `NonNegative` or `Signed`. `SignedF32(pub f32)` and
`SignedF64(pub f64)` are transparent value carriers; signed graphs do
not acquire the Standard nonnegative governance guarantees.

The checker returns `InvariantReport { violations: Vec<String>,
assessments: Vec<ConsistencyFinding> }`. Each finding has a predicate
`site`, arithmetic `context` and `ConsistencyOutcome`: `Equal`,
`WithinBound`, `Mismatch` or `Indeterminate(String)`. The enum is non-exhaustive, so external matches require a wildcard arm. An unavailable intermediate in an independent reference fold yields an `Indeterminate` finding with its site and arithmetic reason, without adding a violation solely for that failure; it is not a successful certificate. A completed wrong-total comparison or structural or copy failure retains its failure assessment. C11 replays the ledger basis fold; C12 replays checked embedding and subtraction in the selected overlap carrier. Unavailable or undefined carrier reference arithmetic is indeterminate; a completed assessable mismatch is a violation. Callers must inspect both fields. The
signature is:

```rust
pub fn check_all_invariants<C: Coordinate, V: Accumulator + Inspectable, const N: u32>(
    graph: &GvGraph<C, V, N>,
) -> InvariantReport;
```

`assert_invariants` still returns unit and panics on established
violations; it prints indeterminate assessments without treating them
as failures. Count evidence assumes a completed graph mutation;
same-thread callback mutations use separate count frames. After a caught
committed mutation panic, partial writes are not rolled back. The owning API moves storage into degraded ownership before its first commit write under every policy. A pre-write refusal preserves ready ownership; a post-write failure retains degraded storage and returns `OwnerMutationError::Interrupted`. An actual unwind returns no result and follows the same ownership boundary. Infallible graph reads, including extraction and layer iteration, require a ready borrow. Retained count data cannot certify a non-ready checker snapshot; the snapshot omits count availability while a commit is armed. A degraded owner exposes neither graph reads nor a restoration operation in 2.0.

A nonnegative repair drain without a stopping theorem refuses at its defensive iteration ceiling with `graph repair refused: incomplete nonnegative repair`; a broken post-contraction parent link refuses with `graph repair refused: structural failure: no grandparent after g-contraction`. The owning caller returns the corresponding typed failure, classified by whether the scope has been armed. A refusal after arming keeps the graph interrupted and its candidate pending. Under exact nonnegative or finite nonnegative IEEE stopping premises, the ceiling is diagnostic and repair continues; signed drains may stop at the ceiling with pending work as a diagnostic, without claiming nonnegative governance. An admitted infinite leaf does not gain the finite stopping theorem. Required structural G and V folds refuse an unavailable intermediate explicitly. Absorption also checks its receiving deposit before writing and returns `RepairFailure::Arithmetic("absorption deposit is not representable")` on an unavailable result; the owner remains ready if no outer operation has committed its first write. An unavailable required G refold after the transfer leaves an armed graph interrupted. A custom exact-law carrier with representation gaps must provide a truthful checked addition; required repair folds and the absorption deposit do not use a wrapping or saturating `add` to bypass that check. Observation stores the value returned by `Observation::accumulate`, which for a same-type observation uses `add`; the prospective whole total is checked separately.

An addressability or arena-capacity refusal reaches the owner as `RepairFailure::Allocation`, distinct from a budget-declined creation. Public mutation paths arm before allocating, so a refused allocation returns an interrupted owning failure with any earlier writes retained. The internal panic adapter uses `graph allocation refused: <reason>`.

A required current G refold checks each child-before-own addition, including the zero operands of absent children, before publishing that node's value and evidence. A required V fold checks current children before publishing the structural node's sum and child cache; newly assembled nodes are initialized before publication. An unavailable required G fold reaches the owning caller as `RepairFailure::Arithmetic`: `Refused` before the first write or `Interrupted` afterward. An unavailable required V or plateau fold instead panics with its declared `graph repair refused: …` payload and returns no result. Earlier armed writes remain in degraded storage. Prospective whole-total validation does not certify every later performed intermediate.

NaN own values and nonnegative-domain copy corruption are violations;
matching NaN stored aggregates arising from admitted mixed-sign infinite
arithmetic in a signed graph remain indeterminate. A NaN versus finite
aggregate copy is a mismatch.

For IEEE values the graph keeps per-derived-value error radii and the
checked operation count with its history flags. The radius encloses the
exact combination of currently represented leaves, not the original
observation stream. Count evidence remains an independent companion;
its premise may fail or its count may exhaust while a fresh radius still
supports an assessment. Derived G/V values use private paired storage;
cached child values and radii occupy private parallel arrays. Plateau
value and evidence updates use one owner, while the public plateau and
image shapes remain scalar-valued. `WithinBound` means the compared
intervals overlap under applicable evidence, not exact scalar equality. Missing,
unsupported or nonfinite evidence yields `Indeterminate`, never a
numerical success. Signed cancellation can make an otherwise finite
bound too broad to certify a useful relation. Exact policies retain
native checked equality; `Opaque` does not certify sums. Radii and
evidence storage are internal capabilities: no public bound reader,
constructor or image extension exposes them. `Debug` and finding text
may show evidence for diagnosis but are unstable and must not be parsed.

Additional operation capabilities are gated behind independent sub-traits
(ADR-M-009 Addendum 3, ADR-M-033). Built-in unsigned integers and primitive floats implement all four operation sub-traits; the signed float wrappers omit `Weighable`. Optional arithmetic properties are separate assertions. The addition and difference traits are derived from declarations, while `NonnegativeOrder` and `BoundedShare` remain direct implementations. Numerical policy never implies an arithmetic law.

#### `Attenuatable`

Multiplicative decay — required by `decay()` / `TemporalDecay`.

```rust
pub trait Attenuatable: Accumulator {
    fn attenuate(self, factor: f64) -> Self;
}
```

#### `Weighable`

Weight projection to `f64` — required by `sample()` /
`WeightedSampler`, PEWEI `Transition::snr()`, and sampling
internals. For values admitted by the carrier's declared graph domain,
the result is nonnegative and non-NaN. Primitive `f32` and `f64` satisfy
this on their nonnegative graph domain; calls on negative values or NaNs
carry no sampling guarantee. The signed wrappers do not implement this
capability. Their accumulation, queries, extraction and transition width
remain available; signed `Transition::snr()` does not.

```rust
pub trait Weighable: Accumulator {
    fn weight(self) -> f64;
}
```

#### `Proratable`

Fractional subdivision — required by `range_sum()`,
`contour_range()`, `contour_range_energy()`, and
`Pewei::reconstruct()`.

```rust
pub trait Proratable: Accumulator {
    fn prorate(self, portion: u64, total: u64) -> Self;
    fn checked_partition_half(self) -> Option<(Self, Self)>; // provided
    fn scale_by(self, ratio: f64) -> Self;
}
```

`checked_partition_half` returns geometric left and right parts. Its provided form computes `left = prorate(1, 2)` and obtains `right` by checked subtraction. Built-in unsigned values therefore preserve odd units on the right; floats and signed float wrappers return two copies of their existing rounded half. Exact custom overrides return a pair whose realised sum equals the input, with nonnegative parts in a nonnegative domain. Rounded overrides document their subdivision. `None` means the selected operation cannot represent both parts, without ruling out another mathematical partition. No optional arithmetic declaration or consistency policy selects this operation; user arithmetic panics are not caught.

#### Overlap providers

`ExactOverlapCarrier<V>` and `RoundedOverlapCarrier<V>` are public query-local capabilities. They supply a carrier, zero, embedding, checked addition and checked subtraction without a graph-wide association on `Accumulator`. The exact provider requires declared exact realised ledger addition and a carrier sufficient for every admitted plateau and cross-plateau energy. `I128Overlap` serves unsigned ledgers through `u64`; `F64Overlap` serves `f32`, `f64`, `SignedF32` and `SignedF64`. A built-in `u128` ledger can use a sufficiently wide provider implemented on a local type. Provider-enabled contour calls return overlap fields in that carrier; carrier-free calls return `()` in those fields.

#### `Inspectable`

Diagnostic `f64` projection — required by `observe()`, `extract()`,
`layers()`, `GraphOwner::maintain()`, `contour_range()`,
`contour_range_energy()`, and invariant diagnostics. Semantically
distinct from `Weighable::weight` — this is for human-readable output
and value synthesis, not correctness-critical sampling weights or
consistency comparison.

```rust
pub trait Inspectable: Accumulator {
    fn to_f64_approx(self) -> f64;
    fn from_f64(v: f64) -> Self;
}
```

#### `NonnegativeOrder`

An optional assertion that the mathematical domain has a total, addition-compatible order satisfying P0, P2, P4 and P5, every admitted represented value is nonnegative, and realised comparison agrees with that order. The represented set need not be closed under addition. Unsigned built-ins implement it; numerical consistency policy alone does not establish it.

```rust
pub trait NonnegativeOrder: Accumulator {}
```

#### `ExactDifference`

Under exact realised addition, `b.checked_sub(a)` returns the unique represented `d` satisfying `a + d = b`, or `None` when no represented solution exists. This property does not add a method or change the `Accumulator` operation. It is derived from `Accumulator::Difference = ExactRepresentedDifference`; a manual implementation is not accepted. The exact-addition premise is separately declared for a replacement operation.

```rust
pub trait ExactDifference: Accumulator<Difference = ExactRepresentedDifference> {}
```

#### `ExactRealisedAddition`

The mathematical operation is associative, commutative and cancellative, and `zero()` is its identity even outside the represented set. Realised addition gives the exact mathematical result when representable; checked addition reports other results as unavailable rather than rounding, saturating or wrapping. Regrouped finite folds agree when their required intermediates fit. This property does not assert represented closure, sign, order, a represented difference, exact sharing or current stored aggregates; a fallback fold can still fail. A successful checked replacement requires the separately declared represented-difference law and does not prove that every refold order executes. It is derived from `Accumulator::Addition = ExactCancellativeAddition` and cannot be implemented by hand.

```rust
pub trait ExactRealisedAddition: Accumulator<Addition = ExactCancellativeAddition> {}
```

#### `BoundedShare`

For finite nonnegative `x`, `0 <= portion <= total` and `total > 0`, `x.prorate(portion, total)` stays between zero and `x`; so does `x.scale_by(ratio)` for a ratio in `[0, 1]`. This property assumes `NonnegativeOrder` and does not change `Proratable`.

```rust
pub trait BoundedShare: Proratable + NonnegativeOrder {}
```

#### `Observation<V>`

```rust
pub trait Observation<V: Accumulator>: Copy + Debug + Send + Sync {
    const ROUNDING_STAGES: Option<u32> = None;
    fn accumulate(current: V, delta: Self) -> V;
}
```

Blanket impl: every `V: Accumulator` is `Observation<V>` (same-type,
via `Accumulator::add`). Cross-type impls provided for `f32`/`f64` →
integer types.
Those built-in cross-type implementations panic on a NaN observation
before casting it. A negative float delta can lower an unsigned count;
results outside the unsigned range saturate at zero or the type's maximum.
Conversion can round counts above
2^53 for `f64` or 2^24 for `f32`, including when the delta is zero.

The former `represented_float_increment` hook is removed. Plateau maintenance uses actual stored contributions; rounded or otherwise unqualified observations fold the current basis, so an additive-bridge marker no longer authorizes an incremental radius translation.

For IEEE targets, a declared stage count must cover every additive
rounding and narrowing stage. Under-declaring it can yield a false
within-bound assessment. Unknown work withdraws the count-history
certificate for plateau sums; a current-basis refold may independently
provide a valid radius without restoring that count history.
For a binary floating target with declared stages, `accumulate` must also
accept an accumulation from zero for every accepted delta; the graph uses
it to classify the delta's sign and finiteness.

`observe()` refuses a negative or unordered prospective own value in
a nonnegative graph before any write, in every build profile. It also
checks the prospective whole G total in production fold order and
refuses an unrepresentable result before the first write, even if the
receiving own value fits. V entries copy the same represented own
values; there is no separate V importance carrier to validate. Ordered
infinity is admitted, but infinity-dependent sum assessments are
indeterminate. Infinite decay of mixed-sign signed own values can
produce NaN stored sums; a copy check involving such a sum is likewise
indeterminate, not an established violation. A signed graph admits
negative own values and retains negative reconstructed residuals.
The separate fallible reconstruction
path for nonnegative rounded spans will refuse uncertified negative
outputs and silently clamp only certified rounding noise.

#### `ScalableObservation<V>`

```rust
pub trait ScalableObservation<V: Accumulator>: Observation<V> {
    fn scale(current: V, factor: Self) -> V;
}
```

Sub-trait of `Observation<V>` for observation types that can
multiplicatively scale an accumulator. Not used by the core engine —
`decay()` uses `Attenuatable::attenuate` directly (ADR-M-024).
Cross-type impls (`f64` → uint, `f32` → uint, `f64` → `f32`) provide
working `scale` methods. Same-type observations do not implement
`ScalableObservation` — use `Attenuatable::attenuate` instead.

#### `Rng`

```rust
pub trait Rng {
    fn next_f64(&mut self) -> f64;  // uniform in [0, 1)
}
```

Crate-local minimal RNG trait. When the `rand` feature is enabled, a
blanket impl covers all `rand_core::Rng` types.

### 5.4 Instruments

The read and mutation instruments are separate capabilities (ADR-M-009 and
ADR-M-047). `SpatialRead` and `WeightedSampler` are implemented on an
immutable ready `GvGraph` borrow. `SpatialWrite` and `TemporalDecay` are
implemented on `GraphOwner`; neither mutation trait inherits `SpatialRead`.
Their methods return `Result<_, OwnerMutationError>`, so a caller retains the
owner and checks the ready or degraded state after a failure.

```rust,ignore
pub trait SpatialRead {
    type Coord: Coordinate;
    type Accum: Accumulator;
    fn plateaus(&self) -> Cow<'_, BTreeMap<BasisEdge<Self::Coord>, Plateau<Self::Coord, Self::Accum>>>;
    fn get(&self, coord: Self::Coord) -> Cell<Self::Coord, Self::Accum>;
}

pub trait SpatialWrite {
    type Coord: Coordinate;
    type Accum: Accumulator;
    fn observe<O: Observation<Self::Accum>>(
        &mut self, coord: Self::Coord, delta: O,
    ) -> Result<(), OwnerMutationError>;
}

pub trait TemporalDecay {
    type Accum: Accumulator + Attenuatable;
    fn decay(&mut self, root: GNodeId, attenuation: f64, q: f64)
        -> Result<(), OwnerMutationError>;
}

pub trait WeightedSampler: SpatialRead {
    fn sample(&self, rng: &mut impl Rng) -> Option<Cell<Self::Coord, Self::Accum>>;
}
```

The signatures above summarize the source traits; the generic `SpatialWrite`
and `WeightedSampler` methods are not object-safe. Decay is a separate trait
because it requires `Attenuatable`. The owning methods also provide fallible
ordered bulk insertion, maintenance, and checked limit changes.

### 5.5 Trait implementations and bounds

| Type | Trait | Value bound | Purpose |
| --- | --- | --- | --- |
| `GvGraph<C, V, N>` | `SpatialRead` | `Accumulator + Inspectable` | Immutable point and plateau reads |
| `GvGraph<C, V, N>` | `WeightedSampler` | `Accumulator + Inspectable + Weighable` | Immutable weighted sample |
| `GraphOwner<C, V, N>` | `SpatialWrite` | `Accumulator + Inspectable` | Fallible observation |
| `GraphOwner<C, V, N>` | `TemporalDecay` | `Accumulator + Attenuatable + Inspectable` | Fallible decay with attenuation and selectivity |

Inherent `GvGraph::get` needs only `Accumulator`, and inherent sampling
needs `Accumulator + Weighable`; the read trait implementations require
`Inspectable` because their grouped methods include plateau diagnostics.
Callers needing only a narrower read bound may use the inherent method on a
ready immutable borrow. Mutation is never available through that borrow.

#### Ordered bulk observation

`GraphOwner::extend_observations()` consumes an iterator of `(coord, delta)` pairs in order. Each inner observation completes repair and current-target maintenance before the next item is read. The first commit arms one outer interruption boundary; later refusals, iterator failures and destructor panics retain degraded storage after any committed prefix. A refusal before the first write leaves ready storage intact. The iterator is destroyed before readiness is published. There is no `Extend` implementation or public `from_observations` constructor.

Each observation can change routing and terminal candidates, so bulk insertion charges the actual work of each inner operation (§IDEA M-8.3).

**Ordering matters.** The sequence determines when thresholds are crossed,
which nodes split, which rebalances run and which terminal candidates are
removed (see §IDEA M-12.4). The structure and, for rounded or undeclared
arithmetic, stored aggregate centers can differ between permutations. No
permutation-invariant result or identical plateau layout is promised.

**Not implemented:**

- `FromIterator` — construction requires checked configuration.
- `IntoIterator` — iterate via `plateaus()` instead.
- `Default` on `GvGraph` — construction requires checked configuration.

---

## 6. Surface 3 — Emulsion

`pub(crate)` **internal machinery**. Users never see or depend on
these. Listed here for completeness — not part of the public API.

| Module          | Contents                                                                               |
| --------------- | -------------------------------------------------------------------------------------- |
| `arena`         | `Arena<T>` — typed slab allocator                                                      |
| `gnode`         | `GNode<C, V>` — spatial node with all fields                                           |
| `vnode`         | `VNode<V>`, `VKind<V>`, `PackedChildren<V>`                                            |
| `gtree`         | G-Tree routing, propagation, recomputation                                             |
| `vtree`         | V-Tree insert, remove, depth, propagation                                              |
| `rebalance`     | Violation detection, promote, contract, resolve                                        |
| `split`         | `attempt_split` — subdivision logic                                                    |
| `evict`         | `evict_tip`, current-terminal removal                                                     |
| `observe`       | `observe()` hot-path implementation                                                    |
| `decay` | `decay()` implementation |
| `diagnostic`    | Consolidated audit functions (ADR-M-028)                                               |
| `graph_budget`  | Checked limit publication and current-terminal maintenance (ADR-M-030)                |
| `graph_extract` | PEWEI extraction, layer iteration (ADR-M-030)                                          |
| `graph_plateau` | Plateau mirror maintenance                                                             |
| `graph_query`   | Sampling, point query, range sum, contour range decomposition (ADR-M-030, ADR-M-037)   |
| `graph_traits`  | `SpatialRead` / `SpatialWrite` / `TemporalDecay` / `WeightedSampler` impls (ADR-M-030) |

Two modules are **`pub`** + `#[doc(hidden)]` as testing affordances
(ADR-M-032) but are not part of the stable public API:

| Module       | Contents                                               |
| ------------ | ------------------------------------------------------ |
| `invariants` | `assert_invariants`, `dump_gtree`, diagnostic fns      |
| `testing`    | Config presets, plan runner, fluent builder, RNG stubs |

---

## 7. Cross-cutting concerns

### 7.1 Error handling

Checked construction returns `ConfigError` for invalid configuration.
`ConfigError`, `CapacitySource`, `LimitSource` and `BindingSource` are
non-exhaustive public enums: external matches must handle future variants.
`ReadyLimitSnapshot` is a non-exhaustive public report: external callers may
read its fields and match it with a pattern ending in `..`, but cannot
construct it by literal.
`LimitChangeReport` and `MutationDiagnostics` are likewise non-exhaustive:
external callers may read their fields or match them with a pattern ending
in `..`, but cannot construct either by literal. `LimitChangeReport` has no
`Default` implementation, so external callers cannot create one without a
value returned by the library. `MutationDiagnostics::default()` remains available; callers
may assign its public fields afterward.
Owning mutation returns `OwnerMutationError`: a refusal before the first
write keeps ready ownership, while a failure after arming retains degraded
storage. A true panic or unwind returns no result and likewise cannot
restore ready ownership after arming. Some required V and plateau folds
panic with declared payloads in every profile. Read queries use their
documented `Option`, `Result` or panic contract; for example, `sample`
returns `None` when total intensity is zero. Out-of-domain point queries
retain their documented clamping behavior.

### 7.2 Thread safety

`GvGraph` is `Send + Sync` — the sole interior-mutable field is
`VNode::cached_depth: AtomicU32` (ADR-M-029), which is `pub(crate)`
and not exposed through any public API; no `unsafe`.
Concurrent writes require external `RwLock` or `Mutex`.

### 7.3 Feature gates

| Feature                    | Default | Effect                                                                                                                            |
| -------------------------- | ------- | --------------------------------------------------------------------------------------------------------------------------------- |
| `dynamic-contour-tracking` | yes     | Live plateau mirror; `plateaus()` borrows in O(1) when its reference check is inactive.                                            |
| `serde`                    | no      | `Serialize`/`Deserialize` for spatial, detached and contour snapshots, `Endpoint`, `Extent`, `SignedF32`/`SignedF64`, `GState` and handles when their type parameters support Serde; owner readouts are excluded. Handles serialize their opaque index. |
| `rand`                     | yes     | Blanket `Rng` impl for all `rand_core::Rng` types.                                                                                |

> **`rand` is default-on — rationale.**
>
> Most crates that interoperate with `rand` gate the integration behind
> a feature. The reason it is nonetheless default-on here is narrower
> and arguably stronger:
>
> 1. **Sampling is a first-class operation, not an add-on.**
>    `WeightedSampler::sample()` is one of the four instrument traits
>    (alongside `SpatialRead`, `SpatialWrite`, `TemporalDecay`). The
>    V-Tree exists precisely to maintain O(log n) proportional
>    sampling weights. A `GvGraph` without `sample()` is a spatial
>    index that throws away the structure that makes it interesting.
>    Gating the _ability to call_ `sample()` behind a feature would be
>    misleading — the method is always present; the feature only
>    controls whether `rand` ecosystem types satisfy its `Rng`
>    argument _automatically_.
> 2. **The alternative is worse ergonomics, not a smaller API.**
>    Without `rand`, callers must write a manual `impl Rng` wrapper
>    around their `rand::rngs::StdRng` (or whatever they use). The
>    crate's own integration tests do exactly this — three hand-rolled
>    stubs in `tests/support/` — because integration tests cannot rely
>    on default features. That boilerplate is acceptable in a test
>    harness; it is a paper-cut for application code that just wants
>    `g.sample(&mut rand::rng())` to work.
> 3. **The dependency is featherweight.** `rand_core` 0.10 is
>    `#![no_std]`-compatible, has zero transitive dependencies, no
>    proc macros, and compiles in under a second. It is already in
>    the dependency graph of virtually every Rust project that does
>    anything stochastic. The marginal cost of pulling it in is
>    effectively zero.
>
> The case _against_ default-on is real but thin: a hypothetical
> embedded consumer who needs `observe` + `get` + `plateaus` but not
> `sample`, and who cannot tolerate even `rand_core` in the dependency
> tree. That consumer already needs `default-features = false` to
> drop `dynamic-contour-tracking`; `rand` comes off for free in the
> same gesture.

> **`serde` is opt-in — rationale.**
>
> This follows the ecosystem convention (serde itself recommends
> opt-in to avoid pulling `syn`/`proc-macro2` for users who don't
> need serialization).
>
> Consumers who need serialisation (e.g. `torrust-index`) enable the
> feature explicitly: `features = ["serde"]`. This keeps the default
> dependency footprint minimal while supporting `Serialize`/`Deserialize`
> for spatial, detached and contour snapshots, `Endpoint`, `Extent`,
> `SignedF32`/`SignedF64`, `GState` and handles when their type parameters
> support Serde. Owner readouts are excluded.

### 7.4 Test organisation

| Location                                | Access level    | Purpose                                                   |
| --------------------------------------- | --------------- | --------------------------------------------------------- |
| `#[cfg(test)] mod tests` inline         | Private fields  | Small, focused unit tests per module                      |
| `src/tests/` (`#[cfg(test)]` in lib.rs) | `pub(crate)`    | Cross-module crate-internal tests (arena/vtree/rebalance) |
| `tests/` (external integration tests)   | Public API only | Tests exercising the documented surface                   |
