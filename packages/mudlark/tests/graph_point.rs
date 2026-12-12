// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Integration tests for **`GvGraph::get()` point queries**.
//!
//! `get(coord)` is the primary read path: given a coordinate it
//! descends the g-tree and returns the leaf `Cell` that contains it.
//! These tests verify correct routing through empty, shallow, and deep
//! trees, intensity accumulation, domain-boundary clamping, dyadic
//! cell alignment, consistency with `sample()`, and behaviour after
//! eviction — across both `u64` and `f64` coordinate types.
//!
//! # Test index
//!
//! ## Empty / single-node graph
//!
//! | Test | Focus |
//! |------|-------|
//! | [`get_single_node_returns_root`] | fresh graph returns full-domain root cell |
//! | [`get_single_node_any_coord`] | any coordinate maps to the root in an empty graph |
//!
//! ## After observation (no split)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`get_after_observe_returns_receiver`] | returned cell contains observed coordinate with correct intensity |
//! | [`get_accumulates_intensity`] | repeated observations at same coordinate accumulate |
//!
//! ## After splits
//!
//! | Test | Focus |
//! |------|-------|
//! | [`get_after_split_returns_child`] | distant observations split; cells are disjoint |
//! | [`get_deep_tree_narrows_interval`] | low threshold → deeper tree → narrower cells |
//! | [`get_range_tree_preset`] | preset range-tree plan routes all observed coords correctly |
//! | [`get_domain_midpoint_routes_correctly`] | midpoint coordinate routes to correct half after split |
//!
//! ## Boundary / clamping
//!
//! | Test | Focus |
//! |------|-------|
//! | [`get_domain_boundary_zero`] | coordinate 0 (domain start) returns valid cell |
//! | [`get_domain_boundary_max_minus_one`] | coordinate 255 (domain end − 1) returns valid cell |
//! | [`get_out_of_domain_high_clamps`] | out-of-domain high coordinate clamps to rightmost cell |
//! | [`get_out_of_domain_low_clamps_f64`] | negative f64 coordinate clamps to zero |
//! | [`get_nan_panics`] | NaN coordinate panics with descriptive message |
//!
//! ## Consistency with other queries
//!
//! | Test | Focus |
//! |------|-------|
//! | [`get_consistent_with_sample`] | `get()` at a sampled start returns a cell containing it |
//!
//! ## Cell invariants (property tests)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`get_cell_contains_queried_coordinate`] | every queried coordinate lies within the returned cell |
//! | [`get_cell_interval_is_dyadic`] | every returned cell has power-of-2 width and aligned start |
//!
//! ## After eviction
//!
//! | Test | Focus |
//! |------|-------|
//! | [`get_after_eviction`] | `get()` returns valid cell after eviction absorbs a deep terminal |
//!
//! ## Type coverage
//!
//! | Test | Focus |
//! |------|-------|
//! | [`get_u32_coordinates`] | u32 coordinate type works end-to-end |
//! | [`get_f64_coordinates`] | f64 coordinate type works end-to-end |

// Note: `get_semi_internal_*` and `get_semi_internal_depth_is_trimmed_depth`
// tests remain inline in graph.rs because they require `build_evictable_graph()`
// which mutates private fields.

mod support;

use torrust_mudlark::invariants::assert_invariants;
use torrust_mudlark::testing::{
    Plan, default_config, f64_default_config, low_threshold_config, no_split_config, plan_evictable, plan_range_tree,
    range_tree_config, run, run_checked,
};

// ── Empty / single-node graph ───────────────────────────────────

#[test]
fn get_single_node_returns_root() {
    let g = support::checked_owner::<u64, u64, 8>(5, 3, None);
    let cell = support::ready(&g).get(0u64);
    assert_eq!(cell.start, 0);
    assert_eq!(cell.end, torrust_mudlark::Endpoint::Value(256)); // 2^8
    assert_eq!(cell.intensity, 0);
    assert_eq!(cell.depth, 0);
}

#[test]
fn get_single_node_any_coord() {
    let g = support::checked_owner::<u64, u64, 8>(5, 3, None);
    // Any coordinate in the domain should return the root cell.
    for &c in &[0u64, 42, 128, 255] {
        let cell = support::ready(&g).get(c);
        assert_eq!(cell.start, 0);
        assert_eq!(cell.end, torrust_mudlark::Endpoint::Value(256));
        assert_eq!(cell.intensity, 0);
        assert_eq!(cell.depth, 0);
    }
}

// ── After observation (no split) ────────────────────────────────

#[test]
fn get_after_observe_returns_receiver() {
    let plan = Plan::new().observe(42u64, 10u64);
    let g = run::<u64, u64, 8>(no_split_config(), &plan);
    assert_invariants(&g);
    let cell = g.get(42u64);
    assert!(cell.end.contains_from(cell.start, 42));
    assert_eq!(cell.intensity, 10);
}

#[test]
fn get_accumulates_intensity() {
    let plan = Plan::new().observe(42u64, 10u64).observe(42u64, 5u64).observe(42u64, 3u64);
    let g = run::<u64, u64, 8>(no_split_config(), &plan);
    assert_invariants(&g);
    let cell = g.get(42u64);
    assert_eq!(cell.intensity, 18);
}

// ── After splits ────────────────────────────────────────────────

#[test]
fn get_after_split_returns_child() {
    // Observe enough at two distant coordinates to trigger a split.
    let plan = Plan::new().observe_n(10u64, 1u64, 6).observe_n(200u64, 1u64, 6);
    let g = run_checked::<u64, u64, 8>(default_config(), &plan, 1);
    // Should have more than one node now.
    assert!(g.node_count() > 1);
    let left_cell = g.get(10u64);
    let right_cell = g.get(200u64);
    assert!(left_cell.end.contains_from(left_cell.start, 10));
    assert!(right_cell.end.contains_from(right_cell.start, 200));
    // They should be in different cells.
    assert!(
        left_cell.end <= torrust_mudlark::Endpoint::Value(right_cell.start)
            || right_cell.end <= torrust_mudlark::Endpoint::Value(left_cell.start)
    );
}

#[test]
fn get_deep_tree_narrows_interval() {
    // Low threshold → frequent splits → deeper tree → narrower cells.
    let plan = Plan::new().spread(256, 3, 80);
    let g = run_checked::<u64, u64, 8>(low_threshold_config(), &plan, 20);
    let cell = g.get(42u64);
    // Cell must still contain the coordinate…
    assert!(cell.end.contains_from(cell.start, 42));
    // …but should be narrower than the full domain.
    assert!(cell.width().value().unwrap() < 256);
    assert!(cell.depth > 0);
}

#[test]
fn get_range_tree_preset() {
    let g = run::<u64, u64, 8>(range_tree_config(), &plan_range_tree());
    assert_invariants(&g);
    // The range-tree plan observes at 32, 96, 200.
    for &coord in &[32u64, 96, 200] {
        let cell = g.get(coord);
        assert!(
            cell.end.contains_from(cell.start, coord),
            "cell [{}, {:?}) does not contain {coord}",
            cell.start,
            cell.end
        );
    }
}

#[test]
fn get_domain_midpoint_routes_correctly() {
    // After splitting, 128 is the midpoint — should route to the right half.
    let plan = Plan::new().observe_n(10u64, 1u64, 6).observe_n(200u64, 1u64, 6);
    let g = run_checked::<u64, u64, 8>(default_config(), &plan, 1);
    let cell = g.get(128u64);
    assert!(cell.end.contains_from(cell.start, 128));
}

// ── Boundary / clamping ─────────────────────────────────────────

#[test]
fn get_domain_boundary_zero() {
    let plan = Plan::new().observe(0u64, 10u64);
    let g = run::<u64, u64, 8>(no_split_config(), &plan);
    assert_invariants(&g);
    let cell = g.get(0u64);
    assert_eq!(cell.start, 0);
    assert!(cell.intensity >= 10);
}

#[test]
fn get_domain_boundary_max_minus_one() {
    let plan = Plan::new().observe(255u64, 10u64);
    let g = run::<u64, u64, 8>(no_split_config(), &plan);
    assert_invariants(&g);
    let cell = g.get(255u64);
    assert!(cell.end.contains_from(cell.start, 255));
    assert!(cell.intensity >= 10);
}

#[test]
fn get_out_of_domain_high_clamps() {
    let mut g = support::checked_owner::<u64, u64, 8>(5, 3, None);
    g.observe(250u64, 10u64).expect("observation succeeds");
    g.observe(250u64, 0u64).expect("zero observation succeeds");
    assert_invariants(support::ready(&g));
    // 256 is out of domain [0, 256). Should clamp and return a valid cell.
    let cell = support::ready(&g).get(256u64);
    assert!(torrust_mudlark::Endpoint::Value(cell.start) < cell.end);
    // Should be same as getting the rightmost valid coordinate.
    let cell_max = support::ready(&g).get(255u64);
    assert_eq!(cell.start, cell_max.start);
    assert_eq!(cell.end, cell_max.end);
}

#[test]
fn get_out_of_domain_low_clamps_f64() {
    let plan = Plan::new().observe(1.0_f64, 10.0_f64);
    let g = run::<f64, f64, 4>(f64_default_config(), &plan);
    assert_invariants(&g);
    let cell_neg = g.get(-5.0_f64);
    let cell_zero = g.get(0.0_f64);
    // Clamped to zero, same result.
    #[allow(clippy::float_cmp)]
    {
        assert_eq!(cell_neg.start, cell_zero.start);
        assert_eq!(cell_neg.end, cell_zero.end);
    }
}

#[test]
fn get_out_of_domain_high_clamps_f64() {
    let plan = Plan::new().observe(15.0_f64, 10.0_f64);
    let g = run::<f64, f64, 4>(f64_default_config(), &plan);
    assert_invariants(&g);
    let excluded_high = g.get(16.0_f64);
    let rightmost = g.get(15.0_f64);
    assert_eq!(excluded_high.start, rightmost.start);
    assert_eq!(excluded_high.end, rightmost.end);
    assert!(!excluded_high.end.contains_from(excluded_high.start, 16.0));
}

#[test]
#[should_panic(expected = "get(): coordinate is NaN")]
fn get_nan_panics() {
    let g = support::checked_owner::<f64, f64, 4>(5.0, 3, None);
    let _cell = support::ready(&g).get(f64::NAN);
}

// ── Consistency with other queries ──────────────────────────────

#[test]
fn get_consistent_with_sample() {
    let plan = Plan::new().observe(30u64, 10u64).observe(200u64, 10u64);
    let g = run::<u64, u64, 8>(default_config(), &plan);
    assert_invariants(&g);

    let mut rng = support::TestRng(42);
    if let Some(sampled) = g.sample(&mut rng) {
        // get() at the sample's start should return a cell whose
        // interval contains that start.
        let cell = g.get(sampled.start);
        assert!(cell.start <= sampled.start);
        assert!(cell.end.contains_from(cell.start, sampled.start));
    }
}

// ── Cell invariants (property tests) ────────────────────────────

#[test]
fn get_cell_contains_queried_coordinate() {
    // After many observations, every queried coordinate must lie within
    // the returned cell's interval.
    let plan = Plan::new().spread(256, 3, 100);
    let g = run_checked::<u64, u64, 8>(default_config(), &plan, 25);
    for coord in (0u64..256).step_by(7) {
        let cell = g.get(coord);
        assert!(
            cell.end.contains_from(cell.start, coord),
            "cell [{}, {:?}) does not contain {coord}",
            cell.start,
            cell.end
        );
    }
}

#[test]
fn get_cell_interval_is_dyadic() {
    // Every cell interval must be a power-of-2 aligned dyadic range.
    let plan = Plan::new().spread(256, 3, 100);
    let g = run_checked::<u64, u64, 8>(default_config(), &plan, 25);
    for coord in (0u64..256).step_by(13) {
        let cell = g.get(coord);
        let width = cell.width().value().unwrap();
        assert!(
            width.is_power_of_two(),
            "cell [{}, {:?}) has non-power-of-2 width {width}",
            cell.start,
            cell.end
        );
        // start must be aligned to the width.
        assert_eq!(
            cell.start % width,
            0,
            "cell [{}, {:?}) is not aligned to width {width}",
            cell.start,
            cell.end
        );
    }
}

// ── After eviction ──────────────────────────────────────────────

#[test]
fn get_after_eviction() {
    let mut g = support::checked_owner::<u64, u64, 8>(5, 3, Some(3));
    for &(coord, delta) in &plan_evictable().observations {
        g.observe(coord, delta).expect("observation succeeds");
    }
    // Record a coordinate that routes to a deep terminal.
    let deep_coord = 32u64;
    g.observe(deep_coord, 1u64).expect("observation succeeds");
    assert_invariants(support::ready(&g));

    // Evict — the deep terminal may be absorbed into its parent.
    assert!(g.ready_diagnostics().expect("ready diagnostics").structural.evictions > 0);
    assert_invariants(support::ready(&g));

    // get() should still work and return a valid cell.
    let cell = support::ready(&g).get(deep_coord);
    assert!(cell.end.contains_from(cell.start, deep_coord));
}

// ── Type coverage ───────────────────────────────────────────────

#[test]
fn get_u32_coordinates() {
    let g = support::checked_owner::<u32, u64, 8>(5, 3, None);
    let cell = support::ready(&g).get(42u32);
    assert!(cell.end.contains_from(cell.start, 42));
    assert_eq!(cell.depth, 0);
}

#[test]
fn get_f64_coordinates() {
    let plan = Plan::new().observe(2.5_f64, 10.0_f64);
    let g = run::<f64, f64, 4>(f64_default_config(), &plan);
    assert_invariants(&g);
    let cell = g.get(2.5_f64);
    assert!(cell.end.contains_from(cell.start, 2.5));
}
