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
use crate::traits::consistency::Tracked;
use crate::traits::{Accumulator, Coordinate};

fn fresh_sum<C: Coordinate, V: Accumulator>(gnodes: &Arena<GNode<C, V>>, id: GSlotPointer) -> Tracked<V> {
    let node = gnodes.get(id.index());
    let child = |id: Option<GSlotPointer>| {
        id.map_or_else(
            || Tracked::leaf(V::zero()),
            |id| {
                let node = gnodes.get(id.index());
                Tracked::stored(node.sum, node.sum_radius)
            },
        )
    };
    Tracked::leaf(node.own).add(child(node.left).add(child(node.right)))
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
pub fn recompute_g_sums<C: Coordinate, V: Accumulator>(gnodes: &mut Arena<GNode<C, V>>, start: GSlotPointer) {
    let mut current = Some(start);
    while let Some(id) = current {
        let (sum, radius) = fresh_sum(gnodes, id).parts();
        let g = gnodes.get_mut(id.index());
        g.sum = sum;
        g.sum_radius = radius;
        current = g.parent;
    }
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
pub fn recompute_g_sums_subtree<C: Coordinate, V: Accumulator>(gnodes: &mut Arena<GNode<C, V>>, preorder: &[GSlotPointer]) {
    for &gid in preorder.iter().rev() {
        let (sum, radius) = fresh_sum(gnodes, gid).parts();
        let g = gnodes.get_mut(gid.index());
        g.sum = sum;
        g.sum_radius = radius;
    }
}

#[cfg(test)]
mod tests {}
