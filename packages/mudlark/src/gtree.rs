// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! G-Tree operations: spatial routing and sum propagation.
//!
//! Implements §IDEA M-5.2 (routing) and §IDEA M-8 Step 4 (sum propagation).
//! See ADR-M-012 for the decision to use recomputation (not delta
//! propagation) on the `observe()` hot path.

use crate::arena::Arena;
use crate::gnode::GNode;
use crate::handle::GSlotPointer;
use crate::rebalance::RepairFailure;
use crate::traits::consistency::Tracked;
use crate::traits::{Accumulator, Coordinate};

fn fresh_sum<C: Coordinate, V: Accumulator>(gnodes: &Arena<GNode<C, V>>, id: GSlotPointer) -> Result<Tracked<V>, RepairFailure> {
    let node = gnodes.get(id.index());
    let child = |id: Option<GSlotPointer>| id.map_or_else(|| Tracked::zero(), |id| gnodes.get(id.index()).sum_pair());
    let children = child(node.left)
        .checked_production_add(child(node.right))
        .ok_or(RepairFailure::Arithmetic("required G fold is not representable"))?;
    node.own_pair()
        .checked_production_add(children)
        .ok_or(RepairFailure::Arithmetic("required G fold is not representable"))
}

/// Check the same child-before-own fold order used by `fresh_sum` without
/// changing graph storage or recording numerical evidence.
pub fn checked_fold<V: Accumulator>(own: V, left: V, right: V) -> Option<V> {
    own.checked_add(left.checked_add(right)?)
}

/// Check the changed path above a subtree before its first committed write.
/// `subtree_sum` is the prospective sum at `start`.
pub fn checked_ancestor_total<C: Coordinate, V: Accumulator>(
    gnodes: &Arena<GNode<C, V>>,
    start: GSlotPointer,
    subtree_sum: V,
) -> Option<V> {
    let mut child_id = start;
    let mut child_sum = subtree_sum;
    while let Some(parent_id) = gnodes.get(child_id.index()).parent {
        let parent = gnodes.get(parent_id.index());
        let left = if parent.left == Some(child_id) {
            child_sum
        } else {
            parent.left.map_or_else(V::zero, |id| gnodes.get(id.index()).sum_value())
        };
        let right = if parent.right == Some(child_id) {
            child_sum
        } else {
            parent.right.map_or_else(V::zero, |id| gnodes.get(id.index()).sum_value())
        };
        child_sum = checked_fold(parent.own_value(), left, right)?;
        child_id = parent_id;
    }
    Some(child_sum)
}

/// Route to the terminal or semi-internal G-node that should receive
/// an observation at coordinate `x`.
///
/// Iterative descent through the G-Tree. Handles all three node states
/// uniformly:
/// - Terminal (0 children): returns immediately.
/// - Semi-internal (1 child): routes to the child or falls through.
/// - Internal (2 children): always routes to a child.
///
/// See §IDEA M-5.2 `route_to_receiver`.
#[must_use]
pub fn route_to_receiver<C: Coordinate, V: Accumulator>(
    gnodes: &Arena<GNode<C, V>>,
    root: GSlotPointer,
    x: C,
    n: u32,
) -> GSlotPointer {
    let mut current = root;
    loop {
        let g = gnodes.get(current.index());
        if g.is_terminal() {
            return current;
        }
        let mid = g.midpoint(n);
        if x < mid {
            if let Some(left) = g.left {
                current = left;
            } else {
                return current;
            }
        } else if let Some(right) = g.right {
            current = right;
        } else {
            return current;
        }
    }
}

/// Recompute `sum = own + left.sum + right.sum` from `start` upward
/// to the G-Tree root, directly reasserting G-I1 at each level.
///
/// Used by `observe()` on the hot path instead of
/// `propagate_g_sums` (moved to tests), avoiding the need for subtraction on
/// `Accumulator`. See ADR-M-012 for the full analysis.
///
/// Cost: `O(depth_geo)`, with one extra sibling read per level vs
/// delta propagation.
/// An unavailable required addition returns a repair failure before that
/// node's value and evidence are published. Earlier path writes remain.
pub fn recompute_g_sums<C: Coordinate, V: Accumulator>(
    gnodes: &mut Arena<GNode<C, V>>,
    start: GSlotPointer,
) -> Result<(), RepairFailure> {
    let mut current = Some(start);
    while let Some(id) = current {
        #[cfg(test)]
        REFOLD_VISITS.with(|visits| visits.set(visits.get() + 1));
        let sum = fresh_sum(gnodes, id)?;
        let g = gnodes.get_mut(id.index());
        g.set_sum_pair(sum);
        current = g.parent;
    }
    Ok(())
}

#[cfg(test)]
thread_local! {
    static REFOLD_VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub fn take_refold_visits() -> usize {
    REFOLD_VISITS.with(|visits| visits.replace(0))
}

/// Recompute `g.sum` for every G-node in a subtree, bottom-up.
///
/// `preorder` must list nodes in pre-order (root first). The function
/// iterates in reverse (post-order: leaves first) so each node's
/// children are already correct when it is visited.
///
/// Cost: $O(|\text{preorder}|)$.
///
/// Used by `decay()` after scaling `g.own` values.
/// An unavailable required addition returns a repair failure before that
/// node's value and evidence are published. Earlier subtree writes remain.
pub fn recompute_g_sums_subtree<C: Coordinate, V: Accumulator>(
    gnodes: &mut Arena<GNode<C, V>>,
    preorder: &[GSlotPointer],
) -> Result<(), RepairFailure> {
    for &gid in preorder.iter().rev() {
        let sum = fresh_sum(gnodes, gid)?;
        gnodes.get_mut(gid.index()).set_sum_pair(sum);
    }
    Ok(())
}

#[cfg(test)]
mod tests {}
