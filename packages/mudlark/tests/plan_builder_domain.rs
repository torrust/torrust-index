// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Workload builder coordinates near the top of the `u64` domain.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `fractal_spray_uses_wide_midpoint_product` | dyadic midpoint arithmetic remains representable |
//! | `neighborhood_burst_clips_upper_endpoint` | a top-end burst remains in range |
//! | `invalid_divisors_and_shifts_refuse_even_without_output` | structural parameters are validated at entry |
//! | `burst_rejects_invalid_spread_domain_before_hotspot` | delegated spread validation precedes the hot phase |
//! | `graph_creator_preserves_plan_rejection` | fluent delegation does not bypass validation |
//! | `depth_ladder_accepts_full_width` | the inclusive shift boundary remains valid |
//! | `pincer_at_max_stops_after_its_endpoint` | the final coordinate does not overflow progression |
//! | `declared_extents_accept_max_and_reject_overflow` | included endpoints, not exclusive ends, are validated |
//! | `pulse_decay_clips_a_top_end_neighborhood` | wide clipping and inclusive width stay representable |
//! | `repulsion_rejects_unrepresentable_upper_extent` | upper-side overflow is refused before generation |

use torrust_mudlark::testing::{GraphCreator, Plan, default_config};

type UPlan = Plan<u64, u64>;
type InvalidCase = (&'static str, fn() -> UPlan);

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

#[test]
fn invalid_divisors_and_shifts_refuse_even_without_output() {
    let cases: &[InvalidCase] = &[
        ("spread", || UPlan::new().spread(0, 1, 0)),
        ("sweep", || UPlan::new().sweep(0, 0)),
        ("skewed", || UPlan::new().skewed(0, 0)),
        ("random spray", || UPlan::new().random_spray(1, 0, 1, 0)),
        ("bit-flip walk", || UPlan::new().bit_flip_walk(0, 1, 0)),
        ("checkerboard", || UPlan::new().checkerboard(0, 1, 1, 0)),
        ("golden spiral", || UPlan::new().golden_spiral(0, 1, 0)),
        ("diamond", || UPlan::new().diamond(1, 1, 0)),
        ("sibling flood", || UPlan::new().sibling_flood(1, 1, 1, 0)),
        ("mirrored growth", || UPlan::new().mirrored_growth(1, 1, 0)),
        ("interleaved hotspots", || UPlan::new().interleaved_hotspots(0, 0, 1, 1, 0, 0)),
        ("cousin rivalry", || UPlan::new().cousin_rivalry(0, 1, 0, 1, 1, 0)),
        ("pulse domain", || UPlan::new().pulse_decay(0, 0, 1, 0, 0)),
        ("pulse center", || UPlan::new().pulse_decay(1, 1, 1, 0, 0)),
        ("fractal depth", || UPlan::new().fractal_spray(2, 1, 64)),
        ("nested levels", || UPlan::new().nested_bursts(2, 1, 64, 0)),
        ("ladder bits", || UPlan::new().depth_ladder(65, 1, 0)),
    ];
    for (name, build) in cases {
        assert!(
            std::panic::catch_unwind(build).is_err(),
            "{name} accepted an invalid structural parameter"
        );
    }
    assert_eq!(UPlan::new().spread(1, 1, 0).observations, Vec::new());
}

#[test]
#[should_panic(expected = "spread domain must be positive")]
fn burst_rejects_invalid_spread_domain_before_hotspot() {
    drop(UPlan::new().burst(0, 1, 0, 7, 1, 1));
}

#[test]
#[should_panic(expected = "spread domain must be positive")]
fn graph_creator_preserves_plan_rejection() {
    drop(GraphCreator::<u64, u64>::new(default_config()).spread(0, 1, 0));
}

#[test]
fn depth_ladder_accepts_full_width() {
    let plan = UPlan::new().depth_ladder(64, 1, 1);
    assert_eq!(plan.observations.len(), 65);
    assert!(plan.observations.iter().any(|&(coordinate, _)| coordinate == 1u64 << 63));
}

#[test]
fn pincer_at_max_stops_after_its_endpoint() {
    let plan = UPlan::new().pincer(u64::MAX, u64::MAX, 1, 1);
    assert_eq!(plan.observations, [(u64::MAX, 1)]);
    assert_eq!(UPlan::new().pincer(2, 1, 1, 1).observations, Vec::new());
}

#[test]
fn declared_extents_accept_max_and_reject_overflow() {
    let included = UPlan::new().interleaved_hotspots(u64::MAX - 2, 3, 1, 1, 1, 3);
    assert_eq!(included.observations.last(), Some(&(u64::MAX, 1)));
    assert!(std::panic::catch_unwind(|| UPlan::new().interleaved_hotspots(u64::MAX - 1, 3, 1, 1, 0, 0)).is_err());

    let cousins = UPlan::new().cousin_rivalry(u64::MAX - 1, 0, 2, 1, 1, 2);
    assert_eq!(cousins.observations[0].0, u64::MAX - 1);
    assert!(std::panic::catch_unwind(|| UPlan::new().cousin_rivalry(u64::MAX, 0, 2, 1, 1, 0)).is_err());

    let stairs = UPlan::new().staircase(u64::MAX, 2, 1, 1);
    assert_eq!(stairs.observations.last().map(|(coordinate, _)| *coordinate), Some(u64::MAX));
    assert!(std::panic::catch_unwind(|| UPlan::new().staircase(u64::MAX, 3, 0, 1)).is_err());
}

#[test]
fn pulse_decay_clips_a_top_end_neighborhood() {
    let plan = UPlan::new().pulse_decay(u64::MAX - 1, u64::MAX, 1, 3, 3);
    let coordinates: Vec<_> = plan.observations.iter().map(|&(coordinate, _)| coordinate).collect();
    assert_eq!(
        coordinates,
        [
            u64::MAX - 1,
            u64::MAX - 1,
            u64::MAX - 1,
            u64::MAX - 2,
            u64::MAX - 1,
            u64::MAX - 2,
            u64::MAX - 3,
            u64::MAX - 2,
            u64::MAX - 1,
        ]
    );
}

#[test]
fn repulsion_rejects_unrepresentable_upper_extent() {
    assert!(std::panic::catch_unwind(|| UPlan::new().repulsion_walk(u64::MAX, 1, 1, 0)).is_err());
}
