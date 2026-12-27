# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.0.0] - Unreleased

Mudlark supports 32-bit and 64-bit targets. Package suites and doctests passed
on native x86-64 GNU/Linux and an i686 GNU/Linux container with GNU C Library 2.44,
in all-feature and featureless selections. Other targets have not been tested.
Physical node sizes and the addressable slot ceiling depend on
pointer width and integer alignment.


### Breaking changes

- Float observations on unsigned integer accumulators panic on NaN before conversion. A single pre-write refusal leaves the owner ready; after a committed batch prefix, the owner retains degraded storage.

- Replace public `Config` construction with checked `SplitThreshold<V>`, `CreationDepth`, `NodeBudget` and `PolicyLimit` inputs installed through `GraphOwner::from_checked`. Remove `GvGraph::new`, direct mutable graph mutation, `Extend` and `from_observations`; bulk observations now use one fallible owner operation.
- Remove the depth-gated eviction controller, reserve and soft sweep. The explicit `NodeBudget` is a hard live-node ceiling; a policy target derives an effective ceiling when no explicit input remains. Current-terminal maintenance follows value-tree priority and finishes repair before ready publication. Runtime hard moves validate and publish without eviction; policy contractions remove nodes under the old committed tuple before publishing.
- Mutation methods return typed pre-write refusals or interrupted failures from `GraphOwner`. Once a write begins, failure or unwind retains degraded storage with no ready graph capability. Ready graph reads are immutable, and degraded ownership cannot mutate or inspect a graph.
- Interrupted graph commits permanently refuse subsequent mutation under every value policy. Automatic IEEE recovery on reuse is removed. Validation failure before the first commit leaves the graph usable.
- Bulk insertion has one outer interruption boundary. A later refused observation or iterator failure after an earlier observation commits leaves the graph unusable for further mutation.
- Graph construction rejects zero, negative and unordered split thresholds. Positive infinity remains valid and is never crossed.
- Hidden workload builders reject invalid divisors, shift counts and unrepresentable declared coordinate extents explicitly in every profile, including invalid parameter sets with zero requested output. Their consuming signatures remain unchanged.
- Require `Accumulator::checked_add`, `Accumulator::DOMAIN` and a sealed consistency policy; `check_all_invariants` now returns `InvariantReport` rather than a list of strings. Nonnegative graphs refuse negative or unordered prospective own values in every profile, and the refusal panic text now names the declared domain. Use `SignedF32` or `SignedF64` for signed floating observations.
- `SignedF32` and `SignedF64` no longer implement `Weighable`. Inherent `sample()`, `WeightedSampler` and `Transition::snr()` are unavailable for signed graphs; observation, queries, extraction and transition width remain available.
- `ConsistencyOutcome` is non-exhaustive; external matches must include a wildcard arm. The unused `InvalidArithmetic` variant is removed. Unavailable independent arithmetic remains an `Indeterminate` assessment.
- Contour result overlap fields now use a supplied carrier: `ContourRange<C, V, E>` and `ContourRangeEnergy<V, E>` store `plateau_energy` and `cross_plateau_energy` in `E`. Calls without a provider return `()` in those fields, meaning not computed. Select `contour_range_with_exact`, `contour_range_with_rounded` or their energy-only counterparts to obtain numeric overlap results. Cross energy can be negative, and an undefined rounded result is NaN. Required unavailable overlap operations refuse with distinct embedding, addition and subtraction panic messages.
- Observation and decay refuse an unrepresentable prospective total before the first graph write. A later refused item in an already-committed bulk insertion still interrupts the outer operation.
- Progressive images require a `root_total` field independent of their visible layers. Remove `Pewei::total_energy`, `try_total_energy` and `validate`; use the header and `try_visible_energy` for the stored-payload diagnostic. `assess_validity` returns `ImageValidation` with `ValidationStatus` in its report; explicit acceptance can return `ImageValidationError`, while strict reconstruction can return `ReconstructionError::IndeterminateValidation`. Every reconstruction entry point requires `ValidationAcceptance`. Rename `Transition::refinement` to `children_total` and `Node::refinement()` to `residual_refinement()`.
- Custom `Accumulator` implementations must now declare `Addition` and `Difference` using the sealed library law types. `ExactDifference` is derived from the difference declaration and cannot be implemented by hand; `ExactRealisedAddition` is derived from the addition declaration. Choose `Unspecified` for either law when its assertion is not justified. `NonnegativeOrder` and `BoundedShare` remain direct implementations.
- Remove `Observation::represented_float_increment` and its `KnownIncrement` marker. Plateau updates use actual stored contributions; rounded observations no longer translate an incremental radius through this hook.
- Nonnegative repair that reaches its defensive ceiling without a stopping theorem refuses completion instead of abandoning queued work. The owner returns the typed failure, retaining degraded storage if the operation was armed. Signed residual handling remains diagnostic.
- Required G refolds now check each performed addition before publishing that node's value and evidence. An unrepresentable intermediate panics with `graph repair refused: required G fold is not representable` in every profile and leaves an armed graph interrupted, even if its prospective whole total fit.
- Structural aggregate maintenance follows declared addition laws rather than numerical consistency policy. Unqualified Exact and Opaque carriers perform required current V folds; an unavailable required V fold panics with `graph repair refused: required V fold is not representable` in every profile. Newly assembled V nodes fold current children before publication, and changed enclosing nodes refresh their child caches before comparison.

- Integer reconstruction conserves represented mass for additive-consistent images with representable totals; an odd background unit goes to the geometric right half. Both-visible totals are checked under declared exact addition; rounded and undeclared carriers receive no exact-total certificate.
- Scalar extraction refuses an unrepresentable transition-child fold with its documented arithmetic panic.
- Partial `range_sum` additions and contour basis-energy additions now refuse unavailable required ledger arithmetic in every profile with distinct query and basis panic messages. The energy-only contour call delegates these failures. Read refusal leaves graph readiness unchanged.

- Degraded ownership now has bounded `encode_bytes` and `decode_bytes` operations. The archive preserves supported physical records and returns degraded storage only; it provides no ready-graph deserialization or exact continuation. Callers supply byte, item, nesting and allocation allowances explicitly, and unsupported custom scalar encodings are refused.

### Changed

- `Transition::snr()` returns `None` when its baseline is zero, negative or unordered; a ratio requires a positive baseline.
- `Transition::width()` requires only `Accumulator`; carriers without `Weighable` can read transition geometry.
- Emit a structured budget event when restoration is refused by the committed ceiling, with the same committed inputs, source, live count, target and outcome as other budget decisions. Maintenance suppression remains a separate decision.
- Retire a public G-node slot after its final generation is removed, preventing an old handle identity from recurring. Public handle consumers check slot addressability before generation and occupancy; an unknown slot follows the method's non-live-handle result. Internal V slots retain reuse. Checked arena allocation refuses unrepresentable or unavailable capacity before allocator metadata changes with `graph allocation refused: …`; an armed mutation remains interrupted after that panic.
- Schedule completed repair dependencies at each observation, split, eviction and resolver producer in every value regime, including exact and opaque carriers. The scheduled candidates can change repair order and valid tree shape; Sentinel tracker counts, memory and work can rise or fall within its documented depth-dependent investment bound, and coordination can occur on different batches or not at all for a given workload. Repair order is not promised.
- Check the performed partial-range and contour basis folds without changing their order, bound handling, or per-share cap. Provider-enabled contour calls embed each plateau sum before checked carrier addition and subtract in that carrier. C11 replays the ledger basis fold; C12 replays carrier embedding and subtraction. An unavailable or undefined independent reference is indeterminate, while a completed mismatch remains a violation.
- Internal G/V derived values and cached child copies now move with their numerical evidence; plateau normalization and refolding update value and evidence through one owner. Public scalar layouts and count evidence remain unchanged.
- Graph-extracted refinement is folded from current child sums; rounded bits can differ from detached `sum - own`. Detached reconstruction reports an unrepresentable performed addition instead of an arithmetic panic.
- Graph-backed fallible reconstruction refuses interrupted graphs under every policy. The compatibility error `GraphNeedsRevalidation` no longer implies an available revalidation operation.
- Remove the redundant normalization-total consistency check C09; retain per-key normalization and independent plateau consistency checks.
- Bound unsigned scaling by the input for ratios in `[0,1]`, including values near the integer limit.
- Eviction withdraws a terminal child's V-entry before raising its parent's entry, so transferring a representable maximum value no longer overflows a transient V-tree sum.
- Eviction now physically removes the child's V leaf and refolds its removal path before the adjacent G unlink and deposit, then updates the receiving V path. Nonzero IEEE absorption reconciles all old and surviving affected plateau keys, translating unchanged references and rebuilding changed expressions; exact-zero terminal absorption keeps its numerical fast path.
- Absorption checks the receiving deposit before its first write and selects unchanged-sum retention or current G refolding by declared exact addition. An unavailable deposit panics with `graph repair refused: absorption deposit is not representable`; the graph remains ready if no outer operation has committed. General unqualified carriers rebuild current plateau sums, while the IEEE reference hybrid and exact-zero numerical shortcut remain.
- Partial range sums cap a rounded nonnegative cell contribution at that cell's stored own value, avoiding overflow when an overlap ratio rounds upward near an integer limit.
- Nonamplifying `u128::prorate` uses quotient and remainder so a representable result no longer overflows its intermediate product; narrower integer implementations retain their arithmetic path.
- A decreasing observation on an exact nonnegative graph now schedules weakened-uncle ordering checks, preventing a surviving V-I3 violation.
- Observation plateaus follow the values actually stored. Carriers declaring exact cancellative addition and exact represented difference use checked replacement of captured contributions, with a current-basis fold when arithmetic refuses. Other declarations, including built-in floats, fold every affected current basis. The additional work can grow with the affected basis population; rounded centers and their radii can change from earlier incremental results.
- An independent invariant reference fold whose intermediate cannot be represented now reports a located `Indeterminate` assessment with the arithmetic reason, without declaring the stored sum corrupt solely on that failure. A completed mismatch remains a violation. An unavailable required G fold in observation, decay, eviction or structural repair returns `RepairFailure::Arithmetic`, classified as a pre-write refusal or an armed interruption. Required V and plateau folds panic with their declared payloads in every profile when an intermediate cannot be represented, publishing no partial value or evidence from the failing fold for its node or key. A placeholder written earlier for a re-keyed plateau can remain. Earlier writes are not rolled back; after commit begins, the graph remains interrupted. An on-demand plateau rebuild also panics with its declared payload when its required fold cannot complete.
- Hidden workload builders form dyadic midpoints in wide arithmetic and clip neighborhood endpoints, so valid top-of-domain coordinates do not overflow intermediate products or sums.
- Reconstruction partitions expanded nonnegative integer backgrounds into complementary geometric parts. Floating subdivision retains rounded halves and private evidence.
- Built-in floats use per-derived-value error radii and companion count evidence; exact values use checked native equality. Each externally invoked mutation counts in its own frame, including a mutation invoked by a callback on the same thread; required maintenance inside `observe` shares that observation's frame, while standalone maintenance and policy contraction each own their frame. Checker reports retain indeterminate assessments beside established violations. Unknown history and signed cancellation do not become numerical successes.
- Refuse negative or unordered prospective own values in nonnegative graphs before writes in every profile. Signed float wrappers admit negative values while retaining the existing signed governance limitations. Decay validates all prospective own values before committing them.
- Preserve admitted infinite decay and report infinity-dependent consistency relations as indeterminate. Unknown observation work prevents plateau certification until a completed decay rebuild restores its history.
- Add fallible scalar and graph-backed reconstruction. Nonnegative rounded spans clamp certified negative rounding noise silently and refuse larger or unsupported negatives; exact nonnegative values refuse negative spans, while signed residuals remain computed. A scalar image carries no certificate: a nonnegative float span that rounds negative now panics through `Pewei::reconstruct` even on an untouched in-memory extraction. Use `GvGraph::try_reconstruct` to retain the private bound, or handle refusal through `Pewei::try_reconstruct`; serde round trips likewise cannot recover evidence.
- Check float cell alignment from exponent and significand bits, avoiding runtime powers and remainders during geometry queries.
- Release tracing reports plateau and rebalance findings without panicking; explicit invariant assertions still panic on established violations.
- Depth-limited fallible graph-backed reconstruction traverses and validates only the requested layers; malformed layers below the requested depth are outside that result.

### Fixed

- Reject a both-visible detached transition whose stored total differs from its checked contributions when addition is declared exact. An unavailable required fold refuses validation without claiming corruption.
- Mark all later structural and numerical checks as withheld when G geometry is rejected.
- Validate subtraction of either visible child from the post-baseline remainder independently, as well as the combined children.
- Report invalid G geometry after checking occupancy and identity, without panic-catching traversal; stop dependent checks on rejected links.
- Keep native-order residual audits diagnostic for every signed graph in both profiles. Release emits them only with DEBUG tracing; `check_all_invariants` reports them explicitly without tracing.
- Refuse corrupt eviction membership before removing either represented source. A refusal before a first write keeps ready ownership; a later refusal after committed maintenance retains degraded storage.
- Prevent coordinate overflow in workload endpoint, clipping and progression calculations.

### Added

- Checked configuration reports refusals and limit sources through non-exhaustive `ConfigError`, `CapacitySource`, `LimitSource` and `BindingSource`; external matches need a wildcard arm.
- `GraphOwner::ready_limits()` returns a non-exhaustive `ReadyLimitSnapshot`: read its fields and end any pattern over it with `..`; it cannot be built by literal.
- Limit setters return a non-exhaustive `LimitChangeReport`; callers may read its fields or end a pattern with `..`, but cannot construct it. `GraphOwner::ready_diagnostics()` returns a non-exhaustive `MutationDiagnostics`; callers may read its fields or end a pattern with `..`, and may still start from `MutationDiagnostics::default()` and assign fields.
- Add `CodecLimits`, non-exhaustive `CodecError` and non-exhaustive `CodecAllowance` for a versioned degraded archive. `CodecError::ResourceLimit { allowance }` names the exhausted byte, item, nesting or allocation allowance. Built-in unsigned integer and floating scalars are supported, with signed floating values in the value role. The archive is separate from detached snapshot Serde.

- Add `GraphOwner`, `DegradedGraph` and non-exhaustive `DegradationCause`. `GraphOwner::degrade` consumes storage without graph work; the owner exposes immutable ready and restricted degraded borrows. No degraded graph read or ready reconstruction is offered.
- Add query-local `ExactOverlapCarrier<V>` and `RoundedOverlapCarrier<V>` contracts, with `I128Overlap` for unsigned ledgers through `u64` and `F64Overlap` for built-in and signed-wrapper floats. Provider-enabled full and energy-only contour calls return overlap values in the selected carrier.
- Add provided `Proratable::checked_partition_half`, with explicit floating behavior.
- Add `ReconstructionError::UnrepresentablePartition` for an unavailable selected subdivision.
- Add `Pewei::try_visible_energy()` and `ReconstructionError::UnrepresentableAddition` for checked arithmetic over stored image payloads.
- Add optional `NonnegativeOrder`, `ExactDifference` and `BoundedShare` contracts, independent of consistency policy; unsigned built-ins implement them. Property assertions refine existing operations; numerical consistency policy and sampling capabilities remain separate.
- Add sealed `AdditionLaw` and `DifferenceLaw` selections (`Unspecified`, `ExactCancellativeAddition`, `ExactRepresentedDifference`) and the derived-only `ExactRealisedAddition` assertion. Unsigned built-ins declare both exact laws; floats and signed wrappers leave both unspecified. Numerical policy does not infer a law.
- `Endpoint<C>` and `Extent<C>` now implement `Hash` when `C` does, so tagged integer boundaries and widths can be map or set keys without losing their variant.
- `SignedF32` and `SignedF64` now implement `Display` by formatting their inner float, including in diagnostic plan runners.

### Geometry

#### Changed

- Derive dyadic cell boundaries from each node's start and depth, including the full unsigned domain.
- Publish tagged exclusive endpoints and exact extents for cells, snapshots and contour ranges.
- Limit float graph resolution to exactly representable boundaries and stop subdivision at unit cells.
- Validate detached image geometry and refuse older stored geometry; rebuild affected state from observations.
- Refuse detached image entries under a terminal or with transition energy that cannot be subtracted safely during reconstruction.
- Pass `(start, depth, resolution)` to `Coordinate::midpoint` and use `Endpoint` and `Extent` for public interval bounds and widths.
- Reject not-a-number coordinates in `observe`. Sampling preserves proportions when finite child weights overflow their sum at the level of selection. Infinite cached weights share uniformly, including a subtree whose finite intensities overflowed the carrier; finite siblings at that level are excluded.

#### Added

- Add required `Accumulator::checked_sub` so custom accumulator implementations can report unrepresentable subtraction without panicking; float implementations preserve IEEE infinity and NaN results.

#### Removed

- Remove `Coordinate::domain_max` and `Coordinate::is_final`. Use `domain_end` and compare a validated cell's depth with the graph resolution. Float `BITS` is now 24 or 53, so callers must use unit-cell resolution or lower.

### Withdrawn or narrowed 1.x promises

- Integer reconstruction conserves represented mass for additive-consistent images with representable totals, correcting the earlier odd-half loss. IEEE subtraction, subdivision and folding can still round scalar centers. Reconstruction tiles the valid domain and retains ancestral baselines.
- `energy = plateau_energy + cross_plateau_energy` is no longer promised as native scalar equality for all values: subtraction followed by addition can round or become nonfinite. `exact_energy` names the requested spatial interval, not exact numerical arithmetic.
- The Fibonacci depth and entropy-ordering claims require the exact nonnegative Standard premises. Signed values lack the nonnegative premise; IEEE addition lacks exact associativity, and rounded scalar sampling probabilities do not inherit an exact bound. Finite nonnegative IEEE governance instead orders exact represented-leaf keys.
- The earlier README's complexity classes and relative timings are not general 2.0 latency guarantees: G/V refolding, evidence maintenance, actual repair and near-tie exact fallback add work. There is no height-only repair bound.
- Normal-range float representation alone no longer qualifies a coordinate resolution: right-edge integer midpoints above 24 (`f32`) or 53 (`f64`) significand bits can round to an endpoint. Full-width unsigned saturation is also withdrawn because it shifted cell seams and excluded the top point from published half-open bounds.

### Migration from 1.x

- Replace the removed `GvGraph::budget()`, `depth_evict()`, `depth_buffer()`, `headroom()` and `soft_limit()` reads with `GraphOwner::ready_limits()` and `ready_diagnostics()` where their current limit or diagnostic meaning applies. `config()` and `depth_create()` also leave the graph read surface; retain the split threshold and `CreationDepth` supplied to `CheckedConfig` if a caller needs to display those construction inputs. There is no mutable ready graph accessor.
- Move `SpatialWrite` and `TemporalDecay` bounds from `GvGraph` to `GraphOwner`; they no longer inherit `SpatialRead`. `TemporalDecay::decay` now returns `Result<(), OwnerMutationError>`; `SpatialWrite` and `TemporalDecay` declare their own associated types after dropping the `SpatialRead` supertrait. Immutable ready borrows continue to support `SpatialRead` and `WeightedSampler`.
- Replace `GraphOwner::new`, `into_inner()` and production use of `GraphOwnership` with `GraphOwner::from_checked`, `ready()`, `degraded()` and deliberate `degrade()` as appropriate. Replace direct mutable extraction with immutable extraction from `owner.ready()` or the fallible graph-backed reconstruction path. An interrupted or deliberately degraded owner exposes neither operation.
- A hard-limit move is accepted only while a policy limit binds, and then leaves the effective target unchanged; otherwise it is refused. A policy-only limit changes the derived effective ceiling at publication after any required contraction. Inspect `LimitChangeReport` and a fresh ready snapshot rather than treating a setter as an immediate field assignment.
- `GraphOwner::extend_observations` replaces both `Extend` and `from_observations`. Each item finishes repair and maintenance before the next request, but the outer operation publishes readiness only at completion. A later refusal, iterator panic or unwind after a committed prefix retains degraded ownership; no rollback is promised.
- A 2.0 degraded archive preserves supported retained records and degraded classification. `DegradedGraph::decode_bytes` accepts its own archive format version and stored-state schema pair, including defined contour storage shapes regardless of the decoding build's tracking feature; absent contour storage is not an empty contour state. Unknown pairs and invalid wire tags refuse. Byte-identical re-encoding is tested for this release but is not a public byte-canonical promise; compatibility with an earlier pair is decided when the format or schema first changes.
- Public `GNodeId` consumers check physical slot addressability and generation. A retired or unknown handle follows that method's non-live-handle contract; do not reconstruct handles from saved slot numbers. Tagged exclusive endpoints distinguish `Endpoint::AboveMax` from `Endpoint::Value(MAX)`.
- Build a `CheckedConfig` with `CheckedConfig::new` from validated `SplitThreshold`, `CreationDepth`, `NodeBudget` and optional `PolicyLimit`, then construct the live owner with `GraphOwner::from_checked`. Inspect the `NodeBudget::explicit` clamp report before installing a requested hard ceiling; choose `H >= 2N+1` for an operating target of at least `N`. Replace manual eviction sweeps with `GraphOwner::set_policy_limit`, and handle `OwnerMutationError`: `Refused` leaves a ready graph before its first write, while `Interrupted` retains degraded storage after commit begins. The same numeric budget now permits an operating population around half the old soft limit.
- Sentinel keeps its default `budget` of 100,000 as the hard live G-node ceiling. Under the checked controller its operating target is 49,999; size any custom hard ceiling for the desired target instead of treating the old budget as an operating target.
- Select an overlap provider when requesting numeric plateau and cross-plateau energies. These fields use the provider's carrier; `energy` and `exact_energy` remain ledger values. Embed ledger operands before comparing or combining them with overlap values. Cross energy may be negative. Built-in `u128` ledgers need a sufficient user-owned provider. Carrier-free contour queries leave both overlap fields as `()`. Update explicit result type annotations and serialized container schemas. A cast of an old overflowed or wrapped result cannot recover the corrected value. Undefined rounded results are NaN with `F64Overlap`; a custom rounded provider may explicitly refuse. An insufficient exact provider refuses unavailable embedding, addition or subtraction with the documented panic payload, without changing graph readiness.
- With `serde_json`, non-finite numeric contour results serialize as `null` and cannot round-trip into a floating result. Documents with former numeric overlap fields do not decode as carrier-free results. Other serialization formats may differ.

- Assess stored `Pewei` images before reuse. `Pewei::assess_validity` and Serde decoding refuse known geometry or exact-addition mismatches, including unavailable required local arithmetic. An unavailable diagnostic fold is indeterminate rather than proof of corruption. Detached reconstruction assesses the full image under the caller's explicit acceptance choice; graph-backed reconstruction retains private numerical evidence and refuses interrupted graph state before extraction. Hand-built or edited images can be refused, and a scalar image cannot recover the private evidence of a ready graph.
- Float cell starts of negative zero are rejected by `Coordinate::midpoint` and `cell_end` in every profile, including final cells; generated starts remain positive zero.
- Expect changed results for odd-integer reconstruction: the extra unit now goes to the geometric right half. `Proratable::checked_partition_half` is provided; custom exact carriers may override it for their realised arithmetic, and rounded carriers may override it to preserve their halving behavior for nonfinite values. Scalar images remain distinct from graph-backed numerical evidence.
- Add `type Addition = Unspecified; type Difference = Unspecified;` to a custom `Accumulator` when no optional arithmetic law is established, or choose the matching exact law types where their full contracts hold. Remove manual `ExactDifference` implementations and express that assertion through the associated type. Ensure every value comparing equal to `zero()` acts as an additive identity for every represented sum; eviction applies the zero shortcut to all carriers.
- Choose an arithmetic law rather than a consistency policy when requesting structural or absorption retention. Exact addition alone permits an unchanged enclosing sum; new or changed sums require current checked folds, so a carrier with representation gaps can refuse an intermediate even when its whole total is representable. A removed terminal's deposit is checked before writing. A typed pre-write refusal returns `OwnerMutationError::Refused`; a typed armed failure returns `Interrupted`. A required fold that panics unwinds without a result and retains degraded storage with no graph read or mutation capability.
- Remove custom `Observation::represented_float_increment` overrides. `accumulate` and any justified `ROUNDING_STAGES` declaration remain; the graph no longer consults an additive-bridge marker.
- Do not catch a committed mutation panic and continue using the same owner as ready. The owner retains degraded storage after an armed unwind; an independent clone or detached image created before interruption remains independent. A pre-write validation refusal leaves the owner ready. Retain the degraded object and call `encode_bytes` with explicit allowances to save its physical records; `decode_bytes` returns degraded storage, never a resumed graph. Snapshot Serde cannot substitute for this archive.
- Replace zero split thresholds with positive values suited to the scale of the observations; construction now rejects zero, negative and unordered thresholds. Positive infinity is a never-crossed threshold, not a way to disable all creation or maintenance.
- Replace custom `Coordinate::domain_max`, two-argument `midpoint`, width and finality implementations with depth-derived `midpoint`/`cell_end`, tagged `Endpoint`/`Extent` and tagged `next_value`. Handle `AboveMax` explicitly: a full-width `MAX` coordinate is in the domain, while `Value(MAX)` excludes it as an end. Use `<u64 as Coordinate>::midpoint(lo, depth, n)` when the inherent primitive method would shadow the trait call. Float graphs above exact resolution 24 (`f32`) or 53 (`f64`) must reduce `N` or use an explicit integer address mapping; sub-unit refinement is unavailable in this graph type.
- Wrap plateau-map and contour-range keys in `BasisEdge(Endpoint::Value(coord))`, and use `BasisEdge(Endpoint::AboveMax)` for a full-width domain end. `BasisEdge` now holds `Endpoint<C>`; a bare `BasisEdge(coord)` from 1.x does not compile. Floor lookups use `plateaus.range(..=BasisEdge(Endpoint::Value(coord))).next_back()`.
- Add `checked_add`, `checked_sub`, `type Consistency` and `const DOMAIN` to custom accumulators. Choose `Exact` for canonical `Eq` values and `Opaque` for custom values whose sums cannot be certified. Built-in floats select nonnegative IEEE policies; use signed wrappers for negative own values. Negative or unordered prospective own values in a nonnegative graph return a typed pre-write refusal. Signed graphs retain arithmetic expressibility without proportional sampling or the Standard depth and violation-free governance guarantees.
- For proportional sampling, use a carrier whose declared domain and `Weighable` projection supply nonnegative weights. Taking absolute values is not an equivalent migration: a graph of absolute observations samples in proportion to accumulated magnitudes, not to signed totals.
- Handle both `violations` and `assessments` in `InvariantReport`. `Equal` and `WithinBound` have different meanings; `Indeterminate` means no numerical certificate, including unsupported or missing history. Per-value radii enclose sums of currently represented leaves, not original observation deltas. Count and flags remain companion evidence in the graph. Evidence values shown by `Debug` or findings are diagnostic and have no stable parse format; no public bound reading is available.
- Treat an unavailable independent reference fold as `Indeterminate`, even for an exact carrier; inspect its site and reason instead of treating an empty violation list as a successful sum certificate. A required producer fallback can independently fail when a partial sum is unrepresentable.
- Select a stored container version before decoding a positional `Pewei` payload. Version 2 requires `geometry_version`, `domain_bits` and tagged ends; old full-width aggregates cannot be relabelled because their seams moved. Rebuild graph state and Sentinel trained cells from original observations or start a new epoch. A detached image is a scalar reading, not exact continuation; no exact-image API or public evidence extension exists. Use `GvGraph::try_reconstruct` while the graph is live for a certified nonnegative rounded clamp, and handle `Pewei::try_reconstruct` refusal for scalar or deserialized images. Assayer's absent source requires its own rebuild and integration verification.

## [1.1.0] - 2026-09-18

### Added

- Expose monotonic structural mutation counters for child creation, eviction, and restoration.
- Expose `GvGraph::semi_internal_count()` for reading the live semi-internal population.

## [1.0.1] - 2026-09-15

### Fixed

- Saturate convergence headroom so oversized depth settings cannot wrap into an admissible configuration.

## [1.0.0] - 2026-03-21

Initial stable release. The public API surface documented in
[docs/api.md](docs/api.md) is covered by semver guarantees from
1.0.0 onwards.

### Added

- **Dual-tree index (`GvGraph<C, V, N>`)** — adaptive-resolution spatial
  index backed by interlocking G-Tree (geometric) and V-Tree (value)
  structures.
- **Observation pipeline** — `observe(coord, delta)` with automatic
  split, rebalance, and eviction.
- **Batch construction** — `GvGraph::from_observations(config, iter)`.
- **`Extend<(C, O)>`** — incremental batch insertion via
  `g.extend([(coord, delta), …])`.
- **Point query** — `get(coord)` returning `Cell<C, V>` snapshots.
- **Plateau projection** — `plateaus()` in O(1) with the
  `dynamic-contour-tracking` feature.
- **Range sum** — `range_sum(range)` for G-Tree recursive range
  queries (requires `V: Proratable`).
- **Contour range queries** — `contour_range(start, end)` and
  `contour_range_energy(start, end)` decomposing lattice-aligned
  intervals into interior, boundary, and straddling elements
  (requires `V: Proratable + Inspectable`).
- **Plateau selection** — `select_plateaus(lo, hi)` snapping
  arbitrary coordinates to lattice-aligned contour range endpoints
  (requires `V: Inspectable`).
- **Proportional sampling** — `sample(rng)` with O(1.44 H + 1.67)
  expected cost (inherent: `V: Weighable`; via `WeightedSampler`
  trait: `V: Weighable + Inspectable`).
- **PEWEI extraction** — `extract()` producing V-depth-ordered
  `Pewei<C, V>` snapshots with layer iteration and reconstruction.
- **Streaming V-Tree BFS** — `layers()` yielding `(layer_index, Node)`
  lazily.
- **Temporal decay** — `decay(root, attenuation, q)` with
  subband-adaptive scaling (requires `V: Attenuatable +
  Inspectable`).
- **Budget enforcement** — configurable hard budget with
  `check_evictions()` and automatic eviction during observation.
- **Accessors** — `node_count()`, `terminal_count()`, `budget()`,
  `total_sum()`, `config()`, `g_root()`, `v_root()`,
  `depth_evict()`, `depth_create()`, `depth_buffer()`,
  `headroom()`, `soft_limit()` — all O(1).
- **Three-surface visibility model** (ADR-M-032) — Prints (Surface 1),
  Film (Surface 2), Emulsion (Surface 3) with flat crate-root
  re-exports.
- **Chemistry contract traits** — `Coordinate`, `Accumulator`,
  `Attenuatable`, `Weighable`, `Proratable`, `Inspectable`,
  `Observation<V>`, `Rng`.
- **Instrument traits** — `SpatialRead`, `SpatialWrite`,
  `TemporalDecay`, `WeightedSampler`.
- **Built-in implementations** for `u8`–`u128`, `f32`, `f64`.
- **Feature flags** — `dynamic-contour-tracking` (default), `rand`
  (default), `serde` (opt-in).
- **Serde support** — `Serialize`/`Deserialize` on all Surface 1
  snapshot types behind the `serde` feature.
- **rand integration** — blanket `Rng` impl for `rand_core::Rng`
  behind the `rand` feature.
- **Invariant checker** — `assert_invariants()` exposed as a
  `#[doc(hidden)]` testing affordance.
- **Shared test infrastructure** — config presets, plan runner, fluent
  builder, and RNG stubs in the `testing` module.
- **143 Criterion benchmarks** across six families (observe, query,
  extract, lifecycle, spray, pathological).
- **1315 tests** (651 unit, 543 integration, 121 doc-tests).
- **38 architecture decision records** in `adr/`.
- **Full documentation** — `idea.md` (formal spec), `api.md`,
  `architecture.md`, `performance.md`, `testing.md`, `theory.md`.

[1.1.0]: https://github.com/torrust/torrust-index/compare/mudlark-v1.0.1...mudlark-v1.1.0
[1.0.1]: https://github.com/torrust/torrust-index/compare/mudlark-v1.0.0...mudlark-v1.0.1
[1.0.0]: https://github.com/torrust/torrust-index/releases/tag/mudlark-v1.0.0
