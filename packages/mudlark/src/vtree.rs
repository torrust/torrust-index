// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! V-Tree operations: insertion, removal, sum propagation, and flag
//! propagation.
//!
//! Implements §IDEA M-9 (entry management) and §IDEA M-8.9 (V-sum
//! propagation helpers).

use std::sync::atomic::Ordering;

use crate::arena::Arena;
use crate::gnode::GNode;
use crate::handle::VSlotPointer;
use crate::rebalance::RepairFailure;
use crate::traits::consistency::Tracked;
use crate::traits::{Accumulator, Coordinate, exact_addition_declared};
use crate::vnode::{DEPTH_STALE, PackedChildren, VKind, VNode};

/// Compute a structural node's current child fold before it becomes visible.
///
/// # Panics
///
/// Panics with the declared repair payload if a required child sum is not representable.
pub fn initialize_structural_radius<V: Accumulator>(vnodes: &Arena<VNode<V>>, node: &mut VNode<V>) {
    let VKind::Structural { children, .. } = &mut node.kind else {
        return;
    };
    let mut total = Tracked::zero();
    let mut pairs = [Tracked::zero(); 3];
    for (i, slot) in pairs.iter_mut().enumerate().take(children.len()) {
        let id = children.get(i).0;
        let pair = vnodes.get(id.index()).intensity_pair();
        total = required_v_add(total, pair);
        *slot = pair;
    }
    for (i, pair) in pairs.into_iter().enumerate().take(children.len()) {
        children.set_intensity_pair(i, pair);
    }
    node.set_intensity_pair(total);
}

/// Add a required child pair without publishing a partially computed fold.
///
/// # Panics
///
/// Panics with the declared repair payload if the sum is not representable.
fn required_v_add<V: Accumulator>(left: Tracked<V>, right: Tracked<V>) -> Tracked<V> {
    left.checked_production_add(right)
        .unwrap_or_else(|| RepairFailure::Arithmetic("required V fold is not representable").panic_legacy())
}

/// Refresh regrouped nodes and their parent caches through the root.
///
/// # Panics
///
/// Panics with the declared repair payload if a required child sum is not representable.
pub fn refold_to_root<V: Accumulator>(vnodes: &mut Arena<VNode<V>>, start: VSlotPointer) {
    if exact_addition_declared::<V>() {
        return;
    }
    let mut current = Some(start);
    while let Some(id) = current {
        if matches!(vnodes.get(id.index()).kind, VKind::Structural { .. }) {
            recompute_structural_intensity(vnodes, id);
        }
        let intensity = vnodes.get(id.index()).intensity_value();
        current = vnodes.get(id.index()).parent;
        update_parent_cached_intensity(vnodes, id, intensity);
    }
}

/// Remove a V-entry (leaf) from the V-Tree.
///
/// Implements §IDEA M-9.2. Handles:
/// - Root entry → empty tree.
/// - 3-node parent → 2-node parent.
/// - 2-node parent → structural collapse.
///
/// Returns the new V-root (None if tree is now empty).
///
/// # Panics
///
/// Panics if the V topology is incoherent or a required V fold cannot be represented.
#[cfg(test)]
pub fn vtree_remove_leaf<C: Coordinate, V: Accumulator>(
    vnodes: &mut Arena<VNode<V>>,
    gnodes: &mut Arena<GNode<C, V>>,
    v_id: VSlotPointer,
    v_root: Option<VSlotPointer>,
) -> Option<VSlotPointer> {
    try_vtree_remove_leaf(vnodes, gnodes, v_id, v_root).unwrap_or_else(|failure| failure.panic_legacy())
}

/// Remove a V leaf while retaining allocation refusal for the enclosing mutation.
///
/// # Panics
///
/// Panics if the V topology is incoherent or a required V fold cannot be represented.
pub fn try_vtree_remove_leaf<C: Coordinate, V: Accumulator>(
    vnodes: &mut Arena<VNode<V>>,
    gnodes: &mut Arena<GNode<C, V>>,
    v_id: VSlotPointer,
    v_root: Option<VSlotPointer>,
) -> Result<Option<VSlotPointer>, RepairFailure> {
    let span = tracing::debug_span!("vtree_remove_leaf", v_id = v_id.index(), case = tracing::field::Empty,).entered();

    // Clear the G-node's entry link.
    if let VKind::Entry { gnode, .. } = vnodes.get(v_id.index()).kind {
        gnodes.get_mut(gnode.index()).entry = None;
    }

    let parent = vnodes.get(v_id.index()).parent;

    // Case: root entry (no parent).
    let Some(p_id) = parent else {
        span.record("case", "root");
        vnodes.try_dealloc(v_id.index())?;
        return Ok(None);
    };

    let p = vnodes.get(p_id.index());
    let p_child_count = match &p.kind {
        VKind::Structural { children, .. } => children.len(),
        VKind::Entry { .. } => unreachable!("parent of entry should be structural"),
    };

    if p_child_count == 3 {
        // 3-node → 2-node: just remove the child.
        span.record("case", "shrink");
        remove_child_from_structural(vnodes, p_id, v_id);
        propagate_v_sums_from(vnodes, p_id);
        propagate_evictable_flags(vnodes, p_id);
        vnodes.try_dealloc(v_id.index())?;
        return Ok(v_root);
    }

    // 2-node parent → collapse: sole surviving child replaces parent.
    span.record("case", "collapse");
    let sole_id = sole_sibling(vnodes, p_id, v_id);
    let grandparent = vnodes.get(p_id.index()).parent;

    vnodes.get_mut(sole_id.index()).parent = grandparent;

    // Invalidate depth cache for sole subtree (it moved up one level)
    invalidate_depth_subtree(vnodes, sole_id);

    let new_root = grandparent.map_or(Some(sole_id), |g_id| {
        let sole_int = vnodes.get(sole_id.index()).intensity_value();
        replace_child_in_parent(vnodes, g_id, p_id, sole_id, sole_int);
        propagate_v_sums_from(vnodes, g_id);
        propagate_evictable_flags(vnodes, g_id);
        v_root
    });

    vnodes.try_dealloc(p_id.index())?;
    vnodes.try_dealloc(v_id.index())?;
    Ok(new_root)
}

/// Propagate V-Tree sum intensities upward from `start`.
///
/// Implements §IDEA M-8.9.1 `propagate_v_sums`.
///
/// # Panics
///
/// Panics with the declared repair payload if a required child sum is not representable.
pub fn propagate_v_sums<V: Accumulator>(vnodes: &mut Arena<VNode<V>>, start: VSlotPointer) {
    tracing::trace!(start = start.index(), "propagate_v_sums");
    #[cfg(debug_assertions)]
    let mut path_child = start;
    let mut current = vnodes.get(start.index()).parent;
    while let Some(id) = current {
        // A value-only observation relies on coherent off-path child copies:
        // refreshing every pair at this ancestor must change only the path
        // child's copy. Check that premise locally in debug builds.
        #[cfg(debug_assertions)]
        if let VKind::Structural { children, .. } = &vnodes.get(id.index()).kind {
            for i in 0..children.len() {
                let (child, _) = children.get(i);
                if child == path_child {
                    continue;
                }
                let (cached_center, cached_radius) = children.cached_parts(i);
                let (actual_center, actual_radius) = vnodes.get(child.index()).intensity_pair().parts();
                let cached_undefined = cached_center.partial_cmp(&cached_center).is_none();
                let actual_undefined = actual_center.partial_cmp(&actual_center).is_none();
                let same_center = cached_center == actual_center || (cached_undefined && actual_undefined);
                let same_radius = cached_radius == actual_radius
                    || matches!(
                        (
                            crate::traits::consistency::physical_radius_bits::<V>(cached_radius),
                            crate::traits::consistency::physical_radius_bits::<V>(actual_radius)
                        ),
                        (Some(left), Some(right)) if left == right
                    );
                debug_assert!(
                    same_center && same_radius,
                    "off-path V child cache changed during propagation"
                );
            }
        }
        recompute_structural_intensity(vnodes, id);
        let new_int = vnodes.get(id.index()).intensity_value();
        update_parent_cached_intensity(vnodes, id, new_int);
        #[cfg(debug_assertions)]
        {
            path_child = id;
        }
        current = vnodes.get(id.index()).parent;
    }
}

/// Recompute all V-structural intensities bottom-up from `v_root`.
///
/// Assumes V-entry intensities are already correct (synced from
/// `g.own`). Restores V-I1 for every structural node by post-order
/// traversal: each structural node's `PackedChildren::intensities`
/// and `intensity` are recomputed from its children's current values.
///
/// Cost: $O(V)$ — every V-node visited once.
///
/// Used by `decay()` after bulk-updating entry intensities.
///
/// # Panics
///
/// Panics with the declared repair payload if a required child sum is not representable.
pub fn recompute_all_v_intensities<V: Accumulator>(vnodes: &mut Arena<VNode<V>>, v_root: VSlotPointer) {
    recompute_v_postorder(vnodes, v_root);
}

/// Post-order traversal: recurse into children first, then recompute
/// this node's cached intensities and sum.
///
/// V-tree depth is O(log E), so recursion depth is bounded and safe.
fn recompute_v_postorder<V: Accumulator>(vnodes: &mut Arena<VNode<V>>, id: VSlotPointer) {
    // Collect child IDs (if structural) before mutating.
    let child_ids: Option<Vec<VSlotPointer>> = {
        let node = vnodes.get(id.index());
        match &node.kind {
            VKind::Entry { .. } => None,
            VKind::Structural { children, .. } => {
                let ids: Vec<VSlotPointer> = (0..children.len()).map(|i| children.get(i).0).collect();
                Some(ids)
            }
        }
    };

    let Some(child_ids) = child_ids else {
        // Entry — leaf; intensity already correct.
        return;
    };

    // 1. Recurse into children (post-order).
    for &child in &child_ids {
        recompute_v_postorder(vnodes, child);
    }

    // Refresh cached children and the owning sum only after the fold succeeds.
    recompute_structural_intensity(vnodes, id);
}

/// Propagate evictable flags upward from `start`.
///
/// Implements §IDEA M-9.3. Early-terminates when a flag is unchanged.
pub fn propagate_evictable_flags<V: Accumulator>(vnodes: &mut Arena<VNode<V>>, start: VSlotPointer) {
    let mut current = Some(start);
    while let Some(id) = current {
        let node = vnodes.get(id.index());
        match &node.kind {
            VKind::Entry { .. } => {
                current = node.parent;
            }
            VKind::Structural { children, has_evictable } => {
                let old = *has_evictable;
                let new_flag = compute_has_evictable(vnodes, children);
                if new_flag == old {
                    return; // No change — stop propagation.
                }
                // Must drop borrow before mutating.
                let parent = node.parent;
                set_has_evictable(vnodes, id, new_flag);
                current = parent;
            }
        }
    }
}

/// Compute the true V-Tree depth without changing or warming the cache.
/// Split gating and eviction revalidation use this read-only O(depth) path
/// before their first possible graph write.
pub fn v_depth_uncached<V: Accumulator>(vnodes: &Arena<VNode<V>>, id: VSlotPointer) -> u32 {
    let node = vnodes.get(id.index());
    node.parent.map_or(0, |p| v_depth_uncached(vnodes, p) + 1)
}

/// Compute the V-Tree depth (number of parent hops) of node `id`.
///
/// The V-root has depth 0. Callers that can update the cache use this path;
/// mutation preflight uses `v_depth_uncached` instead.
///
/// Uses opportunistic caching with path warming (ADR-M-029):
/// - Fast path: return cached depth if valid
/// - Slow path: recurse to parent, cache all nodes on path
#[must_use]
pub fn v_depth<V: Accumulator>(vnodes: &Arena<VNode<V>>, id: VSlotPointer) -> u32 {
    let node = vnodes.get(id.index());
    let cached = node.cached_depth.load(Ordering::Relaxed);

    // Fast path: cached and valid
    if cached != DEPTH_STALE {
        #[cfg(debug_assertions)]
        assert_eq!(cached, v_depth_uncached(vnodes, id), "cached depth mismatch for VNode {id:?}");
        return cached;
    }

    // Slow path: recurse to parent, cache on return
    let depth = node.parent.map_or(0, |p| v_depth(vnodes, p) + 1);
    node.cached_depth.store(depth, Ordering::Relaxed);
    depth
}

/// Invalidate cached depth for a subtree rooted at `root`.
///
/// Uses early-exit: if a node is already stale, its entire subtree
/// must also be stale (ancestor invariant from ADR-M-029).
pub fn invalidate_depth_subtree<V: Accumulator>(vnodes: &Arena<VNode<V>>, root: VSlotPointer) {
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let node = vnodes.get(id.index());

        // Already stale → subtree also stale (invariant)
        if node.cached_depth.load(Ordering::Relaxed) == DEPTH_STALE {
            continue;
        }

        node.cached_depth.store(DEPTH_STALE, Ordering::Relaxed);

        if let VKind::Structural { children, .. } = &node.kind {
            for i in 0..children.len() {
                stack.push(children.get(i).0);
            }
        }
    }
}

/// Update the cached intensity for `child_id` in its parent's
/// `PackedChildren`.
///
/// After mutating a V-entry's intensity directly, this function
/// synchronizes the parent's cached copy so that subsequent
/// `propagate_v_sums` (which reads `PackedChildren::intensities`)
/// produces correct results.
///
/// No-op if `child_id` has no parent (i.e. it is the V-root).
pub fn update_parent_cached_intensity<V: Accumulator>(vnodes: &mut Arena<VNode<V>>, child_id: VSlotPointer, new_intensity: V) {
    let parent = vnodes.get(child_id.index()).parent;
    let child_pair = vnodes.get(child_id.index()).intensity_pair();
    debug_assert!(
        child_pair.parts().0 == new_intensity
            || (child_pair.parts().0.partial_cmp(&child_pair.parts().0).is_none()
                && new_intensity.partial_cmp(&new_intensity).is_none())
    );
    let Some(p_id) = parent else { return };
    let p = vnodes.get_mut(p_id.index());
    if let VKind::Structural { children, .. } = &mut p.kind
        && let Some(idx) = children.find_index(child_id)
    {
        children.set_intensity_pair(idx, child_pair);
    }
}

// ── Internal helpers ─────────────────────────────────────────────────

/// Replace a child in a structural parent's `PackedChildren`.
pub fn replace_child_in_parent<V: Accumulator>(
    vnodes: &mut Arena<VNode<V>>,
    parent: VSlotPointer,
    old_child: VSlotPointer,
    new_child: VSlotPointer,
    new_intensity: V,
) {
    let child_pair = vnodes.get(new_child.index()).intensity_pair();
    debug_assert!(
        child_pair.parts().0 == new_intensity
            || (child_pair.parts().0.partial_cmp(&child_pair.parts().0).is_none()
                && new_intensity.partial_cmp(&new_intensity).is_none())
    );
    let p = vnodes.get_mut(parent.index());
    if let VKind::Structural { children, .. } = &mut p.kind {
        children.replace_child_pair(old_child, new_child, child_pair);
    }
}

/// Remove a child from a 3-node structural parent (→ 2-node).
fn remove_child_from_structural<V: Accumulator>(vnodes: &mut Arena<VNode<V>>, parent: VSlotPointer, child: VSlotPointer) {
    let p = vnodes.get_mut(parent.index());
    if let VKind::Structural { children, .. } = &mut p.kind {
        children.remove_child(child);
    }
}

/// Get the sole sibling of `child` in a 2-node `parent`.
fn sole_sibling<V: Accumulator>(vnodes: &Arena<VNode<V>>, parent: VSlotPointer, child: VSlotPointer) -> VSlotPointer {
    let p = vnodes.get(parent.index());
    if let VKind::Structural { children, .. } = &p.kind {
        for i in 0..children.len() {
            let (id, _) = children.get(i);
            if id != child {
                return id;
            }
        }
    }
    unreachable!("sole_sibling: child not found in parent");
}

/// Recompute a structural node's intensity from its current children.
///
/// # Panics
///
/// Panics with the declared repair payload if a required child sum is not representable.
pub fn recompute_structural_intensity<V: Accumulator>(vnodes: &mut Arena<VNode<V>>, id: VSlotPointer) {
    let node = vnodes.get(id.index());
    if let VKind::Structural { children, .. } = &node.kind {
        let mut total = Tracked::zero();
        let mut pairs = [Tracked::zero(); 3];
        let len = children.len();
        for (i, slot) in pairs.iter_mut().enumerate().take(len) {
            let pair = vnodes.get(children.get(i).0.index()).intensity_pair();
            total = required_v_add(total, pair);
            *slot = pair;
        }
        let node = vnodes.get_mut(id.index());
        if let VKind::Structural { children, .. } = &mut node.kind {
            for (i, pair) in pairs.into_iter().enumerate().take(len) {
                children.set_intensity_pair(i, pair);
            }
        }
        node.set_intensity_pair(total);
    }
}

/// Propagate V-sums starting at `start` (inclusive) then upward.
fn propagate_v_sums_from<V: Accumulator>(vnodes: &mut Arena<VNode<V>>, start: VSlotPointer) {
    recompute_structural_intensity(vnodes, start);
    let new_int = vnodes.get(start.index()).intensity_value();
    update_parent_cached_intensity(vnodes, start, new_int);
    propagate_v_sums(vnodes, start);
}

/// Compute the `has_evictable` flag from children.
fn compute_has_evictable<V: Accumulator>(vnodes: &Arena<VNode<V>>, children: &PackedChildren<V>) -> bool {
    for i in 0..children.len() {
        let (child_id, _) = children.get(i);
        let child = vnodes.get(child_id.index());
        let child_flag = match &child.kind {
            VKind::Entry { is_evictable, .. } => *is_evictable,
            VKind::Structural { has_evictable, .. } => *has_evictable,
        };
        if child_flag {
            return true;
        }
    }
    false
}

/// Set the `has_evictable` flag on a structural node.
fn set_has_evictable<V: Accumulator>(vnodes: &mut Arena<VNode<V>>, id: VSlotPointer, flag: bool) {
    let node = vnodes.get_mut(id.index());
    if let VKind::Structural { has_evictable, .. } = &mut node.kind {
        *has_evictable = flag;
    }
}

#[cfg(test)]
mod tests {}
