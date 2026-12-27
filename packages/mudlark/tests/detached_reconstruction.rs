// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Public detached reconstruction witnesses.
//!
//! - `literal_image_keeps_equality_and_fallible_scalar_behavior`: existing
//!   image fields remain constructible and comparable, while a scalar image
//!   cannot certify a negative rounded residual.
//! - `graph_reconstruction_uses_private_evidence`: graph extraction provides
//!   a clamp after eviction while the scalar image refuses the same residual.
//! - `serde_round_trip_keeps_wire_shape_but_loses_evidence`: serialization
//!   retains scalar image behavior and cannot create a certificate.

use torrust_mudlark::{Endpoint, Layer, Pewei, ReconstructionError, Terminal, Transition};

mod support;

fn literal_image() -> Pewei<u64, f32> {
    Pewei {
        domain_start: 0,
        domain_end: Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        root_total: 1.0,
        v_depth_limit: Some(1),
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: Endpoint::Value(256),
                    baseline: 2f32.powi(-24),
                    total: 1.0,
                    children_total: 1.0 - 2f32.powi(-24),
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![Terminal {
                    start: 0,
                    end: Endpoint::Value(128),
                    intensity: 1.0,
                    depth: 1,
                    v_depth: 1,
                }],
            },
        ],
    }
}

#[test]
fn literal_image_keeps_equality_and_fallible_scalar_behavior() {
    let image = literal_image();
    assert_eq!(image, image.clone());
    assert_eq!(
        image.try_reconstruct(1, torrust_mudlark::ValidationAcceptance::AcceptValidOrIndeterminate),
        Err(ReconstructionError::NegativeWithoutEvidence)
    );
}

#[test]
fn graph_reconstruction_uses_private_evidence() {
    let mut owner = support::checked_owner::<u64, f32, 8>(5.0, 5, Some(48));
    for step in 0..400u64 {
        owner.observe(255 - (step * 73) % 256, 1.1).expect("fixture observation");
    }
    let graph = support::ready(&owner);
    assert!(graph.structural_mutation_counts().evictions > 0);
    let nodes: Vec<_> = graph.layers().map(|(_, node)| node).collect();
    let mut witnessed = false;
    'candidate: for parent in nodes.iter().filter(|node| node.own > 0.0) {
        let Some(child) = nodes
            .iter()
            .find(|node| node.parent == Some(parent.gnode_id) && node.start == parent.start)
        else {
            continue;
        };
        let Some(right) = nodes
            .iter()
            .find(|node| node.parent == Some(parent.gnode_id) && node.start > parent.start)
        else {
            continue;
        };
        let mut trial = support::checked_owner::<u64, f32, 8>(5.0, 5, Some(48));
        for step in 0..400u64 {
            trial.observe(255 - (step * 73) % 256, 1.1).expect("replayed observation");
        }
        trial
            .decay(parent.gnode_id, 2f64.powi(-24) / f64::from(parent.own), 0.0)
            .expect("parent decay");
        trial.decay(right.gnode_id, 0.0, 0.0).expect("right decay");
        trial.observe(right.start, 2f32.powi(-27)).expect("right observation");
        let prior_child_sum = support::ready(&trial)
            .layers()
            .find(|(_, node)| node.gnode_id == child.gnode_id)
            .unwrap()
            .1
            .sum;
        trial.observe(child.start, 1.0 - prior_child_sum).expect("child observation");
        let image = support::ready(&trial).extract();
        for limit in 0..image.layer_count() {
            let scalar = support::ready(&trial).extract_to(u32::try_from(limit).unwrap());
            let has_child = |start| {
                scalar.layers.iter().any(|layer| {
                    layer
                        .transitions
                        .iter()
                        .any(|tr| tr.start == start && tr.depth == parent.depth + 1)
                        || layer
                            .terminals
                            .iter()
                            .any(|terminal| terminal.start == start && terminal.depth == parent.depth + 1)
                })
            };
            let has_parent = scalar.layers.iter().any(|layer| {
                layer
                    .transitions
                    .iter()
                    .any(|tr| tr.start == parent.start && tr.depth == parent.depth)
            });
            if has_parent
                && has_child(child.start)
                && !has_child(right.start)
                && scalar.try_reconstruct(limit, torrust_mudlark::ValidationAcceptance::AcceptValidOrIndeterminate)
                    == Err(ReconstructionError::NegativeWithoutEvidence)
                && support::ready(&trial)
                    .try_reconstruct(limit, torrust_mudlark::ValidationAcceptance::AcceptValidOrIndeterminate)
                    .is_ok_and(|spans| {
                        spans
                            .iter()
                            .any(|span| span.start == right.start && span.end == right.end && span.intensity == 0.0)
                    })
            {
                witnessed = true;
                break 'candidate;
            }
        }
    }
    assert!(witnessed, "no certified clamp after budget eviction");
}

#[cfg(feature = "serde")]
#[test]
fn serde_round_trip_keeps_wire_shape_but_loses_evidence() {
    let image = literal_image();
    let encoded = serde_json::to_string(&image).unwrap();
    let restored: Pewei<u64, f32> = serde_json::from_str(&encoded).unwrap();
    assert_eq!(restored, image);
    assert_eq!(
        restored.try_reconstruct(1, torrust_mudlark::ValidationAcceptance::AcceptValidOrIndeterminate),
        Err(ReconstructionError::NegativeWithoutEvidence)
    );
}
