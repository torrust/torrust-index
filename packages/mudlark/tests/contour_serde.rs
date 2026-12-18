// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

#![cfg(feature = "serde")]

//! Contour result serialization at the public query boundary.
//!
//! # Test index
//!
//! | Test | Focus |
//! |------|-------|
//! | [`numeric_overlap_fields_do_not_decode_as_default_carrier`] | Former numeric fields cannot decode into the carrier-free result |
//! | [`undefined_rounded_overlap_serializes_as_null`] | A provider result with undefined cross energy loses that value in JSON |

use torrust_mudlark::testing::f64_default_config;
use torrust_mudlark::{BasisEdge, ContourRange, ContourRangeEnergy, Endpoint, F64Overlap, GraphOwner};

fn graph() -> GraphOwner<f64, f64, 4> {
    let mut owner = GraphOwner::from_checked(f64_default_config());
    for (coord, value) in [(2.0, 10.0), (6.0, 8.0), (10.0, 5.0), (14.0, 3.0)] {
        for _ in 0..10 {
            owner.observe(coord, value).expect("contour fixture observation");
        }
    }
    owner
}

const fn bounds() -> (BasisEdge<f64>, BasisEdge<f64>) {
    (BasisEdge(Endpoint::Value(0.0)), BasisEdge(Endpoint::Value(16.0)))
}

#[test]
fn numeric_overlap_fields_do_not_decode_as_default_carrier() {
    let owner = graph();
    let graph = owner.ready().expect("ready contour fixture");
    let (start, end) = bounds();
    let full = graph.contour_range(start, end).expect("full result");
    let energy = graph.contour_range_energy(start, end).expect("energy result");
    let full_json = serde_json::to_value(&full).expect("serialize full result");
    let energy_json = serde_json::to_value(energy).expect("serialize energy result");
    let decoded_full: ContourRange<f64, f64> = serde_json::from_value(full_json.clone()).expect("current full result decodes");
    let decoded_energy: ContourRangeEnergy<f64> =
        serde_json::from_value(energy_json.clone()).expect("current energy result decodes");
    assert_eq!(decoded_full, full);
    assert_eq!(decoded_energy, energy);
    for field in ["plateau_energy", "cross_plateau_energy"] {
        assert!(full_json[field].is_null());
        assert!(energy_json[field].is_null());
        let mut old_full = full_json.clone();
        old_full[field] = serde_json::json!(0.0);
        assert!(serde_json::from_value::<ContourRange<f64, f64>>(old_full).is_err());
        let mut old_energy = energy_json.clone();
        old_energy[field] = serde_json::json!(0.0);
        assert!(serde_json::from_value::<ContourRangeEnergy<f64>>(old_energy).is_err());
    }
}

#[test]
fn undefined_rounded_overlap_serializes_as_null() {
    let mut owner = graph();
    let graph = owner.ready().expect("ready contour fixture");
    let (start, end) = bounds();
    let finite_full = graph
        .contour_range_with_rounded(start, end, &F64Overlap)
        .expect("finite full result");
    let finite_energy = graph
        .contour_range_energy_with_rounded(start, end, &F64Overlap)
        .expect("finite energy result");
    let finite_full_json = serde_json::to_value(finite_full).expect("serialize finite full result");
    let finite_energy_json = serde_json::to_value(finite_energy).expect("serialize finite energy result");
    let decoded_full: ContourRange<f64, f64, f64> =
        serde_json::from_value(finite_full_json.clone()).expect("finite rounded full result decodes");
    let decoded_energy: ContourRangeEnergy<f64, f64> =
        serde_json::from_value(finite_energy_json.clone()).expect("finite rounded energy result decodes");
    assert!(decoded_full.cross_plateau_energy.is_finite());
    assert!(decoded_energy.cross_plateau_energy.is_finite());

    let root = graph.g_root();
    owner.decay(root, f64::INFINITY, 0.0).expect("infinite decay succeeds");
    let graph = owner.ready().expect("ready after decay");
    let full = graph
        .contour_range_with_rounded(start, end, &F64Overlap)
        .expect("full rounded result");
    let energy = graph
        .contour_range_energy_with_rounded(start, end, &F64Overlap)
        .expect("energy rounded result");
    assert!(full.cross_plateau_energy.is_nan());
    assert!(energy.cross_plateau_energy.is_nan());
    let full_json = serde_json::to_value(full).expect("serialize full result");
    let energy_json = serde_json::to_value(energy).expect("serialize energy result");
    assert!(full_json["cross_plateau_energy"].is_null());
    assert!(energy_json["cross_plateau_energy"].is_null());
    assert!(serde_json::from_value::<ContourRange<f64, f64, f64>>(full_json).is_err());
    assert!(serde_json::from_value::<ContourRangeEnergy<f64, f64>>(energy_json).is_err());
    let mut cross_only_full = finite_full_json;
    cross_only_full["cross_plateau_energy"] = serde_json::Value::Null;
    assert!(serde_json::from_value::<ContourRange<f64, f64, f64>>(cross_only_full).is_err());
    let mut cross_only_energy = finite_energy_json;
    cross_only_energy["cross_plateau_energy"] = serde_json::Value::Null;
    assert!(serde_json::from_value::<ContourRangeEnergy<f64, f64>>(cross_only_energy).is_err());
}
