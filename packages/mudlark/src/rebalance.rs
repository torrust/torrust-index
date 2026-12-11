// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! V-Tree rebalancing: violation detection, contraction, and promotion.
//!
//! Implements §IDEA M-11.  The max-uncle constraint (V-I3) may be
//! violated when an entry's intensity grows past its max uncle.
//! The rebalance loop finds and resolves all violations via
//! contraction (3-node → 2-node) and promotion (standard or skip).
//!
//! # Violation sources (§IDEA M-11.12)
//!
//! 1. The observed entry (intensity exceeded uncle).
//! 2. Structural ancestors (propagated sum exceeds uncle).
//! 3. Contraction side-effects (§IDEA M-11.11.1).
//! 4. Promotion side-effects (§IDEA M-11.11.1).
//! 5. Split preprocessing (§IDEA M-10.1).
//! 6. V-Tree leaf removal (§IDEA M-9.2): intensity decrease propagates to
//!    all ancestors via `propagate_v_sums_from`, weakening uncle
//!    coverage at every level. Ancestor walk required (§IDEA M-11.11.3).
//! 7. 2-node collapse: promoted node's children (§IDEA M-11.11.3).
//! 8. 3→2 transition: remaining siblings' children (§IDEA M-11.11.3).
//! 9. 2-node collapse: cousins' children (§IDEA M-11.11.3).
//! 10. g-contraction + promotion: intermediate-level grandchildren (§IDEA M-11.12).
//!
//! # Testing Violation Sources
//!
//! Each violation source has a dedicated inline function. For testing,
//! use [`ViolationSources`] to selectively enable/disable sources and
//! prove each source catches violations that others miss.
//!
//! # Tracing
//!
//! Operations emit structured [`tracing`] spans and events:
//!
//! | Level   | What                                                  |
//! |---------|-------------------------------------------------------|
//! | `DEBUG` | Tree operations (contract, promote, resolve)          |
//! | `TRACE` | Guard skips, violation-queue bookkeeping              |
//! | `WARN`  | Unexpected tree states (defensive checks)             |
//! | `ERROR` | Repair ceiling and residual failure diagnostics       |
//!
//! See ADR-M-003 for the eager violation tracking strategy.

use std::collections::HashSet;
use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::arena::Arena;
use crate::gnode::GNode;
use crate::handle::{GSlotPointer, VSlotPointer};
use crate::traits::consistency::policy_permit;
use crate::traits::consistency::private::SealedPolicy;
use crate::traits::{Accumulator, Coordinate, Inspectable, ValueDomain, exact_addition_declared};
use crate::vnode::{DEPTH_STALE, PackedChildren, VKind, VNode};
use crate::vtree::{
    invalidate_depth_subtree, propagate_evictable_flags, recompute_structural_intensity, refold_to_root, replace_child_in_parent,
    update_parent_cached_intensity, v_depth,
};

#[cfg(test)]
thread_local! {
    static LAST_REPAIR_SCAN_VISITS: std::cell::RefCell<Vec<VSlotPointer>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
pub fn take_repair_scan_visits() -> Vec<VSlotPointer> {
    LAST_REPAIR_SCAN_VISITS.with(|visits| std::mem::take(&mut *visits.borrow_mut()))
}

// ── Violation Source Configuration ──────────────────────────────────
//
// Each violation source can be enabled/disabled for testing purposes.
// This allows unit tests to prove that each source is necessary by
// showing violations are not caught with the source disabled.

/// Configuration for which violation sources are enabled.
///
/// Used primarily for testing to prove each source catches violations
/// that other sources miss. In production, all sources are enabled.
#[derive(Debug, Clone, Copy)]
#[allow(clippy::struct_excessive_bools)]
pub struct ViolationSources {
    /// Source 3: Contraction side-effects at grandchildren (§IDEA M-11.11.1).
    pub source_3_contraction_grandchildren: bool,
    /// Source 4: Promotion side-effects at children (§IDEA M-11.11.1).
    pub source_4_promotion_children: bool,
    /// Source 6: Leaf-removal ancestor walk (§IDEA M-11.11.3).
    pub source_6_leaf_removal_ancestors: bool,
    /// Source 7: Collapse — promoted node's children (§IDEA M-11.11.3).
    pub source_7_collapse_children: bool,
    /// Source 8: 3→2 transition — remaining siblings' children (§IDEA M-11.11.3).
    pub source_8_three_to_two_siblings: bool,
    /// Source 9: Collapse — cousins' children (§IDEA M-11.11.3).
    pub source_9_collapse_cousins: bool,
    /// Source 10: g-contraction + promotion — merged node's grandchildren (§IDEA M-11.12).
    pub source_10_g_contraction_promotion: bool,
}

impl Default for ViolationSources {
    /// All sources enabled by default (production behavior).
    fn default() -> Self {
        Self::all_enabled()
    }
}

impl ViolationSources {
    /// All violation sources enabled (production default).
    #[inline]
    #[must_use]
    pub const fn all_enabled() -> Self {
        Self {
            source_3_contraction_grandchildren: true,
            source_4_promotion_children: true,
            source_6_leaf_removal_ancestors: true,
            source_7_collapse_children: true,
            source_8_three_to_two_siblings: true,
            source_9_collapse_cousins: true,
            source_10_g_contraction_promotion: true,
        }
    }
}

// ── Tracing display helpers ─────────────────────────────────────────
//
// Zero-allocation `Display` wrappers for `%field` in tracing macros.
// They borrow the arena and format on demand — no heap allocation
// unless a subscriber actually captures the formatted output.

/// Compact node label: `v5(S2,42)` or `v3(E,18)` or `v9(DEAD)`.
pub struct Nd<'a, V: Accumulator>(pub &'a Arena<VNode<V>>, pub VSlotPointer);

impl<V: Accumulator> fmt::Display for Nd<'_, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let idx = self.1.index();
        if !self.0.is_occupied(idx) {
            return write!(f, "v{idx}(DEAD)");
        }
        let n = self.0.get(idx);
        match &n.kind {
            VKind::Entry { .. } => write!(f, "v{idx}(E,{:?})", n.intensity_value()),
            VKind::Structural { children, .. } => {
                write!(f, "v{idx}(S{},{:?})", children.len(), n.intensity_value())
            }
        }
    }
}

/// Bracketed children list: `[v1(18), v2(15)]` or `∅` for entries.
struct Ch<'a, V: Accumulator>(&'a Arena<VNode<V>>, VSlotPointer);

impl<V: Accumulator> fmt::Display for Ch<'_, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0.get(self.1.index()).kind {
            VKind::Entry { .. } => f.write_str("∅"),
            VKind::Structural { children, .. } => {
                f.write_str("[")?;
                for i in 0..children.len() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    let (id, int) = children.get(i);
                    write!(f, "v{}({:?})", id.index(), int)?;
                }
                f.write_str("]")
            }
        }
    }
}

/// Full violation context: ancestry chain with uncle info.
///
/// Example output:
/// `v3(E,18) ← v5(S2,21) [v3(18), v4(3)] ← v7(S2,42) [v5(21), v6(21)]  uncle_max=21`
pub struct Ctx<'a, V: Accumulator>(pub &'a Arena<VNode<V>>, pub VSlotPointer);

impl<V: Accumulator> fmt::Display for Ctx<'_, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (vnodes, c) = (self.0, self.1);
        write!(f, "{}", Nd(vnodes, c))?;
        let Some(p) = vnodes.get(c.index()).parent else {
            return f.write_str(" (root)");
        };
        write!(f, " ← {} {}", Nd(vnodes, p), Ch(vnodes, p))?;
        if let Some(g) = vnodes.get(p.index()).parent {
            write!(f, " ← {} {}", Nd(vnodes, g), Ch(vnodes, g))?;
        }
        if let Some(u) = max_uncle_intensity(vnodes, c) {
            write!(f, "  uncle_max={u:?}")?;
        }
        Ok(())
    }
}

// ── Violation detection (§IDEA M-11.2) ──────────────────────────────

/// Returns the maximum uncle intensity for node `c`, or `None` if `c`
/// has no grandparent (depth < 2 → no uncle relationship).
///
/// An uncle of `c` is a sibling of `c`'s parent `p` under
/// grandparent `g`.
#[must_use]
pub fn max_uncle_intensity<V: Accumulator>(vnodes: &Arena<VNode<V>>, c: VSlotPointer) -> Option<V> {
    let parent = vnodes.get(c.index()).parent?;
    let grandparent = vnodes.get(parent.index()).parent?;

    let g = vnodes.get(grandparent.index());
    if let VKind::Structural { children, .. } = &g.kind {
        let mut max_int = None;
        for i in 0..children.len() {
            let (id, intensity) = children.get(i);
            if id != parent {
                max_int = Some(max_int.map_or(intensity, |cur| if intensity > cur { intensity } else { cur }));
            }
        }
        max_int
    } else {
        None
    }
}

fn finite_reference_regime<V: Accumulator>() -> bool {
    <V::Consistency as SealedPolicy<V>>::needs_restoration_scan(policy_permit()) && V::DOMAIN == ValueDomain::NonNegative
}

fn all_entries_finite<V: Accumulator>(vnodes: &Arena<VNode<V>>) -> bool {
    vnodes.iter_occupied().all(|(_, node)| {
        !matches!(node.kind, VKind::Entry { .. }) || crate::traits::consistency::exact_leaf(node.intensity_value()).is_some()
    })
}

fn finite_drain<V: Accumulator>(vnodes: &Arena<VNode<V>>, finite_hint: Option<bool>) -> bool {
    if !finite_reference_regime::<V>() {
        return false;
    }
    #[cfg(debug_assertions)]
    if finite_hint == Some(true) {
        debug_assert!(
            all_entries_finite(vnodes),
            "maintained entry finiteness differs from the V tree"
        );
    }
    finite_hint.unwrap_or_else(|| all_entries_finite(vnodes))
}

fn compare_keys<V: Accumulator>(vnodes: &Arena<VNode<V>>, left: VSlotPointer, right: VSlotPointer) -> Option<std::cmp::Ordering> {
    if finite_reference_regime::<V>() {
        let left_node = vnodes.get(left.index());
        let right_node = vnodes.get(right.index());
        let (left_value, left_radius) = left_node.intensity_pair().parts();
        let (right_value, right_radius) = right_node.intensity_pair().parts();
        if let Some(order) = crate::traits::consistency::compare_radius(left_value, left_radius, right_value, right_radius) {
            return Some(order);
        }
        match crate::exact_reference::compare_subtrees(vnodes, left, right) {
            Ok(Some(order)) => return Some(order),
            Ok(None) => {}
            Err(()) => panic!("represented-leaf comparison failed"),
        }
    }
    vnodes
        .get(left.index())
        .intensity_value()
        .partial_cmp(&vnodes.get(right.index()).intensity_value())
}

fn heaviest_child_index<V: Accumulator>(vnodes: &Arena<VNode<V>>, children: &PackedChildren<V>) -> usize {
    if !finite_reference_regime::<V>() {
        return children.heaviest_child_index();
    }
    let mut heaviest = 0;
    for i in 1..children.len() {
        if compare_keys(vnodes, children.get(i).0, children.get(heaviest).0) == Some(std::cmp::Ordering::Greater) {
            heaviest = i;
        }
    }
    heaviest
}

/// Whether node `c` violates the max-uncle constraint (V-I3).
///
/// A node is violated when `c.int > max { u.int : u ∈ uncles(c) }`.
/// Returns false if `c` has no grandparent (no uncle relationship).
#[must_use]
pub fn is_violated<V: Accumulator>(vnodes: &Arena<VNode<V>>, c: VSlotPointer) -> bool {
    if !finite_reference_regime::<V>() {
        let c_int = vnodes.get(c.index()).intensity_value();
        return max_uncle_intensity(vnodes, c).is_some_and(|max_uncle| c_int > max_uncle);
    }
    let Some(parent) = vnodes.get(c.index()).parent else {
        return false;
    };
    let Some(grandparent) = vnodes.get(parent.index()).parent else {
        return false;
    };
    let VKind::Structural { children, .. } = &vnodes.get(grandparent.index()).kind else {
        return false;
    };
    let mut has_uncle = false;
    for i in 0..children.len() {
        let uncle = children.get(i).0;
        if uncle != parent {
            has_uncle = true;
            if compare_keys(vnodes, c, uncle) != Some(std::cmp::Ordering::Greater) {
                return false;
            }
        }
    }
    has_uncle
}

/// Inspect governance independently of cached numerical certificates.
pub fn check_key_violation<V: Accumulator>(vnodes: &Arena<VNode<V>>, c: VSlotPointer) -> Result<bool, ()> {
    let Some(parent) = vnodes.get(c.index()).parent else {
        return Ok(false);
    };
    let Some(grandparent) = vnodes.get(parent.index()).parent else {
        return Ok(false);
    };
    let VKind::Structural { children, .. } = &vnodes.get(grandparent.index()).kind else {
        return Err(());
    };
    let mut has_uncle = false;
    for (uncle, _) in children.iter() {
        if uncle == parent {
            continue;
        }
        has_uncle = true;
        let order = if finite_reference_regime::<V>() {
            crate::exact_reference::compare_subtrees(vnodes, c, uncle)?.or_else(|| {
                vnodes
                    .get(c.index())
                    .intensity_value()
                    .partial_cmp(&vnodes.get(uncle.index()).intensity_value())
            })
        } else {
            vnodes
                .get(c.index())
                .intensity_value()
                .partial_cmp(&vnodes.get(uncle.index()).intensity_value())
        };
        if order != Some(std::cmp::Ordering::Greater) {
            return Ok(false);
        }
    }
    Ok(has_uncle)
}

/// A producer may skip a candidate only after one uncle certifies satisfaction.
pub fn may_need_repair<V: Accumulator>(vnodes: &Arena<VNode<V>>, c: VSlotPointer) -> bool {
    if !finite_reference_regime::<V>() {
        return is_violated(vnodes, c);
    }
    let Some(parent) = vnodes.get(c.index()).parent else {
        return false;
    };
    let Some(grandparent) = vnodes.get(parent.index()).parent else {
        return false;
    };
    let VKind::Structural { children, .. } = &vnodes.get(grandparent.index()).kind else {
        return false;
    };
    let node = vnodes.get(c.index());
    let mut has_uncle = false;
    for (uncle, _) in children.iter() {
        if uncle == parent {
            continue;
        }
        has_uncle = true;
        let other = vnodes.get(uncle.index());
        let (node_value, node_radius) = node.intensity_pair().parts();
        let (other_value, other_radius) = other.intensity_pair().parts();
        if matches!(
            crate::traits::consistency::compare_radius(node_value, node_radius, other_value, other_radius),
            Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
        ) {
            return false;
        }
    }
    has_uncle
}

/// Queue a changed entry and each enclosing node that may violate its uncle rule.
pub fn push_changed_path_violations<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    entry: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
) {
    let mut cursor = Some(entry);
    while let Some(id) = cursor {
        if may_need_repair(vnodes, id) {
            tracing::debug!(violated = %Nd(vnodes, id), entry = entry.index(), "enqueuing violated ancestor");
            violations.push(id);
        }
        cursor = vnodes.get(id.index()).parent;
    }
}

// ── Contraction (§IDEA M-11.3) ──────────────────────────────────────

/// Contract a 3-node parent `p` into a 2-node by isolating the
/// heaviest child and merging the other two under a new structural
/// node.
///
/// Returns the ID of the newly created merged structural node.
///
/// See §IDEA M-11.3.
///
/// # Panics
///
/// Panics if `p` is not a structural 3-node.
#[cfg(test)]
pub fn contract<V: Accumulator>(vnodes: &mut Arena<VNode<V>>, p: VSlotPointer) -> VSlotPointer {
    try_contract(vnodes, p).unwrap_or_else(|failure| failure.panic_legacy())
}

/// Contract a structural node while retaining an allocation refusal.
pub fn try_contract<V: Accumulator>(vnodes: &mut Arena<VNode<V>>, p: VSlotPointer) -> Result<VSlotPointer, RepairFailure> {
    let _span = tracing::debug_span!(
        "contract",
        p = %Nd(vnodes, p),
        children = %Ch(vnodes, p),
    )
    .entered();

    // Read the 3-node's children.
    let (heaviest_idx, children_data) = {
        let node = vnodes.get(p.index());
        let children = match &node.kind {
            VKind::Structural { children, .. } => children,
            VKind::Entry { .. } => panic!("contract: p must be structural"),
        };
        assert!(children.len() == 3, "contract: p must be a 3-node");
        let h = heaviest_child_index(vnodes, children);
        let data: [(VSlotPointer, V); 3] = [children.get(0), children.get(1), children.get(2)];
        (h, data)
    };

    // Identify isolate vs merge pair.
    let isolate = children_data[heaviest_idx];
    let mut merge = Vec::with_capacity(2);
    for (i, &child) in children_data.iter().enumerate() {
        if i != heaviest_idx {
            merge.push(child);
        }
    }
    let (a_id, _) = merge[0];
    let (b_id, _) = merge[1];

    // Compute has_evictable for the merged node.
    let a_terminal = node_has_evictable(vnodes, a_id);
    let b_terminal = node_has_evictable(vnodes, b_id);

    // Compute merged node depth (same as p's children, i.e. p_depth + 1)
    let p_depth = vnodes.get(p.index()).cached_depth.load(Ordering::Relaxed);
    let m_depth = if p_depth == DEPTH_STALE { DEPTH_STALE } else { p_depth + 1 };

    // Create the merged structural node.
    let mut merged = VNode {
        intensity: crate::traits::consistency::Tracked::zero(),
        parent: Some(p),
        cached_depth: AtomicU32::new(m_depth),
        kind: VKind::Structural {
            children: PackedChildren::new_2_pairs(
                (a_id, vnodes.get(a_id.index()).intensity_pair()),
                (b_id, vnodes.get(b_id.index()).intensity_pair()),
            ),
            has_evictable: a_terminal || b_terminal,
        },
    };
    crate::vtree::initialize_structural_radius(vnodes, &mut merged);
    let m_id = VSlotPointer::from_index(vnodes.try_alloc(merged)?.0);

    // Re-parent a and b.
    vnodes.get_mut(a_id.index()).parent = Some(m_id);
    vnodes.get_mut(b_id.index()).parent = Some(m_id);

    // Invalidate depth cache for a and b subtrees (they moved down one level)
    invalidate_depth_subtree(vnodes, a_id);
    invalidate_depth_subtree(vnodes, b_id);

    // Rewrite p as a 2-node: [isolate, merged].
    let iso_terminal = node_has_evictable(vnodes, isolate.0);
    let m_terminal = a_terminal || b_terminal;
    let isolate_pair = vnodes.get(isolate.0.index()).intensity_pair();
    let merged_pair = vnodes.get(m_id.index()).intensity_pair();

    let p_node = vnodes.get_mut(p.index());
    if let VKind::Structural { children, has_evictable } = &mut p_node.kind {
        *children = PackedChildren::new_2_pairs((isolate.0, isolate_pair), (m_id, merged_pair));
        *has_evictable = iso_terminal || m_terminal;
    }

    // Propagate terminal flags upward from p.
    propagate_evictable_flags(vnodes, p);
    refold_to_root(vnodes, p);

    tracing::debug!(
        merged = %Nd(vnodes, m_id),
        result = %Ch(vnodes, p),
        "complete",
    );
    Ok(m_id)
}

// ── Standard Promote (§IDEA M-11.4) ─────────────────────────────────

/// Standard promotion: explode a 2-child structural node `c` into
/// its parent `p`, turning `p` into a 3-node.
///
/// **Precondition:** `c` is structural with 2 children. `p` is a
/// 2-node. `c` is a child of `p`.
///
/// See §IDEA M-11.4.
///
/// # Panics
///
/// Panics if `c` is not a structural 2-node, or if `c` has no parent.
#[cfg(test)]
pub fn standard_promote<V: Accumulator>(vnodes: &mut Arena<VNode<V>>, c: VSlotPointer) {
    try_standard_promote(vnodes, c).unwrap_or_else(|failure| failure.panic_legacy());
}

/// Promote a structural node while retaining a deallocation refusal.
pub fn try_standard_promote<V: Accumulator>(vnodes: &mut Arena<VNode<V>>, c: VSlotPointer) -> Result<(), RepairFailure> {
    let p = vnodes.get(c.index()).parent.expect("standard_promote: c must have a parent");
    let _span = tracing::debug_span!(
        "standard_promote",
        c = %Nd(vnodes, c),
        children = %Ch(vnodes, c),
    )
    .entered();

    // Read c's two children.
    let (c1_id, _, c2_id, _) = {
        let node = vnodes.get(c.index());
        match &node.kind {
            VKind::Structural { children, .. } => {
                assert!(children.len() == 2, "standard_promote: c must be a 2-node");
                let (id1, int1) = children.get(0);
                let (id2, int2) = children.get(1);
                (id1, int1, id2, int2)
            }
            VKind::Entry { .. } => panic!("standard_promote: c must be structural"),
        }
    };

    // Find the sibling of c in p.
    let sibling_id = {
        let p_node = vnodes.get(p.index());
        match &p_node.kind {
            VKind::Structural { children, .. } => {
                let mut sib = None;
                for i in 0..children.len() {
                    let (id, _) = children.get(i);
                    if id != c {
                        sib = Some(children.get(i));
                        break;
                    }
                }
                sib.expect("standard_promote: sibling not found")
            }
            VKind::Entry { .. } => panic!("standard_promote: parent must be structural"),
        }
    };

    // Rewrite p as a 3-node: [c1, c2, sibling].
    let sib_terminal = node_has_evictable(vnodes, sibling_id.0);
    let c1_terminal = node_has_evictable(vnodes, c1_id);
    let c2_terminal = node_has_evictable(vnodes, c2_id);
    let c1_pair = vnodes.get(c1_id.index()).intensity_pair();
    let c2_pair = vnodes.get(c2_id.index()).intensity_pair();
    let sibling_pair = vnodes.get(sibling_id.0.index()).intensity_pair();

    let p_node = vnodes.get_mut(p.index());
    if let VKind::Structural { children, has_evictable } = &mut p_node.kind {
        *children = PackedChildren::new_3_pairs((c1_id, c1_pair), (c2_id, c2_pair), (sibling_id.0, sibling_pair));
        *has_evictable = c1_terminal || c2_terminal || sib_terminal;
    }

    // Re-parent c1, c2 to p.
    vnodes.get_mut(c1_id.index()).parent = Some(p);
    vnodes.get_mut(c2_id.index()).parent = Some(p);

    // Invalidate depth cache for c1 and c2 subtrees (they moved up one level)
    invalidate_depth_subtree(vnodes, c1_id);
    invalidate_depth_subtree(vnodes, c2_id);

    // Destroy c.
    vnodes.try_dealloc(c.index())?;

    // Propagate terminal flags upward from p.
    propagate_evictable_flags(vnodes, p);
    refold_to_root(vnodes, p);

    tracing::debug!(result = %Ch(vnodes, p), "c destroyed, p is 3-node");
    Ok(())
}

// ── Skip Promote (§IDEA M-11.5) ─────────────────────────────────────

/// Skip promotion: elevate node `c` by destroying its parent `p`
/// and installing `c` and its sibling as direct children of
/// grandparent `g`. `g` becomes a 3-node.
///
/// **Precondition:** `c` is an entry or a 3-child structural.
/// `p` is a 2-node. `g` is a 2-node.
///
/// See §IDEA M-11.5.
///
/// # Panics
///
/// Panics if `c` has no parent, or if `p` has no parent (grandparent).
#[cfg(test)]
pub fn skip_promote<V: Accumulator>(vnodes: &mut Arena<VNode<V>>, c: VSlotPointer) -> Option<VSlotPointer> {
    try_skip_promote(vnodes, c).unwrap_or_else(|failure| failure.panic_legacy())
}

/// Skip a structural level while retaining a deallocation refusal.
pub fn try_skip_promote<V: Accumulator>(
    vnodes: &mut Arena<VNode<V>>,
    c: VSlotPointer,
) -> Result<Option<VSlotPointer>, RepairFailure> {
    let p = vnodes.get(c.index()).parent.expect("skip_promote: c must have a parent");
    let g = vnodes.get(p.index()).parent.expect("skip_promote: p must have a grandparent");
    let _span = tracing::debug_span!(
        "skip_promote",
        c = %Nd(vnodes, c),
        p = p.index(),
        g = g.index(),
    )
    .entered();

    // Find the sibling of c under p.
    let (s_id, _) = {
        let p_node = vnodes.get(p.index());
        match &p_node.kind {
            VKind::Structural { children, .. } => {
                let mut sib = None;
                for i in 0..children.len() {
                    let (id, int) = children.get(i);
                    if id != c {
                        sib = Some((id, int));
                        break;
                    }
                }
                sib.expect("skip_promote: sibling not found")
            }
            VKind::Entry { .. } => panic!("skip_promote: parent must be structural"),
        }
    };

    // Replace p with c and s in g's children (g becomes 3-node).
    // First find the uncle (sibling of p in g).
    let (u_id, _) = {
        let g_node = vnodes.get(g.index());
        match &g_node.kind {
            VKind::Structural { children, .. } => {
                let mut uncle = None;
                for i in 0..children.len() {
                    let (id, int) = children.get(i);
                    if id != p {
                        uncle = Some((id, int));
                        break;
                    }
                }
                uncle.expect("skip_promote: uncle not found")
            }
            VKind::Entry { .. } => panic!("skip_promote: grandparent must be structural"),
        }
    };

    // Compute terminal flags.
    let c_terminal = node_has_evictable(vnodes, c);
    let s_terminal = node_has_evictable(vnodes, s_id);
    let u_terminal = node_has_evictable(vnodes, u_id);
    let c_pair = vnodes.get(c.index()).intensity_pair();
    let s_pair = vnodes.get(s_id.index()).intensity_pair();
    let u_pair = vnodes.get(u_id.index()).intensity_pair();

    // Rewrite g as a 3-node: [c, s, u].
    let g_node = vnodes.get_mut(g.index());
    if let VKind::Structural { children, has_evictable } = &mut g_node.kind {
        *children = PackedChildren::new_3_pairs((c, c_pair), (s_id, s_pair), (u_id, u_pair));
        *has_evictable = c_terminal || s_terminal || u_terminal;
    }

    // Re-parent c and s to g.
    vnodes.get_mut(c.index()).parent = Some(g);
    vnodes.get_mut(s_id.index()).parent = Some(g);

    // Invalidate depth cache for c and s subtrees (they moved up one level)
    invalidate_depth_subtree(vnodes, c);
    invalidate_depth_subtree(vnodes, s_id);

    // Destroy p.
    vnodes.try_dealloc(p.index())?;

    // Propagate terminal flags upward from g.
    propagate_evictable_flags(vnodes, g);
    refold_to_root(vnodes, g);

    tracing::debug!(result = %Ch(vnodes, g), "p destroyed, g is 3-node");

    // p can't be root (it has a parent g).  No root change.
    Ok(None)
}

// ── Sibling helper ──────────────────────────────────────────────────

/// Return the sibling of `child` under 2-node `parent`, plus its
/// cached intensity.
///
/// # Panics
///
/// Panics if `parent` is not structural, or if `child` is not found.
fn sibling_of<V: Accumulator>(vnodes: &Arena<VNode<V>>, parent: VSlotPointer, child: VSlotPointer) -> (VSlotPointer, V) {
    let p_node = vnodes.get(parent.index());
    match &p_node.kind {
        VKind::Structural { children, .. } => {
            for i in 0..children.len() {
                let (id, int) = children.get(i);
                if id != child {
                    return (id, int);
                }
            }
            panic!("sibling_of: child not found in parent");
        }
        VKind::Entry { .. } => panic!("sibling_of: parent must be structural"),
    }
}

// ── Legacy Promote (§IDEA M-11.6) ──────────────────────────────────

/// Legacy promotion: elevate entry `c` to grandparent level and
/// bequeath `c`'s vacated seat to a new zero-intensity entry
/// for the missing G-child.
///
/// **Precondition:** `c` is a V-entry backing a semi-internal G-node.
/// `p` is a 2-node. `g` is a 2-node.
///
/// Returns the new child so the caller can finish restoration diagnostics
/// and plateau placement.
///
/// See §IDEA M-11.6.
///
/// # Panics
///
/// Panics if `c` is not an entry, if its G-node is not semi-internal,
/// or if `c` has no parent or grandparent.
#[cfg(test)]
pub fn legacy_promote<C: Coordinate, V: Accumulator>(
    vnodes: &mut Arena<VNode<V>>,
    gnodes: &mut Arena<GNode<C, V>>,
    c: VSlotPointer,
    n: u32,
) -> GSlotPointer {
    try_legacy_promote(vnodes, gnodes, c, n).unwrap_or_else(|failure| failure.panic_legacy())
}

/// Restore the uncovered child while retaining capacity refusal.
#[cfg(test)]
pub fn try_legacy_promote<C: Coordinate, V: Accumulator>(
    vnodes: &mut Arena<VNode<V>>,
    gnodes: &mut Arena<GNode<C, V>>,
    c: VSlotPointer,
    n: u32,
) -> Result<GSlotPointer, RepairFailure> {
    try_legacy_promote_with_count(vnodes, gnodes, c, n, None)
}

/// Create the missing child and credit a supplied population at allocation.
///
/// # Panics
///
/// Panics if the candidate is not an entry of a semi-internal G-node, lacks
/// the required ancestors, or has inconsistent structural links.
fn try_legacy_promote_with_count<C: Coordinate, V: Accumulator>(
    vnodes: &mut Arena<VNode<V>>,
    gnodes: &mut Arena<GNode<C, V>>,
    c: VSlotPointer,
    n: u32,
    node_count: Option<&mut u32>,
) -> Result<GSlotPointer, RepairFailure> {
    let p = vnodes.get(c.index()).parent.expect("legacy_promote: c must have a parent");
    let g = vnodes
        .get(p.index())
        .parent
        .expect("legacy_promote: p must have a grandparent");

    let gnode_id = match &vnodes.get(c.index()).kind {
        VKind::Entry { gnode, .. } => *gnode,
        VKind::Structural { .. } => panic!("legacy_promote: c must be an entry"),
    };

    debug_assert!(
        gnodes.get(gnode_id.index()).is_semi_internal(),
        "legacy_promote: backing G-node must be semi-internal"
    );

    let _span = tracing::debug_span!(
        "legacy_promote",
        c = %Nd(vnodes, c),
        p = p.index(),
        g = g.index(),
        gnode = gnode_id.index(),
    )
    .entered();

    // ── G-Tree: create the missing child ────────────────────────
    let gn = gnodes.get(gnode_id.index());
    let (new_lo, _) = gn
        .uncovered_range(n)
        .expect("legacy_promote: semi-internal must have uncovered range");
    let new_child = GNode {
        lo: new_lo,
        depth: gn.depth + 1,
        sum: crate::traits::consistency::Tracked::zero(),
        own: crate::gnode::OwnSlot::zero(),
        left: None,
        right: None,
        parent: Some(gnode_id),
        entry: None,
    };
    let new_child_id = GSlotPointer::from_index(gnodes.try_alloc(new_child)?.0);
    if let Some(node_count) = node_count {
        *node_count = gnodes.count();
    }

    // Link into parent's empty slot.
    {
        let gn = gnodes.get_mut(gnode_id.index());
        if gn.left.is_none() {
            gn.left = Some(new_child_id);
        } else {
            debug_assert!(gn.right.is_none(), "legacy_promote: expected empty right slot");
            gn.right = Some(new_child_id);
        }
    }

    // ── V-Tree: create entry for new child ──────────────────────
    // ne takes c's place at the same depth
    let c_depth = vnodes.get(c.index()).cached_depth.load(Ordering::Relaxed);
    let ne = VNode {
        intensity: crate::traits::consistency::Tracked::zero(),
        parent: Some(p),
        cached_depth: AtomicU32::new(c_depth), // Same depth as c was
        kind: VKind::Entry {
            gnode: new_child_id,
            is_exposed: true,   // new terminal: on the contour
            is_evictable: true, // new terminal: no dependents
        },
    };
    let ne_id = VSlotPointer::from_index(vnodes.try_alloc(ne)?.0);
    gnodes.get_mut(new_child_id.index()).entry = Some(ne_id);

    // ── V-Tree: replace c with ne in p's children ───────────────
    replace_child_in_parent(vnodes, p, c, ne_id, V::zero());

    // ── V-Tree: lift c to g (g becomes 3-node) ─────────────────
    let (u_id, _) = sibling_of(vnodes, g, p);

    // c is about to become frozen (internal, 2 G-children) → not evictable.
    let c_evictable = false;
    let p_evictable = node_has_evictable(vnodes, p);
    let u_evictable = node_has_evictable(vnodes, u_id);

    let c_pair = vnodes.get(c.index()).intensity_pair();
    let p_pair = vnodes.get(p.index()).intensity_pair();
    let u_pair = vnodes.get(u_id.index()).intensity_pair();
    let g_node = vnodes.get_mut(g.index());
    if let VKind::Structural { children, has_evictable } = &mut g_node.kind {
        *children = PackedChildren::new_3_pairs((c, c_pair), (p, p_pair), (u_id, u_pair));
        *has_evictable = c_evictable || p_evictable || u_evictable;
    }

    vnodes.get_mut(c.index()).parent = Some(g);
    // c moved up one level: update its depth
    let new_c_depth = if c_depth == DEPTH_STALE { DEPTH_STALE } else { c_depth - 1 };
    vnodes.get(c.index()).cached_depth.store(new_c_depth, Ordering::Relaxed);

    // ── Freeze c: gnode now has 2 G-children ────────────────────
    if let VKind::Entry {
        is_exposed,
        is_evictable,
        ..
    } = &mut vnodes.get_mut(c.index()).kind
    {
        *is_exposed = false; // internal: fully shielded
        *is_evictable = false; // has dependents
    }

    // ── Recompute p's intensity ─────────────────────────────────
    recompute_structural_intensity(vnodes, p);
    let new_p_int = vnodes.get(p.index()).intensity_value();
    update_parent_cached_intensity(vnodes, p, new_p_int);

    // ── Propagate evictable flags ───────────────────────────────
    propagate_evictable_flags(vnodes, p);
    propagate_evictable_flags(vnodes, g);
    refold_to_root(vnodes, p);

    tracing::debug!(
        new_gnode = new_child_id.index(),
        new_ventry = ne_id.index(),
        "legacy_promote complete: c lifted to g, new child created",
    );

    Ok(new_child_id)
}

// ── Violation queue helpers (§IDEA M-11.11) ────────────────────────

/// Push grandchildren of `node` that are newly violated.
///
/// After restructuring at `node`, its grandchildren may have weakened
/// uncle shields.  See §IDEA M-11.11.1.
pub fn push_side_effect_violations<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    node: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
) {
    push_side_effect_violations_with_config(vnodes, node, violations, ViolationSources::all_enabled());
}

/// Push grandchildren violations with configurable source (source 3).
///
/// Used for testing to prove this source catches violations others miss.
#[inline]
pub fn push_side_effect_violations_with_config<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    node: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
    config: ViolationSources,
) {
    if !config.source_3_contraction_grandchildren {
        return;
    }
    push_grandchild_violations(vnodes, node, violations);
}

/// Push source-10 violations: grandchildren of the merged node after
/// g-contraction + promotion (§IDEA M-11.12).
///
/// Same grandchild scan as source 3, but gated by `source_10` for
/// independent test coverage.  In production, both sources are enabled.
pub fn push_source_10_violations<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    node: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
) {
    push_source_10_violations_with_config(vnodes, node, violations, ViolationSources::all_enabled());
}

/// Configurable variant of [`push_source_10_violations`].
#[inline]
pub fn push_source_10_violations_with_config<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    node: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
    config: ViolationSources,
) {
    if !config.source_10_g_contraction_promotion {
        return;
    }
    push_grandchild_violations(vnodes, node, violations);
}

/// Shared grandchild-scan logic used by sources 3 and 10.
fn push_grandchild_violations<V: Accumulator>(vnodes: &Arena<VNode<V>>, node: VSlotPointer, violations: &mut Vec<VSlotPointer>) {
    let child_ids: Vec<VSlotPointer> = match &vnodes.get(node.index()).kind {
        VKind::Structural { children, .. } => children.iter().map(|(id, _)| id).collect(),
        VKind::Entry { .. } => return,
    };
    for child_id in child_ids {
        if let VKind::Structural { children, .. } = &vnodes.get(child_id.index()).kind {
            for i in 0..children.len() {
                let (gc_id, _) = children.get(i);
                if may_need_repair(vnodes, gc_id) {
                    tracing::trace!(gc = %Nd(vnodes, gc_id), at = %Nd(vnodes, node), "side-effect violation");
                    violations.push(gc_id);
                }
            }
        }
    }
}

/// Push direct children of `node` that are violated.
///
/// After promotion or contraction, children move to a new uncle
/// context.  The spec's `find_deepest_violated_node()` (§IDEA M-11.8) would
/// discover these; our queue-based approach pushes them explicitly.
pub fn push_promoted_violations<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    node: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
) {
    push_promoted_violations_with_config(vnodes, node, violations, ViolationSources::all_enabled());
}

/// Push promoted violations with configurable source (source 4).
///
/// Used for testing to prove this source catches violations others miss.
#[inline]
pub fn push_promoted_violations_with_config<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    node: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
    config: ViolationSources,
) {
    if !config.source_4_promotion_children {
        return;
    }
    let child_ids: Vec<VSlotPointer> = match &vnodes.get(node.index()).kind {
        VKind::Structural { children, .. } => children.iter().map(|(id, _)| id).collect(),
        VKind::Entry { .. } => return,
    };
    for child_id in child_ids {
        if may_need_repair(vnodes, child_id) {
            tracing::trace!(child = %Nd(vnodes, child_id), at = %Nd(vnodes, node), "promoted violation");
            violations.push(child_id);
        }
    }
}

/// Push direct children of `node` that are violated, excluding `skip`.
///
/// Used after Phase 1 contraction: children may be violated at the
/// grandparent level, but we must NOT re-enqueue the node being
/// resolved (Phase 2 handles it).
pub fn push_contraction_child_violations<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    node: VSlotPointer,
    skip: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
) {
    let child_ids: Vec<VSlotPointer> = match &vnodes.get(node.index()).kind {
        VKind::Structural { children, .. } => children.iter().map(|(id, _)| id).collect(),
        VKind::Entry { .. } => return,
    };
    for child_id in child_ids {
        if child_id != skip && may_need_repair(vnodes, child_id) {
            tracing::trace!(
                child = %Nd(vnodes, child_id),
                skip = skip.index(),
                "contraction-child violation",
            );
            violations.push(child_id);
        }
    }
}

/// Walk ancestors from `start` to the root, pushing siblings' children
/// that are newly violated after an entry decrease or leaf removal.
///
/// Eviction withdraws the child's intensity before structural removal;
/// an observation can also lower an entry directly. Either decrease can
/// weaken an ancestor as an uncle to its siblings' children. See
/// §IDEA M-11.11.3.
///
/// `start` is the changed entry after an observation. After eviction it
/// is the structural change point: the parent in the 3→2 case, or the
/// grandparent in the 2-node collapse case.
///
/// See §IDEA M-11.11.3.
pub fn push_leaf_removal_violations<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    start: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
) {
    push_leaf_removal_violations_with_config(vnodes, start, violations, ViolationSources::all_enabled());
}

/// Push leaf-removal ancestor walk violations with configurable source (source 6).
///
/// Used for testing to prove this source catches violations others miss.
#[inline]
pub fn push_leaf_removal_violations_with_config<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    start: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
    config: ViolationSources,
) {
    if !config.source_6_leaf_removal_ancestors {
        return;
    }
    let mut ancestor = start;
    while let Some(parent) = vnodes.get(ancestor.index()).parent {
        // Iterate siblings of `ancestor` under `parent`.
        let sibling_ids: Vec<VSlotPointer> = match &vnodes.get(parent.index()).kind {
            VKind::Structural { children, .. } => children.iter().map(|(id, _)| id).filter(|&id| id != ancestor).collect(),
            VKind::Entry { .. } => break,
        };

        // Check each sibling's children for violations.
        for sib_id in sibling_ids {
            if let VKind::Structural { children, .. } = &vnodes.get(sib_id.index()).kind {
                for i in 0..children.len() {
                    let (child_id, _) = children.get(i);
                    if may_need_repair(vnodes, child_id) {
                        tracing::trace!(
                            child = %Nd(vnodes, child_id),
                            weakened_uncle = %Nd(vnodes, ancestor),
                            "leaf-removal violation",
                        );
                        violations.push(child_id);
                    }
                }
            }
        }

        ancestor = parent;
    }
}

/// Check the surviving sibling's children after a 2-node collapse.
///
/// When a 2-node parent collapses, the surviving sibling `sole` is
/// re-parented to the grandparent `g`. The surviving sibling's children
/// now have entirely different uncles (siblings of `sole` under `g`)
/// and may become violated.
///
/// This is violation source 7 (§IDEA M-11.11.3). The ancestor walk in
/// `push_leaf_removal_violations` doesn't catch this because it walks
/// *from* the grandparent upward, checking siblings' children — but
/// `sole` is now a child of the grandparent, not a sibling.
///
/// See §IDEA M-11.11.3.
pub fn push_collapse_violations<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    sole: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
) {
    push_collapse_violations_with_config(vnodes, sole, violations, ViolationSources::all_enabled());
}

/// Push collapse violations with configurable source (source 7).
///
/// Used for testing to prove this source catches violations others miss.
#[inline]
pub fn push_collapse_violations_with_config<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    sole: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
    config: ViolationSources,
) {
    if !config.source_7_collapse_children {
        return;
    }
    tracing::debug!(sole = sole.index(), "push_collapse_violations: checking node");
    push_children_violations(vnodes, sole, "collapse (source 7)", violations);
}

/// Check the remaining siblings' children after a 3→2 transition.
///
/// When an entry is removed from a 3-node parent, the remaining siblings'
/// children lose that entry as a potential uncle. Their `max_uncle` may
/// decrease, causing violations.
///
/// This is violation source 8 (§IDEA M-11.11.3). The ancestor walk in
/// `push_leaf_removal_violations` walks UPWARD from P, checking siblings
/// of P — not children of P's remaining children.
///
/// `p` should be the parent node that transitioned from 3→2.
/// `removed` is the ID of the removed child (to skip it).
///
/// See §IDEA M-11.11.3.
pub fn push_remaining_sibling_violations<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    p: VSlotPointer,
    removed: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
) {
    push_remaining_sibling_violations_with_config(vnodes, p, removed, violations, ViolationSources::all_enabled());
}

/// Push 3→2 transition violations with configurable source (source 8).
///
/// Used for testing to prove this source catches violations others miss.
#[inline]
pub fn push_remaining_sibling_violations_with_config<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    p: VSlotPointer,
    removed: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
    config: ViolationSources,
) {
    if !config.source_8_three_to_two_siblings {
        return;
    }
    // Get the remaining children of p (excluding removed).
    let remaining: Vec<VSlotPointer> = match &vnodes.get(p.index()).kind {
        VKind::Structural { children, .. } => children.iter().map(|(id, _)| id).filter(|&id| id != removed).collect(),
        VKind::Entry { .. } => return,
    };

    // Check each remaining sibling's children for violations.
    for sibling in remaining {
        push_children_violations(vnodes, sibling, "3→2 transition (source 8)", violations);
    }
}

/// Check the COUSINS of the promoted node after a 2-node collapse.
///
/// When `v_parent` collapses into `sole`, the OTHER children of grandparent
/// (the "cousins" of `v_parent`) have their children potentially violated
/// because those children's uncle changed from `v_parent` to `sole`.
///
/// Example:
/// ```text
///              grandparent
///              /         \
///          v_parent     cousin_sibling
///           /              /     \
///        sole          child1   child2
/// ```
/// After `v_parent` collapses → sole promoted to grandparent:
/// ```text
///              grandparent
///              /         \
///           sole      cousin_sibling
///                        /     \
///                    child1   child2  ← may be violated!
/// ```
///
/// child1 and child2's uncle changed from `v_parent` (high intensity) to
/// sole (possibly lower intensity). If child1.intensity > sole.intensity,
/// child1 becomes violated.
///
/// This is violation source 9 (§IDEA M-11.11.3).
///
/// * `v_parent` - the node that collapsed (no longer in tree structure)
/// * `sole` - the promoted child
/// * `grandparent` - the grandparent of the evicted entry
pub fn push_cousin_violations<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    sole: VSlotPointer,
    grandparent: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
) {
    push_cousin_violations_with_config(vnodes, sole, grandparent, violations, ViolationSources::all_enabled());
}

/// Push cousin violations with configurable source (source 9).
///
/// Used for testing to prove this source catches violations others miss.
#[inline]
pub fn push_cousin_violations_with_config<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    sole: VSlotPointer,
    grandparent: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
    config: ViolationSources,
) {
    if !config.source_9_collapse_cousins {
        return;
    }
    // Get the OTHER children of grandparent (excluding sole, which was just promoted)
    let cousins: Vec<VSlotPointer> = match &vnodes.get(grandparent.index()).kind {
        VKind::Structural { children, .. } => children.iter().map(|(id, _)| id).filter(|&id| id != sole).collect(),
        VKind::Entry { .. } => return,
    };

    tracing::debug!(
        sole = sole.index(),
        grandparent = grandparent.index(),
        cousins = ?cousins.iter().map(|c| c.index()).collect::<Vec<_>>(),
        "push_cousin_violations: checking cousins' children (source 9)",
    );

    // Check each cousin's children for violations.
    for cousin in cousins {
        push_children_violations(vnodes, cousin, "collapse cousins (source 9)", violations);
    }
}

/// Check a node's direct children for violations.
///
/// Helper function for source 7 (collapse), source 8 (3→2 transition),
/// and source 9 (collapse cousins).
fn push_children_violations<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    node: VSlotPointer,
    source: &str,
    violations: &mut Vec<VSlotPointer>,
) {
    // Only structural nodes have children to check.
    let children: Vec<VSlotPointer> = match &vnodes.get(node.index()).kind {
        VKind::Structural { children, .. } => (0..children.len()).map(|i| children.get(i).0).collect(),
        VKind::Entry { .. } => {
            tracing::debug!(
                node = node.index(),
                source,
                "push_children_violations: node is entry, no children",
            );
            return;
        }
    };

    tracing::debug!(
        node = node.index(),
        children = ?children.iter().map(|c| c.index()).collect::<Vec<_>>(),
        source,
        "push_children_violations: checking children",
    );

    for child_id in children {
        let violated = may_need_repair(vnodes, child_id);
        tracing::debug!(
            child = child_id.index(),
            violated,
            source,
            "push_children_violations: child check",
        );
        if violated {
            tracing::trace!(
                child = %Nd(vnodes, child_id),
                parent = %Nd(vnodes, node),
                source,
                "sibling-removal violation",
            );
            violations.push(child_id);
        }
    }
}

// ── Internal helpers ─────────────────────────────────────────────────

/// Whether a V-node carries the evictable flag (entry or structural).
fn node_has_evictable<V: Accumulator>(vnodes: &Arena<VNode<V>>, id: VSlotPointer) -> bool {
    match &vnodes.get(id.index()).kind {
        VKind::Entry { is_evictable, .. } => *is_evictable,
        VKind::Structural { has_evictable, .. } => *has_evictable,
    }
}

/// Get the child count of a structural node.  Returns 0 for entries.
fn structural_child_count<V: Accumulator>(vnodes: &Arena<VNode<V>>, id: VSlotPointer) -> usize {
    match &vnodes.get(id.index()).kind {
        VKind::Structural { children, .. } => children.len(),
        VKind::Entry { .. } => 0,
    }
}

/// Whether any direct child of `node` is violated (V-I3).
///
/// Used by escalation: if a grandchild of `p` through the heaviest
/// child `h` is violated, resolving it would contract `p` (undoing
/// the promote) and create a merged node whose standard-promote
/// recreates the 3-node — an infinite cycle.
fn any_child_violated<V: Accumulator>(vnodes: &Arena<VNode<V>>, node: VSlotPointer) -> bool {
    match &vnodes.get(node.index()).kind {
        VKind::Structural { children, .. } => {
            for i in 0..children.len() {
                let (child_id, _) = children.get(i);
                if is_violated(vnodes, child_id) {
                    return true;
                }
            }
            false
        }
        VKind::Entry { .. } => false,
    }
}

// ── Escalation (§IDEA M-11.10) ──────────────────────────────────────

/// After standard-promote makes `p` a 3-node, check whether the
/// heaviest child (or its descendants) would cycle back.
///
/// **Escalation triggers:**
/// - **Direct:** `h` itself is violated at the `g` level.
/// - **Indirect:** a child of `h` is violated at the `p` level.
///   Resolving it would contract `p`, producing a merged node whose
///   standard-promote recreates the 3-node — an infinite cycle.
///
/// **Action:** contract `p` (isolating `h`), optionally contract `g`,
/// then skip-promote `h` up to `g`.
fn escalate_after_promote<V: Accumulator>(
    vnodes: &mut Arena<VNode<V>>,
    p: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
) -> Result<(), RepairFailure> {
    let heaviest = match &vnodes.get(p.index()).kind {
        VKind::Structural { children, .. } if children.len() == 3 => children.get(heaviest_child_index(vnodes, children)).0,
        _ => return Ok(()),
    };

    let h_direct = is_violated(vnodes, heaviest);
    let h_indirect = !h_direct && any_child_violated(vnodes, heaviest);
    if !h_direct && !h_indirect {
        return Ok(());
    }

    let Some(g) = vnodes.get(p.index()).parent else {
        return Ok(());
    };
    let _span = tracing::debug_span!(
        "escalate",
        h = %Nd(vnodes, heaviest),
        reason = if h_direct { "direct" } else { "indirect" },
    )
    .entered();

    // Contract p: isolate h, merge the other two.
    let merged = try_contract(vnodes, p)?;
    push_side_effect_violations(vnodes, p, violations);
    push_side_effect_violations(vnodes, merged, violations);
    push_contraction_child_violations(vnodes, p, heaviest, violations);

    // Check if contraction resolved the issue.
    let needs_skip = if h_direct {
        is_violated(vnodes, heaviest)
    } else {
        is_violated(vnodes, merged)
    };
    if !needs_skip {
        tracing::debug!("resolved by contraction");
        return Ok(());
    }

    // Ensure g is a 2-node before skip-promoting.
    let g_merged = if structural_child_count(vnodes, g) == 3 {
        let g_merged = try_contract(vnodes, g)?;
        push_side_effect_violations(vnodes, g, violations);
        push_side_effect_violations(vnodes, g_merged, violations);
        push_promoted_violations(vnodes, g, violations);
        let resolved = !is_violated(vnodes, heaviest) && (h_direct || !is_violated(vnodes, merged));
        if resolved {
            tracing::debug!("resolved by g-contraction");
            return Ok(());
        }
        Some(g_merged)
    } else {
        None
    };

    // Skip-promote h past p up to g.
    if let Some(g_id) = vnodes.get(p.index()).parent {
        try_skip_promote(vnodes, heaviest)?;
        push_side_effect_violations(vnodes, g_id, violations);
        push_promoted_violations(vnodes, g_id, violations);

        // Source 10 (§IDEA M-11.12): post-promotion push at merged node.
        if let Some(gm) = g_merged {
            push_source_10_violations(vnodes, gm, violations);
        }
    }
    Ok(())
}

// ── Resolve (§IDEA M-11.9) ─────────────────────────────────────────

/// A normal mutation refusal with a package-defined reason.
/// The enclosing scope determines whether it is pre-write or interrupted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RepairFailure {
    Validation { operation: &'static str, reason: &'static str },
    InvalidOwn,
    Structural(&'static str),
    Arithmetic(&'static str),
    IncompleteNonnegative,
    Allocation(&'static str),
    AlreadyDegraded,
}

impl RepairFailure {
    /// Convert a private repair refusal at the legacy mutable boundary.
    ///
    /// # Panics
    ///
    /// Always panics with the declared legacy payload for the failure.
    pub(crate) fn panic_legacy(self) -> ! {
        match self {
            Self::Validation { operation, reason } => panic!("{operation}: {reason}"),
            Self::InvalidOwn => panic!("stored own value is outside the declared domain"),
            Self::Structural(context) => panic!("graph repair refused: structural failure: {context}"),
            Self::Arithmetic(context) => panic!("graph repair refused: {context}"),
            Self::IncompleteNonnegative => panic!("graph repair refused: incomplete nonnegative repair"),
            Self::Allocation(reason) => panic!("graph allocation refused: {reason}"),
            Self::AlreadyDegraded => panic!("graph mutation refused: interrupted commit"),
        }
    }
}

/// A completed drain or a diagnostic signed stop that retains pending work.
pub enum DrainOutcome {
    Complete(Vec<GSlotPointer>),
    SignedDiagnostic(Vec<GSlotPointer>),
}

/// Restoration permission for one drain; legacy graphs retain their depth gate.
#[derive(Clone, Copy)]
pub enum CreationAdmission {
    Legacy,
    #[cfg(test)]
    Checked {
        ceiling: Option<u32>,
        maintenance: bool,
    },
}

impl CreationAdmission {
    pub const fn is_checked(self) -> bool {
        #[cfg(test)]
        {
            matches!(self, Self::Checked { .. })
        }
        #[cfg(not(test))]
        {
            let _ = self;
            false
        }
    }

    /// Test prospective G growth against the committed ceiling without recording an attempt.
    #[cfg(test)]
    pub fn permits_growth<C: Coordinate, V: Accumulator>(self, gnodes: &Arena<GNode<C, V>>, growth: u32) -> bool {
        match self {
            Self::Legacy => true,
            Self::Checked { ceiling, .. } => {
                ceiling.is_none_or(|hard| gnodes.count().checked_add(growth).is_some_and(|next| next <= hard))
            }
        }
    }

    /// Public construction uses legacy creation until checked limits are activated.
    #[cfg(not(test))]
    pub const fn permits_growth<C: Coordinate, V: Accumulator>(self, _gnodes: &Arena<GNode<C, V>>, _growth: u32) -> bool {
        let _ = self;
        true
    }

    pub fn permits_restoration<C: Coordinate, V: Accumulator>(
        self,
        gnodes: &Arena<GNode<C, V>>,
        vnodes: &Arena<VNode<V>>,
        candidate: VSlotPointer,
        depth_evict: u32,
        diagnostics: &mut crate::graph::AdmissionDiagnostics,
    ) -> bool {
        #[cfg(not(test))]
        let _ = (gnodes, diagnostics);
        match self {
            Self::Legacy => v_depth(vnodes, candidate) <= depth_evict,
            #[cfg(test)]
            Self::Checked { ceiling, maintenance } => {
                if maintenance {
                    diagnostics.restoration_suppressed();
                    return false;
                }
                let admitted = Self::Checked { ceiling, maintenance }.permits_growth(gnodes, 1);
                if !admitted {
                    diagnostics.restoration_refused();
                }
                admitted
            }
        }
    }
}

/// One repair drain's creation rule and its decision diagnostics.
pub struct RepairContext<'a> {
    admission: CreationAdmission,
    diagnostics: &'a mut crate::graph::AdmissionDiagnostics,
    node_count: Option<&'a mut u32>,
}

impl<'a> RepairContext<'a> {
    /// Keep a checked drain's population credit tied to its admission rule.
    pub const fn new(
        admission: CreationAdmission,
        diagnostics: &'a mut crate::graph::AdmissionDiagnostics,
        node_count: &'a mut u32,
    ) -> Self {
        let node_count = if admission.is_checked() { Some(node_count) } else { None };
        Self {
            admission,
            diagnostics,
            node_count,
        }
    }

    /// Direct legacy repair has no graph-level population to credit.
    #[cfg(test)]
    pub const fn legacy(diagnostics: &'a mut crate::graph::AdmissionDiagnostics) -> Self {
        Self {
            admission: CreationAdmission::Legacy,
            diagnostics,
            node_count: None,
        }
    }
}

impl DrainOutcome {
    pub(crate) fn into_new_gnodes(self) -> Vec<GSlotPointer> {
        match self {
            Self::Complete(nodes) | Self::SignedDiagnostic(nodes) => nodes,
        }
    }
}

/// Contract a three-child parent before resolving its violated child.
fn prepare_parent_for_resolve<V: Accumulator>(
    vnodes: &mut Arena<VNode<V>>,
    p: VSlotPointer,
    c: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
) -> Result<bool, RepairFailure> {
    if structural_child_count(vnodes, p) != 3 {
        return Ok(false);
    }
    tracing::debug!(p = %Nd(vnodes, p), "phase 1: contracting 3-node parent");
    let merged = try_contract(vnodes, p)?;
    push_side_effect_violations(vnodes, p, violations);
    push_side_effect_violations(vnodes, merged, violations);
    push_contraction_child_violations(vnodes, p, c, violations);
    #[cfg(test)]
    assert_queue_coverage(vnodes, violations, Some(c));
    #[cfg(test)]
    note_queue_event("parent contraction");
    if !is_violated(vnodes, c) {
        tracing::debug!("phase 1: resolved by contraction");
        return Ok(true);
    }
    Ok(false)
}

/// Resolve one violation at node `c`, retaining side-effect repair candidates.
///
/// Implements §IDEA M-11.9: contract a three-child parent, promote a
/// structural two-child node, or make the grandparent a two-child node
/// before skip promotion. A broken post-contraction parent link returns a
/// structural failure. `Ok(Some(_))` reports a newly restored G child.
///
/// On the legacy route, `depth_evict` gates restoration; a deeper candidate
/// takes skip promotion. On the checked route, the repair context instead
/// permits restoration from live-count admission outside maintenance.
pub fn resolve<C: Coordinate, V: Accumulator>(
    vnodes: &mut Arena<VNode<V>>,
    gnodes: &mut Arena<GNode<C, V>>,
    c: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
    depth_evict: u32,
    n: u32,
    context: &mut RepairContext<'_>,
) -> Result<Option<GSlotPointer>, RepairFailure> {
    let _span = tracing::debug_span!("resolve", node = c.index()).entered();
    tracing::debug!(ctx = %Ctx(vnodes, c), "begin");

    let Some(p) = vnodes.get(c.index()).parent else {
        tracing::trace!("no parent — nothing to resolve");
        return Ok(None);
    };

    // ── Phase 1: ensure p is a 2-node ───────────────────────────
    if prepare_parent_for_resolve(vnodes, p, c, violations)? {
        return Ok(None);
    }

    let is_c_structural_2 = matches!(
        &vnodes.get(c.index()).kind,
        VKind::Structural { children, .. } if children.len() == 2
    );

    let mut result = None;

    // ── Phase 2: promote c ──────────────────────────────────────
    if is_c_structural_2 {
        tracing::debug!("phase 2: standard promote");
        try_standard_promote(vnodes, c)?;
        push_side_effect_violations(vnodes, p, violations);
        push_promoted_violations(vnodes, p, violations);
        escalate_after_promote(vnodes, p, violations)?;
        #[cfg(test)]
        assert_queue_coverage(vnodes, violations, Some(c));
        #[cfg(test)]
        note_queue_event("standard promotion");
    } else {
        tracing::debug!("phase 2: skip promote path");
        let Some(g) = vnodes.get(p.index()).parent else {
            tracing::trace!("no grandparent — cannot skip-promote");
            return Ok(None);
        };

        // Ensure g is a 2-node.
        let g_merged = if structural_child_count(vnodes, g) == 3 {
            let merged = try_contract(vnodes, g)?;
            push_side_effect_violations(vnodes, g, violations);
            push_side_effect_violations(vnodes, merged, violations);
            push_promoted_violations(vnodes, g, violations);
            #[cfg(test)]
            assert_queue_coverage(vnodes, violations, Some(c));
            #[cfg(test)]
            note_queue_event("grandparent contraction");
            if !is_violated(vnodes, c) {
                tracing::debug!("phase 2: resolved by g-contraction");
                return Ok(None);
            }
            Some(merged)
        } else {
            None
        };

        #[cfg(test)]
        if g_merged.is_some() && FORCE_MISSING_GRANDPARENT.with(|forced| forced.replace(false)) {
            vnodes.get_mut(p.index()).parent = None;
        }

        // Re-read grandparent after possible contraction.
        if let Some(g_id) = vnodes.get(p.index()).parent {
            // §IDEA M-11.7: Dispatch a semi-internal entry under the active creation rule.
            let is_semi = matches!(
                &vnodes.get(c.index()).kind,
                VKind::Entry { gnode, .. }
                    if gnodes.get(gnode.index()).is_semi_internal()
            );

            if is_semi
                && context
                    .admission
                    .permits_restoration(gnodes, vnodes, c, depth_evict, context.diagnostics)
            {
                tracing::debug!("phase 2: legacy promote (semi-internal entry)");
                let new_g = try_legacy_promote_with_count(vnodes, gnodes, c, n, context.node_count.as_deref_mut())?;
                result = Some(new_g);
                // Legacy promote replaces c (high intensity) with ne
                // (zero intensity) inside p. This collapses the uncle
                // shield for s's children: they used to have uncle = c,
                // now uncle = ne = 0. Scan p's grandchildren to catch
                // these newly created violations that
                // push_side_effect_violations(g) would miss (they're
                // great-grandchildren of g, one level too deep).
                push_side_effect_violations(vnodes, p, violations);
                #[cfg(test)]
                note_queue_event("legacy promotion");
            } else {
                try_skip_promote(vnodes, c)?;
                #[cfg(test)]
                note_queue_event("skip promotion");
            }
            push_side_effect_violations(vnodes, g_id, violations);
            push_promoted_violations(vnodes, g_id, violations);

            // Source 10 (§IDEA M-11.12): When g-contraction created an
            // intermediate node (merged_g), promotion disperses the
            // aggregate at that level.  Grandchildren of merged_g
            // (depth 3 below g) face a weakened uncle context that
            // push_side_effect_violations(g) cannot reach.
            if let Some(merged) = g_merged {
                push_source_10_violations(vnodes, merged, violations);
            }
            #[cfg(test)]
            assert_queue_coverage(vnodes, violations, Some(c));
        } else {
            return Err(RepairFailure::Structural("no grandparent after g-contraction"));
        }
    }

    // Post-resolve check: if c is still alive and violated, warn.
    if vnodes.is_occupied(c.index()) && is_violated(vnodes, c) {
        tracing::warn!(
            node = %Ctx(vnodes, c),
            "resolve() returning with node STILL violated",
        );
    }

    Ok(result)
}

// ── Rebalance loop (§IDEA M-11.8) ──────────────────────────────────

fn collect_local_candidates<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    anchor: VSlotPointer,
    candidates: &mut Vec<VSlotPointer>,
    seen: &mut HashSet<VSlotPointer>,
) {
    if !vnodes.is_occupied(anchor.index()) {
        return;
    }
    if seen.insert(anchor) {
        candidates.push(anchor);
    }
    let VKind::Structural { children, .. } = &vnodes.get(anchor.index()).kind else {
        return;
    };
    for (child, _) in children.iter() {
        if seen.insert(child) {
            candidates.push(child);
        }
        if let VKind::Structural {
            children: grandchildren, ..
        } = &vnodes.get(child.index()).kind
        {
            for (grandchild, _) in grandchildren.iter() {
                if seen.insert(grandchild) {
                    candidates.push(grandchild);
                }
            }
        }
    }
}

fn old_repair_candidates<V: Accumulator>(vnodes: &Arena<VNode<V>>, c: VSlotPointer) -> Vec<VSlotPointer> {
    let mut candidates = Vec::new();
    let mut seen = HashSet::new();
    let mut cursor = Some(c);
    while let Some(id) = cursor {
        collect_local_candidates(vnodes, id, &mut candidates, &mut seen);
        cursor = vnodes.get(id.index()).parent;
    }
    candidates
}

pub fn snapshot_local_repair_candidates<V: Accumulator>(vnodes: &Arena<VNode<V>>, c: VSlotPointer) -> Option<Vec<VSlotPointer>> {
    if !vnodes.is_occupied(c.index()) {
        return None;
    }
    Some(old_repair_candidates(vnodes, c))
}

pub fn enqueue_local_repair_candidates<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    old: &[VSlotPointer],
    violations: &mut Vec<VSlotPointer>,
) {
    let mut candidates = old.to_vec();
    let mut seen = old.iter().copied().collect();
    for id in old {
        if vnodes.is_occupied(id.index()) {
            collect_local_candidates(vnodes, *id, &mut candidates, &mut seen);
        }
    }
    // The drain rechecks each popped identity, so repeated pending work is
    // safe. Avoid scanning the entire queue for every local neighborhood.
    for id in candidates {
        if vnodes.is_occupied(id.index()) && may_need_repair(vnodes, id) {
            violations.push(id);
        }
    }
}

pub fn requeue_residual<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    c: VSlotPointer,
    violations: &mut Vec<VSlotPointer>,
    iter: u64,
) {
    if vnodes.is_occupied(c.index()) && is_violated(vnodes, c) {
        tracing::warn!(iter, node = %Ctx(vnodes, c), "node STILL violated after resolve");
        // A live residual remains pending even if another producer already
        // queued the same identity; the pop path discards resolved copies.
        violations.push(c);
    }
}

#[cfg(test)]
thread_local! {
    static QUEUE_ORACLE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static QUEUE_EVENTS: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
    static QUEUE_ORACLE_SAW_VIOLATIONS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static FORCED_MAX_ITERATIONS: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    static FORCE_MISSING_GRANDPARENT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub fn with_repair_ceiling<R>(limit: u64, f: impl FnOnce() -> R) -> R {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            FORCED_MAX_ITERATIONS.with(|forced| forced.set(None));
        }
    }
    FORCED_MAX_ITERATIONS.with(|forced| assert!(forced.replace(Some(limit)).is_none(), "repair ceiling already set"));
    let _reset = Reset;
    f()
}

#[cfg(test)]
pub fn force_missing_grandparent_after_contraction() {
    FORCE_MISSING_GRANDPARENT.with(|forced| forced.set(true));
}

#[cfg(test)]
pub fn with_queue_oracle<R>(f: impl FnOnce() -> R) -> R {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            QUEUE_ORACLE.with(|enabled| enabled.set(false));
        }
    }
    QUEUE_ORACLE.with(|enabled| assert!(!enabled.replace(true), "queue oracle is already active"));
    QUEUE_EVENTS.with(|events| events.borrow_mut().clear());
    QUEUE_ORACLE_SAW_VIOLATIONS.with(|seen| seen.set(false));
    let _reset = Reset;
    f()
}

#[cfg(test)]
pub fn note_queue_event(event: &'static str) {
    if QUEUE_ORACLE.with(std::cell::Cell::get) {
        QUEUE_EVENTS.with(|events| events.borrow_mut().push(event));
    }
}

#[cfg(test)]
pub fn queue_oracle_events() -> Vec<&'static str> {
    QUEUE_EVENTS.with(|events| events.borrow().clone())
}

#[cfg(test)]
pub fn queue_oracle_saw_violations() -> bool {
    QUEUE_ORACLE_SAW_VIOLATIONS.with(std::cell::Cell::get)
}

#[cfg(test)]
fn assert_queue_coverage<V: Accumulator>(vnodes: &Arena<VNode<V>>, violations: &[VSlotPointer], in_flight: Option<VSlotPointer>) {
    if !QUEUE_ORACLE.with(std::cell::Cell::get) {
        return;
    }
    let oracle_violations = find_violated_nodes(vnodes);
    if !oracle_violations.is_empty() {
        QUEUE_ORACLE_SAW_VIOLATIONS.with(|seen| seen.set(true));
    }
    let missing = oracle_violations
        .into_iter()
        .filter(|id| Some(*id) != in_flight && !violations.contains(id))
        .collect::<Vec<_>>();
    assert!(missing.is_empty(), "key violations absent from producer queue: {missing:?}");
}

#[cfg(test)]
pub fn assert_producer_queue_coverage<V: Accumulator>(vnodes: &Arena<VNode<V>>, violations: &[VSlotPointer]) {
    assert_queue_coverage(vnodes, violations, None);
}

fn report_repair_ceiling<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    violations: &[VSlotPointer],
    current: VSlotPointer,
    iterations: u64,
    max_iterations: u64,
    resolved: u64,
) {
    tracing::error!(
        iterations,
        max_iterations,
        resolved,
        queue = violations.len(),
        current = current.index(),
        "rebalance safety-net exceeded — dumping queue tail",
    );
    let tail = violations.len().saturating_sub(20);
    for (i, v) in violations[tail..].iter().enumerate() {
        if vnodes.is_occupied(v.index()) {
            tracing::error!(idx = tail + i, entry = %Ctx(vnodes, *v));
        } else {
            tracing::error!(idx = tail + i, node = v.index(), "DEAD");
        }
    }
}

/// Drain the violations queue, resolving each violation.
///
/// Guards against stale/destroyed nodes and already-resolved
/// violations. A successful nonnegative return has drained its queue;
/// a signed diagnostic stop can retain candidates.
///
/// See §IDEA M-11.8 and ADR-M-003.
///
/// # Panics
///
/// A nonnegative drain without a stopping theorem panics with the declared
/// repair refusal if it reaches its defensive iteration ceiling. Proven
/// nonnegative repair continues after reporting the ceiling; signed repair
/// stops diagnostically with pending candidates retained.
/// `depth_evict` is the current live $D_{\text{evict}}$, forwarded to
/// [`resolve`] for the legacy-promotion depth gate (§IDEA M-11.9).
#[cfg(test)]
pub fn rebalance<C: Coordinate, V: Accumulator + Inspectable>(
    vnodes: &mut Arena<VNode<V>>,
    gnodes: &mut Arena<GNode<C, V>>,
    violations: &mut Vec<VSlotPointer>,
    depth_evict: u32,
    n: u32,
) -> Vec<GSlotPointer> {
    let mut diagnostics = crate::graph::AdmissionDiagnostics::default();
    let mut context = RepairContext::legacy(&mut diagnostics);
    rebalance_with_state(vnodes, gnodes, violations, depth_evict, n, None, &mut context)
        .unwrap_or_else(|error| error.panic_legacy())
        .into_new_gnodes()
}

/// Drain with the entry-finiteness fact maintained by a graph mutation.
#[cfg(test)]
pub fn rebalance_with_entry_state<C: Coordinate, V: Accumulator + Inspectable>(
    vnodes: &mut Arena<VNode<V>>,
    gnodes: &mut Arena<GNode<C, V>>,
    violations: &mut Vec<VSlotPointer>,
    depth_evict: u32,
    n: u32,
    all_entries_finite: bool,
) -> Result<DrainOutcome, RepairFailure> {
    let mut diagnostics = crate::graph::AdmissionDiagnostics::default();
    let mut context = RepairContext::legacy(&mut diagnostics);
    rebalance_with_state(
        vnodes,
        gnodes,
        violations,
        depth_evict,
        n,
        Some(all_entries_finite),
        &mut context,
    )
}

/// Drain with the creation permission carried by a checked private graph.
pub fn rebalance_with_admission<C: Coordinate, V: Accumulator + Inspectable>(
    vnodes: &mut Arena<VNode<V>>,
    gnodes: &mut Arena<GNode<C, V>>,
    violations: &mut Vec<VSlotPointer>,
    depth_evict: u32,
    n: u32,
    all_entries_finite: bool,
    mut context: RepairContext<'_>,
) -> Result<DrainOutcome, RepairFailure> {
    rebalance_with_state(
        vnodes,
        gnodes,
        violations,
        depth_evict,
        n,
        Some(all_entries_finite),
        &mut context,
    )
}

fn rebalance_with_state<C: Coordinate, V: Accumulator + Inspectable>(
    vnodes: &mut Arena<VNode<V>>,
    gnodes: &mut Arena<GNode<C, V>>,
    violations: &mut Vec<VSlotPointer>,
    depth_evict: u32,
    n: u32,
    finite_hint: Option<bool>,
    context: &mut RepairContext<'_>,
) -> Result<DrainOutcome, RepairFailure> {
    let mut new_gnodes = Vec::new();
    // The limit is diagnostic where a stopping theorem applies and a
    // defensive refusal boundary otherwise. Keep the counter wider than
    // the arena-derived limit so saturation cannot hide that boundary.
    let max_iterations = u64::from(vnodes.count()).saturating_mul(20).max(10_000);
    #[cfg(test)]
    let max_iterations = FORCED_MAX_ITERATIONS.with(|forced| forced.get().unwrap_or(max_iterations));
    let mut iterations: u64 = 0;
    let mut resolved: u64 = 0;
    let finite_drain = finite_drain(vnodes, finite_hint);
    let stopping_proven = V::DOMAIN == ValueDomain::NonNegative && (exact_addition_declared::<V>() || finite_drain);
    let mut ceiling_reported = false;
    let mut signed_stopped = false;

    #[cfg(test)]
    assert_queue_coverage(vnodes, violations, None);

    let _span = tracing::debug_span!("rebalance", queue = violations.len()).entered();

    // Pre-rebalance audit: detect violations not in the queue.
    if tracing::enabled!(tracing::Level::DEBUG) {
        crate::diagnostic::audit_violations(vnodes, violations, "PRE-REBALANCE");
    }

    // The queue owns the next candidate until the drain has accepted it.
    // Refusal and diagnostic stops therefore leave that candidate pending.
    while let Some(&c) = violations.last() {
        // A dead or already satisfied slot is ordinary stale queue work,
        // not an unfinished live repair at the defensive ceiling.
        if !vnodes.is_occupied(c.index()) {
            violations.pop();
            tracing::trace!(node = c.index(), "skip destroyed");
            continue;
        }
        if !is_violated(vnodes, c) {
            violations.pop();
            tracing::trace!(node = c.index(), "skip already resolved");
            continue;
        }

        iterations = iterations.saturating_add(1);
        if iterations > max_iterations && !ceiling_reported {
            report_repair_ceiling(vnodes, violations, c, iterations, max_iterations, resolved);
            ceiling_reported = true;
            if !stopping_proven {
                if V::DOMAIN == ValueDomain::Signed {
                    signed_stopped = true;
                    tracing::warn!("signed repair stopped at its diagnostic ceiling");
                    break;
                }
                tracing::error!("nonnegative repair refused at its defensive ceiling");
                return Err(RepairFailure::IncompleteNonnegative);
            }
        }

        violations.pop();

        resolved = resolved.saturating_add(1);
        tracing::debug!(
            iter = iterations,
            resolved,
            queue = violations.len(),
            node = %Ctx(vnodes, c),
            "resolving violation",
        );
        let old_candidates = old_repair_candidates(vnodes, c);
        match resolve(vnodes, gnodes, c, violations, depth_evict, n, context) {
            Ok(Some(gid)) => new_gnodes.push(gid),
            Ok(None) => {}
            Err(error) => {
                violations.push(c);
                return Err(error);
            }
        }

        enqueue_local_repair_candidates(vnodes, &old_candidates, violations);

        // A live candidate remains in flight until it is satisfied or
        // explicitly returned to the queue, in every comparison regime.
        requeue_residual(vnodes, c, violations, iterations);

        #[cfg(test)]
        assert_queue_coverage(vnodes, violations, None);

        // Post-resolve full scan: detect violations created by resolve
        // that weren't enqueued.
        if tracing::enabled!(tracing::Level::DEBUG) {
            crate::diagnostic::audit_violations(vnodes, violations, "POST-RESOLVE");
        }
    }

    if signed_stopped {
        tracing::debug!(iterations, resolved, "rebalance diagnostic stop");
    } else {
        tracing::debug!(iterations, resolved, "rebalance complete");
    }

    // Full-tree audit: verify the queue-based loop left no violations
    // behind.  O(n) scan — guarded by tracing level.
    // The O(n) scan always runs in debug builds (ensures the assert
    // fires during `cargo test`) and optionally in release when a
    // tracing subscriber is active at DEBUG.
    if cfg!(debug_assertions) || tracing::enabled!(tracing::Level::DEBUG) {
        let remaining = crate::diagnostic::audit_violations(vnodes, violations, "RESIDUAL");
        if !remaining.is_empty() {
            tracing::error!(?remaining, "rebalance residual governance violations");
        }
        // Signed values retain native ordering without a stopping theorem.
        // Keep their residuals diagnostic, as in release, while retaining
        // the assertion for the nonnegative governance domain.
        if V::DOMAIN == ValueDomain::NonNegative {
            debug_assert!(
                remaining.is_empty(),
                "rebalance finished with residual violations: {remaining:?}"
            );
        }
    }

    Ok(if signed_stopped {
        DrainOutcome::SignedDiagnostic(new_gnodes)
    } else {
        DrainOutcome::Complete(new_gnodes)
    })
}

// ── Full-tree violation audit (§IDEA M-11.8) ───────────────────────

/// Full-tree scan for violated nodes, returned deepest-first.
///
/// This is the spec's §IDEA M-11.8 audit function — `O(n)` per call.
/// Used by the `debug_assert!` at the end of [`rebalance`] to confirm
/// the queue-based loop left no violations behind.
///
/// # Panics
/// Panics if a finite represented-leaf key cannot be inspected because
/// the tree is incoherent or exact comparison scratch storage fails.
#[must_use]
pub fn find_violated_nodes<V: Accumulator>(vnodes: &Arena<VNode<V>>) -> Vec<VSlotPointer> {
    scan_violated_nodes(vnodes, |id| {
        check_key_violation(vnodes, id).unwrap_or_else(|()| panic!("represented-leaf key inspection failed"))
    })
}

/// Scan freshly refolded production keys with certified radius separation.
pub fn find_violated_nodes_for_repair<V: Accumulator>(vnodes: &Arena<VNode<V>>) -> Vec<VSlotPointer> {
    #[cfg(test)]
    let mut visited = Vec::new();
    let violations = scan_violated_nodes(vnodes, |id| {
        #[cfg(test)]
        visited.push(id);
        is_violated(vnodes, id)
    });
    #[cfg(test)]
    LAST_REPAIR_SCAN_VISITS.with(|slot| *slot.borrow_mut() = visited);
    violations
}

fn scan_violated_nodes<V: Accumulator>(
    vnodes: &Arena<VNode<V>>,
    mut violated_key: impl FnMut(VSlotPointer) -> bool,
) -> Vec<VSlotPointer> {
    let mut violated: Vec<(VSlotPointer, u32)> = Vec::new();
    for (idx, _) in vnodes.iter_occupied() {
        let id = VSlotPointer::from_index(idx);
        if violated_key(id) {
            violated.push((id, v_depth(vnodes, id)));
        }
    }
    // Deepest first (highest depth = processed first).
    violated.sort_by_key(|b| std::cmp::Reverse(b.1));
    violated.into_iter().map(|(id, _)| id).collect()
}

// ── Unit tests ──────────────────────────────────────────────────────

#[cfg(test)]
mod tests {}
