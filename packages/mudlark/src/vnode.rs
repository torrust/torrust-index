// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! V-Node: the tournament node of the Value Tree.
//!
//! A single `VNode<V>` type with a `VKind<V>` discriminant covers both
//! V-Entries (G-node membership tokens, always V-Tree leaves) and
//! V-Structural nodes (pure scaffolding with 2–3 children).
//!
//! `VNode<u64>` fits in 64 bytes on supported pointer widths.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::handle::{GSlotPointer, VSlotPointer};
use crate::traits::Accumulator;
use crate::traits::consistency::Tracked;
use crate::traits::consistency::private::SealedPolicy;

/// Sentinel indicating cached depth is stale (needs recompute).
/// See ADR-M-029 for design rationale.
pub const DEPTH_STALE: u32 = u32::MAX;

/// A node in the V-Tree (tournament bracket).
///
/// - For entries: `intensity` = backing G-node's `own` value.
/// - For structural nodes: `intensity` = sum of children's intensities.
///
/// # Layout (`V = u64`)
///
/// Where `u64` is 8-byte aligned, this node is 64 bytes and `cached_depth`
/// fills the padding between `parent` and `kind` at no memory cost. Where
/// `u64` is 4-byte aligned (32-bit x86), it is 60 bytes and the cache adds
/// four bytes. See ADR-M-029.
#[derive(Debug)]
pub struct VNode<V: Accumulator> {
    /// Intensity (sum for structural, own for entry).
    pub(crate) intensity: Tracked<V>,
    /// Parent in the V-Tree.
    pub parent: Option<VSlotPointer>,
    /// Cached V-Tree depth. `DEPTH_STALE` indicates needs recompute.
    /// Uses `AtomicU32` for thread safety while allowing read-path caching (ADR-M-029).
    pub cached_depth: AtomicU32,
    /// Entry or structural discriminant.
    pub kind: VKind<V>,
}

// Manual Clone impl since AtomicU32 doesn't derive Clone
impl<V: Accumulator> Clone for VNode<V> {
    fn clone(&self) -> Self {
        Self {
            intensity: self.intensity,
            parent: self.parent,
            cached_depth: AtomicU32::new(self.cached_depth.load(Ordering::Relaxed)),
            kind: self.kind.clone(),
        }
    }
}

impl<V: Accumulator> VNode<V> {
    /// Return the current intensity with its evidence.
    pub(crate) const fn intensity_pair(&self) -> Tracked<V> {
        self.intensity
    }

    /// Return the scalar center of the current intensity.
    pub(crate) const fn intensity_value(&self) -> V {
        self.intensity.parts().0
    }

    /// Replace the intensity and its evidence together.
    pub(crate) const fn set_intensity_pair(&mut self, intensity: Tracked<V>) {
        self.intensity = intensity;
    }

    /// Set only the stored center in a fixture, leaving its evidence unchanged.
    #[cfg(test)]
    pub(crate) const fn set_intensity_center_for_test(&mut self, intensity: V) {
        self.intensity = self.intensity.with_center_for_test(intensity);
    }

    /// Set only the stored evidence in an independent corruption fixture.
    #[cfg(test)]
    pub(crate) const fn set_intensity_radius_for_test(
        &mut self,
        radius: <<V as Accumulator>::Consistency as SealedPolicy<V>>::Radius,
    ) {
        self.intensity = self.intensity.with_radius_for_test(radius);
    }
}

// The cache fills padding when u64 has 8-byte alignment; with 4-byte
// alignment it adds four bytes. Both layouts fit within 64 bytes. See ADR-M-029.
const _: () = assert!(std::mem::size_of::<VNode<u64>>() == if std::mem::align_of::<u64>() == 8 { 64 } else { 60 });

/// Discriminant for V-node type. See §IDEA M-4.2 and §IDEA M-4.3.
#[derive(Debug, Clone)]
pub enum VKind<V: Accumulator> {
    /// A V-Tree leaf backed by a G-node (§IDEA M-4.2).
    Entry {
        /// The backing G-node.
        gnode: GSlotPointer,
        /// True iff the backing G-node is on the contour
        /// (has uncovered range). True for terminal AND semi-internal. §IDEA M-4.2.
        is_exposed: bool,
        /// Implementation cache: true iff the backing G-node has zero
        /// children and can be safely evicted. True for terminal only.
        /// Caches `¬has_dependents(gnode)` to avoid gnodes chase in
        /// propagation and eviction scan.
        is_evictable: bool,
    },
    /// Pure structural scaffolding with 2 or 3 children (§IDEA M-4.3).
    Structural {
        /// Packed child intensities and IDs (`SoA` layout).
        children: PackedChildren<V>,
        /// True iff any descendant entry backs a
        /// 0-child G-node (governs eviction scan pruning). §IDEA M-4.3.
        has_evictable: bool,
    },
}

// ── PackedChildren ──────────────────────────────────────────────────

/// `SoA` (struct-of-arrays) storage for 2 or 3 V-node children.
///
/// Intensities are packed contiguously for cache-friendly sampling:
/// the sampling decision reads 24 bytes of intensities in one scan,
/// then follows a single 4-byte child ID.
///
/// # Layout (40 bytes for `V = u64`)
///
/// ```text
/// intensities: [V; 3]           — 24 bytes (hot: sampling scan)
/// ids:         [Option<VSlotPointer>; 3] — 12 bytes (cold: follow after choice)
/// len:         u8                — 1 byte (2 or 3)
/// ```
#[derive(Debug, Clone)]
pub struct PackedChildren<V: Accumulator> {
    /// Cached child intensities (hot data for sampling).
    intensities: [V; 3],
    /// Evidence copied from each authoritative child.
    radii: [<<V as Accumulator>::Consistency as SealedPolicy<V>>::Radius; 3],
    /// Child node IDs.
    pub ids: [Option<VSlotPointer>; 3],
    /// Number of children: 2 or 3.
    pub len: u8,
}

impl<V: Accumulator> PackedChildren<V> {
    /// Return one cached center without disturbing the contiguous sampling array.
    pub(crate) const fn intensity_value(&self, index: usize) -> V {
        self.intensities[index]
    }

    /// Return a cached child intensity with its copied evidence.
    pub(crate) fn intensity_pair(&self, index: usize) -> Tracked<V> {
        debug_assert!(index < self.len());
        Tracked::from_cached_child(self, index)
    }

    /// Return the two stored parts for the evidence owner within this crate.
    pub(crate) const fn cached_parts(&self, index: usize) -> (V, <<V as Accumulator>::Consistency as SealedPolicy<V>>::Radius) {
        (self.intensities[index], self.radii[index])
    }

    /// Replace one cached child intensity and its copied evidence together.
    pub(crate) fn set_intensity_pair(&mut self, index: usize, intensity: Tracked<V>) {
        debug_assert!(index < self.len());
        (self.intensities[index], self.radii[index]) = intensity.parts();
    }

    /// Alter one cached center without changing its copied evidence in tests.
    #[cfg(test)]
    pub(crate) fn set_intensity_center_for_test(&mut self, index: usize, intensity: V) {
        debug_assert!(index < self.len());
        self.intensities[index] = intensity;
    }

    /// Alter one cached radius without changing its copied center in tests.
    #[cfg(test)]
    pub(crate) fn set_intensity_radius_for_test(
        &mut self,
        index: usize,
        radius: <<V as Accumulator>::Consistency as SealedPolicy<V>>::Radius,
    ) {
        debug_assert!(index < self.len());
        self.radii[index] = radius;
    }

    /// Replace a child identity and copy its complete authoritative pair.
    ///
    /// # Panics
    ///
    /// Panics if the old child is absent. In debug builds, also panics if the replacement is already present.
    pub(crate) fn replace_child_pair(&mut self, old: VSlotPointer, new: VSlotPointer, intensity: Tracked<V>) {
        let index = self.find_index(old).expect("replace_child_pair: old id not found");
        debug_assert!(
            self.find_index(new).is_none(),
            "replace_child_pair: replacement already present"
        );
        self.ids[index] = Some(new);
        self.set_intensity_pair(index, intensity);
    }

    /// Create a 2-child node.
    #[must_use]
    #[cfg(test)]
    pub fn new_2(a: (VSlotPointer, V), b: (VSlotPointer, V)) -> Self {
        Self {
            intensities: [a.1, b.1, V::default()],
            radii: [crate::traits::consistency::unavailable_radius::<V>(); 3],
            ids: [Some(a.0), Some(b.0), None],
            len: 2,
        }
    }

    /// Create a 3-child node.
    #[must_use]
    #[cfg(test)]
    pub fn new_3(a: (VSlotPointer, V), b: (VSlotPointer, V), c: (VSlotPointer, V)) -> Self {
        Self {
            intensities: [a.1, b.1, c.1],
            radii: [crate::traits::consistency::unavailable_radius::<V>(); 3],
            ids: [Some(a.0), Some(b.0), Some(c.0)],
            len: 3,
        }
    }

    /// Create a 2-child cache by copying both authoritative pairs.
    pub(crate) fn new_2_pairs(a: (VSlotPointer, Tracked<V>), b: (VSlotPointer, Tracked<V>)) -> Self {
        let (a_center, a_radius) = a.1.parts();
        let (b_center, b_radius) = b.1.parts();
        Self {
            intensities: [a_center, b_center, V::default()],
            radii: [a_radius, b_radius, crate::traits::consistency::unavailable_radius::<V>()],
            ids: [Some(a.0), Some(b.0), None],
            len: 2,
        }
    }

    /// Create a 3-child cache by copying all authoritative pairs.
    pub(crate) const fn new_3_pairs(
        a: (VSlotPointer, Tracked<V>),
        b: (VSlotPointer, Tracked<V>),
        c: (VSlotPointer, Tracked<V>),
    ) -> Self {
        let (a_center, a_radius) = a.1.parts();
        let (b_center, b_radius) = b.1.parts();
        let (c_center, c_radius) = c.1.parts();
        Self {
            intensities: [a_center, b_center, c_center],
            radii: [a_radius, b_radius, c_radius],
            ids: [Some(a.0), Some(b.0), Some(c.0)],
            len: 3,
        }
    }

    /// Number of children (2 or 3).
    #[must_use]
    #[inline]
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    /// Returns `true` if there are no children. (Always false for a valid node.)
    #[must_use]
    #[inline]
    #[allow(dead_code)]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Get the `(id, intensity)` pair at `index`.
    ///
    /// # Panics
    ///
    /// Panics if `index >= self.len()`.
    #[must_use]
    #[inline]
    pub fn get(&self, index: usize) -> (VSlotPointer, V) {
        assert!(index < self.len(), "PackedChildren::get out of bounds");
        (
            self.ids[index].expect("child ID should be Some within len"),
            self.intensities[index],
        )
    }

    /// Iterate over `(id, intensity)` pairs.
    pub fn iter(&self) -> impl Iterator<Item = (VSlotPointer, V)> + '_ {
        (0..self.len()).map(|i| self.get(i))
    }

    /// Index of the child with the highest intensity.
    /// Ties broken by leftmost (index 0) wins.
    #[must_use]
    pub fn heaviest_child_index(&self) -> usize {
        let mut max_idx = 0;
        for i in 1..self.len() {
            // Strict greater-than: leftmost wins ties.
            if self.intensities[i] > self.intensities[max_idx] {
                max_idx = i;
            }
        }
        max_idx
    }

    /// Find the position of `id` in this node's children.
    #[must_use]
    pub fn find_index(&self, id: VSlotPointer) -> Option<usize> {
        (0..self.len()).find(|&i| self.ids[i] == Some(id))
    }

    /// Replace one child with another.
    ///
    /// # Panics
    ///
    /// Panics if `old` is not found among the children.
    #[cfg(test)]
    pub fn replace_child(&mut self, old: VSlotPointer, new: VSlotPointer, new_intensity: V) {
        let idx = self.find_index(old).expect("replace_child: old id not found");
        self.ids[idx] = Some(new);
        self.intensities[idx] = new_intensity;
        self.radii[idx] = crate::traits::consistency::unavailable_radius::<V>();
    }

    /// Add a child (2-node → 3-node).
    ///
    /// # Panics
    ///
    /// Panics if already a 3-node.
    #[cfg(test)]
    pub fn add_child(&mut self, id: VSlotPointer, intensity: V) {
        assert!(self.len == 2, "add_child: already a 3-node");
        self.ids[2] = Some(id);
        self.intensities[2] = intensity;
        self.radii[2] = crate::traits::consistency::unavailable_radius::<V>();
        self.len = 3;
    }

    /// Add a child and copy its complete authoritative intensity.
    ///
    /// # Panics
    ///
    /// Panics if already a 3-node.
    pub(crate) fn add_child_pair(&mut self, id: VSlotPointer, intensity: Tracked<V>) {
        let (center, radius) = intensity.parts();
        assert!(self.len == 2, "add_child_pair: already a 3-node");
        self.ids[2] = Some(id);
        self.intensities[2] = center;
        self.radii[2] = radius;
        self.len = 3;
    }

    /// Remove a child by ID (3-node → 2-node), returning the removed
    /// `(id, intensity)`.
    ///
    /// # Panics
    ///
    /// Panics if not a 3-node or if `id` is not found.
    pub fn remove_child(&mut self, id: VSlotPointer) -> (VSlotPointer, V) {
        assert!(self.len == 3, "remove_child: not a 3-node");
        let idx = self.find_index(id).expect("remove_child: id not found");
        let removed = self.get(idx);

        // Shift the last child into the removed slot if needed.
        if idx < 2 {
            self.ids[idx] = self.ids[2];
            self.intensities[idx] = self.intensities[2];
            self.radii[idx] = self.radii[2];
        }
        self.ids[2] = None;
        self.intensities[2] = V::default();
        self.radii[2] = crate::traits::consistency::unavailable_radius::<V>();
        self.len = 2;
        removed
    }

    /// Update the cached intensity at `index`.
    #[cfg(test)]
    #[inline]
    pub fn update_intensity(&mut self, index: usize, new: V) {
        debug_assert!(index < self.len());
        self.intensities[index] = new;
        self.radii[index] = crate::traits::consistency::unavailable_radius::<V>();
    }
}

// ── Default impls ────────────────────────────────────────────────────

impl<V: Accumulator> Default for VNode<V> {
    fn default() -> Self {
        Self {
            intensity: Tracked::dead(),
            parent: None,
            cached_depth: AtomicU32::new(DEPTH_STALE),
            kind: VKind::Entry {
                gnode: GSlotPointer::from_index(0), // dead sentinel
                is_exposed: false,
                is_evictable: false,
            },
        }
    }
}

impl<V: Accumulator> Default for PackedChildren<V> {
    fn default() -> Self {
        Self {
            intensities: [V::default(); 3],
            radii: [crate::traits::consistency::unavailable_radius::<V>(); 3],
            ids: [None; 3],
            len: 0,
        }
    }
}

// ── Size check ───────────────────────────────────────────────────────

#[cfg(test)]
mod tests {}
