// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Ready and degraded ownership surface.
//!
//! - `degradation_moves_storage_without_value_callbacks` checks the move boundary.
//! - `ready_snapshot_and_detached_image_remain_independent` checks owned storage and detached reads.
//! - `owner_moves_ready_and_degraded_storage` checks consuming degradation.
//! - `bulk_validation_tracks_the_outer_commit` checks ready refusal before the first write and degraded retention after one item.
//! - `bulk_iterator_unwinds_follow_the_commit` checks the same ownership boundary for an iterator panic.
//! - `bulk_conversion_and_destructor_unwinds_follow_the_commit` checks iterator setup and destruction at the same boundary.
//! - `user_arithmetic_unwind_before_write_keeps_ready_owner` checks pre-write panic ownership and a later valid operation.
//! - `degraded_owner_refuses_mutation_without_iterator_conversion` checks every owner mutation route refuses degraded storage before graph or iterator work.
//! - `unknown_decay_handle_panics_before_owner_arming` checks the programmer-error handle payload and ready state before any write.
//! - `late_unwind_degrades_each_value_policy` checks the outer boundary for exact, nonnegative IEEE, signed IEEE and opaque carriers.

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};

use torrust_mudlark::{
    Accumulator, CheckedConfig, CreationDepth, DegradationCause, DegradedGraph, GNodeId, GraphOwner, GvGraph, Inspectable,
    Observation, Opaque, OwnerMutationError, RepairFailure, SignedF64, SplitThreshold, Unspecified, ValueDomain,
};

static FORBID_VALUE_CALLBACKS: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, PartialOrd)]
struct Probe(u64);

impl fmt::Debug for Probe {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        assert!(
            !FORBID_VALUE_CALLBACKS.load(Ordering::SeqCst),
            "degradation formatted a value"
        );
        formatter.debug_tuple("Probe").field(&self.0).finish()
    }
}

impl Default for Probe {
    fn default() -> Self {
        assert!(
            !FORBID_VALUE_CALLBACKS.load(Ordering::SeqCst),
            "degradation defaulted a value"
        );
        Self(0)
    }
}

impl Accumulator for Probe {
    type Consistency = Opaque;
    type Addition = Unspecified;
    type Difference = Unspecified;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;

    fn zero() -> Self {
        assert!(!FORBID_VALUE_CALLBACKS.load(Ordering::SeqCst), "degradation requested zero");
        Self(0)
    }

    fn add(self, right: Self) -> Self {
        assert!(!FORBID_VALUE_CALLBACKS.load(Ordering::SeqCst), "degradation added values");
        Self(self.0 + right.0)
    }

    fn checked_add(self, right: Self) -> Option<Self> {
        assert!(!FORBID_VALUE_CALLBACKS.load(Ordering::SeqCst), "degradation checked addition");
        self.0.checked_add(right.0).map(Self)
    }

    fn sub(self, right: Self) -> Self {
        assert!(
            !FORBID_VALUE_CALLBACKS.load(Ordering::SeqCst),
            "degradation subtracted values"
        );
        Self(self.0 - right.0)
    }

    fn checked_sub(self, right: Self) -> Option<Self> {
        assert!(
            !FORBID_VALUE_CALLBACKS.load(Ordering::SeqCst),
            "degradation checked subtraction"
        );
        self.0.checked_sub(right.0).map(Self)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
struct PlainOpaque(f64);

impl Accumulator for PlainOpaque {
    type Consistency = Opaque;
    type Addition = Unspecified;
    type Difference = Unspecified;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;

    fn zero() -> Self {
        Self(0.0)
    }
    fn add(self, right: Self) -> Self {
        Self(self.0 + right.0)
    }
    fn checked_add(self, right: Self) -> Option<Self> {
        Some(self.add(right))
    }
    fn sub(self, right: Self) -> Self {
        Self(self.0 - right.0)
    }
    fn checked_sub(self, right: Self) -> Option<Self> {
        Some(self.sub(right))
    }
}

impl Inspectable for PlainOpaque {
    fn to_f64_approx(self) -> f64 {
        self.0
    }
    fn from_f64(value: f64) -> Self {
        Self(value)
    }
}

#[derive(Clone, Copy, Debug)]
struct PanickingDelta;

impl Observation<u64> for PanickingDelta {
    fn accumulate(_current: u64, _delta: Self) -> u64 {
        panic!("observation arithmetic failed")
    }
}

struct ConversionPanics;

impl IntoIterator for ConversionPanics {
    type Item = (f64, u64);
    type IntoIter = std::iter::Empty<Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        panic!("iterator conversion failed")
    }
}

struct DropPanics {
    item: Option<(f64, u64)>,
}

impl Iterator for DropPanics {
    type Item = (f64, u64);

    fn next(&mut self) -> Option<Self::Item> {
        self.item.take()
    }
}

impl Drop for DropPanics {
    fn drop(&mut self) {
        panic!("iterator destruction failed")
    }
}

fn config<C: torrust_mudlark::Coordinate, V: Accumulator, const N: u32>(split_threshold: V) -> CheckedConfig<C, V, N> {
    CheckedConfig::new(
        SplitThreshold::new(split_threshold).expect("positive split threshold"),
        CreationDepth::new(3),
        None,
        None,
    )
    .expect("valid graph configuration")
}

#[test]
fn degradation_moves_storage_without_value_callbacks() {
    let graph = GraphOwner::<u64, Probe, 8>::from_checked(config(Probe(2)));
    FORBID_VALUE_CALLBACKS.store(true, Ordering::SeqCst);
    let degraded = graph.degrade();
    let label = match degraded.cause() {
        DegradationCause::Requested => "requested",
        DegradationCause::Interrupted => "interrupted",
        _ => "other",
    };
    assert_eq!(label, "requested");
    let owner = GraphOwner::from_degraded(degraded);
    assert!(owner.ready().is_none());
    assert_eq!(owner.degraded().map(DegradedGraph::cause), Some(DegradationCause::Requested));
    assert_eq!(owner.degrade().cause(), DegradationCause::Requested);
    FORBID_VALUE_CALLBACKS.store(false, Ordering::SeqCst);
}

#[test]
fn ready_snapshot_and_detached_image_remain_independent() {
    let mut graph = GraphOwner::<u64, u64, 8>::from_checked(config(2));
    graph.observe(16, 5).expect("observation succeeds");
    let snapshot = graph.ready().expect("ready graph").clone();
    let image = graph.ready().expect("ready graph").extract();
    graph.observe(48, 3).expect("observation succeeds");
    let degraded = graph.degrade();
    assert_eq!(degraded.cause(), DegradationCause::Requested);
    assert_eq!(snapshot.total_sum(), 5);
    assert_eq!(image.total_energy(), 5);
}

#[test]
fn owner_moves_ready_and_degraded_storage() {
    let config = CheckedConfig::<u64, u64, 8>::new(SplitThreshold::new(2).unwrap(), CreationDepth::new(3), None, None).unwrap();
    let owner = GraphOwner::from_checked(config);
    assert_eq!(owner.ready().map(GvGraph::total_sum), Some(0));
    assert!(owner.degraded().is_none());
    let degraded = owner.degrade();
    assert_eq!(degraded.cause(), DegradationCause::Requested);
    let owner = GraphOwner::from_degraded(degraded);
    assert!(owner.ready().is_none());
    assert_eq!(owner.degrade().cause(), DegradationCause::Requested);
}

#[test]
fn bulk_validation_tracks_the_outer_commit() {
    let mut before = GraphOwner::<f64, u64, 8>::from_checked(config(2));
    let refusal = before.extend_observations([(f64::NAN, 1u64)]);
    assert!(matches!(
        refusal,
        Err(OwnerMutationError::Refused(RepairFailure::Validation {
            operation: "observe()",
            reason: "coordinate is NaN"
        }))
    ));
    assert!(before.ready().is_some(), "a refused first item keeps ready ownership");
    before.observe(1.0, 1u64).expect("later valid observation succeeds");

    let mut after = GraphOwner::<f64, u64, 8>::from_checked(config(2));
    let refusal = after.extend_observations([(1.0, 1u64), (f64::NAN, 1u64)]);
    assert!(matches!(
        refusal,
        Err(OwnerMutationError::Interrupted(RepairFailure::Validation {
            operation: "observe()",
            reason: "coordinate is NaN"
        }))
    ));
    assert!(after.ready().is_none(), "a refused later item retains degraded ownership");
    assert!(after.degraded().is_some());
    assert_eq!(after.observe(2.0, 1u64), Err(OwnerMutationError::AlreadyDegraded));
}

#[test]
fn bulk_iterator_unwinds_follow_the_commit() {
    let panic_after = || std::iter::from_fn(|| -> Option<(f64, u64)> { panic!("iterator failed") });
    let mut before = GraphOwner::<f64, u64, 8>::from_checked(config(2));
    let first = catch_unwind(AssertUnwindSafe(|| before.extend_observations(panic_after())));
    let payload = first.expect_err("iterator must panic before yielding an item");
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"iterator failed"));
    assert!(
        before.ready().is_some(),
        "an iterator panic before the first write keeps readiness"
    );

    let mut after = GraphOwner::<f64, u64, 8>::from_checked(config(2));
    let items = std::iter::once((1.0, 1u64)).chain(panic_after());
    let later = catch_unwind(AssertUnwindSafe(|| after.extend_observations(items)));
    let payload = later.expect_err("iterator must panic after a committed item");
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"iterator failed"));
    assert!(
        after.ready().is_none(),
        "an iterator panic after the first write retains degradation"
    );
    assert!(after.degraded().is_some());
}

#[test]
fn bulk_conversion_and_destructor_unwinds_follow_the_commit() {
    let mut conversion = GraphOwner::<f64, u64, 8>::from_checked(config(2));
    let payload = catch_unwind(AssertUnwindSafe(|| conversion.extend_observations(ConversionPanics)))
        .expect_err("iterator conversion did not panic");
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"iterator conversion failed"));
    assert!(
        conversion.ready().is_some(),
        "conversion before the first write preserves readiness"
    );

    let mut empty = GraphOwner::<f64, u64, 8>::from_checked(config(2));
    let payload = catch_unwind(AssertUnwindSafe(|| empty.extend_observations(DropPanics { item: None })))
        .expect_err("empty iterator destruction did not panic");
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"iterator destruction failed"));
    assert!(
        empty.ready().is_some(),
        "destruction before the first write preserves readiness"
    );

    let mut committed = GraphOwner::<f64, u64, 8>::from_checked(config(2));
    let payload = catch_unwind(AssertUnwindSafe(|| {
        committed.extend_observations(DropPanics { item: Some((1.0, 1)) })
    }))
    .expect_err("committed iterator destruction did not panic");
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"iterator destruction failed"));
    assert!(
        committed.ready().is_none(),
        "destruction after a committed item retains degradation"
    );
    assert!(committed.degraded().is_some());
}

#[test]
fn user_arithmetic_unwind_before_write_keeps_ready_owner() {
    let mut owner = GraphOwner::<u64, u64, 8>::from_checked(config(2));
    let result = catch_unwind(AssertUnwindSafe(|| owner.observe(16, PanickingDelta)));
    let payload = result.expect_err("observation arithmetic must panic during preparation");
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"observation arithmetic failed"));
    assert!(owner.ready().is_some(), "pre-write user arithmetic did not arm ownership");
    owner.observe(16, 1u64).expect("later valid observation succeeds");
    assert_eq!(owner.ready().expect("ready after later success").total_sum(), 1);
}

#[test]
fn degraded_owner_refuses_mutation_without_iterator_conversion() {
    let ready = GraphOwner::<f64, u64, 8>::from_checked(config(2));
    let root = ready.ready().expect("ready graph").g_root();
    let mut owner = GraphOwner::from_degraded(ready.degrade());

    assert_eq!(owner.observe(1.0, 1u64), Err(OwnerMutationError::AlreadyDegraded));
    assert_eq!(owner.decay(root, 1.0, 0.0), Err(OwnerMutationError::AlreadyDegraded));
    assert_eq!(
        owner.extend_observations(ConversionPanics),
        Err(OwnerMutationError::AlreadyDegraded)
    );
    assert_eq!(owner.maintain(), Err(OwnerMutationError::AlreadyDegraded));
    assert_eq!(owner.set_hard_limit(None), Err(OwnerMutationError::AlreadyDegraded));
    assert_eq!(owner.set_policy_limit(None), Err(OwnerMutationError::AlreadyDegraded));
    assert!(owner.ready().is_none());
    assert!(owner.ready_limits().is_none());
    assert!(owner.ready_diagnostics().is_none());
    assert_eq!(owner.degraded().map(DegradedGraph::cause), Some(DegradationCause::Requested));
}

#[test]
fn late_unwind_degrades_each_value_policy() {
    fn exercise<V: Accumulator + Inspectable>(threshold: V, value: V) {
        let mut owner = GraphOwner::<u64, V, 8>::from_checked(config(threshold));
        let mut requested = false;
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            owner.extend_observations(std::iter::from_fn(|| {
                assert!(!requested, "next bulk item failed");
                requested = true;
                Some((42, value))
            }))
        }));
        let payload = outcome.expect_err("iterator must unwind after a committed observation");
        assert_eq!(payload.downcast_ref::<&str>(), Some(&"next bulk item failed"));
        assert!(
            owner.ready().is_none(),
            "committed bulk work cannot publish ready storage on unwind"
        );
        assert!(owner.degraded().is_some());
        assert_eq!(owner.observe(100, value), Err(OwnerMutationError::AlreadyDegraded));
    }

    exercise(5u64, 1u64);
    exercise(5.0f64, 1.0f64);
    exercise(SignedF64(5.0), SignedF64(1.0));
    exercise(PlainOpaque(5.0), PlainOpaque(1.0));
}

#[test]
fn unknown_decay_handle_panics_before_owner_arming() {
    let mut owner = GraphOwner::<u64, u64, 8>::from_checked(config(2));
    let unknown = GNodeId::from_parts(1000, 0);

    let result = catch_unwind(AssertUnwindSafe(|| owner.decay(unknown, 1.0, 0.0)));
    let payload = result.expect_err("unknown decay handle must panic before writing");
    let expected = format!(
        "decay: root handle (index {}, generation {}) does not refer to a live G-node",
        unknown.index(),
        unknown.generation()
    );
    assert_eq!(payload.downcast_ref::<String>(), Some(&expected));
    assert!(owner.ready().is_some(), "unknown handle panics before owner arming");
    owner.observe(42, 1u64).expect("ready owner remains usable");
}
