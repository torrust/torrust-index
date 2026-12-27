// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Read-side queries on `GvGraph`: sampling, point lookup,
//! range accumulation, and contour range decomposition.
//!
//! Extracted from `graph.rs` per ADR-M-030 Phase C.
//! Contour range queries follow ADR-M-037's decomposition and result contracts.

use std::collections::BTreeMap;

use crate::Endpoint;
use crate::contour_range::{BasisElement, ContourRange, ContourRangeEnergy, compute_plateau_overlap, validate_endpoints};
#[cfg(debug_assertions)]
use crate::contour_range::{assess_contour_overlap, debug_assert_contour_range_invariants};
use crate::gnode::GNode;
use crate::graph::GvGraph;
use crate::handle::{GSlotPointer, VSlotPointer};
use crate::plateau::{BasisEdge, Plateau};
use crate::traits::{
    Accumulator, Coordinate, ExactOverlapCarrier, ExactRealisedAddition, Inspectable, Proratable, RoundedOverlapCarrier,
    Weighable,
};

impl<C: Coordinate, V: Accumulator + Weighable, const N: u32> GvGraph<C, V, N> {
    // ── Sampling (Phase 4, Step 1 — ADR-M-019) ───────────────────

    /// Sample a contour cell by its cached V-tree intensity.
    ///
    /// Performs a weighted random walk from the V-Tree root to a
    /// V-Entry, choosing among finite child weights in proportion to
    /// their cached intensities (§IDEA M-6.5, ADR-M-019). If finite
    /// child weights overflow their sum at this selection level, the
    /// choice is scaled to retain their proportions. An infinite cached
    /// child weight is instead chosen uniformly among infinite children;
    /// finite siblings are excluded. This includes a subtree whose finite
    /// intensities overflowed the carrier while its cache was formed.
    /// The returned
    /// [`Cell`](crate::view::Cell) covers the entry's uncovered
    /// interval — the full range for terminals, the vacated half for
    /// semi-internals.
    ///
    /// Returns `None` if total intensity is zero (DC-019-2).
    ///
    /// The `Weighable` capability supplies nonnegative proportional weights
    /// for admitted graph values. A graph whose carrier declares a
    /// nonnegative domain, including primitive `f32` and `f64`, refuses a
    /// negative or unordered prospective own value before writing it; a
    /// negative delta that leaves a nonnegative own value is admitted.
    /// Signed built-in carriers do not expose this method.
    /// With the standard random adapter, each choice is made from a finite
    /// binary64 draw grid and rounded cumulative weights. A positive child
    /// can therefore have zero selection probability: at weights `2^53`
    /// and `1`, the unit child receives no draw interval. Custom RNGs supply
    /// their own draw law. The method does not promise positive support or
    /// a relative-error bound for every represented weight.
    ///
    /// Under exact nonnegative proportional weights and the V-tree uncle
    /// constraint, expected node visits are at most `H/log₂φ + O(1)`, where
    /// $H$ is the Shannon entropy of the intensity distribution (§IDEA M-18.2,
    /// §THEORY M-4.3). Rounded weight conversion and floating-point selection need their own error accounts.
    ///
    /// With the `rand` feature (enabled by default), any
    /// `rand_core::Rng` type satisfies the [`Rng`](crate::Rng)
    /// bound via a blanket impl — e.g. `g.sample(&mut rand::rng())`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// # use torrust_mudlark::{CheckedConfig, GvGraph, Rng};
    /// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// # struct SimpleRng(u64);
    /// # impl Rng for SimpleRng {
    /// #     fn next_f64(&mut self) -> f64 {
    /// #         self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
    /// #         (self.0 >> 11) as f64 / (1u64 << 53) as f64
    /// #     }
    /// # }
    /// # let mut rng = SimpleRng(12345);
    /// // Empty graph — total intensity is zero.
    /// assert!(g.ready().unwrap().sample(&mut rng).is_none());
    ///
    /// g.observe(100, 20u64).unwrap();
    /// let cell = g.ready().unwrap().sample(&mut rng).unwrap();
    /// assert!(cell.end.contains_from(cell.start, 100));
    /// ```
    #[must_use]
    #[allow(clippy::doc_markdown)] // KaTeX math notation, not a code identifier
    pub fn sample(&self, rng: &mut impl crate::traits::Rng) -> Option<crate::view::Cell<C, V>> {
        use crate::vnode::VKind;

        let v_root = self.v_root?;
        let root_node = self.vnodes.get(v_root.index());
        if root_node.intensity_value() == V::zero() {
            return None;
        }

        let mut current = v_root;
        loop {
            let vnode = self.vnodes.get(current.index());
            match &vnode.kind {
                VKind::Entry { gnode, .. } => {
                    let g = self.gnodes.get(gnode.index());
                    let (start, end) = Self::uncovered_interval(g);
                    return Some(crate::view::Cell {
                        start,
                        end,
                        intensity: g.own_value(),
                        depth: g.depth + u32::from(g.is_semi_internal()),
                    });
                }
                VKind::Structural { children, .. } => {
                    current = Self::sample_child(children, rng);
                }
            }
        }
    }

    /// Weighted child selection via cumulative-sum scan over
    /// `PackedChildren::intensities`.
    ///
    /// For finite weights, picks a child with probability `child.intensity / total`.
    /// When any weights are infinite, picks uniformly among those children.
    /// The hot loop touches only the contiguous `intensities` array
    /// (24 bytes for 3×`u64`) — SoA-optimised for this path.
    fn sample_child(children: &crate::vnode::PackedChildren<V>, rng: &mut impl crate::traits::Rng) -> VSlotPointer {
        let weights: [f64; 3] = std::array::from_fn(|index| {
            if index < children.len() {
                children.intensity_value(index).weight()
            } else {
                0.0
            }
        });
        let infinite_count = weights[..children.len()].iter().filter(|weight| weight.is_infinite()).count();
        if infinite_count > 0 {
            let threshold = rng.next_f64() * f64::from(u32::try_from(infinite_count).expect("at most three children"));
            let mut seen = 0.0;
            let mut last_infinite = None;
            for (index, weight) in weights[..children.len()].iter().enumerate() {
                if weight.is_infinite() {
                    last_infinite = children.ids[index];
                    seen += 1.0;
                    if threshold < seen {
                        return children.ids[index].expect("infinite child ID within len");
                    }
                }
            }
            return last_infinite.expect("at least one infinite child ID");
        }

        let total: f64 = weights[..children.len()].iter().sum();
        debug_assert!(total > 0.0, "sample_child: zero-total children");
        let scale = if total.is_infinite() {
            weights[..children.len()].iter().copied().fold(0.0_f64, f64::max)
        } else {
            1.0
        };
        let scaled_total: f64 = weights[..children.len()].iter().map(|weight| weight / scale).sum();

        let threshold = rng.next_f64() * scaled_total;
        let mut cumulative = 0.0_f64;
        for i in 0..children.len() {
            cumulative += weights[i] / scale;
            if threshold < cumulative {
                return children.ids[i].expect("child ID within len");
            }
        }
        // Floating-point rounding safeguard: if threshold rounds to
        // exactly `total`, fall through to the last child.
        children.ids[children.len() - 1].expect("last child ID")
    }

    // ── Point Query (Phase 5, Step 3 — ADR-M-026) ────────────────
}

impl<C: Coordinate, V: Accumulator, const N: u32> GvGraph<C, V, N> {
    /// Infallible point query: which cell receives observations at
    /// `coord`?
    ///
    /// Routes through the G-Tree via `route_to_receiver` and returns
    /// a [`Cell`] snapshot. For semi-internal nodes, the returned
    /// interval is the *trimmed* uncovered half — the effective
    /// region that accumulates directly, not the arena node's full
    /// `[lo, hi)`.
    ///
    /// Out-of-domain coordinates are clamped to `[0, 2^N)`,
    /// matching `range_sum()`'s behaviour.
    ///
    /// Cost: $O(\text{depth})$ — iterative G-Tree descent.
    ///
    /// # Panics
    ///
    /// Panics if `coord` is NaN (float coordinate types).
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// use torrust_mudlark::{GvGraph, CheckedConfig};
    /// let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(100u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// g.observe(42, 10u64).unwrap();
    /// let cell = g.ready().unwrap().get(42);
    /// assert!(cell.end.contains_from(cell.start, 42));
    /// assert_eq!(cell.intensity, 10);
    /// ```
    ///
    /// [`Cell`]: crate::view::Cell
    #[must_use]
    pub fn get(&self, coord: C) -> crate::view::Cell<C, V> {
        // ── NaN guard (float types) ─────────────────────────────
        assert!(!coord.is_nan(), "get(): coordinate is NaN");

        // ── Domain clamping (DC-026-4) ──────────────────────────
        let clamped = Self::clamp_to_domain(coord);

        // ── Route to receiver ───────────────────────────────────
        let g_id = crate::gtree::route_to_receiver(&self.gnodes, self.g_root, clamped, N);
        let g = self.gnodes.get(g_id.index());

        // ── Trim half-interval for semi-internals ───────────────
        let (start, end) = Self::trimmed_interval(g, clamped);

        #[cfg(debug_assertions)]
        {
            // The returned cell's interval contains the (clamped) coord.
            debug_assert!(
                end.contains_from(start, clamped)
                    || matches!(C::domain_end(N), Endpoint::Value(domain_end) if clamped >= domain_end),
                "get(): returned cell [{start:?}, {end:?}) does not \
                 contain clamped coord {clamped:?}",
            );
        }

        crate::view::Cell {
            start,
            end,
            intensity: g.own_value(),
            depth: g.depth + u32::from(g.is_semi_internal()),
        }
    }

    /// Clamp a coordinate to the domain `[0, 2^N)`.
    ///
    /// Out-of-range coordinates are projected inward:
    /// - `coord < 0` (signed/float) → `C::zero()`
    /// - `coord >= domain_end(N)` → its finite end (routing handles
    ///   this by always going right, landing in the rightmost terminal)
    /// - otherwise → `coord`
    ///
    /// Safe because `route_to_receiver` uses `x < mid` / else, so
    /// `x == the finite domain end` always routes right, and the returned `Cell`
    /// draws its interval from the arena node's derived `[lo, end)` which is
    /// always inside the domain.
    #[inline]
    fn clamp_to_domain(coord: C) -> C {
        let lo = C::zero();
        if coord < lo {
            lo
        } else if let Endpoint::Value(hi) = C::domain_end(N) {
            if coord >= hi { hi } else { coord }
        } else {
            coord
        }
    }

    /// Return the uncovered interval of a G-node.
    ///
    /// - **Terminal / Internal:** `(g.lo, g.end(N))` — the full range.
    /// - **Semi-internal (left child present):** uncovered right half `[mid, hi)`.
    /// - **Semi-internal (right child present):** uncovered left half `[lo, mid)`.
    ///
    /// Unlike [`trimmed_interval`](Self::trimmed_interval), this
    /// variant does not require a coordinate and has no debug
    /// assertions about routing direction — suitable for
    /// [`sample()`](Self::sample) where no query coordinate exists.
    #[inline]
    fn uncovered_interval(g: &GNode<C, V>) -> (C, Endpoint<C>) {
        use crate::gnode::GState;
        match g.state() {
            GState::Terminal | GState::Internal => (g.lo, g.end(N)),
            GState::SemiInternal => {
                let mid = g.midpoint(N);
                if g.left.is_some() {
                    (mid, g.end(N))
                } else {
                    (g.lo, Endpoint::Value(mid))
                }
            }
        }
    }

    /// Trim a G-node's interval to the effective half for semi-internals,
    /// with a routing-direction assertion.
    ///
    /// - **Terminal / Internal:** returns `(g.lo, g.end(N))`.
    /// - **Semi-internal (left child):** uncovered right half `[mid, hi)`.
    /// - **Semi-internal (right child):** uncovered left half `[lo, mid)`.
    ///
    /// Routing guarantees `coord` falls in the uncovered half for
    /// semi-internals; `debug_assert` validates this.
    #[inline]
    fn trimmed_interval(g: &GNode<C, V>, coord: C) -> (C, Endpoint<C>) {
        use crate::gnode::GState;
        match g.state() {
            GState::Terminal | GState::Internal => (g.lo, g.end(N)),
            GState::SemiInternal => {
                let mid = g.midpoint(N);
                if g.left.is_some() {
                    // Left child covers [lo, mid);
                    // uncovered half is [mid, hi).
                    debug_assert!(
                        coord >= mid,
                        "get(): coord {coord:?} in covered half \
                         [lo={:?}, mid={mid:?}) of semi-internal",
                        g.lo,
                    );
                    (mid, g.end(N))
                } else {
                    // Right child covers [mid, hi);
                    // uncovered half is [lo, mid).
                    debug_assert!(
                        coord < mid,
                        "get(): coord {coord:?} in covered half \
                         [mid={mid:?}, hi={:?}) of semi-internal",
                        g.end(N),
                    );
                    (g.lo, Endpoint::Value(mid))
                }
            }
        }
    }

    // ── Range Query (Phase 4, Step 2 — ADR-M-020) ────────────────
}

impl<C: Coordinate, V: Accumulator + Proratable, const N: u32> GvGraph<C, V, N> {
    /// Sum of accumulated values in a range, with pro-rated partial
    /// overlaps.
    ///
    /// Accepts any `RangeBounds<C>` (`a..b`, `a..=b`, `..b`, `a..`,
    /// `..`). Bounds outside the domain are clamped. Empty ranges
    /// return `V::zero()`.
    ///
    /// Cost: $O(N)$ — recursive descent over the G-Tree.
    ///
    /// # Panics
    ///
    /// Panics if either bound is NaN (float coordinate types).
    /// For float coordinates, an included end (`a..=b`, `..=b`) or excluded
    /// start panics because the coordinate type has no successor boundary
    /// (ADR-M-020). Use `a..b`, `a..`, `..b` or `..`.
    /// Panics with `range_sum(): unrepresentable query addition` if either
    /// performed addition in a partial-range fold is unavailable. This is a
    /// read failure and leaves graph readiness unchanged.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// # use torrust_mudlark::{CheckedConfig, GvGraph};
    /// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// g.observe(10, 3u64).unwrap();
    /// g.observe(200, 7u64).unwrap();
    ///
    /// // Full domain.
    /// assert_eq!(g.ready().unwrap().range_sum(..), 10);
    ///
    /// // Sub-range containing only the first observation.
    /// assert!(g.ready().unwrap().range_sum(0..128) >= 3);
    /// ```
    #[must_use]
    pub fn range_sum<R: std::ops::RangeBounds<C>>(&self, range: R) -> V {
        use std::ops::Bound;

        let lo = match range.start_bound() {
            Bound::Included(&x) => {
                assert!(!x.is_nan(), "range_sum: start bound is NaN");
                Endpoint::Value(x)
            }
            Bound::Excluded(&x) => {
                assert!(!x.is_nan(), "range_sum: start bound is NaN");
                x.next_value()
            }
            Bound::Unbounded => Endpoint::Value(C::zero()),
        };
        let hi = match range.end_bound() {
            Bound::Included(&x) => {
                assert!(!x.is_nan(), "range_sum: end bound is NaN");
                x.next_value()
            }
            Bound::Excluded(&x) => {
                assert!(!x.is_nan(), "range_sum: end bound is NaN");
                Endpoint::Value(x)
            }
            Bound::Unbounded => C::domain_end(N),
        };
        let domain_lo = Endpoint::Value(C::zero());
        let domain_hi = C::domain_end(N);
        let lo = if lo < domain_lo { domain_lo } else { lo };
        let hi = if hi > domain_hi { domain_hi } else { hi };
        if lo >= hi {
            return V::zero();
        }
        let Endpoint::Value(lo) = lo else { return V::zero() };
        self.range_sum_inner(self.g_root, lo, hi)
    }

    /// Recursive G-Tree descent for range sum.
    ///
    /// `query_lo..query_hi` is the half-open query range (already
    /// clamped). `gid` is the current G-node.
    fn range_sum_inner(&self, gid: crate::handle::GSlotPointer, query_lo: C, query_hi: Endpoint<C>) -> V {
        self.range_sum_inner_tracked(gid, query_lo, query_hi).parts().0
    }

    fn range_sum_inner_tracked(
        &self,
        gid: crate::handle::GSlotPointer,
        query_lo: C,
        query_hi: Endpoint<C>,
    ) -> crate::traits::consistency::Tracked<V> {
        let g = self.gnodes.get(gid.index());
        let node_lo = g.lo;
        let node_hi = g.end(N);

        // Fully disjoint.
        if Endpoint::Value(query_lo) >= node_hi || query_hi <= Endpoint::Value(node_lo) {
            return crate::traits::consistency::Tracked::zero();
        }

        // Fully contained.
        if query_lo <= node_lo && query_hi >= node_hi {
            return g.sum_pair();
        }

        // ── Partial overlap: pro-rate own, recurse children ─────
        let overlap_lo = if query_lo > node_lo { query_lo } else { node_lo };
        let overlap_hi = if query_hi < node_hi { query_hi } else { node_hi };

        // Pro-rate g.own by overlap/width using f64 ratio arithmetic.
        let node_width = C::width(node_lo, node_hi).to_f64();
        let overlap_width = C::width(overlap_lo, overlap_hi).to_f64();
        // A partial overlap cannot contribute more than the cell's own
        // nonnegative value. Wide integers can round upward through f64.
        let own_tracked = g.own_pair().projected_own(overlap_width / node_width);

        // Recurse into children.
        let left_sum = g.left.map_or_else(
            || crate::traits::consistency::Tracked::zero(),
            |left_id| self.range_sum_inner_tracked(left_id, query_lo, query_hi),
        );
        let right_sum = g.right.map_or_else(
            || crate::traits::consistency::Tracked::zero(),
            |right_id| self.range_sum_inner_tracked(right_id, query_lo, query_hi),
        );

        let children = left_sum
            .checked_add(right_sum)
            .expect("range_sum(): unrepresentable query addition");
        own_tracked
            .checked_add(children)
            .expect("range_sum(): unrepresentable query addition")
    }
}

// ── Contour Range Query (ADR-M-037) ───────────────────────────────

impl<C: Coordinate, V: Accumulator + Proratable + Inspectable, const N: u32> GvGraph<C, V, N> {
    /// Full contour-range decomposition (§CR.2–§CR.6).
    ///
    /// Returns the basis set (minimal G-node cover of the range) and
    /// pre-computed ledger energy fields. The overlap fields are `()`, meaning
    /// they were not computed. Endpoints must lie on the
    /// endpoint lattice (CR-I1).
    ///
    /// Cost: O(N + P) for decomposition, exact-energy descent, and the
    /// selected plateau range of `P` entries. Without dynamic tracking,
    /// acquiring the plateau map adds its on-demand rebuild cost.
    ///
    /// Returns `None` if either endpoint is not in the endpoint lattice
    /// or `start >= end`.
    ///
    /// # Panics
    ///
    /// Panics if validated plateau bounds fail to resolve to a finite start.
    /// Panics with `contour_range(): unrepresentable basis addition` if a
    /// required basis fold is unavailable. Exact-energy computation can also
    /// panic with `range_sum(): unrepresentable query addition`. Without
    /// dynamic contour tracking, acquiring plateaus can independently panic
    /// if its on-demand fold is unavailable. These read failures
    /// do not change graph readiness.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// use torrust_mudlark::{CheckedConfig, GvGraph, BasisEdge, ContourRange};
    ///
    /// let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(2u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// for _ in 0..10 {
    ///     g.observe(16, 5u64).unwrap();
    ///     g.observe(48, 5u64).unwrap();
    /// }
    ///
    /// let plateaus = g.ready().unwrap().plateaus();
    /// let first = *plateaus.keys().next().unwrap();
    /// let end = BasisEdge(torrust_mudlark::Endpoint::Value(256u64));  // domain sentinel = 2^N
    ///
    /// let cr = g.ready().unwrap().contour_range(first, end).unwrap();
    /// assert!(!cr.basis.is_empty());
    /// assert!(cr.basis.iter().filter(|b| b.is_boundary_thatch).count() <= 2);
    /// // Full-domain: energy == exact_energy (no boundary thatching).
    /// assert_eq!(cr.energy, cr.exact_energy);
    /// ```
    #[must_use]
    pub fn contour_range(&self, start: BasisEdge<C>, end: BasisEdge<C>) -> Option<ContourRange<C, V>> {
        self.contour_range_inner(start, end, |plateaus, start, end, _| {
            ((), (), plateaus.range(start..end).count())
        })
    }

    fn contour_range_inner<E>(
        &self,
        start: BasisEdge<C>,
        end: BasisEdge<C>,
        overlap: impl FnOnce(&BTreeMap<BasisEdge<C>, Plateau<C, V>>, BasisEdge<C>, BasisEdge<C>, V) -> (E, E, usize),
    ) -> Option<ContourRange<C, V, E>> {
        // 1. Obtain plateau map.
        let plateaus = self.plateaus();

        // 2. Validate endpoints (CR-I1).
        validate_endpoints(&plateaus, start, end, C::domain_end(N))?;

        // 3. Collect basis set.
        let mut basis = Vec::new();
        let query_start = start.0.value().expect("validated range start is finite");
        self.decompose_basis(self.g_root, query_start, end.0, &mut basis);

        // 4. Compute ledger energy fields.
        //
        // §CR.6: contour range energy = Σ basis[i].sum
        let energy = basis.iter().fold(V::zero(), |total, element| {
            total
                .checked_add(element.sum)
                .expect("contour_range(): unrepresentable basis addition")
        });
        //
        // §CR.13: exact energy = range_sum(start..end)
        let exact_energy = self.range_sum_inner(self.g_root, query_start, end.0);
        //
        // 5. Compute overlap only when a provider was selected.
        let (plateau_energy, cross_plateau_energy, plateau_count) = overlap(&plateaus, start, end, energy);

        // 6. Assemble after every required operation succeeds.
        let result = ContourRange {
            start: query_start,
            end: end.0,
            basis,
            energy,
            exact_energy,
            plateau_energy,
            cross_plateau_energy,
            plateau_count,
        };

        // 7. Debug-build invariant assertions.
        #[cfg(debug_assertions)]
        debug_assert_contour_range_invariants(&result);

        Some(result)
    }

    /// Contour decomposition with exact overlap arithmetic supplied for this query.
    /// Ledger `energy` and `exact_energy` remain in `V`; the plateau and cross
    /// fields use the provider's signed carrier.
    ///
    /// # Panics
    ///
    /// Panics with `contour_range(): unrepresentable overlap embedding`,
    /// `contour_range(): unrepresentable plateau overlap addition`, or
    /// `contour_range(): unrepresentable cross overlap subtraction` when the
    /// provider refuses a required step. It can also panic with the declared
    /// basis, range, or on-demand plateau refusal of [`contour_range`](Self::contour_range).
    /// These reads leave the graph unchanged.
    #[must_use]
    pub fn contour_range_with_exact<P: ExactOverlapCarrier<V>>(
        &self,
        start: BasisEdge<C>,
        end: BasisEdge<C>,
        provider: &P,
    ) -> Option<ContourRange<C, V, P::Carrier>>
    where
        V: ExactRealisedAddition,
    {
        let result = self.contour_range_inner(start, end, |plateaus, start, end, energy| {
            let (plateau_energy, plateau_count) = compute_plateau_overlap(
                plateaus,
                start,
                end,
                provider.zero(),
                |value| provider.embed(value),
                |left, right| provider.checked_add(left, right),
            );
            let embedded_energy = provider
                .embed(energy)
                .expect("contour_range(): unrepresentable overlap embedding");
            let cross = provider
                .checked_sub(&embedded_energy, &plateau_energy)
                .expect("contour_range(): unrepresentable cross overlap subtraction");
            (plateau_energy, cross, plateau_count)
        })?;
        #[cfg(debug_assertions)]
        {
            let report = assess_contour_overlap(
                &result,
                |value| provider.embed(value),
                |left, right| provider.checked_sub(left, right),
            );
            crate::invariants::emit_mutation_report(&report, "contour overlap");
        }
        Some(result)
    }

    /// Contour decomposition with rounded overlap arithmetic supplied for this query.
    /// Undefined derived arithmetic may be returned as NaN. A provider that
    /// reports unavailability instead uses the same operation-specific panic
    /// messages as the exact query.
    ///
    /// # Panics
    ///
    /// Panics with the overlap embedding, addition, or subtraction refusal
    /// messages declared by [`contour_range_with_exact`](Self::contour_range_with_exact),
    /// or with the basis, range, and on-demand plateau refusals of
    /// [`contour_range`](Self::contour_range). Reads do not change graph readiness.
    #[must_use]
    pub fn contour_range_with_rounded<P: RoundedOverlapCarrier<V>>(
        &self,
        start: BasisEdge<C>,
        end: BasisEdge<C>,
        provider: &P,
    ) -> Option<ContourRange<C, V, P::Carrier>> {
        let result = self.contour_range_inner(start, end, |plateaus, start, end, energy| {
            let (plateau_energy, plateau_count) = compute_plateau_overlap(
                plateaus,
                start,
                end,
                provider.zero(),
                |value| provider.embed(value),
                |left, right| provider.checked_add(left, right),
            );
            let embedded_energy = provider
                .embed(energy)
                .expect("contour_range(): unrepresentable overlap embedding");
            let cross = provider
                .checked_sub(&embedded_energy, &plateau_energy)
                .expect("contour_range(): unrepresentable cross overlap subtraction");
            (plateau_energy, cross, plateau_count)
        })?;
        #[cfg(debug_assertions)]
        {
            let report = assess_contour_overlap(
                &result,
                |value| provider.embed(value),
                |left, right| provider.checked_sub(left, right),
            );
            crate::invariants::emit_mutation_report(&report, "contour overlap");
        }
        Some(result)
    }

    /// Energy-only contour-range query (§CR.6, §CR.13).
    ///
    /// Same lattice-endpoint requirement and O(N + P) cost as
    /// [`contour_range()`](Self::contour_range) — the basis set is
    /// computed internally but not exposed. The overlap fields are `()`.
    ///
    /// Returns `None` if either endpoint is not in the endpoint lattice
    /// or `start >= end`.
    ///
    /// # Panics
    ///
    /// Delegates to [`contour_range()`](Self::contour_range) and can panic
    /// with `contour_range(): unrepresentable basis addition` or
    /// `range_sum(): unrepresentable query addition`. Without dynamic contour
    /// tracking, its on-demand plateau fold can also refuse. These
    /// read failures leave graph readiness unchanged.
    ///
    /// # Examples
    ///
    /// ```
    /// use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// use torrust_mudlark::{CheckedConfig, GvGraph, BasisEdge, ContourRangeEnergy};
    ///
    /// let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(2u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// for _ in 0..10 {
    ///     g.observe(16, 5u64).unwrap();
    ///     g.observe(48, 5u64).unwrap();
    /// }
    ///
    /// let plateaus = g.ready().unwrap().plateaus();
    /// let first = *plateaus.keys().next().unwrap();
    /// let end = BasisEdge(torrust_mudlark::Endpoint::Value(256u64));  // domain sentinel = 2^N
    ///
    /// let e = g.ready().unwrap().contour_range_energy(first, end).unwrap();
    /// // Full-domain: energy == exact_energy (no boundary thatching).
    /// assert_eq!(e.energy, e.exact_energy);
    /// assert!(e.energy > 0);
    /// ```
    #[must_use]
    pub fn contour_range_energy(&self, start: BasisEdge<C>, end: BasisEdge<C>) -> Option<ContourRangeEnergy<V>> {
        let cr = self.contour_range(start, end)?;
        Some(Self::energy_only(cr))
    }

    fn energy_only<E>(cr: ContourRange<C, V, E>) -> ContourRangeEnergy<V, E> {
        ContourRangeEnergy {
            energy: cr.energy,
            exact_energy: cr.exact_energy,
            plateau_energy: cr.plateau_energy,
            cross_plateau_energy: cr.cross_plateau_energy,
            plateau_count: cr.plateau_count,
        }
    }

    /// Energy-only exact overlap query. Delegates to the full exact query.
    ///
    /// # Panics
    ///
    /// Has the same declared read failures as
    /// [`contour_range_with_exact`](Self::contour_range_with_exact).
    #[must_use]
    pub fn contour_range_energy_with_exact<P: ExactOverlapCarrier<V>>(
        &self,
        start: BasisEdge<C>,
        end: BasisEdge<C>,
        provider: &P,
    ) -> Option<ContourRangeEnergy<V, P::Carrier>>
    where
        V: ExactRealisedAddition,
    {
        self.contour_range_with_exact(start, end, provider).map(Self::energy_only)
    }

    /// Energy-only rounded overlap query. Delegates to the full rounded query.
    ///
    /// # Panics
    ///
    /// Has the same declared read failures as
    /// [`contour_range_with_rounded`](Self::contour_range_with_rounded).
    #[must_use]
    pub fn contour_range_energy_with_rounded<P: RoundedOverlapCarrier<V>>(
        &self,
        start: BasisEdge<C>,
        end: BasisEdge<C>,
        provider: &P,
    ) -> Option<ContourRangeEnergy<V, P::Carrier>> {
        self.contour_range_with_rounded(start, end, provider).map(Self::energy_only)
    }

    /// Recursive G-Tree descent for basis set collection (§CR.8.1).
    ///
    /// Collects the minimal G-node cover of `[query_lo, query_hi)`.
    /// Semi-internal nodes with an uncovered half overlapping the
    /// range are flagged as boundary thatching elements (§CR.3.2).
    fn decompose_basis(&self, gid: GSlotPointer, query_lo: C, query_hi: Endpoint<C>, basis: &mut Vec<BasisElement<C, V>>) {
        let g = self.gnodes.get(gid.index());

        // 1. Disjoint — no overlap with query range.
        if Endpoint::Value(query_lo) >= g.end(N) || query_hi <= Endpoint::Value(g.lo) {
            return;
        }

        // 2. Fully contained — this is a basis element (not thatching).
        if query_lo <= g.lo && query_hi >= g.end(N) {
            basis.push(BasisElement {
                gnode_id: self.gnode_id_from_slot(gid),
                start: g.lo,
                end: g.end(N),
                own: g.own_value(),
                sum: g.sum_value(),
                depth: g.depth,
                is_boundary_thatch: false,
            });
            return;
        }

        // 3. Partial overlap.
        let mid = g.midpoint(N);

        // ── Semi-internal early selection guard (§CR.8.1, §CR.8.4) ──
        //
        // When a semi-internal node is not fully contained but both
        // its present-child half and absent-child half overlap the
        // range, select it directly and return.  Without this guard
        // the algorithm would recurse into the present child (selecting
        // descendants) and then also select the node for the absent
        // child — producing an ancestor–descendant pair that violates
        // CR-I4 and double-counts energy.
        //
        // The guard cannot fire for single-plateau ranges (§CR.8.4).
        let left_absent = g.left.is_none();
        let right_absent = g.right.is_none();
        if left_absent != right_absent {
            // Exactly one child absent ⇒ semi-internal.
            // Check if both halves overlap the query range.
            let l_lo = if query_lo > g.lo { query_lo } else { g.lo };
            let l_hi = if query_hi < Endpoint::Value(mid) {
                query_hi
            } else {
                Endpoint::Value(mid)
            };
            let r_lo = if query_lo > mid { query_lo } else { mid };
            let r_hi = if query_hi < g.end(N) { query_hi } else { g.end(N) };
            if Endpoint::Value(l_lo) < l_hi && Endpoint::Value(r_lo) < r_hi {
                // Both halves overlap — select the node directly.
                // Coverage: g's interval clipped to the query range (§CR.2.2).
                basis.push(BasisElement {
                    gnode_id: self.gnode_id_from_slot(gid),
                    start: l_lo, // = max(g.lo, query_lo)
                    end: r_hi,   // = min(g.hi, query_hi)
                    own: g.own_value(),
                    sum: g.sum_value(),
                    depth: g.depth,
                    is_boundary_thatch: true,
                });
                return;
            }
        }

        // ── Left child ──────────────────────────────────────────
        if let Some(left_id) = g.left {
            self.decompose_basis(left_id, query_lo, query_hi, basis);
        } else {
            // No left child — semi-internal.  Uncovered half is [g.lo, mid).
            // If this overlaps the query, it's a boundary thatching element.
            let tile_lo = if query_lo > g.lo { query_lo } else { g.lo };
            let tile_hi = if query_hi < Endpoint::Value(mid) {
                query_hi
            } else {
                Endpoint::Value(mid)
            };
            if Endpoint::Value(tile_lo) < tile_hi {
                basis.push(BasisElement {
                    gnode_id: self.gnode_id_from_slot(gid),
                    start: tile_lo,
                    end: tile_hi,
                    own: g.own_value(),
                    sum: g.sum_value(),
                    depth: g.depth,
                    is_boundary_thatch: true,
                });
                return; // §CR.3.2: node used as thatching, don't also check right
            }
        }

        // ── Right child ─────────────────────────────────────────
        if let Some(right_id) = g.right {
            self.decompose_basis(right_id, query_lo, query_hi, basis);
        } else {
            // No right child — semi-internal.  Uncovered half is [mid, g.hi).
            let tile_lo = if query_lo > mid { query_lo } else { mid };
            let tile_hi = if query_hi < g.end(N) { query_hi } else { g.end(N) };
            if Endpoint::Value(tile_lo) < tile_hi {
                // Defensive: the return in the left-else branch prevents
                // reaching here for nodes where both children are null AND
                // was already pushed as boundary thatch.
                debug_assert!(
                    basis.last().is_none_or(|b| b.gnode_id != self.gnode_id_from_slot(gid)),
                    "double push for gnode {gid:?}",
                );
                basis.push(BasisElement {
                    gnode_id: self.gnode_id_from_slot(gid),
                    start: tile_lo,
                    end: tile_hi,
                    own: g.own_value(),
                    sum: g.sum_value(),
                    depth: g.depth,
                    is_boundary_thatch: true,
                });
            }
        }
    }
}

#[cfg(test)]
mod sampling_tests {
    use super::GvGraph;
    use crate::handle::VSlotPointer;
    use crate::testing::FixedRng;
    use crate::vnode::PackedChildren;

    #[test]
    fn infinite_child_before_last_is_selected() {
        let first = VSlotPointer::from_index(0);
        let last = VSlotPointer::from_index(1);
        let children = PackedChildren::new_2((first, f64::INFINITY), (last, 1.0));
        assert_eq!(GvGraph::<u64, f64, 8>::sample_child(&children, &mut FixedRng(0.5)), first);
    }

    #[test]
    fn infinite_children_share_probability() {
        let first = VSlotPointer::from_index(0);
        let middle = VSlotPointer::from_index(1);
        let last = VSlotPointer::from_index(2);
        let children = PackedChildren::new_3((first, f64::INFINITY), (middle, 1.0), (last, f64::INFINITY));
        assert_eq!(GvGraph::<u64, f64, 8>::sample_child(&children, &mut FixedRng(0.25)), first);
        assert_eq!(GvGraph::<u64, f64, 8>::sample_child(&children, &mut FixedRng(0.75)), last);
    }

    #[test]
    fn overflowing_finite_total_keeps_proportions() {
        let first = VSlotPointer::from_index(0);
        let last = VSlotPointer::from_index(1);
        let children = PackedChildren::new_2((first, f64::MAX), (last, f64::MAX));
        assert_eq!(GvGraph::<u64, f64, 8>::sample_child(&children, &mut FixedRng(0.25)), first);
        assert_eq!(GvGraph::<u64, f64, 8>::sample_child(&children, &mut FixedRng(0.75)), last);
    }

    #[test]
    fn nested_finite_overflow_is_sampled_as_infinite() {
        let overflowed = VSlotPointer::from_index(0);
        let finite = VSlotPointer::from_index(1);
        let cached = f64::MAX + f64::MAX;
        assert!(cached.is_infinite(), "finite subtree sum must overflow its cache");
        let children = PackedChildren::new_2((overflowed, cached), (finite, f64::MAX));
        for draw in [0.0, 0.5, 0.999] {
            assert_eq!(
                GvGraph::<u64, f64, 8>::sample_child(&children, &mut FixedRng(draw)),
                overflowed,
                "an infinite cached child excludes a finite sibling"
            );
        }
    }
}
