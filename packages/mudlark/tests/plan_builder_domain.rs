// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Workload builder coordinates near the top of the `u64` domain.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `fractal_spray_uses_wide_midpoint_product` | dyadic midpoint arithmetic remains representable |
//! | `neighborhood_burst_clips_upper_endpoint` | a top-end burst remains in range |

use torrust_mudlark::testing::Plan;

#[test]
fn fractal_spray_uses_wide_midpoint_product() {
    let plan = Plan::<u64, u64>::new().fractal_spray(1u64 << 63, 1, 2);
    let coordinates: Vec<_> = plan.observations.iter().map(|&(coordinate, _)| coordinate).collect();
    assert_eq!(coordinates, [1u64 << 62, 1u64 << 61, 3u64 << 61]);
}

#[test]
fn neighborhood_burst_clips_upper_endpoint() {
    let plan = Plan::<u64, u64>::new().neighborhood_burst(u64::MAX, 1, 1, 2);
    let coordinates: Vec<_> = plan.observations.iter().map(|&(coordinate, _)| coordinate).collect();
    assert_eq!(coordinates, [u64::MAX - 1, u64::MAX]);
}
