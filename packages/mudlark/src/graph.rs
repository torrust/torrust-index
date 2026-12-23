// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! The `GvGraph` — primary dual-tree value-stratified index.
//!
//! This module contains the top-level struct, configuration, and
//! initialization logic. See §IDEA M-15 for the initialization
//! specification.

#[cfg(feature = "dynamic-contour-tracking")]
use std::collections::BTreeMap;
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
/// use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
/// use torrust_mudlark::{CheckedConfig, GvGraph, StructuralMutationCounts};
///
/// let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// let mut graph = GraphOwner::<u64, u64, 8>::from_checked(cfg);
/// assert_eq!(graph.ready().unwrap().structural_mutation_counts(), StructuralMutationCounts::default());
///
/// graph.observe(42, 6u64).unwrap();
/// let counts = graph.ready().unwrap().structural_mutation_counts();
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

impl StructuralMutationCounts {
    pub(crate) const fn record_split(&mut self, diagnostics: &mut AdmissionDiagnostics) {
        AdmissionDiagnostics::increment_by(&mut self.splits, 2, &mut diagnostics.count_saturated);
    }

    pub(crate) const fn record_eviction(&mut self, diagnostics: &mut AdmissionDiagnostics) {
        AdmissionDiagnostics::increment_by(&mut self.evictions, 1, &mut diagnostics.count_saturated);
    }

    pub(crate) const fn record_restoration(&mut self, diagnostics: &mut AdmissionDiagnostics) {
        AdmissionDiagnostics::increment_by(&mut self.restorations, 1, &mut diagnostics.count_saturated);
    }
}

/// Private creation-decision diagnostics; saturation cannot change admission.
///
/// Its counters are present in library builds. The private flag also marks
/// loss of precision in the split, restoration and eviction counts; it never changes a mutation decision
/// (AC-I1, DC-018-4).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AdmissionDiagnostics {
    pub(crate) split_budget_refusals: u64,
    pub(crate) restoration_budget_refusals: u64,
    pub(crate) maintenance_suppressions: u64,
    pub(crate) split_policy_declines: u64,
    pub(crate) count_saturated: bool,
}

/// One storage owner for structural and admission diagnostic units.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MutationDiagnosticsState {
    pub(crate) structural: StructuralMutationCounts,
    pub(crate) admission: AdmissionDiagnostics,
}

impl AdmissionDiagnostics {
    const fn increment_by(counter: &mut u64, amount: u64, saturated: &mut bool) {
        if let Some(next) = counter.checked_add(amount) {
            *counter = next;
        } else {
            *counter = u64::MAX;
            *saturated = true;
        }
    }

    pub(crate) const fn split_refused(&mut self) {
        Self::increment_by(&mut self.split_budget_refusals, 1, &mut self.count_saturated);
    }

    pub(crate) const fn restoration_refused(&mut self) {
        Self::increment_by(&mut self.restoration_budget_refusals, 1, &mut self.count_saturated);
    }

    pub(crate) const fn restoration_suppressed(&mut self) {
        Self::increment_by(&mut self.maintenance_suppressions, 1, &mut self.count_saturated);
    }

    pub(crate) const fn split_policy_declined(&mut self) {
        Self::increment_by(&mut self.split_policy_declines, 1, &mut self.count_saturated);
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
/// The owning handle exposes and regresses a ready `GvGraph` — there is
/// no develop / fix / wash cycle. The operations map to
/// the silver halide lifecycle:
///
/// | Method | Phase | Silver halide equivalent |
/// |--------|-------|--------------------------|
/// | [`observe()`](crate::GraphOwner::observe) | **Expose** | Photon strike — accumulate intensity at a spatial cell; subdivide when the cell exceeds the split threshold |
/// | [`decay()`](crate::GraphOwner::decay) | **Regress** | Latent image regression — attenuate intensity; coarse structure persists, fine detail fades first (requires `V:` [`Attenuatable`](crate::Attenuatable)) |
/// | [`extract()`](Self::extract) | **Print** | Contact print — produce a detached, significance-ordered [`Pewei`](crate::Pewei) snapshot the caller owns |
///
/// Read-only operations leave the negative unchanged:
///
/// | Method | Analogy | Cost |
/// |--------|---------|------|
/// | [`get()`](Self::get) | Spot densitometer | $O(\text{depth})$ |
/// | [`plateaus()`](Self::plateaus) | Isodensity contour map | $O(1)$ borrow when the consistency check is inactive; the check rebuilds the reference |
/// | [`sample()`](Self::sample) | Random grain probe | Expected visits at most `H/log₂φ + O(1)` under exact nonnegative proportional weights and the V-tree uncle constraint; rounded conversion and floating-point selection need separate error accounts (requires `V:` [`Weighable`](crate::Weighable)) |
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
/// use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
/// use torrust_mudlark::{CheckedConfig, GvGraph};
///
/// // Configure the index over [0, 256).
/// let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
///
/// // Construct — one root node covers the full domain.
/// let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
/// assert_eq!(g.ready().unwrap().node_count(), 1);
///
/// // Observe: the G-Tree refines as intensity accumulates.
/// for i in 0..20 {
///     g.observe(i * 12, 1u64).unwrap();
/// }
/// assert!(g.ready().unwrap().node_count() > 1, "splits have refined the tree");
///
/// // Point query — which cell owns coordinate 42?
/// let cell = g.ready().unwrap().get(42);
/// assert!(cell.end.contains_from(cell.start, 42));
///
/// // Spatial contour projection.
/// let plateaus = g.ready().unwrap().plateaus();
/// assert!(plateaus.len() >= 1);
///
/// // PEWEI extraction (significance-ordered snapshot).
/// let pewei = g.ready().unwrap().extract();
/// assert!(pewei.layer_count() >= 1);
/// assert_eq!(g.ready().unwrap().total_sum(), 20);
/// ```
///
/// Full expose → regress → print lifecycle:
///
/// ```
/// use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
/// use torrust_mudlark::{CheckedConfig, GvGraph};
///
/// let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
///
/// // ① Expose — accumulate observations across the domain.
/// for i in 0..50 {
///     g.observe(i * 5, 2u64).unwrap();
/// }
/// let after_expose = g.ready().unwrap().total_sum();
/// assert_eq!(after_expose, 100);
///
/// // ② Regress — uniform half-life decay over the full tree.
/// let root = g.ready().unwrap().g_root();
/// g.decay(root, 0.5, 0.0).unwrap();
/// assert!(g.ready().unwrap().total_sum() < after_expose, "decay reduced intensity");
///
/// // ③ Print — detached significance-ordered snapshot.
/// let pewei = g.ready().unwrap().extract();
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
    /// One committed limit state governs every graph.
    pub(crate) committed_limits: Arc<crate::config::LimitState>,
    /// Fixed split threshold from checked construction.
    pub(crate) split_threshold: V,
    /// Violation work queue — scoped to one mutation batch (ADR-M-003).
    /// Built during propagation, drained by `rebalance()`, empty on
    /// return.
    pub(crate) violations: Vec<VSlotPointer>,
    /// Live G-node count, credited at creation and debited at removal.
    pub(crate) node_count: u32,
    /// Live terminal G-node count (nodes with zero G-children).
    /// Maintained incrementally by split (+1 net) and evict (−1 or 0).
    pub(crate) terminal_count: u32,
    /// Structural and admission counts share one saturation owner.
    pub(crate) mutation_diagnostics: MutationDiagnosticsState,
    /// Fixed maximum V-tree depth for new spatial splits.
    pub(crate) live_depth_create: u32,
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
enum ScopeStorage<'a, C: Coordinate, V: Accumulator, const N: u32> {
    #[cfg(test)]
    Graph(&'a mut GvGraph<C, V, N>),
    Owner(&'a mut crate::graph_owner::GraphOwner<C, V, N>),
}

pub struct MutationScope<'a, C: Coordinate, V: Accumulator + crate::traits::Inspectable, const N: u32> {
    storage: ScopeStorage<'a, C, V, N>,
    armed: bool,
    completed: bool,
    pub(crate) maintenance_active: bool,
    governance_guard: Option<crate::traits::consistency::GovernanceGuard>,
    legacy_invalid_own: Option<V>,
}

impl<'a, C: Coordinate, V: Accumulator + crate::traits::Inspectable, const N: u32> MutationScope<'a, C, V, N> {
    /// Refuse an interrupted owner before preparation can publish a write.
    #[cfg(test)]
    pub(crate) fn new(graph: &'a mut GvGraph<C, V, N>) -> Self {
        Self::try_new(graph).unwrap_or_else(|failure| failure.panic_legacy())
    }

    /// Retain the pre-write ownership refusal for the owning mutation surface.
    #[cfg(test)]
    pub(crate) fn try_new(graph: &'a mut GvGraph<C, V, N>) -> Result<Self, crate::rebalance::RepairFailure> {
        if graph.commit_state != CommitState::Ready {
            return Err(crate::rebalance::RepairFailure::AlreadyDegraded);
        }
        Ok(Self {
            storage: ScopeStorage::Graph(graph),
            armed: false,
            completed: false,
            maintenance_active: false,
            governance_guard: None,
            legacy_invalid_own: None,
        })
    }

    /// Borrow an owning mutation boundary without exposing a mutable ready graph.
    pub(crate) const fn try_from_owner(
        owner: &'a mut crate::graph_owner::GraphOwner<C, V, N>,
    ) -> Result<Self, crate::rebalance::RepairFailure> {
        if owner.ready().is_none() {
            return Err(crate::rebalance::RepairFailure::AlreadyDegraded);
        }
        Ok(Self {
            storage: ScopeStorage::Owner(owner),
            armed: false,
            completed: false,
            maintenance_active: false,
            governance_guard: None,
            legacy_invalid_own: None,
        })
    }

    /// Inspect the owning capability at a test hook before the scope ends.
    #[cfg(test)]
    pub(crate) const fn owner_ready_at_hook(&self) -> Option<bool> {
        match &self.storage {
            #[cfg(test)]
            ScopeStorage::Graph(_) => None,
            ScopeStorage::Owner(owner) => Some(owner.ready().is_some()),
        }
    }

    /// Report whether the first graph write has withdrawn ready ownership.
    pub(crate) const fn is_armed(&self) -> bool {
        self.armed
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
    #[cfg(test)]
    pub(crate) fn panic_legacy_failure(&self, failure: crate::rebalance::RepairFailure) -> ! {
        if failure == crate::rebalance::RepairFailure::InvalidOwn
            && let Some(value) = self.legacy_invalid_own
        {
            panic!("stored own value is outside the declared domain: {value:?}");
        }
        failure.panic_legacy()
    }

    /// Publish interruption before the first graph write; nested work shares this scope.
    ///
    /// # Panics
    ///
    /// Panics if a borrowed test scope is armed after completion.
    pub(crate) fn arm(&mut self) {
        assert!(!self.completed, "mutation scope cannot arm after completion");
        if self.armed {
            return;
        }
        match &mut self.storage {
            #[cfg(test)]
            ScopeStorage::Graph(graph) => graph.commit_state = CommitState::Interrupted,
            ScopeStorage::Owner(owner) => owner.arm_scope(),
        }
        self.armed = true;
        self.governance_guard = <V::Consistency as SealedPolicy<V>>::begin_mutation(policy_permit(), &self.consistency_evidence);
    }

    /// Publish readiness after all trailing repair and evidence recording.
    /// An unarmed scope has made no graph write, so completion returns early.
    /// Production finalization consumes the scope so no later write can use it.
    pub(crate) fn complete(mut self) {
        self.finalize();
    }

    /// Complete a primitive sequence lent by the private test wrapper.
    ///
    /// # Panics
    ///
    /// Panics if the sequence was already completed.
    #[cfg(test)]
    pub(crate) fn complete_borrowed(&mut self) {
        self.finalize();
    }

    fn finalize(&mut self) {
        assert!(!self.completed, "mutation scope cannot complete twice");
        if !self.armed {
            return;
        }
        if let Some(guard) = self.governance_guard.take() {
            self.finish_governance(Some(guard));
        }
        match &mut self.storage {
            #[cfg(test)]
            ScopeStorage::Graph(graph) => graph.commit_state = CommitState::Ready,
            ScopeStorage::Owner(owner) => {
                if !owner.complete_scope() {
                    return;
                }
            }
        }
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
        match &self.storage {
            #[cfg(test)]
            ScopeStorage::Graph(graph) => graph,
            ScopeStorage::Owner(owner) => owner
                .ready()
                .or_else(|| owner.degraded().and_then(|degraded| degraded.live_storage()))
                .expect("an owning scope retains live storage"),
        }
    }
}

impl<C: Coordinate, V: Accumulator + crate::traits::Inspectable, const N: u32> std::ops::DerefMut for MutationScope<'_, C, V, N> {
    /// # Panics
    ///
    /// Panics if a borrowed test scope has already published readiness.
    fn deref_mut(&mut self) -> &mut Self::Target {
        assert!(
            !self.completed,
            "completed mutation scope cannot provide mutable graph access"
        );
        match &mut self.storage {
            #[cfg(test)]
            ScopeStorage::Graph(graph) => graph,
            ScopeStorage::Owner(owner) => owner.scope_graph().expect("an owning scope retains live storage"),
        }
    }
}

impl<C: Coordinate, V: Accumulator + crate::traits::Inspectable, const N: u32> Drop for MutationScope<'_, C, V, N> {
    fn drop(&mut self) {
        if self.armed && !self.completed {
            match &mut self.storage {
                #[cfg(test)]
                ScopeStorage::Graph(graph) => graph.commit_state = CommitState::Interrupted,
                ScopeStorage::Owner(_) => {}
            }
        }
    }
}

impl<C: Coordinate, V: Accumulator, const N: u32> GvGraph<C, V, N> {
    /// The committed operating target for the current graph.
    pub(crate) fn checked_maintenance_target(&self) -> Option<u32> {
        self.committed_limits.soft_target()
    }

    /// The arena's occupied population is the creation authority.
    #[cfg(test)]
    pub(crate) fn admits_g_growth(&self, growth: u32) -> bool {
        self.creation_admission(false).permits_growth(&self.gnodes, growth)
    }

    /// Carry the committed ceiling into repair without reading a delayed count.
    pub(crate) fn creation_admission(&self, maintenance: bool) -> crate::rebalance::CreationAdmission {
        crate::rebalance::CreationAdmission::Checked {
            ceiling: self.committed_limits.effective().map(crate::config::NodeBudget::ceiling),
            maintenance,
            budget_trace: Some(crate::graph_budget::BudgetTrace::from_limits(&self.committed_limits)),
        }
    }

    /// Keep a checked graph's stored population current at each allocation.
    #[cfg(not(test))]
    pub(crate) const fn note_g_creation(&mut self) {
        self.node_count = self.gnodes.count();
    }

    /// Keep a checked graph's stored population and test capture current.
    #[cfg(test)]
    pub(crate) fn note_g_creation(&mut self) {
        self.node_count = self.gnodes.count();
        if crate::graph_extract::CAPTURE_BULK_ITEM.with(std::cell::Cell::get) {
            crate::graph_extract::BULK_CREATION_COUNTS.with(|counts| counts.borrow_mut().push(self.gnodes.count()));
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
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// use torrust_mudlark::{GvGraph, CheckedConfig};
    /// let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// let g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// assert_eq!(g.ready().unwrap().node_count(), 1);
    /// assert_eq!(g.ready().unwrap().terminal_count(), 1);
    /// ```
    #[must_use]
    fn initialize_root(threshold: V, creation_depth: u32, limits: crate::config::LimitState) -> Self {
        // Compile-time domain validation (§IDEA M-15.1).
        const { assert!(N <= C::BITS, "N must be <= C::BITS") };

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

        // The root begins as the one basis member of a full-domain plateau.
        #[cfg(feature = "dynamic-contour-tracking")]
        let (plateaus, plateau_basis) = {
            let root_key = BasisEdge(crate::Endpoint::Value(C::zero()));
            let mut basis = PlateauBasis::new();
            basis.insert(root_key, g_root_slot);
            let mut map = BTreeMap::new();
            map.insert(
                root_key,
                Plateau {
                    basis_edge: root_key,
                    start: C::zero(),
                    end: C::domain_end(N),
                    depth: 0,
                    sum: V::zero(),
                },
            );
            (map, basis)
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
            committed_limits: Arc::new(limits),
            split_threshold: threshold,
            violations: Vec::new(),
            node_count: 1,
            terminal_count: 1,
            mutation_diagnostics: MutationDiagnosticsState::default(),
            live_depth_create: creation_depth,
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

    /// Install checked limits as the creation and maintenance authority.
    pub(crate) fn new_with_checked_limits(checked: crate::config::CheckedConfig<C, V, N>) -> Self {
        let (threshold, creation_depth, limits) = checked.into_parts();
        Self::initialize_root(threshold.value(), creation_depth.value(), limits)
    }

    /// Total number of live G-nodes.
    ///
    /// Starts at 1 (the root), increases by 2 per split and by 1 per
    /// restoration, and decreases by 1 per eviction. O(1).
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// # use torrust_mudlark::{CheckedConfig, GvGraph};
    /// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// // A fresh graph has exactly one node (the root).
    /// assert_eq!(g.ready().unwrap().node_count(), 1);
    ///
    /// // After enough observations to trigger a split the count grows.
    /// for _ in 0..10 {
    ///     g.observe(42, 1u64).unwrap();
    /// }
    /// assert!(g.ready().unwrap().node_count() > 1);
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
    /// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// # use torrust_mudlark::{CheckedConfig, GvGraph};
    /// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// // The root is the sole terminal in a fresh graph.
    /// assert_eq!(g.ready().unwrap().terminal_count(), 1);
    ///
    /// // Splits increase the terminal count.
    /// for _ in 0..10 {
    ///     g.observe(42, 1u64).unwrap();
    /// }
    /// assert!(g.ready().unwrap().terminal_count() >= 2);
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
    /// linear in the arena's slot length, which can exceed the high-water
    /// mark of the live node count: reusable slots stay on a free list,
    /// while a slot removed at its final generation is retired. A configured
    /// `budget` bounds live nodes, not cumulative retirement.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// # use torrust_mudlark::{CheckedConfig, GvGraph};
    /// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// # let g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// // A fresh graph is a single terminal root, so no node is half subdivided.
    /// assert_eq!(g.ready().unwrap().semi_internal_count(), 0);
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
        self.mutation_diagnostics.structural
    }

    // Plateau tracking methods (plateaus, build_plateaus, plateau_basis,
    // debug_plateau_basis, recompute_plateau, place_basis_element,
    // place_subtree_basis_elements, consolidate_basis_up, normalize_plateaus,
    // consolidate_all_basis, debug_check_plateau_sums,
    // fixup_plateau, repair_p_i4, split_for_p_i4, find_boundary_node,
    // plateau_after_observe, plateau_after_bootstrap_split,
    // plateau_after_catalytic_split, plateau_after_legacy_promote,
    // plateau_recompute_sums) live in graph_plateau.rs — see ADR-M-030 Phase B.

    // Checked limit publication, current-terminal maintenance, budget tracing,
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
    /// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// # use torrust_mudlark::{CheckedConfig, GvGraph};
    /// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// # let g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// let root = g.ready().unwrap().g_root();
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
    /// created alongside the root G-node by checked construction.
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
    /// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// # use torrust_mudlark::{CheckedConfig, GvGraph};
    /// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// assert_eq!(g.ready().unwrap().total_sum(), 0u64);
    ///
    /// g.observe(10, 3u64).unwrap();
    /// g.observe(20, 7u64).unwrap();
    /// assert_eq!(g.ready().unwrap().total_sum(), 10u64);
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
    /// After successful owner [`observe`](crate::GraphOwner::observe),
    /// [`decay`](crate::GraphOwner::decay) or [`maintain`](crate::GraphOwner::maintain),
    /// the violation queue is fully drained. This is a diagnostic and
    /// invariant assertion for the ready graph.
    ///
    /// `pub(crate)` — Surface 3 (Emulsion). Test-only.
    #[cfg(test)]
    #[must_use]
    #[inline]
    pub(crate) const fn has_pending_violations(&self) -> bool {
        !self.violations.is_empty()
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

    // PEWEI extraction and layer iteration live in graph_extract.rs.

    // ── Sentinel integration API (ADR-M-036) ──────────────────────

    /// Read-only snapshot of a G-node's spatial extent and accumulation.
    ///
    /// Returns `None` for a never-allocated slot or its final retired generation.
    ///
    /// The returned [`Node`] is a `Copy` snapshot — it does not
    /// borrow the graph. For mutable child linkage (left, right), see
    /// [`gnode_children()`](Self::gnode_children).
    ///
    /// # Cost
    ///
    /// $O(1)$ — single arena lookup plus depth computation.
    ///
    /// # Panics
    ///
    /// Panics if the handle's generation differs from its slot's generation,
    /// as happens after eviction (ADR-M-040).
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// use torrust_mudlark::{CheckedConfig, GvGraph, GState};
    ///
    /// let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// g.observe(42, 10u64).unwrap();
    ///
    /// // Root is always live.
    /// let info = g.ready().unwrap().gnode_info(g.ready().unwrap().g_root()).unwrap();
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
    /// Returns `None` for a never-allocated slot or its final retired generation.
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
    /// # Panics
    ///
    /// Panics if the handle's generation differs from its slot's generation,
    /// as happens after eviction (ADR-M-040).
    ///
    /// # Examples
    ///
    /// Walk from the root to collect all live G-node handles:
    ///
    /// ```
    /// use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// use torrust_mudlark::{CheckedConfig, GvGraph};
    ///
    /// let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// g.observe(42, 10u64).unwrap();
    ///
    /// // DFS walk collecting all G-node handles.
    /// let mut stack = vec![g.ready().unwrap().g_root()];
    /// let mut visited = Vec::new();
    /// while let Some(id) = stack.pop() {
    ///     visited.push(id);
    ///     if let Some(ch) = g.ready().unwrap().gnode_children(id) {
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
    /// Returns `false` for a never-allocated slot or its final retired generation.
    ///
    /// # Cost
    ///
    /// $O(1)$ — two arena lookups plus interval comparison.
    ///
    /// # Panics
    ///
    /// Panics if either handle's generation differs from its slot's
    /// generation, as happens after eviction (ADR-M-040).
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// use torrust_mudlark::{CheckedConfig, GvGraph};
    ///
    /// let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// g.observe(42, 10u64).unwrap();
    ///
    /// let root = g.ready().unwrap().g_root();
    /// // Root is ancestor of every other node.
    /// for (_layer, node) in g.ready().unwrap().layers() {
    ///     if node.gnode_id != root {
    ///         assert!(g.ready().unwrap().is_ancestor_of(root, node.gnode_id));
    ///     }
    /// }
    /// // A node is not its own proper ancestor.
    /// assert!(!g.ready().unwrap().is_ancestor_of(root, root));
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
