# Mudlark

Mudlark 2.0 supports 32-bit and 64-bit targets. Package suites and doctests
passed on native x86-64 GNU/Linux and an i686 GNU/Linux container with GNU C Library
2.44, in all-feature and featureless selections. Other targets have not been tested.
Physical node sizes and the addressable slot ceiling depend on
pointer width and integer alignment.

> **Current 2.0 surface.** Construct a checked configuration and install it in `GraphOwner`. The owner alone performs observation, decay, bulk insertion and limit changes. A refusal before the first write preserves ready ownership; a failure or unwind after a write retains degraded storage with no graph read or mutation capability. A ready graph is available only through an immutable borrow. Explicit hard limits report any addressability clamp at construction, and an operating policy derives the current maintenance target. Required arithmetic failures are explicit; completed repair precedes ready publication. Deliberate degradation retains storage without restoring a ready graph. Degraded storage can be encoded into a bounded archive and decoded back into degraded ownership for supported built-in scalar types; decoding never restores readiness.

> Named after the Magpie-lark — a small Australian bird whose mated pairs
> like to duet together.

An adaptive spatial index that reallocates resolution toward observed
significance, backed by two interlocking trees — one spatial, one
competitive. Extracted image layers follow value-tree depth. For coherent exact nonnegative additive weights of
positive total in a V-tree satisfying the uncle constraint, sampling entries
by those same weights takes at most $5H/(3\log_2 3)+O(1)$ expected node visits, where $H$ is
Shannon entropy. The structure also supports adaptive resolution and
temporal decay. Formally: a Dual-Tree Value-Stratified
Index (φ-Bounded Geometric-Value Graph, or `GvGraph`).

See [Architecture in brief](#architecture-in-brief) below for the
conceptual model, or jump straight to [Quick start](#quick-start) for
code.

## Choose `GvGraph`

When your data has **spatial locality and temporal non-stationarity** —
that is, hot regions shift over time and some regions deserve much finer
resolution than others.

If your distribution is static and known in advance, a pre-built segment
tree will be simpler. For uniform distributions with no hotspots, a flat
array suffices. The library is one-dimensional; a fixed-coordinate adapter
for product domains is possible but is not built. See the restricted
support and box-query theory in [docs/theory.md](docs/theory.md#chapter-10-supported-contributions-and-sharp-enclosures).
The V-Tree's advantage is online adaptation without reconfiguration.

## Stability

This crate follows [Semantic Versioning](https://semver.org/). The
public API surface documented in [docs/api.md](docs/api.md) — every
type, trait, and method re-exported from the crate root — is covered by
semver guarantees from 1.0.0 onwards.

Internal machinery (Surface 3 / `pub(crate)`) is not part of the
public API and may change in any release.

**MSRV:** 1.92 — inherited from the workspace `rust-version` and tested in CI.

See [CHANGELOG.md](CHANGELOG.md) for the release history.

## Installation

Add the crate to your project:

```sh
cargo add torrust-mudlark
```

Or add it manually to your `Cargo.toml`:

```toml
[dependencies]
torrust-mudlark = "2"
```

The two default features (`dynamic-contour-tracking` and `rand`) are
enabled automatically. The `serde` feature is opt-in:

```toml
[dependencies]
torrust-mudlark = { version = "2", features = ["serde"] }
```

Users who need a minimal build should use `default-features = false`,
which disables both default features simultaneously:

```toml
[dependencies]
torrust-mudlark = { version = "2", default-features = false }
```

## Quick start

> Every claim below is asserted with full invariant checks in the
> [pedagogy integration test](tests/pedagogy.rs). For the complete
> step-by-step invariant verification, see §IDEA M-16.

### Create the index

```rust
use torrust_mudlark::{CheckedConfig, ConfigError, CreationDepth, GraphOwner, SplitThreshold};

let config = CheckedConfig::<u64, u64, 3>::new(
    SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None,
).unwrap();
// N = 3: domain is [0, 2³) = [0, 8).
let g = GraphOwner::<u64, u64, 3>::from_checked(config);
assert_eq!(g.ready().unwrap().node_count(), 1);
assert!(matches!(SplitThreshold::new(0u64), Err(ConfigError::ThresholdNotPositive)));
assert!(matches!(SplitThreshold::new(-1.0f64), Err(ConfigError::ThresholdNotPositive)));
assert!(matches!(SplitThreshold::new(f64::NAN), Err(ConfigError::ThresholdNotPositive)));
assert!(SplitThreshold::new(f64::INFINITY).is_ok());
```

The split threshold must compare strictly above neutral importance. Zero, negative and unordered thresholds are rejected by `SplitThreshold::new` before graph construction. Positive infinity is accepted and is never crossed by the threshold test. Accumulation and independent structural checks remain enabled. The checked `SplitThreshold<V>` stores the validated carrier value. `GraphOwner::extend_observations` applies an iterator within one outer mutation boundary; it completes repair after each item and publishes ready ownership only after the iterator finishes. An immutable ready graph can be cloned as a read-only checkpoint; a fork that keeps changing replays its observations into an independent owner.

### Feed data — the tree adapts

Three observations are enough to see the full adaptive resolution cycle:

```rust
# use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
# use torrust_mudlark::{CheckedConfig, GvGraph};
# let config = CheckedConfig::<u64, u64, 3>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
# let mut g = GraphOwner::<u64, u64, 3>::from_checked(config);
g.observe(3, 10u64).unwrap();  // exceeds θ → bootstrap split: [0,4) and [4,8)
g.observe(3, 15u64).unwrap();  // left half splits again; L(15) outgrows root(10) → promoted
g.observe(6, 8u64).unwrap();   // right half splits; R(8) ≤ uncle L(15) → no rebalancing
```

After the second observation the contour is **asymmetric** — fine where
the signal concentrates, coarse where it doesn't:

```text
     ┌──────────────────────────────────────────┐
     │  ┌──────────────────┐                    │
     │  │  ┌──────┐┌──────┐│                    │
     └──┴──┴──────┴┴──────┴┴────────────────────┘
     0     2       4                            8

     depth 2 ▔▔▔▔▔▔▔▔▔▔▔▔▔   depth 1 ▔▔▔▔▔▔▔▔▔
     fine (hotspot)            coarse (quiet)
```

The third observation balances the contour back to uniform depth 2 — but
the V-Tree tournament _remembers_ that `[0,4)` proved itself first. It
sits at tournament layer 1; `[4,8)` sits deeper, shielded by its uncle.

### Read it back

```rust
# use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SplitThreshold};
# let config = CheckedConfig::<u64, u64, 3>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
# let mut g = GraphOwner::<u64, u64, 3>::from_checked(config);
# g.observe(3, 10u64).unwrap();
# g.observe(3, 15u64).unwrap();
# g.observe(6, 8u64).unwrap();
// Point query — routes to the contour cell covering the coordinate
let cell = g.ready().unwrap().get(3);
assert_eq!((cell.start, cell.end, cell.depth), (2, torrust_mudlark::Endpoint::Value(4), 2));

// Plateaus — an O(1) borrow with default features when the reference check is inactive
let plateaus = g.ready().unwrap().plateaus();
assert_eq!(plateaus.len(), 1);  // uniform after the third observation

// Range sum — pro-rated aggregate over any interval
assert_eq!(g.ready().unwrap().range_sum(..), 33);        // full domain
assert_eq!(g.ready().unwrap().range_sum(0u64..4), 20);   // left half only

// V-depth-ordered snapshot (PEWEI) — the root total is retained
let pewei = g.ready().unwrap().extract();
assert_eq!(pewei.root_total, g.ready().unwrap().total_sum());
```

**Proportional sampling** draws from the V-Tree tournament. For coherent
exact nonnegative additive weights of positive total under the V-tree uncle
constraint, sampling entries by those same weights takes at most 5H/(3 log₂ 3) + O(1)
expected node visits, where H is their Shannon entropy. Rounded weight
conversion needs its own error account. A balanced segment tree always pays Θ(log n) per sample
regardless of how concentrated the weights are. Under those premises,
the V-Tree's cost tracks entropy rather than tree size — so for concentrated distributions
(Zipf with exponent above one, geometric, a handful of hotspots) sampling is 𝒪(1). Under
fixed concentration, the advantage over Θ(log n) grows without bound
as the index grows:

```rust
# use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
# use torrust_mudlark::{CheckedConfig, GvGraph};
# let config = CheckedConfig::<u64, u64, 3>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
# let mut g = GraphOwner::<u64, u64, 3>::from_checked(config);
# g.observe(3, 10u64).unwrap();
# #[cfg(feature = "rand")]
let cell = g.ready().unwrap().sample(&mut rand::rng()).unwrap();
```

> With the default `rand` feature, any `rand_core::Rng` type works
> directly. Without it, implement `torrust_mudlark::Rng` on your own type.

### Targeted decay — selective forgetting

New observations can shift the competitive landscape, and decay can
reshape it further:

```rust
# use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
# use torrust_mudlark::{CheckedConfig, GvGraph};
# let config = CheckedConfig::<u64, u64, 3>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
# let mut g = GraphOwner::<u64, u64, 3>::from_checked(config);
# g.observe(3, 10u64).unwrap();
# g.observe(3, 15u64).unwrap();
# g.observe(6, 8u64).unwrap();
g.observe(5, 20u64).unwrap();  // new hotspot on the right — [4,6) splits, V-Tree reshuffles
g.observe(1, 6u64).unwrap();   // modest hit on the left — accumulates quietly

// Find [0,4) via V-Tree BFS, then decay that subtree by 90%
let left = g.ready().unwrap().layers()
    .find_map(|(_, n)| (n.start == 0 && n.end == torrust_mudlark::Endpoint::Value(4)).then_some(n.gnode_id))
    .unwrap();
g.decay(left, 0.1, 0.0).unwrap();  // attenuation=0.1, uniform across depths (q=0)

// Right side now dominates the tournament; energy is still conserved
let pewei = g.ready().unwrap().extract();
assert_eq!(pewei.root_total, g.ready().unwrap().total_sum());
assert_eq!(pewei.try_visible_energy(), Ok(pewei.root_total));
```

Decay doesn't destroy spatial structure — the same contour cells
persist. It reshapes the _competitive ranking_, so sampling and the
PEWEI reflect the shifted significance landscape. Global decay,
depth-selective decay (the `q` parameter), and annihilation (`att = 0`)
are all supported — see [docs/api.md](docs/api.md) for the full
semantics.

## Advanced usage

> Every claim below is asserted with full invariant checks in the
> [advanced pedagogy test](tests/pedagogy_advanced.rs). For the
> complete step-by-step narrative, see the source of that test.

The quick start covers building and reading a single graph. This
section covers construction alternatives, structural introspection,
the contour range decomposition, progressive reconstruction, and
budget-constrained operation.

All examples below build on the five canonical observations — the
three from the quick start plus two more that create a depth-3
hotspot at `[4,6)`:

```rust
# use torrust_mudlark::{CheckedConfig, GraphOwner, SplitThreshold, CreationDepth};
let config = CheckedConfig::<u64, u64, 3>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
// One owner operation keeps the whole iterator under one interruption boundary
let mut g = GraphOwner::<u64, u64, 3>::from_checked(config);
g.extend_observations([(3, 10u64), (3, 15), (6, 8), (5, 20), (1, 6)]).unwrap();
assert_eq!(g.ready().unwrap().total_sum(), 59);
assert_eq!(g.ready().unwrap().plateaus().len(), 3);  // depth-2 / depth-3 / depth-2
```

Each element runs the full observe pipeline, so order matters
structurally (the same five observations in a different order may
produce a different V-Tree shape — different internal tournament
rankings — even though `total_sum()` and `get()` answers are the
same).

### Checkpoint and fork

An independent owner can replay the same observations and then diverge.
It does not share mutable graph storage with the original:

```rust
# use torrust_mudlark::{CheckedConfig, GraphOwner, SplitThreshold, CreationDepth};
# let config = CheckedConfig::<u64, u64, 3>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
# let mut g = GraphOwner::<u64, u64, 3>::from_checked(config);
# g.extend_observations([(3, 10u64), (3, 15), (6, 8), (5, 20), (1, 6)]).unwrap();
let mut fork = GraphOwner::<u64, u64, 3>::from_checked(CheckedConfig::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap());
fork.extend_observations([(3, 10u64), (3, 15), (6, 8), (5, 20), (1, 6)]).unwrap();
fork.observe(7, 100u64).unwrap();
assert_eq!(fork.ready().unwrap().total_sum(), 159);
assert_eq!(g.ready().unwrap().total_sum(), 59);  // original unchanged
```

### Inspecting tree structure

`gnode_info()` returns a snapshot of any G-node by its arena handle.
Handles come from `g_root()`, `Node.gnode_id`, and `Node.parent` —
they remain valid until the backing node is evicted:

```rust
use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, GState, SplitThreshold};
# let config = CheckedConfig::<u64, u64, 3>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
# let mut g = GraphOwner::<u64, u64, 3>::from_checked(config);
# g.extend_observations([(3, 10u64), (3, 15), (6, 8), (5, 20), (1, 6)]).unwrap();

// The root carries own=10 (frozen at bootstrap split) and sum=59 (everything)
let root = g.ready().unwrap().gnode_info(g.ready().unwrap().g_root()).unwrap();
assert_eq!((root.own, root.sum, root.state), (10, 59, GState::Internal));

// Find [0,4) via the V-Tree BFS and inspect its lineage
let left = g.ready().unwrap().layers()
    .find_map(|(_, n)| (n.start == 0 && n.end == torrust_mudlark::Endpoint::Value(4)).then_some(n))
    .unwrap();
assert_eq!(left.own, 15);   // frozen at catalytic split time
assert_eq!(left.sum, 21);   // 15 + children: [0,2) has own=6, [2,4) has own=0
assert!(g.ready().unwrap().is_ancestor_of(g.ready().unwrap().g_root(), left.gnode_id));  // O(1) — interval containment
assert!(left.parent == Some(g.ready().unwrap().g_root()));               // stable provenance
```

The `own` / `sum` split is the G-Tree's accounting identity
`sum = own + Σ children.sum` (G-I1). For frozen internal nodes, `own`
is the pre-subdivision measurement — the benchmark that children must
outgrow through competitive accumulation.

### Contour range decomposition

`contour_range()` decomposes a lattice-aligned interval into a minimal
basis set of G-nodes. Where `range_sum()` gives a pro-rated scalar
total, `contour_range()` returns the structural decomposition with
explicit energy accounting — basis elements, boundary thatching, and
the relationship between the decomposition's energy and the sum of
individual plateau energies:

```rust
# use torrust_mudlark::{CheckedConfig, GraphOwner, SplitThreshold, CreationDepth};
# let config = CheckedConfig::<u64, u64, 3>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
# let mut g = GraphOwner::<u64, u64, 3>::from_checked(config);
# g.extend_observations([(3, 10u64), (3, 15), (6, 8), (5, 20), (1, 6)]).unwrap();

// Snap arbitrary coordinates to the endpoint lattice — (2,6) widens to (0,6)
let (lo, hi) = g.ready().unwrap().select_plateaus(2, torrust_mudlark::Endpoint::Value(6)).unwrap();

// Decompose into a basis set with energy fields
let cr = g.ready().unwrap().contour_range_with_exact(lo, hi, &torrust_mudlark::I128Overlap).unwrap();
assert_eq!(cr.basis.len(), 2);     // [0,4) and [4,6) — the minimal cover
assert_eq!(cr.energy, 41);         // Σ basis.sum: 21 + 20
assert_eq!(cr.plateau_count, 2);

// The algebraic identity always holds
assert_eq!(i128::from(cr.energy), cr.plateau_energy + cr.cross_plateau_energy);

// exact_energy = range_sum over the same interval (pro-rated at boundaries)
assert_eq!(cr.exact_energy, g.ready().unwrap().range_sum(0u64..6));
```

The two energy measures (`energy` vs `exact_energy`) diverge at range
boundaries: `energy` accepts whole-node `.sum` values (possibly
thatching into territory outside the range), while `exact_energy`
pro-rates ancestor `.own` at partial overlaps. Neither is universally
larger — see §CR M-13.6 for the full analysis.

### Progressive reconstruction

`Pewei::reconstruct()` converts a PEWEI prefix back into a spatial
intensity function. Reconstruction is **additive**: each phase
transition's baseline persists as uniform background beneath finer
detail — it is supplemented, not overwritten. The output tiles the
domain with no gaps:

```rust
# use torrust_mudlark::{CheckedConfig, GraphOwner, SplitThreshold, CreationDepth, ValidationAcceptance};
# let config = CheckedConfig::<u64, u64, 3>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
# let mut g = GraphOwner::<u64, u64, 3>::from_checked(config);
# g.extend_observations([(3, 10u64), (3, 15), (6, 8), (5, 20), (1, 6)]).unwrap();
let pewei = g.ready().unwrap().extract();
let all = pewei.layer_count().saturating_sub(1);

let full   = pewei.reconstruct(all, ValidationAcceptance::RequireValid);  // every layer visible
let coarse = pewei.reconstruct(2, ValidationAcceptance::RequireValid);    // first 3 layers only

// Both tile [0, 8) perfectly — no gaps, no overlaps
assert_eq!(full.first().unwrap().start, 0u64);
assert_eq!(full.last().unwrap().end, torrust_mudlark::Endpoint::Value(8u64));
for w in full.windows(2) { assert_eq!(w[0].end, torrust_mudlark::Endpoint::Value(w[1].start)); }

// Coarser truncation → fewer spans; u64 arithmetic remains exact here
assert!(coarse.len() <= full.len());
```

Each image carries the G-root's stored `root_total`, even when a depth
cutoff emits no records. `assess_validity()` distinguishes valid, invalid
and numerically indeterminate images. Reconstruction requires an explicit
`ValidationAcceptance`; `RequireValid` refuses indeterminacy, while
`AcceptValidOrIndeterminate` permits it without certifying conservation.

Each additional layer refines the estimate by splitting coarse spans
into sub-regions with confirmed structure. Truncating earlier produces
a coarser reconstruction when the chosen acceptance permits it — unresolved regions carry their
parent's total, uniformly distributed.

For additive-consistent nonnegative integer images with representable totals, expanded background is split into complementary geometric halves; an odd unit goes right. Validation checks both-visible total identity when the carrier declares exact addition. Rounded and undeclared carriers receive checked subtraction without an exact-total certificate. Floating halves remain rounded and use private evidence. Checked image totals, reconstruction additions and extraction child folds refuse unrepresentable performed arithmetic through their documented interfaces.

For rounded nonnegative values, a detached `Pewei` has no certificate
for a negative reconstructed residual. Call `Pewei::try_reconstruct`
and handle refusal, or call `GvGraph::try_reconstruct` while the graph
still owns the private bound snapshot. An in-bound negative is clamped
silently; a beyond-bound one is refused. Signed residuals are kept as
computed. A serde round trip preserves image geometry and scalar fields,
not the graph's numerical evidence. JSON can change the last digit of a
float and cannot carry a nonfinite value.

### Budget-constrained operation

The checked hard ceiling admits transient creation while completion removes current terminal tips to its operating target. Eviction absorbs represented mass into parents:

```rust
use torrust_mudlark::{AddressableCapacity, CheckedConfig, CreationDepth, GraphOwner, NodeBudget, SplitThreshold};

let hard = NodeBudget::explicit(10, AddressableCapacity::for_graph::<u64, u64>()).unwrap().budget();
let config = CheckedConfig::<u64, u64, 3>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(2), Some(hard), None).unwrap();
let mut g = GraphOwner::<u64, u64, 3>::from_checked(config);
g.extend_observations([(3, 10u64), (3, 15), (6, 8), (5, 20), (1, 6)]).unwrap();

// This example stays within its configured budget.
assert!(g.ready().unwrap().node_count() <= 4);   // completed below the operating target
assert_eq!(g.ready().unwrap().total_sum(), 59);  // energy conserved — mass flows to parents, never lost

// An explicit maintenance request also observes the committed target.
let evicted = g.maintain().unwrap();
assert_eq!(g.ready().unwrap().total_sum(), 59);  // still conserved
```

Maintenance ranks current non-root terminals by V-depth and completes repair before choosing the next removal.

An operating target of $N$ nodes requires an effective hard ceiling $H\geq2N+1$. A policy limit $Q$ without an explicit hard input derives $H=2Q+1$ and target $L=Q$. Removing an explicit input returns to that derived ceiling when a policy remains.

## Common patterns

Three recipes that arise in most applications of `GvGraph`.

### Periodic decay loop

The most common lifecycle: ingest a batch of observations, then apply a
uniform decay so stale regions fade between ticks.

```rust
# use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
# use torrust_mudlark::{CheckedConfig, GvGraph};
# let config = CheckedConfig::<u64, u64, 3>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
# let mut g = GraphOwner::<u64, u64, 3>::from_checked(config);
# let batches: Vec<Vec<(u64, u64)>> = vec![vec![(3, 10)], vec![(5, 8)]];
for batch in &batches {
    for &(coord, delta) in batch {
        g.observe(coord, delta).unwrap();
    }
    g.decay(g.ready().unwrap().g_root(), 0.95, 0.0).unwrap(); // 5 % uniform decay per tick
}
```

The `q` parameter controls depth-selectivity: `q = 0` decays every node
equally; raising `q` toward 1.0 decays deeper (finer) nodes more
aggressively.

### Plateau iteration for export

Walking the spatial contour to emit the learned shape — e.g. for
serialisation, logging, or feeding a downstream system:

```rust
# use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
# use torrust_mudlark::{CheckedConfig, GvGraph};
# let config = CheckedConfig::<u64, u64, 3>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
# let mut g = GraphOwner::<u64, u64, 3>::from_checked(config);
# g.observe(3, 10u64).unwrap();
# g.observe(3, 15u64).unwrap();
# g.observe(6, 8u64).unwrap();
# fn emit(_s: u64, _e: torrust_mudlark::Endpoint<u64>, _d: u32, _v: u64) {}
for plateau in g.ready().unwrap().plateaus().values() {
    emit(plateau.start, plateau.end, plateau.depth, plateau.sum);
}
```

`plateaus()` borrows the map in 𝒪(1) with the default
`dynamic-contour-tracking` feature when its consistency check is inactive.
Debug builds and release builds with DEBUG tracing rebuild the reference
before returning the borrow. Iteration itself is
𝒪(P) where P is the number of plateaus (contiguous depth-uniform
regions).

### Liveness check before subtree decay

When decaying an arbitrary subtree root — one obtained from an earlier
`layers()` walk or stored externally — the handle may have been
invalidated by a subsequent eviction. Scan live layers before using it:

```rust
# use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
# use torrust_mudlark::{CheckedConfig, GvGraph};
# let config = CheckedConfig::<u64, u64, 3>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
# let mut g = GraphOwner::<u64, u64, 3>::from_checked(config);
# g.observe(3, 10u64).unwrap();
# g.observe(3, 15u64).unwrap();
# g.observe(6, 8u64).unwrap();
# let subtree_root = g.ready().unwrap().g_root(); // stand-in for a previously stored handle
if g.ready().unwrap().layers().any(|(_, node)| node.gnode_id == subtree_root) {
    g.decay(subtree_root, 0.90, 0.0).unwrap();
}
```

`decay()` and `gnode_info()` both panic on an evicted handle, so neither
can check its liveness. The scan compares handles without resolving them
and costs time proportional to the number of live nodes.

## Architecture in brief

**G-Tree (Geometric Tree)** — a binary tree over dyadic intervals of
`[0, 2^N)`. Every materialised node stores the accumulated value for its
range. The G-Tree answers spatial queries and maintains a **contour** — the
set of leaf cells that currently tile the domain: a step function whose
depth at each coordinate reflects how finely the tree has resolved that
region. Observations always land on contour cells; refinement deepens
them, eviction coarsens them.

**V-Tree (Value Tree)** — a dynamic tournament bracket (branching factor
2 or 3) governed by the max-uncle constraint. High-intensity entries rise
near the root for efficient sampling; low-intensity entries consolidate
deeper.

**The two trees protect each other.** The V-Tree decides what earns
spatial resolution; the G-Tree's routing controls which entries receive
observations. For coherent exact nonnegative additive weights of positive
total under the V-tree uncle constraint, sampling entries by those same weights takes at most
$5H/(3\log_2 3)+O(1)$ expected node visits, where $H$ is Shannon entropy.

`GvGraph` is `Send + Sync`. Reads can proceed concurrently; writes take
`&mut self` and require external synchronisation (e.g. `RwLock`).

The architecture is a dynamic prefix-free code (G-Tree) governed by a
significance ordering (V-Tree) —
[docs/theory.md](docs/theory.md) develops this foundation from first
principles.

**PEWEI** (Progressive Entropic-Wavelet Exposure Image) — the extracted
V-depth-ordered snapshot of the live index.

## Public API surface

The crate follows a **three-surface visibility model** (see
[ADR-M-032](adr/032-three-surface-model.md)):

| Surface | Name         | What it exposes                                       |
| ------- | ------------ | ----------------------------------------------------- |
| 1       | **Prints**   | Lightweight `Copy`/`Clone` view types users hold      |
| 2       | **Film**     | Opaque operational types users interact through       |
| 3       | **Emulsion** | `pub(crate)` internal machinery — not part of the API |

All public types are re-exported flat from the crate root — one
canonical path per type.

### Key types

| Type | Surface | Description |
| --- | --- | --- |
| `GraphOwner<C, V, N>` | 2 | Owns ready or degraded storage and is the public mutation entry point |
| `GvGraph<C, V, N>` | 2 | Immutable ready graph read through the owner |
| `DegradedGraph<C, V, N>` | 2 | Retained storage without ready graph capabilities |
| `CheckedConfig<C, V, N>` | 2 | Validated construction inputs |
| `SplitThreshold<V>`, `CreationDepth` | 1 | Checked split and creation inputs |
| `NodeBudget`, `PolicyLimit` | 1 | Checked hard ceiling and operating policy inputs |
| `ReadyLimitSnapshot`, `MutationDiagnostics` | 1 | Coherent readouts at a ready boundary |
| `Cell<C, V>`, `Span<C, V>`, `Node<C, V>` | 1 | Spatial and tree snapshots |
| `Pewei<C, V>`, `Layer<C, V>`, `Transition<C, V>`, `Terminal<C, V>` | 1 | Detached extraction and tree views |
| `Plateau<C, V>`, `BasisEdge<C>` | 1 | Contour basis and its ordered keys |
| `ContourRange<C, V, E>`, `ContourRangeEnergy<V, E>` | 1 | Range decomposition, with a supplied overlap carrier when requested |
| `GNodeId` | 1 | Opaque generational arena handle |

### Key operations

| Owner operation | Description |
| --- | --- |
| `from_checked(config)` | Install validated construction inputs and create a ready graph |
| `observe(coord, delta)`, `decay(root, attenuation, q)` | Mutate under the common first-write boundary |
| `extend_observations(iter)` | Apply ordered observations under one outer boundary |
| `maintain()` | Remove current terminal candidates until the committed target is met and repair completes |
| `set_hard_limit(value)`, `set_policy_limit(value)` | Validate a prospective tuple, perform required maintenance, then publish it |
| `ready_limits()`, `ready_diagnostics()` | Read coherent committed limits and mutation counts from ready storage |
| `ready()`, `degraded()`, `degrade()` | Borrow ready or degraded state, or deliberately retain degraded storage |

`GvGraph` supplies immutable point, range, contour, sampling and extraction queries through `ready()`. Its tree and count accessors describe the retained ready graph. See [the API reference](docs/api.md) for the applicable carrier bounds and failure outcomes.

### Traits

#### Chemistry contracts

| Trait                    | Purpose                                                                                                                                                                                                                                                |
| ------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `Coordinate`             | Spatial coordinate — provided for `u8`..`u128`, `f32`, `f64`                                                                                                                                                                                           |
| `Accumulator`            | Core intensity/value type with required sign domain, checked addition and sealed consistency policy. Provided for `u8`..`u128`, `f32`, `f64`, `SignedF32`, `SignedF64`                                                                                 |
| `Attenuatable`           | Multiplicative decay — required by `decay()` / `TemporalDecay`                                                                                                                                                                                         |
| `Weighable`              | Weight projection to `f64` — required by `sample()` / `WeightedSampler`                                                                                                                                                                                |
| `Proratable`             | Fractional subdivision and checked geometric half-partition — required by `range_sum()`, `contour_range()`, `contour_range_energy()`, and `Pewei::reconstruct()`                                                                                                                            |
| `Inspectable`            | Approximate `f64` projection for display and value synthesis; retained in several graph method bounds, including `observe()`                                                                                                                          |
| `Observation<V>`         | Accumulation rule (blanket impl for same-type; cross-type for floats)                                                                                                                                                                                  |
| `ScalableObservation<V>` | Multiplicative scaling for cross-type observation (e.g. `f64 → u16`); provided for downstream consumers — not used by the core engine                                                                                                                  |
| `Rng`                    | Minimal RNG — blanket impl for `rand_core::Rng` with `rand` feature                                                                                                                                                                                    |

**Built-in unsigned integers and primitive floats implement `Accumulator`
and all four sub-traits (`Attenuatable`, `Weighable`, `Proratable`,
`Inspectable`).** The signed floating carriers implement the same traits
except `Weighable`, so proportional sampling and transition SNR are
unavailable for them. Custom types need to implement only the traits
required by the operations they use.

Optional `NonnegativeOrder`, `ExactRealisedAddition`, `ExactDifference` and `BoundedShare` assert additional laws about existing operations. Every accumulator declares addition and difference laws: unsigned built-ins declare both exact laws, while floats and signed wrappers choose `Unspecified`. The two exact traits are derived from those declarations; the nonnegative and share traits remain direct assertions. Observation plateaus select checked stored replacement only when both exact arithmetic laws are declared; structural regrouping retains an enclosing aggregate over unchanged parts when exact addition alone is declared. Other required structural folds use current children. Consistency policy and sampling capability remain separate.

**Why `Inspectable` is required by mutation operations like `observe()`.**
The `SpatialWrite` implementation is on `GraphOwner`, separate from
`SpatialRead` on the ready graph. Its implementation bounds include
`Inspectable` for mutation diagnostics; the mutation trait no longer
inherits `SpatialRead`. See
[Trait implementations and bounds](docs/api.md#55-trait-implementations-and-bounds) in the
API doc for the full discussion.

**Why the default value domain is nonnegative.**
The spec's importance interface is deliberately general — it defines a
menu of algebraic properties (P0–P5) that a value type _may_ satisfy,
and each property unlocks specific features. A signed type like `i64`
could support governance but would lose proportional sampling and
efficient eviction. A type whose "empty" value isn't zero could still
work but would need extra bookkeeping after every split.

Primitive floats and unsigned integers select `ValueDomain::NonNegative`.
Their prospective own values must be ordered and at least zero. The
`SignedF32` and `SignedF64` carriers select `ValueDomain::Signed` and
admit negative observations. Signed graphs retain arithmetic values but
do not expose proportional sampling or promise violation-free splits or the
Standard depth bound. Custom types declare their domain independently
of their consistency policy.

Signed integer primitives (`i8`–`i128`) have no built-in `Accumulator`
implementation. A custom signed type can implement the trait and select
`Exact` or `Opaque` as appropriate.

#### Instruments

| Trait             | Purpose                                                                           |
| ----------------- | --------------------------------------------------------------------------------- |
| `SpatialRead`     | Read-only spatial queries (`plateaus`, `get`) — object-safe                       |
| `SpatialWrite`    | Mutation (`observe`)                                                              |
| `TemporalDecay`   | Decay (`decay`) — split from `SpatialWrite` because it requires `V: Attenuatable` |
| `WeightedSampler` | Proportional sampling (`sample`)                                                  |

The instruments partition the API by permission level — accepting
`&dyn SpatialRead` grants read-only spatial access without exposing
mutation, decay, or sampling.

## Features

| Feature                    | Default | Effect                                                            |
| -------------------------- | ------- | ----------------------------------------------------------------- |
| `dynamic-contour-tracking` | yes     | Live plateau mirror; `plateaus()` borrows in 𝒪(1) when its reference check is inactive |
| `serde`                    | no      | `Serialize`/`Deserialize` for spatial, detached and contour snapshots, `Endpoint`, `Extent`, `SignedF32`/`SignedF64`, `GState` and `GNodeId` when their type parameters support Serde; owner readouts are excluded |
| `rand`                     | yes     | Blanket `Rng` impl for all `rand_core::Rng` types                 |

## Performance

`get(x)` follows at most `N` geometric levels, and `plateaus()` borrows
the maintained map. Observation also pays for sum propagation, actual
repair, plateau maintenance and any budget-triggered eviction. IEEE
values additionally maintain radii and exact-reference governance;
near-tie comparisons can require a leaf traversal. No fixed latency or
height-only repair bound follows from these properties. See
[docs/performance.md](docs/performance.md) for the earlier benchmark
method and [docs/theory.md](docs/theory.md) for the selected repair
stopping argument.

## Limitations

- **1D only** — a fixed-coordinate product-domain adapter is possible but
  not built. Its sound enclosures require the scope and support semantics
  in [docs/theory.md](docs/theory.md#chapter-11-product-domains-fixed-maps-and-dependence).
- **Float resolution.** `f32` admits at most 24 geometric levels and
  `f64` at most 53. Choose `N` for the required address resolution and
  routing cost; the 2.0 graph stops at unit cells.
- **Single-writer.** Mutating methods take `&mut self` — concurrent
  writes need external synchronisation.
- **Signed values.** Use `SignedF32`, `SignedF64` or a custom signed
  accumulator; signed graphs do not carry the Standard nonnegative
  governance guarantees.
- **Detached numeric evidence.** `Pewei` validates geometry but carries
  no certificate for rounded subtraction. A scalar image refuses a
  negative residual in a nonnegative float domain. Use
  `GvGraph::try_reconstruct` while the graph is live for certified
  clamping; signed residuals remain as computed. The graph retains
  per-value radii and companion count evidence internally. Neither a
  public bound reader nor an exact continuation image is available.

## Documentation

> Full documentation including the formal spec, theory, and ADRs is on
> [GitHub](https://github.com/torrust/torrust-index/tree/main/packages/mudlark/docs).
> The relative links below work in the repository but may not resolve on
> crates.io.

| Document                                     | Contents                                                                     |
| -------------------------------------------- | ---------------------------------------------------------------------------- |
| [docs/idea.md](docs/idea.md)                 | Formal specification                                                         |
| [docs/api.md](docs/api.md)                   | Public API reference                                                         |
| [docs/architecture.md](docs/architecture.md) | Implementation architecture                                                  |
| [docs/performance.md](docs/performance.md)   | Benchmark results and performance analysis                                   |
| [docs/testing.md](docs/testing.md)           | Test suite breakdown and running guide                                       |
| [docs/theory.md](docs/theory.md)             | Coding-theoretic foundation — the architecture derived from first principles |
| [docs/research.md](docs/research.md)         | Unadopted research directions and their open obligations                     |
| [adr/](adr/)                                 | Architecture decision records                                                |
| [CHANGELOG.md](CHANGELOG.md)                 | Release history                                                              |

### Design records

Architectural decisions are recorded in [adr/](adr/). Notable entries:

- [ADR-M-032](adr/032-three-surface-model.md) — Three-surface visibility model
- [ADR-M-019](adr/019-sampling-semantics.md) — Sampling semantics
- [ADR-M-024](adr/024-decay-semantics.md) — Decay semantics
- [ADR-M-025](adr/025-public-api-surface.md) — Public API surface
- [ADR-M-020](adr/020-range-query-design.md) — Range query design
- [ADR-M-021](adr/021-pewei-output-representation.md) — PEWEI output representation
- [ADR-M-037](adr/037-contour-range-queries.md) — Contour range queries

### Cross-references

Doc-comments and documentation use `§`-prefixed tags to cite specific
sections of the design documents listed above. The prefix names the
document; the `M-` qualifier identifies the Mudlark package; the
number identifies the section.

| Tag           | Document                                               |
| ------------- | ------------------------------------------------------ |
| `§IDEA M-N`   | [docs/idea.md](docs/idea.md) §N — formal specification |
| `§CR M-N`     | [docs/idea.md](docs/idea.md) appendix §N — Contour Range          |
| `§PEWEI M-N`  | [docs/idea.md](docs/idea.md) appendix §N — PEWEI                  |
| `§THEORY M-N` | [docs/theory.md](docs/theory.md) §N                    |
| `§API M-N`    | [docs/api.md](docs/api.md) §N                          |
| `§ARCH M-N`   | [docs/architecture.md](docs/architecture.md) §N        |
| `§PERF M-N`   | [docs/performance.md](docs/performance.md) §N          |
| `§TEST M-N`   | [docs/testing.md](docs/testing.md) §N                  |
| `ADR-M-NNN`   | Architecture decision record in [adr/](adr/)           |

For example, `§IDEA M-9.3` in a doc-comment points to §9.3 of the
formal specification. `§§` denotes a range (e.g. `§§IDEA M-12.2–12.5`).
The full authoring conventions are in [AGENTS.md](../../AGENTS.md).

## Development

### Building and testing

```sh
# Unit + integration tests (debug, optimised build):
CARGO_PROFILE_DEV_OPT_LEVEL=3 cargo test -p torrust-mudlark --all-targets --all-features

# Doc-tests:
cargo test -p torrust-mudlark --all-features --doc

# Release mode:
cargo test -p torrust-mudlark --all-targets --all-features --release

# No-default-features spot-check:
CARGO_PROFILE_DEV_OPT_LEVEL=3 cargo test -p torrust-mudlark --all-targets --no-default-features

# Clippy and docs:
cargo clippy -p torrust-mudlark --all-targets --all-features
cargo doc -p torrust-mudlark --all-features --no-deps
```

The library emits structured diagnostics via `tracing` at `DEBUG` and
`TRACE` levels during rebalancing and eviction. These are silent by
default; attach a `tracing` subscriber to see them.
See [docs/testing.md](docs/testing.md) for the full breakdown,
feature-gated variation, and benchmark details.

### Benchmarks

Run all benchmarks:

```sh
cargo bench --package torrust-mudlark
```

Run a specific family:

```sh
cargo bench --package torrust-mudlark -- observe/
cargo bench --package torrust-mudlark -- spray/steady_state
```

Smoke-test (compile + single iteration, no timing):

```sh
cargo bench --package torrust-mudlark -- --test
```

(Criterion flag: compile and run once, no timing.)

Reports at `target/criterion/report/index.html`.

Save/compare baselines:

```sh
cargo bench --package torrust-mudlark -- --save-baseline my-baseline
cargo bench --package torrust-mudlark -- --baseline my-baseline
```

See [adr/035-benchmarking-framework.md](adr/035-benchmarking-framework.md) for details.

## License

Copyright (c) 2026 Torrust project contributors.

Licensed under AGPL-3.0-only with the
[Torrust-Mudlark Linking Exception](LINKING-EXCEPTION). In brief: you
may combine this library (unmodified) with your own code through the
documented public API ([Surfaces 1 and 2](docs/api.md)) without AGPL obligations on
your code. Modifications or use of internal APIs (Surface 3) are
subject to the full AGPL.

The full license text is in the repository root
([LICENSE](../../LICENSE)) and at
<https://www.gnu.org/licenses/agpl-3.0.html>. See
[LINKING-EXCEPTION](LINKING-EXCEPTION) for the complete exception text
and the Legacy Exception caveat.
