// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

use torrust_mudlark::{ConsistencyPolicy, IeeeF64};

// The names and inherited bounds type-check for a supplied value. The
// compile-fail examples in the policy module cover construction and graph
// access, so this test does not obtain a value of any association.

fn name_associations<P: ConsistencyPolicy<f64>>() {
    let evidence: Option<P::Evidence> = None;
    let radius: Option<P::Radius> = None;
    let plateaus: Option<P::PlateauRadii<u64>> = None;
    assert!(evidence.is_none() && radius.is_none() && plateaus.is_none());
}

fn inherited_capabilities<P: ConsistencyPolicy<f64>>(evidence: &P::Evidence, radius: P::Radius, plateaus: &P::PlateauRadii<u64>) {
    drop(((*evidence).clone(), format!("{evidence:?}")));
    let copied = radius;
    assert_eq!(copied, radius);
    drop(format!("{radius:?}"));
    drop(((*plateaus).clone(), format!("{plateaus:?}")));
}

#[test]
fn sealed_association_bounds_are_visible_downstream() {
    name_associations::<IeeeF64>();
    let _ = inherited_capabilities::<IeeeF64>;
}
