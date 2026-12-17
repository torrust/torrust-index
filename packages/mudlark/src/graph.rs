// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! The `GvGraph` — primary dual-tree value-stratified index.
//!
//! This module contains the top-level struct, configuration, and
//! initialization logic. See §IDEA M-15 for the initialization
//! specification.

#[cfg(feature = "dynamic-contour-tracking")]
use std::collections::BTreeMap;
#[cfg(test)]
use std::sync::Arc;
use std::sync::atomic::AtomicU32;

use crate::arena::Arena;
use crate::gnode::GNode;
use crate::handle::{GNodeId, GSlotPointer, VSlotPointer};
#[cfg(feature = "dynamic-contour-tracking")]
use crate::plateau::{BasisEdge, Plateau, PlateauBasis};
use crate::traits::consistency::policy_permit;
use crate::traits::consistency::private::SealedPolicy;
#[cfg(feature = "dynamic-contour-tracking")]
use crate::traits::consistency::radius_permit;
use crate::traits::{Accumulator, Coordinate, ValueDomain};
use crate::view::Node;
use crate::vnode::VNode;
use crate::{required_headroom, structural_headroom};

#[cfg(test)]
thread_local! {
    /// Isolate admission-only fixtures from the checked completion boundary.
    pub(crate) static PAUSE_CHECKED_MAINTENANCE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn prospective_own_is_valid<V: Accumulator>(value: V) -> bool {
    value.partial_cmp(&value).is_some() && (V::DOMAIN == ValueDomain::Signed || value >= V::zero())
}

// ── Surface 1 view type (ADR-M-036 D2) ────────────────────────────

/// Current child handles of a G-node (left, right).
///
/// Returned by [`GvGraph::gnode_children()`]. All handles are live at
/// snapshot time but may become stale after graph mutations
/// (`observe()`, `decay()`). Intended for single-pass tree walks
/// within a read-only borrow of the graph.
///
/// For the stable parent pointer, see [`Node::parent`](crate::Node::parent)
/// (returned by [`GvGraph::gnode_info()`]).
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GNodeChildren {
    /// Left child G-node, if any.
    pub left: Option<GNodeId>,
    /// Right child G-node, if any.
    pub right: Option<GNodeId>,
}

/// Monotonic totals for structural mutations performed by a [`GvGraph`].
///
/// A split is counted per child created, rather than per parent bisection. A
/// bisection that creates both children therefore adds two splits, while a
/// legacy promotion that recreates one missing child adds one restoration.
/// Counting the individual structural changes makes every total composable
/// across operations without reconstructing events from node-state deltas.
///
/// Evictions count terminal child removals. Restorations count missing-child
/// recreation by legacy promotion. Each total saturates at [`u64::MAX`] rather
/// than wrapping, so it never decreases during the graph's lifetime.
///
/// # Examples
///
/// ```
/// use torrust_mudlark::{Config, GvGraph, StructuralMutationCounts};
///
/// let cfg = Config {
///     split_threshold: 5u64,
///     depth_create: 3,
///     depth_evict: 6,
///     budget: None,
///     alpha_relax: 0.75,
///     bounded_eviction: true,
/// };
/// let mut graph = GvGraph::<u64, u64, 8>::new(cfg);
/// assert_eq!(graph.structural_mutation_counts(), StructuralMutationCounts::default());
///
/// graph.observe(42, 6u64);
/// let counts = graph.structural_mutation_counts();
/// assert_eq!(counts.splits, 2);
/// assert_eq!(counts.evictions, 0);
/// assert_eq!(counts.restorations, 0);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StructuralMutationCounts {
    /// Child nodes created by bootstrap or catalytic bisection.
    pub splits: u64,
    /// Terminal child nodes removed by eviction.
    pub evictions: u64,
    /// Missing child nodes recreated by legacy promotion.
    pub restorations: u64,
}

/// Private creation-decision diagnostics; saturation cannot change admission.
///
/// This provisional owner is separate from the public [`StructuralMutationCounts`].
/// Its test-only fields join the library layout with checked limit construction;
/// persistence cannot encode this layout as final yet. The public split,
/// restoration and eviction counts currently saturate silently. Limit
/// activation must put all diagnostic units under one observable saturation
/// flag without changing the existing public count fields beforehand
/// (AC-I1, DC-018-4).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AdmissionDiagnostics {
    pub(crate) split_budget_refusals: u64,
    #[cfg(test)]
    pub(crate) restoration_budget_refusals: u64,
    #[cfg(test)]
    pub(crate) maintenance_suppressions: u64,
    #[cfg(test)]
    pub(crate) split_policy_declines: u64,
    pub(crate) count_saturated: bool,
}

impl AdmissionDiagnostics {
    const fn increment(counter: &mut u64, saturated: &mut bool) {
        if let Some(next) = counter.checked_add(1) {
            *counter = next;
        } else {
            *saturated = true;
        }
    }

    pub(crate) const fn split_refused(&mut self) {
        Self::increment(&mut self.split_budget_refusals, &mut self.count_saturated);
    }

    #[cfg(test)]
    pub(crate) const fn restoration_refused(&mut self) {
        Self::increment(&mut self.restoration_budget_refusals, &mut self.count_saturated);
    }

    #[cfg(test)]
    pub(crate) const fn restoration_suppressed(&mut self) {
        Self::increment(&mut self.maintenance_suppressions, &mut self.count_saturated);
    }

    #[cfg(test)]
    pub(crate) const fn split_policy_declined(&mut self) {
        Self::increment(&mut self.split_policy_declines, &mut self.count_saturated);
    }
}

/// Configure how a [`GvGraph`] grows, splits, and prunes
///
/// Groups three concerns into a single value object:
///
/// - **Resolution:** [`split_threshold`](Self::split_threshold) sets
///   the minimum accumulated intensity a cell must exceed before the
///   index subdivides it into two finer spatial cells.  Lower values
///   produce finer resolution at the cost of more nodes.
/// - **Depth gates:** [`depth_create`](Self::depth_create) and
///   [`depth_evict`](Self::depth_evict) bound where in the V-Tree
///   nodes may be created or removed.  The gap between them (the
///   *buffer zone*) gives mid-depth entries time to compete before
///   eviction.
/// - **Memory budget:** [`budget`](Self::budget),
///   [`alpha_relax`](Self::alpha_relax), and
///   [`bounded_eviction`](Self::bounded_eviction) enable optional
///   dynamic depth control that keeps the live node count within a
///   hard ceiling.
///
/// All fields are public.  There is no `Default` implementation —
/// every parameter is domain-dependent.  `N` (the domain bit-width)
/// is a const generic on [`GvGraph`] itself, not a field here.
///
/// # Silver halide analogy
///
/// In the crate's photographic metaphor (see crate-level docs and
/// ADR-M-032), `Config` is the **film stock specification** — ISO
/// rating, grain-size distribution, dynamic range.  You choose it
/// at the store; it is baked into the emulsion at manufacture.
/// Once the roll is loaded ([`GvGraph::new`]), these base
/// parameters are fixed.  Runtime depth-gate adjustments live on
/// the graph itself (see [`GvGraph::depth_create`],
/// [`GvGraph::depth_evict`]).
///
/// | Field | Photographic equivalent |
/// |-------|------------------------|
/// | [`split_threshold`](Self::split_threshold) | Minimum exposure to form a developable latent image center — controls grain acuity |
/// | [`depth_create`](Self::depth_create) | Maximum crystal layers the emulsion can grow during manufacture |
/// | [`depth_evict`](Self::depth_evict) | Depth at which underdeveloped crystals dissolve — Ostwald ripening threshold |
/// | [`budget`](Self::budget) | Frame count on the roll — hard physical limit on how many grains fit |
///
/// # Validation
///
/// Validated at construction time ([`GvGraph::new`]) — panics on
/// violation:
/// - `split_threshold` compares strictly above neutral importance.
/// - `depth_create < depth_evict` (the buffer zone must be ≥ 1).
/// - `depth_create >= 1` (the root must be able to subdivide).
/// - `alpha_relax ∈ (0.0, 1.0)`.
/// - When `budget` is `Some`:
///   `budget > max(3^(buffer+1), 2×(depth_create−1))`.
///
/// # Examples
///
/// Unbounded configuration — the graph grows without limit:
///
/// ```
/// use torrust_mudlark::{Config, GvGraph};
///
/// // Domain [0, 2^8) = [0, 256).  A cell must accumulate more than
/// // 5 before it subdivides; depth gates allow 3 levels of V-Tree
/// // creation and a 3-level buffer zone before eviction.
/// let cfg = Config {
///     split_threshold: 5u64,
///     depth_create: 3,
///     depth_evict: 6,
///     budget: None,
///     alpha_relax: 0.75,
///     bounded_eviction: true,
/// };
///
/// // Fields are public — inspect before handing to the graph.
/// assert!(cfg.depth_create < cfg.depth_evict);
/// assert!(cfg.budget.is_none());
///
/// let mut g = GvGraph::<u64, u64, 8>::new(cfg);
/// assert_eq!(g.node_count(), 1); // single root node
///
/// // Once intensity exceeds the split threshold the root subdivides.
/// g.observe(100, 6u64);          // 6 > 5 → split triggered
/// assert!(g.node_count() > 1);
/// ```
///
/// Budgeted configuration — the graph respects a hard node ceiling:
///
/// ```
/// use torrust_mudlark::{Config, GvGraph};
///
/// let cfg = Config {
///     split_threshold: 10u64,
///     depth_create: 2,
///     depth_evict: 5,
///     budget: Some(128),
///     alpha_relax: 0.5,
///     bounded_eviction: true,
/// };
///
/// let g = GvGraph::<u64, u64, 16>::new(cfg);
///
/// // With a budget, dynamic depth control is active: the graph
/// // maintains headroom and a soft limit it uses to trigger
/// // evictions and depth-gate adjustments automatically.
/// assert_eq!(g.budget(), Some(128));
/// assert!(g.soft_limit().is_some());
/// assert!(g.headroom() > 0);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Config<V: Accumulator> {
    /// Minimum accumulated intensity a cell must exceed before
    /// subdividing ($\theta$ in the formal spec).
    ///
    /// Lower values produce finer spatial resolution at the cost of
    /// more nodes; higher values keep the tree coarser.
    ///
    /// The value must compare strictly above neutral importance. Zero,
    /// negative and unordered thresholds are rejected at construction.
    /// Positive infinity is accepted and never crossed by the threshold
    /// test; accumulation and independent structural checks remain enabled.
    /// This field still stores `V`; a checked `SplitThreshold<V>` is a target.
    pub split_threshold: V,
    /// Initial maximum V-Tree depth at which new splits are allowed.
    ///
    /// Controls how deep the tree can grow: entries deeper than this
    /// in the V-Tree cannot create children.  Provides the initial
    /// value for [`GvGraph::depth_create`]; dynamic depth control
    /// adjusts the live gate on the graph when a
    /// [`budget`](Self::budget) is set and node pressure changes.
    pub depth_create: u32,
    /// Minimum V-Tree depth at which entries become eligible for eviction
    ///
    /// Under the current depth-gate implementation, must be strictly greater than
    /// [`depth_create`](Self::depth_create) — the gap is the
    /// *buffer zone*.  Entries in the buffer zone are too deep to
    /// create children but not yet deep enough to be evicted, giving
    /// them time to accumulate observations and promote upward.
    pub depth_evict: u32,
    /// Optional hard ceiling on live G-node count
    ///
    /// When `Some(n)`, enables dynamic depth control: the graph
    /// adjusts [`depth_create`](Self::depth_create) and
    /// [`depth_evict`](Self::depth_evict) at runtime to keep the
    /// node count under `n`.  When `None`, the tree grows without
    /// limit.
    pub budget: Option<usize>,
    /// Relaxation threshold as a fraction of
    /// [`soft_limit`](crate::GvGraph::soft_limit)
    ///
    /// When the live node count drops below `soft_limit × alpha_relax`
    /// the depth gates widen, allowing the tree to grow again.
    /// Must be in `(0.0, 1.0)`.  Ignored when
    /// [`budget`](Self::budget) is `None`.
    pub alpha_relax: f64,
    /// Whether budget-triggered eviction should stop early
    ///
    /// When `true`, eviction halts as soon as the node count drops
    /// to the soft limit.  When `false`, every eviction pass runs
    /// to completion regardless of the current count.
    pub bounded_eviction: bool,
}

impl<V: Accumulator> Config<V> {
    /// Validate the configuration.
    ///
    /// Checks:
    /// - The split threshold compares strictly above neutral importance.
    /// - Current depth-gate constraint: `D_create < D_evict`.
    /// - `D_create ≥ 1` (root must be able to subdivide).
    /// - `alpha_relax ∈ (0.0, 1.0)`.
    fn validate(&self) {
        assert!(
            self.split_threshold.partial_cmp(&V::zero()) == Some(std::cmp::Ordering::Greater),
            "Config: split threshold must compare strictly above neutral importance"
        );
        assert!(
            self.depth_create < self.depth_evict,
            "Config: D_create ({}) must be < D_evict ({}) (current depth-gate constraint)",
            self.depth_create,
            self.depth_evict
        );
        assert!(
            self.depth_create >= 1,
            "Config: D_create ({}) must be >= 1",
            self.depth_create
        );
        assert!(
            self.alpha_relax > 0.0 && self.alpha_relax < 1.0,
            "Config: alpha_relax ({}) must be in (0.0, 1.0)",
            self.alpha_relax
        );
        if let Some(budget) = self.budget {
            let buffer = self.depth_evict - self.depth_create;
            let headroom = structural_headroom(buffer);
            let convergence_steps = (self.depth_create as usize).saturating_sub(1);
            let required = required_headroom(headroom, convergence_steps);
            assert!(
                budget > required,
                "Config: budget ({budget}) must be > max(3^(buffer+1), 2*(D_c-1)) \
                 = {required} (ADR-M-018: budget must exceed required headroom \
                 for hard ceiling guarantee)"
            );
        }
    }
}

// ── Uniform contour depth helper ──────────────────────────────────

/// Check whether a G-node's subtree has uniform contour depth.
///
/// Returns `Some(d)` if *every* contour cell (terminal or uncovered
/// semi-internal half) in the subtree is at depth `d`.
/// Returns `None` if depths vary (including any semi-internal).
///
/// Free function so it can be called from `&mut self` methods
/// without borrowing the whole `GvGraph` — only needs
/// `&Arena<GNode<C,V>>`.
#[allow(dead_code)] // Used by recompute_plateau, invariant checks, and normalize_plateaus.
pub fn uniform_contour_depth_of<C: Coordinate, V: Accumulator>(gnodes: &Arena<GNode<C, V>>, gid: GSlotPointer) -> Option<u32> {
    use crate::gnode::GState;
    let g = gnodes.get(gid.index());
    match g.state() {
        GState::Terminal => Some(g.depth),
        GState::SemiInternal => None,
        GState::Internal => {
            let ld = g.left.and_then(|l| uniform_contour_depth_of(gnodes, l))?;
            let rd = g.right.and_then(|r| uniform_contour_depth_of(gnodes, r))?;
            if ld == rd { Some(ld) } else { None }
        }
    }
}

/// A Dual-Tree Value-Stratified Index (Kraft–McMillan Geometric-Value
/// Graph).
///
/// Maintains a spatial index over `[0, 2^N)` whose logical hierarchy
/// adapts to value distribution. Consists of two trees sharing a
/// common set of G-nodes:
///
/// - **G-Tree:** spatial routing, range queries, sum propagation.
/// - **V-Tree:** tournament bracket, proportional sampling, competitive
///   rebalancing.
///
/// # Operational model — undeveloped film, never fixed
///
/// `GvGraph` is **continuously exposed and regressing** — there is
/// no develop / fix / wash cycle.  The three core mutations map to
/// the silver halide lifecycle:
///
/// | Method | Phase | Silver halide equivalent |
/// |--------|-------|--------------------------|
/// | [`observe()`](Self::observe) | **Expose** | Photon strike — accumulate intensity at a spatial cell; subdivide when the cell exceeds the split threshold |
/// | [`decay()`](Self::decay) | **Regress** | Latent image regression — attenuate intensity; coarse structure persists, fine detail fades first (requires `V:` [`Attenuatable`](crate::Attenuatable)) |
/// | [`extract()`](Self::extract) | **Print** | Contact print — produce a detached, significance-ordered [`Pewei`](crate::Pewei) snapshot the caller owns |
///
/// Read-only operations leave the negative unchanged:
///
/// | Method | Analogy | Cost |
/// |--------|---------|------|
/// | [`get()`](Self::get) | Spot densitometer | $O(\text{depth})$ |
/// | [`plateaus()`](Self::plateaus) | Isodensity contour map | $O(1)$ borrowed |
/// | [`sample()`](Self::sample) | Random grain probe | $O(1.44\,H)$ expected (requires `V:` [`Weighable`](crate::Weighable)) |
///
/// See the crate-level documentation and ADR-M-032 for the full
/// analogy, including where it breaks: adaptive subdivision,
/// non-destructive readout, and unbounded accumulation have no
/// photographic counterpart.
///
/// # Type Parameters
///
/// - `C: Coordinate` — coordinate type (e.g. `u64`, `f64`).
/// - `V: Accumulator` — intensity type (e.g. `u64`, `f64`).
/// - `N: u32` — domain bit-width. The domain is `[0, 2^N)`.
///
/// # Examples
///
/// Create, observe, query, extract — the canonical lifecycle:
///
/// ```
/// use torrust_mudlark::{Config, GvGraph};
///
/// // Configure the index over [0, 256).
/// let cfg = Config {
///     split_threshold: 5u64,
///     depth_create: 3,
///     depth_evict: 6,
///     budget: None,
///     alpha_relax: 0.75,
///     bounded_eviction: true,
/// };
///
/// // Construct — one root node covers the full domain.
/// let mut g = GvGraph::<u64, u64, 8>::new(cfg);
/// assert_eq!(g.node_count(), 1);
///
/// // Observe: the G-Tree refines as intensity accumulates.
/// for i in 0..20 {
///     g.observe(i * 12, 1u64);
/// }
/// assert!(g.node_count() > 1, "splits have refined the tree");
///
/// // Point query — which cell owns coordinate 42?
/// let cell = g.get(42);
/// assert!(cell.end.contains_from(cell.start, 42));
///
/// // Spatial contour projection.
/// let plateaus = g.plateaus();
/// assert!(plateaus.len() >= 1);
///
/// // PEWEI extraction (significance-ordered snapshot).
/// let pewei = g.extract();
/// assert!(pewei.layer_count() >= 1);
/// assert_eq!(g.total_sum(), 20);
/// ```
///
/// Full expose → regress → print lifecycle:
///
/// ```
/// use torrust_mudlark::{Config, GvGraph};
///
/// let cfg = Config {
///     split_threshold: 5u64,
///     depth_create: 3,
///     depth_evict: 6,
///     budget: None,
///     alpha_relax: 0.75,
///     bounded_eviction: true,
/// };
/// let mut g = GvGraph::<u64, u64, 8>::new(cfg);
///
/// // ① Expose — accumulate observations across the domain.
/// for i in 0..50 {
///     g.observe(i * 5, 2u64);
/// }
/// let after_expose = g.total_sum();
/// assert_eq!(after_expose, 100);
///
/// // ② Regress — uniform half-life decay over the full tree.
/// let root = g.g_root();
/// g.decay(root, 0.5, 0.0);
/// assert!(g.total_sum() < after_expose, "decay reduced intensity");
///
/// // ③ Print — detached significance-ordered snapshot.
/// let pewei = g.extract();
/// assert!(pewei.layer_count() >= 1);
/// ```
///
/// Derived `Debug` output includes internal radii and consistency evidence;
/// it is diagnostic, unstable, and not a format to parse.
#[derive(Debug, Clone)]
pub struct GvGraph<C: Coordinate, V: Accumulator, const N: u32> {
    /// Common interruption state, independent of numerical policy evidence.
    pub(crate) commit_state: CommitState,
    /// Policy evidence belongs to the graph, leaving exact node layouts unchanged.
    pub(crate) consistency_evidence: <<V as Accumulator>::Consistency as SealedPolicy<V>>::Evidence,
    /// G-node arena (spatial nodes).
    pub(crate) gnodes: Arena<GNode<C, V>>,
    /// V-node arena (tournament nodes).
    pub(crate) vnodes: Arena<VNode<V>>,
    /// G-Tree root — always exists after `new()`.
    pub(crate) g_root: GSlotPointer,
    /// V-Tree root — entry or structural; None only if tree is empty
    /// (should not happen after initialization).
    pub(crate) v_root: Option<VSlotPointer>,
    /// Runtime configuration.
    pub(crate) config: Config<V>,
    /// Checked limits are active only on the private construction route.
    #[cfg(test)]
    pub(crate) committed_limits: Option<Arc<crate::config::LimitState>>,
    /// Violation work queue — scoped to one mutation batch (ADR-M-003).
    /// Built during propagation, drained by `rebalance()`, empty on
    /// return.
    pub(crate) violations: Vec<VSlotPointer>,
    /// Live G-node count, for dynamic depth control (§IDEA M-7.4).
    pub(crate) node_count: u32,
    /// Live terminal G-node count (nodes with zero G-children).
    /// Maintained incrementally by split (+1 net) and evict (−1 or 0).
    pub(crate) terminal_count: u32,
    /// Monotonic totals for structural changes made since construction.
    pub(crate) structural_mutation_counts: StructuralMutationCounts,
    /// Admission outcomes are distinct from created-child totals.
    pub(crate) admission_diagnostics: AdmissionDiagnostics,
    /// Live `D_evict` — adjusted by `adjust_depth_gates()` (ADR-M-017).
    /// Initialized to `config.depth_evict`.
    pub(crate) live_depth_evict: u32,
    /// Live `D_create` — adjusted by `adjust_depth_gates()` (ADR-M-017).
    /// Initialized to `config.depth_create`.
    pub(crate) live_depth_create: u32,
    /// Buffer zone width: `config.depth_evict − config.depth_create`.
    /// Computed once at construction; preserved across all adjustments.
    pub(crate) depth_buffer: u32,
    /// Headroom: `3^(buffer+1)`. Maximum entries immune to eviction
    /// at the depth floor (ADR-M-018).
    pub(crate) headroom: usize,
    /// Internal soft limit: `budget − max(headroom, 2*(D_c−1))`.
    /// Recomputed dynamically every `adjust_depth_gates()` call so
    /// that the invariant `S + 2*(D_c−1) ≤ H` always holds, where
    /// `H = budget` (ADR-M-018).  Panics if the value falls below 1.
    pub(crate) soft_limit: Option<usize>,

    /// Live plateau mirror of the G-Tree contour (ADR-M-026).
    ///
    /// Keyed by `BasisEdge` (P-I1 tiling). Maintained incrementally
    /// by observe, split, evict, and decay. Always up to date.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) plateaus: BTreeMap<BasisEdge<C>, Plateau<C, V>>,

    /// Private evidence for the public plateau value mirror.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) plateau_radii: <<V as Accumulator>::Consistency as SealedPolicy<V>>::PlateauRadii<C>,

    /// Work-list of semi-internal basis elements that may violate
    /// P-I4 (thatch one-hop).  Populated by `place_basis_element`;
    /// drained by `repair_p_i4`.  Mirrors the `violations` queue
    /// pattern used for V-I3.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) pending_p_i4: Vec<(GSlotPointer, BasisEdge<C>)>,

    /// Bidirectional basis ↔ plateau edge bookkeeping.
    ///
    /// Tracks which G-nodes are basis elements and which plateau
    /// they belong to. Invariant: `plateaus.keys()` and
    /// `plateau_basis.forward.keys()` are identical sets.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) plateau_basis: PlateauBasis<C>,

    /// Dirty flag for `normalize_plateaus()` (ADR-M-031 Phase 4).
    ///
    /// **Set by** any path that may invalidate the plateau map:
    /// - `plateau_after_bootstrap_split` — contour refinement (§IDEA M-10.3)
    /// - `plateau_after_catalytic_split` — contour refinement (§IDEA M-10.2)
    /// - `plateau_after_legacy_promotes_batched` — contour restoration (§IDEA M-11.6)
    /// - `evict_candidates` — contour simplification (§IDEA M-12), when `evicted > 0`
    /// - `decay_uniform` / `decay_selective` — before their normalize calls
    ///
    /// **Checked by** `normalize_plateaus` — early return when `false`,
    /// then cleared before proceeding.
    #[cfg(feature = "dynamic-contour-tracking")]
    pub(crate) plateaus_dirty: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
/// Publication state for the graph's common mutation boundary.
pub enum CommitState {
    Ready,
    Interrupted,
}

/// Holds exclusive mutation authority from preparation through finalization.
///
/// Callers arm immediately before the first graph write and complete only after
/// all nested structural work and evidence recording have finished.
pub struct MutationScope<'a, C: Coordinate, V: Accumulator + crate::traits::Inspectable, const N: u32> {
    pub(crate) graph: &'a mut GvGraph<C, V, N>,
    armed: bool,
    completed: bool,
    pub(crate) maintenance_active: bool,
    governance_guard: Option<crate::traits::consistency::GovernanceGuard>,
    legacy_invalid_own: Option<V>,
}

impl<'a, C: Coordinate, V: Accumulator + crate::traits::Inspectable, const N: u32> MutationScope<'a, C, V, N> {
    /// Refuse an interrupted owner before preparation can publish a write.
    pub(crate) fn new(graph: &'a mut GvGraph<C, V, N>) -> Self {
        Self::try_new(graph).unwrap_or_else(|failure| failure.panic_legacy())
    }

    /// Retain the pre-write ownership refusal for the owning mutation surface.
    pub(crate) fn try_new(graph: &'a mut GvGraph<C, V, N>) -> Result<Self, crate::rebalance::RepairFailure> {
        if graph.commit_state != CommitState::Ready {
            return Err(crate::rebalance::RepairFailure::AlreadyDegraded);
        }
        Ok(Self {
            graph,
            armed: false,
            completed: false,
            maintenance_active: false,
            governance_guard: None,
            legacy_invalid_own: None,
        })
    }

    /// Validate a staged own value without placing it in a typed refusal.
    pub(crate) fn validate_prospective_own(&mut self, value: V) -> Result<(), crate::rebalance::RepairFailure> {
        if prospective_own_is_valid(value) {
            Ok(())
        } else {
            self.legacy_invalid_own = Some(value);
            Err(crate::rebalance::RepairFailure::InvalidOwn)
        }
    }

    /// Adapt the value-free refusal at the legacy boundary using the staged value.
    ///
    /// # Panics
    ///
    /// Always panics with the declared legacy payload for the failure.
    pub(crate) fn panic_legacy_failure(&self, failure: crate::rebalance::RepairFailure) -> ! {
        if failure == crate::rebalance::RepairFailure::InvalidOwn
            && let Some(value) = self.legacy_invalid_own
        {
            panic!("stored own value is outside the declared domain: {value:?}");
        }
        failure.panic_legacy()
    }

    /// Publish interruption before the first graph write; nested work shares this scope.
    pub(crate) fn arm(&mut self) {
        debug_assert!(!self.completed, "mutation scope cannot arm after completion");
        if self.armed {
            return;
        }
        self.graph.commit_state = CommitState::Interrupted;
        self.armed = true;
        self.governance_guard =
            <V::Consistency as SealedPolicy<V>>::begin_mutation(policy_permit(), &self.graph.consistency_evidence);
    }

    /// Publish readiness after all trailing repair and evidence recording.
    /// An unarmed scope has made no graph write, so completion returns early.
    /// The private test wrapper lends its scope to primitive sequences, which
    /// is why this method retains a mutable receiver instead of consuming it.
    pub(crate) fn complete(&mut self) {
        if !self.armed {
            return;
        }
        if let Some(guard) = self.governance_guard.take() {
            self.graph.finish_governance(Some(guard));
        }
        self.graph.commit_state = CommitState::Ready;
        self.completed = true;
    }
}

#[cfg(test)]
impl<C: Coordinate, V: Accumulator + crate::traits::Inspectable, const N: u32> GvGraph<C, V, N> {
    /// Run a private primitive sequence under one common owner.
    pub(crate) fn with_test_mutation<R>(&mut self, f: impl FnOnce(&mut MutationScope<'_, C, V, N>) -> R) -> R {
        let mut scope = MutationScope::new(self);
        f(&mut scope)
    }
}

impl<C: Coordinate, V: Accumulator + crate::traits::Inspectable, const N: u32> std::ops::Deref for MutationScope<'_, C, V, N> {
    type Target = GvGraph<C, V, N>;

    fn deref(&self) -> &Self::Target {
        self.graph
    }
}

impl<C: Coordinate, V: Accumulator + crate::traits::Inspectable, const N: u32> std::ops::DerefMut for MutationScope<'_, C, V, N> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.graph
    }
}

impl<C: Coordinate, V: Accumulator + crate::traits::Inspectable, const N: u32> Drop for MutationScope<'_, C, V, N> {
    fn drop(&mut self) {
        if self.armed && !self.completed {
            self.graph.commit_state = CommitState::Interrupted;
        }
    }
}

impl<C: Coordinate, V: Accumulator, const N: u32> GvGraph<C, V, N> {
    /// The private checked route's committed operating target.
    #[cfg(test)]
    pub(crate) fn checked_maintenance_target(&self) -> Option<u32> {
        if PAUSE_CHECKED_MAINTENANCE.with(std::cell::Cell::get) {
            return None;
        }
        self.committed_limits.as_ref().and_then(|limits| limits.soft_target())
    }

    /// Public construction keeps legacy reserve maintenance until activation.
    #[cfg(not(test))]
    pub(crate) const fn checked_maintenance_target(&self) -> Option<u32> {
        let _ = self;
        None
    }

    /// The arena's occupied population is the creation authority.
    #[cfg(test)]
    pub(crate) fn admits_g_growth(&self, growth: u32) -> bool {
        self.creation_admission(false).permits_growth(&self.gnodes, growth)
    }

    /// Carry the committed ceiling into repair without reading a delayed count.
    #[cfg(test)]
    pub(crate) fn creation_admission(&self, maintenance: bool) -> crate::rebalance::CreationAdmission {
        if let Some(limits) = &self.committed_limits {
            return crate::rebalance::CreationAdmission::Checked {
                ceiling: limits.effective().map(crate::config::NodeBudget::ceiling),
                maintenance,
            };
        }
        crate::rebalance::CreationAdmission::Legacy
    }

    #[cfg(not(test))]
    pub(crate) const fn creation_admission(&self, _maintenance: bool) -> crate::rebalance::CreationAdmission {
        let _ = self;
        crate::rebalance::CreationAdmission::Legacy
    }

    /// Keep a checked graph's stored population current at each allocation.
    #[cfg(test)]
    pub(crate) fn note_g_creation(&mut self) {
        if self.committed_limits.is_some() {
            self.node_count = self.gnodes.count();
            if crate::graph_extract::CAPTURE_BULK_ITEM.with(std::cell::Cell::get) {
                crate::graph_extract::BULK_CREATION_COUNTS.with(|counts| counts.borrow_mut().push(self.gnodes.count()));
            }
        }
    }

    pub(crate) fn entries_finite(&self) -> bool {
        <V::Consistency as SealedPolicy<V>>::nonfinite_entries(policy_permit(), &self.consistency_evidence) == Some(0)
    }

    pub(crate) fn finish_governance(&self, guard: Option<crate::traits::consistency::GovernanceGuard>) {
        let Some(guard) = guard else { return };
        let established = V::DOMAIN == crate::traits::ValueDomain::NonNegative
            && <V::Consistency as SealedPolicy<V>>::governance_eligible(policy_permit(), &self.consistency_evidence)
            && self.violations.is_empty();
        #[cfg(debug_assertions)]
        if established {
            let actual_nonfinite = self
                .vnodes
                .iter_occupied()
                .filter(|(_, node)| {
                    matches!(node.kind, crate::vnode::VKind::Entry { .. })
                        && !<V::Consistency as SealedPolicy<V>>::finite_entry(policy_permit(), node.intensity_value())
                })
                .count();
            let count_matches = u64::try_from(actual_nonfinite).ok()
                == <V::Consistency as SealedPolicy<V>>::nonfinite_entries(policy_permit(), &self.consistency_evidence);
            let copies_match = self.vnodes.iter_occupied().all(|(_, node)| match &node.kind {
                crate::vnode::VKind::Entry { gnode, .. } => {
                    self.gnodes.is_occupied(gnode.index()) && self.gnodes.get(gnode.index()).own_value() == node.intensity_value()
                }
                crate::vnode::VKind::Structural { .. } => true,
            });
            debug_assert!(count_matches, "maintained nonfinite entry count differs from the V tree");
            debug_assert!(copies_match, "G own and V entry copies differ at governance completion");
            debug_assert!(
                crate::rebalance::find_violated_nodes(&self.vnodes).is_empty(),
                "governance completion left a key violation"
            );
        }
        guard.complete(established);
    }

    /// Withdraw count availability from a non-ready checker snapshot without
    /// modifying stored evidence. This does not make arbitrary interrupted
    /// structure safe to traverse or grant a public inspection contract.
    pub(crate) fn consistency_snapshot(&self) -> <<V as Accumulator>::Consistency as SealedPolicy<V>>::Evidence {
        let mut evidence = self.consistency_evidence.clone();
        if self.commit_state != CommitState::Ready {
            <V::Consistency as SealedPolicy<V>>::withdraw_count(policy_permit(), &mut evidence);
        }
        for (_, node) in self.gnodes.iter_occupied() {
            <V::Consistency as SealedPolicy<V>>::own(policy_permit(), &mut evidence, node.own_value());
        }
        evidence
    }

    /// Create a new `GvGraph` with the given configuration.
    ///
    /// Initializes both trees with a single shared G-node covering
    /// the full domain `[0, 2^N)` (§IDEA M-15).
    ///
    /// # Panics
    ///
    /// - If `N > C::BITS` (compile-time domain validation).
    /// - If the split threshold does not compare strictly above neutral importance.
    /// - If `config.depth_create >= config.depth_evict` under the current depth-gate constraint.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::{GvGraph, Config};
    /// let cfg = Config {
    ///     split_threshold: 5u64,
    ///     depth_create: 3,
    ///     depth_evict: 6,
    ///     budget: None,
    ///     alpha_relax: 0.75,
    ///     bounded_eviction: true,
    /// };
    /// let g = GvGraph::<u64, u64, 8>::new(cfg);
    /// assert_eq!(g.node_count(), 1);
    /// assert_eq!(g.terminal_count(), 1);
    /// ```
    #[must_use]
    pub fn new(config: Config<V>) -> Self {
        // Compile-time domain validation (§IDEA M-15.1).
        const { assert!(N <= C::BITS, "N must be <= C::BITS") };

        config.validate();

        let mut gnodes = Arena::with_public_handles();
        let mut vnodes = Arena::new();

        // Create the root G-node covering [0, 2^N).
        let root_gnode = GNode::root(C::zero());
        let (idx, _generation) = gnodes.alloc(root_gnode);
        let g_root_slot = GSlotPointer::from_index(idx);

        // Create the root V-entry for the G-root.
        let root_entry = VNode {
            intensity: crate::traits::consistency::Tracked::zero(),
            parent: None,
            cached_depth: AtomicU32::new(0), // Root entry is at depth 0
            kind: crate::vnode::VKind::Entry {
                gnode: g_root_slot,
                is_exposed: true,
                is_evictable: true,
            },
        };
        let v_root_id = VSlotPointer::from_index(vnodes.alloc(root_entry).0);
        gnodes.get_mut(g_root_slot.index()).entry = Some(v_root_id);

        let live_depth_evict = config.depth_evict;
        let live_depth_create = config.depth_create;
        let depth_buffer = config.depth_evict - config.depth_create;
        // This is reachable even when the budget check stands down, so retain
        // the helper's saturated verdict in the stored headroom.
        let headroom = structural_headroom(depth_buffer);
        let convergence_steps = (live_depth_create as usize).saturating_sub(1);
        let required_headroom = required_headroom(headroom, convergence_steps);
        let soft_limit = config.budget.map(|b| {
            // The configuration guard has already refused an insufficient
            // budget; saturation keeps this second line of defence from
            // wrapping before its assertion can name the invariant failure.
            let s = b.saturating_sub(required_headroom);
            assert!(s >= 1, "soft_limit must be >= 1 (budget={b}, headroom={required_headroom})");
            s
        });

        // Plateau mirror: root G-node is the sole terminal, forming
        // one plateau covering the full domain.
        #[cfg(feature = "dynamic-contour-tracking")]
        let (plateaus, plateau_basis) = {
            let root_key = BasisEdge(crate::Endpoint::Value(C::zero()));
            let root_depth = 0;
            let mut pb = PlateauBasis::new();
            pb.insert(root_key, g_root_slot);
            let mut map = BTreeMap::new();
            map.insert(
                root_key,
                Plateau {
                    basis_edge: root_key,
                    start: C::zero(),
                    end: C::domain_end(N),
                    depth: root_depth,
                    sum: V::zero(),
                },
            );
            (map, pb)
        };

        #[cfg(feature = "dynamic-contour-tracking")]
        let mut plateau_radii: <<V as Accumulator>::Consistency as SealedPolicy<V>>::PlateauRadii<C> =
            crate::traits::consistency::RadiusMap::empty(radius_permit());
        #[cfg(feature = "dynamic-contour-tracking")]
        crate::traits::consistency::RadiusMap::put_radius(
            &mut plateau_radii,
            radius_permit(),
            BasisEdge(crate::Endpoint::Value(C::zero())),
            crate::traits::consistency::Tracked::<V>::zero().parts().1,
        );

        let mut consistency_evidence = <V::Consistency as SealedPolicy<V>>::new_evidence(policy_permit());
        <V::Consistency as SealedPolicy<V>>::initialize_governance(policy_permit(), &mut consistency_evidence);

        Self {
            commit_state: CommitState::Ready,
            consistency_evidence,
            gnodes,
            vnodes,
            g_root: g_root_slot,
            v_root: Some(v_root_id),
            config,
            #[cfg(test)]
            committed_limits: None,
            violations: Vec::new(),
            node_count: 1,
            terminal_count: 1,
            structural_mutation_counts: StructuralMutationCounts::default(),
            admission_diagnostics: AdmissionDiagnostics::default(),
            live_depth_evict,
            live_depth_create,
            depth_buffer,
            headroom,
            soft_limit,
            #[cfg(feature = "dynamic-contour-tracking")]
            plateaus,
            #[cfg(feature = "dynamic-contour-tracking")]
            plateau_radii,
            #[cfg(feature = "dynamic-contour-tracking")]
            pending_p_i4: Vec::new(),
            #[cfg(feature = "dynamic-contour-tracking")]
            plateau_basis,
            #[cfg(feature = "dynamic-contour-tracking")]
            plateaus_dirty: false,
        }
    }

    /// Install checked limits without changing the public construction path.
    #[cfg(test)]
    pub(crate) fn new_with_checked_limits(checked: crate::config::CheckedConfig<C, V, N>) -> Self {
        let (threshold, creation_depth, limits) = checked.into_parts();
        // Checked limits govern creation admission. The legacy eviction depth
        // still selects manual-sweep candidates and reaches every repair drain.
        let mut graph = Self::new(Config {
            split_threshold: threshold.value(),
            depth_create: 1,
            depth_evict: 2,
            budget: None,
            alpha_relax: 0.75,
            bounded_eviction: true,
        });
        graph.live_depth_create = creation_depth.value();
        graph.committed_limits = Some(Arc::new(limits));
        graph
    }

    /// Total number of live G-nodes.
    ///
    /// Starts at 1 (the root), increases by 2 per split and by 1 per
    /// restoration, and decreases by 1 per eviction. O(1).
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// # let cfg = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: None,
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let mut g = GvGraph::<u64, u64, 8>::new(cfg);
    /// // A fresh graph has exactly one node (the root).
    /// assert_eq!(g.node_count(), 1);
    ///
    /// // After enough observations to trigger a split the count grows.
    /// for _ in 0..10 {
    ///     g.observe(42, 1u64);
    /// }
    /// assert!(g.node_count() > 1);
    /// ```
    #[must_use]
    #[inline]
    pub const fn node_count(&self) -> u32 {
        self.node_count
    }

    /// Number of terminal G-nodes (leaves with zero G-children).
    ///
    /// Maintained incrementally: +1 net per split, −1 per eviction
    /// (unless the parent becomes terminal, in which case net 0).
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// # let cfg = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: None,
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let mut g = GvGraph::<u64, u64, 8>::new(cfg);
    /// // The root is the sole terminal in a fresh graph.
    /// assert_eq!(g.terminal_count(), 1);
    ///
    /// // Splits increase the terminal count.
    /// for _ in 0..10 {
    ///     g.observe(42, 1u64);
    /// }
    /// assert!(g.terminal_count() >= 2);
    /// ```
    #[must_use]
    #[inline]
    pub const fn terminal_count(&self) -> u32 {
        self.terminal_count
    }

    /// Number of semi-internal G-nodes — those carrying exactly one G-child.
    ///
    /// Semi-internal nodes are part of the observation-receiving contour: the
    /// half that was never subdivided still accumulates locally, so the node
    /// is a cell in its own right as well as an ancestor.
    ///
    /// Counted by scanning the G-node arena rather than maintained
    /// incrementally, because the transitions that create and remove a
    /// semi-internal node are spread across splitting, eviction and
    /// restoration; a counter threaded through all of them would have to be
    /// right at every site to be trustworthy at any. The scan visits every
    /// slot the arena has allocated and filters on occupancy, and freed slots
    /// are kept on a free list for reuse rather than released, so the cost is
    /// linear in the arena's slot length — the high-water mark of the live
    /// node count — rather than in the current one: a graph that has shrunk
    /// through eviction still pays for its peak. A configured `budget` is a
    /// ceiling on the live count at every step, so it bounds that peak too;
    /// without one neither is bounded.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// # let cfg = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: None,
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let g = GvGraph::<u64, u64, 8>::new(cfg);
    /// // A fresh graph is a single terminal root, so no node is half subdivided.
    /// assert_eq!(g.semi_internal_count(), 0);
    /// ```
    #[must_use]
    pub fn semi_internal_count(&self) -> u32 {
        let live = self.gnodes.iter_occupied().filter(|(_, g)| g.is_semi_internal()).count();
        u32::try_from(live).unwrap_or(u32::MAX)
    }

    /// Return the monotonic structural-mutation totals for this graph.
    ///
    /// A fresh graph starts at zero. Replacing a graph with a newly constructed
    /// one therefore establishes a new counter epoch; callers that report
    /// interval deltas should snapshot this value immediately after construction
    /// or replacement so the replacement itself is never reported as a mutation.
    #[must_use]
    #[inline]
    pub const fn structural_mutation_counts(&self) -> StructuralMutationCounts {
        self.structural_mutation_counts
    }

    // Plateau tracking methods (plateaus, build_plateaus, plateau_basis,
    // debug_plateau_basis, recompute_plateau, place_basis_element,
    // place_subtree_basis_elements, consolidate_basis_up, normalize_plateaus,
    // consolidate_all_basis, debug_check_plateau_sums,
    // fixup_plateau, repair_p_i4, split_for_p_i4, find_boundary_node,
    // plateau_after_observe, plateau_after_bootstrap_split,
    // plateau_after_catalytic_split, plateau_after_legacy_promote,
    // plateau_recompute_sums) live in graph_plateau.rs — see ADR-M-030 Phase B.

    /// Reference to the current configuration.
    ///
    /// Returns the [`Config`] supplied at construction time.
    /// Useful for inspecting thresholds and depth gates from
    /// generic code that holds only a `&GvGraph`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// # let config = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: None,
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let g = GvGraph::<u64, u64, 8>::new(config);
    /// assert_eq!(g.config().split_threshold, 5u64);
    /// assert_eq!(g.config().depth_create, 3);
    /// assert_eq!(g.config().depth_evict, 6);
    /// ```
    #[must_use]
    #[inline]
    pub const fn config(&self) -> &Config<V> {
        &self.config
    }

    /// The configured hard node-count ceiling, or `None` if unbounded.
    ///
    /// Shorthand for `self.config().budget`. Useful in generic code
    /// that only needs to inspect the budget without borrowing the
    /// full `Config`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// // Unbounded graph.
    /// # let config = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: None,
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let g = GvGraph::<u64, u64, 8>::new(config);
    /// assert_eq!(g.budget(), None);
    ///
    /// // Budgeted graph.
    /// # let config2 = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: Some(500),
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let g2 = GvGraph::<u64, u64, 8>::new(config2);
    /// assert_eq!(g2.budget(), Some(500));
    /// ```
    #[must_use]
    #[inline]
    pub const fn budget(&self) -> Option<usize> {
        self.config.budget
    }

    // Budget enforcement, depth-gate adjustment, eviction orchestration,
    // and handle_legacy_promotes live in graph_budget.rs — see ADR-M-030
    // Phase E.

    /// The G-Tree root handle (always valid).
    ///
    /// Returns the [`GNodeId`] of the root G-node, which covers the
    /// entire domain `[0, 2^N)`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// # let cfg = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: None,
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let g = GvGraph::<u64, u64, 8>::new(cfg);
    /// let root = g.g_root();
    /// // Root is always at index 0.
    /// assert_eq!(root.index(), 0);
    /// ```
    #[must_use]
    #[inline]
    pub fn g_root(&self) -> GNodeId {
        self.gnode_id_from_slot(self.g_root)
    }

    /// Build a public G-node handle from an internal slot handle.
    #[must_use]
    #[inline]
    pub(crate) fn gnode_id_from_slot(&self, slot: GSlotPointer) -> GNodeId {
        GNodeId::from_parts(slot.index(), self.gnodes.generation(slot.index()))
    }

    /// Resolve a public G-node handle to an internal slot.
    ///
    /// Returns `None` when the slot is unknown or currently not occupied.
    /// Panics when the generation does not match the slot's current
    /// generation (stale-handle detection, ADR-M-040).
    #[must_use]
    #[inline]
    pub(crate) fn resolve_gnode_id(&self, id: GNodeId, context: &str) -> Option<GSlotPointer> {
        let index = id.index();
        if index >= self.gnodes.slot_len() {
            return None;
        }
        let current_generation = self.gnodes.generation(index);
        assert!(
            id.generation() == current_generation,
            "{context}: stale GNodeId (index {}, generation {}) does not match current generation {}",
            index,
            id.generation(),
            current_generation
        );
        if !self.gnodes.is_occupied(index) {
            return None;
        }
        Some(id.slot())
    }

    /// The V-Tree root handle (diagnostic / testing affordance).
    ///
    /// Always `Some` after construction — the root V-entry is
    /// created alongside the root G-node by [`GvGraph::new`].
    ///
    /// `VSlotPointer` has no public consuming methods — this accessor
    /// exists for diagnostic and crate-level testing only
    /// (ADR-M-032 surface assignment test, handle test).
    #[must_use]
    #[inline]
    pub(crate) const fn v_root(&self) -> Option<VSlotPointer> {
        self.v_root
    }

    /// Total accumulated value across the entire domain.
    ///
    /// Equivalent to the G-root's `sum` field — the aggregate of
    /// every observation ever applied to the graph.  O(1).
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// # let cfg = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: None,
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let mut g = GvGraph::<u64, u64, 8>::new(cfg);
    /// assert_eq!(g.total_sum(), 0u64);
    ///
    /// g.observe(10, 3u64);
    /// g.observe(20, 7u64);
    /// assert_eq!(g.total_sum(), 10u64);
    /// ```
    // NOTE: not `const fn` because `Arena::get` indexes into a `Vec`,
    // and `Vec::as_slice()` only became const in Rust 1.86.  Promote
    // to `const fn` once the workspace MSRV reaches 1.86+.
    #[must_use]
    #[inline]
    pub fn total_sum(&self) -> V {
        self.gnodes.get(self.g_root.index()).sum_value()
    }

    /// Read-only access to the G-node arena.
    ///
    /// `pub(crate)` — Surface 3 (Emulsion). External consumers use
    /// the public query surface (`get`, `range_sum`, `plateaus`,
    /// `sample`, `extract`, `layers`) instead.
    #[must_use]
    #[inline]
    pub(crate) const fn gnodes(&self) -> &Arena<GNode<C, V>> {
        &self.gnodes
    }

    /// Read-only access to the V-node arena.
    ///
    /// `pub(crate)` — Surface 3 (Emulsion).
    #[must_use]
    #[inline]
    pub(crate) const fn vnodes(&self) -> &Arena<VNode<V>> {
        &self.vnodes
    }

    /// Whether there are unresolved violations in the work queue.
    ///
    /// After any public mutation ([`observe`](Self::observe),
    /// [`decay`](Self::decay), [`check_evictions`](Self::check_evictions))
    /// returns, the violation queue is always fully drained — so
    /// this returns `false` in normal use.  It exists for diagnostics
    /// and invariant assertions.
    ///
    /// `pub(crate)` — Surface 3 (Emulsion). Test-only.
    #[cfg(test)]
    #[must_use]
    #[inline]
    pub(crate) const fn has_pending_violations(&self) -> bool {
        !self.violations.is_empty()
    }

    /// Current (dynamic) `D_evict` depth gate
    ///
    /// Entries deeper than `D_evict` in the V-Tree are eligible for
    /// eviction.  Starts at [`Config::depth_evict`] and adjusts
    /// dynamically when a budget is set (ADR-M-017).
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// # let cfg = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: None,
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let g = GvGraph::<u64, u64, 8>::new(cfg);
    /// assert_eq!(g.depth_evict(), 6);
    /// ```
    #[must_use]
    #[inline]
    pub const fn depth_evict(&self) -> u32 {
        self.live_depth_evict
    }

    /// Current (dynamic) `D_create` depth gate
    ///
    /// Splits are only authorized when the target entry's V-depth
    /// is at most `D_create`.  Starts at [`Config::depth_create`]
    /// and moves in lockstep with `D_evict` to preserve the buffer
    /// zone (ADR-M-017).
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// # let cfg = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: None,
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let g = GvGraph::<u64, u64, 8>::new(cfg);
    /// assert_eq!(g.depth_create(), 3);
    /// assert!(g.depth_create() < g.depth_evict());
    /// ```
    #[must_use]
    #[inline]
    pub const fn depth_create(&self) -> u32 {
        self.live_depth_create
    }

    /// Buffer zone width (`D_evict − D_create`), fixed at construction
    ///
    /// The buffer zone separates the creation and eviction gates so
    /// that newly-split entries have room to prove their significance
    /// before becoming eviction-eligible.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// # let cfg = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: None,
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let g = GvGraph::<u64, u64, 8>::new(cfg);
    /// // buffer = D_evict − D_create = 6 − 3 = 3.
    /// assert_eq!(g.depth_buffer(), 3);
    /// assert_eq!(g.depth_buffer(), g.depth_evict() - g.depth_create());
    /// ```
    #[must_use]
    #[inline]
    pub const fn depth_buffer(&self) -> u32 {
        self.depth_buffer
    }

    /// Headroom: $3^{(\text{buffer}+1)}$ — worst-case entries immune
    /// to eviction at the depth floor (ADR-M-018)
    ///
    /// With V-Tree branching factor up to 3, at most
    /// $3^{(\text{buffer}+1)}$ entries can reside between the root
    /// and `D_evict`.  These entries are not evictable, so any
    /// configured budget must exceed this value.
    ///
    /// A depth buffer wide enough to overflow the exponent saturates the
    /// figure at the top of the range instead of wrapping, so the reading
    /// stays a ceiling no budget can clear rather than becoming a small
    /// number a budget could accidentally satisfy.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// # let cfg = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: None,
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let g = GvGraph::<u64, u64, 8>::new(cfg);
    /// // buffer = 3, so headroom = 3^(3+1) = 81.
    /// assert_eq!(g.headroom(), 81);
    /// assert_eq!(g.headroom(), 3usize.pow(g.depth_buffer() + 1));
    /// ```
    #[must_use]
    #[inline]
    pub const fn headroom(&self) -> usize {
        self.headroom
    }

    /// Internal soft limit, or `None` if no budget
    ///
    #[allow(clippy::doc_markdown)]
    /// $S = \text{budget} - \max(\text{headroom},\; 2(D_c - 1))$
    ///
    /// When `node_count` exceeds the soft limit, depth-gate
    /// tightening and eviction are triggered.  Recomputed
    /// dynamically as `D_create` adjusts (ADR-M-018).
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// // Unbounded — no soft limit.
    /// # let cfg = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: None,
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let g = GvGraph::<u64, u64, 8>::new(cfg);
    /// assert_eq!(g.soft_limit(), None);
    ///
    /// // Budgeted — soft limit is budget minus headroom.
    /// # let cfg2 = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: Some(500),
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let g2 = GvGraph::<u64, u64, 8>::new(cfg2);
    /// let s = g2.soft_limit().unwrap();
    /// assert!(s < 500);
    /// assert_eq!(s, 500 - g2.headroom()); // headroom = 81 > 2*(3−1)
    /// ```
    #[must_use]
    #[inline]
    pub const fn soft_limit(&self) -> Option<usize> {
        self.soft_limit
    }

    // ── Shared helpers (Phase 4) ────────────────────────────────

    /// Read the stored G-Tree depth of a node.
    #[must_use]
    #[inline]
    pub(crate) fn gnode_depth(&self, gid: GSlotPointer) -> u32 {
        let g = self.gnodes.get(gid.index());
        g.depth
    }

    // Sampling, point query, and range query methods live in
    // graph_query.rs — see ADR-M-030 Phase C.

    // PEWEI extraction, layer iteration, from_observations, and Extend
    // live in graph_extract.rs — see ADR-M-030 Phase D.

    // ── Sentinel integration API (ADR-M-036) ──────────────────────

    /// Read-only snapshot of a G-node's spatial extent and accumulation.
    ///
    /// Returns `None` if `id` does not refer to a live G-node.
    ///
    /// The returned [`Node`] is a `Copy` snapshot — it does not
    /// borrow the graph. For mutable child linkage (left, right), see
    /// [`gnode_children()`](Self::gnode_children).
    ///
    /// # Cost
    ///
    /// $O(1)$ — single arena lookup plus depth computation.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::{Config, GvGraph, GState};
    ///
    /// let cfg = Config {
    ///     split_threshold: 5u64,
    ///     depth_create: 3,
    ///     depth_evict: 6,
    ///     budget: None,
    ///     alpha_relax: 0.75,
    ///     bounded_eviction: true,
    /// };
    /// let mut g = GvGraph::<u64, u64, 8>::new(cfg);
    /// g.observe(42, 10u64);
    ///
    /// // Root is always live.
    /// let info = g.gnode_info(g.g_root()).unwrap();
    /// assert_eq!(info.start, 0);
    /// assert_eq!(info.end, torrust_mudlark::Endpoint::Value(256));
    /// ```
    #[must_use]
    pub fn gnode_info(&self, id: GNodeId) -> Option<Node<C, V>> {
        let slot = self.resolve_gnode_id(id, "gnode_info")?;
        let g = self.gnodes.get(slot.index());
        Some(Node {
            start: g.lo,
            end: g.end(N),
            own: g.own_value(),
            sum: g.sum_value(),
            depth: g.depth,
            state: g.state(),
            gnode_id: id,
            parent: g.parent.map(|parent| self.gnode_id_from_slot(parent)),
        })
    }

    /// Current child handles of a G-node (left, right).
    ///
    /// Returns `None` if `id` does not refer to a live G-node.
    /// Handles are live at snapshot time but may become stale after
    /// `observe()` or `decay()`.
    ///
    /// For the stable parent pointer, see
    /// [`gnode_info()`](Self::gnode_info) → [`Node::parent`](crate::Node::parent).
    ///
    /// # Cost
    ///
    /// $O(1)$ — single arena lookup.
    ///
    /// # Examples
    ///
    /// Walk from the root to collect all live G-node handles:
    ///
    /// ```
    /// use torrust_mudlark::{Config, GvGraph};
    ///
    /// let cfg = Config {
    ///     split_threshold: 5u64,
    ///     depth_create: 3,
    ///     depth_evict: 6,
    ///     budget: None,
    ///     alpha_relax: 0.75,
    ///     bounded_eviction: true,
    /// };
    /// let mut g = GvGraph::<u64, u64, 8>::new(cfg);
    /// g.observe(42, 10u64);
    ///
    /// // DFS walk collecting all G-node handles.
    /// let mut stack = vec![g.g_root()];
    /// let mut visited = Vec::new();
    /// while let Some(id) = stack.pop() {
    ///     visited.push(id);
    ///     if let Some(ch) = g.gnode_children(id) {
    ///         stack.extend(ch.left);
    ///         stack.extend(ch.right);
    ///     }
    /// }
    /// // Root split ⇒ at least three nodes.
    /// assert!(visited.len() >= 3);
    /// ```
    #[doc(hidden)]
    #[must_use]
    pub fn gnode_children(&self, id: GNodeId) -> Option<GNodeChildren> {
        let slot = self.resolve_gnode_id(id, "gnode_children")?;
        let g = self.gnodes.get(slot.index());
        Some(GNodeChildren {
            left: g.left.map(|left| self.gnode_id_from_slot(left)),
            right: g.right.map(|right| self.gnode_id_from_slot(right)),
        })
    }

    /// Whether `ancestor` is a proper ancestor of `descendant` in
    /// the G-Tree (i.e., `descendant` is in `ancestor`'s subtree
    /// and `ancestor ≠ descendant`).
    ///
    /// Uses interval containment: `ancestor` is an ancestor of
    /// `descendant` iff `ancestor.lo <= descendant.lo` and
    /// `ancestor.hi >= descendant.hi` and the intervals are not
    /// equal.
    ///
    /// Returns `false` if either handle is not live.
    ///
    /// # Cost
    ///
    /// $O(1)$ — two arena lookups plus interval comparison.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::{Config, GvGraph};
    ///
    /// let cfg = Config {
    ///     split_threshold: 5u64,
    ///     depth_create: 3,
    ///     depth_evict: 6,
    ///     budget: None,
    ///     alpha_relax: 0.75,
    ///     bounded_eviction: true,
    /// };
    /// let mut g = GvGraph::<u64, u64, 8>::new(cfg);
    /// g.observe(42, 10u64);
    ///
    /// let root = g.g_root();
    /// // Root is ancestor of every other node.
    /// for (_layer, node) in g.layers() {
    ///     if node.gnode_id != root {
    ///         assert!(g.is_ancestor_of(root, node.gnode_id));
    ///     }
    /// }
    /// // A node is not its own proper ancestor.
    /// assert!(!g.is_ancestor_of(root, root));
    /// ```
    #[must_use]
    pub fn is_ancestor_of(&self, ancestor: GNodeId, descendant: GNodeId) -> bool {
        let Some(ancestor_slot) = self.resolve_gnode_id(ancestor, "is_ancestor_of") else {
            return false;
        };
        let Some(descendant_slot) = self.resolve_gnode_id(descendant, "is_ancestor_of") else {
            return false;
        };
        let a = self.gnodes.get(ancestor_slot.index());
        let d = self.gnodes.get(descendant_slot.index());
        a.depth < d.depth && a.lo <= d.lo && a.end(N) >= d.end(N)
    }
}

// SpatialRead, SpatialWrite, and WeightedSampler trait impls live in
// graph_traits.rs — see ADR-M-030 Phase F.
