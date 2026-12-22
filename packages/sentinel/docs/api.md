# Sentinel — Public API Reference · `spec:sentinel:api-reference`

Sentinel 2.0 supports 32-bit and 64-bit targets. Its addressable graph
ceiling depends on pointer width and stored node types; construction reports
the ceiling when a requested budget exceeds it. Package suites and doctests
passed on native x86-64 GNU/Linux and an i686 GNU/Linux container with GNU C Library
2.44, in all-feature and featureless selections. Other targets have not been tested.

The definitive specification for the public surface of the `torrust-sentinel` crate. Everything listed here is intentionally public. Everything else is `pub(crate)` or private — implementation detail, subject to change without notice.

Modelled on `packages/mudlark/docs/api.md`.

---

## §1. Design Principles · `sec:sentinel:api-design-principles`

1. **Measure, don't decide.** All outputs are raw statistical quantities. The sentinel never emits threat levels, recommended actions, or policy decisions. The host reads the reports and applies its own policy.

2. **Feed-forward invariant (ADR-S-002).** The G-V Graph receives only `observe(v, 1u64)` per raw input value. Anomaly scores never flow back into the spatial layer's importance signal. The spatial layer sees pure volume counting — Δ=1 per observation. This prevents the anomaly detector from influencing its own spatial structure.

3. **Host controls temporal policy.** The sentinel never calls `decay()` automatically. The host schedules decay: when, how aggressively, and with what selectivity (§ALGO S-13.4).

4. **Adapt, don't control.** The spatial structure evolves autonomously under observation and decay. The host controls resource ceilings, temporal policy, and analysis budgets — not the structure itself.

> _Design note (why volume-only importance)._ If anomaly scores boosted importance, the affected cell would earn finer resolution, changing its statistical model, changing its scores, changing its importance — an unstable feedback loop. With Δ=1, an adversary cannot influence the spatial structure except through observation volume, which is precisely what the spatial layer is designed to handle.

---

## §2. Three-Layer Architecture · `sec:sentinel:api-three-layer-architecture`

```
Layer 1: Spatial Index (mudlark GvGraph)
         Adaptive spatial partitioning of [0, 2^N)
         Pure volume tracking (Δ = 1 per observation)
         Competitive ranking by observation volume
              │
              │ Significance ranking → top-K selection
              ▼
Layer 2: Analysis Selector
         Selects significant cells for statistical analysis
         Closes selection under spatial ancestry
              │
              │ Suffix bit vectors at every ancestor depth
              ▼
Layer 3: Analysis Engine (subspace trackers, coordination)
         Per-cell subspace models at selected and ancestor cells
         Hierarchical coordination across related cells
              │
              ▼
         BatchReport → host
```

### §2.1 Layer Responsibilities · `sec:sentinel:api-layer-responsibilities`

| Concern                                               | Owner                         |
| ----------------------------------------------------- | ----------------------------- |
| Spatial partitioning of $[0, 2^N)$                    | Spatial Layer (Layer 1)       |
| Competitive significance ranking                      | Spatial Layer — Value Tree    |
| Spatial lifecycle (split, evict, absorb, restore)     | Spatial Layer                 |
| Spatial memory (temporal decay, contour evolution)    | Spatial Layer + host policy   |
| Investment commitment (which cells receive trackers)  | Analysis Selector (Layer 2)   |
| Production selection (which invested cells score)     | Analysis Selector (Layer 2)   |
| Ancestor closure (spatial ancestry of targets)        | Analysis Selector (Layer 2)   |
| Statistical modelling within each cell                | Analysis Engine (Layer 3)     |
| Anomaly scoring (four axes)                           | Analysis Engine               |
| Drift detection (CUSUM accumulators)                  | Analysis Engine               |
| Cross-cell coordination detection                     | Analysis Engine — coordination |
| Interpretation and response                           | Host (external)               |

See §ALGO S-1.4–1.5 for the full architecture specification.

---

## §3. Crate Root Re-exports · `sec:sentinel:api-crate-root-reexports`

```rust
// Type aliases (convenience).
pub type Sentinel128 = SpectralSentinel<u128, u64, 128>;
pub type Sentinel64 = SpectralSentinel<u64, u64, 64>;

// Re-exported from mudlark for decay_subtree() handles and report boundaries.
pub use torrust_mudlark::{Endpoint, GNodeId};

// Modules are crate-private.
pub(crate) mod analysis_set;
pub(crate) mod config;
pub(crate) mod ewma;
pub(crate) mod maths;
pub(crate) mod observation;
pub(crate) mod report;
pub(crate) mod sentinel;

// Surface 1 — report/view types.
pub use report::{
    AnalysisSetSummary, AnomalyScores, AxisBaselineSnapshots,
    BaselineSnapshot, BatchReport, CellInspection, CellReport,
    ClipPressureDistribution, ContourSnapshot, CoordinationHealth,
    CoordinationReport, CusumSnapshot, GeometryDistribution,
    HealthReport, MaturityDistribution, MemberScore,
    RankDistribution, SampleScore, ScoreDistribution,
    ScoringGeometry, TrackerMaturity,
};

// Surface 2 — operational types.
pub use analysis_set::{AnalysisEntry, AnalysisSet};
pub use config::{
    ConfigError, ConfigErrors, ConfigWarning, NoiseSchedule,
    SentinelConfig,
};
pub use maths::SvdStrategy;
pub use observation::{CentredBitSource, CentredBits};
pub use sentinel::SpectralSentinel;

// Not re-exported: MIN_TRACKER_DIM (pub(crate) const).
```

The crate root re-exports nothing hidden: the list above is the whole of it. Internal machinery — EWMA state, SVD update plumbing, the per-tracker report, the tracker itself, staging, and CUSUM — lives in crate-private modules and is reachable by no path from outside the crate, so every name a consumer can write is a name the crate supports under the stability guarantee.

The type aliases wrap `SpectralSentinel<C, V, N>` for the most common domain widths:

| Alias         | $C$      | $V$    | $N$  | Use case                     |
| ------------- | -------- | ------ | ---- | ---------------------------- |
| `Sentinel128` | `u128`   | `u64`  | 128  | IPv6-class data (default)    |
| `Sentinel64`  | `u64`    | `u64`  | 64   | 64-bit domains               |

---

## §4. Surface 1 — Report Types · `sec:sentinel:api-report-types`

Lightweight, read-only **view types** — detached from the sentinel. Returned by `ingest()`. All carry `Debug`, `Clone`, `serde` (with feature).

These types carry raw statistical measurements — never opinions or recommended actions. The host reads these reports and applies its own policy.

### §4.1 Batch-level Reports · `sec:sentinel:api-batch-level-reports`

#### `BatchReport<C>` — `Clone` · `sec:sentinel:api-batch-report`

Complete statistical output from one `ingest()` call.

```rust
pub struct BatchReport<C: Copy + Debug> {
    pub cell_reports: Vec<CellReport<C>>,
    pub ancestor_reports: Vec<CellReport<C>>,
    pub coordination_reports: Vec<CoordinationReport<C>>,
    pub contour: ContourSnapshot,
    pub health: HealthReport,
    pub analysis_set_summary: AnalysisSetSummary,
    pub oldest_observation_age_micros: Option<u64>,
}
```

| Field                           | Content                                                  |
| ------------------------------- | -------------------------------------------------------- |
| `cell_reports`                  | Per-cell reports for competitive cells ($\mathcal{A}$)   |
| `ancestor_reports`              | Per-cell reports for ancestor-only cells                 |
| `coordination_reports`          | Cross-cell coordination analysis (§ALGO S-7.4)           |
| `contour`                       | Snapshot of G-V Graph spatial structure                  |
| `health`                        | Operational health snapshot                              |
| `analysis_set_summary`          | Summary of investment/producing sets                     |
| `oldest_observation_age_micros` | Age of the batch's oldest observation at report emission, in microseconds; absent where there is none |

The vector fields are ordered deterministically (ADR-S-005), but not all by the same key. `cell_reports` and `ancestor_reports` are ordered by ascending `GNodeId`: both come from one walk of the cell map, which is keyed by handle, and partitioning that walk into the competitive and ancestor-only halves preserves its order within each. `coordination_reports` is ordered by ascending depth first, and by ascending `GNodeId` only among contexts of equal depth — so the root leads rather than trails, which the emitting walk's own post-order would otherwise have produced. A consumer that assumes one handle ordering across all three, or that merges them and re-sorts on handle alone, loses the depth ordering the coordination vector carries.

`oldest_observation_age_micros` is a duration on the sentinel's own monotonic clock — stamped as the batch arrives, read off as the report is assembled — and never a wall-clock instant, so it carries no cross-machine skew. A batch arrives whole, so the single figure bounds every observation in it. `None` is reported both for a batch that carried no observations and for a payload written before the field existed: neither carries a measurement, and a zero would claim one. The field deserialises with `#[serde(default)]`, so older payloads read back unchanged. How long the host held the observations before handing them over is not included and is deliberately unmeasured (`sec:sentinel:algorithm-output-observation-age`).

### §4.2 Cell-level Reports · `sec:sentinel:api-cell-level-reports`

#### `CellReport<C>` — `Clone` · `sec:sentinel:api-cell-report`

Statistics for a single analysis cell after processing one batch.

```rust
pub struct CellReport<C: Copy + Debug> {
    pub gnode_id: GNodeId,
    pub start: C,
    pub end: Endpoint<C>,
    pub depth: u32,
    pub analysis_width: usize,
    pub is_competitive: bool,
    pub sample_count: usize,
    pub rank: usize,
    pub energy_ratio: f64,
    pub top_singular_value: f64,
    pub scores: AnomalyScores,
    pub maturity: TrackerMaturity,
    pub geometry: ScoringGeometry,
    pub per_sample: Option<Vec<SampleScore>>,
}
```

| Field               | Content                                              |
| ------------------- | ---------------------------------------------------- |
| `gnode_id`          | Arena handle of the backing G-node                   |
| `start`, `end`      | Dyadic interval `[start, end)` with tagged exclusive `Endpoint<C>` end. `AboveMax` is the finite boundary above an unsigned maximum, so `MAX` belongs to the rightmost full-width cell; `Value(MAX)` excludes it. |
| `depth`             | G-tree depth of this cell                            |
| `analysis_width`    | Suffix width: `N - depth`                            |
| `is_competitive`    | `true` if competitively selected                     |
| `sample_count`      | Observations in this batch routed to this cell       |
| `rank`              | Rank in force while this batch was scored             |
| `energy_ratio`      | Fraction of variance captured by the reported rank    |
| `top_singular_value`| Largest singular value                               |
| `scores`            | Anomaly scores along all four axes                   |
| `maturity`          | Tracker maturity (real vs noise observations)        |
| `geometry`          | Geometry of the model that scored this batch          |
| `per_sample`        | Per-sample scores (if `per_sample_scores` enabled)   |

### §4.3 Coordination Reports · `sec:sentinel:api-coordination-reports`

#### `CoordinationReport<C>` — `Clone` · `sec:sentinel:api-coordination-report`

Coordination analysis at a single G-tree internal node (§ALGO S-7.1).

The coordination tracker operates at $w = 4$, consuming running-mean-centred cell-score matrices as observations. The group consists of all competitive cells in this node's subtree that reported scores in this batch. Its `rank`, `energy_ratio`, and `geometry` describe the model that scored this batch; rank adaptation prepares the next batch.

```rust
pub struct CoordinationReport<C: Copy + Debug> {
    pub gnode_id: GNodeId,
    pub start: C,
    pub end: Endpoint<C>,
    pub depth: u32,
    pub cells_reporting: usize,
    pub rank: usize,
    pub energy_ratio: f64,
    pub top_singular_value: f64,
    pub scores: AnomalyScores,
    pub maturity: TrackerMaturity,
    pub geometry: ScoringGeometry,
    pub per_member: Option<Vec<MemberScore<C>>>,
}
```

The four anomaly axes have **second-order meaning** at coordination level:

| Meta-axis    | Detects                                          |
| ------------ | ------------------------------------------------ |
| Novelty      | A cell-score pattern the model has never seen    |
| Displacement | The overall score landscape has shifted          |
| Surprise     | A specific scoring axis is system-wide anomalous |
| Coherence    | An unusual combination of axis elevations        |

### §4.4 Anomaly Scores · `sec:sentinel:api-anomaly-scores`

#### `AnomalyScores` — `Clone` · `sec:sentinel:api-anomaly-scores-type`

The four anomaly-score axes for a batch of observations.

```rust
pub struct AnomalyScores {
    pub novelty: ScoreDistribution,
    pub displacement: ScoreDistribution,
    pub surprise: ScoreDistribution,
    pub coherence: ScoreDistribution,
}
```

| Axis         | Metric                                      | Intuition                                          |
| ------------ | ------------------------------------------- | -------------------------------------------------- |
| Novelty      | Residual energy / DOF: `‖X − X̂‖² / (dim−k)`| "How much of this is foreign?"                     |
| Displacement | `‖z‖² / (k + ‖z‖²)`, bounded in `[0, 1)`    | "How far is this from the centroid?"               |
| Surprise     | Mahalanobis / rank: `Σⱼ ((zⱼ−μⱼ)/σⱼ)² / k`  | "The shape is familiar, but magnitude is wild"     |
| Coherence    | Cross-correlation deviation                 | "Normal individually, unusual combination"         |

All axes share the same polarity: **higher values indicate greater anomalous departure**. This ensures uniform z-score interpretation.

> **Why not projection energy / "normality"?** Under the sentinel's centred binary encoding, every observation has the same L2 norm (`dim / 4`). Projection energy is therefore a perfect affine function of residual energy — it carries zero independent information. See §ALGO S-15.2.

#### `ScoreDistribution` — `Copy` · `sec:sentinel:api-score-distribution`

Summary statistics for a vector of anomaly scores.

```rust
pub struct ScoreDistribution {
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    pub max_z_score: f64,
    pub mean_z_score: f64,
    pub baseline: BaselineSnapshot,
    pub cusum: CusumSnapshot,
    pub clip_pressure: f64,
}
```

### §4.5 Baseline and CUSUM Snapshots · `sec:sentinel:api-baseline-and-cusum-snapshots`

#### `BaselineSnapshot` — `Copy` · `sec:sentinel:api-baseline-snapshot`

Frozen snapshot of an EWMA baseline at the time of scoring.

```rust
pub struct BaselineSnapshot {
    pub mean: f64,
    pub variance: f64,
}
```

#### `CusumSnapshot` — `Copy` · `sec:sentinel:api-cusum-snapshot`

Frozen snapshot of a CUSUM accumulator at scoring time.

```rust
pub struct CusumSnapshot {
    pub accumulator: f64,
    pub slow_baseline: BaselineSnapshot,
    pub steps_since_reset: u64,
}
```

### §4.6 Maturity and Geometry · `sec:sentinel:api-maturity-and-geometry`

#### `TrackerMaturity` — `Copy` · `sec:sentinel:api-tracker-maturity`

How much experience a tracker has, and how much of that is noise.

```rust
pub struct TrackerMaturity {
    pub real_observations: u64,
    pub noise_observations: u64,
    pub noise_influence: f64,
}
```

Methods: `cold() -> Self`, `total_observations() -> u64`.

#### `ScoringGeometry` — `Copy` · `sec:sentinel:api-scoring-geometry`

Geometry of the model that scored the associated batch. In a cell inspection, it describes the most recent scored batch and can differ from the current rank after adaptation.

```rust
pub struct ScoringGeometry {
    pub dim: usize,
    pub cap: usize,
    pub residual_dof: usize,
}
```

Methods: `is_novelty_saturated() -> bool`, `is_novelty_saturable() -> bool`.

### §4.7 Per-sample Scores · `sec:sentinel:api-per-sample-scores`

#### `SampleScore` — `Copy` · `sec:sentinel:api-sample-score`

Raw anomaly scores for a single observation.

```rust
pub struct SampleScore {
    pub novelty: f64,
    pub displacement: f64,
    pub surprise: f64,
    pub coherence: f64,
    pub novelty_z: f64,
    pub displacement_z: f64,
    pub surprise_z: f64,
    pub coherence_z: f64,
}
```

#### `MemberScore<C>` — `Copy` · `sec:sentinel:api-member-score`

Per-member scores at coordination level (identifies contributing cell).

### §4.8 Health and Summary Reports · `sec:sentinel:api-health-and-summary-reports`

#### `HealthReport` — `Clone` · `sec:sentinel:api-health-report`

Operational health snapshot of the entire sentinel.

```rust
pub struct HealthReport {
    pub total_g_nodes: usize,
    pub semi_internal_count: usize,
    pub active_trackers: usize,
    pub active_competitive_trackers: usize,
    pub active_ancestor_trackers: usize,
    pub active_coordination_contexts: usize,
    pub investment_set_size: usize,
    pub warming_trackers: usize,
    pub warming_competitive_targets: usize,
    pub lifetime_observations: u64,
    pub cells_tracked: usize,
    pub rank_distribution: RankDistribution,
    pub maturity_distribution: MaturityDistribution,
    pub geometry_distribution: GeometryDistribution,
    pub coordination_health: CoordinationHealth,
    pub clip_pressure_distribution: ClipPressureDistribution,
}
```

#### `AnalysisSetSummary` — `Copy` · `sec:sentinel:api-analysis-set-summary`

Summary of the analysis set at report time.

Every count and range is taken over the cells its producer describes, and the type does not fix which those are. `AnalysisSet::summary()` takes every figure over the whole selection, online or still warming — the competitive targets $\mathcal{T}$ and the investment set $\mathcal{I}$ (§ALGO S-8.1–8.2). `AnalysisSet::summary_online(online)` takes them over the selection intersected with the cells that have trackers — the producing sets $\mathcal{A}$ and $\mathcal{A}^*$ (§ALGO S-8.3) — and leaves `investment_set_size` whole, because the cells the filter would drop are precisely those already paid for and not yet producing. The summary carried inside `BatchReport` is that online reading with two fields replaced by figures the sentinel can see directly and a selection snapshot cannot: the tracker population for `investment_set_size`, and its own tally for `degenerate_cells_skipped`.

```rust
pub struct AnalysisSetSummary {
    pub competitive_size: usize,
    pub full_size: usize,
    pub investment_set_size: usize,
    pub depth_range: (u32, u32),
    pub importance_range: (f64, f64),
    pub v_depth_range: (usize, usize),
    pub degenerate_cells_skipped: usize,
}
```

#### `ContourSnapshot` — `Copy` · `sec:sentinel:api-contour-snapshot`

Snapshot of the G-V Graph's spatial contour at report time.

```rust
pub struct ContourSnapshot {
    pub plateau_count: usize,
    pub cell_count: usize,
    pub total_importance: f64,
    pub splits_since_last_report: u32,
    pub net_removals_since_last_report: u32,
}
```

### §4.9 Distribution Summaries · `sec:sentinel:api-distribution-summaries`

#### `RankDistribution` — `Copy` · `sec:sentinel:api-rank-distribution`

```rust
pub struct RankDistribution {
    pub min: usize,
    pub max: usize,
    pub mean: f64,
}
```

#### `MaturityDistribution` — `Copy` · `sec:sentinel:api-maturity-distribution`

```rust
pub struct MaturityDistribution {
    pub max_noise_influence: f64,
    pub min_noise_influence: f64,
    pub mean_noise_influence: f64,
    pub cold_trackers: usize,
}
```

#### `GeometryDistribution` — `Copy` · `sec:sentinel:api-geometry-distribution`

```rust
pub struct GeometryDistribution {
    pub novelty_saturated: usize,
    pub novelty_saturable: usize,
    pub coherence_inactive: usize,
}
```

#### `ClipPressureDistribution` — `Copy` · `sec:sentinel:api-clip-pressure-distribution`

```rust
pub struct ClipPressureDistribution {
    pub min: f64,
    pub max: f64,
    pub mean: f64,
}
```

#### `CoordinationHealth` — `Copy` · `sec:sentinel:api-coordination-health`

Health snapshot of the hierarchical coordination tier.

```rust
pub struct CoordinationHealth {
    pub active_contexts: usize,
    pub capacity: usize,
    pub rank_distribution: RankDistribution,
    pub maturity_distribution: MaturityDistribution,
    pub dim: usize,
    pub geometry_distribution: GeometryDistribution,
}
```

### §4.10 Inspection Types · `sec:sentinel:api-inspection-types`

#### `CellInspection<C>` — `Clone` · `sec:sentinel:api-cell-inspection`

Detailed snapshot of a cell's tracker state. Returned by `SpectralSentinel::inspect_cell()`. The `rank` is the current model rank for the next batch, while `geometry` describes the model that scored the most recent batch.

```rust
pub struct CellInspection<C: Copy + Debug> {
    pub gnode_id: GNodeId,
    pub start: C,
    pub end: Endpoint<C>,
    pub depth: u32,
    pub analysis_width: usize,
    pub is_competitive: bool,
    pub rank: usize,
    pub energy_ratio: f64,
    pub top_singular_value: f64,
    pub maturity: TrackerMaturity,
    pub geometry: ScoringGeometry,
    pub baselines: AxisBaselineSnapshots,
}
```

#### `AxisBaselineSnapshots` — `Copy` · `sec:sentinel:api-axis-baseline-snapshots`

Per-axis EWMA baseline snapshots for all four scoring axes.

```rust
pub struct AxisBaselineSnapshots {
    pub novelty: BaselineSnapshot,
    pub displacement: BaselineSnapshot,
    pub surprise: BaselineSnapshot,
    pub coherence: BaselineSnapshot,
}
```

---

## §5. Surface 2 — Operational Types · `sec:sentinel:api-operational-types`

### §5.1 `SentinelConfig<V>` — `Clone` · `sec:sentinel:api-sentinel-config`

Measurement parameters for the sentinel. Every field controls *how* the sentinel observes and learns, never *what it thinks* about what it sees.

```rust
pub struct SentinelConfig<V: Accumulator> {
    // ── Subspace parameters ─────────────────────────────
    pub max_rank: usize,              // Default: 16
    pub forgetting_factor: f64,       // Default: 0.99, in (0.0, 1.0)
    pub rank_update_interval: u64,    // Default: 100
    pub energy_threshold: f64,        // Default: 0.90, in (0.0, 1.0)
    pub eps: f64,                     // Default: 1e-6

    // ── CUSUM parameters ────────────────────────────────
    pub cusum_slow_decay: f64,        // Default: 0.999
    pub cusum_coord_slow_decay: f64,  // Default: 0.999
    pub cusum_allowance_sigmas: f64,  // Default: 0.5

    // ── Clip parameters ─────────────────────────────────
    pub clip_sigmas: f64,             // Default: 3.0
    pub clip_pressure_decay: f64,     // Default: 0.95

    // ── Analysis selection ──────────────────────────────
    pub analysis_k: usize,            // Default: 1024
    pub analysis_depth_cutoff: usize, // Default: 6

    // ── G-V Graph passthrough ───────────────────────────
    pub split_threshold: V,           // Default: 100
    pub d_create: u32,                // Default: 3
    pub budget: usize,                // Default: 100_000

    // ── Noise injection ─────────────────────────────────
    pub noise_schedule: NoiseSchedule,
    pub noise_batch_size: usize,      // Default: 16
    pub noise_seed: Option<u64>,      // Default: Some(42)
    pub background_warming: bool,     // Default: false

    // ── Output control ──────────────────────────────────
    pub per_sample_scores: bool,      // Default: false

    // ── SVD strategy ────────────────────────────────────
    pub svd_strategy: SvdStrategy,    // Default: Brand
}
```

#### Key field groups · `sec:sentinel:api-sentinel-config-field-groups`

**Subspace parameters** (§ALGO S-4):
- `max_rank`: Maximum basis vectors any tracker can use.
- `forgetting_factor` (λ): Exponential decay rate per tracker batch. Half-life ≈ `ln(2) / ln(1/λ)` batches.
- `rank_update_interval`: Reassess rank every N tracker batches.
- `energy_threshold` (τ): Cumulative energy threshold for rank adaptation.

**CUSUM parameters** (§ALGO S-6):
- `cusum_slow_decay` (λ_s): Slow EWMA decay for drift detection reference.
- `cusum_coord_slow_decay`: Same for coordination tier.
- `cusum_allowance_sigmas` (κ_σ): Noise allowance in slow-baseline σ units.

**G-V Graph passthrough** (§ALGO S-13.3):
- `split_threshold`: Observations before cell subdivision.
- `d_create`: Maximum V-Tree depth for new splits.
- `budget`: Hard ceiling on live G-nodes; the default 100,000 derives an operating target of 49,999. Construction refuses a request above the graph's addressable ceiling for its coordinate and value types rather than silently lowering it.

**Noise injection** (§ALGO S-11, ADR-S-015):
- `noise_schedule`: Depth-tiered warm-up schedule.
- `background_warming`: When `true`, warm-up runs on a background thread.

Methods: `validate() -> Result<(), ConfigErrors>`, `warnings() -> Vec<ConfigWarning>`, `Default`.

`warnings()` reports parameter combinations that validation accepts but that are empirically known to produce poor results; it is read once `validate()` has succeeded and refuses nothing (§7.1).

### §5.2 `NoiseSchedule` — `Clone` · `sec:sentinel:api-noise-schedule`

Depth-tiered noise injection schedule.

```rust
pub enum NoiseSchedule {
    Geometric { root: u32, decay: f64, min: u32 },
    Explicit(Vec<u32>),
}
```

| Variant    | Behaviour                                        |
| ---------- | ------------------------------------------------ |
| `Geometric`| `root × decay^depth`, floored to `min`           |
| `Explicit` | Per-depth vector; depths beyond end use last     |

Methods: `geometric(root, decay, min) -> Self`, `rounds_for_depth(depth) -> u32`, `is_disabled() -> bool`, `max_rounds() -> u32`, `Default`.

Default: `Geometric { root: 450, decay: 0.5, min: 50 }`.

### §5.3 `SpectralSentinel<C, V, N>` — Main Orchestrator · `sec:sentinel:api-spectral-sentinel`

The main orchestrator. Generic over coordinate `C`, accumulator `V`, domain width `N`.
Ingest adds one unit to the graph for each retained observation; when a stored float value reaches 2^24 for `f32` or 2^53 for `f64`, adding one no longer changes that value, so use an integer accumulator if arrival counts must remain exact beyond those thresholds.

```rust
pub struct SpectralSentinel<C, V, const N: u32>
where
    C: Coordinate + CentredBitSource,
    V: Inspectable + Attenuatable,
{
    // ... internal state ...
}
```

#### Method Index · `sec:sentinel:api-spectral-sentinel-method-index`

| Method                    | Category      | Cost                  | Description                                 |
| ------------------------- | ------------- | --------------------- | ------------------------------------------- |
| `new`                     | Construction  | Configured root noise rounds, matrix work, allocation and optional warming-worker spawn | Validated config → warmed root tracker |
| `ingest`                  | Observation   | Per-value graph routing, propagation, splitting, repair and maintenance; selection with tracker creation and, unless background warming is on, inline cell warm-up; tracker and coordination scoring, including first-use coordination warm-up; a health snapshot sharing the contour's physical G-slot scan | Batch processing, returns `BatchReport` |
| `decay`                   | Temporal      | Validated G transform and refold, whole-V refold and violation scan, plateau refolds, repair and maintenance | Global importance attenuation |
| `decay_subtree`           | Temporal      | Validated subtree transform and G refold to the root, then a whole-V refold and violation scan, plateau refolds, repair and maintenance | Subtree importance attenuation |
| `reset`                   | Lifecycle     | Worker stop and restart when configured, state replacement and configured root noise warm-up | Re-initialise to fresh state |
| `health`                  | Diagnostic    | Active cells, coordination contexts, staging and physical G slots | Operational health snapshot |
| `config`                  | Accessor      | $O(1)$                | Read-only config reference                  |
| `graph`                   | Accessor      | $O(1)$                | Read-only G-V Graph reference               |
| `analysis_set`            | Accessor      | $O(1)$                | Current analysis set                        |
| `cells_tracked`           | Accessor      | $O(1)$                | Number of active trackers                   |
| `lifetime_observations`   | Accessor      | $O(1)$                | Total real observations                     |
| `degenerate_cells_skipped`| Accessor      | $O(1)$                | Cells excluded for width < 2                |
| `cell_gnodes`             | Accessor      | $O(\Vert cells\Vert)$        | List all tracked cell handles               |
| `inspect_cell`            | Diagnostic    | $O(1)$                | Detailed cell state snapshot                |

In debug builds, or when the subscriber enables DEBUG for Mudlark, `ingest` also rebuilds the plateau reference when it reads `plateaus()` and runs post-mutation checks.

`ingest`, `decay` and `decay_subtree` retain infallible signatures but panic if Mudlark refuses or interrupts graph mutation. A refusal panics for that call; after an interruption, `graph()`, `health()` and later graph mutations panic while the owner is degraded, until `reset()` replaces it. These operational failures apply in addition to the argument-validation panics listed below.

#### `new(config: SentinelConfig<V>) -> Result<Self, ConfigErrors>` · `sec:sentinel:api-spectral-sentinel-new`

Validates the configuration, including its type-dependent graph budget ceiling, and creates the root tracker. The root tracker is automatically warmed with synthetic noise (§ALGO S-11.1). No other cells are created until the first `ingest()` call triggers analysis set computation.

#### `ingest(&mut self, values: &[C]) -> BatchReport<C>` · `sec:sentinel:api-spectral-sentinel-ingest`

Process a batch of raw coordinate observations and return a full statistical report. Each value is:
1. Fed to the G-V Graph with Δ=1 (feed-forward invariant).
2. Routed to every analysis cell whose interval contains it.
3. Encoded as centred bits and scored against learned subspaces.

Values outside the domain `[0, 2^N)` (§ALGO S-2.1) take none of those steps. Membership is decided before the spatial layer, the encoding and the routing, so such a value raises no total — neither the graph's accumulated importance nor `lifetime_observations` — moves no partition, and reaches no tracker. A batch that loses values this way emits one `tracing` warning naming how many went; the count is not part of the report, which describes the observations the sentinel made. A batch left with nothing produces an empty report.

An empty input slice produces an empty report.

Retained in-domain observations enter one bulk graph-owner operation in input order. Each inner observation completes repair and budget maintenance before the next begins; the graph becomes ready only after the graph-feeding phase succeeds. A refusal before the batch's first graph write leaves the graph ready; a refusal, interruption or unwind after that write, including after a committed prefix, retains degraded ownership. Sentinel panics on these failures. This boundary does not roll back earlier tracker promotion or cover later reconciliation and scoring; after degradation, graph-backed operations remain unavailable until `reset()` replaces the graph.

#### `decay(&mut self, attenuation: f64, q: f64)` · `sec:sentinel:api-spectral-sentinel-decay`

Apply spatial decay to the entire G-V Graph.

Parameters:
- `attenuation` — base decay factor at midpoint depth.
  - `(0, 1)`: Cold cells lose standing.
  - `> 1.0`: Hot cells reinforced (amplification).
  - `1.0`: No-op.
- `q` — depth selectivity in `[0.0, 1.0]`.
  - `0.0`: Uniform — all depths decay equally.
  - `> 0.0`: Selective — fine structure fades faster.

Panics if `attenuation < 0.0`, `q` out of range, or `NaN`.

#### `decay_subtree(&mut self, root: GNodeId, attenuation: f64, q: f64)` · `sec:sentinel:api-spectral-sentinel-decay-subtree`

Apply spatial decay to a subtree of the G-V Graph.

Use cases (§ALGO S-10.3):
- **Regime change**: Attenuate a subtree that experienced a traffic shift.
- **Suspected poisoning**: `decay_subtree(root, 0.0₊, 1.0)` is a detail flush.
- **Hot reinforcement**: `decay_subtree(root, 1.5, 0.0)` amplifies a hot subtree.

Panics if `root` is stale or parameters out of range.

#### `reset(&mut self)` · `sec:sentinel:api-spectral-sentinel-reset`

Reset the sentinel to its freshly-constructed state. Drops all cell trackers and their learned subspaces, re-initialises the G-V Graph, and zeroes all counters. Configuration is preserved.

### §5.4 `AnalysisSet<C, V>` and `AnalysisEntry<C, V>` · `sec:sentinel:api-analysis-set-and-entry`

Analysis set management (§ALGO S-8.1–8.3).

#### `AnalysisEntry<C, V>` — `Copy` · `sec:sentinel:api-analysis-entry`

A cell selected for analysis by the selector.

```rust
pub struct AnalysisEntry<C: Coordinate, V: Accumulator> {
    pub gnode: GNodeId,
    pub depth: u32,
    pub v_depth: usize,
    pub importance: V,
    pub start: C,
    pub end: Endpoint<C>,
    pub is_competitive: bool,
}
```

#### `AnalysisSet<C, V>` — `Clone` · `sec:sentinel:api-analysis-set`

The current analysis set — competitive targets $\mathcal{T}$ closed under G-tree ancestry to form the investment set $\mathcal{I}$.

```rust
pub struct AnalysisSet<C: Coordinate, V: Accumulator> {
    competitive: Vec<AnalysisEntry<C, V>>,
    full: Vec<AnalysisEntry<C, V>>,
}
```

Methods:
- `recompute<const N: u32>(graph, k, depth_cutoff) -> Self`
- `competitive() -> &[AnalysisEntry]` — ordered by importance descending
- `full() -> &[AnalysisEntry]` — ordered by `GNodeId`
- `contains(gnode: GNodeId) -> bool`
- `is_competitive(gnode: GNodeId) -> bool`
- `competitive_count() -> usize`
- `total_count() -> usize`
- `summary() -> AnalysisSetSummary` — every figure over the whole selection
- `summary_online(online: &BTreeSet<GNodeId>) -> AnalysisSetSummary` — the producing reading, as carried by `BatchReport`

#### Selection algorithm (§ALGO S-8.1) · `sec:sentinel:api-analysis-set-selection-algorithm`

1. Scan V-Tree for entries with `v_depth ≤ depth_cutoff` and `width ≥ 2`.
2. Sort by importance (descending), then by `start` (ascending) for determinism.
3. Take top-K (the competitive targets $\mathcal{T}$).
4. Close under G-tree ancestry to form $\mathcal{I}$.

The root is always an ancestor (§ALGO S-8.2), never competitive (§ALGO S-8.1).

### §5.5 `CentredBitSource` and `CentredBits` · `sec:sentinel:api-centred-bit-types`

The observation boundary: how a coordinate value becomes the vector a tracker models (§ALGO S-2.3). Both items are re-exported from the crate root and are public surface, though the `observation` module that defines them is not (§6).

#### `CentredBitSource` · `sec:sentinel:api-centred-bit-source`

Bridge trait converting a coordinate value into centred bit form. It is implemented here for `u128` and `u64`, and the set of implementations is open: a downstream coordinate type may implement it for its own width (ADR-S-018). What is not open is the width such an implementation can serve — every conversion returns a `CentredBits`, whose backing array is fixed at 128 slots, so a coordinate type wider than that has no vector to return past its first 128 bits.

```rust
pub trait CentredBitSource: Coordinate {
    fn to_centred_bits(&self, n: u32) -> CentredBits;
}
```

| Method                                     | Promise                                                                                                                                                                                                                                                                                                                                       |
| ------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `to_centred_bits(&self, n: u32)`           | Returns this value's leading bits in centred form, most significant first. `n` is a request rather than a promise: the effective width — which is also the length of the vector returned — is `n` capped at the width the implementing type holds, 128 for `u128` and 64 for `u64`. The implementation applies the cap rather than trusting the caller, so no caller can provoke a panic by asking for a width the domain does not hold; at `n = 0` the returned vector is empty. |

#### `CentredBits` — `Clone` · `sec:sentinel:api-centred-bits`

A coordinate value converted to a centred bit vector: bit `1` becomes `+0.5` and bit `0` becomes `−0.5`, so the encoded levels are symmetric about zero (§ALGO S-2.3). The backing array is fixed at 128 slots, which is the crate's coordinate-width ceiling rather than an implementation detail: a centred bit is never zero, so the slots past the vector's length stay distinguishable from data.

```rust
pub struct CentredBits {
    pub bits: [f64; 128],
    // Runtime length; private.
}
```

| Item                                       | Promise                                                                                                                                                                                                                                                                                              |
| ------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `bits`                                     | The centred values, most significant bit at index 0. Only the first `len()` entries carry a bit; the rest are zero-filled.                                                                                                                                                                            |
| `new(bits: [f64; 128], len: usize) -> Self`| Builds a vector from centred values already computed, with `len` of them meaningful — the constructor an implementation of `CentredBitSource` outside this crate returns through. Slots from `len` onward are the caller's to leave at zero. **Panics** if `len` exceeds 128, the size of the backing array. |
| `len(&self) -> usize`                      | How many of the backing array's slots carry a centred bit.                                                                                                                                                                                                                                            |
| `is_empty(&self) -> bool`                  | Whether the vector carries no bits at all — the zero-width domain, and exactly `len() == 0`.                                                                                                                                                                                                          |
| `from_u128(value: u128) -> Self`           | The full 128-bit conversion of a `u128`, identical to `value.to_centred_bits(128)`.                                                                                                                                                                                                                   |
| `suffix(&self, depth: u8) -> &[f64]`       | The bits from `depth` to `len()` — the working observation for a cell at G-tree depth `depth`, of width `len() - depth`, the leading `depth` bits being constant within that cell and already resolved by routing (§ALGO S-2.4). At depth 0 this is the whole vector; at `depth == len()` it is empty. **Panics** if `depth` exceeds `len()`. |

---

## §6. Surface 3 — Internal Machinery · `sec:sentinel:api-internal-machinery`

`pub(crate)` modules not part of the public API:

| Module                    | Contents                                              |
| ------------------------- | ----------------------------------------------------- |
| `sentinel::tracker`       | `SubspaceTracker` — SVD-based subspace model          |
| `sentinel::cusum`         | CUSUM accumulator for drift detection                 |
| `sentinel::staging`       | Deferred warm-up staging area (ADR-S-019)             |
| `sentinel::warming_thread`| Background noise injection thread (§ALGO S-11.6.8)    |
| `maths`                   | SVD (naive + Brand), matrix ops, Gamma distribution   |
| `ewma`                    | `EwmaStats` — exponential moving average with clipping|
| `observation`             | Suffix encoding. The module is crate-private, but the `CentredBits` and `CentredBitSource` it defines are re-exported at the crate root and are public surface (§5.5) |

These modules implement the internal machinery. Their interfaces may change without notice. Only types re-exported from the crate root are part of the public API.

---

## §7. Cross-Cutting Concerns · `sec:sentinel:api-cross-cutting-concerns`

### §7.1 Error Handling · `sec:sentinel:api-error-handling`

- `SentinelConfig::validate() -> Result<(), ConfigErrors>` — validates all configuration parameters.
- `SpectralSentinel::new()` propagates validation errors and refuses a budget above the graph's addressable ceiling with `BudgetAboveAddressableCeiling`. `SentinelConfig::validate()` cannot know this type-dependent ceiling.
- Mudlark graph handle queries panic when an evicted handle's generation differs from its slot; see their per-method documentation.
- `ConfigErrors` is a `Vec<ConfigError>` carrying all validation failures.
- `SentinelConfig::warnings() -> Vec<ConfigWarning>` — advisory diagnostics, read once `validate()` has succeeded. A warning refuses nothing: the configuration is valid and the engine will run on it.

#### `ConfigError` variants · `sec:sentinel:api-config-error-variants`

| Variant                              | Constraint violated                                                                                                                                              |
| ------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `MaxRankZero`                        | `max_rank` must be ≥ 1                                                                                                                                           |
| `ForgettingFactorOutOfRange`         | `forgetting_factor` must be in `(0.0, 1.0)`                                                                                                                      |
| `RankUpdateIntervalZero`             | `rank_update_interval` must be ≥ 1                                                                                                                               |
| `AnalysisKZero`                      | `analysis_k` must be ≥ 1                                                                                                                                         |
| `EnergyThresholdOutOfRange`          | `energy_threshold` must be in `(0.0, 1.0)`                                                                                                                       |
| `EpsNotFinite`                       | `eps` must be finite                                                                                                                                             |
| `EpsNotPositive`                     | `eps` must be positive; checked only once `eps` is known finite, so a non-finite value raises the variant above and not this one                                  |
| `CusumSlowDecayOutOfRange`           | `cusum_slow_decay` must be in `(0.0, 1.0)`                                                                                                                       |
| `CusumSlowDecayTooLow`               | `cusum_slow_decay` must be > `forgetting_factor`                                                                                                                 |
| `CusumCoordSlowDecayOutOfRange`      | `cusum_coord_slow_decay` must be in `(0.0, 1.0)`                                                                                                                 |
| `CusumCoordSlowDecayTooLow`          | `cusum_coord_slow_decay` must be > `forgetting_factor` — the coordination tier's slow memory is compared against the same fast memory as the per-cell tier's      |
| `CusumAllowanceNegative`             | `cusum_allowance_sigmas` must be ≥ 0                                                                                                                             |
| `ClipSigmasNotPositive`              | `clip_sigmas` must be positive                                                                                                                                   |
| `ClipPressureDecayOutOfRange`        | `clip_pressure_decay` must be in `(0.0, 1.0)`                                                                                                                    |
| `SplitThresholdNotPositive`          | `split_threshold` must compare above zero in its own type; the error carries its diagnostic `f64` reading                                                        |
| `DCreateZero`                        | `d_create` must be ≥ 1                                                                                                                                           |
| `BudgetZero`                         | `budget` must be ≥ 1                                                                                                                                             |
| `BudgetBelowThree`                   | a positive `budget` below three cannot hold the root and a split pair                                                                                           |
| `BudgetAboveAddressableCeiling`      | requested `budget` exceeds the graph's addressable hard ceiling; the error carries both values                                                                  |
| `NoiseBatchSizeZero`                 | `noise_batch_size` must be ≥ 1 while the noise schedule is enabled; a disabled schedule leaves the field unchecked                                                |
| `NoiseBatchSizeTooLarge`             | with noise enabled, the matrices one warm-up batch allocates must be representable — the bound either overflows or exceeds what the address space permits          |
| `NoiseScheduleDecayOutOfRange`       | a `Geometric` schedule's `decay` must be in `(0.0, 1.0]`; the upper bound is included, unlike the decay fields above                                              |
| `NoiseScheduleRootZero`              | a `Geometric` schedule's `root` must be non-zero where its `min` is above zero                                                                                    |
| `TrackerDimensionTooSmall`           | the coordinate width `N` must be at least the narrowest width a tracker can model. Judged at construction rather than by `validate()`: the width is a parameter of the type, which the configuration alone cannot see |
| `TrackerDimensionTooLarge`           | the coordinate width `N` must not exceed the widest width a centred bit vector can carry. Judged at construction, for the same reason                              |
| `BackgroundWarmingThreadUnavailable` | not a constraint violation: `background_warming` was asked for and the operating system refused the thread. Raised where the thread is asked for, and returned alone rather than alongside the violations above |

The enum is `#[non_exhaustive]`: each engine capability a configuration can ask for is one more way the request can be refused, so a caller matches the variants it has an opinion about and handles the rest through a wildcard arm reporting the `Display` text.

#### `ConfigWarning` variants · `sec:sentinel:api-config-warning-variants`

| Variant                     | Condition reported                                                                                                                                                                                                                                       |
| --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `NoiseScheduleInsufficient` | the noise schedule's depth-0 root is below the minimum the configured `forgetting_factor` empirically needs (§ALGO S-A.7), so baselines may not have converged by the time real observations arrive and early scores may be unreliable. Carries `root`, `recommended_root` and `lambda`, so a caller can report the gap rather than the bare fact |

Advisory diagnostics are described here, beside the errors, rather than among the configuration fields of §5.1: what a reader needs in order to act on a warning is the contrast with a refusal, not the field it happens to concern. A `ConfigError` refuses the configuration and `SpectralSentinel::new()` returns it; a `ConfigWarning` accepts the configuration and says the results may not be worth reading. The two are also read at one boundary and in one order — `validate()` first, then `warnings()` on success — so a caller writing that code finds both in one place. Unlike `ConfigError` the enum is not `#[non_exhaustive]`, so it can be matched exhaustively; a caller with no opinion about a particular advisory can report its `Display` text and carry on, since no advisory obliges it to do anything.

### §7.2 Thread Safety · `sec:sentinel:api-thread-safety`

- `SpectralSentinel` is `Send + Sync`, as required by ADR-S-005 and enforced by the crate's static assertion. The staging mutex supports this contract: `Mutex<T>` is `Sync` when `T` is `Send`.
- Ingestion requires exclusive access through `&mut self`; sharing an engine for ingestion therefore requires external synchronisation, such as `Arc<Mutex<_>>`.
- `BatchReport` and all report types are `Send + Sync`.
- Background warming thread (when `background_warming = true`) runs independently without blocking `ingest()`.

### §7.3 Feature Gates · `sec:sentinel:api-feature-gates`

| Feature | Default | Effect                                      |
| ------- | ------- | ------------------------------------------- |
| `serde` | off     | `Serialize`/`Deserialize` on config + reports |

### §7.4 Serde · `sec:sentinel:api-serde`

All Surface 1 report types carry conditional serde derives. Config types (`SentinelConfig`, `NoiseSchedule`) likewise. Every field survives a round trip, but a text format can change the last digit of a float: JSON can return a value one unit in the last place away.

Serde bounds:
- `BatchReport<C>`, `CellReport<C>`, etc.: `C: Serialize + DeserializeOwned`
- `SentinelConfig<V>`: `V: Serialize + DeserializeOwned`

### §7.5 Determinism (ADR-S-005) · `sec:sentinel:api-determinism`

Output *ordering* is deterministic given the same inputs and configuration. Output *values* are deterministic as well with `background_warming` disabled and on a fixed build — one target and one set of dependency versions:
- `BTreeMap` iteration order for cell/coordination maps.
- Tie-breaking by `start` (ascending) in competitive selection.
- Fixed `noise_seed` for reproducible warm-up, within that scope.

Under background warming the same seed and the same traffic still give the same graph, the same investment set and the same report order (§4.1), but neither the baselines a tracker starts from nor the ingest cycle on which it first scores: the warming worker draws from its own generator and takes whichever staged cell leads on volume when it looks. A caller diffing two runs against each other holds the flag off, or compares converged state rather than cycle-by-cycle output.

---

## §8. Cross-References · `sec:sentinel:api-cross-references`

| Target                | Format               | Example                      |
| --------------------- | -------------------- | ---------------------------- |
| algorithm.md sections | `§ALGO S-N.M`        | `§ALGO S-9.1`                |
| mudlark api.md        | `§API M-N`           | `§API M-4.1` (Cell)          |
| mudlark idea.md       | `§IDEA M-N`          | `§IDEA M-5.5`                |
| sentinel ADRs         | `ADR-S-NNN`          | `ADR-S-002` (feed-forward)   |
| mudlark ADRs          | `ADR-M-NNN`          | `ADR-M-040` (GNodeId)        |
