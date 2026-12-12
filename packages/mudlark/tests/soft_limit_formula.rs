// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! The committed operating target follows the effective ceiling and policy.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `soft_limit_follows_committed_inputs` | hard, policy and derived modes publish coherent targets |
//! | `populated_policy_contraction_publishes_after_removal` | a public contraction removes current terminals before publishing its new tuple |
//! | `invalid_hard_move_preserves_ready_storage` | a prospective binding refusal leaves storage, diagnostics and the committed tuple unchanged |
//! | `hard_moves_preserve_population_around_policy_changes` | hard changes publish without evictions in both contraction and growth sequences |

use torrust_mudlark::{
    AddressableCapacity, BindingSource, CheckedConfig, ConfigError, CreationDepth, GraphOwner, LimitSource, NodeBudget,
    OwnerMutationError, PolicyLimit, SplitThreshold,
};

#[test]
fn soft_limit_follows_committed_inputs() {
    let capacity = AddressableCapacity::for_graph::<u8, u64>();
    let hard = NodeBudget::explicit(101, capacity).unwrap().budget();
    let config = CheckedConfig::<u8, u64, 8>::new(
        SplitThreshold::new(u64::MAX).unwrap(),
        CreationDepth::new(6),
        Some(hard),
        None,
    )
    .unwrap();
    let mut owner = GraphOwner::from_checked(config);
    let hard_only = owner.ready_limits().unwrap();
    assert_eq!(hard_only.target, Some(50));
    assert_eq!(hard_only.source, LimitSource::Explicit);
    assert_eq!(hard_only.binding, BindingSource::HardRelation);

    let policy = PolicyLimit::new(24).unwrap();
    let change = owner.set_policy_limit(Some(policy)).unwrap();
    assert!(change.changed);
    assert_eq!(change.removed, 0);
    let constrained = owner.ready_limits().unwrap();
    assert_eq!(constrained.effective, Some(hard));
    assert_eq!(constrained.target, Some(24));
    assert_eq!(constrained.binding, BindingSource::Policy);

    let change = owner.set_hard_limit(None).unwrap();
    assert!(change.changed);
    assert_eq!(change.removed, 0);
    let derived = owner.ready_limits().unwrap();
    assert_eq!(derived.source, LimitSource::DerivedFromPolicy);
    assert_eq!(derived.effective.unwrap().ceiling(), 49);
    assert_eq!(derived.target, Some(24));
    assert_eq!(derived.binding, BindingSource::Both);
}

#[test]
fn populated_policy_contraction_publishes_after_removal() {
    let checked = CheckedConfig::<u64, u64, 8>::new(
        SplitThreshold::new(1).unwrap(),
        CreationDepth::new(8),
        None,
        Some(PolicyLimit::new(24).unwrap()),
    )
    .unwrap();
    let mut owner = GraphOwner::from_checked(checked);
    for cell in 0..128 {
        owner.observe(cell, 10u64).unwrap();
    }
    let before = owner.ready_limits().unwrap();
    assert!(before.live_count > 10, "fixture must require removals");
    assert_eq!(before.effective.unwrap().ceiling(), 49);
    let prior_evictions = owner.ready_diagnostics().unwrap().structural.evictions;

    let report = owner.set_policy_limit(Some(PolicyLimit::new(10).unwrap())).unwrap();
    let after = owner.ready_limits().unwrap();
    assert!(report.changed);
    assert_eq!(report.removed, before.live_count - 10);
    assert_eq!(after.live_count, 10);
    assert_eq!(after.effective.unwrap().ceiling(), 21);
    assert_eq!(after.target, Some(10));
    assert_eq!(after.source, LimitSource::DerivedFromPolicy);
    assert_eq!(after.binding, BindingSource::Both);
    assert_eq!(
        owner.ready_diagnostics().unwrap().structural.evictions - prior_evictions,
        u64::from(report.removed)
    );
}

#[test]
fn invalid_hard_move_preserves_ready_storage() {
    let capacity = AddressableCapacity::for_graph::<u64, u64>();
    let hard = NodeBudget::explicit(101, capacity).unwrap().budget();
    let checked = CheckedConfig::<u64, u64, 8>::new(
        SplitThreshold::new(1).unwrap(),
        CreationDepth::new(8),
        Some(hard),
        Some(PolicyLimit::new(24).unwrap()),
    )
    .unwrap();
    let mut owner = GraphOwner::from_checked(checked);
    owner.observe(16, 10u64).unwrap();
    let limits = owner.ready_limits().unwrap();
    let diagnostics = owner.ready_diagnostics().unwrap();
    let total = owner.ready().unwrap().total_sum();
    let invalid_hard = NodeBudget::explicit(40, capacity).unwrap().budget();

    assert_eq!(
        owner.set_hard_limit(Some(invalid_hard)),
        Err(OwnerMutationError::InvalidConfig(ConfigError::PolicyNotBindingAfter))
    );
    assert_eq!(owner.ready_limits(), Some(limits));
    assert_eq!(owner.ready_diagnostics(), Some(diagnostics));
    assert_eq!(owner.ready().unwrap().total_sum(), total);
    assert!(owner.degraded().is_none());

    let mut degraded = GraphOwner::from_degraded(owner.degrade());
    assert_eq!(degraded.set_hard_limit(None), Err(OwnerMutationError::AlreadyDegraded));
    assert!(degraded.ready().is_none());
}

#[test]
fn hard_moves_preserve_population_around_policy_changes() {
    let capacity = AddressableCapacity::for_graph::<u64, u64>();
    let wide = NodeBudget::explicit(101, capacity).unwrap().budget();
    let narrow = NodeBudget::explicit(50, capacity).unwrap().budget();
    let checked = CheckedConfig::<u64, u64, 8>::new(
        SplitThreshold::new(1).unwrap(),
        CreationDepth::new(8),
        Some(wide),
        Some(PolicyLimit::new(49).unwrap()),
    )
    .unwrap();
    let mut owner = GraphOwner::from_checked(checked);
    for cell in 0..128 {
        owner.observe(cell, 10u64).unwrap();
    }
    owner.set_policy_limit(Some(PolicyLimit::new(24).unwrap())).unwrap();
    let before_hard = owner.ready_limits().unwrap();
    let before_evictions = owner.ready_diagnostics().unwrap().structural.evictions;
    let contraction = owner.set_hard_limit(Some(narrow)).unwrap();
    let contracted = owner.ready_limits().unwrap();
    assert!(contraction.changed);
    assert_eq!(contraction.removed, 0, "hard contraction performs no eviction");
    assert_eq!(contracted.live_count, before_hard.live_count);
    assert_eq!(contracted.effective, Some(narrow));
    assert_eq!(contracted.target, Some(24));
    assert_eq!(contracted.binding, BindingSource::Both);

    let growth = owner.set_hard_limit(Some(wide)).unwrap();
    let expanded = owner.ready_limits().unwrap();
    assert!(growth.changed);
    assert_eq!(growth.removed, 0, "hard growth performs no eviction");
    assert_eq!(expanded.live_count, contracted.live_count);
    assert_eq!(expanded.effective, Some(wide));
    assert_eq!(expanded.target, Some(24));
    assert_eq!(expanded.binding, BindingSource::Policy);
    assert_eq!(owner.ready_diagnostics().unwrap().structural.evictions, before_evictions);
}
