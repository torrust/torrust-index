// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! `decay()` — subband-adaptive temporal filter on the G-V Graph.
//!
//! Implements §IDEA M-14, §API M-6.8, ADR-M-024.
//!
//! The G-V Tree is a spatiotemporal filter bank with three stages:
//! analysis (G-Tree splitting), processing (decay), and synthesis
//! (PEWEI reconstruction). `decay()` is the processing stage.
//!
//! Three parameters control the temporal filter shape:
//! - **root** — which G-subtree to decay.
//! - **attenuation** — base decay factor at the midpoint depth.
//! - **q** — selectivity in `[0, 1]`. 0 = uniform, >0 = selective.
//!
//! The per-depth factor within the target subtree:
//!
//! $$\ln\lambda(d) = \ln(\text{att}) \cdot (1 + q \cdot (2d_\text{local}/D - 1))$$

use std::collections::HashMap;

use crate::graph::{GvGraph, MutationScope};
use crate::handle::{GNodeId, GSlotPointer};
use crate::traits::consistency::policy_permit;
use crate::traits::consistency::private::SealedPolicy;
use crate::traits::{Accumulator, Attenuatable, Coordinate, Inspectable};
use crate::{gtree, rebalance, vtree};

const INVALID_ATTENUATION_REASON: &str = "attenuation must be >= 0 and not NaN";
const INVALID_SELECTIVITY_REASON: &str = "q must be in [0.0, 1.0] and not NaN";

/// Ordered validated own values carried into the commit pass unchanged.
struct PreparedDecay<V> {
    order: Vec<GSlotPointer>,
    staged: Vec<(GSlotPointer, V)>,
}

impl<C: Coordinate, V: Accumulator + Attenuatable + Inspectable, const N: u32> GvGraph<C, V, N> {
    /// Apply temporal decay to a G-subtree.
    ///
    /// - `root`: G-node whose subtree is decayed. Use `g_root()` for
    ///   the entire tree.
    /// - `attenuation`: base decay factor, applied at the midpoint
    ///   depth of the subtree. Values in `(0, 1)` cause exponential
    ///   decay. Values above `1.0` amplify. `0.0` annihilates
    ///   (§THEORY M-7.3): at `q < 1` the entire subtree is zeroed;
    ///   at `q = 1` the `0^0 = 1` convention preserves the root
    ///   while zeroing all descendants (detail flush).
    /// - `q`: selectivity in `[0, 1]`.
    ///   - `0.0` = uniform: all subbands decay at the same rate.
    ///   - `> 0.0` = selective: coarse persists, fine fades faster.
    ///   - `1.0` = maximum: subtree root receives a factor of one and
    ///     deepest terminals decay at `attenuation²`. Integer root values
    ///     above the exact `f64` range can still round during conversion.
    ///
    /// # Panics
    ///
    /// - `root` is not live (freed arena slot or stale generation).
    /// - `attenuation < 0.0` or `attenuation.is_nan()`.
    /// - `q < 0.0`, `q > 1.0`, or `q.is_nan()`.
    /// - The staged own values produce an unrepresentable whole G total.
    /// - A required G, V or plateau fold after the first write has an unrepresentable
    ///   intermediate. Earlier writes remain and the graph stays interrupted.
    /// - An interrupted commit permanently refuses later mutation under every
    ///   value policy, including a factor-one call. Invalid parameters or
    ///   staged own values refuse before the first graph write. Signed IEEE
    ///   graphs carry no numerical governance guard. A finite represented-leaf
    ///   comparison cannot inspect its tree or allocate scratch storage,
    ///   or a finite repair is incomplete. An unfinished nonnegative drain at
    ///   its defensive ceiling or structural resolver failure panics with a
    ///   declared repair message in every build profile after arming and leaves the graph interrupted.
    ///   Numerical diagnostic findings panic in debug builds
    ///   and are logged in release builds.
    ///
    /// # Cost
    ///
    /// - Uniform ($q = 0$): $O(S + V + K \log K)$ with trailing
    ///   rebalance ($K$ typically zero for float types).
    /// - Selective ($q > 0$): $O(S + V + K \log K)$ with per-depth
    ///   factors and trailing rebalance.
    ///
    /// # Invariants
    ///
    /// G-I1 (summation) and V-I1 (structural sum) are restored.
    /// V-I3 (max-uncle) is restored via rebalance when needed.
    /// Complete decay includes required budget maintenance: restored nodes above
    /// the committed operating target can be removed before ready publication.
    /// Scaling alone preserves topology (ADR-M-024).
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{GraphOwner, SplitThreshold, CreationDepth, AddressableCapacity, NodeBudget};
    /// # use torrust_mudlark::{CheckedConfig, GvGraph};
    /// # let cfg = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(5u64).unwrap(), CreationDepth::new(3), None, None).unwrap();
    /// # let mut g = GraphOwner::<u64, u64, 8>::from_checked(cfg);
    /// g.observe(42, 100u64).unwrap();
    /// let before = g.ready().unwrap().total_sum();
    ///
    /// // Uniform half-life decay (q = 0).
    /// let root = g.ready().unwrap().g_root();
    /// g.decay(root, 0.5, 0.0).unwrap();
    /// assert!(g.ready().unwrap().total_sum() < before);
    /// ```
    #[cfg(test)]
    pub(crate) fn decay(&mut self, root: GNodeId, attenuation: f64, q: f64) {
        let mut scope = MutationScope::new(self);
        scope.decay_inner(root, attenuation, q);
        scope.complete();
    }

    // ── Uniform path (q = 0) ────────────────────────────────────

    /// Stage each uniform own value once and validate the resulting whole
    /// graph before commitment. Stored sums are refolded from committed own
    /// values because integer attenuation can truncate each node differently.
    fn prepare_decay_uniform(&self, root: GSlotPointer, att: f64) -> PreparedDecay<V> {
        // 1. DFS walk: collect affected nodes in pre-order.
        //    Do NOT scale g.sum directly — integer truncation means
        //    floor(sum*λ) ≠ floor(own*λ) + floor(child.sum*λ).
        let mut order = Vec::new();
        let mut stack = vec![root];
        while let Some(gid) = stack.pop() {
            order.push(gid);

            // Push children.
            let g = self.gnodes.get(gid.index());
            if let Some(left) = g.left {
                stack.push(left);
            }
            if let Some(right) = g.right {
                stack.push(right);
            }
        }

        let staged: Vec<_> = order
            .iter()
            .map(|&gid| {
                let own = self.gnodes.get(gid.index()).own_value().attenuate(att);
                (gid, own)
            })
            .collect();
        PreparedDecay { order, staged }
    }

    /// Validate the prospective G fold without altering stored values or evidence.
    fn checked_decay_total(&self, root: GSlotPointer, prepared: &PreparedDecay<V>) -> Option<V> {
        let mut sums = HashMap::with_capacity(prepared.order.len());
        for &(id, own) in prepared.staged.iter().rev() {
            let node = self.gnodes.get(id.index());
            let child_sum =
                |child: Option<GSlotPointer>| child.map_or_else(|| Some(V::zero()), |child| sums.get(&child).copied());
            let sum = gtree::checked_fold(own, child_sum(node.left)?, child_sum(node.right)?)?;
            sums.insert(id, sum);
        }
        gtree::checked_ancestor_total(&self.gnodes, root, *sums.get(&root)?)
    }

    /// Commit the staged uniform values without reevaluating attenuation.
    fn commit_decay_uniform(
        &mut self,
        root: GSlotPointer,
        is_global: bool,
        prepared: PreparedDecay<V>,
    ) -> Result<(), crate::rebalance::RepairFailure> {
        let PreparedDecay { order, staged } = prepared;
        for &(gid, own) in &staged {
            let node = self.gnodes.get_mut(gid.index());
            node.set_own_value(own);
            <V::Consistency as SealedPolicy<V>>::own(policy_permit(), &mut self.consistency_evidence, own);
            if let Some(entry) = node.entry {
                let old_entry = self.vnodes.get(entry.index()).intensity_value();
                <V::Consistency as SealedPolicy<V>>::entry_change(
                    policy_permit(),
                    &mut self.consistency_evidence,
                    Some(old_entry),
                    Some(own),
                );
                let own_pair = node.own_pair();
                self.vnodes.get_mut(entry.index()).set_intensity_pair(own_pair);
            }
        }

        // 2. Recompute g.sum bottom-up within subtree.
        gtree::recompute_g_sums_subtree(&mut self.gnodes, &order)?;

        // 3. Fix G-sums above the subtree.
        if !is_global && let Some(parent) = self.gnodes.get(root.index()).parent {
            gtree::recompute_g_sums(&mut self.gnodes, parent)?;
        }

        // 3. Recompute all V-structural intensities bottom-up.
        if let Some(v_root) = self.v_root {
            vtree::recompute_all_v_intensities(&mut self.vnodes, v_root);
        }

        // 4. V-I3 handling.
        //    Even for global uniform, integer truncation can cause
        //    cumulative drift that breaks V-I3 after repeated decays.
        //    Always detect and rebalance. The scan visits every V-node;
        //    uncertain IEEE comparisons also traverse represented leaves.
        self.violations = rebalance::find_violated_nodes_for_repair(&self.vnodes);
        let all_entries_finite = self.entries_finite();
        let admission = self.creation_admission(false);
        let new_gnodes = rebalance::rebalance_with_admission(
            &mut self.vnodes,
            &mut self.gnodes,
            &mut self.violations,
            0,
            N,
            all_entries_finite,
            rebalance::RepairContext::new(admission, &mut self.mutation_diagnostics.admission, &mut self.node_count),
        )?
        .into_new_gnodes();
        if !new_gnodes.is_empty() {
            self.handle_legacy_promotes(&new_gnodes);
        }

        // 5. Plateau sum recomputation (no-op without `plateau` feature).
        self.plateau_recompute_sums("DECAY-UNIFORM");

        // 6. Normalize plateaus after sum changes.
        // ADR-M-031 Phase 4: mark dirty so normalize runs.
        #[cfg(feature = "dynamic-contour-tracking")]
        {
            self.plateaus_dirty = true;
        }
        self.normalize_plateaus();

        // 7. Re-run P-I4 repair after normalization.
        self.repair_p_i4();

        #[cfg(feature = "dynamic-contour-tracking")]
        if cfg!(debug_assertions) || tracing::enabled!(tracing::Level::DEBUG) {
            self.debug_assert_plateau_mirror_consistency("POST-DECAY-UNIFORM");
        }
        Ok(())
    }

    // ── Selective path (q > 0) ──────────────────────────────────

    /// Per-depth factor table, bottom-up G-sum recompute, trailing
    /// rebalance.
    ///
    /// # Implementation note (ADR-M-038)
    ///
    /// The depth range for the factor table is derived from the
    /// *actual* maximum G-tree depth within the subtree. Geometric
    /// depth is bounded by N for integer and float coordinates.
    /// Stage and validate each selective result without graph-owned writes.
    fn prepare_decay_selective(&self, root: GSlotPointer, att: f64, q: f64) -> PreparedDecay<V> {
        let d_root = self.gnode_depth(root);

        // 1. DFS pass 1: collect nodes in pre-order and find the
        //    actual maximum G-tree depth within the subtree
        //    (ADR-M-038 §DC-038-1).
        let mut order = Vec::new();
        let mut max_depth = d_root;
        {
            let mut stack = vec![root];
            while let Some(gid) = stack.pop() {
                order.push(gid);
                let depth = self.gnode_depth(gid);
                if depth > max_depth {
                    max_depth = depth;
                }
                let g = self.gnodes.get(gid.index());
                if let Some(left) = g.left {
                    stack.push(left);
                }
                if let Some(right) = g.right {
                    stack.push(right);
                }
            }
        }
        let depth_range = max_depth - d_root;

        // 2. Precompute per-depth factor table.
        //    factors[d_local] = att^(1 + q * (2*d_local/D - 1))
        //
        //    At att = 0 (annihilation, §THEORY M-7.3) the ln-based
        //    formula is undefined (ln 0 = -∞). We compute 0^exponent
        //    directly, using the convention 0^0 = 1 (detail flush).
        #[allow(clippy::float_cmp)] // Intentional exact comparison for the att=0/inf branches.
        let factors: Vec<f64> = if att == 0.0 {
            // Annihilation (§THEORY M-7.3): 0^exponent, using 0^0 = 1.
            (0..=depth_range)
                .map(|d_local| {
                    let exponent = if depth_range == 0 {
                        1.0 // Single node: 0^1 = 0.
                    } else {
                        let t = 2.0 * f64::from(d_local) / f64::from(depth_range) - 1.0;
                        q.mul_add(t, 1.0)
                    };
                    if exponent == 0.0 { 1.0 } else { 0.0 }
                })
                .collect()
        } else if att.is_infinite() {
            // Infinite amplification: ∞^exponent, using ∞^0 = 1.
            // Mirror of annihilation — the ln-based formula is
            // undefined (ln ∞ = ∞, and ∞ * 0 = NaN in IEEE 754),
            // so we compute ∞^exponent directly.
            (0..=depth_range)
                .map(|d_local| {
                    let exponent = if depth_range == 0 {
                        1.0
                    } else {
                        let t = 2.0 * f64::from(d_local) / f64::from(depth_range) - 1.0;
                        q.mul_add(t, 1.0)
                    };
                    if exponent == 0.0 {
                        1.0
                    } else if exponent > 0.0 {
                        f64::INFINITY
                    } else {
                        0.0
                    }
                })
                .collect()
        } else {
            let ln_att = att.ln();
            (0..=depth_range)
                .map(|d_local| {
                    let t = if depth_range == 0 {
                        0.0
                    } else {
                        2.0 * f64::from(d_local) / f64::from(depth_range) - 1.0
                    };
                    (ln_att * q.mul_add(t, 1.0)).exp()
                })
                .collect()
        };

        // 3. Stage and validate all own values before committing any of them.
        let staged: Vec<_> = order
            .iter()
            .map(|&gid| {
                let d_local = self.gnode_depth(gid) - d_root;
                let factor = factors[d_local as usize];
                let new_own = self.gnodes.get(gid.index()).own_value().attenuate(factor);
                (gid, new_own)
            })
            .collect();
        PreparedDecay { order, staged }
    }

    /// Commit the staged selective values without reevaluating attenuation.
    #[allow(clippy::too_many_lines)]
    fn commit_decay_selective(
        &mut self,
        root: GSlotPointer,
        is_global: bool,
        prepared: PreparedDecay<V>,
    ) -> Result<(), crate::rebalance::RepairFailure> {
        let PreparedDecay { order, staged } = prepared;
        for &(gid, new_own) in &staged {
            self.gnodes.get_mut(gid.index()).set_own_value(new_own);
            <V::Consistency as SealedPolicy<V>>::own(policy_permit(), &mut self.consistency_evidence, new_own);
        }

        // 4. Recompute g.sum bottom-up within subtree.
        gtree::recompute_g_sums_subtree(&mut self.gnodes, &order)?;

        // 5. Propagate G-sums above the subtree.
        if !is_global && let Some(parent) = self.gnodes.get(root.index()).parent {
            gtree::recompute_g_sums(&mut self.gnodes, parent)?;
        }

        // 6. Sync V-entry intensities from g.own.
        for &gid in &order {
            let g = self.gnodes.get(gid.index());
            if let Some(v_id) = g.entry {
                let own = g.own_value();
                let old_entry = self.vnodes.get(v_id.index()).intensity_value();
                <V::Consistency as SealedPolicy<V>>::entry_change(
                    policy_permit(),
                    &mut self.consistency_evidence,
                    Some(old_entry),
                    Some(own),
                );
                let own_pair = g.own_pair();
                self.vnodes.get_mut(v_id.index()).set_intensity_pair(own_pair);
            }
        }

        // 7. Recompute all V-structural intensities bottom-up.
        if let Some(v_root) = self.v_root {
            vtree::recompute_all_v_intensities(&mut self.vnodes, v_root);
        }

        // 8. Detect V-I3 violations and rebalance.
        //    Selective decay changes relative ordering within the subtree,
        //    so rebalance is always needed (even for global).
        let _ = is_global; // Both paths rebalance for selective.
        self.violations = rebalance::find_violated_nodes_for_repair(&self.vnodes);
        let all_entries_finite = self.entries_finite();
        let admission = self.creation_admission(false);
        let new_gnodes = rebalance::rebalance_with_admission(
            &mut self.vnodes,
            &mut self.gnodes,
            &mut self.violations,
            0,
            N,
            all_entries_finite,
            rebalance::RepairContext::new(admission, &mut self.mutation_diagnostics.admission, &mut self.node_count),
        )?
        .into_new_gnodes();
        if !new_gnodes.is_empty() {
            self.handle_legacy_promotes(&new_gnodes);
        }

        // 9. Plateau sum recomputation (no-op without `plateau` feature).
        self.plateau_recompute_sums("DECAY-SELECTIVE");

        // 10. Normalize plateaus after sum changes.
        // ADR-M-031 Phase 4: mark dirty so normalize runs.
        #[cfg(feature = "dynamic-contour-tracking")]
        {
            self.plateaus_dirty = true;
        }
        self.normalize_plateaus();

        // 11. Re-run P-I4 repair after normalization.
        self.repair_p_i4();

        #[cfg(feature = "dynamic-contour-tracking")]
        if cfg!(debug_assertions) || tracing::enabled!(tracing::Level::DEBUG) {
            self.debug_assert_plateau_mirror_consistency("POST-DECAY-SELECTIVE");
        }
        Ok(())
    }
}

impl<C: Coordinate, V: Accumulator + Attenuatable + Inspectable, const N: u32> MutationScope<'_, C, V, N> {
    #[cfg(test)]
    fn decay_inner(&mut self, root: GNodeId, attenuation: f64, q: f64) {
        match self.try_decay_inner(root, attenuation, q) {
            Ok(()) => {}
            Err(crate::rebalance::RepairFailure::Validation {
                operation: "decay",
                reason,
            }) if reason == INVALID_ATTENUATION_REASON => {
                panic!("decay: {INVALID_ATTENUATION_REASON}, got {attenuation}")
            }
            Err(crate::rebalance::RepairFailure::Validation {
                operation: "decay",
                reason,
            }) if reason == INVALID_SELECTIVITY_REASON => panic!("decay: {INVALID_SELECTIVITY_REASON}, got {q}"),
            Err(failure) => self.panic_legacy_failure(failure),
        }
    }

    /// Retain ordinary validation refusals before the first decay write.
    pub(crate) fn try_decay_inner(
        &mut self,
        root: GNodeId,
        attenuation: f64,
        q: f64,
    ) -> Result<(), crate::rebalance::RepairFailure> {
        let _span = tracing::debug_span!(
            "decay",
            root_index = root.index(),
            root_generation = root.generation(),
            attenuation,
            q,
        )
        .entered();

        let root: GSlotPointer = self.resolve_gnode_id(root, "decay").unwrap_or_else(|| {
            panic!(
                "decay: root handle (index {}, generation {}) does not refer to a live G-node",
                root.index(),
                root.generation()
            )
        });

        // ── Validation ──────────────────────────────────────────
        if attenuation < 0.0 || attenuation.is_nan() {
            return Err(crate::rebalance::RepairFailure::Validation {
                operation: "decay",
                reason: INVALID_ATTENUATION_REASON,
            });
        }
        if !(0.0..=1.0).contains(&q) || q.is_nan() {
            return Err(crate::rebalance::RepairFailure::Validation {
                operation: "decay",
                reason: INVALID_SELECTIVITY_REASON,
            });
        }

        // No-op: factor of exactly 1.0 changes nothing.
        #[allow(clippy::float_cmp)] // Intentional exact comparison for the no-op case.
        if attenuation == 1.0 {
            return Ok(());
        }

        let count_scope = crate::rounding_count::Scope::begin();

        let is_global = root == self.g_root;

        let _span = tracing::debug_span!("decay", root = root.index(), attenuation, q,).entered();

        if q == 0.0 {
            let _span = tracing::debug_span!("decay_uniform", root = root.index(), att = attenuation, is_global).entered();
            let prepared = self.prepare_decay_uniform(root, attenuation);
            for &(_, own) in &prepared.staged {
                self.validate_prospective_own(own)?;
            }
            if self.checked_decay_total(root, &prepared).is_none() {
                return Err(crate::rebalance::RepairFailure::Validation {
                    operation: "decay",
                    reason: "prospective total is not representable",
                });
            }
            self.arm();
            self.commit_decay_uniform(root, is_global, prepared)?;
        } else {
            let _span = tracing::debug_span!("decay_selective", root = root.index(), att = attenuation, q, is_global).entered();
            let prepared = self.prepare_decay_selective(root, attenuation, q);
            for &(_, own) in &prepared.staged {
                self.validate_prospective_own(own)?;
            }
            if self.checked_decay_total(root, &prepared).is_none() {
                return Err(crate::rebalance::RepairFailure::Validation {
                    operation: "decay",
                    reason: "prospective total is not representable",
                });
            }
            self.arm();
            self.commit_decay_selective(root, is_global, prepared)?;
        }
        if let Some(target) = self.checked_maintenance_target() {
            self.try_maintain_to(target, false)?;
        }
        <V::Consistency as SealedPolicy<V>>::record(policy_permit(), &mut self.consistency_evidence, count_scope.finish());
        if !<V::Consistency as SealedPolicy<V>>::needs_restoration_scan(policy_permit()) {
            return Ok(());
        }
        let own_ok = self
            .gnodes
            .iter_occupied()
            .all(|(_, node)| node.own_value().to_f64_approx().is_finite() && node.own_value() >= V::zero());
        let g_ok = self
            .gnodes
            .iter_occupied()
            .all(|(_, node)| node.sum_value().to_f64_approx().is_finite());
        let v_ok = self
            .vnodes
            .iter_occupied()
            .all(|(_, node)| node.intensity_value().to_f64_approx().is_finite());
        #[cfg(feature = "dynamic-contour-tracking")]
        let plateau_ok = self.plateaus.values().all(|plateau| plateau.sum.to_f64_approx().is_finite());
        #[cfg(not(feature = "dynamic-contour-tracking"))]
        let plateau_ok = true;
        <V::Consistency as SealedPolicy<V>>::restore_plateau(
            policy_permit(),
            &mut self.consistency_evidence,
            own_ok && g_ok && v_ok && plateau_ok,
        );
        Ok(())
    }
}

// ── Tests ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {}
