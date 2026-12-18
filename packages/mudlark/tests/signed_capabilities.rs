// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Sampling capability boundaries: signed graphs keep operations that need
//! no proportional weights, and a declared weight capability enables sampling
//! whatever the consistency policy.
//!
//! # Test index
//!
//! | Test | Focus |
//! | --- | --- |
//! | [`signed_graphs_keep_observation_query_extraction_and_width`] | Both signed carriers retain geometry and graph operations |
//! | [`opaque_weight_capability_enables_sampling`] | Opaque policy does not remove a declared weight capability |

mod support;

use std::sync::atomic::{AtomicUsize, Ordering};

use torrust_mudlark::{
    Accumulator, Extent, Inspectable, Opaque, SignedF32, SignedF64, Unspecified, ValueDomain, Weighable, WeightedSampler,
};

static WEIGHT_CALLS: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
struct OpaqueWeight(f64);

impl Accumulator for OpaqueWeight {
    type Consistency = Opaque;
    type Addition = Unspecified;
    type Difference = Unspecified;
    const DOMAIN: ValueDomain = ValueDomain::NonNegative;

    fn zero() -> Self {
        Self(0.0)
    }
    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
    fn checked_add(self, other: Self) -> Option<Self> {
        Some(Self(self.0 + other.0))
    }
    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }
    fn checked_sub(self, other: Self) -> Option<Self> {
        Some(Self(self.0 - other.0))
    }
}

impl Inspectable for OpaqueWeight {
    fn to_f64_approx(self) -> f64 {
        self.0
    }
    fn from_f64(value: f64) -> Self {
        Self(value)
    }
}

impl Weighable for OpaqueWeight {
    fn weight(self) -> f64 {
        WEIGHT_CALLS.fetch_add(1, Ordering::Relaxed);
        self.0
    }
}

#[test]
fn signed_graphs_keep_observation_query_extraction_and_width() {
    let mut narrow = support::checked_owner::<u64, SignedF32, 8>(SignedF32(5.0), 3, None);
    let mut wide = support::checked_owner::<u64, SignedF64, 8>(SignedF64(5.0), 3, None);
    for _ in 0..20 {
        narrow.observe(42, SignedF32(10.0)).expect("signed observation");
        wide.observe(42, SignedF64(10.0)).expect("signed observation");
    }
    narrow.observe(200, SignedF32(1.0)).expect("positive signed observation");
    narrow.observe(200, SignedF32(-5.0)).expect("negative signed observation");
    wide.observe(200, SignedF64(1.0)).expect("positive signed observation");
    wide.observe(200, SignedF64(-5.0)).expect("negative signed observation");
    assert_eq!(support::ready(&narrow).get(200).intensity, SignedF32(-4.0));
    assert_eq!(support::ready(&wide).get(200).intensity, SignedF64(-4.0));
    assert!(support::ready(&narrow).get(42).intensity.0 > 0.0);
    assert!(support::ready(&wide).get(42).intensity.0 > 0.0);
    for image in [
        support::ready(&narrow).extract().layers.len(),
        support::ready(&wide).extract().layers.len(),
    ] {
        assert!(image > 0);
    }
    let narrow_image = support::ready(&narrow).extract();
    let wide_image = support::ready(&wide).extract();
    for transition in narrow_image.layers.iter().flat_map(|layer| &layer.transitions) {
        assert_eq!(
            transition.width(),
            Extent::Value(transition.end.value().unwrap() - transition.start)
        );
    }
    for transition in wide_image.layers.iter().flat_map(|layer| &layer.transitions) {
        assert_eq!(
            transition.width(),
            Extent::Value(transition.end.value().unwrap() - transition.start)
        );
    }
}

#[test]
fn opaque_weight_capability_enables_sampling() {
    let mut graph = support::checked_owner::<u64, OpaqueWeight, 8>(OpaqueWeight(1.0), 3, None);
    graph.observe(42, OpaqueWeight(1.0)).expect("opaque observation");
    graph.observe(200, OpaqueWeight(1.0)).expect("second opaque observation");
    let ready = support::ready(&graph);
    WEIGHT_CALLS.store(0, Ordering::Relaxed);
    let inherent = ready.sample(&mut support::FixedRng(0.0)).expect("weight is positive");
    let generic = WeightedSampler::sample(ready, &mut support::FixedRng(0.0)).expect("generic sampling");
    assert_eq!(inherent, generic);
    assert!(inherent.intensity.0 > 0.0);
    assert!(
        WEIGHT_CALLS.load(Ordering::Relaxed) > 0,
        "sampling must weigh structural children"
    );
}
