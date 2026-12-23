// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Checked configuration values and pure limit-state transitions.
//!
//! # Test index
//!
//! | Test | Focus |
//! | --- | --- |
//! | [`threshold_uses_native_order`] | positive, zero, negative, unordered and infinite thresholds |
//! | [`initial_values_keep_depth_axes_separate`] | geometric domain validation and fixed V-depth |
//! | [`capacity_clamps_explicit_and_refuses_derived`] | G/V slot bounds and checked arithmetic |
//! | [`limit_state_matrix`] | all initial input combinations and binding tags |
//! | [`hard_moves_need_binding_policy`] | no-op, source-only, missing and nonbinding moves |
//! | [`policy_moves_derive_and_request_maintenance`] | contraction, growth and removal |
//! | [`publication_waits_for_maintenance`] | prospective limits cannot publish above their target |
//! | [`prospective_state_cannot_start_a_transition`] | no-op transition cannot release unpublished limits |

use crate::config::{
    AddressableCapacity, BindingSource, CapacitySource, CheckedConfig, ConfigError, CreationDepth, LimitRequest, LimitSource,
    LimitState, NodeBudget, PolicyLimit, SplitThreshold,
};
use crate::traits::{Accumulator, Inspectable, Unspecified, ValueDomain};

#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
struct NativeThreshold(u8);

impl Accumulator for NativeThreshold {
    type Consistency = crate::Opaque;
    type Addition = Unspecified;
    type Difference = Unspecified;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;

    fn zero() -> Self {
        Self(0)
    }

    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }

    fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }

    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }

    fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }
}

impl Inspectable for NativeThreshold {
    fn to_f64_approx(self) -> f64 {
        0.0
    }

    fn from_f64(value: f64) -> Self {
        Self(u8::from(value > 0.0))
    }
}

fn capacity() -> AddressableCapacity {
    AddressableCapacity::limited_for_test(100, 203)
}

fn hard(value: u64) -> NodeBudget {
    NodeBudget::explicit(value, capacity())
        .expect("valid explicit limit")
        .budget()
}

fn policy(value: u32) -> PolicyLimit {
    PolicyLimit::new(value).expect("valid policy limit")
}

fn state(explicit: Option<NodeBudget>, policy: Option<PolicyLimit>) -> LimitState {
    LimitState::derive_for_test(explicit, policy, capacity()).expect("valid limit state")
}

#[test]
fn threshold_uses_native_order() {
    assert_eq!(
        SplitThreshold::<u64>::new(0),
        Err(ConfigError::ThresholdNotPositive),
        "zero threshold must refuse"
    );
    assert_eq!(SplitThreshold::<f64>::new(-1.0), Err(ConfigError::ThresholdNotPositive));
    assert_eq!(SplitThreshold::<f64>::new(f64::NAN), Err(ConfigError::ThresholdNotPositive));
    assert_eq!(
        SplitThreshold::<f64>::new(f64::INFINITY).map(SplitThreshold::value),
        Ok(f64::INFINITY)
    );
    assert_eq!(
        SplitThreshold::new(NativeThreshold(1)).map(SplitThreshold::value),
        Ok(NativeThreshold(1))
    );
    assert_eq!(NativeThreshold(1).to_f64_approx(), 0.0);
}

#[test]
fn initial_values_keep_depth_axes_separate() {
    let threshold = SplitThreshold::new(1u64).expect("positive threshold");
    let zero_depth = CreationDepth::new(0);
    assert_eq!(zero_depth.value(), 0);
    let checked = CheckedConfig::<u8, u64, 8>::new(threshold, CreationDepth::new(100), None, None)
        .expect("V depth does not have the geometric cap");
    assert_eq!(checked.creation_depth().value(), 100);
    assert_eq!(checked.threshold().value(), 1);
    assert_eq!(checked.limits().source(), LimitSource::None);
    let (threshold_again, depth_again, initial_limits) = checked.into_parts();
    assert_eq!(threshold_again.value(), 1);
    assert_eq!(depth_again.value(), 100);
    assert_eq!(initial_limits.effective(), None);
    assert_eq!(
        CheckedConfig::<u8, u64, 9>::new(threshold, zero_depth, None, None),
        Err(ConfigError::GeometryDepthOutOfRange)
    );
}

#[test]
fn capacity_clamps_explicit_and_refuses_derived() {
    let g_bound = AddressableCapacity::limited_for_test(20, 200);
    assert_eq!(g_bound.maximum_ceiling(), 20);
    assert_eq!(g_bound.limiting_arena(), CapacitySource::GSlots);
    let v_bound = AddressableCapacity::limited_for_test(100, 23);
    assert_eq!(v_bound.maximum_ceiling(), 10);
    assert_eq!(v_bound.limiting_arena(), CapacitySource::VSlots);
    let both = AddressableCapacity::limited_for_test(10, 23);
    assert_eq!(both.limiting_arena(), CapacitySource::Both);
    let report = NodeBudget::explicit(u64::MAX, v_bound).expect("upper request is visibly clamped");
    assert_eq!(report.requested(), u64::MAX);
    assert_eq!(report.budget().ceiling(), 10);
    assert!(report.clamped());
    assert_eq!(report.responsible_bound(), 10);
    assert_eq!(report.capacity_source(), CapacitySource::VSlots);
    let minimum = NodeBudget::explicit(3, v_bound).expect("root-state minimum is valid");
    assert_eq!(minimum.budget().ceiling(), 3);
    assert!(!minimum.clamped());
    assert_eq!(
        NodeBudget::explicit(2, v_bound),
        Err(ConfigError::HardLimitBelowThree),
        "hard minimum refuses two"
    );
    assert_eq!(
        NodeBudget::explicit(3, AddressableCapacity::limited_for_test(2, 100)),
        Err(ConfigError::NoAddressableHardLimit)
    );
    assert_eq!(PolicyLimit::new(0), Err(ConfigError::PolicyLimitBelowOne));
    assert_eq!(
        LimitState::derive_for_test(None, Some(policy(11)), v_bound),
        Err(ConfigError::DerivedLimitOutsideCapacity),
        "derived ceiling must remain addressable"
    );
    assert_eq!(
        LimitState::derive_for_test(None, Some(policy(u32::MAX)), capacity()),
        Err(ConfigError::DerivedLimitOutsideCapacity)
    );
    let nonbinding = LimitState::derive_for_test(
        Some(NodeBudget::explicit(10, v_bound).unwrap().budget()),
        Some(policy(11)),
        v_bound,
    )
    .expect("policy stays nonbinding under explicit ceiling");
    assert_eq!(nonbinding.soft_target(), Some(4));
    assert_eq!(nonbinding.binding(), BindingSource::HardRelation);
    assert_eq!(
        nonbinding.transition(LimitRequest::SetExplicit(None)),
        Err(ConfigError::DerivedLimitOutsideCapacity),
        "removing explicit input must validate its derived ceiling"
    );
    assert_eq!(
        LimitState::derive_for_test(Some(hard(100)), None, v_bound),
        Err(ConfigError::ExplicitLimitOutsideCapacity)
    );
    let actual = AddressableCapacity::for_graph::<u64, u64>();
    assert!(actual.maximum_ceiling() >= 3);
}

#[test]
fn limit_state_matrix() {
    let rows = [
        (None, None, None, None, LimitSource::None, BindingSource::None),
        (
            Some(hard(100)),
            None,
            Some(100),
            Some(49),
            LimitSource::Explicit,
            BindingSource::HardRelation,
        ),
        (
            None,
            Some(policy(10)),
            Some(21),
            Some(10),
            LimitSource::DerivedFromPolicy,
            BindingSource::Both,
        ),
        (
            Some(hard(21)),
            Some(policy(10)),
            Some(21),
            Some(10),
            LimitSource::Explicit,
            BindingSource::Both,
        ),
        (
            Some(hard(30)),
            Some(policy(10)),
            Some(30),
            Some(10),
            LimitSource::Explicit,
            BindingSource::Policy,
        ),
        (
            Some(hard(21)),
            Some(policy(12)),
            Some(21),
            Some(10),
            LimitSource::Explicit,
            BindingSource::HardRelation,
        ),
    ];
    for (explicit, policy_input, expected_hard, expected_soft, source, binding) in rows {
        let derived = state(explicit, policy_input);
        assert_eq!(derived.effective().map(NodeBudget::ceiling), expected_hard);
        assert_eq!(derived.explicit(), explicit);
        assert_eq!(derived.soft_target(), expected_soft);
        assert_eq!(derived.source(), source);
        assert_eq!(derived.binding(), binding);
    }
}

#[test]
fn hard_moves_need_binding_policy() {
    let neither = state(None, None);
    assert_eq!(
        neither.transition(LimitRequest::SetExplicit(Some(hard(21)))),
        Err(ConfigError::MissingPolicyForHardMove)
    );
    assert!(!neither.transition(LimitRequest::SetExplicit(None)).unwrap().changed());
    let explicit_only = state(Some(hard(21)), None);
    assert!(
        !explicit_only
            .transition(LimitRequest::SetExplicit(Some(hard(21))))
            .unwrap()
            .changed()
    );
    assert_eq!(
        explicit_only.transition(LimitRequest::SetExplicit(None)),
        Err(ConfigError::MissingPolicyForHardMove)
    );
    let derived = state(None, Some(policy(10)));
    assert_eq!(
        derived.transition(LimitRequest::SetExplicit(Some(hard(20)))),
        Err(ConfigError::PolicyNotBindingAfter),
        "prospective hard move needs binding policy"
    );
    let installed = derived.transition(LimitRequest::SetExplicit(Some(hard(21)))).unwrap();
    assert!(installed.changed());
    assert_eq!(installed.prospective().source(), LimitSource::Explicit);
    assert_eq!(installed.maintenance_target(), None);
    let installed = installed.publish(0).expect("source-only change needs no maintenance");
    let removed = installed.transition(LimitRequest::SetExplicit(None)).unwrap();
    assert!(removed.changed());
    assert_eq!(
        removed.publish(0).expect("derived source can publish without maintenance"),
        derived
    );
    let nonbinding = state(Some(hard(21)), Some(policy(12)));
    assert_eq!(
        nonbinding.transition(LimitRequest::SetExplicit(Some(hard(30)))),
        Err(ConfigError::PolicyNotBindingBefore)
    );
    assert_eq!(
        nonbinding.transition(LimitRequest::SetExplicit(None)),
        Err(ConfigError::PolicyNotBindingBefore)
    );
    let narrow_capacity = AddressableCapacity::limited_for_test(100, 23);
    let clamped = NodeBudget::explicit(20, narrow_capacity).expect("visible clamp");
    assert_eq!(clamped.budget().ceiling(), 10);
    assert_eq!(
        derived.transition(LimitRequest::SetExplicit(Some(clamped.budget()))),
        Err(ConfigError::PolicyNotBindingAfter)
    );
}

#[test]
fn policy_moves_derive_and_request_maintenance() {
    let neither = state(None, None);
    let first = neither.transition(LimitRequest::SetPolicy(Some(policy(10)))).unwrap();
    assert_eq!(first.prospective().effective().map(NodeBudget::ceiling), Some(21));
    assert_eq!(first.maintenance_target(), Some(10));
    let first = first.publish(10).expect("first target has been reached");
    let lowered = first.transition(LimitRequest::SetPolicy(Some(policy(5)))).unwrap();
    assert_eq!(lowered.prospective().effective().map(NodeBudget::ceiling), Some(11));
    assert_eq!(lowered.maintenance_target(), Some(5));
    let lowered = lowered.publish(5).expect("lower target has been reached");
    let raised = lowered.transition(LimitRequest::SetPolicy(Some(policy(11)))).unwrap();
    assert_eq!(raised.prospective().effective().map(NodeBudget::ceiling), Some(23));
    assert_eq!(raised.maintenance_target(), None);
    let raised = raised.publish(5).expect("raising the target needs no maintenance");
    assert!(
        !raised
            .transition(LimitRequest::SetPolicy(Some(policy(11))))
            .unwrap()
            .changed()
    );
    let removed = raised.transition(LimitRequest::SetPolicy(None)).unwrap();
    assert_eq!(removed.publish(0).expect("removing the policy needs no maintenance"), neither);
    let explicit = state(Some(hard(30)), Some(policy(10)));
    let contracted = explicit.transition(LimitRequest::SetPolicy(Some(policy(5)))).unwrap();
    assert_eq!(contracted.prospective().effective().map(NodeBudget::ceiling), Some(30));
    assert_eq!(contracted.maintenance_target(), Some(5));
    let no_policy = explicit.transition(LimitRequest::SetPolicy(None)).unwrap();
    assert_eq!(no_policy.prospective().binding(), BindingSource::HardRelation);
    assert_eq!(no_policy.prospective().source(), LimitSource::Explicit);
    let nonbinding = explicit
        .transition(LimitRequest::SetPolicy(Some(policy(20))))
        .expect("nonbinding policy may be stored");
    assert_eq!(nonbinding.prospective().policy(), Some(policy(20)));
    assert_eq!(nonbinding.prospective().soft_target(), Some(14));
    assert_eq!(nonbinding.prospective().binding(), BindingSource::HardRelation);
    assert!(!neither.transition(LimitRequest::SetPolicy(None)).unwrap().changed());
}

#[test]
fn publication_waits_for_maintenance() {
    let committed = state(None, None);
    let change = committed.transition(LimitRequest::SetPolicy(Some(policy(10)))).unwrap();
    assert_eq!(change.prospective().effective().map(NodeBudget::ceiling), Some(21));
    let pending = change.publish(11).expect_err("maintenance target has not been reached");
    assert_eq!(pending.maintenance_target(), Some(10));
    let published = pending.publish(10).expect("maintenance has reached the target");
    assert_eq!(published.effective().map(NodeBudget::ceiling), Some(21));
    assert_eq!(published.soft_target(), Some(10));
}

#[test]
fn prospective_state_cannot_start_a_transition() {
    let committed = state(None, None);
    let pending = committed
        .transition(LimitRequest::SetPolicy(Some(policy(10))))
        .expect("checked first policy");
    assert_eq!(pending.maintenance_target(), Some(10));
    assert_eq!(
        pending.prospective().transition(LimitRequest::SetPolicy(Some(policy(10)))),
        Err(ConfigError::UnpublishedLimitState),
        "an unchanged request cannot bypass maintenance"
    );
    let published = pending.publish(10).expect("maintenance reached the target");
    let unchanged = published.transition(LimitRequest::SetPolicy(Some(policy(10)))).unwrap();
    assert!(!unchanged.changed());
    assert_eq!(unchanged.publish(10).unwrap(), published);
}
