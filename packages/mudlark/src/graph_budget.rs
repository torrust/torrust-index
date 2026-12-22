// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Checked limit publication and current-terminal maintenance for `GvGraph`.
//!
//! Extracted from `graph.rs` per ADR-M-030 Phase E.
//! See ADR-M-015 (eviction scan), ADR-M-017 (dynamic depth control),
//! ADR-M-018 (hard budget guarantee).

use crate::graph::{GvGraph, MutationScope};
use crate::handle::GSlotPointer;
use crate::traits::consistency::policy_permit;
use crate::traits::consistency::private::SealedPolicy;
use crate::traits::{Accumulator, Coordinate, Inspectable};
use crate::{evict, rebalance};

#[cfg(test)]
type LimitInputsSnapshot = (Option<u32>, Option<u32>, Option<u32>);

/// Committed inputs carried into repair so a refusal at the restoration
/// decision uses the same event shape as split and maintenance events.
#[derive(Clone, Copy)]
pub struct BudgetTrace {
    explicit: Option<crate::config::NodeBudget>,
    policy: Option<crate::config::PolicyLimit>,
    effective: Option<crate::config::NodeBudget>,
    source: crate::config::LimitSource,
    target: Option<u32>,
}

impl BudgetTrace {
    pub const fn from_limits(limits: &crate::config::LimitState) -> Self {
        Self {
            explicit: limits.explicit(),
            policy: limits.policy(),
            effective: limits.effective(),
            source: limits.source(),
            target: limits.soft_target(),
        }
    }

    pub(crate) fn emit(self, phase: &'static str, outcome: &'static str, current_count: u32, target: Option<u32>) {
        let target = target.or(self.target);
        tracing::debug!(
            phase,
            outcome,
            explicit = ?self.explicit,
            policy = ?self.policy,
            effective = ?self.effective,
            source = ?self.source,
            current_count,
            target,
            "checked budget",
        );
    }
}

#[cfg(test)]
thread_local! {
    pub(crate) static PANIC_BEFORE_REBALANCE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(crate) static PANIC_BEFORE_V_PROPAGATION: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(crate) static MAINTENANCE_SELECTIONS: std::cell::RefCell<Vec<(u32, crate::handle::VSlotPointer)>> = const { std::cell::RefCell::new(Vec::new()) };
    pub(crate) static PENDING_DURING_CHECKED_MAINTENANCE: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    pub(crate) static LIMITS_DURING_CHECKED_MAINTENANCE: std::cell::Cell<Option<LimitInputsSnapshot>> = const { std::cell::Cell::new(None) };
    pub(crate) static PANIC_BEFORE_LIMIT_PUBLICATION: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(crate) static PANIC_AFTER_LIMIT_PUBLICATION: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub fn panic_before_v_propagation() {
    assert!(
        !PANIC_BEFORE_V_PROPAGATION.with(|flag| flag.replace(false)),
        "interrupted before V propagation"
    );
}

impl<C: Coordinate, V: Accumulator + Inspectable, const N: u32> GvGraph<C, V, N> {
    /// Validate and publish one checked limit transition for test callers.
    ///
    /// The outer result is a pre-write checked-value refusal. The inner result
    /// is a graph failure classified by the common scope's commit state.
    /// Maintenance runs with the old committed ceiling, and its count frame
    /// ends before the new metadata is installed.
    ///
    /// # Panics
    ///
    /// Panics only when a test requests interruption on either side of the
    /// metadata assignment.
    #[cfg(test)]
    pub(crate) fn try_change_checked_limits(
        &mut self,
        request: crate::config::LimitRequest,
    ) -> Result<Result<bool, rebalance::RepairFailure>, crate::config::ConfigError> {
        let mut scope = match MutationScope::try_new(self) {
            Ok(scope) => scope,
            Err(failure) => return Ok(Err(failure)),
        };
        let result = scope.try_change_checked_limits(request);
        if matches!(result, Ok(Ok(_))) {
            scope.complete();
        }
        result.map(|outcome| outcome.map(|(changed, _)| changed))
    }

    /// Report a checked-budget event with the committed inputs.
    pub(crate) fn trace_checked_budget(&self, phase: &'static str, outcome: &'static str, target: Option<u32>) {
        BudgetTrace::from_limits(&self.committed_limits).emit(phase, outcome, self.gnodes.count(), target);
    }
}

impl<C: Coordinate, V: Accumulator + Inspectable, const N: u32> MutationScope<'_, C, V, N> {
    /// Validate a prospective tuple, finish required maintenance, then publish it.
    /// The caller owns ready publication and classifies failures from this scope's arm state.
    pub(crate) fn try_change_checked_limits(
        &mut self,
        request: crate::config::LimitRequest,
    ) -> Result<Result<(bool, u32), rebalance::RepairFailure>, crate::config::ConfigError> {
        let committed = &self.committed_limits;
        let transition = match committed.transition(request) {
            Ok(transition) => transition,
            Err(refusal) => {
                self.trace_checked_budget("setter", "validation_refused", None);
                return Err(refusal);
            }
        };
        if !transition.changed() {
            self.trace_checked_budget("setter", "unchanged", None);
            return Ok(Ok((false, 0)));
        }
        let removed = if let Some(target) = transition.maintenance_target() {
            match self.try_maintain_to(target, true) {
                Ok(removed) => removed,
                Err(failure) => {
                    self.trace_checked_budget("setter", "repair_refused", Some(target));
                    return Ok(Err(failure));
                }
            }
        } else {
            0
        };
        let Ok(next) = transition.publish(self.gnodes.count()) else {
            self.trace_checked_budget("setter", "target_unmet", None);
            return Ok(Err(rebalance::RepairFailure::Structural("prospective limit target not met")));
        };
        self.arm();
        #[cfg(test)]
        assert!(
            !PANIC_BEFORE_LIMIT_PUBLICATION.with(|flag| flag.replace(false)),
            "interrupted before limit publication"
        );
        self.committed_limits = std::sync::Arc::new(next);
        #[cfg(test)]
        assert!(
            !PANIC_AFTER_LIMIT_PUBLICATION.with(|flag| flag.replace(false)),
            "interrupted after limit publication"
        );
        self.trace_checked_budget("setter", "published", None);
        Ok(Ok((true, removed)))
    }
}

impl<C: Coordinate, V: Accumulator + Inspectable, const N: u32> GvGraph<C, V, N> {
    /// Handle new G-nodes created by `legacy_promote` during rebalance.
    ///
    /// For each new G-node:
    /// 1. Credit legacy bookkeeping; checked graphs counted at allocation.
    /// 2. The parent G-node transitioned semi-internal → internal.
    ///    Remove it from the plateau basis (if present) and place the
    ///    new terminal child at the appropriate depth.
    ///
    /// ADR-M-031: all removals are performed first, then all collected
    /// elements are sorted by `BasisEdge` and placed left-to-right
    /// in a single batch.  This prevents cross-promote ordering
    /// issues when multiple legacy promotes occur in one `observe()`.
    pub(crate) fn handle_legacy_promotes(&mut self, new_gnodes: &[GSlotPointer]) {
        for &_new_gid in new_gnodes {
            self.mutation_diagnostics
                .structural
                .record_restoration(&mut self.mutation_diagnostics.admission);
            // Legacy promote creates a new terminal child and transitions
            // its parent from semi-internal → internal.  The parent was
            // not a terminal, so net terminal change = +1.
            self.terminal_count += 1;
        }
        self.plateau_after_legacy_promotes_batched(new_gnodes);
    }
}

impl<C: Coordinate, V: Accumulator + Inspectable, const N: u32> MutationScope<'_, C, V, N> {
    /// Remove current terminals until the committed target is met, repairing
    /// after every removal so the next selection sees the resulting topology.
    /// With plain count and successful noncreating repair, this removes exactly
    /// `max(0, n_entry - target)` nodes. Each selection visits at most `2n-1`
    /// V nodes, so `k` removals use `O(k*n)` selection work; repair is extra.
    /// An ordinary observation starting with `n0 <= target` can add at most
    /// `S0 + 2` G nodes before maintenance, where `S0 <= n0 - 1` is its initial
    /// semi-internal population. Thus its peak is at most `2*target + 1`,
    /// within the committed ceiling. Maintenance itself creates no G nodes;
    /// this interval bound does not apply to a later policy contraction.
    /// A successful limited boundary has terminal depth at most `target - 1`
    /// because each ancestor on that path is a distinct live G node.
    pub(crate) fn try_maintain_to(&mut self, target: u32, own_count: bool) -> Result<u32, rebalance::RepairFailure> {
        let count_scope = own_count.then(crate::rounding_count::Scope::begin);
        #[cfg(test)]
        LIMITS_DURING_CHECKED_MAINTENANCE.with(|snapshot| {
            snapshot.set(Some({
                let limits = &self.committed_limits;
                (
                    limits.explicit().map(crate::config::NodeBudget::ceiling),
                    limits.effective().map(crate::config::NodeBudget::ceiling),
                    limits.policy().map(crate::config::PolicyLimit::value),
                )
            }));
        });
        #[cfg(test)]
        PENDING_DURING_CHECKED_MAINTENANCE.with(|pending| {
            let count = match crate::rounding_count::pending() {
                crate::rounding_count::PendingCount::Count(count) => Some(count),
                _ => None,
            };
            pending.set(count);
        });
        self.maintenance_active = true;
        self.trace_checked_budget("maintenance", "entered", Some(target));
        let result = (|| {
            let mut removed = 0;
            while self.gnodes.count() > target {
                let entry = evict::current_terminal(self).ok_or(rebalance::RepairFailure::Structural(
                    "no non-root terminal above maintenance target",
                ))?;
                #[cfg(test)]
                MAINTENANCE_SELECTIONS.with(|selections| selections.borrow_mut().push((self.gnodes.count(), entry)));
                evict::try_evict_tip(self, entry)?;
                removed += 1;
                self.try_finish_eviction_repair(true)?;
            }
            // A queue may be pending even when no removal is required.
            self.try_finish_eviction_repair(false)?;
            Ok(removed)
        })();
        self.maintenance_active = false;
        if let (Ok(_), Some(scope)) = (&result, count_scope) {
            self.arm();
            <V::Consistency as SealedPolicy<V>>::record(policy_permit(), &mut self.consistency_evidence, scope.finish());
        }
        self.trace_checked_budget(
            "maintenance",
            if result.is_ok() { "completed" } else { "refused" },
            Some(target),
        );
        result
    }

    /// Complete the queued work of one removal or an already-pending queue.
    fn try_finish_eviction_repair(&mut self, removed: bool) -> Result<(), rebalance::RepairFailure> {
        if removed || !self.violations.is_empty() {
            self.arm();
            let all_entries_finite = self.entries_finite();
            let admission = self.creation_admission(self.maintenance_active);
            let graph = &mut **self;
            let new_gnodes = rebalance::rebalance_with_admission(
                &mut graph.vnodes,
                &mut graph.gnodes,
                &mut graph.violations,
                0,
                N,
                all_entries_finite,
                rebalance::RepairContext::new(admission, &mut graph.mutation_diagnostics.admission, &mut graph.node_count),
            )?
            .into_new_gnodes();
            if !new_gnodes.is_empty() {
                self.handle_legacy_promotes(&new_gnodes);
            }

            // Repair P-I4 thatch-hop violations introduced by
            // eviction plateau merges or legacy promote placements.
            self.repair_p_i4();

            // ADR-M-031 Phase 4: mark dirty for batch eviction
            // interaction and normalize if needed.
            #[cfg(feature = "dynamic-contour-tracking")]
            {
                self.plateaus_dirty = true;
            }
            self.normalize_plateaus();

            // Re-run P-I4 repair after normalization.
            self.repair_p_i4();
        }

        #[cfg(feature = "dynamic-contour-tracking")]
        if cfg!(debug_assertions) || tracing::enabled!(tracing::Level::DEBUG) {
            self.debug_assert_plateau_mirror_consistency("POST-EVICT");
        }

        Ok(())
    }
}
