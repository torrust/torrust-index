# Mudlark — Public API Reference

**Current surface and selected target.** The signatures and compiling examples below describe the current code. A common first-commit guard refuses later mutation after an interrupted commit under every value policy. Observation and decay check prospective whole totals before their first writes. Required G/V mutation folds use checked arithmetic; structural regrouping retains an enclosing sum only under declared exact addition, while observation plateaus use two-law replacement or fresh current-basis folds. Query-local contour providers now supply a distinct overlap carrier for plateau and cross energy. ADR-M-045 through ADR-M-050 also select checked configuration and limits, an independently controlled creation depth, complete value-ordered budget maintenance, an owning ready/degraded mutation surface, and a degraded-only archive. The restricted `GraphOwner` and `DegradedGraph` types and consuming `GvGraph::degrade` operation are available; the other target APIs are not callable until implemented.

A required G, V or plateau fold in the current mutable surface can panic in every build profile after the mutation is armed when an intermediate cannot be represented. This applies to observation, decay and eviction maintenance; earlier writes, if any, remain, and the graph is interrupted. Without live contour tracking, an on-demand `plateaus()` rebuild can panic on the same arithmetic refusal without mutating the graph.

The target removes public `Config` struct literals and its `budget`, `depth_evict`, `alpha_relax` and `bounded_eviction` fields; removes `GvGraph::check_evictions`, `depth_evict` and `depth_buffer`; and replaces direct mutable `GvGraph` mutation and mutation-trait calls with an owning handle that reports ready, refused or degraded outcomes. `depth_create` becomes an independent validated creation-policy input. Checked `SplitThreshold<V>`, `NodeBudget` and `PolicyLimit` values, runtime hard/policy-limit setters, effective-ceiling/source accessors and a consuming `degrade` operation are selected; `degrade` is now callable. Explicit hard-limit construction reports the requested and effective values and whether addressability clamped the request before installation. Ready graph reads remain ready-only; degraded state has persistence but no graph inspection or restoration API in 2.0.

`GraphOwner::new` consumes a graph and classifies an already interrupted legacy graph as degraded. `ready()` returns only an immutable ready borrow; `degraded()` returns a restricted degraded-object borrow; `into_inner()` consumes the owner and returns the actual `GraphOwnership::Ready` or `GraphOwnership::Degraded` variant. `GraphOwner::from_degraded` installs retained degraded storage. `GvGraph::degrade` consumes a graph without graph traversal, arithmetic or allocation and returns a `DegradedGraph` with a `Requested` or `Interrupted` cause. `DegradationCause` is non-exhaustive: external matches must include a wildcard arm so future causes remain possible. The cause tag does not inspect graph contents. No degraded graph read, clone, formatting or ready conversion is available. Legacy mutable graph methods remain until mutation moves to the owner; degraded persistence is still pending.

For the selected plain-node-count policy, a target of $N$ nodes requires $H\geq2N+1$ to reserve room for structural creation and unrestricted restoration outside maintenance. A policy input $Q$ alone derives $H=2Q+1$ and $L=Q$; removing an explicit hard input retains that derived ceiling while $Q$ remains. The readout distinguishes explicit and derived sources even when their numeric ceilings are equal. Runtime hard-limit installation requires a policy input and checks the prospective pair before publication. A lower policy target completes maintenance before the new tuple is published. A refusal before the first write leaves ready ownership; an interruption after commit begins yields degraded ownership, including a reported failure distinct from an unwind. These are selected behavior, not current callable signatures.

`NonnegativeOrder`, `ExactRealisedAddition`, `ExactDifference` and `BoundedShare` are available optional properties refining existing operations without changing their base contracts. Addition and difference properties are derived from required sealed law associations; unsigned built-ins declare both exact laws. Observation plateau replacement requires both exact arithmetic declarations; retaining unchanged enclosing structural sums requires exact addition alone. Other required structural folds use current children. The sealed consistency policy controls numerical evidence, and sampling depends on its weight capability separately. Query-local `ExactOverlapCarrier` and `RoundedOverlapCarrier` providers compute contour overlap fields in their carrier without changing ledger energy. Integer reconstruction now conserves represented mass for additive-consistent images with representable totals by assigning an odd remainder to the geometric right half. Validation checks both-visible total identity for declared exact addition; other carriers receive no exact-total certificate.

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
5. **No `Default` where it lies.** Neither `Config<V>` nor `GvGraph`
   implements `Default` — `split_threshold`, `depth_create`, and
   `depth_evict` are domain-dependent.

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
pub use pewei::{Layer, Pewei, Terminal, Transition};
pub use plateau::{BasisEdge, Plateau};
pub use view::{Cell, Node, Span};

// Shared boundary and error types.
pub use endpoint::Endpoint;
pub use extent::Extent;
pub use geometry_error::GeometryError;
pub use pewei::ReconstructionError;

// Surface 2 — Film (opaque operational types).
pub use graph::{Config, GvGraph, StructuralMutationCounts};
pub use degraded::{DegradationCause, DegradedGraph};
pub use graph_owner::{GraphOwner, GraphOwnership};
pub use traits::{Accumulator, AdditionLaw, Attenuatable, BoundedShare, Coordinate, DifferenceLaw,
                 ExactCancellativeAddition, ExactDifference, ExactRealisedAddition, ExactRepresentedDifference,
                 Inspectable, NonnegativeOrder, Unspecified,
                 ConsistencyPolicy, Exact, IeeeF32, IeeeF64, Opaque,
                 SignedF32, SignedF64, ValueDomain, Observation, Proratable, Rng, ScalableObservation,
                 SpatialRead, SpatialWrite, TemporalDecay, Weighable,
                 WeightedSampler};
pub use invariants::{ConsistencyFinding, ConsistencyOutcome, InvariantReport};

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
`is_terminal() -> bool`, `refinement() -> V` (`sum - own`), `width() -> Extent<C>`,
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

Full significance-ordered extraction. Self-contained: no references
back to the graph.

```rust
pub struct Pewei<C: Coordinate, V: Accumulator> {
    pub domain_start: C,
    pub domain_end: Endpoint<C>,
    pub domain_bits: u32,
    pub geometry_version: u32,
    pub layers: Vec<Layer<C, V>>,
    /// `None` = full extraction; `Some(k)` = depth-limited to BFS depth ≤ k.
    pub v_depth_limit: Option<u32>,
}
```

Methods: `layer_count() -> usize` ($O(1)$),
`node_count() -> usize` ($O(L)$ where $L$ = `layer_count()`),
`try_total_energy() -> Result<V, ReconstructionError>` and
`total_energy() -> V` ($O(n)$ where $n$ = `node_count()`), and
`validate() -> Result<(), GeometryError>` (checks the entire image).
For a depth-limited extraction (`v_depth_limit.is_some()`),
both total-energy methods fold only the visible layers. The fallible
method reports an unrepresentable performed addition; `total_energy()`
delegates to it and panics with `Pewei::total_energy(): unrepresentable detached addition` on refusal.

> **Design note — `total_energy()` is $O(n)$, not $O(1)$.**
> Most `Pewei` accessors are $O(1)$; `total_energy()` (and
> `node_count()`) walk every layer. Since `Pewei` is immutable after
> extraction, a cached `total_energy` field computed once during
> `extract()` — which already pays the $O(L + S)$ BFS cost and has
> the G-root `.sum` at hand — would make readback $O(1)$ for free.
>
> We deliberately leave the cache out for now:
>
> 1. **No hot caller.** `total_energy()` is used in assertions and
>    diagnostics, never in a tight loop. The actual hot path
>    (`reconstruct`) does its own internal traversal and never calls
>    `total_energy()`.
> 2. **Public fields.** `Pewei`'s fields are `pub` and the struct is
>    constructible by tests and by serde `Deserialize`. A cached
>    field must either be kept in sync (error-prone with public
>    construction) or hidden behind a constructor that recomputes it
>    — adding API surface for no current consumer.
> 3. **Derived equality.** The struct derives `PartialEq`, and `Eq` when its values support it. A
>    cached energy field would either participate in equality
>    (redundant — it's a function of `layers`) or require a manual
>    `PartialEq` impl to exclude it. Both are worse than the status
>    quo for a struct this simple.
> 4. **$n$ is small.** Bounded eviction (`budget`) caps node count at
>    the configured budget (often low hundreds). Even without a
>    budget, the G-Tree depth is ≤ $N$ (a const generic, typically
>    8–16), so node count is bounded by $2^N - 1$. The walk is
>    sequential, cache-friendly, and branch-free.
>
> If a future consumer needs repeated $O(1)$ energy queries — e.g. a
> normalisation pass that divides every span intensity by total energy
> — the right fix is to call `total_energy()` once, bind the result,
> and pass it through, not to complicate the struct.

Methods (require `V: Proratable`):
`try_reconstruct(max_layer: usize) -> Result<Vec<Span<C, V>>, ReconstructionError>`;
`reconstruct(max_layer: usize) -> Vec<Span<C, V>>` delegates and panics
on refusal. A scalar image has no arithmetic certificate, so a negative
nonnegative-domain rounded residual is refused. `GvGraph::try_reconstruct(max_layer)`
builds an internal bound snapshot and applies the same layer truncation.
Graph-backed reconstruction returns `GraphNeedsRevalidation` for an interrupted graph under every policy, before extraction or traversal. The compatibility name does not provide a recovery operation. Exact, opaque and signed graphs share this common interruption boundary. The selected owning surface instead retains degraded state without a graph-backed reconstruction method or 2.0 restoration transition.
It silently clamps a negative residual only within its certified bound
and refuses one beyond that bound; exact nonnegative values are never
clamped. Signed residuals remain computed, including negative values,
even without numerical evidence. Integer subdivision uses complementary
geometric halves; floating subdivision retains rounded halves and private
evidence. A failed selected partition reports `UnrepresentablePartition`.
Performed image totals, reconstruction additions and extraction child folds
use checked arithmetic. Floating arithmetic may round at each step.
Reconstruction partitions the domain; cost: $O(n \log n + K)$ where
$n$ = visible PEWEI nodes at layers $\leq$ `max_layer` and
$K$ = output span count). Validation independently checks subtraction of
each visible child from the post-baseline remainder, as well as both
children together. An unavailable step refuses the image through
`GeometryError`. For declared exact addition, validation also compares
checked baseline and child contributions with each both-visible stored
total; an unavailable fold refuses validation. Other carriers receive no
exact-total certificate. Validation does not certify arithmetic history.
A serde round trip preserves
the scalar fields but cannot recreate the graph's private certificate.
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
    pub refinement: V,   // folded current child contribution in a graph extraction
    pub depth: u32,      // G-Tree depth
    pub v_depth: u32,    // V-Tree depth at extraction time
}
```

Methods (require `V: Weighable`): `snr() -> Option<f64>`
(`refinement / baseline`, `None` when baseline is zero), `width() -> Extent<C>`.

> **`Transition.refinement` — stored vs. derived (§THEORY M-8.2).**
>
> In exact arithmetic, refinement is the child contribution $R=S-B$.
> The struct stores it as a field (DC-021-2 Option C). Graph extraction
> folds the current child sums for the scalar refinement. The image does
> not carry that fold's evidence. Rounded `total − baseline` can have
> different scalar bits.
>
> **`baseline` and `total` are authoritative.** The PEWEI reconstruction
> code (`descend`) reads only those two fields; it never touches
> `refinement`. The sole consumer of the stored `refinement` is
> `snr()`, which trusts the field without re-deriving. A caller-built
> field that does not represent its intended child contribution can
> therefore give an incorrect ratio without affecting reconstruction.
>
> **Consistency is a caller obligation.** The struct has all-`pub`
> fields and (with the `serde` feature) a derived `Deserialize` impl,
> so nothing prevents constructing an inconsistent value via struct
> literal or deserialisation. The library cannot infer the original child
> fold from `baseline` and `total` alone. The trade-off is justified by three
> facts:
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
> Compare the detached `NodeView::refinement()` method: its value holds
> only `own` and `sum`, so it still subtracts them. The rounded result
> can differ from a graph-extracted transition's child fold.
>
> **Practical guidance for downstream code.** If you construct
> `Transition` values by hand (tests, synthetic benchmarks, custom
> deserialisation), set `refinement` to the intended child contribution.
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

`GeometryError` is the opaque error from `Pewei::validate` and the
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
detached addition that cannot be represented. `NegativeExact`, `NegativeBeyondBound` and
`NegativeWithoutEvidence` distinguish the three nonnegative-domain
refusals; `InvalidEvidenceBinding` guards the private graph-backed image
against a mismatched snapshot. Match with a wildcard arm for future
variants. The enum implements `Debug`, `Clone`, `PartialEq`, `Eq`,
`Display` and `std::error::Error`. Its text is diagnostic.

---

## 5. Surface 2 — Film

The **opaque operational types** through which users expose, measure,
and attenuate the medium.

### 5.1 `Config<V>`

Film stock specification — fixed before loading.

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct Config<V: Accumulator> {
    pub split_threshold: V,       // θ — minimum intensity to split
    pub depth_create: u32,        // D_create — max V-depth for split
    pub depth_evict: u32,         // D_evict — min V-depth for eviction
    pub budget: Option<usize>,    // hard node-count ceiling
    pub alpha_relax: f64,         // α_relax — depth-gate hysteresis ∈ (0, 1)
    pub bounded_eviction: bool,   // stop early once under budget
}
```

The split threshold must compare strictly above neutral importance. Zero, negative and unordered thresholds are rejected at graph construction. Positive infinity is accepted and is never crossed by the threshold test. Accumulation and independent structural checks remain enabled. The current field still stores `V`; the checked `SplitThreshold<V>` representation remains a selected target.

`alpha_relax` controls the **hysteresis band** for dynamic depth-gate
adjustment (§IDEA M-7.4). When a `budget` is set, the system tightens
both gates in lockstep (lowering `D_evict` and `D_create` by 1)
whenever the node count exceeds the soft limit, but only _relaxes_ them
(raising both by 1) once the count drops below
`soft_limit × alpha_relax` and the prospective creation depth leaves
positive soft-limit headroom under the budget. The buffer
`D_evict − D_create` is invariant
(ADR-M-017). The gap between those two thresholds is a dead
zone where the depth gates hold steady, preventing oscillation. Values
near 0 make the system very reluctant to relax — once tightened it stays
coarse until the tree is nearly empty; values near 1 narrow the dead
zone so the system re-expands almost immediately after shedding nodes,
maximising detail retention at the cost of more frequent gate changes.
A typical default is 0.75.

`Config` records the **initial** depth gates. After construction,
dynamic adjustments modify the live values on `GvGraph` itself —
accessible via `depth_create()` and `depth_evict()` — while
`config().depth_create` and `config().depth_evict` retain their
construction-time values.

No `Default` impl. Validated at construction:

- `split_threshold` compares strictly above neutral importance.
- `depth_create < depth_evict` (current depth-gate constraint).
- `depth_create >= 1`.
- `alpha_relax ∈ (0.0, 1.0)`.
- When `budget` is `Some`: budget > max(3^(buffer+1), 2\*(D_create−1)).

### 5.2 `GvGraph<C, V, N>` — the negative

The live dual-tree index. Continuously exposed and regressing.

```rust
pub struct GvGraph<C: Coordinate, V: Accumulator, const N: u32> { /* opaque */ }
```

- `C` — coordinate type (`u8`..`u128`, `f32`, `f64`).
- `V` — accumulation / intensity type (`u8`..`u128`, `f32`, `f64`).
- `N` — domain bit-width. The domain is `[0, 2^N)`.

All fields are `pub(crate)`. The struct is opaque to external consumers.

**Method index** — grouped by category, with trait-bound and
asymptotic cost at a glance.

| Method                        | Bound         | Category           | Cost                                                           | One-liner                                                                                                        |
| ----------------------------- | ------------- | ------------------ | -------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| `new`                         | —             | Construction       | $O(1)$                                                         | Single root covering $[0, 2^N)$                                                                                  |
| `from_observations`           | `Insp`        | Construction       | $n \times$ observe                                             | `new` + `extend`                                                                                                 |
| `observe` | `Insp` | Spatial mutation | $O(d+h_V)+R_{\text{observe}}+M_{\text{observe}}$^[1]^ | Route → accumulate → split → rebalance |
| `decay` | `Att + Insp` | Temporal transform | $O(S+V+d_r)+C_{\text{scan}}+R+M$^[2]^ | Subband-adaptive scaling of G-subtree |
| `check_evictions` | `Insp` | Maintenance | Scan + eviction maintenance + actual repair^[3]^ | Evict eligible candidates |
| `get`                         | —             | Point query        | $O(d)$                                                         | Cell at coordinate                                                                                               |
| `plateaus`                    | `Insp`        | Projection         | $O(1)$ / $O(G)$^[4]^                                           | Bottom-contour `BTreeMap`                                                                                        |
| `range_sum`                   | `Pror`        | Projection         | $O(N)$                                                         | Pro-rated sum over arbitrary range                                                                               |
| `contour_range`               | `Pror + Insp` | Projection         | $O(N + P)$ plus plateau rebuild                                  | Basis decomposition and ledger fields; overlap is uncomputed                                      |
| `contour_range_with_exact` / `contour_range_with_rounded` | `Pror + Insp` | Projection | $O(N + P)$ plus plateau rebuild | Full result with query-selected carrier overlap values |
| `contour_range_energy`        | `Pror + Insp` | Projection         | $O(N + P)$ plus plateau rebuild                                  | Energy-only variant with uncomputed overlap                                            |
| `contour_range_energy_with_exact` / `contour_range_energy_with_rounded` | `Pror + Insp` | Projection | $O(N + P)$ plus plateau rebuild | Energy-only result with carrier overlap values |
| `select_plateaus`             | `Insp`        | Projection support | $O(\log P)$                                                    | Snap coordinates to lattice endpoints                                                                            |
| `sample`                      | `Weigh`       | Stochastic         | $\leq 1.44H + 1$ exp.                                          | Weighted random cell                                                                                             |
| `extract`                     | `Insp`        | Snapshot           | $O(\lvert V\rvert)$                                            | Full PEWEI                                                                                                       |
| `layers`                      | `Insp`        | Iteration          | $O(\lvert V\rvert)$ total                                      | Lazy BFS yielding `(layer, Node)`                                                                                |
| `gnode_info`                  | —             | Introspection      | $O(1)$                                                         | `Node` snapshot by handle                                                                                        |
| `is_ancestor_of`              | —             | Introspection      | $O(1)$                                                         | Proper ancestor test (interval containment)                                                                      |
| `gnode_children`^[5]^         | —             | Introspection      | $O(1)$                                                         | Current child handles                                                                                            |
| `build_plateaus`^[5]^         | `Insp`        | Diagnostic         | $O(G + B\log B)$                                               | Full plateau rebuild via DFS                                                                                     |
| `debug_plateau_basis`^[5][7]^ | `Insp`        | Diagnostic         | $O(B)$                                                         | Per-plateau basis bookkeeping                                                                                    |
| Accessors (13)                | —             | Accessor           | $O(1)$ / $O(G_{\max})$^[8]^                                    | `node_count`, `terminal_count`, `semi_internal_count`, `structural_mutation_counts`, `budget`, `total_sum`, `config`, `g_root`, depth gates, `headroom`, `soft_limit` |

1. Observation includes its own actual repair cost R_observe and plateau maintenance M_observe in addition to routing and propagation. Budget-triggered scanning, eviction maintenance and its trailing repair add separate costs (§IDEA M-12.6 and ADR-M-044). No height-only amortised bound for either complete drain is implied; the proportional-traffic estimate in §IDEA M-18.8 requires an additional cost premise.
2. For decay, S is the targeted G-subtree size, V the global V size, d_r the target depth, C_scan the applicable full governance scan, R actual repair work and M plateau maintenance. Uniform floating scaling need not preserve key order. All non-no-op paths refold, scan and drain; §THEORY M-A.8.6 supplies the selected finite IEEE costs and premises.
3. Charge candidate scanning, eviction maintenance and actual trailing repair separately (§IDEA M-12.6 and ADR-M-044). Initial violation count or height alone does not bound all generated work. The finite event bound in §THEORY M-A.7 has static-policy premises and is not an API work guarantee; its height-form estimates remain conditional.
4. $O(1)$ with `dynamic-contour-tracking` (default); $O(G + B\log B)$ rebuild without.
5. `#[doc(hidden)]` — available but not part of the stable surface.
6. Requires `dynamic-contour-tracking` feature (enabled by default).
7. **Bound abbreviations:** `Insp` = `Inspectable`, `Att` = `Attenuatable`, `Pror` = `Proratable`, `Weigh` = `Weighable`. All methods additionally require the struct-level `V: Accumulator` bound.
8. $O(G_{\max})$ applies to `semi_internal_count` alone: it scans the G-node arena instead of reading a maintained counter, because the transitions that create and destroy a semi-internal node are spread across splitting, eviction and legacy promotion. The scan visits every physical slot and filters on occupancy. Reusable slots remain on a free list; retired public-handle slots remain physical and may make $G_{\max}$ exceed the high-water mark of live G-nodes over an exhausting lifetime. The current `budget` field alone does not establish an every-instant hard ceiling, and a live-node ceiling alone cannot bound cumulative retirement. Every other accessor is a field or counter read in $O(1)$.

#### Construction

```rust
pub fn new(config: Config<V>) -> Self;
```

Requires only `V: Accumulator`. Initialises both trees with a single
shared G-node covering `[0, 2^N)`. Panics (compile-time) if
`N > C::BITS`, or at runtime if config validation fails.

Available when `V: Inspectable`:

```rust
pub fn from_observations<O, I>(config: Config<V>, iter: I) -> Self
where
    O: Observation<V>,
    I: IntoIterator<Item = (C, O)>;
```

`from_observations` is `new` + `extend` — replaces `FromIterator`
(which would require a fictitious `Config::default()`).
Because each element runs the full `observe()` pipeline, the
iteration order of the `IntoIterator` matters structurally — see
[`Extend<(C, O)>` semantics](#extendc-o-semantics) for the full
discussion.

Cost: $n \times$ `observe` cost (see below).

#### Observation (mutation)

Available when `V: Inspectable`.

```rust
pub fn observe<O: Observation<V>>(&mut self, coord: C, delta: O);
```

Pipeline: route → accumulate → propagate → violation check → split →
rebalance → depth control → budget-guarded eviction.

Cost: routing, accumulation and propagation contribute $O(d_{\text{geo}}+h_V)$; add the observation's actual repair-drain work $R_{\text{observe}}$ and plateau maintenance $M_{\text{observe}}$. Rebalance has no established $O(h_V)$ bound per observation. Observation plateau maintenance uses checked replacement of captured contributions when both exact arithmetic laws are declared; a refused check or any other declaration refolds each affected key's current basis, which can add work linear in the affected basis population. The selected IEEE protocol adds the refold, dependency and comparison costs in §THEORY M-A.8.6. Budget-guarded eviction, when triggered, separately adds scanning, eviction maintenance and its trailing drain; measured amortised behavior (§PERF M-3, §PERF M-7.1) is not a general height-only bound.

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
With `dynamic-contour-tracking` (default): `Cow::Borrowed` — $O(1)$.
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
clamped. Empty ranges return `V::zero()`. NaN bounds panic. A required
partial-range addition that is unavailable panics in every profile with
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
pub fn select_plateaus(&self, lo: C, hi: C) -> Option<(BasisEdge<C>, BasisEdge<C>)>;
```

Given arbitrary dyadic coordinates `[lo, hi)`, snaps outward to the
nearest lattice-aligned endpoints that span all overlapping plateaus
(§CR.12). The returned pair is valid for `contour_range()` and
`contour_range_energy()`.

Returns `None` if the plateau map is empty, `lo >= hi`, or no plateau
overlaps `[lo, hi)`.

Cost: $O(\log P)$ — two `BTreeMap` lookups.

#### Proportional sampling

Available when `V: Weighable`.

```rust
pub fn sample(&self, rng: &mut impl Rng) -> Option<Cell<C, V>>;
```

Weighted random walk from the V-Tree root. Returns `None` if total
intensity is zero.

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

Expected cost: $\leq 1.44\thinspace H + O(1)$ node visits, where $H$ is the
Shannon entropy of the weight distribution. See §THEORY M-4.3 for
the tight bound and §IDEA M-18.1 for the Fibonacci overhead analysis.

#### PEWEI extraction

Available when `V: Inspectable`.

```rust
pub fn extract(&self) -> Pewei<C, V>;
pub fn extract_to(&self, max_v_depth: u32) -> Pewei<C, V>;
```

BFS walk of the V-Tree producing a significance-ordered, layered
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

#### Temporal decay

Available when `V: Attenuatable + Inspectable`.

```rust
pub fn decay(&mut self, root: GNodeId, attenuation: f64, q: f64);
```

Subband-adaptive temporal decay. `root` specifies the G-subtree
(use `g_root()` for the entire tree).

- `attenuation` — base factor in `[0, ∞]`. Values in `(0, 1)` cause
  exponential decay, `1.0` is a no-op, values above `1.0` amplify,
  `0.0` is annihilation (§THEORY M-7.3), `∞` is infinite
  amplification (mirror of annihilation).
- `q` — selectivity in `[0, 1]`:
  - $q = 0$: uniform — all subbands decay at the same rate.
  - $q > 0$: selective — coarse persists, fine fades faster.
  - $q = 1$: maximum selectivity.

Per-depth factor (for $\text{att} > 0$):

$$\ln\lambda(d) = \ln(\text{att}) \cdot (1 + q \cdot (2d_\text{local}/D - 1))$$

**Annihilation** ($\text{att} = 0$): the per-depth factor is
$0^{\text{exponent}}$, using the convention $0^0 = 1$. At $q < 1$
every exponent is positive, so the entire subtree is zeroed. At
$q = 1$ the subtree root's exponent is $1 - q = 0$, giving
$0^0 = 1$ — the root is preserved while all descendants are zeroed.
This is the _detail flush_ (§THEORY M-7.3): the coarsest codeword
survives; all refinement must be re-earned.

**Infinite amplification** ($\text{att} = \infty$): the per-depth
factor is $\infty^{\text{exponent}}$, using the convention
$\infty^0 = 1$. Mirror of annihilation: at $q < 1$ every exponent is
positive, so the entire subtree receives $\infty$. At $q = 1$ the
subtree root's exponent is $1 - q = 0$, giving $\infty^0 = 1$ — the
root is preserved while all descendants receive $\infty$. The actual
effect on accumulator values is determined by the `V: Attenuatable`
implementation (e.g. built-in integers saturate via `as` cast).

Panics if `root` is not live (freed by eviction), `attenuation` is
negative or NaN, `q` outside `[0, 1]` or NaN, or the prospective whole
G total is not representable. Each affected own value is evaluated
once; its subtree total and the unchanged ancestors are checked before
the first write. Does not trigger eviction. Invariants (G-I1, V-I1,
V-I3) are restored via trailing rebalance.

> **Stale-handle panic — rationale and caveats.**
>
> `decay()` panics on a stale `root`; `gnode_info()` and
> `is_ancestor_of()` return `None` / `false`. The asymmetry is
> intentional. `gnode_info()` is a _query_ — asking "does this node
> still exist?" is a reasonable question with a reasonable answer.
> `decay()` is a _mutation_ that walks a subtree, recomputes sums,
> and fixes V-I3 violations across the graph. Decaying a freed
> subtree is structurally incoherent — there is no meaningful
> partial result or graceful degradation, so the alternatives are
> `panic!` or `Result`. Since the caller chose which subtree to
> decay, a dead root signals a contract violation, and the panic
> message names the exact stale index to aid diagnosis.
>
> **Staleness is not always a logic error.** A `GNodeId` obtained
> from `gnode_info()`, `layers()`, or `BasisElement.gnode_id` can
> become stale after any mutating call — budget-guarded eviction
> inside `observe()` (step 8) or an explicit `check_evictions()`
> can remove the backing G-node while the caller still holds the
> handle. This is normal operation, not a bug in the caller's logic.
>
> Certain handles are **structurally safe**:
>
> - `g_root()` — the root covers $[0, 2^N)$ and can never be
>   evicted. This is the common case for global decay.
> - `Node.parent` — Shield 3 (structural immunity) guarantees the
>   parent is eviction-immune while any child exists, so a parent
>   handle obtained from a live child is safe until that child is
>   itself evicted.
>
> Handles to arbitrary deep leaves or subtree roots obtained via
> introspection carry **no structural guarantee** across mutation
> boundaries. The recommended defensive pattern:
>
> ```rust
> // Liveness check before subtree decay.
> if graph.gnode_info(subtree_root).is_some() {
>     graph.decay(subtree_root, att, q);
> }
> ```
>
> The check and the decay are not atomic — in principle a concurrent
> mutation could evict the node between the two calls. However,
> mutating methods take `&mut self`, so within a single exclusive
> borrow the check-then-decay sequence is safe — no concurrent
> mutation can interleave. In architectures where the graph is
> behind a `Mutex` or `RwLock`, the write-guard must span both calls.

Cost: $O(S+V+d_r)+C_{\text{scan}}+R+M$, with terms defined in the method table. The G traversal is local to the target, but V refolding/scanning is global and R charges the actual drain, including subsequent generated candidates. No K-times-height or uniform-float-zero-violations guarantee is supplied. The implemented method does not evict; ADR-M-024 leaves callers to invoke `check_evictions()` separately, unlike the composite operation still shown in §IDEA M-14.4.

#### Manual eviction

Available when `V: Inspectable`.

```rust
pub fn check_evictions(&mut self) -> u32;
```

Evict all eligible candidates (unbounded). Returns the number evicted.
Trailing rebalance restores V-I3.

Each absorbed terminal leaves the V tree before its value is deposited into the G parent; the receiving V path is then refreshed in the resulting topology. The deposit is checked before the eviction's first write. For a nonzero transfer, declared exact addition permits retaining unchanged enclosing G totals; other carriers refold the current G path. IEEE values reconcile changed plateau references and unqualified non-IEEE carriers rebuild current plateau sums. A proven zero terminal skips those added numerical walks. A caught interruption after removal leaves the graph unusable for further mutation under the common commit boundary.

Cost per call includes the candidate scan, each actual eviction’s maintenance and the trailing repair work. Charge selected IEEE evidence and exact-key comparisons as in ADR-M-044. §THEORY M-A.7 leaves the linear-cascade hypothesis open and supplies no total convergence-cost guarantee with or without P4; individual successful drains require the exact or selected finite IEEE premises of §THEORY M-A.8.

#### G-node introspection (ADR-M-036)

Available always (only requires `V: Accumulator`).

```rust
pub fn gnode_info(&self, id: GNodeId) -> Option<Node<C, V>>;
```

Returns a `Node` snapshot of the specified G-node, or `None` if
the handle is not live (freed by eviction). All fields are captured at
call time — the result does not borrow the graph. The `parent` field
is the node's stable provenance; for mutable child linkage, see
`gnode_children()`.

Cost: $O(1)$ — single arena lookup plus depth computation.

```rust
#[doc(hidden)]
pub fn gnode_children(&self, id: GNodeId) -> Option<GNodeChildren>;
```

Returns the current child handles of the specified G-node, or `None`
if the handle is not live. The returned values reflect the graph's
refinement state at call time and may be invalidated by any subsequent
mutation.

Cost: $O(1)$ — single arena lookup.

```rust
pub fn is_ancestor_of(&self, ancestor: GNodeId, descendant: GNodeId) -> bool;
```

Whether `ancestor` is a **proper** ancestor of `descendant` in the
G-Tree (strict interval containment; a node is not its own ancestor).
Returns `false` if either handle is not live.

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
// Size and capacity — all O(1) maintained counters.
pub const fn node_count(&self) -> u32;         // total G-nodes
pub const fn terminal_count(&self) -> u32;     // leaf cells only
pub const fn budget(&self) -> Option<usize>;   // shorthand for config().budget
pub fn total_sum(&self) -> V;                  // G-root sum (aggregate of all observations)

// Population by G-node state — scanned, not maintained.
pub fn semi_internal_count(&self) -> u32;      // nodes carrying exactly one G-child

// Structural history — monotonic totals since construction.
pub const fn structural_mutation_counts(&self) -> StructuralMutationCounts;

// Configuration.
pub const fn config(&self) -> &Config<V>;

// Tree handles.
pub fn g_root(&self) -> GNodeId;
pub(crate) const fn v_root(&self) -> Option<VSlotPointer>;
```

```rust
// Dynamic depth control.
pub const fn depth_evict(&self) -> u32;
pub const fn depth_create(&self) -> u32;
pub const fn depth_buffer(&self) -> u32;       // D_evict − D_create (fixed)
pub const fn headroom(&self) -> usize;         // 3^(buffer+1)
pub const fn soft_limit(&self) -> Option<usize>; // budget − max(headroom, 2(D_c−1)); dynamic (ADR-M-018)
```

`depth_evict` and `depth_create` return the **current** dynamic gate
values, which start at their `Config` counterparts and may diverge
after budget-driven depth-gate adjustment (§IDEA M-7.4).
`depth_buffer` is invariant — fixed at construction.

`semi_internal_count` returns the number of G-nodes carrying exactly one G-child. These are the half-subdivided cells of the observation-receiving contour: the half that was never subdivided still accumulates locally, so the node is a cell in its own right as well as an ancestor. It is the one accessor that scans rather than reads, because splitting, eviction and legacy promotion all move nodes into and out of that state and a counter threaded through every one of those sites would have to be correct at all of them to be trustworthy at any. The scan visits every physical G-node slot and filters on occupancy. Reusable slots remain on a free list; retired public-handle slots remain physical and may make the arena's slot length exceed the high-water mark of the live node count. The current `budget` field alone does not establish an every-instant bound, and the selected live-node ceiling alone cannot bound cumulative retirement.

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
| `evictions`    | terminal child G-nodes removed     | every tip eviction, budget-guarded inside `observe` or swept by `check_evictions` |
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
| **Cost**     | $O(n)$, allocates            | $O(1)$ borrow                   | $O(N)$, allocates                 |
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
Signed float wrappers admit negative own values but do not inherit
nonnegative sampling or governance guarantees.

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
committed mutation panic, partial writes are not rolled back. The current mutable API marks the graph interrupted before its first commit write under every policy and permanently refuses later mutation; pre-commit validation or arithmetic refusal leaves it usable. Infallible reads, including `extract`, `extract_to`, `layers` and `layers_to`, are unsupported on an interrupted legacy graph. `GvGraph::try_reconstruct` returns `GraphNeedsRevalidation` before traversal under every policy, with no recovery operation despite that compatibility name. Retained count data cannot certify a non-ready checker snapshot; the snapshot omits count availability, including while a commit is armed. This does not make arbitrary interrupted storage safe to inspect. In the selected owning surface, every policy retains degraded ownership after a committed interruption, with no graph read or restoration operation in 2.0. A returned post-write failure and an actual unwind both leave the retained owner degraded, though only the former returns a typed result.

A nonnegative repair drain without a stopping theorem refuses at its defensive iteration ceiling with `graph repair refused: incomplete nonnegative repair`; a broken post-contraction parent link refuses with `graph repair refused: structural failure: no grandparent after g-contraction`. The mutable adapter panics with these messages. A refusal after arming keeps the graph interrupted and its candidate pending. Under exact nonnegative or finite nonnegative IEEE stopping premises, the ceiling is diagnostic and repair continues; signed drains may stop at the ceiling with pending work as a diagnostic, without claiming nonnegative governance. An admitted infinite leaf does not gain the finite stopping theorem. Required structural G and V folds refuse an unavailable intermediate explicitly. Absorption also checks its receiving deposit before writing and refuses an unavailable result with `graph repair refused: absorption deposit is not representable`; the graph remains ready if eviction had not already been armed by an outer operation. An unavailable required G refold after the transfer leaves an armed graph interrupted. A custom exact-law carrier with representation gaps must provide a truthful checked addition; required repair folds and the absorption deposit do not use a wrapping or saturating `add` to bypass that check. Observation stores the value returned by `Observation::accumulate`, which for a same-type observation uses `add`; the prospective whole total is checked separately.

An addressability or arena-capacity refusal panics with `graph allocation refused: <reason>` in the current mutable surface. Public mutation paths arm before allocating, so a refused allocation leaves the graph interrupted, with any earlier writes retained.

A required current G refold checks each child-before-own addition, including the zero operands of absent children, before publishing that node's value and evidence. A required V fold checks current children before publishing the structural node's sum and child cache; newly assembled nodes are initialized before publication. Unavailable intermediates panic in every profile with `graph repair refused: required G fold is not representable` or `graph repair refused: required V fold is not representable`; earlier armed writes remain and the graph is interrupted. Prospective whole-total validation does not certify every later performed intermediate.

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
(ADR-M-009 Addendum 3, ADR-M-033). Built-in unsigned integers and floats implement all four operation sub-traits. Optional arithmetic properties are separate assertions. The addition and difference traits are derived from declarations, while `NonnegativeOrder` and `BoundedShare` remain direct implementations. Numerical policy never implies an arithmetic law.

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
internals.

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
`layers()`, `check_evictions()`, `contour_range()`,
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

The former `represented_float_increment` hook is removed. Plateau maintenance uses actual stored contributions; rounded or otherwise unqualified observations fold the current basis, so an additive-bridge marker no longer authorizes an incremental radius translation.

For IEEE targets, a declared stage count must cover every additive
rounding and narrowing stage. Under-declaring it can yield a false
within-bound assessment. Unknown work withdraws the count-history
certificate for plateau sums; a current-basis refold may independently
provide a valid radius without restoring that count history.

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

Four traits partition the API by permission level (ADR-M-009
Addendum 3):

```rust
pub trait SpatialRead {
    type Coord: Coordinate;
    type Accum: Accumulator;

    fn plateaus(&self) -> Cow<'_, BTreeMap<BasisEdge<Self::Coord>, Plateau<Self::Coord, Self::Accum>>>;
    fn get(&self, coord: Self::Coord) -> Cell<Self::Coord, Self::Accum>;
}

pub trait SpatialWrite: SpatialRead {
    fn observe<O: Observation<Self::Accum>>(&mut self, coord: Self::Coord, delta: O);
}

pub trait TemporalDecay: SpatialRead {
    fn decay(&mut self, root: GNodeId, attenuation: f64, q: f64);
}

pub trait WeightedSampler: SpatialRead {
    fn sample(&self, rng: &mut impl Rng) -> Option<Cell<Self::Coord, Self::Accum>>;
}
```

`decay()` was split from `SpatialWrite` into its own `TemporalDecay`
trait (ADR-M-009 Addendum 3) because it requires `V: Attenuatable` — a
sub-trait that not all accumulators implement.

`SpatialRead` and `TemporalDecay` are object-safe — every method
takes only concrete types. `SpatialWrite` and `WeightedSampler` are
not (generic / `impl Trait` method parameters) — intended for static
dispatch and capability bounding, not trait objects.

### 5.5 Trait implementations on `GvGraph`

| Trait             | Bounds on `V`                              | Behaviour                                             |
| ----------------- | ------------------------------------------ | ----------------------------------------------------- |
| `Debug`           | `Accumulator`                              | Derived                                               |
| `Clone`           | `Accumulator`                              | Deep clone of both trees                              |
| `Extend<(C, O)>`  | `Accumulator + Inspectable`                | `(coord, delta)` pairs — `O: Observation<V>`          |
| `Send + Sync`     | `Accumulator`                              | By construction — no interior mutability, no `unsafe` |
| `SpatialRead`     | `Accumulator + Inspectable`                | Delegates to concrete methods                         |
| `SpatialWrite`    | `Accumulator + Inspectable`                | Delegates to concrete methods                         |
| `TemporalDecay`   | `Accumulator + Attenuatable + Inspectable` | Delegates to concrete methods                         |
| `WeightedSampler` | `Accumulator + Inspectable + Weighable`    | Delegates to concrete methods                         |

#### Inherent vs. trait bounds

The concrete (inherent) methods on `GvGraph` carry **minimal**
bounds — `get()` needs only `Accumulator`, `sample()` needs
`Accumulator + Weighable` — while the trait impls carry the
**union** of their methods' bounds. This creates a visible gap:

| Method      | Inherent bound              | Trait impl bound                                            | Extra         |
| ----------- | --------------------------- | ----------------------------------------------------------- | ------------- |
| `get()`     | `Accumulator`               | `Accumulator + Inspectable` (`SpatialRead`)                 | `Inspectable` |
| `sample()`  | `Accumulator + Weighable`   | `Accumulator + Inspectable + Weighable` (`WeightedSampler`) | `Inspectable` |
| `observe()` | `Accumulator + Inspectable` | `Accumulator + Inspectable` (`SpatialWrite`)                | —             |

The gap is a Rust language constraint, not a design choice.
A trait impl block must satisfy every method in the trait
simultaneously; since `SpatialRead` groups `get()` (needs only
`Accumulator`) with `plateaus()` (needs `Inspectable` for
diagnostic assertions in the plateau mirror), the impl must carry
`Inspectable` for both. Splitting `SpatialRead` into `PointQuery`

- `PlateauRead` would narrow the bounds but fragment the capability
  model — one read capability is cleaner than two micro-traits.

**Practical impact is small.** `Inspectable` is implemented by every
built-in type (`u8`–`u128`, `f32`, `f64`), and any graph that calls
`observe()` already requires it. The gap only surfaces for custom
accumulator types used through read-only or sample-only trait bounds.

**Escape hatch.** Callers who need only `get()` or `sample()` and
want to avoid pulling in `Inspectable` should call the inherent
methods directly on `GvGraph<C, V, N>` rather than going through
trait bounds. This preserves the minimal per-method bounds shown
in the method index.

> **Implementation note.** The `Inspectable` requirement on
> `plateaus()` is itself an implementation-level restriction — the
> dynamic-contour-tracking mirror's debug-assertion path rebuilds
> plateau state and assesses native values with policy evidence; it
> does not compare `to_f64_approx()` projections. The core accessor
> (`Cow::Borrowed(&self.plateaus)`) does not need that projection.
> A future refactoring that conditions the diagnostic path on a
> separate bound could close this gap at source, making
> `SpatialRead`'s impl require only `Accumulator`.

#### `Extend<(C, O)>` semantics

On successful completion, `Extend` has the same numerical and structural result as calling `observe()` for each
`(coord, delta)` pair in iterator order — the current implementation is a
plain `for` loop with no deferred or batched structural work. Each
observation runs the full `observe()` pipeline (accumulate →
propagate → split → rebalance → evict → plateau normalise), so the
graph's invariants hold after every element, not just at the end.
The current loop has one outer interruption boundary: the first inner commit arms it, and each inner observation finishes its repair and evidence work before the iterator supplies another item. A later refusal, iterator failure or iterator destructor panic leaves the graph interrupted after any committed prefix. A failure before the first inner commit leaves it usable. A delegated observation failure follows the same boundary: it is not rolled back by `Extend`. The iterator is destroyed before readiness is published.

No batch optimisation is feasible here: every `observe()` may trigger
splits that change routing boundaries, rebalances that reshape the
V-Tree, or evictions that remove nodes entirely. A deferred-work
scheme would need to route subsequent observations through stale
receivers — violating §IDEA M-8's per-observation guarantees. The
cost is therefore $O(n)$ calls to `observe()` with their full
per-call amortised cost (§IDEA M-8.3), not a cheaper bulk insert.

**Ordering matters structurally, not algebraically.** Because
`Accumulator::add` is commutative (P0), aggregate values like
`total_sum()` are permutation-invariant — the same multiset of
observations always produces the same total. Internal _structure_,
however, is order-dependent: the sequence determines when thresholds
are crossed, which nodes split first, which rebalance rotations
fire, and which eviction candidates are spared (see §IDEA M-12.4
on sibling-sparing order dependence). Two permutations of the same
data yield observationally equivalent graphs (same plateaus, same
`get()` answers) in the common case, but the V-Tree's shape may
differ — an intentional consequence of the online, adaptive design.

**Not implemented:**

- `FromIterator` — would require `Config::default()`.
- `IntoIterator` — iterate via `plateaus()` instead.
- `Default` on `Config<V>` or `GvGraph` — domain-dependent parameters.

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
| `evict`         | `evict_tip`, `scan_for_candidates`                                                     |
| `observe`       | `observe()` hot-path implementation                                                    |
| `decay` | `decay()` implementation |
| `diagnostic`    | Consolidated audit functions (ADR-M-028)                                               |
| `graph_budget`  | Budget enforcement, depth-gate adjustment (ADR-M-030)                                  |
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

Follows `std::collections`: panics for programmer errors (NaN
coordinates, invalid config), domain clamping for out-of-range
coordinates, `Option` for empty-tree queries (`sample` returns
`None` when total intensity is zero). No `Result` types.

### 7.2 Thread safety

`GvGraph` is `Send + Sync` — the sole interior-mutable field is
`VNode::cached_depth: AtomicU32` (ADR-M-029), which is `pub(crate)`
and not exposed through any public API; no `unsafe`.
Concurrent writes require external `RwLock` or `Mutex`.

### 7.3 Feature gates

| Feature                    | Default | Effect                                                                                                                            |
| -------------------------- | ------- | --------------------------------------------------------------------------------------------------------------------------------- |
| `dynamic-contour-tracking` | yes     | Live plateau mirror; `plateaus()` returns `Cow::Borrowed` in O(1).                                                                |
| `serde`                    | no      | `Serialize`/`Deserialize` on all Surface 1 types (view, PEWEI, plateau, `GState`, handles). Handles serialize their opaque index. |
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
> dependency footprint minimal while preserving full support for
> `Serialize`/`Deserialize` on all Surface 1 snapshot types when
> opted in.

### 7.4 Test organisation

| Location                                | Access level    | Purpose                                                   |
| --------------------------------------- | --------------- | --------------------------------------------------------- |
| `#[cfg(test)] mod tests` inline         | Private fields  | Small, focused unit tests per module                      |
| `src/tests/` (`#[cfg(test)]` in lib.rs) | `pub(crate)`    | Cross-module crate-internal tests (arena/vtree/rebalance) |
| `tests/` (external integration tests)   | Public API only | Tests exercising the documented surface                   |
