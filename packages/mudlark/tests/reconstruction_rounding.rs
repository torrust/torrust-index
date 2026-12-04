// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Integer reconstruction loss can exceed the requested depth.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `rounding_loss_counts_expansions_not_depth` | several odd baselines lose units at one depth |

use torrust_mudlark::{Config, GvGraph};

#[test]
fn rounding_loss_counts_expansions_not_depth() {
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
    let spans = image.reconstruct(image.layer_count().saturating_sub(1));
    let reconstructed: u64 = spans.iter().map(|span| span.intensity).sum();
    assert_eq!(image.total_energy(), 11);
    assert_eq!(image.total_energy().abs_diff(reconstructed), 3);
}
