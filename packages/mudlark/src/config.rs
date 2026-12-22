// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Checked configuration inputs and pure limit derivation.
//!
//! Checked construction installs these values as the graph's committed limits.
//! The addressability bound applies to a fresh graph: retired physical G slots
//! can later consume the spare address range without increasing live count.

use std::cmp::Ordering;
use std::marker::PhantomData;
use std::mem::size_of;

use crate::gnode::GNode;
use crate::traits::{Accumulator, Coordinate};
use crate::vnode::VNode;

/// A checked value or relationship refused before configuration changes.
///
/// New refusal reasons may be added in later releases.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfigError {
    /// Threshold does not compare strictly above the carrier's zero.
    ThresholdNotPositive,
    /// The graph resolution `N` exceeds the coordinate type's `BITS`.
    GeometryDepthOutOfRange,
    /// A hard ceiling cannot hold the root and a split pair.
    HardLimitBelowThree,
    /// A policy limit must be at least one.
    PolicyLimitBelowOne,
    /// No hard ceiling fits the addressable slot space.
    NoAddressableHardLimit,
    /// Explicit hard ceiling exceeds addressable capacity.
    ExplicitLimitOutsideCapacity,
    /// Policy-derived ceiling exceeds addressable capacity.
    DerivedLimitOutsideCapacity,
    /// A hard-limit transition lacks its required policy input.
    MissingPolicyForHardMove,
    /// The policy was required to bind before the transition but did not.
    PolicyNotBindingBefore,
    /// The policy was required to bind after the transition but did not.
    PolicyNotBindingAfter,
    /// The limit state is still prospective; only a published state can start a transition.
    UnpublishedLimitState,
}

/// A threshold strictly above the carrier's neutral importance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitThreshold<V: Accumulator>(V);

impl<V: Accumulator> SplitThreshold<V> {
    /// # Errors
    ///
    /// Returns [`ConfigError::ThresholdNotPositive`] unless the value compares strictly above zero.
    pub fn new(value: V) -> Result<Self, ConfigError> {
        (value.partial_cmp(&V::zero()) == Some(Ordering::Greater))
            .then_some(Self(value))
            .ok_or(ConfigError::ThresholdNotPositive)
    }

    #[must_use]
    pub const fn value(self) -> V {
        self.0
    }
}

/// Fixed V-tree creation depth; it is independent of geometric depth.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CreationDepth(u32);

impl CreationDepth {
    #[must_use]
    pub const fn new(depth: u32) -> Self {
        Self(depth)
    }

    #[must_use]
    pub const fn value(self) -> u32 {
        self.0
    }
}

/// Addressable slots for each arena, before memory allocation is attempted.
///
/// At a coherent primitive boundary, a V-tree with `n` entries uses at most
/// `2n-1` slots. Bootstrap can allocate four V slots before its next such
/// boundary; the other listed creation primitives allocate at most three.
/// The additional four slots in the ceiling calculation are conservative
/// allowance for that primitive batch, not a memory reservation.
///
/// The coherent checkpoints are the end of bootstrap, catalytic splitting,
/// structural contraction and child restoration. At each checkpoint the
/// connected V-tree uses at most `2*n_after-1` slots; before that checkpoint,
/// bootstrap allocates at most four V slots, splitting three, and contraction
/// or restoration one. A G creation is checked against the live
/// ceiling before allocation and credited at allocation, so its coherent
/// checkpoint has at most the admitted live G count. Retired G slots still
/// consume physical address space: an admitted creation remains addressable
/// while `retired <= S_G-H`, and beyond that the arena can refuse allocation
/// independently of the live budget.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AddressableCapacity {
    g_slots: u32,
    v_slots: u32,
}

impl AddressableCapacity {
    /// Bounds each arena by its index/count representation and Vec byte limit.
    ///
    /// The parallel occupancy, generation and free-list vectors use no more
    /// bytes per slot than either node vector. Their independent allocator
    /// failure remains possible even below this addressability bound.
    #[must_use]
    pub fn for_graph<C: Coordinate, V: Accumulator>() -> Self {
        fn slots_for<T>() -> u32 {
            let by_bytes = (isize::MAX as usize) / size_of::<T>().max(1);
            let by_index = crate::arena::MAX_ADDRESSABLE_SLOTS as usize;
            u32::try_from(by_bytes.min(by_index)).unwrap_or(crate::arena::MAX_ADDRESSABLE_SLOTS)
        }

        Self {
            g_slots: slots_for::<GNode<C, V>>(),
            v_slots: slots_for::<VNode<V>>(),
        }
    }

    #[cfg(test)]
    #[must_use]
    pub const fn limited_for_test(g_slots: u32, v_slots: u32) -> Self {
        Self { g_slots, v_slots }
    }

    /// Largest fresh-graph ceiling satisfying `H<=S_G` and `2H+3<=S_V`.
    ///
    /// The V inequality is the checked form of `2H-1+4<=S_V`.
    #[must_use]
    pub const fn maximum_ceiling(self) -> u32 {
        let by_v = self.v_slots.saturating_sub(3) / 2;
        if self.g_slots < by_v { self.g_slots } else { by_v }
    }

    #[must_use]
    pub const fn limiting_arena(self) -> CapacitySource {
        let by_v = self.v_slots.saturating_sub(3) / 2;
        if self.g_slots < by_v {
            CapacitySource::GSlots
        } else if by_v < self.g_slots {
            CapacitySource::VSlots
        } else {
            CapacitySource::Both
        }
    }
}

/// Arena inequality responsible for a fresh-graph ceiling.
///
/// Additional capacity constraints may be reported in later releases.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CapacitySource {
    GSlots,
    VSlots,
    Both,
}

/// Validated ceiling payload for the sole supported admission policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CheckedNodeCeiling(u32);

impl CheckedNodeCeiling {
    #[must_use]
    pub const fn value(self) -> u32 {
        self.0
    }
}

/// Hard-limit case with unrestricted restoration outside maintenance.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NodeBudget {
    PlainNodeCountUnrestrictedRestorations(CheckedNodeCeiling),
}

impl NodeBudget {
    #[must_use]
    pub const fn ceiling(self) -> u32 {
        match self {
            Self::PlainNodeCountUnrestrictedRestorations(ceiling) => ceiling.value(),
        }
    }

    /// Construct an explicit hard limit and report any visible upper clamp.
    ///
    /// # Errors
    ///
    /// Returns an error below the minimum or when the addressable capacity
    /// cannot hold a hard ceiling.
    pub fn explicit(requested: u64, capacity: AddressableCapacity) -> Result<ClampReport, ConfigError> {
        if requested < 3 {
            return Err(ConfigError::HardLimitBelowThree);
        }
        let responsible_bound = capacity.maximum_ceiling();
        if responsible_bound < 3 {
            return Err(ConfigError::NoAddressableHardLimit);
        }
        let effective =
            u32::try_from(requested.min(u64::from(responsible_bound))).map_err(|_| ConfigError::ExplicitLimitOutsideCapacity)?;
        Ok(ClampReport {
            requested,
            budget: Self::PlainNodeCountUnrestrictedRestorations(CheckedNodeCeiling(effective)),
            clamped: requested != u64::from(effective),
            responsible_bound,
            capacity_source: capacity.limiting_arena(),
        })
    }

    fn derived(policy: PolicyLimit, capacity: AddressableCapacity) -> Result<Self, ConfigError> {
        let ceiling = u64::from(policy.value()) * 2 + 1;
        let value = u32::try_from(ceiling).map_err(|_| ConfigError::DerivedLimitOutsideCapacity)?;
        if value > capacity.maximum_ceiling() {
            return Err(ConfigError::DerivedLimitOutsideCapacity);
        }
        Ok(Self::PlainNodeCountUnrestrictedRestorations(CheckedNodeCeiling(value)))
    }
}

/// The result of constructing an explicit hard-limit value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClampReport {
    requested: u64,
    budget: NodeBudget,
    clamped: bool,
    /// Maximum fresh-graph ceiling under the responsible arena inequality.
    responsible_bound: u32,
    capacity_source: CapacitySource,
}

impl ClampReport {
    #[must_use]
    pub const fn requested(&self) -> u64 {
        self.requested
    }
    #[must_use]
    pub const fn budget(&self) -> NodeBudget {
        self.budget
    }
    #[must_use]
    pub const fn clamped(&self) -> bool {
        self.clamped
    }
    #[must_use]
    pub const fn responsible_bound(&self) -> u32 {
        self.responsible_bound
    }
    #[must_use]
    pub const fn capacity_source(&self) -> CapacitySource {
        self.capacity_source
    }
}

/// Policy target in live G-node counts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PolicyLimit(u32);

impl PolicyLimit {
    /// # Errors
    ///
    /// Returns [`ConfigError::PolicyLimitBelowOne`] for zero.
    pub fn new(value: u32) -> Result<Self, ConfigError> {
        (value >= 1).then_some(Self(value)).ok_or(ConfigError::PolicyLimitBelowOne)
    }

    #[must_use]
    pub const fn value(self) -> u32 {
        self.0
    }
}

/// A complete checked initial configuration, before graph construction.
#[derive(Debug, PartialEq, Eq)]
pub struct CheckedConfig<C: Coordinate, V: Accumulator, const N: u32> {
    threshold: SplitThreshold<V>,
    creation_depth: CreationDepth,
    limits: LimitState,
    coordinate: PhantomData<C>,
}

impl<C: Coordinate, V: Accumulator, const N: u32> CheckedConfig<C, V, N> {
    /// # Errors
    ///
    /// Returns an error for an invalid geometry depth or an unrepresentable
    /// effective ceiling derived from the supplied limits.
    pub fn new(
        threshold: SplitThreshold<V>,
        creation_depth: CreationDepth,
        explicit: Option<NodeBudget>,
        policy: Option<PolicyLimit>,
    ) -> Result<Self, ConfigError> {
        if N > C::BITS {
            return Err(ConfigError::GeometryDepthOutOfRange);
        }
        Ok(Self {
            threshold,
            creation_depth,
            limits: LimitState::derive(explicit, policy, AddressableCapacity::for_graph::<C, V>())?,
            coordinate: PhantomData,
        })
    }

    #[must_use]
    pub const fn threshold(&self) -> SplitThreshold<V> {
        self.threshold
    }
    #[must_use]
    pub const fn creation_depth(&self) -> CreationDepth {
        self.creation_depth
    }
    #[must_use]
    #[cfg(test)]
    pub(crate) const fn limits(&self) -> &LimitState {
        &self.limits
    }

    /// Consume a validated initial configuration for graph construction.
    #[must_use]
    pub(crate) const fn into_parts(self) -> (SplitThreshold<V>, CreationDepth, LimitState) {
        (self.threshold, self.creation_depth, self.limits)
    }
}

/// Which input supplies the effective hard ceiling.
///
/// Later limit forms may add sources.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LimitSource {
    Explicit,
    DerivedFromPolicy,
    None,
}

/// Which input fixes the operating target.
///
/// Later limit forms may add binding relationships.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BindingSource {
    HardRelation,
    Policy,
    Both,
    None,
}

/// One coherent pure snapshot of checked limit inputs and derived values.
#[derive(Debug, Eq, PartialEq)]
pub struct LimitState {
    explicit: Option<NodeBudget>,
    effective: Option<NodeBudget>,
    source: LimitSource,
    policy: Option<PolicyLimit>,
    soft_target: Option<u32>,
    binding: BindingSource,
    capacity: AddressableCapacity,
    transitionable: bool,
}

impl LimitState {
    fn derive(
        explicit: Option<NodeBudget>,
        policy: Option<PolicyLimit>,
        capacity: AddressableCapacity,
    ) -> Result<Self, ConfigError> {
        let (effective, source) = if let Some(hard) = explicit {
            if hard.ceiling() > capacity.maximum_ceiling() {
                return Err(ConfigError::ExplicitLimitOutsideCapacity);
            }
            (Some(hard), LimitSource::Explicit)
        } else if let Some(q) = policy {
            (Some(NodeBudget::derived(q, capacity)?), LimitSource::DerivedFromPolicy)
        } else {
            (None, LimitSource::None)
        };
        let (soft_target, binding) = effective.map_or((None, BindingSource::None), |hard| {
            let hard_target = (hard.ceiling() - 1) / 2;
            match policy {
                Some(q) if q.value() < hard_target => (Some(q.value()), BindingSource::Policy),
                Some(q) if q.value() == hard_target => (Some(hard_target), BindingSource::Both),
                _ => (Some(hard_target), BindingSource::HardRelation),
            }
        });
        Ok(Self {
            explicit,
            effective,
            source,
            policy,
            soft_target,
            binding,
            capacity,
            transitionable: true,
        })
    }

    #[cfg(test)]
    /// # Errors
    ///
    /// Returns an error when the requested limit relation exceeds capacity.
    pub fn derive_for_test(
        explicit: Option<NodeBudget>,
        policy: Option<PolicyLimit>,
        capacity: AddressableCapacity,
    ) -> Result<Self, ConfigError> {
        Self::derive(explicit, policy, capacity)
    }

    #[must_use]
    pub const fn explicit(&self) -> Option<NodeBudget> {
        self.explicit
    }
    #[must_use]
    pub const fn effective(&self) -> Option<NodeBudget> {
        self.effective
    }
    #[must_use]
    pub const fn source(&self) -> LimitSource {
        self.source
    }
    #[must_use]
    pub const fn policy(&self) -> Option<PolicyLimit> {
        self.policy
    }
    #[must_use]
    pub const fn soft_target(&self) -> Option<u32> {
        self.soft_target
    }
    #[must_use]
    pub const fn binding(&self) -> BindingSource {
        self.binding
    }

    /// # Errors
    ///
    /// Returns an error when the prospective pair cannot be represented or
    /// when a meaningful explicit move fails its binding preconditions.
    pub fn transition(&self, request: LimitRequest) -> Result<LimitTransition, ConfigError> {
        if !self.transitionable {
            return Err(ConfigError::UnpublishedLimitState);
        }
        let (explicit, policy) = match request {
            LimitRequest::SetExplicit(value) => (value, self.policy),
            LimitRequest::SetPolicy(value) => (self.explicit, value),
        };
        let mut next = Self::derive(explicit, policy, self.capacity)?;
        next.transitionable = false;
        if next.explicit == self.explicit && next.policy == self.policy {
            return Ok(LimitTransition {
                changed: false,
                next,
                maintenance_target: None,
            });
        }
        if matches!(request, LimitRequest::SetExplicit(_)) {
            let Some(q) = self.policy else {
                return Err(ConfigError::MissingPolicyForHardMove);
            };
            if self.effective.is_none_or(|hard| q.value() > (hard.ceiling() - 1) / 2) {
                return Err(ConfigError::PolicyNotBindingBefore);
            }
            if next.effective.is_none_or(|hard| q.value() > (hard.ceiling() - 1) / 2) {
                return Err(ConfigError::PolicyNotBindingAfter);
            }
        }
        let maintenance_target = match request {
            LimitRequest::SetPolicy(_) if next.soft_target < self.soft_target || self.soft_target.is_none() => next.soft_target,
            _ => None,
        };
        Ok(LimitTransition {
            changed: true,
            next,
            maintenance_target,
        })
    }
}

/// One requested input change; no graph value is changed by its derivation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LimitRequest {
    SetExplicit(Option<NodeBudget>),
    SetPolicy(Option<PolicyLimit>),
}

/// A validated prospective state and its possible removal target.
#[derive(Debug, Eq, PartialEq)]
pub struct LimitTransition {
    changed: bool,
    next: LimitState,
    maintenance_target: Option<u32>,
}

impl LimitTransition {
    #[must_use]
    pub const fn changed(&self) -> bool {
        self.changed
    }
    #[must_use]
    pub const fn maintenance_target(&self) -> Option<u32> {
        self.maintenance_target
    }
    #[must_use]
    #[cfg(test)]
    pub const fn prospective(&self) -> &LimitState {
        &self.next
    }

    /// Release the prospective state only after required maintenance fits it.
    ///
    /// # Errors
    ///
    /// Returns the unpublished transition if the live count still exceeds
    /// the required maintenance target.
    pub fn publish(self, live: u32) -> Result<LimitState, Self> {
        if self.maintenance_target.is_none_or(|target| live <= target) {
            let mut next = self.next;
            next.transitionable = true;
            Ok(next)
        } else {
            Err(self)
        }
    }
}
