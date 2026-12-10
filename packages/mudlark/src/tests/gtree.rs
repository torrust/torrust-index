// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Unit tests for **G-tree spatial routing**, **sum propagation**, and
//! **depth-derived boundaries** (§IDEA M-5.2, §IDEA M-8 Step 4).
//!
//! The routing tests (`route_to_receiver`) exercise the binary descent
//! that maps an observation coordinate to the correct receiver node —
//! covering terminal (leaf), internal (two children), semi-internal
//! (one child), and multi-level topologies.
//!
//! The propagation tests verify two complementary paths for maintaining
//! the summation invariant (G-I1): a test-only bottom-up delta walker
//! (`propagate_g_sums`) and the production `recompute_g_sums` /
//! `recompute_g_sums_subtree` functions that rebuild sums from `own`
//! values — including repair of arbitrarily stale sums.
//!
//! The boundary tests use stored geometric depth for integer and float
//! cells, including float finality at the configured unit resolution.
//!
//! # Test index
//!
//! ## `route_to_receiver`
//!
//! | Test | Focus |
//! |------|-------|
//! | [`route_single_node`] | any coordinate routes to a lone root |
//! | [`route_with_children`] | left/right binary descent with two children |
//! | [`route_semi_internal`] | left child present, right half falls through to root |
//! | [`route_semi_internal_right_only`] | right child present, left half falls through to root |
//! | [`route_three_levels`] | three-level descent (root → left → ll/lr, root → right) |
//!
//! ## `propagate_g_sums` (test-only delta propagation)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`propagate_sums_upward`] | delta from left child bubbles to root, sibling untouched |
//! | [`propagate_sums_three_levels`] | delta from grandchild propagates through two ancestors |
//!
//! ## `recompute_g_sums`
//!
//! | Test | Focus |
//! |------|-------|
//! | [`checked_g_recompute_counts_only_production_adds`] | Required G folds count float stages once; independent checks count none |
//! | [`recompute_single_node`] | leaf: `sum = own` |
//! | [`recompute_from_root`] | recompute starting at root itself (no parent walk) |
//! | [`recompute_with_two_children`] | `root.sum = own + left.sum + right.sum` |
//! | [`recompute_semi_internal`] | missing right child contributes zero |
//!
//! ## `recompute_g_sums_subtree`
//!
//! | Test | Focus |
//! |------|-------|
//! | [`subtree_recompute_single_node`] | single-node subtree |
//! | [`subtree_recompute_three_nodes`] | post-order rebuild over root + two children |
//! | [`subtree_recompute_three_levels`] | three-level pre-order traversal produces correct sums |
//! | [`subtree_recompute_dirty_sums`] | repairs arbitrarily wrong sums (simulates post-decay) |
//!
//! ## Stored depth
//!
//! | Test | Focus |
//! |------|-------|
//! | [`stored_depth_derives_integer_bounds`] | exact integer ends and midpoint |
//! | [`stored_depth_derives_float_bounds`] | exact float ends and finality |

use crate::arena::Arena;
use crate::gnode::GNode;
use crate::gtree::{recompute_g_sums, recompute_g_sums_subtree, route_to_receiver};
use crate::handle::GSlotPointer;
use crate::traits::{Accumulator, Coordinate};

#[test]
fn checked_g_recompute_counts_only_production_adds() {
    let mut arena: Arena<GNode<u64, f64>> = Arena::new();
    let root = GSlotPointer::from_index(arena.alloc(GNode::default()).0);
    arena.get_mut(root.index()).set_own_value(2.0);
    let count = crate::rounding_count::Scope::begin();
    recompute_g_sums(&mut arena, root).unwrap();
    assert_eq!(arena.get(root.index()).sum_value(), 2.0);
    let _ = crate::traits::consistency::Tracked::<f64>::zero().checked_add(crate::traits::consistency::Tracked::zero());
    assert_eq!(count.finish(), Some(2));
}

// ── Helpers ─────────────────────────────────────────────────

/// Propagate a value delta upward from `start` to the G-Tree root,
/// maintaining G-I1 (summation invariant).
fn propagate_g_sums<C: Coordinate, V: Accumulator>(gnodes: &mut Arena<GNode<C, V>>, start: GSlotPointer, delta: V) {
    let mut current = Some(start);
    while let Some(id) = current {
        let g = gnodes.get_mut(id.index());
        g.set_sum_center_for_test(V::add(g.sum_value(), delta));
        current = g.parent;
    }
}

fn make_terminal(arena: &mut Arena<GNode<u64, u64>>, lo: u64, depth: u32) -> GSlotPointer {
    let g = GNode {
        lo,
        depth,
        ..GNode::default()
    };
    GSlotPointer::from_index(arena.alloc(g).0)
}

/// Wire `left` and/or `right` as children of `parent`.
fn wire_children(
    arena: &mut Arena<GNode<u64, u64>>,
    parent: GSlotPointer,
    left: Option<GSlotPointer>,
    right: Option<GSlotPointer>,
) {
    arena.get_mut(parent.index()).left = left;
    arena.get_mut(parent.index()).right = right;
    if let Some(l) = left {
        arena.get_mut(l.index()).parent = Some(parent);
    }
    if let Some(r) = right {
        arena.get_mut(r.index()).parent = Some(parent);
    }
}

// ── route_to_receiver ───────────────────────────────────────

#[test]
fn route_single_node() {
    let mut arena = Arena::new();
    let root = make_terminal(&mut arena, 0, 0);
    // Any coordinate routes to the root.
    assert_eq!(route_to_receiver(&arena, root, 0, 3), root);
    assert_eq!(route_to_receiver(&arena, root, 5, 3), root);
    assert_eq!(route_to_receiver(&arena, root, 7, 3), root);
}

#[test]
fn route_with_children() {
    let mut arena = Arena::new();
    let root = make_terminal(&mut arena, 0, 0);
    let left = make_terminal(&mut arena, 0, 1);
    let right = make_terminal(&mut arena, 4, 1);
    wire_children(&mut arena, root, Some(left), Some(right));

    assert_eq!(route_to_receiver(&arena, root, 0, 3), left);
    assert_eq!(route_to_receiver(&arena, root, 3, 3), left);
    assert_eq!(route_to_receiver(&arena, root, 4, 3), right);
    assert_eq!(route_to_receiver(&arena, root, 7, 3), right);
}

#[test]
fn route_semi_internal() {
    let mut arena = Arena::new();
    let root = make_terminal(&mut arena, 0, 0);
    let left = make_terminal(&mut arena, 0, 1);
    wire_children(&mut arena, root, Some(left), None);

    // Left half routes to child.
    assert_eq!(route_to_receiver(&arena, root, 2, 3), left);
    // Right half falls through to root.
    assert_eq!(route_to_receiver(&arena, root, 6, 3), root);
}

#[test]
fn route_semi_internal_right_only() {
    let mut arena = Arena::new();
    let root = make_terminal(&mut arena, 0, 0);
    let right = make_terminal(&mut arena, 4, 1);
    wire_children(&mut arena, root, None, Some(right));

    // Right half routes to child.
    assert_eq!(route_to_receiver(&arena, root, 4, 3), right);
    assert_eq!(route_to_receiver(&arena, root, 7, 3), right);
    // Left half falls through to root.
    assert_eq!(route_to_receiver(&arena, root, 0, 3), root);
    assert_eq!(route_to_receiver(&arena, root, 3, 3), root);
}

#[test]
fn route_three_levels() {
    // root [0,8) → left [0,4) → ll [0,2), lr [2,4)
    //             → right [4,8) (terminal)
    let mut arena = Arena::new();
    let root = make_terminal(&mut arena, 0, 0);
    let left = make_terminal(&mut arena, 0, 1);
    let right = make_terminal(&mut arena, 4, 1);
    let ll = make_terminal(&mut arena, 0, 2);
    let lr = make_terminal(&mut arena, 2, 2);

    wire_children(&mut arena, root, Some(left), Some(right));
    wire_children(&mut arena, left, Some(ll), Some(lr));

    assert_eq!(route_to_receiver(&arena, root, 0, 3), ll);
    assert_eq!(route_to_receiver(&arena, root, 1, 3), ll);
    assert_eq!(route_to_receiver(&arena, root, 2, 3), lr);
    assert_eq!(route_to_receiver(&arena, root, 3, 3), lr);
    assert_eq!(route_to_receiver(&arena, root, 4, 3), right);
    assert_eq!(route_to_receiver(&arena, root, 7, 3), right);
}

// ── propagate_g_sums (test-only delta propagation) ──────────

#[test]
fn propagate_sums_upward() {
    let mut arena = Arena::new();
    let root = make_terminal(&mut arena, 0, 0);
    let left = make_terminal(&mut arena, 0, 1);
    let right = make_terminal(&mut arena, 4, 1);
    wire_children(&mut arena, root, Some(left), Some(right));

    // Propagate from left.
    propagate_g_sums(&mut arena, left, 10);
    assert_eq!(arena.get(left.index()).sum_value(), 10);
    assert_eq!(arena.get(root.index()).sum_value(), 10);
    assert_eq!(arena.get(right.index()).sum_value(), 0);

    // Propagate from right.
    propagate_g_sums(&mut arena, right, 5);
    assert_eq!(arena.get(right.index()).sum_value(), 5);
    assert_eq!(arena.get(root.index()).sum_value(), 15);
}

#[test]
fn propagate_sums_three_levels() {
    let mut arena = Arena::new();
    let root = make_terminal(&mut arena, 0, 0);
    let left = make_terminal(&mut arena, 0, 1);
    let right = make_terminal(&mut arena, 4, 1);
    let ll = make_terminal(&mut arena, 0, 2);
    let lr = make_terminal(&mut arena, 2, 2);
    wire_children(&mut arena, root, Some(left), Some(right));
    wire_children(&mut arena, left, Some(ll), Some(lr));

    propagate_g_sums(&mut arena, ll, 7);
    assert_eq!(arena.get(ll.index()).sum_value(), 7);
    assert_eq!(arena.get(left.index()).sum_value(), 7);
    assert_eq!(arena.get(root.index()).sum_value(), 7);
    assert_eq!(arena.get(lr.index()).sum_value(), 0);
    assert_eq!(arena.get(right.index()).sum_value(), 0);
}

// ── recompute_g_sums ────────────────────────────────────────

#[test]
fn recompute_single_node() {
    let mut arena = Arena::new();
    let root = make_terminal(&mut arena, 0, 0);
    arena.get_mut(root.index()).set_own_value(42);
    recompute_g_sums(&mut arena, root).unwrap();
    assert_eq!(arena.get(root.index()).sum_value(), 42);
}

#[test]
fn recompute_from_root() {
    // Recompute starting at the root itself (no parent walk).
    let mut arena = Arena::new();
    let root = make_terminal(&mut arena, 0, 0);
    let left = make_terminal(&mut arena, 0, 1);
    let right = make_terminal(&mut arena, 4, 1);
    wire_children(&mut arena, root, Some(left), Some(right));

    arena.get_mut(left.index()).set_own_value(10);
    arena.get_mut(left.index()).set_sum_center_for_test(10);
    arena.get_mut(right.index()).set_own_value(5);
    arena.get_mut(right.index()).set_sum_center_for_test(5);
    arena.get_mut(root.index()).set_own_value(1);

    recompute_g_sums(&mut arena, root).unwrap();
    // root.sum = own(1) + left.sum(10) + right.sum(5) = 16.
    assert_eq!(arena.get(root.index()).sum_value(), 16);
}

#[test]
fn recompute_with_two_children() {
    let mut arena = Arena::new();
    let root = make_terminal(&mut arena, 0, 0);
    let left = make_terminal(&mut arena, 0, 1);
    let right = make_terminal(&mut arena, 4, 1);
    wire_children(&mut arena, root, Some(left), Some(right));

    // Set child sums and parent own directly.
    arena.get_mut(left.index()).set_own_value(10);
    arena.get_mut(left.index()).set_sum_center_for_test(10);
    arena.get_mut(right.index()).set_own_value(5);
    arena.get_mut(right.index()).set_sum_center_for_test(5);
    arena.get_mut(root.index()).set_own_value(3);

    // Recompute from left — root.sum = root.own + left.sum + right.sum = 3+10+5.
    recompute_g_sums(&mut arena, left).unwrap();
    assert_eq!(arena.get(left.index()).sum_value(), 10); // leaf: sum = own
    assert_eq!(arena.get(root.index()).sum_value(), 18);
}

#[test]
fn recompute_semi_internal() {
    let mut arena = Arena::new();
    let root = make_terminal(&mut arena, 0, 0);
    let left = make_terminal(&mut arena, 0, 1);
    wire_children(&mut arena, root, Some(left), None);

    arena.get_mut(left.index()).set_own_value(7);
    arena.get_mut(left.index()).set_sum_center_for_test(7);
    arena.get_mut(root.index()).set_own_value(2);

    recompute_g_sums(&mut arena, left).unwrap();
    // root.sum = own(2) + left.sum(7) + right.sum(0) = 9.
    assert_eq!(arena.get(root.index()).sum_value(), 9);
}

// ── recompute_g_sums_subtree ────────────────────────────────

#[test]
fn subtree_recompute_single_node() {
    let mut arena = Arena::new();
    let root = make_terminal(&mut arena, 0, 0);
    arena.get_mut(root.index()).set_own_value(99);
    arena.get_mut(root.index()).set_sum_center_for_test(0); // stale

    recompute_g_sums_subtree(&mut arena, &[root]).unwrap();
    assert_eq!(arena.get(root.index()).sum_value(), 99);
}

#[test]
fn subtree_recompute_three_nodes() {
    // Pre-order: [root, left, right]. Reverse iteration = post-order.
    let mut arena = Arena::new();
    let root = make_terminal(&mut arena, 0, 0);
    let left = make_terminal(&mut arena, 0, 1);
    let right = make_terminal(&mut arena, 4, 1);
    wire_children(&mut arena, root, Some(left), Some(right));

    arena.get_mut(left.index()).set_own_value(10);
    arena.get_mut(right.index()).set_own_value(5);
    arena.get_mut(root.index()).set_own_value(3);
    // All sums deliberately wrong.
    arena.get_mut(left.index()).set_sum_center_for_test(0);
    arena.get_mut(right.index()).set_sum_center_for_test(0);
    arena.get_mut(root.index()).set_sum_center_for_test(0);

    recompute_g_sums_subtree(&mut arena, &[root, left, right]).unwrap();
    assert_eq!(arena.get(left.index()).sum_value(), 10);
    assert_eq!(arena.get(right.index()).sum_value(), 5);
    assert_eq!(arena.get(root.index()).sum_value(), 18); // 3 + 10 + 5
}

#[test]
fn subtree_recompute_three_levels() {
    // root [0,8) → left [0,4) → ll [0,2), lr [2,4)
    //             → right [4,8)
    let mut arena = Arena::new();
    let root = make_terminal(&mut arena, 0, 0);
    let left = make_terminal(&mut arena, 0, 1);
    let right = make_terminal(&mut arena, 4, 1);
    let ll = make_terminal(&mut arena, 0, 2);
    let lr = make_terminal(&mut arena, 2, 2);
    wire_children(&mut arena, root, Some(left), Some(right));
    wire_children(&mut arena, left, Some(ll), Some(lr));

    arena.get_mut(ll.index()).set_own_value(1);
    arena.get_mut(lr.index()).set_own_value(2);
    arena.get_mut(left.index()).set_own_value(3);
    arena.get_mut(right.index()).set_own_value(4);
    arena.get_mut(root.index()).set_own_value(5);

    // Pre-order traversal.
    let preorder = [root, left, ll, lr, right];
    recompute_g_sums_subtree(&mut arena, &preorder).unwrap();

    assert_eq!(arena.get(ll.index()).sum_value(), 1);
    assert_eq!(arena.get(lr.index()).sum_value(), 2);
    assert_eq!(arena.get(left.index()).sum_value(), 6); // 3 + 1 + 2
    assert_eq!(arena.get(right.index()).sum_value(), 4);
    assert_eq!(arena.get(root.index()).sum_value(), 15); // 5 + 6 + 4
}

#[test]
fn subtree_recompute_dirty_sums() {
    // Verify it fixes arbitrarily wrong sums (simulating post-decay).
    let mut arena = Arena::new();
    let root = make_terminal(&mut arena, 0, 0);
    let left = make_terminal(&mut arena, 0, 1);
    let right = make_terminal(&mut arena, 4, 1);
    wire_children(&mut arena, root, Some(left), Some(right));

    arena.get_mut(left.index()).set_own_value(10);
    arena.get_mut(left.index()).set_sum_center_for_test(999); // wildly wrong
    arena.get_mut(right.index()).set_own_value(5);
    arena.get_mut(right.index()).set_sum_center_for_test(888); // wildly wrong
    arena.get_mut(root.index()).set_own_value(1);
    arena.get_mut(root.index()).set_sum_center_for_test(777); // wildly wrong

    recompute_g_sums_subtree(&mut arena, &[root, left, right]).unwrap();
    assert_eq!(arena.get(left.index()).sum_value(), 10);
    assert_eq!(arena.get(right.index()).sum_value(), 5);
    assert_eq!(arena.get(root.index()).sum_value(), 16); // 1 + 10 + 5
}

// ── Stored geometric depth and derived boundaries ───────────

#[test]
fn stored_depth_derives_integer_bounds() {
    let root: GNode<u64, u64> = GNode {
        lo: 0,
        depth: 0,
        ..GNode::default()
    };
    let right: GNode<u64, u64> = GNode {
        lo: 128,
        depth: 1,
        ..GNode::default()
    };
    assert_eq!(root.end(8), crate::Endpoint::Value(256));
    assert_eq!(right.end(8), crate::Endpoint::Value(256));
    assert_eq!(right.midpoint(8), 192);
}

#[test]
fn stored_depth_derives_float_bounds() {
    let right: GNode<f64, u64> = GNode {
        lo: 8.0,
        depth: 1,
        ..GNode::default()
    };
    assert_eq!(right.end(4), crate::Endpoint::Value(16.0));
    assert_eq!(right.midpoint(4), 12.0);
    assert_eq!(<f64 as Coordinate>::midpoint(15.0, 4, 4), None);
}
