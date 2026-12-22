// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Exclusive ownership of ready or degraded graph storage.

use crate::config::{BindingSource, CheckedConfig, ConfigError, LimitRequest, LimitSource, NodeBudget, PolicyLimit};
use crate::degraded::DegradedGraph;
use crate::graph::{CommitState, GvGraph, MutationScope, StructuralMutationCounts};
use crate::handle::GNodeId;
use crate::rebalance::RepairFailure;
use crate::traits::{Accumulator, Attenuatable, Coordinate, Inspectable, Observation};

enum OwnerState<C: Coordinate, V: Accumulator, const N: u32> {
    Ready(GvGraph<C, V, N>),
    Degraded(DegradedGraph<C, V, N>),
    Moving,
}

/// The actual storage extracted by consuming a [`GraphOwner`].
///
/// The degraded variant has no graph-read or restoration capability.
#[cfg(test)]
pub enum GraphOwnership<C: Coordinate, V: Accumulator, const N: u32> {
    /// Ready graph storage, available for ordinary ready reads.
    Ready(GvGraph<C, V, N>),
    /// Retained storage without ready graph capabilities.
    Degraded(DegradedGraph<C, V, N>),
}

/// A normal mutation failure classified by whether its first write occurred.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum OwnerMutationError {
    /// A prospective configuration relationship was invalid before any write.
    InvalidConfig(ConfigError),
    /// Validation or preparation refused before an owning write.
    Refused(RepairFailure),
    /// Required work failed after the owner retained degraded storage.
    Interrupted(RepairFailure),
    /// The owner already holds degraded storage and performed no graph work.
    AlreadyDegraded,
}

/// A coherent readout of the committed limits of a ready graph.
///
/// Later limit forms may add fields to this report.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReadyLimitSnapshot {
    /// The caller's explicit hard ceiling, if any.
    pub explicit: Option<NodeBudget>,
    /// The effective hard ceiling after policy derivation.
    pub effective: Option<NodeBudget>,
    /// Which input supplied the effective hard ceiling.
    pub source: LimitSource,
    /// The caller's operating policy, if any.
    pub policy: Option<PolicyLimit>,
    /// The committed operating target, if any.
    pub target: Option<u32>,
    /// Which relation fixes the target.
    pub binding: BindingSource,
    /// The occupied G-node count at the read boundary.
    pub live_count: u32,
}

/// The effect of one committed limit request.
///
/// Later limit forms may add fields to this report.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LimitChangeReport {
    /// Whether the request published a different input tuple.
    pub changed: bool,
    /// G nodes physically removed before the tuple was published.
    pub removed: u32,
}

/// One ready readout of structural changes and admission outcomes.
/// A saturated unit is a lower bound, and the shared flag marks lost count
/// precision without changing a creation or maintenance decision.
///
/// Later admission paths may add counters to this report.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MutationDiagnostics {
    /// Structural creations and removals.
    pub structural: StructuralMutationCounts,
    /// Splits declined by the committed hard ceiling.
    pub split_budget_refusals: u64,
    /// Restorations declined by the committed hard ceiling.
    pub restoration_budget_refusals: u64,
    /// Restorations suppressed during current-terminal maintenance.
    pub maintenance_suppressions: u64,
    /// Splits declined by creation policy before budget admission.
    pub split_policy_declines: u64,
    /// At least one counter reached its representable maximum.
    pub count_saturated: bool,
}

/// Own exactly one ready graph or degraded graph object.
///
/// Ready reads require an immutable borrow returned by [`ready`](Self::ready).
/// A degraded borrow exposes only the restricted [`DegradedGraph`] surface.
/// Mutation methods run through this owner; no mutable ready reference is
/// exposed. An unavailable required G fold returns a typed arithmetic
/// failure; required V and plateau folds panic with their declared payloads.
///
/// ```compile_fail,E0599
/// use torrust_mudlark::GvGraph;
/// let _ = GvGraph::<u64, u64, 8>::new;
/// ```
///
/// ```compile_fail,E0277
/// use torrust_mudlark::GvGraph;
/// let _: GvGraph<u64, u64, 8> = Default::default();
/// ```
///
/// ```compile_fail,E0599
/// # use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SplitThreshold};
/// # let config = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// let mut owner = GraphOwner::from_checked(config);
/// let _ = owner.ready_mut();
/// ```
///
/// ```compile_fail,E0308
/// # use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, GvGraph, SplitThreshold};
/// # let config = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// let mut owner = GraphOwner::from_checked(config);
/// let _: &mut GvGraph<u64, u64, 8> = &mut owner;
/// ```
///
/// ```compile_fail,E0277
/// # use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, GvGraph, SplitThreshold};
/// # let config = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// let mut owner = GraphOwner::from_checked(config);
/// let _: &mut GvGraph<u64, u64, 8> = AsMut::<GvGraph<u64, u64, 8>>::as_mut(&mut owner);
/// ```
///
/// ```compile_fail,E0277
/// # use std::borrow::BorrowMut;
/// # use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, GvGraph, SplitThreshold};
/// # let config = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// let mut owner = GraphOwner::from_checked(config);
/// let _: &mut GvGraph<u64, u64, 8> = BorrowMut::<GvGraph<u64, u64, 8>>::borrow_mut(&mut owner);
/// ```
///
/// ```compile_fail,E0502
/// # use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SplitThreshold};
/// # let config = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// let mut owner = GraphOwner::from_checked(config);
/// let ready = owner.ready().unwrap();
/// let _exclusive = &mut owner;
/// let _ = ready.total_sum();
/// ```
///
/// ```compile_fail,E0599
/// # use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SplitThreshold};
/// # let config = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// let owner = GraphOwner::from_checked(config);
/// let _ready_graph = owner.into_inner();
/// ```
///
/// ```compile_fail,E0599
/// # use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SplitThreshold};
/// # let config = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// let mut owner = GraphOwner::from_checked(config);
/// owner.ready().unwrap().observe(1, 1u64);
/// ```
///
/// ```compile_fail,E0599
/// # use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SplitThreshold};
/// # let config = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// let owner = GraphOwner::from_checked(config);
/// let mut graph = owner.ready().unwrap().clone();
/// graph.extend([(1, 1u64)]);
/// ```
///
/// ```compile_fail,E0599
/// # use torrust_mudlark::{CheckedConfig, CreationDepth, GraphOwner, SplitThreshold};
/// # let config = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap();
/// let owner = GraphOwner::from_checked(config);
/// let mut degraded = owner.degrade();
/// degraded.observe(1, 1u64);
/// ```
pub struct GraphOwner<C: Coordinate, V: Accumulator, const N: u32> {
    state: OwnerState<C, V, N>,
}

impl<C: Coordinate, V: Accumulator, const N: u32> GraphOwner<C, V, N> {
    /// Construct ready owned storage from validated configuration.
    #[must_use]
    pub fn from_checked(config: CheckedConfig<C, V, N>) -> Self {
        Self::new(GvGraph::new_with_checked_limits(config))
    }

    /// Install owned graph storage, preserving an existing interruption.
    ///
    /// A legacy graph already marked interrupted enters degraded ownership;
    /// its Rust type alone cannot certify readiness.
    #[must_use]
    pub(crate) const fn new(graph: GvGraph<C, V, N>) -> Self {
        let state = match graph.commit_state {
            CommitState::Ready => OwnerState::Ready(graph),
            CommitState::Interrupted => OwnerState::Degraded(graph.degrade()),
        };
        Self { state }
    }

    /// Install an already degraded object without inspecting its storage.
    #[must_use]
    pub const fn from_degraded(degraded: DegradedGraph<C, V, N>) -> Self {
        Self {
            state: OwnerState::Degraded(degraded),
        }
    }

    /// Borrow the ready graph while this owner contains one.
    #[must_use]
    pub const fn ready(&self) -> Option<&GvGraph<C, V, N>> {
        match &self.state {
            OwnerState::Ready(graph) => Some(graph),
            OwnerState::Degraded(_) | OwnerState::Moving => None,
        }
    }

    /// Borrow the degraded object without graph-read capability.
    #[must_use]
    pub const fn degraded(&self) -> Option<&DegradedGraph<C, V, N>> {
        match &self.state {
            OwnerState::Ready(_) | OwnerState::Moving => None,
            OwnerState::Degraded(degraded) => Some(degraded),
        }
    }

    /// Read one coherent committed limit tuple from ready storage.
    #[must_use]
    pub fn ready_limits(&self) -> Option<ReadyLimitSnapshot> {
        let graph = self.ready()?;
        let limits = &graph.committed_limits;
        Some(ReadyLimitSnapshot {
            explicit: limits.explicit(),
            effective: limits.effective(),
            source: limits.source(),
            policy: limits.policy(),
            target: limits.soft_target(),
            binding: limits.binding(),
            live_count: graph.gnodes.count(),
        })
    }

    /// Read all mutation diagnostics from one ready boundary.
    #[must_use]
    pub fn ready_diagnostics(&self) -> Option<MutationDiagnostics> {
        let graph = self.ready()?;
        let admission = graph.mutation_diagnostics.admission;
        Some(MutationDiagnostics {
            structural: graph.mutation_diagnostics.structural,
            split_budget_refusals: admission.split_budget_refusals,
            restoration_budget_refusals: admission.restoration_budget_refusals,
            maintenance_suppressions: admission.maintenance_suppressions,
            split_policy_declines: admission.split_policy_declines,
            count_saturated: admission.count_saturated,
        })
    }

    /// Consume the owner and retain storage without ready graph capabilities.
    #[must_use]
    pub fn degrade(self) -> DegradedGraph<C, V, N> {
        match self.state {
            OwnerState::Ready(graph) => graph.degrade(),
            OwnerState::Degraded(degraded) => degraded.move_storage(),
            OwnerState::Moving => unreachable!("an owning scope restores its movement slot before any callback"),
        }
    }

    /// Return the internal storage variant for archive preparation.
    ///
    /// This does not attempt to validate or restore an interrupted graph.
    #[cfg(test)]
    pub(crate) fn into_inner(self) -> GraphOwnership<C, V, N> {
        match self.state {
            OwnerState::Ready(graph) => GraphOwnership::Ready(graph),
            OwnerState::Degraded(degraded) => GraphOwnership::Degraded(degraded.move_storage()),
            OwnerState::Moving => unreachable!("an owning scope restores its movement slot before any callback"),
        }
    }

    /// Borrow storage held by the common mutation scope, regardless of its publication state.
    pub(crate) const fn scope_graph(&mut self) -> Option<&mut GvGraph<C, V, N>> {
        match &mut self.state {
            OwnerState::Ready(graph) => Some(graph),
            OwnerState::Degraded(degraded) => degraded.live_storage_mut(),
            OwnerState::Moving => None,
        }
    }

    /// Move storage to degraded ownership immediately before the first write.
    pub(crate) fn arm_scope(&mut self) {
        let prior = std::mem::replace(&mut self.state, OwnerState::Moving);
        self.state = match prior {
            OwnerState::Ready(mut graph) => {
                graph.commit_state = CommitState::Interrupted;
                OwnerState::Degraded(DegradedGraph::from_live(
                    graph,
                    crate::degraded::DegradationCause::Interrupted,
                ))
            }
            other => other,
        };
    }

    /// Restore ready ownership only after the common scope has finalized all work.
    pub(crate) fn complete_scope(&mut self) -> bool {
        let prior = std::mem::replace(&mut self.state, OwnerState::Moving);
        match prior {
            OwnerState::Degraded(mut degraded) => {
                if let Some(mut graph) = degraded.take_live_storage() {
                    graph.commit_state = CommitState::Ready;
                    self.state = OwnerState::Ready(graph);
                    true
                } else {
                    self.state = OwnerState::Degraded(degraded);
                    false
                }
            }
            other => {
                self.state = other;
                false
            }
        }
    }
}

impl<C: Coordinate, V: Accumulator + Inspectable, const N: u32> GraphOwner<C, V, N> {
    /// Change the explicit hard ceiling, publishing only after validation.
    /// A hard move performs no eviction.
    ///
    /// # Errors
    ///
    /// Returns a typed pre-write configuration refusal, a mutation failure
    /// classified by its first write, or an already-degraded result.
    pub fn set_hard_limit(&mut self, hard: Option<NodeBudget>) -> Result<LimitChangeReport, OwnerMutationError> {
        self.change_limits(LimitRequest::SetExplicit(hard))
    }

    /// Change the operating policy, removing current terminals if required.
    ///
    /// # Errors
    ///
    /// Returns a typed pre-write configuration refusal, a mutation failure
    /// classified by its first write, or an already-degraded result. Required
    /// maintenance can refuse an unrepresentable absorption deposit.
    ///
    /// # Panics
    ///
    /// A required V or plateau fold can panic with its declared payload;
    /// carrier arithmetic may also panic. An unwind returns no result and
    /// leaves ownership according to the first-write boundary.
    pub fn set_policy_limit(&mut self, policy: Option<PolicyLimit>) -> Result<LimitChangeReport, OwnerMutationError> {
        self.change_limits(LimitRequest::SetPolicy(policy))
    }

    /// Finish current-terminal maintenance against the committed target.
    /// A ready graph without a target requires no removals.
    ///
    /// # Errors
    ///
    /// Returns a refusal if required work cannot begin before a first write,
    /// an interrupted result if it fails after a write, or an already-degraded
    /// result without inspecting retained storage. An unrepresentable
    /// absorption deposit is a typed refusal or interruption by that boundary.
    ///
    /// # Panics
    ///
    /// A required V or plateau fold can panic with its declared payload;
    /// carrier arithmetic may also panic. The owner retains degraded storage
    /// if the first write has occurred before the unwind.
    pub fn maintain(&mut self) -> Result<u32, OwnerMutationError> {
        let mut scope = MutationScope::try_from_owner(self).map_err(|_| OwnerMutationError::AlreadyDegraded)?;
        let Some(target) = scope.checked_maintenance_target() else {
            return Ok(0);
        };
        if scope.gnodes.count() <= target && scope.violations.is_empty() {
            scope.trace_checked_budget("maintenance", "entered", Some(target));
            scope.trace_checked_budget("maintenance", "completed", Some(target));
            return Ok(0);
        }
        match scope.try_maintain_to(target, true) {
            Ok(removed) => {
                scope.complete();
                Ok(removed)
            }
            Err(failure) => {
                let armed = scope.is_armed();
                drop(scope);
                if armed {
                    Err(OwnerMutationError::Interrupted(failure))
                } else {
                    Err(OwnerMutationError::Refused(failure))
                }
            }
        }
    }

    fn change_limits(&mut self, request: LimitRequest) -> Result<LimitChangeReport, OwnerMutationError> {
        let mut scope = MutationScope::try_from_owner(self).map_err(|_| OwnerMutationError::AlreadyDegraded)?;
        match scope.try_change_checked_limits(request) {
            Ok(Ok((changed, removed))) => {
                scope.complete();
                Ok(LimitChangeReport { changed, removed })
            }
            Err(error) => Err(OwnerMutationError::InvalidConfig(error)),
            Ok(Err(failure)) => {
                let armed = scope.is_armed();
                drop(scope);
                if armed {
                    Err(OwnerMutationError::Interrupted(failure))
                } else {
                    Err(OwnerMutationError::Refused(failure))
                }
            }
        }
    }

    /// Apply observations in order under one retained outer boundary.
    /// Each inner observation finishes its repair and maintenance before the
    /// next item is read; ready ownership returns only after the whole input
    /// completes. An already degraded owner does not convert the iterator.
    ///
    /// # Errors
    ///
    /// Returns a typed pre-write refusal, an interrupted result after any
    /// committed item or write, or an already-degraded result.
    ///
    /// # Panics
    ///
    /// Iterator or carrier code may panic. A required V or plateau fold can
    /// panic with its declared payload. The owner remains degraded if a first
    /// write has occurred before the unwind.
    /// Built-in float observations on unsigned integer storage panic on NaN.
    pub fn extend_observations<O: Observation<V>, I: IntoIterator<Item = (C, O)>>(
        &mut self,
        observations: I,
    ) -> Result<(), OwnerMutationError> {
        let mut scope = MutationScope::try_from_owner(self).map_err(|_| OwnerMutationError::AlreadyDegraded)?;
        for (coord, delta) in observations {
            if let Err(failure) = scope.try_observe_inner(coord, delta) {
                let armed = scope.is_armed();
                drop(scope);
                return if armed {
                    Err(OwnerMutationError::Interrupted(failure))
                } else {
                    Err(OwnerMutationError::Refused(failure))
                };
            }
            #[cfg(test)]
            if crate::graph_extract::CAPTURE_BULK_ITEM.with(std::cell::Cell::get) {
                let g_total = scope.gnodes.get(scope.g_root.index()).sum_value();
                let snapshot = crate::graph_extract::BulkItemSnapshot {
                    state: scope.commit_state,
                    folds_coherent: scope
                        .v_root
                        .is_some_and(|root| g_total == scope.vnodes.get(root.index()).intensity_value()),
                    queue_empty: scope.violations.is_empty(),
                    live_count: scope.gnodes.count(),
                    hard_ceiling: scope.committed_limits.effective().map(crate::config::NodeBudget::ceiling),
                    operating_target: scope.committed_limits.soft_target(),
                };
                crate::graph_extract::BULK_ITEM_SNAPSHOT.with(|capture| capture.set(Some(snapshot)));
            }
        }
        scope.complete();
        Ok(())
    }

    /// Apply one observation through the retained owning mutation boundary.
    ///
    /// Successful repair and maintenance restore ready ownership. A normal
    /// refusal before the first write leaves it ready; a later failure leaves
    /// it degraded. A request on degraded storage performs no graph work.
    ///
    /// # Errors
    ///
    /// Returns [`OwnerMutationError::Refused`] for pre-write validation,
    /// [`OwnerMutationError::Interrupted`] for failed committed work, or
    /// [`OwnerMutationError::AlreadyDegraded`] when no ready graph is held.
    ///
    /// # Panics
    ///
    /// A required V or plateau fold can panic with its declared payload;
    /// carrier or observation arithmetic may also panic. Unwinding returns no
    /// result; retained ownership follows whether the first write had occurred.
    /// Built-in float observations on unsigned integer storage panic on NaN.
    pub fn observe<O: Observation<V>>(&mut self, coord: C, delta: O) -> Result<(), OwnerMutationError> {
        let mut scope = MutationScope::try_from_owner(self).map_err(|_| OwnerMutationError::AlreadyDegraded)?;
        match scope.try_observe_inner(coord, delta) {
            Ok(()) => {
                scope.complete();
                Ok(())
            }
            Err(failure) => {
                let armed = scope.is_armed();
                drop(scope);
                if armed {
                    Err(OwnerMutationError::Interrupted(failure))
                } else {
                    Err(OwnerMutationError::Refused(failure))
                }
            }
        }
    }
}

impl<C: Coordinate, V: Accumulator + Attenuatable + Inspectable, const N: u32> GraphOwner<C, V, N> {
    /// Apply decay through the retained owning mutation boundary.
    /// Successful repair and maintenance restore ready ownership. Maintenance
    /// removes current terminals when repair leaves the graph above its operating target.
    ///
    /// # Errors
    ///
    /// Returns [`OwnerMutationError::Refused`] for pre-write validation,
    /// [`OwnerMutationError::Interrupted`] for failed committed work, including
    /// an unavailable absorption deposit during required maintenance, or
    /// [`OwnerMutationError::AlreadyDegraded`] when no ready graph is held.
    ///
    /// # Panics
    ///
    /// A stale root handle is a programmer error and panics before a write.
    /// A required V or plateau fold can panic with its declared payload;
    /// carrier scaling or comparison may also panic. Unwinding returns no
    /// result; retained ownership follows the first-write boundary.
    pub fn decay(&mut self, root: GNodeId, attenuation: f64, q: f64) -> Result<(), OwnerMutationError> {
        let mut scope = MutationScope::try_from_owner(self).map_err(|_| OwnerMutationError::AlreadyDegraded)?;
        match scope.try_decay_inner(root, attenuation, q) {
            Ok(()) => {
                scope.complete();
                Ok(())
            }
            Err(failure) => {
                let armed = scope.is_armed();
                drop(scope);
                if armed {
                    Err(OwnerMutationError::Interrupted(failure))
                } else {
                    Err(OwnerMutationError::Refused(failure))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! - `interrupted_legacy_installation_does_not_publish_ready_storage` checks owner classification.
    //! - `owned_scope_withdraws_ready_capability_before_body_work` checks the first-write transition.
    //! - `unfinished_owned_scope_does_not_restore_ready_capability` checks unfinished return and abandonment.
    //! - `completed_borrowed_scope_refuses_later_write_in_release` checks completed authority in every profile.
    //! - `checked_owner_observation_classifies_prewrite_and_degraded_requests` checks the owning path.
    //! - `checked_owner_limits_preserve_ready_state_on_validation_refusal` checks tuple publication.
    //! - `bulk_owner_boundary_classifies_later_refusal` checks the retained outer boundary.
    //! - `owning_decay_returns_ready_only_after_completion` checks successful scaling and degraded refusal.

    use super::*;
    use crate::degraded::DegradationCause;
    use crate::graph::MutationScope;

    fn checked_graph() -> GvGraph<u64, u64, 8> {
        let checked = crate::config::CheckedConfig::new(
            crate::config::SplitThreshold::new(2).expect("positive threshold"),
            crate::config::CreationDepth::new(3),
            None,
            None,
        )
        .expect("checked configuration");
        GvGraph::new_with_checked_limits(checked)
    }

    #[test]
    fn checked_owner_limits_preserve_ready_state_on_validation_refusal() {
        use crate::config::{AddressableCapacity, CheckedConfig, CreationDepth, SplitThreshold};

        let capacity = AddressableCapacity::for_graph::<u64, u64>();
        let hard = |value| NodeBudget::explicit(value, capacity).expect("valid hard ceiling").budget();
        let policy = PolicyLimit::new(10).expect("valid policy");
        let checked = CheckedConfig::<u64, u64, 8>::new(
            SplitThreshold::new(1).expect("positive threshold"),
            CreationDepth::new(8),
            None,
            Some(policy),
        )
        .expect("checked configuration");
        let mut owner = GraphOwner::from_checked(checked);
        let before = owner.ready_limits().expect("ready limits");
        assert_eq!(owner.ready_diagnostics(), Some(MutationDiagnostics::default()));
        assert_eq!(owner.maintain(), Ok(0));
        assert_eq!(owner.ready_limits(), Some(before));
        assert_eq!(before.effective.map(NodeBudget::ceiling), Some(21));
        assert_eq!(
            owner.set_hard_limit(Some(hard(20))),
            Err(OwnerMutationError::InvalidConfig(ConfigError::PolicyNotBindingAfter))
        );
        assert_eq!(
            owner.ready_limits(),
            Some(before),
            "refusal leaves the whole committed tuple ready"
        );
        assert_eq!(
            owner.set_hard_limit(Some(hard(21))),
            Ok(LimitChangeReport {
                changed: true,
                removed: 0
            })
        );
        let after = owner.ready_limits().expect("hard move remains ready");
        assert_eq!(after.explicit.map(NodeBudget::ceiling), Some(21));
        assert_eq!(after.live_count, before.live_count);
        assert_eq!(
            owner.set_policy_limit(Some(PolicyLimit::new(5).expect("valid policy"))),
            Ok(LimitChangeReport {
                changed: true,
                removed: 0
            })
        );
        assert_eq!(owner.ready_limits().expect("policy move remains ready").target, Some(5));
        let degraded = GraphOwner::from_degraded(DegradedGraph::from_live(checked_graph(), DegradationCause::Interrupted));
        let mut degraded = degraded;
        assert_eq!(
            degraded.set_policy_limit(Some(policy)),
            Err(OwnerMutationError::AlreadyDegraded)
        );
        assert_eq!(degraded.maintain(), Err(OwnerMutationError::AlreadyDegraded));
    }

    #[test]
    fn bulk_owner_boundary_classifies_later_refusal() {
        use crate::config::{CheckedConfig, CreationDepth, SplitThreshold};

        let make_owner = || {
            let checked = CheckedConfig::<f64, u64, 8>::new(
                SplitThreshold::new(10).expect("positive threshold"),
                CreationDepth::new(8),
                None,
                None,
            )
            .expect("checked configuration");
            GraphOwner::from_checked(checked)
        };
        let mut prewrite = make_owner();
        assert!(matches!(
            prewrite.extend_observations([(f64::NAN, 1_u64)]),
            Err(OwnerMutationError::Refused(RepairFailure::Validation { .. }))
        ));
        assert!(prewrite.ready().is_some(), "first-item refusal preserves ready storage");
        let mut later = make_owner();
        assert!(matches!(
            later.extend_observations([(42.0, 1_u64), (f64::NAN, 1_u64)]),
            Err(OwnerMutationError::Interrupted(RepairFailure::Validation { .. }))
        ));
        assert!(later.ready().is_none(), "a committed first item retains degraded storage");
        assert_eq!(
            later.extend_observations([(7.0, 1_u64)]),
            Err(OwnerMutationError::AlreadyDegraded)
        );
    }

    #[test]
    fn owning_decay_returns_ready_only_after_completion() {
        use crate::config::{CheckedConfig, CreationDepth, SplitThreshold};

        let checked = CheckedConfig::<u64, f64, 8>::new(
            SplitThreshold::new(5.0).expect("positive threshold"),
            CreationDepth::new(8),
            None,
            None,
        )
        .expect("checked configuration");
        let mut owner = GraphOwner::from_checked(checked);
        assert_eq!(owner.observe(42, 100.0), Ok(()));
        let root = owner.ready().expect("ready after observation").g_root();
        let prior = owner.ready().expect("ready before decay").total_sum();
        assert_eq!(owner.decay(root, 0.5, 0.0), Ok(()));
        assert!(owner.ready().expect("ready after decay").total_sum() < prior);
        let mut degraded = GraphOwner::from_degraded(owner.degrade());
        assert_eq!(degraded.decay(root, 0.5, 0.0), Err(OwnerMutationError::AlreadyDegraded));
    }

    fn ready_owner() -> GraphOwner<u64, u64, 8> {
        GraphOwner::new(checked_graph())
    }

    #[test]
    fn interrupted_installation_does_not_publish_ready_storage() {
        let mut graph = checked_graph();
        graph.commit_state = CommitState::Interrupted;
        let owner = GraphOwner::new(graph);
        assert!(owner.ready().is_none());
        assert_eq!(
            owner.degraded().map(DegradedGraph::cause),
            Some(DegradationCause::Interrupted)
        );
        assert!(matches!(owner.into_inner(), GraphOwnership::Degraded(_)));
    }

    #[test]
    fn owned_scope_withdraws_ready_capability_before_body_work() {
        let mut owner = ready_owner();
        let mut scope = MutationScope::try_from_owner(&mut owner).unwrap_or_else(|_| panic!("ready owner refused a scope"));
        assert_eq!(scope.owner_ready_at_hook(), Some(true));
        scope.arm();
        assert_eq!(scope.owner_ready_at_hook(), Some(false));
        assert_eq!(scope.commit_state, CommitState::Interrupted);
        scope.complete();
        assert!(owner.ready().is_some());
        assert!(owner.degraded().is_none());
    }

    #[test]
    fn unfinished_owned_scope_does_not_restore_ready_capability() {
        let mut owner = ready_owner();
        let mut scope = MutationScope::try_from_owner(&mut owner).unwrap_or_else(|_| panic!("ready owner refused a scope"));
        scope.arm();
        assert_eq!(scope.owner_ready_at_hook(), Some(false));
        drop(scope);
        assert!(owner.ready().is_none());
        assert_eq!(
            owner.degraded().map(DegradedGraph::cause),
            Some(DegradationCause::Interrupted)
        );
        assert!(matches!(
            MutationScope::try_from_owner(&mut owner).err(),
            Some(crate::rebalance::RepairFailure::AlreadyDegraded)
        ));

        let mut forgotten_owner = ready_owner();
        let mut forgotten =
            MutationScope::try_from_owner(&mut forgotten_owner).unwrap_or_else(|_| panic!("ready owner refused a scope"));
        forgotten.arm();
        std::mem::forget(forgotten);
        assert!(forgotten_owner.ready().is_none());
        assert!(forgotten_owner.degraded().is_some());
    }

    #[test]
    fn completed_borrowed_scope_refuses_later_write_in_release() {
        let mut owner = ready_owner();
        let mut scope = MutationScope::try_from_owner(&mut owner).unwrap_or_else(|_| panic!("ready owner refused a scope"));
        scope.arm();
        scope.complete_borrowed();
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let graph: &mut GvGraph<u64, u64, 8> = &mut scope;
            graph.node_count += 1;
        }));
        let payload = panic.expect_err("completed scope accepted a graph write");
        assert_eq!(
            payload.downcast_ref::<&str>(),
            Some(&"completed mutation scope cannot provide mutable graph access")
        );
        drop(scope);
        assert!(owner.ready().is_some());
    }

    #[test]
    fn checked_owner_observation_classifies_prewrite_and_degraded_requests() {
        let checked = crate::config::CheckedConfig::<f64, u64, 8>::new(
            crate::config::SplitThreshold::new(2).unwrap_or_else(|_| panic!("positive threshold refused")),
            crate::config::CreationDepth::new(3),
            None,
            None,
        )
        .unwrap_or_else(|_| panic!("valid checked configuration refused"));
        let mut owner = GraphOwner::from_checked(checked);
        assert_eq!(
            owner.observe(f64::NAN, 1_u64),
            Err(OwnerMutationError::Refused(RepairFailure::Validation {
                operation: "observe()",
                reason: "coordinate is NaN",
            }))
        );
        assert!(owner.ready().is_some());
        assert_eq!(owner.observe(42.0, 1_u64), Ok(()));
        assert!(owner.ready().is_some());

        let degraded = match owner.into_inner() {
            GraphOwnership::Ready(graph) => graph.degrade(),
            GraphOwnership::Degraded(_) => panic!("successful observation left degraded storage"),
        };
        let mut owner = GraphOwner::from_degraded(degraded);
        assert_eq!(owner.observe(42.0, 1_u64), Err(OwnerMutationError::AlreadyDegraded));
        assert!(owner.ready().is_none());
    }
}
