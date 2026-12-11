// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Eviction: tip removal and candidate scanning (Phase 3).
//!
//! Implements §IDEA M-12 (contraction). A terminal G-node is
//! evicted by absorbing its energy into the parent, removing its
//! V-entry, and deallocating the arena slot.
//!
//! See ADR-M-013 (eligibility), ADR-M-014 (absorption), ADR-M-015 (scan).

#[cfg(feature = "dynamic-contour-tracking")]
use crate::gnode::GState;
use crate::graph::{GvGraph, MutationScope};
use crate::handle::VSlotPointer;
use crate::traits::consistency::policy_permit;
use crate::traits::consistency::private::SealedPolicy;
use crate::traits::{Accumulator, Coordinate, Inspectable, exact_addition_declared};
use crate::vnode::VKind;
use crate::{rebalance, vtree};

#[cfg(test)]
thread_local! {
    pub(crate) static PANIC_AFTER_V_REMOVAL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Evict a single terminal G-node via its V-entry (ADR-M-014).
///
/// Performs:
/// 1. Validate both membership identities and capture the old removal path.
/// 2. Remove the child's V-entry and refold its removal path.
/// 3. Unlink the G-child and deposit its value into the parent together.
/// 4. Refresh G sums, then raise the receiving V-entry and its path.
/// 5. Enqueue receiving and removal dependencies and update flags.
/// 6. Deallocate the G-child and finish affected plateau maintenance.
///
/// The enclosing mutation owns the repair drain and final publication.
///
/// # Panics
///
/// - If the V-entry is not backed by a terminal G-node with matching links.
/// - If the G-node has no parent (G-root eviction is forbidden).
/// - If the receiving deposit cannot be represented, before this eviction's
///   first write. A prior write in an outer batch still leaves it interrupted.
/// - If a required current G, V or plateau fold cannot be represented after
///   the transfer begins; the graph remains interrupted.
#[cfg(test)]
pub fn evict_tip<C: Coordinate, V: Accumulator + Inspectable, const N: u32>(
    scope: &mut MutationScope<'_, C, V, N>,
    v_id: VSlotPointer,
) {
    try_evict_tip(scope, v_id).unwrap_or_else(|failure| scope.panic_legacy_failure(failure));
}

#[allow(clippy::too_many_lines)] // Plateau maintenance adds ~40 lines.
pub fn try_evict_tip<C: Coordinate, V: Accumulator + Inspectable, const N: u32>(
    scope: &mut MutationScope<'_, C, V, N>,
    v_id: VSlotPointer,
) -> Result<(), rebalance::RepairFailure> {
    let span = tracing::debug_span!(
        "evict_tip",
        v_id = v_id.index(),
        gnode = tracing::field::Empty,
        parent = tracing::field::Empty,
    )
    .entered();
    let graph = &**scope;

    // Read the backing G-node from the V-entry.
    let gnode_id = match &graph.vnodes.get(v_id.index()).kind {
        VKind::Entry { gnode, .. } => *gnode,
        VKind::Structural { .. } => panic!("evict_tip: V-node {} is structural, not an entry", v_id.index()),
    };
    span.record("gnode", gnode_id.index());
    let old_repair_candidates = rebalance::snapshot_local_repair_candidates(&graph.vnodes, v_id);

    // Safety: G-root must never be evicted.
    assert_ne!(gnode_id, graph.g_root, "evict_tip: cannot evict the G-root");

    let parent_id = graph
        .gnodes
        .get(gnode_id.index())
        .parent
        .expect("evict_tip: terminal G-node must have a parent");
    span.record("parent", parent_id.index());
    let child = graph.gnodes.get(gnode_id.index());
    assert!(child.is_terminal(), "evict_tip: backing G-node is not terminal");
    assert_eq!(child.entry, Some(v_id), "evict_tip: G-node and V-entry identities differ");
    let parent = graph.gnodes.get(parent_id.index());
    let child_is_left = if parent.left == Some(gnode_id) {
        true
    } else if parent.right == Some(gnode_id) {
        false
    } else {
        panic!(
            "evict_tip: G-node {} is not a child of parent {}",
            gnode_id.index(),
            parent_id.index()
        );
    };
    let parent_entry = parent.entry.expect("evict_tip: parent must have V-entry (has dependents)");
    assert!(
        matches!(&graph.vnodes.get(parent_entry.index()).kind, VKind::Entry { gnode, .. } if *gnode == parent_id),
        "evict_tip: parent G-node and V-entry identities differ"
    );

    // ── 1. Absorption: parent.own += child.sum (ADR-M-014) ────────
    let child_pair = graph.gnodes.get(gnode_id.index()).sum_pair();
    let child_sum = child_pair.parts().0;
    let old_parent_own = graph.gnodes.get(parent_id.index()).own_value();
    let parent_pair_before = graph.gnodes.get(parent_id.index()).sum_pair();
    // A terminal zero is a represented leaf identity. Keep unchanged
    // parent values, including their IEEE zero sign.
    let zero_child = child.is_terminal() && child.own_value() == V::zero() && child_sum == V::zero();
    #[cfg(feature = "dynamic-contour-tracking")]
    let prior_plateaus = if zero_child || !<V::Consistency as SealedPolicy<V>>::needs_restoration_scan(policy_permit()) {
        Vec::new()
    } else {
        graph.snapshot_absorption_plateaus(parent_id)
    };
    let new_parent_own = if zero_child {
        None
    } else {
        let value = old_parent_own
            .checked_add(child_sum)
            .ok_or(rebalance::RepairFailure::Arithmetic(
                "absorption deposit is not representable",
            ))?;
        Some(value)
    };
    // Capture the removal neighborhood while every old V identity is live.
    let v_parent = graph.vnodes.get(v_id.index()).parent;
    let (child_count, change_point, collapse_sibling) = v_parent.map_or((0, None, None), |p| {
        let count = match &graph.vnodes.get(p.index()).kind {
            VKind::Structural { children, .. } => children.len(),
            VKind::Entry { .. } => 0,
        };
        match count {
            3 => (3, Some(p), None),
            2 => {
                let sibling = match &graph.vnodes.get(p.index()).kind {
                    VKind::Structural { children, .. } => {
                        let (c0, _) = children.get(0);
                        let (c1, _) = children.get(1);
                        Some(if c0 == v_id { c1 } else { c0 })
                    }
                    VKind::Entry { .. } => None,
                };
                (2, graph.vnodes.get(p.index()).parent, sibling)
            }
            _ => (count, None, None),
        }
    });
    if let Some(value) = new_parent_own {
        scope.validate_prospective_own(value)?;
    }
    scope.arm();
    let graph = &mut **scope;

    // Withdraw the child copy and physically remove its V leaf before
    // depositing the same value at the receiver. The removal refolds its
    // old V path in the topology that will receive the parent update.
    let removed_entry = graph.vnodes.get(v_id.index()).intensity_value();
    <V::Consistency as SealedPolicy<V>>::entry_change(
        policy_permit(),
        &mut graph.consistency_evidence,
        Some(removed_entry),
        None,
    );
    graph.v_root = vtree::try_vtree_remove_leaf(&mut graph.vnodes, &mut graph.gnodes, v_id, graph.v_root)?;
    #[cfg(test)]
    PANIC_AFTER_V_REMOVAL.with(|flag| {
        if flag.replace(false) {
            assert!(
                graph.gnodes.get(parent_id.index()).own_value() == old_parent_own,
                "receiving own changed before source removal completed"
            );
            panic!("interrupted between absorption transfer phases");
        }
    });

    // Unlink and deposit are adjacent: no designated fold observes both
    // the source G leaf and its replacement in the parent's own slot.
    {
        let p = graph.gnodes.get_mut(parent_id.index());
        if child_is_left {
            p.left = None;
        } else {
            p.right = None;
        }
    }
    if let Some(new_parent_own) = new_parent_own {
        graph.gnodes.get_mut(parent_id.index()).set_own_value(new_parent_own);
        // The checked transfer is still one performed addition. Record it
        // after publication, separately from the paused C07 reference fold.
        <V::Consistency as SealedPolicy<V>>::record_production_add(policy_permit());
        <V::Consistency as SealedPolicy<V>>::own(policy_permit(), &mut graph.consistency_evidence, new_parent_own);
    }

    // Assess the old aggregate against an independent current-operand order.
    // An unavailable diagnostic fold cannot invalidate a lawful retention.
    if !zero_child {
        let p = graph.gnodes.get(parent_id.index());
        let tracked = |id: Option<crate::handle::GSlotPointer>| {
            id.map_or_else(
                || crate::traits::consistency::Tracked::zero(),
                |id| graph.gnodes.get(id.index()).sum_pair(),
            )
        };
        let actual = parent_pair_before.after_absorption(old_parent_own, child_pair, p.own_value());
        let mut report = crate::invariants::InvariantReport::default();
        crate::invariants::assess_tracked_fold(
            "C07",
            [tracked(p.left), tracked(p.right), p.own_pair()],
            actual,
            &graph.consistency_evidence,
            crate::traits::consistency::RelationKind::Absorption,
            &mut report,
        );
        let emit = match report.assessments.last().map(|finding| &finding.outcome) {
            Some(crate::invariants::ConsistencyOutcome::Equal | crate::invariants::ConsistencyOutcome::WithinBound) => false,
            Some(crate::invariants::ConsistencyOutcome::Mismatch | crate::invariants::ConsistencyOutcome::Indeterminate(_))
            | None => true,
        };
        if emit || tracing::enabled!(tracing::Level::DEBUG) {
            crate::invariants::emit_mutation_report(&report, "evict tip");
        }
    }
    if !zero_child && !exact_addition_declared::<V>() {
        crate::gtree::recompute_g_sums(&mut graph.gnodes, parent_id)?;
    }

    // ── Update the receiving V-entry in the resulting topology ──
    if !zero_child {
        let p_own = graph.gnodes.get(parent_id.index()).own_value();
        let old_entry = graph.vnodes.get(parent_entry.index()).intensity_value();
        <V::Consistency as SealedPolicy<V>>::entry_change(
            policy_permit(),
            &mut graph.consistency_evidence,
            Some(old_entry),
            Some(p_own),
        );
        let parent_own_pair = graph.gnodes.get(parent_id.index()).own_pair();
        graph.vnodes.get_mut(parent_entry.index()).set_intensity_pair(parent_own_pair);
        vtree::update_parent_cached_intensity(&mut graph.vnodes, parent_entry, p_own);
        vtree::propagate_v_sums(&mut graph.vnodes, parent_entry);

        // The receiving path may have stronger entries than before.
        let mut check_id = Some(parent_entry);
        while let Some(id) = check_id {
            if rebalance::may_need_repair(&graph.vnodes, id) {
                graph.violations.push(id);
            }
            check_id = graph.vnodes.get(id.index()).parent;
        }
    }

    // ── 5. Update exposed/evictable flags ───────────────────────
    // Parent may transition Internal → SemiInternal or Terminal.
    {
        let p = graph.gnodes.get(parent_id.index());
        let parent_is_exposed = p.state() != crate::gnode::GState::Internal;
        let parent_is_evictable = p.is_terminal();
        let p_entry_id = p.entry.expect("evict_tip: parent must have V-entry (has dependents)");
        if let VKind::Entry {
            is_exposed,
            is_evictable,
            ..
        } = &mut graph.vnodes.get_mut(p_entry_id.index()).kind
        {
            *is_exposed = parent_is_exposed;
            *is_evictable = parent_is_evictable;
        }
        vtree::propagate_evictable_flags(&mut graph.vnodes, p_entry_id);
    }

    // ── 6b. Leaf-removal violation walk (§IDEA M-11.11.3, source 6) ─────
    // The child's intensity was withdrawn before the parent's update.
    // After structural removal, walk from the change point to the root:
    // a decreased ancestor may be a weaker uncle to siblings' children.
    if let Some(start) = change_point {
        rebalance::push_leaf_removal_violations(&graph.vnodes, start, &mut graph.violations);
    }

    // ── 6c. Sibling-removal violation checks (sources 7 & 8) ────
    // When a sibling is removed, the remaining siblings' children lose
    // that sibling as a potential uncle. Two cases:
    //
    // - 2-node collapse (source 7, §IDEA M-11.11.3): The surviving sibling is
    //   re-parented to the grandparent. Its children now have entirely
    //   different uncles.
    //
    // - 2-node collapse cousins (source 9, §IDEA M-11.11.3): The OTHER children
    //   of the grandparent have their children potentially violated
    //   because those children's uncle changed from v_parent to sole.
    //
    // - 3→2 transition (source 8, §IDEA M-11.11.3): The remaining siblings'
    //   children lose the removed entry as a potential uncle. Their
    //   max_uncle may decrease.
    match child_count {
        2 => {
            // Collapse: check the surviving sibling's children (source 7).
            if let Some(sole) = collapse_sibling {
                tracing::debug!(sole = sole.index(), "evict_tip: calling push_collapse_violations");
                rebalance::push_collapse_violations(&graph.vnodes, sole, &mut graph.violations);

                // Also check the cousins' children (source 9).
                // change_point is the grandparent in the collapse case.
                if let Some(grandparent) = change_point {
                    tracing::debug!(
                        sole = sole.index(),
                        grandparent = grandparent.index(),
                        "evict_tip: calling push_cousin_violations (source 9)",
                    );
                    rebalance::push_cousin_violations(&graph.vnodes, sole, grandparent, &mut graph.violations);
                }
            }
        }
        3 => {
            // 3→2: check all remaining children of the parent.
            // v_id is already removed from the parent's children list,
            // so we check all current children.
            if let Some(p) = v_parent {
                tracing::debug!(parent = p.index(), "evict_tip: calling push_remaining_sibling_violations");
                rebalance::push_remaining_sibling_violations(
                    &graph.vnodes,
                    p,
                    v_id, // already removed, so filter is a no-op
                    &mut graph.violations,
                );
            }
        }
        _ => {}
    }

    if let Some(old) = &old_repair_candidates {
        rebalance::enqueue_local_repair_candidates(&graph.vnodes, old, &mut graph.violations);
    }

    // ── 6d. Violation source diagnosis ──────────────────────────
    // For any missed violations, analyze exactly why they became
    // violated to identify the missing source.
    if tracing::enabled!(tracing::Level::ERROR) {
        let ctx = crate::diagnostic::EvictionContext {
            evicted_parent: v_parent,
            evicted_parent_child_count: child_count,
            collapse_sibling,
        };
        let all_violated = rebalance::find_violated_nodes(&graph.vnodes);
        let queued: std::collections::HashSet<usize> = graph.violations.iter().map(|v| v.index()).collect();
        for v in all_violated {
            if !queued.contains(&v.index()) {
                crate::diagnostic::diagnose_missed_violation(&graph.vnodes, v, &ctx);
            }
        }
    }

    // ── 7. Deallocate G-node and decrement count ────────────────
    // Snapshot parent state before deallocation for plateau maintenance.
    #[cfg(feature = "dynamic-contour-tracking")]
    let parent_snapshot = {
        let pg = graph.gnodes.get(parent_id.index());
        (pg.state(), pg.lo, pg.end(N))
    };

    graph.gnodes.try_dealloc(gnode_id.index())?;
    graph.node_count -= 1;
    graph.structural_mutation_counts.evictions = graph.structural_mutation_counts.evictions.saturating_add(1);
    // The evicted node was a terminal: −1.
    // If the parent is now terminal (both children gone): +1 → net 0.
    graph.terminal_count -= 1;
    if graph.gnodes.get(parent_id.index()).is_terminal() {
        graph.terminal_count += 1;
    }

    // 8. Plateau maintenance (no-op without `plateau` feature).
    #[cfg(feature = "dynamic-contour-tracking")]
    {
        let (parent_state_after, parent_lo, parent_hi) = parent_snapshot;
        plateau_after_evict(graph, gnode_id, parent_id, parent_state_after, parent_lo, parent_hi);

        // The repaired G path can contribute to several plateau keys.
        // After membership settles, rebuild each surviving key touched
        // by a path basis member against the fresh G pairs.
        if !zero_child {
            if <V::Consistency as SealedPolicy<V>>::needs_restoration_scan(policy_permit()) {
                let new_own = graph.gnodes.get(parent_id.index()).own_value();
                graph.reconcile_absorption_plateaus(prior_plateaus, parent_id, old_parent_own, child_pair, new_own);
            } else if !exact_addition_declared::<V>() {
                graph.plateau_recompute_sums("POST-EVICT");
            }
        }

        if tracing::enabled!(tracing::Level::DEBUG) {
            crate::diagnostic::audit_plateau_consistency(
                graph,
                "POST-EVICT",
                Some(&crate::diagnostic::PlateauAuditContext {
                    parent_id,
                    parent_state: parent_state_after,
                }),
            );
        }
    }
    #[cfg(test)]
    rebalance::assert_producer_queue_coverage(&graph.vnodes, &graph.violations);
    #[cfg(test)]
    {
        rebalance::note_queue_event(if zero_child { "zero absorption" } else { "nonzero absorption" });
        rebalance::note_queue_event(if child_count == 3 {
            "three-to-two removal"
        } else {
            "two-child collapse"
        });
    }
    Ok(())
}

/// Plateau maintenance after evicting a terminal G-node.
///
/// The evicted terminal may or may not have been a basis element.
/// If it was covered by an ancestor balanced internal, that
/// ancestor is the basis element and must be decomposed (same
/// pattern as `catalytic_split`'s ancestor walk).
///
/// Three cases for the parent's covering basis element:
///  (a) Parent itself is a basis element → remove, displace
///      surviving child (if `SemiInternal`), place parent.
///  (b) An ancestor is a basis element → decompose: remove
///      ancestor, displace all siblings along the path
///      (including surviving child), place parent.
///  (c) No ancestor is a basis element → the parent's region
///      was covered by *descendant* basis elements (from prior
///      decompositions). Just place parent; no decomposition.
///
/// The parent is placed BEFORE displaced elements so that its
/// newly-created plateau acts as a spatial boundary.  After all
/// placements, a tiling repair relocates any elements from a
/// neighbouring plateau that ended up on the wrong side of the
/// parent's boundary.
#[cfg(feature = "dynamic-contour-tracking")]
#[allow(clippy::too_many_lines)]
fn plateau_after_evict<C: Coordinate, V: Accumulator + Inspectable, const N: u32>(
    graph: &mut GvGraph<C, V, N>,
    gnode_id: crate::handle::GSlotPointer,
    parent_id: crate::handle::GSlotPointer,
    parent_state_after: GState,
    parent_lo: C,
    parent_hi: crate::Endpoint<C>,
) {
    let _span = tracing::debug_span!(
        "plateau_after_evict",
        gnode = gnode_id.index(),
        parent = parent_id.index(),
        ?parent_state_after,
    )
    .entered();

    // Step 1 — Remove evicted child from basis (if present).
    // NOTE: we defer fixup_plateau until AFTER the ancestor walk
    // so the BTreeMap tile structure remains stable for the
    // tile coverage check.
    let evicted_key = graph.plateau_basis.remove(gnode_id);

    // Step 2 — Find the covering basis element for the parent's
    // region. Collect displaced nodes (thatched elements that
    // need their own basis membership).
    let mut displaced: Vec<crate::handle::GSlotPointer> = Vec::new();
    let mut displaced_extra: Vec<(crate::handle::GSlotPointer, u32)> = Vec::new();

    let ancestor_key = if let Some(key) = graph.plateau_basis.remove(parent_id) {
        // Case (a): parent was the basis element.

        // If parent was Internal → SemiInternal, the surviving
        // child was covered by the parent and needs its own
        // basis element.
        if parent_state_after == GState::SemiInternal {
            let g = graph.gnodes.get(parent_id.index());
            if let Some(sib) = g.left.or(g.right) {
                // Remove from current plateau if already a basis element.
                if let Some(ok) = graph.plateau_basis.remove(sib) {
                    graph.fixup_plateau(ok);
                }
                displaced.push(sib);
            }
        }

        Some(key)
    } else {
        // Walk up from parent to find the ancestor basis element
        // whose plateau tile actually covers the parent's region.
        let mut path: Vec<crate::handle::GSlotPointer> = vec![parent_id];
        let mut cur = graph.gnodes.get(parent_id.index()).parent;
        let mut found = None;

        // The parent's plateau key (where it wants to live).
        let parent_key = {
            let pg = graph.gnodes.get(parent_id.index());
            crate::plateau::basis_edge_of(pg, N)
        };

        while let Some(anc) = cur {
            if let Some(&anc_key) = graph.plateau_basis.plateau_key(anc).as_ref() {
                // Candidate ancestor found. Check if its tile
                // actually covers the parent's basis edge:
                // tile = [anc_key, next_key_in_btreemap)
                let next_key = graph
                    .plateaus
                    .range((std::ops::Bound::Excluded(anc_key), std::ops::Bound::Unbounded))
                    .next()
                    .map(|(&k, _)| k);
                let tile_covers = parent_key >= anc_key && next_key.is_none_or(|nk| parent_key < nk);

                if tile_covers {
                    // Case (b): ancestor's tile covers parent.
                    // Now remove it and decompose.
                    graph.plateau_basis.remove(anc);

                    // Surviving child at parent level.
                    if parent_state_after == GState::SemiInternal {
                        let g = graph.gnodes.get(parent_id.index());
                        if let Some(sib) = g.left.or(g.right) {
                            if let Some(ok) = graph.plateau_basis.remove(sib) {
                                graph.fixup_plateau(ok);
                            }
                            displaced.push(sib);
                        }
                    }

                    // Siblings along the walk path (parent → ancestor).
                    for &path_node in &path {
                        let par = graph
                            .gnodes
                            .get(path_node.index())
                            .parent
                            .expect("path node must have a parent");
                        let pg = graph.gnodes.get(par.index());
                        let sibling = if pg.left == Some(path_node) { pg.right } else { pg.left };
                        if let Some(sib_id) = sibling {
                            if displaced.contains(&sib_id) {
                                continue;
                            }
                            if let Some(ok) = graph.plateau_basis.remove(sib_id) {
                                graph.fixup_plateau(ok);
                            }
                            displaced.push(sib_id);
                        }
                    }

                    found = Some(anc_key);
                    break;
                }
                // Ancestor is a basis element but its tile doesn't
                // cover the parent → skip, continue walking.
            }
            path.push(anc);
            cur = graph.gnodes.get(anc.index()).parent;
        }

        // Case (c): no covering ancestor found — descendant-covered.
        found
    };

    // Step 3 — Fixup: now that the ancestor walk is complete, we
    // can safely fix up the evicted child's old plateau AND the
    // ancestor's old plateau (if found).
    if let Some(ek) = evicted_key {
        graph.fixup_plateau(ek);
    }
    if let Some(ak) = ancestor_key {
        // Don't double-fixup if the ancestor was the same plateau.
        if evicted_key != Some(ak) {
            graph.fixup_plateau(ak);
        }
    }

    // Step 4+5 combined — Merge parent into displaced list, collect
    // all basis elements, sort by BasisEdge, place left-to-right
    // (ADR-M-031 §3a).
    //
    // Before placing, evacuate any existing basis elements whose
    // plateau is a right-neighbour of the parent at the same depth.
    // Without this, `place_basis_element` can merge the parent with
    // an existing right-neighbour before deeper displaced elements
    // (which belong *between* them) have been placed — producing a
    // plateau that `build_plateaus`'s strict sorted sweep would
    // never create.
    assert!(
        parent_state_after != GState::Internal,
        "evicted parent cannot remain internal"
    );
    let parent_depth = graph.gnodes.get(parent_id.index()).depth;

    let parent_be = crate::plateau::BasisEdge(crate::Endpoint::Value(parent_lo));

    // Evacuate right-adjacent same-depth plateaus that could be
    // incorrectly merged with the parent during sorted placement.
    // We look for plateaus whose BasisEdge is in [parent_hi, ...) and
    // at the same depth, that are spatially adjacent (start <= parent_hi).
    {
        let right_keys: Vec<crate::plateau::BasisEdge<C>> = graph
            .plateaus
            .range(crate::plateau::BasisEdge(parent_hi)..)
            .take_while(|(_, p)| crate::Endpoint::Value(p.start).total_cmp(&parent_hi) != std::cmp::Ordering::Greater)
            .filter(|(_, p)| p.depth == parent_depth)
            .map(|(&k, _)| k)
            .collect();
        for rk in right_keys {
            let members: Vec<crate::handle::GSlotPointer> = graph.plateau_basis.basis_elements(&rk).iter().copied().collect();
            if !members.is_empty() {
                tracing::trace!(
                    ?rk,
                    parent_depth,
                    members = ?members.iter().map(|g| g.index()).collect::<Vec<_>>(),
                    "evacuating right-adjacent same-depth plateau for evict placement",
                );
                for &m in &members {
                    graph.plateau_basis.remove(m);
                }
                graph.remove_plateau_pair(rk);
                for &m in &members {
                    graph.collect_subtree_basis_elements(m, &mut displaced_extra);
                }
            }
        }

        // Also evacuate left-adjacent same-depth plateaus.
        let left_keys: Vec<crate::plateau::BasisEdge<C>> = graph
            .plateaus
            .range(..parent_be)
            .rev()
            .take_while(|(_, p)| p.end.total_cmp(&crate::Endpoint::Value(parent_lo)) != std::cmp::Ordering::Less)
            .filter(|(_, p)| p.depth == parent_depth)
            .map(|(&k, _)| k)
            .collect();
        for lk in left_keys {
            let members: Vec<crate::handle::GSlotPointer> = graph.plateau_basis.basis_elements(&lk).iter().copied().collect();
            if !members.is_empty() {
                tracing::trace!(
                    ?lk,
                    parent_depth,
                    members = ?members.iter().map(|g| g.index()).collect::<Vec<_>>(),
                    "evacuating left-adjacent same-depth plateau for evict placement",
                );
                for &m in &members {
                    graph.plateau_basis.remove(m);
                }
                graph.remove_plateau_pair(lk);
                for &m in &members {
                    graph.collect_subtree_basis_elements(m, &mut displaced_extra);
                }
            }
        }
    }

    let mut to_place = Vec::new();
    to_place.push((parent_id, parent_depth));
    for &sib_id in &displaced {
        graph.collect_subtree_basis_elements(sib_id, &mut to_place);
    }
    to_place.extend(displaced_extra);
    graph.place_sorted(&mut to_place);
}

/// Scan the V-Tree for eviction candidates (ADR-M-013, ADR-M-015).
///
/// Pre-order DFS from the V-root. Prunes subtrees where
/// `has_evictable == false`. Collects eligible `VSlotPointer`s:
/// entries with `depth_V > D_evict`, `is_evictable == true`,
/// and backing G-node ≠ G-root.
///
/// Returns a `Vec<VSlotPointer>` of candidates (Phase 1 of the
/// two-phase collect-then-evict pattern).
pub fn scan_for_candidates<C: Coordinate, V: Accumulator, const N: u32>(graph: &GvGraph<C, V, N>) -> Vec<VSlotPointer> {
    let _span = tracing::trace_span!("scan_for_candidates").entered();
    let mut candidates = Vec::new();
    if let Some(v_root) = graph.v_root {
        scan_dfs(graph, v_root, 0, &mut candidates);
    }
    tracing::trace!(candidates = candidates.len(), "scan complete");
    candidates
}

/// Find the current non-root terminal by greatest V-depth, then ascending cell
/// start, then shallower geometric depth. The last key defines a complete tie
/// rule, although distinct terminals at one V-depth cannot share a cell start
/// in a coherent tree, so it cannot decide a current selection.
///
/// The walk carries V-depth instead of populating the depth cache: selection
/// can refuse before the enclosing mutation's first write (DC-047-1).
pub fn current_terminal<C: Coordinate, V: Accumulator, const N: u32>(graph: &GvGraph<C, V, N>) -> Option<VSlotPointer> {
    let root = graph.v_root?;
    let mut best: Option<(VSlotPointer, u32, C, u32)> = None;
    current_terminal_dfs(graph, root, 0, &mut best);
    best.map(|(entry, _, _, _)| entry)
}

fn current_terminal_dfs<C: Coordinate, V: Accumulator, const N: u32>(
    graph: &GvGraph<C, V, N>,
    entry: VSlotPointer,
    depth: u32,
    best: &mut Option<(VSlotPointer, u32, C, u32)>,
) {
    match &graph.vnodes.get(entry.index()).kind {
        VKind::Entry { gnode, .. } => {
            if *gnode == graph.g_root {
                return;
            }
            let node = graph.gnodes.get(gnode.index());
            if !node.is_terminal() {
                return;
            }
            let preferable = best.as_ref().is_none_or(|(_, prior_depth, prior_start, prior_geom)| {
                depth > *prior_depth
                    || (depth == *prior_depth
                        && (node.lo.total_cmp(prior_start).is_lt()
                            || (node.lo.total_cmp(prior_start).is_eq() && node.depth < *prior_geom)))
            });
            if preferable {
                *best = Some((entry, depth, node.lo, node.depth));
            }
        }
        VKind::Structural { children, .. } => {
            for (child, _) in children.iter() {
                current_terminal_dfs(graph, child, depth + 1, best);
            }
        }
    }
}

/// Internal DFS worker for `scan_for_candidates`.
fn scan_dfs<C: Coordinate, V: Accumulator, const N: u32>(
    graph: &GvGraph<C, V, N>,
    v_id: VSlotPointer,
    depth: u32,
    candidates: &mut Vec<VSlotPointer>,
) {
    let node = graph.vnodes.get(v_id.index());
    match &node.kind {
        VKind::Entry { gnode, is_evictable, .. } => {
            if depth > graph.live_depth_evict && *is_evictable && *gnode != graph.g_root {
                candidates.push(v_id);
            }
        }
        VKind::Structural { children, has_evictable } => {
            // Prune: no evictable entries in this subtree.
            if !has_evictable {
                return;
            }
            for i in 0..children.len() {
                let (child_id, _) = children.get(i);
                scan_dfs(graph, child_id, depth + 1, candidates);
            }
        }
    }
}

#[cfg(test)]
mod tests {}
