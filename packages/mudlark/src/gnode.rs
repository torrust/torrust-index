// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! G-Node: the spatial node of the Geometric Tree.
//!
//! Each G-node covers a dyadic interval `[lo, hi)` and stores both
//! an accumulated sum (for range queries) and an own value (for the
//! V-Tree tournament). `GNode<u64, u64>` is 48 bytes with 8-byte-aligned
//! `u64`, or 44 bytes with 4-byte-aligned `u64`.
//!
//! # Surface boundary (ADR-M-032)
//!
//! This module straddles two surfaces:
//!
//! - **Surface 1 (Prints):** [`GState`] — lightweight `Copy` enum
//!   derived from child pointers. Re-exported from the crate root.
//! - **Surface 3 (Emulsion):** [`GNode`] — the full spatial node with
//!   `pub(crate)` fields. Internal machinery, not part of the public API.

use crate::Endpoint;
use crate::handle::{GSlotPointer, VSlotPointer};
use crate::traits::consistency::{RepresentedLeaf, Tracked};
use crate::traits::{Accumulator, Coordinate};

/// A represented own value can be changed only through its node's commit method.
#[repr(transparent)]
#[derive(Debug, Clone, Copy)]
pub struct OwnSlot<V: Accumulator>(V);

impl<V: Accumulator> OwnSlot<V> {
    pub(crate) fn zero() -> Self {
        Self(V::zero())
    }

    fn dead() -> Self {
        Self(V::default())
    }

    const fn value(self) -> V {
        self.0
    }
}

/// A spatial node in the G-Tree.
///
/// Covers dyadic interval `[lo, hi)` where `hi - lo` is a power of 2.
///
/// - `sum`: total value in this region (own + children's sums). G-Tree
///   ranking.
/// - `own`: direct accumulation at this node. V-Tree ranking.
///
/// See §IDEA M-4.1 for the full field description.
#[derive(Debug, Clone)]
pub struct GNode<C, V: Accumulator> {
    /// Lower bound of the dyadic range (inclusive).
    pub(crate) lo: C,
    /// Geometric depth of this cell.
    pub(crate) depth: u32,
    /// Total value: `own + children.sum`. Maintained by G-Tree propagation.
    pub(crate) sum: Tracked<V>,
    /// Direct accumulation at this node (observations received here).
    pub(crate) own: OwnSlot<V>,
    /// Left G-child, covering `[lo, mid)`.
    pub(crate) left: Option<GSlotPointer>,
    /// Right G-child, covering `[mid, hi)`.
    pub(crate) right: Option<GSlotPointer>,
    /// Parent in the G-Tree.
    pub(crate) parent: Option<GSlotPointer>,
    /// Cross-tree link: this node's membership token in the V-Tree.
    pub(crate) entry: Option<VSlotPointer>,
}

/// Categorical state of a spatial region in the G-Tree
///
/// Every node in the spatial index covers a dyadic interval
/// `[start, end)`. As observations accumulate above the split
/// threshold, regions subdivide to gain finer resolution. `GState`
/// tells you how far that subdivision has progressed:
///
/// | Variant | Children | Meaning |
/// |---------|----------|---------|
/// | [`Terminal`](Self::Terminal) | 0 | Leaf — receives observations directly |
/// | [`SemiInternal`](Self::SemiInternal) | 1 | One half subdivided, the other still accumulates locally |
/// | [`Internal`](Self::Internal) | 2 | Fully subdivided — both halves route to children |
///
/// You encounter `GState` as the [`Node::state`](crate::Node::state)
/// field on snapshots returned by
/// [`GvGraph::layers()`](crate::GvGraph::layers), and through
/// [`Node::to_cell()`](crate::Node::to_cell) (which succeeds only
/// for terminals).
///
/// Derived at query time from child pointers — zero storage overhead
/// (ADR-M-016).
///
/// *Silver halide analog (ADR-M-032):* crystal structure class —
/// isolated grain (terminal), partially-clustered aggregate
/// (semi-internal), or fully-subdivided aggregate (internal).
///
/// # Examples
///
/// Inspect the tree structure — terminals are leaves, the rest are
/// branching points with finer spatial detail underneath:
///
/// ```
/// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
/// # use torrust_mudlark::{CheckedConfig, GvGraph, GState};
/// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
/// // Enough energy to trigger subdivision.
/// g.observe(42, 10u64).unwrap();
///
/// let mut terminals = 0u32;
/// let mut branching = 0u32;
/// for (_layer, node) in g.ready().unwrap().layers() {
///     match node.state {
///         GState::Terminal => terminals += 1,
///         GState::SemiInternal | GState::Internal => branching += 1,
///     }
/// }
///
/// // At least one terminal must exist (every tree has leaves).
/// assert!(terminals > 0);
/// // The observation exceeded the split threshold, so the tree
/// // has at least one branching point with finer structure.
/// assert!(branching > 0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum GState {
    /// Zero children — leaf region that receives observations
    /// directly. Returned by [`get()`](crate::GvGraph::get) and
    /// [`sample()`](crate::GvGraph::sample) as a [`Cell`](crate::Cell).
    /// The contour cell's interval is the full G-node range.
    Terminal,
    /// One child — one half of the interval has been subdivided while
    /// the other half still accumulates locally on this node.
    /// [`get()`](crate::GvGraph::get) and
    /// [`sample()`](crate::GvGraph::sample) return the uncovered half
    /// as a [`Cell`](crate::Cell) with `intensity = g.own`.
    SemiInternal,
    /// Two children — both halves route to child nodes. All new
    /// observations pass through to finer-grained regions below.
    /// The node's V-entry retains its frozen `g.own` intensity, so
    /// [`sample()`](crate::GvGraph::sample) can still land here and
    /// return a [`Cell`](crate::Cell) covering the full `[lo, hi)`
    /// range (see ADR-M-019 and §IDEA M-6.5).
    Internal,
}

impl<C, V: Accumulator> GNode<C, V> {
    /// Create the initial represented root with its sum evidence.
    pub(crate) fn root(lo: C) -> Self {
        Self {
            lo,
            depth: 0,
            sum: Tracked::zero(),
            own: OwnSlot::zero(),
            left: None,
            right: None,
            parent: None,
            entry: None,
        }
    }

    /// Return the current derived sum with its evidence.
    pub(crate) const fn sum_pair(&self) -> Tracked<V> {
        self.sum
    }

    /// Return the scalar center of the derived sum.
    pub(crate) const fn sum_value(&self) -> V {
        self.sum.parts().0
    }

    /// Replace the derived sum and evidence together.
    pub(crate) const fn set_sum_pair(&mut self, sum: Tracked<V>) {
        self.sum = sum;
    }

    /// Set only the stored center in a fixture, leaving its evidence unchanged.
    #[cfg(test)]
    pub(crate) const fn set_sum_center_for_test(&mut self, sum: V) {
        self.sum = self.sum.with_center_for_test(sum);
    }

    /// Return the represented value received directly by this cell.
    pub(crate) const fn own_value(&self) -> V {
        self.own.value()
    }

    /// Read the current own slot as a represented leaf.
    pub(crate) fn own_pair(&self) -> Tracked<V> {
        Tracked::from_leaf(RepresentedLeaf::from_own_slot(self))
    }

    /// Commit a validated replacement for the directly received value.
    pub(crate) const fn set_own_value(&mut self, own: V) {
        self.own = OwnSlot(own);
    }

    /// Derive the categorical state from child pointers (ADR-M-016).
    #[inline]
    #[must_use]
    pub const fn state(&self) -> GState {
        match (self.left, self.right) {
            (None, None) => GState::Terminal,
            (Some(_), Some(_)) => GState::Internal,
            _ => GState::SemiInternal,
        }
    }

    /// True iff this node has zero G-children.
    #[inline]
    #[must_use]
    pub const fn is_terminal(&self) -> bool {
        self.left.is_none() && self.right.is_none()
    }

    /// True iff this node has at least one G-child.
    /// Inverse of `is_terminal()`.
    #[inline]
    #[must_use]
    #[allow(dead_code)] // used in tests
    pub const fn has_dependents(&self) -> bool {
        self.left.is_some() || self.right.is_some()
    }

    /// True iff exactly one G-child is present.
    #[inline]
    #[must_use]
    pub const fn is_semi_internal(&self) -> bool {
        matches!(self.state(), GState::SemiInternal)
    }

    /// Derives this cell's exclusive boundary.
    pub(crate) fn end(&self, n: u32) -> Endpoint<C>
    where
        C: Coordinate,
    {
        C::cell_end(self.lo, self.depth, n)
    }

    /// Derives the midpoint of a nonfinal cell.
    pub(crate) fn midpoint(&self, n: u32) -> C
    where
        C: Coordinate,
    {
        C::midpoint(self.lo, self.depth, n).expect("nonterminal cell must have a midpoint")
    }

    /// Returns the uncovered half-interval, or `None` for internal nodes.
    ///
    /// - Terminal: entire range `(lo, hi)`.
    /// - Semi-internal (left present): right half `(mid, hi)`.
    /// - Semi-internal (right present): left half `(lo, mid)`.
    /// - Internal: `None`.
    #[must_use]
    pub fn uncovered_range(&self, n: u32) -> Option<(C, Endpoint<C>)>
    where
        C: Coordinate,
    {
        match (self.left, self.right) {
            (None, None) => Some((self.lo, self.end(n))),
            (Some(_), None) => {
                let mid = self.midpoint(n);
                Some((mid, self.end(n)))
            }
            (None, Some(_)) => {
                let mid = self.midpoint(n);
                Some((self.lo, Endpoint::Value(mid)))
            }
            (Some(_), Some(_)) => None,
        }
    }
}

impl<C: Default, V: Accumulator> Default for GNode<C, V> {
    fn default() -> Self {
        Self {
            lo: C::default(),
            depth: 0,
            sum: Tracked::dead(),
            own: OwnSlot::dead(),
            left: None,
            right: None,
            parent: None,
            entry: None,
        }
    }
}

#[cfg(test)]
mod tests {}
