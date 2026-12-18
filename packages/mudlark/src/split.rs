// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Catalytic and bootstrap splits (§IDEA M-10).
//!
//! Splitting creates two G-children for a terminal G-node and
//! registers them as new V-entries. The parent's V-entry freezes
//! (children intercept all future observations). Catalytic splits
//! are violation-free under P2 and P3 (§IDEA M-10.4).

use std::sync::atomic::{AtomicU32, Ordering};

use crate::arena::Arena;
use crate::gnode::GNode;
use crate::graph::{GvGraph, MutationScope};
use crate::handle::{GSlotPointer, VSlotPointer};
use crate::rebalance::{self, Nd, try_contract_and_schedule};
use crate::traits::{Accumulator, Coordinate, Inspectable};
use crate::vnode::{DEPTH_STALE, PackedChildren, VKind, VNode};
use crate::vtree::{propagate_evictable_flags, v_depth_uncached};

#[cfg(test)]
fn note_catalytic_route(preprocessed: bool, receiver_moved: bool) {
    rebalance::note_queue_event("catalytic split");
    rebalance::note_queue_event(if preprocessed {
        "catalytic split with preprocessing"
    } else {
        "catalytic split without preprocessing"
    });
    if preprocessed {
        rebalance::note_queue_event(if receiver_moved {
            "catalytic split with preprocessing moved receiver"
        } else {
            "catalytic split with preprocessing isolated receiver"
        });
    }
}

/// Attempt to split a G-node, subject to guards and depth gates.
///
/// Implements §IDEA M-10.1. Checks:
/// 1. Terminal? (no G-children)
/// 2. Interval divisible? (midpoint > lo)
/// 3. Sum > θ?
/// 4. Entry exists?
/// 5. Bootstrap vs catalytic path
/// 6. Preprocessing: contract 3-node parent if needed
/// 7. Depth gate: `v_depth(entry) <= D_create`
/// 8. Admit both G children against the active creation ceiling.
///
/// # Panics
///
/// Panics if the entry's V-parent link is inconsistent (the parent
/// was confirmed to exist but is `None` after the bootstrap check).
#[cfg(test)]
pub fn attempt_split<C: Coordinate, V: Accumulator + Inspectable, const N: u32>(
    scope: &mut MutationScope<'_, C, V, N>,
    g_id: GSlotPointer,
) {
    try_attempt_split(scope, g_id).unwrap_or_else(|failure| failure.panic_legacy());
}

/// Attempt refinement while retaining ordinary allocation refusals.
pub fn try_attempt_split<C: Coordinate, V: Accumulator + Inspectable, const N: u32>(
    scope: &mut MutationScope<'_, C, V, N>,
    g_id: GSlotPointer,
) -> Result<(), crate::rebalance::RepairFailure> {
    let entry_id = {
        let graph = &**scope;
        let g = graph.gnodes.get(g_id.index());
        if g.left.is_some() || g.right.is_some() || g.depth == N {
            return Ok(());
        }
        if g.sum_value().partial_cmp(&graph.split_threshold) != Some(std::cmp::Ordering::Greater) {
            return Ok(());
        }
        let Some(entry_id) = g.entry else {
            return Ok(());
        };
        entry_id
    };

    // Bootstrap case: entry is V-root with no parent.
    if scope.vnodes.get(entry_id.index()).parent.is_none() {
        if !scope.creation_admission(false).permits_growth(&scope.gnodes, 2) {
            scope.trace_checked_budget("admission", "split_refused", None);
            scope.mutation_diagnostics.admission.split_refused();
            return Ok(());
        }
        scope.arm();
        let graph = &mut **scope;
        bootstrap_split(graph, g_id)?;
        #[cfg(test)]
        rebalance::assert_producer_queue_coverage(&graph.vnodes, &graph.violations);
        #[cfg(test)]
        crate::rebalance::note_queue_event("bootstrap split");
        return Ok(());
    }

    // Preprocessing: if V-parent is 3-node, contract first.
    let p_id = scope.vnodes.get(entry_id.index()).parent.unwrap();
    let should_contract =
        matches!(&scope.vnodes.get(p_id.index()).kind, VKind::Structural { children, .. } if children.len() == 3);
    // Contraction changes topology even if a later gate declines creation.
    if should_contract {
        scope.arm();
        let graph = &mut **scope;
        let _span = tracing::debug_span!(
            "split_preprocess",
            p = %Nd(&graph.vnodes, p_id),
        )
        .entered();
        try_contract_and_schedule(&mut graph.vnodes, p_id, &mut graph.violations)?;
        #[cfg(test)]
        rebalance::assert_producer_queue_coverage(&graph.vnodes, &graph.violations);
        #[cfg(test)]
        rebalance::note_queue_event("split preprocessing");
    }

    // Depth gate (checked against post-contraction position).
    // Re-read entry_id — the G-node's entry link is unchanged by contraction.
    let entry_id = scope.gnodes.get(g_id.index()).entry.unwrap();
    if v_depth_uncached(&scope.vnodes, entry_id) > scope.live_depth_create {
        scope.mutation_diagnostics.admission.split_policy_declined();
        #[cfg(test)]
        if should_contract {
            rebalance::assert_producer_queue_coverage(&scope.vnodes, &scope.violations);
            rebalance::note_queue_event("split depth decline after preprocessing");
        }
        return Ok(());
    }

    // Both child slots are one creation decision. A preprocessing contraction
    // has already committed and its queued consequences still need repair.
    if !scope.creation_admission(false).permits_growth(&scope.gnodes, 2) {
        scope.trace_checked_budget("admission", "split_refused", None);
        scope.mutation_diagnostics.admission.split_refused();
        #[cfg(test)]
        if should_contract {
            rebalance::assert_producer_queue_coverage(&scope.vnodes, &scope.violations);
            rebalance::note_queue_event("split admission decline after preprocessing");
        }
        return Ok(());
    }

    scope.arm();
    let graph = &mut **scope;
    catalytic_split(graph, g_id)?;
    #[cfg(test)]
    rebalance::assert_producer_queue_coverage(&graph.vnodes, &graph.violations);
    #[cfg(test)]
    note_catalytic_route(should_contract, scope.vnodes.get(entry_id.index()).parent != Some(p_id));
    Ok(())
}

/// Bootstrap split: first split when V-root is a lone entry.
///
/// Creates:
/// - 2 G-children `[lo, mid)` and `[mid, hi)`
/// - 2 V-entries (intensity 0, exposed)
/// - 1 child structural (2-node wrapping the entries)
/// - 1 root structural (2-node: old entry + child structural)
///
/// Flips old entry's `is_exposed` to false. Updates `v_root`.
///
/// See §IDEA M-10.3.
fn bootstrap_split<C: Coordinate, V: Accumulator + Inspectable, const N: u32>(
    graph: &mut GvGraph<C, V, N>,
    g_id: GSlotPointer,
) -> Result<(), crate::rebalance::RepairFailure> {
    let (lo, depth, entry_id) = {
        let g = graph.gnodes.get(g_id.index());
        (g.lo, g.depth, g.entry.expect("bootstrap_split: g must have an entry"))
    };
    let mid = C::midpoint(lo, depth, N).expect("split cell is not final");
    let _span = tracing::debug_span!("bootstrap_split", g_id = g_id.index(), ?lo, ?depth,).entered();

    // G-Tree: create children.
    let left_id = alloc_g_child(&mut graph.gnodes, lo, depth + 1, g_id)?;
    graph.note_g_creation();
    let right_id = alloc_g_child(&mut graph.gnodes, mid, depth + 1, g_id)?;
    graph.note_g_creation();
    graph.gnodes.get_mut(g_id.index()).left = Some(left_id);
    graph.gnodes.get_mut(g_id.index()).right = Some(right_id);

    // V-Tree: create entries for children.
    let le_id = alloc_v_entry(&mut graph.vnodes, &mut graph.gnodes, left_id)?;
    let re_id = alloc_v_entry(&mut graph.vnodes, &mut graph.gnodes, right_id)?;

    // V-Tree: child structural (2-node wrapping le, re).
    let cs_id = alloc_v_structural_2(&mut graph.vnodes, le_id, re_id)?;

    // V-Tree: root structural (2-node: old entry + child structural).
    let mut root_structural = VNode {
        intensity: graph.vnodes.get(entry_id.index()).intensity_pair().unpublished_copy(),
        parent: None,
        cached_depth: AtomicU32::new(0), // New V-root
        kind: VKind::Structural {
            children: PackedChildren::new_2_pairs(
                (entry_id, graph.vnodes.get(entry_id.index()).intensity_pair()),
                (cs_id, graph.vnodes.get(cs_id.index()).intensity_pair()),
            ),
            has_evictable: true,
        },
    };
    crate::vtree::initialize_structural_radius(&graph.vnodes, &mut root_structural);
    let root_s_id = VSlotPointer::from_index(graph.vnodes.try_alloc(root_structural)?.0);
    graph.vnodes.get_mut(entry_id.index()).parent = Some(root_s_id);
    graph.vnodes.get_mut(cs_id.index()).parent = Some(root_s_id);
    // Set depths for children: entry and cs at depth 1, le/re at depth 2
    graph.vnodes.get(entry_id.index()).cached_depth.store(1, Ordering::Relaxed);
    graph.vnodes.get(cs_id.index()).cached_depth.store(1, Ordering::Relaxed);
    graph.vnodes.get(le_id.index()).cached_depth.store(2, Ordering::Relaxed);
    graph.vnodes.get(re_id.index()).cached_depth.store(2, Ordering::Relaxed);

    // Flip old entry's flags: now internal (both children present).
    if let VKind::Entry {
        is_exposed,
        is_evictable,
        ..
    } = &mut graph.vnodes.get_mut(entry_id.index()).kind
    {
        *is_exposed = false;
        *is_evictable = false;
    }

    // Update graph state.
    graph.v_root = Some(root_s_id);
    graph
        .mutation_diagnostics
        .structural
        .record_split(&mut graph.mutation_diagnostics.admission);
    // +2 new terminals, −1 parent no longer terminal = net +1.
    graph.terminal_count += 1;

    // Plateau maintenance (no-op without `plateau` feature).
    graph.plateau_after_bootstrap_split(g_id, left_id);

    #[cfg(feature = "dynamic-contour-tracking")]
    if tracing::enabled!(tracing::Level::DEBUG) {
        crate::diagnostic::audit_plateau_consistency(graph, "POST-BOOTSTRAP-SPLIT", None);
    }
    rebalance::schedule_bootstrap_split(&graph.vnodes, root_s_id, &mut graph.violations);
    Ok(())
}

/// Catalytic split: general case.
///
/// **Precondition:** `g` is terminal, `g.entry` has a 2-node V-parent,
/// `v_depth(entry) <= D_create`.
///
/// Creates:
/// - 2 G-children
/// - 2 V-entries + 1 structural wrapping them
/// - Adds structural as 3rd child of V-parent (2→3-node)
///
/// Flips entry's `is_exposed` to false. Propagates evictable flags.
///
/// See §IDEA M-10.2.
#[allow(clippy::too_many_lines)] // Plateau maintenance adds ~50 lines.
fn catalytic_split<C: Coordinate, V: Accumulator + Inspectable, const N: u32>(
    graph: &mut GvGraph<C, V, N>,
    g_id: GSlotPointer,
) -> Result<(), crate::rebalance::RepairFailure> {
    let (lo, depth, entry_id) = {
        let g = graph.gnodes.get(g_id.index());
        (g.lo, g.depth, g.entry.expect("catalytic_split: g must have an entry"))
    };
    let mid = C::midpoint(lo, depth, N).expect("split cell is not final");
    let _span = tracing::debug_span!("catalytic_split", g_id = g_id.index(), ?lo, ?depth, ?mid,).entered();
    let p_id = graph
        .vnodes
        .get(entry_id.index())
        .parent
        .expect("catalytic_split: entry must have a parent");
    let VKind::Structural { children, .. } = &graph.vnodes.get(p_id.index()).kind else {
        unreachable!("catalytic split requires a structural parent")
    };
    let sibling = children
        .iter()
        .find(|(child, _)| *child != entry_id)
        .map(|(child, _)| child)
        .expect("catalytic parent has two children");

    // G-Tree: create children.
    let left_id = alloc_g_child(&mut graph.gnodes, lo, depth + 1, g_id)?;
    graph.note_g_creation();
    let right_id = alloc_g_child(&mut graph.gnodes, mid, depth + 1, g_id)?;
    graph.note_g_creation();
    graph.gnodes.get_mut(g_id.index()).left = Some(left_id);
    graph.gnodes.get_mut(g_id.index()).right = Some(right_id);

    // V-Tree: create entries for children.
    let le_id = alloc_v_entry(&mut graph.vnodes, &mut graph.gnodes, left_id)?;
    let re_id = alloc_v_entry(&mut graph.vnodes, &mut graph.gnodes, right_id)?;

    // Get parent's depth to compute s_depth
    let p_depth = graph.vnodes.get(p_id.index()).cached_depth.load(Ordering::Relaxed);
    let s_depth = if p_depth == DEPTH_STALE { DEPTH_STALE } else { p_depth + 1 };
    let child_depth = if s_depth == DEPTH_STALE { DEPTH_STALE } else { s_depth + 1 };

    // V-Tree: structural wrapping the entries.
    let mut s = VNode {
        intensity: crate::traits::consistency::Tracked::zero(),
        parent: Some(p_id),
        cached_depth: AtomicU32::new(s_depth),
        kind: VKind::Structural {
            children: PackedChildren::new_2_pairs(
                (le_id, graph.vnodes.get(le_id.index()).intensity_pair()),
                (re_id, graph.vnodes.get(re_id.index()).intensity_pair()),
            ),
            has_evictable: true,
        },
    };
    crate::vtree::initialize_structural_radius(&graph.vnodes, &mut s);
    let s_id = VSlotPointer::from_index(graph.vnodes.try_alloc(s)?.0);
    graph.vnodes.get_mut(le_id.index()).parent = Some(s_id);
    graph.vnodes.get_mut(re_id.index()).parent = Some(s_id);
    // Set child depths
    graph
        .vnodes
        .get(le_id.index())
        .cached_depth
        .store(child_depth, Ordering::Relaxed);
    graph
        .vnodes
        .get(re_id.index())
        .cached_depth
        .store(child_depth, Ordering::Relaxed);

    // Add s as third child of p (2-node → 3-node).
    let s_pair = graph.vnodes.get(s_id.index()).intensity_pair();
    let p = graph.vnodes.get_mut(p_id.index());
    if let VKind::Structural { children, .. } = &mut p.kind {
        children.add_child_pair(s_id, s_pair);
    }
    crate::vtree::refold_to_root(&mut graph.vnodes, p_id);

    // Flip entry's flags: now internal (both children present).
    if let VKind::Entry {
        is_exposed,
        is_evictable,
        ..
    } = &mut graph.vnodes.get_mut(entry_id.index()).kind
    {
        *is_exposed = false;
        *is_evictable = false;
    }

    // Propagate evictable flags upward from p.
    propagate_evictable_flags(&mut graph.vnodes, p_id);

    // Update node count.
    graph
        .mutation_diagnostics
        .structural
        .record_split(&mut graph.mutation_diagnostics.admission);
    // +2 new terminals, −1 parent no longer terminal = net +1.
    graph.terminal_count += 1;

    // Plateau maintenance (no-op without `plateau` feature).
    graph.plateau_after_catalytic_split(g_id, left_id);

    #[cfg(feature = "dynamic-contour-tracking")]
    if tracing::enabled!(tracing::Level::DEBUG) {
        crate::diagnostic::audit_plateau_consistency(graph, "POST-CATALYTIC-SPLIT", None);
    }
    rebalance::schedule_catalytic_split(&graph.vnodes, p_id, sibling, s_id, &mut graph.violations);
    Ok(())
}

// ── Allocation helpers ──────────────────────────────────────────────

/// Allocate a terminal G-child covering `[lo, hi)` under `parent`.
fn alloc_g_child<C: Coordinate, V: Accumulator>(
    gnodes: &mut Arena<GNode<C, V>>,
    lo: C,
    depth: u32,
    parent: GSlotPointer,
) -> Result<GSlotPointer, crate::rebalance::RepairFailure> {
    let g = GNode {
        lo,
        depth,
        sum: crate::traits::consistency::Tracked::zero(),
        own: crate::gnode::OwnSlot::zero(),
        left: None,
        right: None,
        parent: Some(parent),
        entry: None,
    };
    Ok(GSlotPointer::from_index(gnodes.try_alloc(g)?.0))
}

/// Allocate a zero-intensity V-entry for `gnode` and link the G-node to it.
fn alloc_v_entry<C: Coordinate, V: Accumulator>(
    vnodes: &mut Arena<VNode<V>>,
    gnodes: &mut Arena<GNode<C, V>>,
    gnode: GSlotPointer,
) -> Result<VSlotPointer, crate::rebalance::RepairFailure> {
    let e = VNode {
        intensity: crate::traits::consistency::Tracked::zero(),
        parent: None,
        cached_depth: AtomicU32::new(DEPTH_STALE), // Caller sets depth
        kind: VKind::Entry {
            gnode,
            is_exposed: true,
            is_evictable: true,
        },
    };
    let e_id = VSlotPointer::from_index(vnodes.try_alloc(e)?.0);
    gnodes.get_mut(gnode.index()).entry = Some(e_id);
    Ok(e_id)
}

/// Allocate a structural 2-node wrapping two V-children and parent them.
fn alloc_v_structural_2<V: Accumulator>(
    vnodes: &mut Arena<VNode<V>>,
    a: VSlotPointer,
    b: VSlotPointer,
) -> Result<VSlotPointer, crate::rebalance::RepairFailure> {
    let mut s = VNode {
        intensity: crate::traits::consistency::Tracked::zero(),
        parent: None,
        cached_depth: AtomicU32::new(DEPTH_STALE), // Caller sets depth
        kind: VKind::Structural {
            children: PackedChildren::new_2_pairs(
                (a, vnodes.get(a.index()).intensity_pair()),
                (b, vnodes.get(b.index()).intensity_pair()),
            ),
            has_evictable: true, // new entries are always exposed (terminal → evictable)
        },
    };
    crate::vtree::initialize_structural_radius(vnodes, &mut s);
    let s_id = VSlotPointer::from_index(vnodes.try_alloc(s)?.0);
    vnodes.get_mut(a.index()).parent = Some(s_id);
    vnodes.get_mut(b.index()).parent = Some(s_id);
    Ok(s_id)
}

#[cfg(test)]
mod tests {}
