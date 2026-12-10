// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Integer reconstruction conserves represented mass at every valid truncation.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `odd_background_conserves_at_every_truncation` | exact conservation across expanded and truncated images |

use torrust_mudlark::{Config, GvGraph};

#[test]
fn odd_background_conserves_at_every_truncation() {
    let mut graph = GvGraph::<u8, u64, 2>::new(Config {
        split_threshold: 1,
        depth_create: 3,
        depth_evict: 6,
        budget: None,
        alpha_relax: 0.5,
        bounded_eviction: true,
    });
    for (coordinate, weight) in [(0u8, 5u64), (0, 3), (2, 3)] {
        graph.observe(coordinate, weight);
    }
    let image = graph.extract();
    assert_eq!(image.total_energy(), 11);
    let first_root_layer = image
        .layers
        .iter()
        .position(|layer| {
            layer.transitions.iter().any(|entry| entry.depth == 0 && entry.start == 0)
                || layer.terminals.iter().any(|entry| entry.depth == 0 && entry.start == 0)
        })
        .expect("root entry is present");
    for max_layer in first_root_layer..image.layer_count() {
        let spans = image.reconstruct(max_layer);
        let reconstructed: u64 = spans.iter().map(|span| span.intensity).sum();
        assert_eq!(reconstructed, image.total_energy(), "layer {max_layer}");
        assert_eq!(graph.try_reconstruct(max_layer).unwrap(), spans);
    }
}
