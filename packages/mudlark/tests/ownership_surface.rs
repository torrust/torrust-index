// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Ready and degraded ownership surface.
//!
//! - `degradation_moves_storage_without_value_callbacks` checks the move boundary.
//! - `ready_clone_and_detached_image_remain_independent` checks prior owners.
//! - `owner_returns_its_actual_variant` checks installation and extraction.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};

use torrust_mudlark::{
    Accumulator, Config, DegradationCause, DegradedGraph, GraphOwner, GraphOwnership, GvGraph, Opaque, Unspecified, ValueDomain,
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

const fn config<V: Accumulator>(split_threshold: V) -> Config<V> {
    Config {
        split_threshold,
        depth_create: 3,
        depth_evict: 6,
        budget: None,
        alpha_relax: 0.75,
        bounded_eviction: true,
    }
}

#[test]
fn degradation_moves_storage_without_value_callbacks() {
    let graph = GvGraph::<u64, Probe, 8>::new(config(Probe(2)));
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
    assert!(matches!(owner.into_inner(), GraphOwnership::Degraded(_)));
    FORBID_VALUE_CALLBACKS.store(false, Ordering::SeqCst);
}

#[test]
fn ready_clone_and_detached_image_remain_independent() {
    let mut graph = GvGraph::<u64, u64, 8>::new(config(2));
    graph.observe(16, 5);
    let mut clone = graph.clone();
    let image = graph.extract();
    let degraded = graph.degrade();
    assert_eq!(degraded.cause(), DegradationCause::Requested);
    clone.observe(48, 3);
    assert_eq!(clone.total_sum(), 8);
    assert_eq!(image.total_energy(), 5);
}

#[test]
fn owner_returns_its_actual_variant() {
    let graph = GvGraph::<u64, u64, 8>::new(config(2));
    let owner = GraphOwner::new(graph);
    assert_eq!(owner.ready().map(GvGraph::total_sum), Some(0));
    assert!(owner.degraded().is_none());
    let ready = match owner.into_inner() {
        GraphOwnership::Ready(graph) => graph,
        GraphOwnership::Degraded(_) => panic!("ready ownership expected"),
    };
    let degraded = ready.degrade();
    let owner = GraphOwner::from_degraded(degraded);
    assert!(owner.ready().is_none());
    match owner.into_inner() {
        GraphOwnership::Ready(_) => panic!("degraded ownership expected"),
        GraphOwnership::Degraded(storage) => assert_eq!(storage.cause(), DegradationCause::Requested),
    }
}
