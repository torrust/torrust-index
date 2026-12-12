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
//! | `pincer_even_extent_emits_both_middle_coordinates` | an even extent visits each center coordinate once |
//! | `declared_extents_accept_max_and_reject_overflow` | included endpoints, not exclusive ends, are validated |
//! | `pulse_decay_clips_a_top_end_neighborhood` | wide clipping and inclusive width stay representable |
//! | `repulsion_rejects_unrepresentable_upper_extent` | upper-side overflow is refused before generation |

use torrust_mudlark::testing::{GraphCreator, Plan, default_config};

type UPlan = Plan<u64, u64>;
type InvalidCase = (&'static str, &'static str, fn() -> UPlan);

fn assert_refusal<T>(name: &str, expected: &str, build: impl FnOnce() -> T + std::panic::UnwindSafe) {
    let result = std::panic::catch_unwind(build);
    let Err(payload) = result else {
        panic!("{name} accepted an invalid parameter");
    };
    let message = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .expect("refusal panic has a text payload");
    assert!(message.contains(expected), "{name} panicked for another reason: {message}");
}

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
        ("spread", "spread domain must be positive", || UPlan::new().spread(0, 1, 0)),
        ("sweep", "sweep domain must be positive", || UPlan::new().sweep(0, 0)),
        ("skewed", "skewed domain must be positive", || UPlan::new().skewed(0, 0)),
        ("random spray", "random spray domain must be positive", || {
            UPlan::new().random_spray(1, 0, 1, 0)
        }),
        ("bit-flip walk", "bit-flip domain must be positive", || {
            UPlan::new().bit_flip_walk(0, 1, 0)
        }),
        ("checkerboard", "checkerboard domain must be positive", || {
            UPlan::new().checkerboard(0, 1, 1, 0)
        }),
        ("golden spiral", "spiral domain must be positive", || {
            UPlan::new().golden_spiral(0, 1, 0)
        }),
        ("diamond", "diamond domain must contain two coordinates", || {
            UPlan::new().diamond(1, 1, 0)
        }),
        ("sibling flood", "sibling domain must contain two coordinates", || {
            UPlan::new().sibling_flood(1, 1, 1, 0)
        }),
        ("mirrored growth", "mirrored domain must contain two coordinates", || {
            UPlan::new().mirrored_growth(1, 1, 0)
        }),
        ("interleaved hotspots", "hotspot count must be positive", || {
            UPlan::new().interleaved_hotspots(0, 0, 1, 1, 0, 0)
        }),
        ("cousin rivalry", "cousin width must be positive", || {
            UPlan::new().cousin_rivalry(0, 1, 0, 1, 1, 0)
        }),
        ("pulse domain", "pulse domain must be positive", || {
            UPlan::new().pulse_decay(0, 0, 1, 0, 0)
        }),
        ("pulse center", "pulse center must lie in the domain", || {
            UPlan::new().pulse_decay(1, 1, 1, 0, 0)
        }),
        ("fractal depth", "fractal depth must not exceed 63", || {
            UPlan::new().fractal_spray(2, 1, 64)
        }),
        ("nested levels", "nested burst levels must not exceed 63", || {
            UPlan::new().nested_bursts(2, 1, 64, 0)
        }),
        ("ladder bits", "ladder bits must not exceed 64", || {
            UPlan::new().depth_ladder(65, 1, 0)
        }),
    ];
    for (name, expected, build) in cases {
        assert_refusal(name, expected, build);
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
    drop(GraphCreator::<u64, u64, 8>::new(default_config()).spread(0, 1, 0));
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
fn pincer_even_extent_emits_both_middle_coordinates() {
    let plan = UPlan::new().pincer(u64::MAX - 3, u64::MAX, 1, 1);
    assert_eq!(
        plan.observations,
        [(u64::MAX - 3, 1), (u64::MAX, 1), (u64::MAX - 2, 1), (u64::MAX - 1, 1)]
    );
}

#[test]
fn declared_extents_accept_max_and_reject_overflow() {
    let included = UPlan::new().interleaved_hotspots(u64::MAX - 2, 3, 1, 1, 1, 3);
    assert_eq!(included.observations.last(), Some(&(u64::MAX, 1)));
    assert_refusal("hotspot extent", "hotspot extent exceeds the coordinate range", || {
        UPlan::new().interleaved_hotspots(u64::MAX - 1, 3, 1, 1, 0, 0)
    });

    let cousins = UPlan::new().cousin_rivalry(u64::MAX - 1, 0, 2, 1, 1, 2);
    assert_eq!(cousins.observations[0].0, u64::MAX - 1);
    assert_refusal("cousin extent", "first cousin extent exceeds the coordinate range", || {
        UPlan::new().cousin_rivalry(u64::MAX, 0, 2, 1, 1, 0)
    });

    let stairs = UPlan::new().staircase(u64::MAX, 2, 1, 1);
    assert_eq!(stairs.observations.last().map(|(coordinate, _)| *coordinate), Some(u64::MAX));
    assert_refusal("staircase extent", "staircase extent exceeds the coordinate range", || {
        UPlan::new().staircase(u64::MAX, 3, 0, 1)
    });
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
    assert_refusal(
        "repulsion extent",
        "repulsion upper extent exceeds the coordinate range",
        || UPlan::new().repulsion_walk(u64::MAX, 1, 1, 0),
    );
}
