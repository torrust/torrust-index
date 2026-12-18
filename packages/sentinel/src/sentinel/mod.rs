// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! The sentinel engine — orchestration, tracking, and drift detection.
//!
//! This module contains the core [`SpectralSentinel`] orchestrator and
//! its internal machinery.  Only the orchestrator is part of the public
//! API; the subspace tracker and CUSUM accumulator are implementation
//! details.
//!
//! # Automatic noise injection (§ALGO S-11, §ALGO S-11.6)
//!
//! Every newly created tracker is automatically warmed with synthetic
//! noise before it receives any real observations. The root tracker
//! is warmed at construction; cells created during investment set
//! reconciliation (§ALGO S-8.5) are enqueued into a **staging area**
//! for deferred warm-up (§ALGO S-11.6). When `background_warming` is
//! enabled, a background thread drains the staging area asynchronously;
//! otherwise warm-up runs synchronously within `reconcile_analysis_set()`.
//! Warming cells hold **investment slots** in $\mathcal{I}$ but not
//! **production slots** in $\mathcal{A}$ (ADR-S-019).
//! Coordination contexts are warmed via Gamma-sampled synthetic
//! score vectors (§ALGO S-11.7.2). No manual injection API exists — the
//! sentinel owns the injection lifecycle entirely (ADR-S-007).
//!
//! # Quick start
//!
//! ```
//! use torrust_sentinel::SentinelConfig;
//! use torrust_sentinel::Sentinel128;
//!
//! let cfg = SentinelConfig::<u64> {
//!     analysis_k: 4,
//!     ..SentinelConfig::default()
//! };
//! // Root tracker is auto-warmed at construction.
//! let mut sentinel = Sentinel128::new(cfg).unwrap();
//!
//! let values: Vec<u128> = vec![
//!     0xF000_0000_0000_0000_0000_0000_0000_0001,
//!     0xF000_0000_0000_0000_0000_0000_0000_0002,
//!     0x1000_0000_0000_0000_0000_0000_0000_0003,
//! ];
//! let report = sentinel.ingest(&values);
//!
//! // Root cell always receives all observations (as an ancestor).
//! assert!(!report.ancestor_reports.is_empty());
//! ```
//!
//! # Test index
//!
//! | Test | Area | Claim |
//! |------|------|-------|
//! | [`a_scoreless_coordination_pass_keeps_contexts_while_membership_stands`] | coordination | A coordination pass with no cell scores fires no context, but it preserves every context whose two subtrees still contain online competitive cells. Learned coordination state belongs to that membership and survives a quiet batch. |
//! | [`a_one_sided_scoring_pass_keeps_the_membership_context`] | coordination | When only one region contributes a score, the shared context does not fire but remains allocated because the competitive member in the quiet subtree is still online. A later two-sided batch resumes the same learned context instead of warming a replacement. |
//! | [`a_context_is_destroyed_when_a_subtree_leaves_membership`] | coordination | A context is destroyed as soon as one of its subtrees contains no online competitive member. Retention follows the group that owns the learned state, so a topology that no longer represents that group cannot keep its tracker. |
//! | [`interrupted_graph_refuses_sentinel_reads_and_ingest`] | ownership | A committed graph unwind withholds the read borrow and makes later ingestion panic. |
//! | [`active_counts_exclude_cells_still_warming`] | health | The active tracker counts describe the cells that are online, not the cells the selector has decided to pay for. The two differ whenever a cell is still warming: the selection names it, but it has no tracker yet and cannot have produced anything, so counting it active reports a cell as working for as many batches as its warm-up lasts. Reading the figures from the selection made that the normal case under background warming, where the drain no longer happens inside the ingest that created the cell. |
//! | [`the_semi_internal_count_follows_the_graph`] | health | The semi-internal count is read from the graph rather than left at a constant. Semi-internal nodes are a reachable state — an eviction that takes one child of a pair leaves the parent with a single subdivided half — and they sit on the contour, so a figure fixed at zero is wrong exactly when the structure is being reshaped, which is when a reader would look at it. |

pub mod cusum;
pub mod staging;
pub mod tracker;
pub mod warming_thread;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use rand::rngs::SmallRng;
use rand::{RngExt, SeedableRng};
use rand_distr::{Distribution, Gamma};
use torrust_mudlark::{
    AddressableCapacity, CheckedConfig, Coordinate, CreationDepth, Endpoint, GNodeId, GraphOwner, GvGraph, Inspectable,
    NodeBudget, OwnerMutationError, SplitThreshold, StructuralMutationCounts,
};

use self::tracker::SubspaceTracker;
use crate::{
    AnalysisSet, AxisBaselineSnapshots, BatchReport, CellInspection, CellReport, CentredBits, ClipPressureDistribution,
    ConfigError, ConfigErrors, ContourSnapshot, CoordinationHealth, CoordinationReport, GeometryDistribution, HealthReport,
    MaturityDistribution, MemberScore, RankDistribution, SentinelConfig,
};

// ─── Internal state types ───────────────────────────────────

/// Convert an operational graph failure at Sentinel's infallible boundary.
///
/// # Panics
///
/// Panics with the operation's message when Mudlark refuses or interrupts it.
fn finish_graph_mutation(result: Result<(), OwnerMutationError>, message: &'static str) {
    result.expect(message);
}

/// Per-cell analysis state.
///
/// Each cell in the investment set $\mathcal{I}$ owns a single
/// `SubspaceTracker` operating on suffix bits at the cell's G-tree
/// depth. The root cell ($d = 0$) has `width = 128`; a cell at
/// depth $d$ has `width = 128 - d`.
///
/// Online cells (the producing sets $\mathcal{A}$/$\mathcal{A}^*$)
/// receive real observations; warming cells receive only synthetic
/// noise (ADR-S-019).
pub struct CellState<C: Coordinate> {
    /// The subspace tracker for this cell.
    pub tracker: SubspaceTracker,

    /// G-tree depth of this cell.
    pub depth: u32,

    /// Suffix width: `128 - depth`. Cached for convenience.
    pub width: usize,

    /// Lower bound of the scoring interval (inclusive).
    ///
    /// This is the backing G-node's exact lower bound, including at full width.
    pub start: C,

    /// Tagged exclusive upper bound of the scoring interval.
    pub end: Endpoint<C>,

    /// Whether this cell is competitively selected (vs ancestor-only).
    pub is_competitive: bool,
}

/// Per-G-node coordination state (§ALGO S-7.1).
///
/// Active while both subtrees of this G-node contain online competitive
/// cells. A context fires only when both subtrees also contribute scores
/// in the current batch.
struct CoordContext {
    /// Subspace tracker at w = 4, using `cusum_coord_slow_decay`.
    tracker: SubspaceTracker,

    /// Running EWMA mean of the 4D cell-score input vectors (§ALGO S-7.3).
    /// Used for centring before feeding the coordination tracker.
    running_mean: [f64; 4],

    /// Whether the running mean has been initialised with at least
    /// one batch. Cold-start: first batch sets
    /// `running_mean = colmeans(O_g)` (§ALGO S-7.3).
    warm: bool,
}

// ─── SpectralSentinel ───────────────────────────────────────

/// Hierarchical online subspace anomaly detector.
///
/// The sentinel maintains one `SubspaceTracker` per analysis cell
/// in the full analysis set. Cells are selected by the analysis
/// selector (§ALGO S-8.1) from the G-V Graph's V-Tree.
///
/// A second tier of coordination trackers — one per active G-tree
/// internal node whose subtrees both contribute competitive cells —
/// analyses cross-cell score patterns for coordinated anomalies
/// (§ALGO S-7.1).
///
/// # Design principle
///
/// **The sentinel measures; the host decides.**
///
/// [`ingest`](Self::ingest) returns a [`BatchReport`] containing raw
/// statistical measurements. The host reads the report and applies
/// its own policy to decide what (if anything) to do.
///
/// **Feed-forward invariant (ADR-S-002).** The G-V Graph receives
/// only `observe(v, 1u64)` per raw input value during `ingest()`.
/// Anomaly scores and derived signals never flow back into the
/// graph's importance accounting. The host controls temporal policy
/// via `decay()`; the analysis tier has no influence on spatial
/// resolution.
pub struct SpectralSentinel<C, V, const N: u32>
where
    C: Coordinate + crate::CentredBitSource,
    V: Inspectable + torrust_mudlark::Attenuatable,
{
    config: SentinelConfig<V>,

    /// The G-V Graph spatial substrate (§ALGO S-3.2).
    ///
    /// Owns the adaptive spatial partition of the observation domain.
    graph: GraphOwner<C, V, N>,

    /// Per-cell analysis state, keyed by `GNodeId`.
    ///
    /// `BTreeMap` for deterministic iteration order (ADR-S-005).
    /// Contains one entry per **online** cell in the producing full
    /// set $\mathcal{A}^*$. Warming cells are in the staging area
    /// (ADR-S-019).
    cells: BTreeMap<GNodeId, CellState<C>>,

    /// The current analysis set (competitive + ancestors).
    ///
    /// Recomputed after every observation pass (ADR-S-006).
    analysis_set: AnalysisSet<C, V>,

    /// The root tracker's `GNodeId`. Cached for fast access.
    /// Permanent — never destroyed (§ALGO S-8.4).
    root_gnode: GNodeId,

    /// Per-G-node coordination contexts (§ALGO S-7.1).
    ///
    /// Keyed by `GNodeId` of internal G-nodes whose subtrees
    /// contain competitive cells in both left and right branches.
    /// `BTreeMap` for deterministic iteration order (ADR-S-005).
    coordination: BTreeMap<GNodeId, CoordContext>,

    /// Monotonically increasing counter, incremented once per
    /// `ingest` call.
    batch_counter: u64,

    /// Total real (non-noise) observations across the sentinel's
    /// lifetime.
    lifetime_observations: u64,

    /// Number of G-tree nodes excluded while producing the current analysis-set snapshot because their suffix width was below `MIN_TRACKER_DIM` (ADR-S-011).
    degenerate_cells_skipped: usize,

    /// Persistent RNG for noise injection (§ALGO S-11.1).
    noise_rng: SmallRng,

    /// Staging area for cells undergoing deferred noise warm-up
    /// (§ALGO S-11.6).
    staging: Arc<Mutex<staging::StagingArea<C>>>,

    /// Handle to the background warming thread (Step 3).
    warming_thread: Option<warming_thread::WarmingThreadHandle<C>>,

    /// Spatial mutation totals at the previous report boundary.
    ///
    /// Construction and graph replacement snapshot the new graph immediately,
    /// so a report never attributes replacement to the reporting interval.
    prev_structural_mutation_counts: StructuralMutationCounts,
}

impl<C, V, const N: u32> SpectralSentinel<C, V, N>
where
    C: Coordinate + crate::CentredBitSource,
    V: Inspectable + torrust_mudlark::Attenuatable,
{
    /// Convert a validated Sentinel configuration into checked spatial inputs.
    ///
    /// # Panics
    ///
    /// Panics only if checked graph construction refuses a configuration
    /// accepted by Sentinel or `NodeBudget::explicit` clamps it. [`new`](Self::new)
    /// refuses a budget above the same addressable ceiling before this
    /// conversion, and reset reuses that validated configuration.
    fn checked_graph_config(config: &SentinelConfig<V>) -> CheckedConfig<C, V, N> {
        let threshold = SplitThreshold::new(config.split_threshold).expect("validated split threshold");
        let requested = u64::try_from(config.budget).unwrap_or(u64::MAX);
        let report = NodeBudget::explicit(requested, AddressableCapacity::for_graph::<C, V>()).expect("validated hard ceiling");
        assert!(!report.clamped(), "validated hard ceiling must not be clamped");
        let hard = report.budget();
        CheckedConfig::new(threshold, CreationDepth::new(config.d_create), Some(hard), None)
            .expect("validated spatial configuration")
    }

    /// Create a new sentinel with the given configuration.
    ///
    /// Validates the configuration and creates the root tracker.
    /// No other cells are created until the first
    /// [`ingest`](Self::ingest) call triggers analysis set computation.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigErrors`] if the
    /// configuration violates any invariant (see
    /// [`SentinelConfig::validate`]), or if the coordinate width `N` lies
    /// outside the range the observation path can model — narrower than the
    /// smallest dimension a subspace tracker can work in, or wider than the
    /// centred bit vector that feeds it can carry. Every such fault is
    /// collected in one pass. A requested budget above Mudlark's addressable
    /// hard ceiling for `C` and `V` returns `BudgetAboveAddressableCeiling`
    /// with both values in that same pass. The graph type separately enforces
    /// `N <= C::BITS` at compile time; that type-level relationship can never
    /// reach this runtime error channel.
    ///
    /// Also returns [`ConfigErrors`] when the configuration asked for
    /// background warming and the environment refused the thread it runs on.
    /// That fault arrives alone rather than among the others: the thread is
    /// requested only once the configuration has been accepted, so by the
    /// time it can be refused there is nothing left to collect it with.
    ///
    /// # Panics
    ///
    /// Panics only if checked construction unexpectedly has no ready graph,
    /// which [`GraphOwner::from_checked`] cannot arrange.
    pub fn new(config: SentinelConfig<V>) -> Result<Self, ConfigErrors> {
        // The root tracker spans the whole coordinate width, so a width the
        // tracker cannot model is refused here rather than left to build a
        // root whose lone basis vector spans its own space and therefore
        // reports no novelty at all. The same holds at the other end: the
        // bridge that turns a coordinate into centred bits is open to a
        // coordinate type of any width, and the spatial layer asks only that
        // the width fit that type, so a wider type with a wider N would build
        // trackers of that width over a vector that can never carry it — the
        // dimensions past the vector's end arriving as zeros, which centred
        // bits never are, and being modelled as though the stream had
        // produced them. This is the only place either bound can be judged:
        // the width is a parameter of the type, not a field of the
        // configuration, so validation of the configuration alone can never
        // see it. The graph constructor separately enforces N <=
        // C::BITS at compile time, so it is not a runtime validation case.
        let mut errors = Vec::new();
        if (N as usize) < crate::MIN_TRACKER_DIM {
            errors.push(ConfigError::TrackerDimensionTooSmall {
                width: N,
                minimum: crate::MIN_TRACKER_DIM,
            });
        }
        if (N as usize) > crate::MAX_TRACKER_DIM {
            errors.push(ConfigError::TrackerDimensionTooLarge {
                width: N,
                maximum: crate::MAX_TRACKER_DIM,
            });
        }
        if let Err(ConfigErrors(config_errors)) = config.validate() {
            errors.extend(config_errors);
        }
        let capacity = AddressableCapacity::for_graph::<C, V>();
        let ceiling = capacity.maximum_ceiling();
        if config.budget > ceiling as usize {
            errors.push(ConfigError::BudgetAboveAddressableCeiling {
                requested: config.budget,
                ceiling,
            });
        }
        if !errors.is_empty() {
            return Err(ConfigErrors(errors));
        }

        // ── G-V Graph construction ──────────────────────
        let graph = GraphOwner::from_checked(Self::checked_graph_config(&config));

        // ── Persistent RNG (§ALGO S-11.1) ─────────────────
        let mut noise_rng = config
            .noise_seed
            .map_or_else(|| SmallRng::from_rng(&mut rand::rng()), SmallRng::seed_from_u64);

        // ── Root tracker (permanent, §ALGO S-8.4) ─────────
        let root_gnode = graph.ready().expect("constructed graph is ready").g_root();
        let mut root_cell = CellState {
            tracker: SubspaceTracker::new(N as usize, &config, config.cusum_slow_decay),
            depth: 0,
            width: N as usize,
            start: C::zero(),
            end: C::domain_end(N),
            is_competitive: false,
        };

        // Auto noise injection on root tracker (§ALGO S-11.1).
        let root_rounds = config.noise_schedule.rounds_for_depth(0);
        if root_rounds > 0 {
            inject_noise_into_cell(&mut root_cell, root_rounds as usize, config.noise_batch_size, &mut noise_rng);
        }

        let mut cells = BTreeMap::new();
        cells.insert(root_gnode, root_cell);

        // ── Initial analysis set (just root) ────────────
        let analysis_set = AnalysisSet::recompute::<N>(
            graph.ready().expect("constructed graph is ready"),
            config.analysis_k,
            config.analysis_depth_cutoff,
        );

        let staging = Arc::new(Mutex::new(staging::StagingArea::<C>::new()));

        // ── Background warming thread (Step 3) ─────────
        //
        // A refused thread is reported rather than raised. Construction is
        // the one place in this engine's life where the caller is still
        // holding an error channel, and the alternative — aborting the
        // process the sentinel was built to protect, over a resource limit
        // that has nothing to do with the configuration's correctness — is
        // exactly what the crate's policy on panics reserves for programmer
        // error. Degrading quietly to synchronous warming is not open here
        // either: a caller that can be told what it got should be.
        let warming_thread = if config.background_warming {
            match warming_thread::WarmingThreadHandle::<C>::spawn(&staging, config.noise_batch_size, config.noise_seed) {
                Ok(handle) => Some(handle),
                Err(refusal) => {
                    return Err(ConfigErrors(vec![ConfigError::BackgroundWarmingThreadUnavailable {
                        reason: refusal.to_string(),
                    }]));
                }
            }
        } else {
            None
        };

        let init_structural_mutation_counts = graph
            .ready()
            .expect("constructed graph is ready")
            .structural_mutation_counts();

        Ok(Self {
            config,
            graph,
            cells,
            analysis_set,
            root_gnode,
            coordination: BTreeMap::new(),
            batch_counter: 0,
            lifetime_observations: 0,
            degenerate_cells_skipped: 0,
            noise_rng,
            staging,
            warming_thread,
            prev_structural_mutation_counts: init_structural_mutation_counts,
        })
    }

    /// Process a batch of coordinate observations and return a full statistical report.
    ///
    /// Each value is fed to the G-V Graph, then routed to every
    /// analysis cell whose interval contains it. Multi-scale delivery
    /// ensures ancestor cells also receive the observation (§ALGO S-9.3).
    ///
    /// The domain is `[0, 2^N)` (§ALGO S-2.1). A value outside it is not an
    /// observation of this sentinel's domain and is dropped here, before the
    /// spatial layer, the encoding and the routing: it raises no total, moves
    /// no partition and reaches no tracker. A batch that loses values this way
    /// emits one warning naming how many went; a batch with nothing left
    /// produces an empty report.
    ///
    /// An empty input slice produces an empty report.
    ///
    /// Retained in-domain observations enter one owner operation. Each
    /// observation completes graph repair and budget maintenance before the
    /// next begins, and ready ownership is published only after graph feeding
    /// succeeds. A refusal before the batch's first graph write leaves the
    /// graph ready; a refusal, interruption or unwind after that write,
    /// including after a committed prefix, retains degraded ownership. This
    /// boundary covers graph feeding, not earlier tracker promotion or later
    /// reconciliation and scoring.
    ///
    /// # Panics
    ///
    /// Panics if the internal staging mutex is poisoned.
    /// Panics if Mudlark refuses or interrupts an observation. After an
    /// interrupted graph mutation, later ingestion also panics because the
    /// graph remains degraded until `reset()` replaces it.
    pub fn ingest(&mut self, values: &[C]) -> BatchReport<C> {
        // ── Arrival stamp (§ALGO S-14.1) ──────────────────
        // The batch arrives whole at this call boundary, so this one
        // instant is the arrival of every observation in it — the
        // oldest included. It is taken first, ahead of the domain
        // decision below, because that decision is work this call does
        // on the batch: stamped after it, the age would leave the
        // filtering pass out and report a figure short of the
        // boundary-to-emission interval §ALGO S-14.1.1 promises. A
        // batch the decision empties returns before the stamp is read,
        // spending one clock read and reporting no age at all; on
        // every other path it is read back at emission and reported as
        // the batch's age. The clock is the sentinel's own monotonic
        // one and is never compared with anybody else's, which is what
        // keeps the figure free of skew.
        let batch_arrival = Instant::now();

        // ── The domain decision (§ALGO S-2.1) ───────────
        // Taken once, here, because the three layers below read a value
        // differently and none of them can be the place that decides. The
        // spatial layer routes by comparison against interval midpoints, so a
        // coordinate at or above the domain's exclusive bound goes rightward
        // at every level and accumulates in the topmost terminal, one below
        // the origin goes leftward at every level and accumulates in the
        // bottom-most, and one that compares false against every midpoint, as
        // a NaN does, accumulates in the topmost with the first; no terminal's
        // interval contains any of them. The encoder reads the low N bits, so
        // it would present such a value as the in-domain value it is congruent
        // to (§ALGO S-2.3). The interval scan in `route_and_score`, meanwhile,
        // matches no cell at all, not even the root, so no tracker is shown
        // it. Whichever layer were left to its own reading, the counts would
        // part: the lifetime total would record an arrival that the trackers
        // never saw, which is the divergence the mandatory delivery of
        // §ALGO S-9.3 exists to rule out.
        let retained = Self::retain_in_domain(values);
        let values: &[C] = retained.as_deref().unwrap_or(values);

        // ── Early return on empty input ─────────────────
        // A batch left empty by the domain decision arrives here too, and is
        // the same non-event as a batch that was empty on arrival.
        if values.is_empty() {
            return self.empty_report();
        }

        // ── Observation algorithm ──────────────────────
        // Steps 0–6 correspond to §ALGO S-9.1.
        // The implementation reorders Step 1 (encoding) to just
        // before Step 4 (scoring), since the spatial layer routes
        // on raw coordinates and does not need centred bits.

        // ── Step 0: Promote ready cells (§ALGO S-11.6.3) ────
        // Cells that completed background warm-up since the last
        // ingest are moved into the live cells map. In the
        // synchronous transitional version (Step 2) this promotes
        // cells from the drain at the end of reconcile_analysis_set();
        // once the background thread is introduced (Step 3) it will
        // catch cells that finished between ingest calls.
        self.promote_ready_cells();

        // ── Step 2: G-V Graph observation (§ALGO S-3.3) ───
        // [Step 1 (encoding) deferred to just before scoring.]
        let unit_delta = V::from_f64(1.0);

        #[cfg(debug_assertions)]
        let pre_observe_sum = self.graph().total_sum();

        finish_graph_mutation(
            self.graph
                .extend_observations(values.iter().copied().map(|value| (value, unit_delta))),
            "sentinel observation completes",
        );

        #[cfg(debug_assertions)]
        {
            // Compare in the accumulator's own domain rather than through a
            // floating-point projection. The projection is lossy by its own
            // documentation, and past the point where the spacing between
            // representable values exceeds one it cannot express a difference
            // of a single observation at all: an exactly correct total then
            // lands more than the tolerance away from its projected
            // expectation, and the assertion fires on arithmetic that was
            // never wrong. Adding the unit delta once per observation
            // reproduces exactly what the bulk operation above added, so the
            // comparison is against the accumulator's own notion of the sum.
            let expected_sum = values.iter().fold(pre_observe_sum, |acc, _| acc.add(unit_delta));
            let actual_sum = self.graph().total_sum();
            debug_assert!(
                actual_sum == expected_sum,
                "feed-forward invariant violated: total_sum should increase by exactly n"
            );
        }

        // ── Step 3: Analysis set reconciliation ─────────
        self.reconcile_analysis_set();

        // ── Steps 1+4: Encode and route/score ───────────
        let centred: Vec<CentredBits> = values.iter().map(|v| CentredBits::from_coord(v, N)).collect();
        let cell_reports = self.route_and_score(values, &centred);

        // ── Step 5: Coordination tier (§ALGO S-7.4) ───────
        let cell_scores = Self::assemble_cell_scores(&cell_reports);
        let coordination_reports = self.propagate_coordination_from_root(&cell_scores);

        // ── Step 6: Assemble report ─────────────────────
        self.batch_counter += 1;

        let count = values.len() as u64;
        self.lifetime_observations += count;

        // ── (Step 6 continued: report assembly) ──────────
        let (competitive, ancestors): (Vec<_>, Vec<_>) = cell_reports.into_iter().partition(|r| r.is_competitive);

        let (splits, net_removals, terminal_count) = self.take_structural_mutation_counts();
        let semi_internal_count = self.graph().semi_internal_count() as usize;

        let contour = ContourSnapshot {
            plateau_count: self.graph().plateaus().len(),
            cell_count: terminal_count as usize + semi_internal_count,
            total_importance: self.graph().total_sum().to_f64_approx(),
            splits_since_last_report: splits,
            net_removals_since_last_report: net_removals,
        };

        let online: BTreeSet<GNodeId> = self.cells.keys().copied().collect();
        let mut analysis_set_summary = self.analysis_set.summary_online(&online);
        analysis_set_summary.degenerate_cells_skipped = self.degenerate_cells_skipped;
        // Investment set = online cells + warming cells (ADR-S-019). The
        // selection snapshot reports the size of the selection, which is all
        // it can see; what is written here is the tracker population itself,
        // which is what the report's field names. The two readings part
        // wherever a tracker outlives its cell's membership of the selection,
        // and the population is the one that is being paid for.
        let warming_count = self.staging.lock().expect("staging mutex poisoned").total_count();
        analysis_set_summary.investment_set_size = self.cells.len() + warming_count;

        BatchReport {
            cell_reports: competitive,
            ancestor_reports: ancestors,
            coordination_reports,
            contour,
            health: self.health_with_semi_internal_count(semi_internal_count),
            analysis_set_summary,
            // Read last, so the age covers every part of the work this
            // call did on the batch, the health snapshot included.
            // Saturates rather than wrapping; the ceiling is hundreds
            // of thousands of years away.
            oldest_observation_age_micros: Some(u64::try_from(batch_arrival.elapsed().as_micros()).unwrap_or(u64::MAX)),
        }
    }

    /// Whether a coordinate belongs to the spatial domain.
    ///
    /// This single comparison is the admission decision for the graph,
    /// encoder and tracker scan. Every admitted value reaches the graph,
    /// belongs to the root's exact interval, and is delivered to each
    /// selected containing cell. Rejecting a value here keeps the graph
    /// total, lifetime count and tracker delivery in agreement.
    fn in_domain(value: C) -> bool {
        C::domain_end(N).contains_from(C::zero(), value)
    }

    /// The batch restricted to the domain, or `None` when it is already the
    /// whole batch.
    ///
    /// Returning the borrowed case as `None` keeps the ordinary batch — every
    /// value in the domain, which is every batch of unsigned coordinates at a
    /// width that fills the coordinate type — from being copied on the
    /// observation path.
    fn retain_in_domain(values: &[C]) -> Option<Vec<C>> {
        if values.iter().all(|&value| Self::in_domain(value)) {
            return None;
        }

        let retained: Vec<C> = values.iter().copied().filter(|&value| Self::in_domain(value)).collect();
        tracing::warn!(
            dropped = values.len() - retained.len(),
            batch = values.len(),
            width = N,
            "coordinates outside the domain were dropped: they are counted in no total and reach no tracker"
        );
        Some(retained)
    }

    /// Produce an operational health snapshot of the sentinel.
    ///
    /// Summarises rank distribution and maturity across all active
    /// trackers. Useful for dashboards.
    ///
    /// # Panics
    ///
    /// Panics if the internal staging mutex is poisoned.
    /// Panics if an earlier graph mutation was interrupted and the caller
    /// retained this sentinel by catching the unwind. The graph remains
    /// degraded until `reset()` replaces it.
    #[must_use]
    pub fn health(&self) -> HealthReport {
        self.health_with_semi_internal_count(self.graph().semi_internal_count() as usize)
    }

    /// Assemble health from a semi-internal count read at the caller's graph state.
    #[allow(clippy::too_many_lines)]
    fn health_with_semi_internal_count(&self, semi_internal_count: usize) -> HealthReport {
        // The producing sets are the online ones. The analysis set is the
        // investment set: it names every cell the selector has decided to pay
        // for, including those still warming in staging, which have no tracker
        // yet and cannot have produced anything. Reading the counts from it
        // reported a cell as active for as many batches as its warm-up took.
        // The cells map holds exactly the cells that are online, and each
        // carries the competitive flag the last reconciliation gave it.
        let active_trackers = self.cells.len();
        let competitive_count = self.cells.values().filter(|cell| cell.is_competitive).count();
        let ancestor_count = self
            .cells
            .iter()
            .filter(|&(&gnode, cell)| !cell.is_competitive && gnode != self.root_gnode)
            .count();
        let coord_health = self.coordination_health();

        // Query staging area for investment/warming counts (ADR-S-019).
        let (warming_total, warming_competitive) = {
            let staging = self.staging.lock().expect("staging mutex poisoned");
            (staging.total_count(), staging.warming_competitive_count())
        };
        let investment_set_size = active_trackers + warming_total;

        if active_trackers == 0 {
            return HealthReport {
                total_g_nodes: self.graph().node_count() as usize,
                semi_internal_count,
                active_trackers: 0,
                active_competitive_trackers: 0,
                active_ancestor_trackers: 0,
                active_coordination_contexts: 0,
                investment_set_size,
                warming_trackers: warming_total,
                warming_competitive_targets: warming_competitive,
                lifetime_observations: self.lifetime_observations,
                cells_tracked: 0,
                rank_distribution: RankDistribution {
                    min: 0,
                    max: 0,
                    mean: 0.0,
                },
                maturity_distribution: MaturityDistribution {
                    max_noise_influence: 0.0,
                    min_noise_influence: 0.0,
                    mean_noise_influence: 0.0,
                    cold_trackers: 0,
                },
                geometry_distribution: GeometryDistribution {
                    novelty_saturated: 0,
                    novelty_saturable: 0,
                    coherence_inactive: 0,
                },
                coordination_health: coord_health,
                clip_pressure_distribution: ClipPressureDistribution {
                    min: 0.0,
                    max: 0.0,
                    mean: 0.0,
                },
            };
        }

        let mut rank_min = usize::MAX;
        let mut rank_max = 0_usize;
        let mut rank_sum = 0_u64;

        let mut ni_min = f64::INFINITY;
        let mut ni_max = f64::NEG_INFINITY;
        let mut ni_sum = 0.0_f64;
        let mut cold = 0_usize;

        let mut geo_saturated = 0_usize;
        let mut geo_saturable = 0_usize;
        let mut geo_coh_inactive = 0_usize;

        let mut cp_min = f64::INFINITY;
        let mut cp_max = f64::NEG_INFINITY;
        let mut cp_sum = 0.0_f64;
        let mut cp_count = 0_u64;

        for cell in self.cells.values() {
            let tracker = &cell.tracker;
            let r = tracker.rank();
            rank_min = rank_min.min(r);
            rank_max = rank_max.max(r);
            rank_sum += r as u64;

            let m = tracker.maturity();
            ni_min = ni_min.min(m.noise_influence);
            ni_max = ni_max.max(m.noise_influence);
            ni_sum += m.noise_influence;
            if m.real_observations == 0 {
                cold += 1;
            }

            let g = tracker.scoring_geometry();
            if g.is_novelty_saturated() {
                geo_saturated += 1;
            }
            if g.is_novelty_saturable() {
                geo_saturable += 1;
            }
            if r < 2 {
                geo_coh_inactive += 1;
            }

            for cp in cell.tracker.clip_pressures() {
                cp_min = cp_min.min(cp);
                cp_max = cp_max.max(cp);
                cp_sum += cp;
                cp_count += 1;
            }
        }

        #[allow(clippy::cast_precision_loss)]
        let n = active_trackers as f64;

        #[allow(clippy::cast_precision_loss)]
        let rank_mean = rank_sum as f64 / n;

        HealthReport {
            total_g_nodes: self.graph().node_count() as usize,
            semi_internal_count,
            active_trackers,
            active_competitive_trackers: competitive_count,
            active_ancestor_trackers: ancestor_count,
            active_coordination_contexts: self.coordination.len(),
            investment_set_size,
            warming_trackers: warming_total,
            warming_competitive_targets: warming_competitive,
            lifetime_observations: self.lifetime_observations,
            cells_tracked: self.cells.len(),
            rank_distribution: RankDistribution {
                min: rank_min,
                max: rank_max,
                mean: rank_mean,
            },
            maturity_distribution: MaturityDistribution {
                max_noise_influence: ni_max,
                min_noise_influence: ni_min,
                mean_noise_influence: ni_sum / n,
                cold_trackers: cold,
            },
            geometry_distribution: GeometryDistribution {
                novelty_saturated: geo_saturated,
                novelty_saturable: geo_saturable,
                coherence_inactive: geo_coh_inactive,
            },
            coordination_health: coord_health,
            clip_pressure_distribution: ClipPressureDistribution {
                min: if cp_count > 0 { cp_min } else { 0.0 },
                max: if cp_count > 0 { cp_max } else { 0.0 },
                #[allow(clippy::cast_precision_loss)]
                mean: if cp_count > 0 { cp_sum / cp_count as f64 } else { 0.0 },
            },
        }
    }

    /// Number of cells with a live tracker.
    ///
    /// Not the size of the analysis set: that also names the cells still
    /// warming in staging, which have no tracker yet.
    #[must_use]
    pub fn cells_tracked(&self) -> usize {
        self.cells.len()
    }

    /// Total real observations processed across the sentinel's lifetime.
    #[must_use]
    pub const fn lifetime_observations(&self) -> u64 {
        self.lifetime_observations
    }

    /// Number of G-tree nodes excluded while producing the current analysis-set snapshot because their suffix width was below `MIN_TRACKER_DIM` (ADR-S-011).
    ///
    /// Recomputed with selection; this is not a lifetime total.
    #[must_use]
    pub const fn degenerate_cells_skipped(&self) -> usize {
        self.degenerate_cells_skipped
    }

    /// Read-only access to the configuration.
    #[must_use]
    pub const fn config(&self) -> &SentinelConfig<V> {
        &self.config
    }

    /// Give the sentinel a live warming worker, leaving it in the state
    /// construction produces for a configuration that asked for one.
    ///
    /// The warm-up dispatch keys on whether a worker is present, so the two
    /// modes are a property of this sentinel at a given moment rather than of
    /// its whole life, and a test that needs both can cross between them at a
    /// point it chooses. Crossing late is what lets a test build its starting
    /// state instead of waiting for one: without a worker the drain runs
    /// inside `ingest`, so every cell the schedule asks for is online by the
    /// time the call returns, on any machine and at any speed, where the same
    /// cells under a worker come online whenever that worker is next
    /// scheduled. The configuration flag moves with the handle, because it is
    /// what `reset` reads to decide whether to spawn again, and a flag that
    /// disagreed with the field would make reset the one call that silently
    /// changed the mode.
    ///
    /// # Panics
    ///
    /// Panics if the sentinel already owns a worker, which is not a state the
    /// engine can reach and so is a caller that has not built the situation it
    /// means to test, or if the environment refuses the thread.
    #[cfg(test)]
    pub(crate) fn start_a_warming_worker_for_test(&mut self) {
        assert!(
            self.warming_thread.is_none(),
            "the test sentinel must not already own a warming worker"
        );
        self.config.background_warming = true;
        self.warming_thread = Some(
            warming_thread::WarmingThreadHandle::<C>::spawn(&self.staging, self.config.noise_batch_size, self.config.noise_seed)
                .expect("the environment must grant a warming thread"),
        );
    }

    /// Fail the warming worker, wait until its join handle records the
    /// failure, and clear the deliberately poisoned staging lock so tests can
    /// isolate the failed-worker path.
    #[cfg(test)]
    pub(crate) fn fail_warming_worker_for_test(&self) {
        self.warming_thread
            .as_ref()
            .expect("the test sentinel must own a warming worker")
            .fail_worker_for_test();
    }

    /// Leave the sentinel in the state a warming worker leaves when it unwinds
    /// between taking a cell out of the staging area and returning it, and
    /// report which cell was stranded.
    ///
    /// The state is built rather than waited for. The window in which a panic
    /// strands a cell is a few instructions wide, and whether a panic lands
    /// inside it is the scheduler's decision: a test that waited for one would
    /// be asserting about the box it ran on. What the recovery has to handle is
    /// the state, and the state is fully described — an identifier the analysis
    /// set still holds, absent from the producing set, carrying a checkout
    /// record that no living thread will ever redeem, because the tracker it
    /// named went down with the worker's stack.
    ///
    /// The worker is stopped first, so every step after it runs against a
    /// staging area no other thread is touching.
    ///
    /// # Panics
    ///
    /// Panics if the sentinel owns no warming worker, or if it holds no
    /// producing cell below the root to strand — in either case the caller has
    /// not built the situation it means to test.
    #[cfg(test)]
    pub(crate) fn strand_a_cell_on_a_failed_warming_worker_for_test(&mut self) -> GNodeId {
        self.fail_warming_worker_for_test();

        let stranded = self
            .analysis_set
            .full()
            .iter()
            .map(|entry| entry.gnode)
            .find(|gnode| *gnode != self.root_gnode && self.cells.contains_key(gnode))
            .expect("the test sentinel must hold a producing cell below the root");

        let cell = self
            .cells
            .remove(&stranded)
            .expect("the cell was just read out of the producing set");
        self.staging
            .lock()
            .expect("staging mutex poisoned")
            .record_checkout_for_test(stranded, cell.is_competitive);

        stranded
    }

    /// Read-only access to the G-V Graph.
    ///
    /// # Panics
    ///
    /// Panics after an earlier graph mutation was interrupted and the caller
    /// retained this sentinel by catching the unwind. Degraded graph
    /// storage has no ready read capability.
    #[must_use]
    pub const fn graph(&self) -> &GvGraph<C, V, N> {
        self.graph.ready().expect("sentinel graph is degraded")
    }

    /// Read-only access to the current analysis set.
    #[must_use]
    pub const fn analysis_set(&self) -> &AnalysisSet<C, V> {
        &self.analysis_set
    }

    /// Reset the sentinel to its freshly-constructed state.
    ///
    /// Drops all cell trackers and their learned subspaces,
    /// re-initialises the G-V Graph, and zeroes all counters.
    /// The configuration is preserved.
    ///
    /// Under `background_warming` the warming thread is stopped and started
    /// again. If the environment refuses the new thread, the sentinel keeps
    /// running and warms cells synchronously instead, the way a sentinel
    /// configured without background warming always does, and records the
    /// refusal as a warning. The choice is forced: this method has no error
    /// channel, and the two alternatives are worse — aborting the host over
    /// a resource limit, which is what the crate's policy on panics exists
    /// to prevent, or leaving the flag standing over a sentinel that has no
    /// thread to honour it. What the caller loses is the latency the mode
    /// was enabled for; what it keeps is every report, and the stronger
    /// reproducibility that synchronous warming carries.
    ///
    /// # Panics
    ///
    /// Panics if the staging area mutex is poisoned.
    pub fn reset(&mut self) {
        // Shut down background thread before clearing state (Step 3.4).
        if let Some(ref wt) = self.warming_thread {
            wt.shutdown();
        }

        self.cells.clear();
        self.coordination.clear();
        self.staging.lock().expect("staging mutex poisoned").clear();
        self.batch_counter = 0;
        self.lifetime_observations = 0;
        self.degenerate_cells_skipped = 0;

        // Reset RNG (§ALGO S-11.1).
        self.noise_rng = self
            .config
            .noise_seed
            .map_or_else(|| SmallRng::from_rng(&mut rand::rng()), SmallRng::seed_from_u64);

        // Reset the G-V Graph to a single root node.
        self.graph = GraphOwner::from_checked(Self::checked_graph_config(&self.config));
        self.root_gnode = self.graph().g_root();

        // Begin a new counter epoch at the replacement graph's initial totals,
        // so the next report cannot attribute the old graph's teardown or the
        // replacement itself to its reporting interval.
        self.prev_structural_mutation_counts = self.graph().structural_mutation_counts();

        // Recreate the root tracker with auto noise injection. The width
        // needs no second judgement here: it is fixed by the type, the sole
        // constructor refuses a width below the tracker's minimum, and a
        // reset can only be reached through an instance that constructor
        // returned. A width this method could reject could never have got
        // this far.
        let mut root_cell = CellState {
            tracker: SubspaceTracker::new(N as usize, &self.config, self.config.cusum_slow_decay),
            depth: 0,
            width: N as usize,
            start: C::zero(),
            end: C::domain_end(N),
            is_competitive: false,
        };
        if self.config.noise_schedule.rounds_for_depth(0) > 0 {
            inject_noise_into_cell(
                &mut root_cell,
                self.config.noise_schedule.rounds_for_depth(0) as usize,
                self.config.noise_batch_size,
                &mut self.noise_rng,
            );
        }
        self.cells.insert(self.root_gnode, root_cell);

        // Recompute empty analysis set.
        self.analysis_set = AnalysisSet::recompute::<N>(self.graph(), self.config.analysis_k, self.config.analysis_depth_cutoff);

        // Restart background thread if configured (Step 3.4).
        //
        // The dispatch in `reconcile_analysis_set` keys on whether a thread
        // is present, not on the flag that asked for one, so leaving the
        // field empty is a complete fallback rather than a half-state: every
        // staged cell is drained inline and every report is produced as it
        // would have been. The warning is the only channel a method with no
        // return value has.
        self.warming_thread = if self.config.background_warming {
            match warming_thread::WarmingThreadHandle::<C>::spawn(
                &self.staging,
                self.config.noise_batch_size,
                self.config.noise_seed,
            ) {
                Ok(handle) => Some(handle),
                Err(refusal) => {
                    tracing::warn!(
                        %refusal,
                        "the environment refused the warming thread on reset — warming cells synchronously instead"
                    );
                    None
                }
            }
        } else {
            None
        };
    }

    /// Apply spatial decay to the entire G-V Graph.
    ///
    /// Delegates to the G-V Graph's temporal filter (§ALGO S-10.1,
    /// §IDEA M-14) at the graph root, scaling accumulated importance
    /// across all cells.
    ///
    /// # Parameters
    ///
    /// - `attenuation` — base decay factor at the midpoint depth.
    ///   - `(0, 1)`: **Attenuation** — cold cells lose standing.
    ///   - `> 1.0`: **Amplification** — hot cells reinforced.
    ///   - `1.0`: no-op (identity).
    /// - `q` — depth selectivity in `[0.0, 1.0]`.
    ///   - `0.0`: uniform — all depths decay at the same rate.
    ///   - `> 0.0`: selective — coarse structure persists, fine
    ///     structure fades (or is amplified) faster.
    ///   - `1.0`: maximum selectivity.
    ///
    /// # Design
    ///
    /// The sentinel **never** calls this automatically. The host
    /// controls temporal policy: when to decay, how aggressively,
    /// and with what selectivity (§ALGO S-13.4).
    ///
    /// Decay does not trigger analysis set recomputation (the V-Tree
    /// rankings change, but no scoring happens until the next
    /// `ingest()`). The analysis set is recomputed at the start of
    /// the next `ingest()` — no eager invalidation needed.
    ///
    /// The feed-forward invariant (ADR-S-002) is maintained: decay
    /// modifies *importance* (accumulated observation counts), never
    /// tracker state (subspace, baselines, CUSUM).
    ///
    /// # Panics
    ///
    /// - `attenuation < 0.0` or `attenuation.is_nan()`.
    /// - `q < 0.0`, `q > 1.0`, or `q.is_nan()`.
    /// - Mudlark refuses or interrupts the graph mutation. After an
    ///   interruption, a later decay also panics because the graph remains degraded until `reset()` replaces it.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_sentinel::SentinelConfig;
    /// use torrust_sentinel::Sentinel128;
    ///
    /// let mut s = Sentinel128::new(SentinelConfig::default()).unwrap();
    /// s.ingest(&[42_u128, 43, 44]);
    ///
    /// // Uniform 50% attenuation.
    /// s.decay(0.5, 0.0);
    /// assert!(s.graph().total_sum() < 3);
    /// ```
    pub fn decay(&mut self, attenuation: f64, q: f64) {
        let root = self.graph().g_root();
        finish_graph_mutation(self.graph.decay(root, attenuation, q), "sentinel decay completes");
    }

    /// Apply spatial decay to a subtree of the G-V Graph.
    ///
    /// Like [`decay()`](Self::decay), but targets only the G-subtree
    /// rooted at `root`. Cells outside this subtree are unaffected.
    ///
    /// # Use cases (§ALGO S-10.3)
    ///
    /// - **Regime change in a region.** Attenuate a subtree that
    ///   experienced a traffic regime shift, allowing it to re-form
    ///   under new observations without affecting global structure.
    /// - **Suspected poisoning.** `decay_subtree(root, att=0.0₊, q=1.0)`
    ///   is a detail flush: the subtree root's own count is preserved,
    ///   descendants are zeroed.
    /// - **Hot reinforcement.** `decay_subtree(root, att=1.5, q=0.0)`
    ///   amplifies a known-active subtree to boost its competitive
    ///   standing.
    ///
    /// # Parameters
    ///
    /// - `root` — the G-node whose subtree receives decay. Obtain
    ///   via `sentinel.graph().g_root()` for the global root, or
    ///   from a G-node inspection method.
    /// - `attenuation` — see [`decay()`](Self::decay).
    /// - `q` — see [`decay()`](Self::decay).
    ///
    /// # Panics
    ///
    /// - `root` does not refer to a live G-node (the graph has been
    ///   restructured since the handle was obtained).
    /// - `attenuation < 0.0` or `attenuation.is_nan()`.
    /// - `q < 0.0`, `q > 1.0`, or `q.is_nan()`.
    /// - Mudlark refuses or interrupts the graph mutation. After an
    ///   interruption, a later decay also panics because the graph remains degraded until `reset()` replaces it.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_sentinel::SentinelConfig;
    /// use torrust_sentinel::Sentinel128;
    ///
    /// let mut s = Sentinel128::new(SentinelConfig::default()).unwrap();
    /// s.ingest(&[42_u128, 43, 44]);
    ///
    /// let root = s.graph().g_root();
    /// s.decay_subtree(root, 0.5, 0.0);
    /// assert!(s.graph().total_sum() < 3);
    /// ```
    pub fn decay_subtree(&mut self, root: GNodeId, attenuation: f64, q: f64) {
        finish_graph_mutation(self.graph.decay(root, attenuation, q), "sentinel subtree decay completes");
    }

    /// List all cell `GNodeId`s in the full analysis set.
    ///
    /// Returns IDs in ascending order (`BTreeMap` iteration order).
    #[must_use]
    pub fn cell_gnodes(&self) -> Vec<GNodeId> {
        self.cells.keys().copied().collect()
    }

    /// Inspect a specific cell's tracker state.
    ///
    /// Returns `None` if the cell is not in the analysis set.
    #[must_use]
    pub fn inspect_cell(&self, gnode: GNodeId) -> Option<CellInspection<C>> {
        let cell = self.cells.get(&gnode)?;
        let bl = cell.tracker.axis_baselines();
        Some(CellInspection {
            gnode_id: gnode,
            start: cell.start,
            end: cell.end,
            depth: cell.depth,
            analysis_width: cell.width,
            is_competitive: cell.is_competitive,
            rank: cell.tracker.rank(),
            energy_ratio: cell.tracker.energy_ratio(),
            top_singular_value: cell.tracker.top_singular_value(),
            maturity: cell.tracker.maturity(),
            geometry: cell.tracker.scoring_geometry(),
            baselines: AxisBaselineSnapshots {
                novelty: crate::BaselineSnapshot {
                    mean: bl.novelty_mean,
                    variance: bl.novelty_var,
                },
                displacement: crate::BaselineSnapshot {
                    mean: bl.displacement_mean,
                    variance: bl.displacement_var,
                },
                surprise: crate::BaselineSnapshot {
                    mean: bl.surprise_mean,
                    variance: bl.surprise_var,
                },
                coherence: crate::BaselineSnapshot {
                    mean: bl.coherence_mean,
                    variance: bl.coherence_var,
                },
            },
        })
    }

    // ════════════════════════════════════════════════════════
    //  Private implementation
    // ════════════════════════════════════════════════════════

    /// Reconcile the cells map with the current analysis set.
    ///
    /// Recomputes the analysis set from the V-Tree, creates trackers
    /// for new cells, and destroys trackers for exited cells. The
    /// root tracker is never destroyed (§ALGO S-8.5).
    ///
    /// New cells are enqueued into the staging area rather than being
    /// warmed inline (Step 2, §ALGO S-11.6.8). A synchronous drain loop
    /// warms all queued cells to completion, then promotes them into
    /// the live cells map — identical external behaviour to the old
    /// inline path. The background-thread version (Step 3) will
    /// remove the drain loop.
    fn reconcile_analysis_set(&mut self) {
        // ── Reap a worker that stopped on its own (Step 3) ──
        //
        // The warm-up dispatch below keys on whether a warming worker is
        // present, and a worker that panicked leaves its handle standing. Left
        // alone, that handle answers for a thread that is gone: every later
        // reconciliation takes the background branch, skips the synchronous
        // drain, and notifies a condition variable nobody is waiting on, so
        // every cell staged from that point on waits for a worker that will
        // never take it and never comes online. The failure is silent in the
        // worst way — the engine goes on producing reports, from a cell set
        // that has stopped growing.
        //
        // Reaping restores the state the engine already has an answer for. An
        // absent handle is a complete fallback rather than a half-state, which
        // is the same reading `reset` relies on when the environment refuses it
        // a thread: the drain runs inline, every staged cell still comes
        // online, and every report is produced as it would have been. What a
        // host loses is the latency background warming was enabled for, and it
        // is told so; what it keeps is every report.
        //
        // The fallback stands for the rest of this sentinel's epoch rather than
        // respawning, because nothing here can tell the two ways a worker dies
        // apart. Its only panics are its own reads of a poisoned staging mutex,
        // and a mutex poisoned by whatever killed the first worker is still
        // poisoned for the second: a respawn on each reconciliation would log a
        // fresh failure every batch and still never warm a cell. `reset` is the
        // caller's way back to a background worker, and it is explicit.
        let worker_failed = self
            .warming_thread
            .as_ref()
            .is_some_and(warming_thread::WarmingThreadHandle::reap_if_finished);
        if worker_failed {
            // Dropping the handle takes the staging lock to signal a worker
            // that is already gone, so it happens before this thread takes that
            // lock below rather than inside it.
            self.warming_thread = None;
        }

        let new_set = AnalysisSet::recompute::<N>(self.graph(), self.config.analysis_k, self.config.analysis_depth_cutoff);
        self.degenerate_cells_skipped = new_set.degenerate_cells_skipped();

        // ── Identify entries and exits ──────────────────────
        let old_gnodes: BTreeSet<GNodeId> = self.cells.keys().copied().collect();
        let new_gnodes: BTreeSet<GNodeId> = new_set.full().iter().map(|e| e.gnode).collect();

        // Destroy exited cells (except root — §ALGO S-8.5).
        for &gone in old_gnodes.difference(&new_gnodes) {
            if gone != self.root_gnode {
                self.cells.remove(&gone);
            }
        }

        // Evict staging cells that exited the analysis set (Step 2.5).
        // A warming cell may have been evicted by graph rebalance.
        // Also update cached volumes and enqueue new cells — all under
        // a single lock acquisition to avoid repeated locking.
        {
            let mut staging = self.staging.lock().expect("staging mutex poisoned");

            // A cell the reaped worker had checked out went down with it: the
            // tracker lived on that thread's stack, and only that thread could
            // have returned it. What is left is the checkout record, and while
            // it stands the staging area answers that the cell is present, so
            // the enqueue loop below skips an identifier that nothing holds and
            // the cell is stranded between the two sets forever. Dropping the
            // record now, before that loop, is what lets the cell be built
            // again in this same pass — at the cost of the warm-up rounds it
            // had already run, the same trade eviction in flight already makes.
            if worker_failed {
                let abandoned = staging.abandon_in_flight();
                tracing::error!(
                    abandoned,
                    "the warming worker is no longer running — warming cells synchronously from here and rebuilding the cells it was holding"
                );
            }

            staging.retain_in_set(&new_gnodes);

            // Enqueue entered cells into the staging area (Step 2.1).
            for entry in new_set.full() {
                staging.update_competitive(entry.gnode, entry.is_competitive);
                if self.cells.contains_key(&entry.gnode) || staging.contains(entry.gnode) {
                    continue;
                }

                let width = (N as usize).saturating_sub(entry.depth as usize);

                // ADR-S-011: skip degenerate cells whose suffix width
                // is too narrow for a meaningful subspace model.
                if width < crate::MIN_TRACKER_DIM {
                    tracing::warn!(
                        gnode = ?entry.gnode,
                        depth = entry.depth,
                        width,
                        "skipping degenerate cell (width < MIN_TRACKER_DIM)"
                    );
                    continue;
                }

                let cell = CellState {
                    tracker: SubspaceTracker::new(width, &self.config, self.config.cusum_slow_decay),
                    depth: entry.depth,
                    width,
                    start: entry.start,
                    end: entry.end,
                    is_competitive: entry.is_competitive,
                };

                // Enqueue for deferred noise warm-up (Step 2.1).
                let rounds = self.config.noise_schedule.rounds_for_depth(entry.depth as usize);
                staging.enqueue(entry.gnode, cell, rounds);
            }

            // Update cached volumes from the graph so both warm-up paths
            // can prioritise correctly (Step 3.2c). This runs after the
            // enqueue loop rather than before it: a cell enqueued above
            // starts at zero volume, and refreshing beforehand leaves every
            // newly entered cell holding that zero until some later pass.
            // The priority rule is highest volume first, so a field of
            // zeroes is decided entirely by the tie-breaks — shallower
            // depth first, then the smaller identifier — and the order the
            // new cells come online in would be settled by where they sit
            // in the tree rather than by the traffic behind them.
            staging.update_volumes(self.graph());

            // ── Warm-up dispatch ────────────────────────────
            if self.warming_thread.is_none() {
                // Synchronous mode: drain all warming cells in-line
                // (deterministic, matching the old inline path).
                staging.drain_all_synchronous(self.config.noise_batch_size, &mut self.noise_rng);
            }
        } // staging lock released

        // Notify background thread if running (Step 3).
        if let Some(ref wt) = self.warming_thread {
            wt.notify();
        }

        // Promote newly ready cells so they participate in routing
        // within *this* ingest call (identical to old inline path
        // in synchronous mode; in background mode, promotes cells
        // that finished since the last ingest).
        self.promote_ready_cells();

        // Update competitive flags on retained cells.
        for entry in new_set.full() {
            if let Some(cell) = self.cells.get_mut(&entry.gnode) {
                cell.is_competitive = entry.is_competitive;
            }
        }

        self.analysis_set = new_set;
    }

    /// Promote all ready cells from the staging area into the live
    /// cells map (Step 2.3, §ALGO S-11.6.3).
    ///
    /// Ready cells have completed their full noise warm-up schedule.
    /// Coordination warm-up for these cells fires naturally when
    /// `propagate_coordination_from_root()` creates their coordination
    /// context on the next scoring pass.
    fn promote_ready_cells(&mut self) {
        let ready = self.staging.lock().expect("staging mutex poisoned").take_ready();
        for (gnode, cell) in ready {
            self.cells.insert(gnode, cell);
        }
    }

    /// Route observations to cells and score each cell.
    #[allow(clippy::cast_possible_truncation)] // depth ≤ 128, always fits in u8
    fn route_and_score(&mut self, values: &[C], centred: &[CentredBits]) -> Vec<CellReport<C>> {
        // ── Build per-cell observation buffers ───────────────
        // Key: GNodeId → Vec of observation indices.
        //
        // Route each observation to every active cell whose interval
        // contains it. `self.cells` holds exactly the online
        // producing set — staging cells are excluded by construction.
        let mut cell_obs: BTreeMap<GNodeId, Vec<usize>> = BTreeMap::new();

        for (i, &value) in values.iter().enumerate() {
            for (&gnode, cell) in &self.cells {
                if cell.end.contains_from(cell.start, value) {
                    cell_obs.entry(gnode).or_default().push(i);
                }
            }
        }

        // ── Score each cell ─────────────────────────────────
        let mut reports = Vec::with_capacity(self.cells.len());

        for (&gnode, cell) in &mut self.cells {
            let obs_indices = cell_obs.get(&gnode);

            if let Some(indices) = obs_indices
                && !indices.is_empty()
            {
                let slices: Vec<&[f64]> = indices.iter().map(|&i| centred[i].suffix(cell.depth as u8)).collect();

                #[cfg(debug_assertions)]
                {
                    #[allow(clippy::cast_precision_loss)]
                    let expected_norm_sq = cell.width as f64 / 4.0;
                    for slice in &slices {
                        let norm_sq: f64 = slice.iter().map(|x| x * x).sum();
                        debug_assert!(
                            (norm_sq - expected_norm_sq).abs() < 1e-10,
                            "suffix norm² = {norm_sq}, expected w/4 = {expected_norm_sq}"
                        );
                    }
                }

                let prefix_report = cell.tracker.observe(&slices, cell.depth as u8, false);

                reports.push(CellReport {
                    gnode_id: gnode,
                    start: cell.start,
                    end: cell.end,
                    depth: cell.depth,
                    analysis_width: cell.width,
                    is_competitive: cell.is_competitive,
                    sample_count: indices.len(),
                    scores: prefix_report.scores,
                    rank: prefix_report.rank,
                    energy_ratio: prefix_report.energy_ratio,
                    top_singular_value: prefix_report.top_singular_value,
                    maturity: prefix_report.maturity,
                    geometry: prefix_report.geometry,
                    per_sample: prefix_report.per_sample,
                });
            }
            // Cells with no observations in this batch are omitted
            // from the report (§ALGO S-8.8).
        }

        reports
    }

    // ════════════════════════════════════════════════════════
    //  Hierarchical coordination (§ALGO S-7)
    // ════════════════════════════════════════════════════════

    /// Extract the 4D mean score vector from competitive cell reports.
    ///
    /// Only competitive cells with `sample_count > 0` contribute.
    fn assemble_cell_scores(cell_reports: &[CellReport<C>]) -> BTreeMap<GNodeId, [f64; 4]> {
        let mut scores = BTreeMap::new();
        for report in cell_reports {
            if report.is_competitive && report.sample_count > 0 {
                scores.insert(
                    report.gnode_id,
                    [
                        report.scores.novelty.mean,
                        report.scores.displacement.mean,
                        report.scores.surprise.mean,
                        report.scores.coherence.mean,
                    ],
                );
            }
        }
        scores
    }

    /// Run hierarchical coordination from the G-tree root.
    ///
    /// Builds the pruned coordination topology, walks bottom-up, fires
    /// coordination at internal nodes where both subtrees contribute
    /// competitive cell scores, and returns reports for the contexts
    /// that fire in this batch (§ALGO S-7.4).
    fn propagate_coordination_from_root(&mut self, cell_scores: &BTreeMap<GNodeId, [f64; 4]>) -> Vec<CoordinationReport<C>> {
        let scoring_gnodes: BTreeSet<GNodeId> = cell_scores.keys().copied().collect();

        // The score tree controls firing. A batch with fewer than two scoring
        // regions produces no coordination reports, regardless of membership.
        let mut reports =
            Self::build_coordination_tree(self.graph(), &scoring_gnodes, self.root_gnode).map_or_else(Vec::new, |scoring_tree| {
                let (reports, _cells) = self.walk_coordination(&scoring_tree, cell_scores);
                reports
            });

        // The walk emits in post-order, which puts the root last and is not
        // the order either record states. Sort shallowest first, ties by
        // ascending identifier: that is a total order, it is the depth
        // ordering the output record describes, and among nodes of equal
        // depth it is the identifier ordering this type's own documentation
        // describes. The two agree everywhere except where eviction and
        // restoration have recycled identifiers, and there the depth is the
        // reading that still means what it says.
        reports.sort_by(|a, b| a.depth.cmp(&b.depth).then_with(|| a.gnode_id.cmp(&b.gnode_id)));

        // Membership controls retention (§ALGO S-7.7.2). A cell need not score
        // in this batch to preserve the learned context for its unchanged
        // competitive group; warming cells are absent from the online map.
        let member_gnodes: BTreeSet<GNodeId> = self
            .cells
            .iter()
            .filter_map(|(&gnode, cell)| cell.is_competitive.then_some(gnode))
            .collect();
        let active_gnodes = Self::build_coordination_tree(self.graph(), &member_gnodes, self.root_gnode)
            .map_or_else(BTreeSet::new, |membership_tree| {
                Self::collect_internal_gnodes(&membership_tree)
            });
        self.coordination.retain(|gnode, _| active_gnodes.contains(gnode));

        reports
    }

    /// Build the coordination tree topology from the G-tree.
    ///
    /// Only includes nodes reachable from the root through subtrees
    /// that contain at least one competitive cell. This prunes
    /// branches that contain no competitive cells, reducing the
    /// coordination walk from $O(|G|)$ to $O(|\mathcal{A}| \cdot d_{\max})$.
    fn build_coordination_tree(
        graph: &GvGraph<C, V, N>,
        competitive_gnodes: &BTreeSet<GNodeId>,
        root: GNodeId,
    ) -> Option<CoordNode<C>> {
        let info = graph.gnode_info(root)?;
        let children = graph.gnode_children(root)?;

        let has_left = children.left.is_some();
        let has_right = children.right.is_some();
        let is_competitive = competitive_gnodes.contains(&root);

        // Terminal node (no children).
        if !has_left && !has_right {
            return if is_competitive {
                Some(CoordNode::Terminal { gnode: root })
            } else {
                None // Prune: no competitive cell here.
            };
        }

        let left_tree = children
            .left
            .and_then(|l| Self::build_coordination_tree(graph, competitive_gnodes, l));
        let right_tree = children
            .right
            .and_then(|r| Self::build_coordination_tree(graph, competitive_gnodes, r));

        match (left_tree, right_tree) {
            (Some(left), Some(right)) => Some(CoordNode::Internal {
                gnode: root,
                depth: info.depth,
                start: info.start,
                end: info.end,
                is_competitive,
                left: Box::new(left),
                right: Box::new(right),
            }),
            (Some(child), None) | (None, Some(child)) => Some(CoordNode::SemiInternal {
                gnode: root,
                is_competitive,
                child: Box::new(child),
            }),
            (None, None) => {
                // Both subtrees pruned, but this node itself might be competitive.
                if is_competitive {
                    Some(CoordNode::Terminal { gnode: root })
                } else {
                    None
                }
            }
        }
    }

    /// Walk the coordination tree bottom-up, firing coordination at
    /// internal nodes where both subtrees contribute competitive cell
    /// scores (§ALGO S-7.4).
    ///
    /// Returns `(reports, cells_in_subtree)`.
    #[allow(clippy::type_complexity)]
    fn walk_coordination(
        &mut self,
        node: &CoordNode<C>,
        cell_scores: &BTreeMap<GNodeId, [f64; 4]>,
    ) -> (Vec<CoordinationReport<C>>, Vec<(GNodeId, [f64; 4])>) {
        match node {
            CoordNode::Terminal { gnode } => {
                if let Some(&scores) = cell_scores.get(gnode) {
                    (Vec::new(), vec![(*gnode, scores)])
                } else {
                    (Vec::new(), Vec::new())
                }
            }
            CoordNode::SemiInternal {
                gnode,
                is_competitive,
                child,
            } => {
                let (reports, mut cells) = self.walk_coordination(child, cell_scores);
                // If this node itself is competitive and has scores, add it.
                if *is_competitive && let Some(&scores) = cell_scores.get(gnode) {
                    cells.push((*gnode, scores));
                }
                (reports, cells)
            }
            CoordNode::Internal {
                gnode,
                depth,
                start,
                end,
                is_competitive,
                left,
                right,
            } => {
                let (left_reports, left_cells) = self.walk_coordination(left, cell_scores);
                let (right_reports, right_cells) = self.walk_coordination(right, cell_scores);

                let mut reports = left_reports;
                reports.extend(right_reports);

                let mut my_cells: Vec<(GNodeId, [f64; 4])> = Vec::with_capacity(left_cells.len() + right_cells.len() + 1);
                my_cells.extend_from_slice(&left_cells);
                my_cells.extend_from_slice(&right_cells);

                // If this node itself is competitive and has scores, add it.
                if *is_competitive && let Some(&scores) = cell_scores.get(gnode) {
                    my_cells.push((*gnode, scores));
                }

                // Fire coordination if both subtrees contribute and ≥ 2 cells total.
                if !left_cells.is_empty() && !right_cells.is_empty() && my_cells.len() >= 2 {
                    let report = self.fire_coordination(*gnode, *depth, *start, *end, &my_cells, false);
                    reports.push(report);
                }

                (reports, my_cells)
            }
        }
    }

    /// Fire a coordination context at a G-node: centre, observe, update
    /// running mean, and produce a `CoordinationReport`.
    #[allow(clippy::cast_possible_truncation)] // depth ≤ 128, always fits in u8
    fn fire_coordination(
        &mut self,
        gnode: GNodeId,
        depth: u32,
        start: C,
        end: Endpoint<C>,
        my_cells: &[(GNodeId, [f64; 4])],
        is_noise: bool,
    ) -> CoordinationReport<C> {
        let lam = self.config.forgetting_factor;
        let alpha = 1.0 - lam;

        // §ALGO S-11.7.2: Collect baselines before borrowing self.coordination
        // to avoid simultaneous &mut borrows.
        let cell_baselines: Vec<(GNodeId, AxisBaselines)> = if self.coordination.contains_key(&gnode) {
            Vec::new()
        } else {
            my_cells
                .iter()
                .filter_map(|(cell_gnode, _)| self.cells.get(cell_gnode).map(|c| (*cell_gnode, c.tracker.axis_baselines())))
                .collect()
        };

        let ctx = self.coordination.entry(gnode).or_insert_with(|| CoordContext {
            tracker: SubspaceTracker::new(4, &self.config, self.config.cusum_coord_slow_decay),
            running_mean: [0.0; 4],
            warm: false,
        });

        // §ALGO S-11.7: Warm new contexts when not in noise phase.
        let coord_rounds = self.config.noise_schedule.rounds_for_depth(depth as usize);
        if !cell_baselines.is_empty() && !is_noise && coord_rounds > 0 {
            warm_coordination_context(
                ctx,
                &cell_baselines,
                coord_rounds as usize,
                &mut self.noise_rng,
                self.config.forgetting_factor,
                depth as u8,
            );
        }

        // Centre against running mean (§ALGO S-7.3).
        let centred: Vec<Vec<f64>> = my_cells
            .iter()
            .map(|(_, scores)| scores.iter().enumerate().map(|(j, &v)| v - ctx.running_mean[j]).collect())
            .collect();

        let slices: Vec<&[f64]> = centred.iter().map(Vec::as_slice).collect();
        let prefix_report = ctx.tracker.observe(&slices, depth as u8, is_noise);

        // Compute column means.
        let col_means = compute_col_means(my_cells);

        // Update running mean (§ALGO S-7.3).
        if ctx.warm {
            for (j, m) in ctx.running_mean.iter_mut().enumerate() {
                *m = lam.mul_add(*m, alpha * col_means[j]);
            }
        } else {
            ctx.running_mean = col_means;
            ctx.warm = true;
        }

        CoordinationReport {
            gnode_id: gnode,
            start,
            end,
            depth,
            cells_reporting: my_cells.len(),
            rank: prefix_report.rank,
            energy_ratio: prefix_report.energy_ratio,
            top_singular_value: prefix_report.top_singular_value,
            scores: prefix_report.scores,
            maturity: prefix_report.maturity,
            geometry: prefix_report.geometry,
            per_member: prefix_report.per_sample.map(|samples| {
                samples
                    .into_iter()
                    .zip(my_cells.iter())
                    .map(|(s, (cell_gnode, _))| {
                        let (cell_start, cell_end, cell_depth) = self
                            .cells
                            .get(cell_gnode)
                            .map_or_else(|| (C::zero(), Endpoint::Value(C::zero()), 0), |c| (c.start, c.end, c.depth));
                        MemberScore {
                            cell_start,
                            cell_end,
                            cell_depth,
                            novelty: s.novelty,
                            displacement: s.displacement,
                            surprise: s.surprise,
                            coherence: s.coherence,
                            novelty_z: s.novelty_z,
                            displacement_z: s.displacement_z,
                            surprise_z: s.surprise_z,
                            coherence_z: s.coherence_z,
                        }
                    })
                    .collect()
            }),
        }
    }

    /// Collect the `GNodeId`s of all `Internal` nodes in a coordination tree.
    ///
    /// These are the nodes whose two subtrees are represented in the tree.
    /// The membership tree uses them to prune stale contexts (§ALGO S-7.7.2).
    fn collect_internal_gnodes(node: &CoordNode<C>) -> BTreeSet<GNodeId> {
        let mut result = BTreeSet::new();
        Self::collect_internal_gnodes_inner(node, &mut result);
        result
    }

    fn collect_internal_gnodes_inner(node: &CoordNode<C>, result: &mut BTreeSet<GNodeId>) {
        match node {
            CoordNode::Terminal { .. } => {}
            CoordNode::SemiInternal { child, .. } => {
                Self::collect_internal_gnodes_inner(child, result);
            }
            CoordNode::Internal { gnode, left, right, .. } => {
                result.insert(*gnode);
                Self::collect_internal_gnodes_inner(left, result);
                Self::collect_internal_gnodes_inner(right, result);
            }
        }
    }

    /// Compute coordination health summary.
    fn coordination_health(&self) -> CoordinationHealth {
        let count = self.coordination.len();

        if count == 0 {
            return CoordinationHealth {
                active_contexts: 0,
                capacity: 0,
                rank_distribution: RankDistribution {
                    min: 0,
                    max: 0,
                    mean: 0.0,
                },
                maturity_distribution: MaturityDistribution {
                    max_noise_influence: 0.0,
                    min_noise_influence: 0.0,
                    mean_noise_influence: 0.0,
                    cold_trackers: 0,
                },
                dim: 4,
                geometry_distribution: GeometryDistribution {
                    novelty_saturated: 0,
                    novelty_saturable: 0,
                    coherence_inactive: 0,
                },
            };
        }

        let mut rank_min = usize::MAX;
        let mut rank_max = 0_usize;
        let mut rank_sum = 0_u64;

        let mut ni_min = f64::INFINITY;
        let mut ni_max = f64::NEG_INFINITY;
        let mut ni_sum = 0.0_f64;
        let mut cold = 0_usize;

        let mut geo_saturated = 0_usize;
        let mut geo_saturable = 0_usize;
        let mut geo_coh_inactive = 0_usize;

        for ctx in self.coordination.values() {
            let r = ctx.tracker.rank();
            rank_min = rank_min.min(r);
            rank_max = rank_max.max(r);
            rank_sum += r as u64;

            let m = ctx.tracker.maturity();
            ni_min = ni_min.min(m.noise_influence);
            ni_max = ni_max.max(m.noise_influence);
            ni_sum += m.noise_influence;
            if m.real_observations == 0 {
                cold += 1;
            }

            let g = ctx.tracker.scoring_geometry();
            if g.is_novelty_saturated() {
                geo_saturated += 1;
            }
            if g.is_novelty_saturable() {
                geo_saturable += 1;
            }
            if r < 2 {
                geo_coh_inactive += 1;
            }
        }

        #[allow(clippy::cast_precision_loss)]
        let n = count as f64;

        #[allow(clippy::cast_precision_loss)]
        let rank_mean = rank_sum as f64 / n;

        // Read capacity and dim from the first coordination tracker.
        let first = self.coordination.values().next().unwrap();
        let capacity = first.tracker.cap();
        let dim = first.tracker.dim();

        CoordinationHealth {
            active_contexts: count,
            capacity,
            rank_distribution: RankDistribution {
                min: rank_min,
                max: rank_max,
                mean: rank_mean,
            },
            maturity_distribution: MaturityDistribution {
                max_noise_influence: ni_max,
                min_noise_influence: ni_min,
                mean_noise_influence: ni_sum / n,
                cold_trackers: cold,
            },
            dim,
            geometry_distribution: GeometryDistribution {
                novelty_saturated: geo_saturated,
                novelty_saturable: geo_saturable,
                coherence_inactive: geo_coh_inactive,
            },
        }
    }

    /// Produce an empty `BatchReport` (for empty input slices).
    ///
    /// Takes `&mut self` so that structural-mutation counters are
    /// drained (and `prev_*` snapshots advanced) through this path
    /// too — e.g. if the caller interleaves `decay()` or
    /// `decay_subtree()` with empty `ingest(&[])` calls, the next
    /// non-empty report still sees the correct "since last report"
    /// delta rather than a double-count.
    fn empty_report(&mut self) -> BatchReport<C> {
        let semi_internal_count = self.graph().semi_internal_count() as usize;
        let health = self.health_with_semi_internal_count(semi_internal_count);
        let online: BTreeSet<GNodeId> = self.cells.keys().copied().collect();
        let mut summary = self.analysis_set.summary_online(&online);
        // The tracker population, for the reason the non-empty path gives.
        let warming_count = self.staging.lock().expect("staging mutex poisoned").total_count();
        summary.investment_set_size = self.cells.len() + warming_count;
        summary.degenerate_cells_skipped = self.degenerate_cells_skipped;

        let (splits, net_removals, terminal_count) = self.take_structural_mutation_counts();

        BatchReport {
            cell_reports: Vec::new(),
            ancestor_reports: Vec::new(),
            coordination_reports: Vec::new(),
            contour: ContourSnapshot {
                plateau_count: self.graph().plateaus().len(),
                cell_count: terminal_count as usize + semi_internal_count,
                total_importance: self.graph().total_sum().to_f64_approx(),
                splits_since_last_report: splits,
                net_removals_since_last_report: net_removals,
            },
            health,
            analysis_set_summary: summary,
            // No observations, so no oldest one to be any age at all.
            oldest_observation_age_micros: None,
        }
    }

    /// Compute `(splits, net_removals, terminal_count)` since the
    /// previous report and advance the spatial-counter snapshot.
    ///
    /// The graph counts each child creation as one split. Net removals are
    /// evictions minus restorations, floored at zero because the report field is
    /// unsigned. Both report values saturate at [`u32::MAX`]. Construction and
    /// reset snapshot a new graph immediately, so replacement never creates a
    /// synthetic interval delta (§ALGO S-14.10).
    fn take_structural_mutation_counts(&mut self) -> (u32, u32, u32) {
        let current = self.graph().structural_mutation_counts();
        let previous = self.prev_structural_mutation_counts;

        let raw_splits = current.splits.saturating_sub(previous.splits);
        let raw_evictions = current.evictions.saturating_sub(previous.evictions);
        let raw_restorations = current.restorations.saturating_sub(previous.restorations);
        let raw_net_removals = raw_evictions.saturating_sub(raw_restorations);

        self.prev_structural_mutation_counts = current;

        (
            u32::try_from(raw_splits).unwrap_or(u32::MAX),
            u32::try_from(raw_net_removals).unwrap_or(u32::MAX),
            self.graph().terminal_count(),
        )
    }
}

// ─── Automatic noise injection (§ALGO S-11) ───────────────────

/// Generate a batch of random centred vectors (each entry ±0.5).
fn generate_noise_batch(dim: usize, batch_size: usize, rng: &mut SmallRng) -> Vec<Vec<f64>> {
    (0..batch_size)
        .map(|_| (0..dim).map(|_| if rng.random_bool(0.5) { 0.5 } else { -0.5 }).collect())
        .collect()
}

/// Compute column means of the 4D cell score vectors.
fn compute_col_means(cells: &[(GNodeId, [f64; 4])]) -> [f64; 4] {
    let mut col_means = [0.0_f64; 4];
    for (_, scores) in cells {
        for (j, &v) in scores.iter().enumerate() {
            col_means[j] += v;
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let n_f = cells.len() as f64;
    for m in &mut col_means {
        *m /= n_f;
    }
    col_means
}

/// Runs a cell's whole noise schedule, then seeds the drift reference from the
/// baselines the noise built and clears the evidence it accumulated, so the
/// warm-up shapes what counts as normal without itself counting as history.
#[allow(clippy::cast_possible_truncation)] // depth ≤ 128
fn inject_noise_into_cell<C: Coordinate>(cell: &mut CellState<C>, rounds: usize, batch_size: usize, rng: &mut SmallRng) {
    for _ in 0..rounds {
        let noise = generate_noise_batch(cell.width, batch_size, rng);
        let slices: Vec<&[f64]> = noise.iter().map(Vec::as_slice).collect();
        cell.tracker.observe(&slices, cell.depth as u8, true);
    }

    cell.tracker.seed_cusum_slow_from_baselines();
    cell.tracker.reset_cusum();
    cell.tracker.reset_clip_pressure();
}

// ─── Coordination warming (§ALGO S-11.7) ──────────────────────

/// Snapshot of per-axis baseline statistics for synthetic score
/// generation (§ALGO S-11.7.2).
pub struct AxisBaselines {
    pub novelty_mean: f64,
    pub novelty_var: f64,
    pub displacement_mean: f64,
    pub displacement_var: f64,
    pub surprise_mean: f64,
    pub surprise_var: f64,
    pub coherence_mean: f64,
    pub coherence_var: f64,
}

/// Sample a synthetic 4-axis score vector from axis baselines.
///
/// Uses Gamma(α, β) where α = mean²/variance, β = mean/variance.
/// Falls back to axis-specific defaults when baselines are cold
/// (§ALGO S-11.7.2).
fn sample_synthetic_score(baselines: &AxisBaselines, rng: &mut SmallRng) -> [f64; 4] {
    [
        gamma_sample(baselines.novelty_mean, baselines.novelty_var, 0.25, 0.01, rng),
        gamma_sample(baselines.displacement_mean, baselines.displacement_var, 0.1, 0.01, rng),
        gamma_sample(baselines.surprise_mean, baselines.surprise_var, 0.25, 0.01, rng),
        gamma_sample(baselines.coherence_mean, baselines.coherence_var, 0.1, 0.01, rng),
    ]
}

/// Sample from Gamma(α, β) with α = mean²/var, β = mean/var.
/// Falls back to `default_mean`/`default_var` when `mean` or `var`
/// are invalid (zero, negative, NaN).
fn gamma_sample(mean: f64, var: f64, default_mean: f64, default_var: f64, rng: &mut SmallRng) -> f64 {
    let (m, v) = if mean > 0.0 && var > 0.0 && mean.is_finite() && var.is_finite() {
        (mean, var)
    } else {
        (default_mean, default_var)
    };
    let alpha = m * m / v;
    let beta = m / v;
    let gamma = Gamma::new(alpha, 1.0 / beta).unwrap_or_else(|_| {
        let a = default_mean * default_mean / default_var;
        let b = default_mean / default_var;
        Gamma::new(a, 1.0 / b).expect("default Gamma params must be valid")
    });
    gamma.sample(rng)
}

/// Warm a newly activated coordination context with synthetic
/// score vectors sampled from cell baselines (§ALGO S-11.7.2).
///
/// Uses Gamma sampling to match cell baseline moments while
/// respecting axis non-negativity.
fn warm_coordination_context(
    ctx: &mut CoordContext,
    contributing_cells: &[(GNodeId, AxisBaselines)],
    rounds: usize,
    rng: &mut SmallRng,
    forgetting_factor: f64,
    depth: u8,
) {
    for _ in 0..rounds {
        let synth_with_gnodes: Vec<(GNodeId, [f64; 4])> = contributing_cells
            .iter()
            .map(|(gnode, baselines)| (*gnode, sample_synthetic_score(baselines, rng)))
            .collect();

        // Centre against running mean.
        let centred: Vec<Vec<f64>> = synth_with_gnodes
            .iter()
            .map(|(_, scores)| scores.iter().enumerate().map(|(j, &v)| v - ctx.running_mean[j]).collect())
            .collect();

        let slices: Vec<&[f64]> = centred.iter().map(Vec::as_slice).collect();
        ctx.tracker.observe(&slices, depth, true);

        // Update running mean.
        let col_means = compute_col_means(&synth_with_gnodes);
        let lam = forgetting_factor;
        let alpha = 1.0 - lam;
        if ctx.warm {
            for (j, m) in ctx.running_mean.iter_mut().enumerate() {
                *m = lam.mul_add(*m, alpha * col_means[j]);
            }
        } else {
            ctx.running_mean = col_means;
            ctx.warm = true;
        }
    }

    ctx.tracker.reset_cusum();
    ctx.tracker.reset_clip_pressure();
}

// ─── Coordination tree topology ─────────────────────────────

/// Lightweight mirror of the G-tree topology, pre-collected for
/// coordination traversal. Avoids borrowing `self.graph` during
/// `self.coordination` mutation.
enum CoordNode<C: Coordinate> {
    /// Terminal node: a competitive cell with no relevant children.
    Terminal { gnode: GNodeId },
    /// Internal node with only one relevant child (no coordination fires here).
    SemiInternal {
        gnode: GNodeId,
        is_competitive: bool,
        child: Box<Self>,
    },
    /// Internal node with both relevant children; a scoring tree fires coordination here.
    Internal {
        gnode: GNodeId,
        depth: u32,
        start: C,
        end: Endpoint<C>,
        is_competitive: bool,
        left: Box<Self>,
        right: Box<Self>,
    },
}

// ─── Compile-time safety ────────────────────────────────────

/// Static assertion that `SpectralSentinel` is `Send + Sync`.
const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<SpectralSentinel<u128, u64, 128>>();
};

#[cfg(test)]
mod tests {
    //! - `default_hard_budget_installs_derived_target` checks the installed default ceiling and target.
    //! - `maximum_addressable_budget_installs_unclamped` checks the largest addressable ceiling in both installed limit fields.

    use super::*;
    use crate::config::NoiseSchedule;

    #[test]
    fn default_hard_budget_installs_derived_target() {
        let config = SentinelConfig::<u64>::default();
        assert_eq!(config.budget, 100_000);
        let sentinel = SpectralSentinel::<u128, u64, 128>::new(config).expect("default configuration is valid");
        let limits = sentinel.graph.ready_limits().expect("constructed graph is ready");
        assert_eq!(limits.explicit.map(NodeBudget::ceiling), Some(100_000));
        assert_eq!(limits.effective.map(NodeBudget::ceiling), Some(100_000));
        assert_eq!(limits.source, torrust_mudlark::LimitSource::Explicit);
        assert_eq!(
            limits.target,
            Some(49_999),
            "default hard ceiling derives the operating target"
        );
    }

    #[test]
    fn maximum_addressable_budget_installs_unclamped() {
        let ceiling = AddressableCapacity::for_graph::<u64, u64>().maximum_ceiling();
        let config = SentinelConfig::<u64> {
            budget: ceiling as usize,
            noise_schedule: NoiseSchedule::Explicit(Vec::new()),
            ..SentinelConfig::default()
        };
        let sentinel = SpectralSentinel::<u64, u64, 8>::new(config).expect("maximum is accepted");
        let limits = sentinel.graph.ready_limits().expect("constructed graph is ready");
        assert_eq!(limits.explicit.map(NodeBudget::ceiling), Some(ceiling));
        assert_eq!(limits.effective.map(NodeBudget::ceiling), Some(ceiling));
    }

    /// Values confined to one leading nibble, so two calls with different
    /// nibbles populate two well-separated regions of the domain.
    fn values(nibble: u128, count: u128) -> Vec<u128> {
        (1..=count).map(|i| (nibble << 124) | i).collect()
    }

    /// Build a sentinel whose online competitive cells have fired at least one coordination context.
    fn sentinel_with_coordination_context() -> SpectralSentinel<u128, u64, 128> {
        let cfg = SentinelConfig::<u64> {
            max_rank: 4,
            forgetting_factor: 0.90,
            analysis_k: 16,
            split_threshold: 10,
            noise_schedule: NoiseSchedule::Explicit(vec![5]),
            noise_batch_size: 4,
            noise_seed: Some(42),
            background_warming: false,
            ..SentinelConfig::<u64>::default()
        };
        let mut sentinel = SpectralSentinel::new(cfg).unwrap();
        let batch = [values(0xF, 4), values(0x1, 4)].concat();

        for _ in 0..40 {
            if sentinel.ingest(&batch).health.active_coordination_contexts > 0 {
                return sentinel;
            }
        }

        panic!("the fixture must bring at least one context to life");
    }

    /// Return one live context, its two child subtrees, and one competitive member from each subtree.
    fn context_branches(sentinel: &SpectralSentinel<u128, u64, 128>) -> (GNodeId, GNodeId, GNodeId, GNodeId, GNodeId) {
        let context = *sentinel.coordination.keys().next().expect("the fixture has a context");
        let children = sentinel.graph().gnode_children(context).expect("a context is internal");
        let left = children.left.expect("a context has a left subtree");
        let right = children.right.expect("a context has a right subtree");
        let member_in = |subtree| {
            sentinel
                .cells
                .iter()
                .find_map(|(&gnode, cell)| {
                    (cell.is_competitive && (gnode == subtree || sentinel.graph().is_ancestor_of(subtree, gnode)))
                        .then_some(gnode)
                })
                .expect("each context subtree has an online competitive member")
        };

        (context, left, right, member_in(left), member_in(right))
    }

    /// A coordination pass with no cell scores fires no context, but it preserves every context whose two subtrees still contain online competitive cells. Learned coordination state belongs to that membership and survives a quiet batch.
    ///
    /// ´claim:coordination:a-quiet-batch-preserves-contexts-while-their-competitive-membership-stands´
    /// ´test:unit:a-scoreless-coordination-pass-keeps-contexts-while-membership-stands´
    #[test]
    fn a_scoreless_coordination_pass_keeps_contexts_while_membership_stands() {
        let mut sentinel = sentinel_with_coordination_context();
        let contexts_before: BTreeSet<_> = sentinel.coordination.keys().copied().collect();

        let reports = sentinel.propagate_coordination_from_root(&BTreeMap::new());

        assert!(reports.is_empty(), "nothing scored, so no context reports");
        assert_eq!(
            sentinel.coordination.keys().copied().collect::<BTreeSet<_>>(),
            contexts_before,
            "quiet traffic does not change competitive membership",
        );
    }

    /// When only one region contributes a score, the shared context does not fire but remains allocated because the competitive member in the quiet subtree is still online. A later two-sided batch resumes the same learned context instead of warming a replacement.
    ///
    /// ´claim:coordination:a-one-sided-batch-does-not-retire-a-context-owned-by-two-sided-membership´
    /// ´test:unit:a-one-sided-scoring-pass-keeps-the-membership-context´
    #[test]
    fn a_one_sided_scoring_pass_keeps_the_membership_context() {
        let mut sentinel = sentinel_with_coordination_context();
        let (context, _left, _right, left_member, _right_member) = context_branches(&sentinel);
        let scores = BTreeMap::from([(left_member, [0.25; 4])]);

        let reports = sentinel.propagate_coordination_from_root(&scores);

        assert!(reports.is_empty(), "one scoring subtree cannot fire the shared context");
        assert!(
            sentinel.coordination.contains_key(&context),
            "the quiet subtree remains a member, so its context must retain learned state",
        );
    }

    /// A context is destroyed as soon as one of its subtrees contains no online competitive member. Retention follows the group that owns the learned state, so a topology that no longer represents that group cannot keep its tracker.
    ///
    /// ´claim:coordination:a-context-is-destroyed-when-either-subtree-loses-its-last-online-competitive-member´
    /// ´test:unit:a-context-is-destroyed-when-a-subtree-leaves-membership´
    #[test]
    fn a_context_is_destroyed_when_a_subtree_leaves_membership() {
        let mut sentinel = sentinel_with_coordination_context();
        let (context, _left, right, left_member, _right_member) = context_branches(&sentinel);
        let graph = sentinel.graph.ready().expect("context graph is ready");
        for (&gnode, cell) in &mut sentinel.cells {
            if gnode == right || graph.is_ancestor_of(right, gnode) {
                cell.is_competitive = false;
            }
        }
        let scores = BTreeMap::from([(left_member, [0.25; 4])]);

        let reports = sentinel.propagate_coordination_from_root(&scores);

        assert!(reports.is_empty(), "the departed subtree cannot contribute a report");
        assert!(
            !sentinel.coordination.contains_key(&context),
            "a context cannot outlive the two-sided membership that owns it",
        );
    }

    /// The active tracker counts describe the cells that are online, not the
    /// cells the selector has decided to pay for. The two differ whenever a
    /// cell is still warming: the selection names it, but it has no tracker
    /// yet and cannot have produced anything, so counting it active reports a
    /// cell as working for as many batches as its warm-up lasts. Reading the
    /// figures from the selection made that the normal case under background
    /// warming, where the drain no longer happens inside the ingest that
    /// created the cell.
    ///
    /// ´claim:health:the-active-counts-describe-the-online-cells-and-not-the-cells-the-selector-has-paid-for´
    /// ´test:unit:active-counts-exclude-cells-still-warming´
    #[test]
    fn active_counts_exclude_cells_still_warming() {
        let cfg = SentinelConfig::<u64> {
            max_rank: 4,
            forgetting_factor: 0.90,
            analysis_k: 16,
            split_threshold: 10,
            noise_schedule: NoiseSchedule::Explicit(vec![0, 400]),
            noise_batch_size: 2,
            noise_seed: Some(42),
            background_warming: true,
            ..SentinelConfig::<u64>::default()
        };
        let mut sentinel: SpectralSentinel<u128, u64, 128> = SpectralSentinel::new(cfg).unwrap();

        let batch = [values(0xF, 4), values(0x1, 4)].concat();
        for _ in 0..12 {
            sentinel.ingest(&batch);
        }

        let health = sentinel.health();
        assert!(
            health.warming_trackers > 0,
            "the long schedule must leave cells warming for this comparison to mean anything"
        );

        // Every counted tracker is one of the online cells.
        assert_eq!(health.active_trackers, sentinel.cells.len());
        assert_eq!(
            health.active_competitive_trackers + health.active_ancestor_trackers + 1,
            health.active_trackers,
            "the online cells are the competitive ones, the ancestors, and the root"
        );

        // And the selection is strictly larger, because it also names the
        // cells that are still being warmed.
        assert!(
            sentinel.analysis_set.competitive_count() > health.active_competitive_trackers,
            "a cell still warming is named by the selection and is not yet active"
        );
        assert!(health.investment_set_size > health.active_trackers);
    }

    #[test]
    fn interrupted_graph_refuses_sentinel_reads_and_ingest() {
        use std::panic::{AssertUnwindSafe, catch_unwind};

        let config = SentinelConfig::<u64> {
            noise_schedule: NoiseSchedule::Explicit(vec![]),
            background_warming: false,
            ..SentinelConfig::default()
        };
        let mut sentinel: SpectralSentinel<u128, u64, 128> = SpectralSentinel::new(config).expect("valid sentinel");
        let mut first = true;
        let interrupted = catch_unwind(AssertUnwindSafe(|| {
            sentinel.graph.extend_observations(std::iter::from_fn(|| {
                if std::mem::replace(&mut first, false) {
                    Some((42, 1))
                } else {
                    panic!("sentinel fixture iterator stopped");
                }
            }))
        }));
        let payload = interrupted.expect_err("iterator must unwind after one committed observation");
        assert_eq!(payload.downcast_ref::<&str>(), Some(&"sentinel fixture iterator stopped"));

        let read = catch_unwind(AssertUnwindSafe(|| sentinel.graph()));
        let payload = read.expect_err("degraded graph cannot be read");
        let actual = payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .expect("string payload");
        assert_eq!(actual, "sentinel graph is degraded");

        let ingest = catch_unwind(AssertUnwindSafe(|| sentinel.ingest(&[43])));
        let payload = ingest.expect_err("later ingestion must refuse degraded storage");
        let actual = payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .expect("string payload");
        if cfg!(debug_assertions) {
            assert_eq!(actual, "sentinel graph is degraded");
        } else {
            assert_eq!(actual, "sentinel observation completes: AlreadyDegraded");
        }
    }

    /// The semi-internal count is read from the graph rather than left at a
    /// constant. Semi-internal nodes are a reachable state — an eviction that
    /// takes one child of a pair leaves the parent with a single subdivided
    /// half — and they sit on the contour, so a figure fixed at zero is wrong
    /// exactly when the structure is being reshaped, which is when a reader
    /// would look at it.
    ///
    /// ´claim:health:the-semi-internal-count-is-read-from-the-graph-rather-than-fixed-at-zero´
    /// ´test:unit:the-semi-internal-count-follows-the-graph´
    #[test]
    fn the_semi_internal_count_follows_the_graph() {
        let collapse_cfg = SentinelConfig::<u64> {
            split_threshold: 5,
            d_create: 3,
            budget: 10,
            noise_schedule: NoiseSchedule::Explicit(vec![]),
            noise_seed: Some(42),
            background_warming: false,
            ..SentinelConfig::<u64>::default()
        };
        let mut counter_sentinel: SpectralSentinel<u64, u64, 8> = SpectralSentinel::new(collapse_cfg).unwrap();
        let traffic = [(0, 6), (128, 6), (64, 6), (192, 6), (32, 6), (96, 6), (160, 6), (224, 6)];
        let mut saw_split = false;
        let mut saw_terminal_parent_collapse = false;

        for (coord, delta) in traffic {
            let nodes_before = counter_sentinel.graph().node_count();
            let terminals_before = counter_sentinel.graph().terminal_count();
            let mutations_before = counter_sentinel.graph().structural_mutation_counts();

            counter_sentinel
                .graph
                .observe(coord, delta)
                .expect("sentinel observation completes");

            let nodes_after = counter_sentinel.graph().node_count();
            let terminals_after = counter_sentinel.graph().terminal_count();
            let mutations_after = counter_sentinel.graph().structural_mutation_counts();
            let expected_splits = mutations_after.splits - mutations_before.splits;
            let expected_evictions = mutations_after.evictions - mutations_before.evictions;
            let expected_restorations = mutations_after.restorations - mutations_before.restorations;
            let (splits, net_removals, reported_terminals) = counter_sentinel.take_structural_mutation_counts();

            assert_eq!(splits, u32::try_from(expected_splits).unwrap_or(u32::MAX));
            assert_eq!(
                net_removals,
                u32::try_from(expected_evictions.saturating_sub(expected_restorations)).unwrap_or(u32::MAX),
            );
            assert_eq!(reported_terminals, terminals_after);
            saw_split |= expected_splits > 0;

            let expected_nodes = i128::from(nodes_before) + i128::from(expected_splits) + i128::from(expected_restorations)
                - i128::from(expected_evictions);
            assert_eq!(i128::from(nodes_after), expected_nodes);

            // Each bisection creates two children and adds one terminal. An
            // eviction ordinarily removes one terminal, except when it removes
            // the last child of a semi-internal parent and makes that parent a
            // terminal. The difference below counts exactly those collapses.
            let terminals_without_collapse =
                i128::from(terminals_before) + i128::from(expected_splits / 2) + i128::from(expected_restorations)
                    - i128::from(expected_evictions);
            let collapsed_parents = i128::from(terminals_after) - terminals_without_collapse;
            assert!(collapsed_parents >= 0);

            if saw_split && collapsed_parents > 0 {
                assert_eq!(collapsed_parents, 1, "this interval collapses one parent");
                assert!(expected_evictions > 0);
                saw_terminal_parent_collapse = true;
                break;
            }
        }
        assert!(
            saw_terminal_parent_collapse,
            "the tight budget must return a split parent to one terminal: \
             split={saw_split}, nodes={}, terminals={}, mutations={:?}",
            counter_sentinel.graph().node_count(),
            counter_sentinel.graph().terminal_count(),
            counter_sentinel.graph().structural_mutation_counts(),
        );

        let cfg = SentinelConfig::<u64> {
            max_rank: 4,
            forgetting_factor: 0.90,
            analysis_k: 16,
            split_threshold: 5,
            budget: 100,
            noise_schedule: NoiseSchedule::Explicit(vec![1]),
            noise_batch_size: 2,
            noise_seed: Some(42),
            background_warming: false,
            ..SentinelConfig::<u64>::default()
        };
        let mut sentinel: SpectralSentinel<u128, u64, 128> = SpectralSentinel::new(cfg).unwrap();
        let mut saw_semi_internal = false;
        let mut saw_removal = false;
        for nibble in 0..16u128 {
            // Spread within the nibble so the region is refined rather than
            // merely visited, and keep the budget under pressure so the graph
            // has to evict as well as split.
            let batch: Vec<u128> = (0u128..500).map(|i| (nibble << 124) | (i << 100)).collect();
            let report = sentinel.ingest(&batch);

            assert_eq!(
                report.health.semi_internal_count,
                sentinel.graph().semi_internal_count() as usize,
                "the reported figure is the graph's own count"
            );
            let expected_cells = sentinel.graph().terminal_count() as usize + report.health.semi_internal_count;
            assert_eq!(report.contour.cell_count, expected_cells);
            let empty = sentinel.ingest(&[]);
            assert_eq!(empty.health.semi_internal_count, report.health.semi_internal_count);
            assert_eq!(empty.contour.cell_count, report.contour.cell_count);
            if report.health.semi_internal_count > 0 {
                saw_semi_internal = true;
            }
            if report.contour.net_removals_since_last_report > 0 {
                saw_removal = true;
            }
        }

        assert!(saw_removal, "the budget must stay tight enough to evict");
        assert!(
            saw_semi_internal,
            "an eviction that takes one child of a pair leaves a half-subdivided node, \
             so the figure must be non-zero somewhere in this run"
        );
    }
}
