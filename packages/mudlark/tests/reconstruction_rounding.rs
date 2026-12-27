// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Integer reconstruction conserves represented mass at every valid truncation.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `odd_background_conserves_at_every_truncation` | exact conservation across expanded and truncated images |
//! | `rounded_graph_bound_certifies_rootless_and_complete` | strict bound assessment before the root record and for a complete image |

mod support;

#[test]
fn odd_background_conserves_at_every_truncation() {
    let mut graph = support::checked_owner::<u8, u64, 2>(1, 3, None);
    for (coordinate, weight) in [(0u8, 5u64), (0, 3), (2, 3)] {
        graph.observe(coordinate, weight).expect("observation succeeds");
    }
    let graph = support::ready(&graph);
    let image = graph.extract();
    assert_eq!(image.root_total, 11);
    let first_root_layer = image
        .layers
        .iter()
        .position(|layer| {
            layer.transitions.iter().any(|entry| entry.depth == 0 && entry.start == 0)
                || layer.terminals.iter().any(|entry| entry.depth == 0 && entry.start == 0)
        })
        .expect("root entry is present");
    assert!(first_root_layer > 0, "fixture must include a rootless cutoff");
    for max_layer in 0..image.layer_count() {
        let spans = image.reconstruct(max_layer, torrust_mudlark::ValidationAcceptance::RequireValid);
        let reconstructed: u64 = spans.iter().map(|span| span.intensity).sum();
        assert_eq!(reconstructed, image.root_total, "layer {max_layer}");
        assert_eq!(
            graph
                .try_reconstruct(max_layer, torrust_mudlark::ValidationAcceptance::RequireValid)
                .unwrap(),
            spans
        );
    }
}

#[test]
fn rounded_graph_bound_certifies_rootless_and_complete() {
    let mut graph = support::checked_owner::<u8, f64, 2>(1.0, 3, None);
    for (coordinate, weight) in [(0u8, 5.0), (0, 3.0), (2, 3.0)] {
        graph.observe(coordinate, weight).expect("observation succeeds");
    }
    let graph = support::ready(&graph);
    let full = graph.extract();
    assert!(matches!(
        full.assess_validity(),
        torrust_mudlark::ImageValidation::Indeterminate(_)
    ));
    let complete = graph
        .try_reconstruct(usize::MAX, torrust_mudlark::ValidationAcceptance::RequireValid)
        .expect("the extracted root pair certifies complete rounded conservation");
    assert_eq!(complete.iter().map(|span| span.intensity).sum::<f64>(), full.root_total);
    let image = graph.extract_to(0);
    assert!(image.layers.is_empty(), "fixture must hide the root record");
    assert_eq!(image.root_total, 11.0);
    let spans = graph
        .try_reconstruct(0, torrust_mudlark::ValidationAcceptance::RequireValid)
        .expect("rootless rounded cutoff reconstructs under strict acceptance");
    assert_eq!(spans.iter().map(|span| span.intensity).sum::<f64>(), image.root_total);
}
