// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! The `observe()` hot-path: accumulate an observation, propagate
//! sums, split if warranted, and rebalance.
//!
//! Implements §IDEA M-8 (observation flow). This is the primary
//! public mutation entry-point for the `GvGraph`.

use crate::graph::{GvGraph, MutationScope};
use crate::handle::{GSlotPointer, VSlotPointer};
use crate::traits::consistency::policy_permit;
use crate::traits::consistency::private::SealedPolicy;
use crate::traits::{Accumulator, Coordinate, Inspectable, Observation};
use crate::{gtree, rebalance, split, vtree};

#[cfg(test)]
thread_local! {
    pub(crate) static PENDING_BEFORE_BUDGET_EVICTION: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    pub(crate) static SPLIT_HOOK_CAPTURE: std::cell::Cell<Option<(crate::graph::CommitState, u64)>> = const { std::cell::Cell::new(None) };
    pub(crate) static ESTABLISHMENT_SCANS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    pub(crate) static ESTABLISHMENT_MERGED_QUEUE: std::cell::RefCell<Vec<VSlotPointer>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Values and dependency identities staged without changing graph-owned state.
struct PreparedObservation<V> {
    receiver: GSlotPointer,
    prospective_own: V,
    value_v: V,
    old_repair_candidates: Option<Vec<VSlotPointer>>,
}

impl<C: Coordinate, V: Accumulator + Inspectable, const N: u32> GvGraph<C, V, N> {
    fn validate_observation_coordinate(coord: C) -> Result<(), rebalance::RepairFailure> {
        if coord.is_nan() {
            Err(rebalance::RepairFailure::Validation {
                operation: "observe()",
                reason: "coordinate is NaN",
            })
        } else {
            Ok(())
        }
    }

    /// Record an observation of `delta` at coordinate `coord`.
    ///
    /// Pipeline (§IDEA M-8, extended by implementation — see
    /// ADR-M-031 for the full mapping between spec and impl steps):
    ///
    ///  1.    Route to receiver.
    ///  2. a–b. Accumulate into G-node own value, V-entry intensity;
    ///     propagate V-sums; enqueue violations.
    ///  3.    Recompute G-sums upward (ADR-M-012).
    ///  4.    Plateau sum maintenance (`plateau_after_observe`).
    ///  5.    Attempt contour refinement (split).
    ///  6.    Drain violation queue / rebalance (V-I3).
    ///  7.    Dynamic depth control (§IDEA M-7.1, ADR-M-017).
    ///  8.    Budget-guarded eviction (ADR-M-015, ADR-M-018).
    ///  9.    Normalize plateau map — dirty-gated (ADR-M-031).
    /// 10.    P-I4 thatch-hop repair.
    ///
    /// # Panics
    ///
    /// In every build profile, panics before writing if the prospective
    /// own value is unordered or, for a nonnegative domain, below zero.
    /// It also refuses when the prospective whole G total cannot be
    /// represented in production fold order, even if the receiver fits.
    /// Ordered infinity is admitted. Signed graphs admit negative own
    /// values, but nonnegative sampling and governance guarantees do not
    /// apply to them. See ADR-M-033 for the governance limits.
    /// An interrupted commit permanently refuses later mutation under every
    /// value policy. Validation or arithmetic failure before the first graph
    /// write leaves the graph usable. Signed IEEE graphs carry no numerical
    /// governance guard and use native comparison. A required G, V or plateau fold
    /// can panic in every build profile after the first write if an intermediate
    /// is unrepresentable; earlier writes remain and the graph stays interrupted.
    /// An addressability or arena-capacity refusal panics with
    /// `graph allocation refused: <reason>` after arming and leaves the graph interrupted.
    /// Budget eviction can also refuse an unrepresentable absorption deposit
    /// after observation has armed; the graph then stays interrupted.
    /// A finite represented-leaf comparison can panic if its tree is
    /// incoherent or scratch allocation fails; an incomplete finite repair
    /// also panics. An unfinished nonnegative drain at its defensive ceiling
    /// or a structural resolver failure panics with a declared repair message
    /// in every build profile after arming and leaves the graph interrupted. Numerical diagnostic
    /// findings panic in debug builds and are logged in release builds.
    ///
    /// # Examples
    ///
    /// ```
    /// # use torrust_mudlark::{Config, GvGraph};
    /// # let cfg = Config {
    /// #     split_threshold: 5u64,
    /// #     depth_create: 3,
    /// #     depth_evict: 6,
    /// #     budget: None,
    /// #     alpha_relax: 0.75,
    /// #     bounded_eviction: true,
    /// # };
    /// # let mut g = GvGraph::<u64, u64, 8>::new(cfg);
    /// g.observe(42, 10u64);
    /// assert_eq!(g.total_sum(), 10);
    ///
    /// g.observe(42, 5u64);
    /// assert_eq!(g.total_sum(), 15);
    /// ```
    pub fn observe<O: Observation<V>>(&mut self, coord: C, delta: O) {
        let mut scope = MutationScope::new(self);
        scope.observe_inner(coord, delta);
        scope.complete();
    }

    fn audit_after_observe(&self) {
        // The O(n) audit runs in debug builds and when DEBUG tracing is active.
        if cfg!(debug_assertions) || tracing::enabled!(tracing::Level::DEBUG) {
            let remaining = crate::diagnostic::audit_violations(&self.vnodes, &self.violations, "POST-OBSERVE");
            if V::DOMAIN == crate::traits::ValueDomain::NonNegative {
                debug_assert!(remaining.is_empty(), "POST-OBSERVE: residual violations: {remaining:?}");
            }
        }

        #[cfg(feature = "dynamic-contour-tracking")]
        if cfg!(debug_assertions) || tracing::enabled!(tracing::Level::DEBUG) {
            self.debug_assert_plateau_mirror_consistency("POST-OBSERVE");
        }
    }

    fn audit_after_split(&self) {
        if tracing::enabled!(tracing::Level::DEBUG) {
            crate::diagnostic::audit_violations(&self.vnodes, &self.violations, "POST-SPLIT");
        }

        #[cfg(feature = "dynamic-contour-tracking")]
        if cfg!(debug_assertions) || tracing::enabled!(tracing::Level::DEBUG) {
            self.debug_assert_plateau_mirror_consistency("POST-SPLIT");
        }
    }
}

impl<C: Coordinate, V: Accumulator + Inspectable, const N: u32> MutationScope<'_, C, V, N> {
    /// Validate and stage both observation results before the first graph write.
    fn prepare_observation<O: Observation<V>>(
        &mut self,
        receiver: GSlotPointer,
        delta: O,
    ) -> Result<PreparedObservation<V>, rebalance::RepairFailure> {
        let old_own = self.gnodes.get(receiver.index()).own_value();
        let prospective_own = crate::rounding_count::observation(O::ROUNDING_STAGES, || O::accumulate(old_own, delta));
        self.validate_prospective_own(prospective_own)?;
        let receiver_node = self.gnodes.get(receiver.index());
        let child_sum = |id: Option<GSlotPointer>| id.map_or_else(V::zero, |id| self.gnodes.get(id.index()).sum_value());
        let prospective_sum = gtree::checked_fold(prospective_own, child_sum(receiver_node.left), child_sum(receiver_node.right))
            .and_then(|sum| gtree::checked_ancestor_total(&self.gnodes, receiver, sum));
        if prospective_sum.is_none() {
            return Err(rebalance::RepairFailure::Validation {
                operation: "observe()",
                reason: "prospective total is not representable",
            });
        }
        let value_v = crate::rounding_count::observation(O::ROUNDING_STAGES, || O::accumulate(V::zero(), delta));
        let old_repair_candidates = self
            .gnodes
            .get(receiver.index())
            .entry
            .and_then(|entry| rebalance::snapshot_local_repair_candidates(&self.vnodes, entry));
        Ok(PreparedObservation {
            receiver,
            prospective_own,
            value_v,
            old_repair_candidates,
        })
    }

    /// Merge complete finite-governance coverage with already queued candidates.
    fn scan_and_merge_finite_candidates(&mut self) {
        #[cfg(test)]
        ESTABLISHMENT_SCANS.with(|count| count.set(count.get() + 1));
        for candidate in rebalance::find_violated_nodes_for_repair(&self.vnodes) {
            if !self.violations.contains(&candidate) {
                self.violations.push(candidate);
            }
        }
        #[cfg(test)]
        ESTABLISHMENT_MERGED_QUEUE.with(|queue| *queue.borrow_mut() = self.violations.clone());
    }

    /// Establish full finite coverage when this observation removes the last infinity.
    fn scan_newly_finite_candidates(&mut self, prior_entries_finite: bool) {
        if V::DOMAIN == crate::traits::ValueDomain::NonNegative && !prior_entries_finite && self.entries_finite() {
            self.scan_and_merge_finite_candidates();
        }
    }

    /// Drain observation repair with the graph's active creation permission.
    fn rebalance_observation(&mut self) -> Result<Vec<crate::handle::GSlotPointer>, rebalance::RepairFailure> {
        let all_entries_finite = self.entries_finite();
        let admission = self.creation_admission(false);
        let graph = &mut *self.graph;
        let context = rebalance::RepairContext::new(admission, &mut graph.admission_diagnostics, &mut graph.node_count);
        rebalance::rebalance_with_admission(
            &mut graph.vnodes,
            &mut graph.gnodes,
            &mut graph.violations,
            graph.live_depth_evict,
            N,
            all_entries_finite,
            context,
        )
        .map(rebalance::DrainOutcome::into_new_gnodes)
    }

    fn evict_over_soft_limit(&mut self) -> Result<(), rebalance::RepairFailure> {
        if let Some(soft_limit) = self.soft_limit
            && self.node_count as usize > soft_limit
        {
            #[cfg(test)]
            PENDING_BEFORE_BUDGET_EVICTION.with(|pending| {
                let count = match crate::rounding_count::pending() {
                    crate::rounding_count::PendingCount::Count(count) => Some(count),
                    _ => None,
                };
                pending.set(count);
            });
            let stop_at = self.config.bounded_eviction.then_some(self.node_count as usize - soft_limit);
            self.try_check_evictions_within_observe(stop_at)?;
        }
        Ok(())
    }

    /// Commit staged observation values and finish all trailing work under one authority.
    pub fn observe_inner<O: Observation<V>>(&mut self, coord: C, delta: O) {
        self.try_observe_inner(coord, delta)
            .unwrap_or_else(|failure| self.panic_legacy_failure(failure));
    }

    /// Keep a normal pre-write refusal typed until the legacy boundary adapts it.
    pub(crate) fn try_observe_inner<O: Observation<V>>(&mut self, coord: C, delta: O) -> Result<(), rebalance::RepairFailure> {
        GvGraph::<C, V, N>::validate_observation_coordinate(coord)?;
        // 1. Route to receiver.
        let g_id = gtree::route_to_receiver(&self.gnodes, self.g_root, coord, N);
        let _span = tracing::debug_span!("observe", g = g_id.index()).entered();
        let count_scope = crate::rounding_count::Scope::begin();
        let PreparedObservation {
            receiver: g_id,
            prospective_own,
            value_v,
            old_repair_candidates,
        } = self.prepare_observation(g_id, delta)?;
        #[cfg(feature = "dynamic-contour-tracking")]
        let prior_plateaus = self.snapshot_observation_plateaus(g_id);
        let prior_entries_finite = self.entries_finite();

        // 2a. Commit the prepared G-node own value.
        self.arm();
        self.gnodes.get_mut(g_id.index()).set_own_value(prospective_own);
        <V::Consistency as SealedPolicy<V>>::own(policy_permit(), &mut self.consistency_evidence, prospective_own);
        <V::Consistency as SealedPolicy<V>>::observation(
            policy_permit(),
            &mut self.consistency_evidence,
            O::ROUNDING_STAGES,
            value_v,
        );

        // 2b. Commit the V-entry copy and propagate V-sums.
        if let Some(entry_id) = self.gnodes.get(g_id.index()).entry {
            let old_entry = self.vnodes.get(entry_id.index()).intensity_value();
            <V::Consistency as SealedPolicy<V>>::entry_change(
                policy_permit(),
                &mut self.consistency_evidence,
                Some(old_entry),
                Some(prospective_own),
            );
            let own_pair = self.gnodes.get(g_id.index()).own_pair();
            let v = self.vnodes.get_mut(entry_id.index());
            // The entry is the represented copy of this G-node's own value.
            // Commit the validated result once so both leaves stay identical.
            v.set_intensity_pair(own_pair);
            vtree::update_parent_cached_intensity(&mut self.vnodes, entry_id, prospective_own);
            #[cfg(test)]
            crate::graph_budget::panic_before_v_propagation();
            vtree::propagate_v_sums(&mut self.vnodes, entry_id);

            // 2b (cont). Violation check — enqueue entry and all
            //    structural ancestors whose intensity increased via
            //    propagation.  The spec's step 6 (rebalance) finds
            //    violated nodes; our queue must push eagerly.
            //    Cost: O(depth_v), matching propagate_v_sums.
            let graph = &mut *self.graph;
            rebalance::push_changed_path_violations(&graph.vnodes, entry_id, &mut graph.violations);
            // A lowered entry weakens uncle shields under every
            // nonnegative policy, including exact arithmetic.
            if V::DOMAIN == crate::traits::ValueDomain::NonNegative && prospective_own < old_entry {
                rebalance::push_leaf_removal_violations(&graph.vnodes, entry_id, &mut graph.violations);
            }
            if let Some(old) = &old_repair_candidates {
                rebalance::enqueue_local_repair_candidates(&graph.vnodes, old, &mut graph.violations);
            }
            #[cfg(test)]
            if V::DOMAIN == crate::traits::ValueDomain::NonNegative {
                match prospective_own.partial_cmp(&old_entry) {
                    Some(std::cmp::Ordering::Greater) => rebalance::note_queue_event("ordinary raise"),
                    Some(std::cmp::Ordering::Less) => rebalance::note_queue_event("ordinary lower"),
                    _ => {}
                }
            }
        }

        // 3. Recompute G-sums from receiver to root (ADR-M-012).
        gtree::recompute_g_sums(&mut self.gnodes, g_id)?;

        // 4. Replace captured plateau contributions or refold current bases.
        // A panic here is armed trailing work and leaves the graph interrupted.
        #[cfg(feature = "dynamic-contour-tracking")]
        self.plateau_after_observe(g_id, prior_plateaus);

        // 5. Attempt split.
        split::try_attempt_split(self, g_id)?;

        self.audit_after_split();

        #[cfg(test)]
        if crate::graph_budget::PANIC_BEFORE_REBALANCE.with(|flag| flag.replace(false)) {
            SPLIT_HOOK_CAPTURE.with(|capture| capture.set(Some((self.commit_state, self.structural_mutation_counts.splits))));
            panic!("interrupted before rebalance");
        }

        // 6. A custom observation can turn the last infinite entry finite.
        // Establish complete finite-governance coverage before publishing
        // that state; ordinary already-finite observations keep local queues.
        self.scan_newly_finite_candidates(prior_entries_finite);
        // Drain violation queue.
        let new_gnodes = self.rebalance_observation()?;
        if !new_gnodes.is_empty() {
            self.handle_legacy_promotes(&new_gnodes);
            self.repair_p_i4();
        }

        #[cfg(feature = "dynamic-contour-tracking")]
        if cfg!(debug_assertions) || tracing::enabled!(tracing::Level::DEBUG) {
            self.debug_assert_plateau_mirror_consistency("POST-REBALANCE");
        }

        // Checked limits maintain the current target after each repair;
        // public legacy construction retains its depth-gated reserve path.
        if let Some(target) = self.checked_maintenance_target() {
            self.try_maintain_to(target, false)?;
        } else {
            self.adjust_depth_gates();
            self.evict_over_soft_limit()?;
        }

        // 9. [ADR-M-031] Normalize plateau map — gated behind dirty
        //    flag so it's O(1) no-op for simple observations that
        //    don't trigger structural changes (splits / promotes).
        //    Sorted placement (Phases 2a/2b) reduces frequency;
        //    remaining cross-step interactions within observe()
        //    still need normalize when structural changes occur.
        self.normalize_plateaus();

        #[cfg(feature = "dynamic-contour-tracking")]
        if cfg!(debug_assertions) || tracing::enabled!(tracing::Level::DEBUG) {
            self.debug_check_plateau_sums("POST-NORMALIZE");
        }

        // 10. Re-run P-I4 repair — normalization may re-key basis
        //     elements, re-introducing thatch-hop violations.
        self.repair_p_i4();

        self.audit_after_observe();
        <V::Consistency as SealedPolicy<V>>::record(policy_permit(), &mut self.consistency_evidence, count_scope.finish());
        Ok(())
    }
}

#[cfg(test)]
mod tests {}
