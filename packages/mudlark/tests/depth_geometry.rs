// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Exact cell boundaries at full and narrow integer resolutions.
//!
//! # Test index
//!
//! | Test | Focus |
//! |------|-------|
//! | [`exhaustive_eight_bit_cells`] | every valid cell and point at full width |
//! | [`eight_bit_graph_routes_every_point_into_derived_cells`] | materialized paths and publication |
//! | [`narrow_integer_geometry_matches_finite_bisection`] | earlier narrow partition |
//! | [`wide_top_cell_has_unit_extent`] | top coordinate and extended root width |
//! | [`wide_first_and_rightmost_seams_are_dyadic`] | exact seam sides across wide depths |
//! | [`wide_graph_publishes_top_boundary_and_queries_top_unit`] | graph bounds and top-unit range |
//! | [`split_wide_graph_keeps_exact_bounds_across_read_surfaces`] | split wide graph through query, image and contour |
//! | [`float_precision_limits_keep_rightmost_unit_cells_exact`] | exact float finality |
//! | [`next_float_level_loses_the_rightmost_integer`] | independent precision counterexample |
//! | [`invalid_cell_identity_panics_in_every_profile`] | validation is active in debug and release |
//! | [`tagged_layout_measurements`] | size evidence for public geometry carriers |

use torrust_mudlark::{Cell, Config, Coordinate, Endpoint, Extent, GvGraph, Node, Plateau, Span};

#[test]
fn tagged_layout_measurements() {
    // These exact sizes record the present 64-bit layout of tagged carriers.
    let sizes = [
        std::mem::size_of::<Endpoint<u64>>(),
        std::mem::size_of::<Extent<u64>>(),
        std::mem::size_of::<Cell<u64, u64>>(),
        std::mem::size_of::<Span<u64, u64>>(),
        std::mem::size_of::<Node<u64, u64>>(),
        std::mem::size_of::<Plateau<u64, u64>>(),
    ];
    assert_eq!(sizes, [16, 16, 40, 40, 64, 56]);
}

#[test]
fn exhaustive_eight_bit_cells() {
    for depth in 0..=8u32 {
        let width = 1u16 << (8 - depth);
        for cell_index in 0..(1u16 << depth) {
            let lo = cell_index * width;
            let hi = lo + width;
            let start = u8::try_from(lo).expect("cell start is representable");
            let expected_end = if hi == 256 {
                Endpoint::AboveMax
            } else {
                Endpoint::Value(u8::try_from(hi).expect("finite cell end is representable"))
            };
            assert_eq!(<u8 as Coordinate>::cell_end(start, depth, 8), expected_end);
            assert_eq!(
                <u8 as Coordinate>::midpoint(start, depth, 8),
                (depth < 8).then(|| u8::try_from(lo + width / 2).expect("midpoint is representable")),
            );
            for point in 0..256u16 {
                let observed = u8::try_from(point).expect("point is representable");
                assert_eq!(expected_end.contains_from(start, observed), lo <= point && point < hi);
            }
        }
    }
}

#[test]
fn eight_bit_graph_routes_every_point_into_derived_cells() {
    let config = Config {
        split_threshold: 0u64,
        depth_create: 100,
        depth_evict: 101,
        budget: None,
        alpha_relax: 0.75,
        bounded_eviction: true,
    };
    let mut graph: GvGraph<u8, u64, 8> = GvGraph::new(config);
    for _ in 0..8 {
        graph.observe(0, 1u64);
        graph.observe(u8::MAX, 1u64);
    }
    assert!(graph.node_count() > 1, "observations must materialise paths");
    for point in u8::MIN..=u8::MAX {
        let cell = graph.get(point);
        assert!(cell.end.contains_from(cell.start, point));
        assert_eq!(cell.end, <u8 as Coordinate>::cell_end(cell.start, cell.depth, 8));
    }
    assert_eq!(graph.get(u8::MAX).end, Endpoint::AboveMax);
}

fn compare_narrow<const N: u32>() {
    for depth in 0..=N {
        let width = 1u16 << (N - depth);
        for cell_index in 0..(1u16 << depth) {
            let lo = cell_index * width;
            let hi = lo + width;
            let start = u8::try_from(lo).expect("cell start is representable");
            let old_end = u8::try_from(hi).expect("narrow end is representable");
            assert_eq!(<u8 as Coordinate>::cell_end(start, depth, N), Endpoint::Value(old_end));
            let old_midpoint = u8::try_from(lo + (hi - lo) / 2).expect("narrow midpoint is representable");
            if depth < N {
                assert_eq!(<u8 as Coordinate>::midpoint(start, depth, N), Some(old_midpoint));
            } else {
                assert_eq!(<u8 as Coordinate>::midpoint(start, depth, N), None);
            }
        }
    }
}

#[test]
fn narrow_integer_geometry_matches_finite_bisection() {
    compare_narrow::<0>();
    compare_narrow::<1>();
    compare_narrow::<2>();
    compare_narrow::<3>();
    compare_narrow::<4>();
    compare_narrow::<5>();
    compare_narrow::<6>();
    compare_narrow::<7>();
}

#[test]
fn wide_top_cell_has_unit_extent() {
    assert_eq!(<u128 as Coordinate>::domain_end(128), Endpoint::AboveMax);
    assert_eq!(<u128 as Coordinate>::width(0, Endpoint::AboveMax), Extent::Full);
    assert_eq!(<u128 as Coordinate>::cell_end(u128::MAX, 128, 128), Endpoint::AboveMax);
    assert_eq!(<u128 as Coordinate>::width(u128::MAX, Endpoint::AboveMax), Extent::Value(1));
    assert!(Endpoint::AboveMax.contains_from(u128::MAX, u128::MAX));
}

#[test]
fn wide_first_and_rightmost_seams_are_dyadic() {
    for depth in 0..128u32 {
        let half = 1u128 << (127 - depth);
        let rightmost_start = if depth == 0 {
            0
        } else {
            u128::MAX - ((1u128 << (128 - depth)) - 1)
        };
        for start in [0, rightmost_start] {
            let seam = <u128 as Coordinate>::midpoint(start, depth, 128).expect("nonfinal cell");
            assert_eq!(seam, start + half);
            let left_end = <u128 as Coordinate>::cell_end(start, depth + 1, 128);
            let right_end = <u128 as Coordinate>::cell_end(seam, depth + 1, 128);
            assert_eq!(left_end, Endpoint::Value(seam));
            assert!(left_end.contains_from(start, seam - 1));
            assert!(!left_end.contains_from(start, seam));
            assert!(right_end.contains_from(seam, seam));
        }
    }
    for point in [(1u128 << 125) - 1, 1u128 << 125, u128::MAX - 1, u128::MAX] {
        assert!(Endpoint::AboveMax.contains_from(0u128, point));
    }
}

#[test]
fn wide_graph_publishes_top_boundary_and_queries_top_unit() {
    let config = Config {
        split_threshold: 1.0e100_f64,
        depth_create: 3,
        depth_evict: 6,
        budget: None,
        alpha_relax: 0.75,
        bounded_eviction: true,
    };
    let mut graph: GvGraph<u128, f64, 128> = GvGraph::new(config);
    graph.observe(u128::MAX, 2.0_f64.powi(128));
    let cell = graph.get(u128::MAX);
    assert!(cell.end.contains_from(cell.start, u128::MAX));
    assert_eq!(cell.end, Endpoint::AboveMax);
    assert_eq!(graph.extract().domain_end, Endpoint::AboveMax);
    assert!((graph.range_sum(..) - graph.total_sum()).abs() < f64::EPSILON);
    assert!((graph.range_sum(u128::MAX..=u128::MAX) - 1.0).abs() < f64::EPSILON);
}

#[test]
fn split_wide_graph_keeps_exact_bounds_across_read_surfaces() {
    let config = Config {
        split_threshold: 0u64,
        depth_create: 4,
        depth_evict: 5,
        budget: None,
        alpha_relax: 0.75,
        bounded_eviction: true,
    };
    let mut graph: GvGraph<u128, u64, 128> = GvGraph::new(config);
    for _ in 0..8 {
        graph.observe(u128::MAX, 1);
    }
    let cell = graph.get(u128::MAX);
    assert!(cell.depth > 1);
    assert_eq!(cell.end, Endpoint::AboveMax);
    assert_eq!(cell.end, <u128 as Coordinate>::cell_end(cell.start, cell.depth, 128));

    let image = graph.extract();
    image.validate().expect("split graph extracts valid geometry");
    assert!(
        image
            .layers
            .iter()
            .flat_map(|layer| &layer.terminals)
            .any(|terminal| { terminal.depth > 1 && terminal.end == Endpoint::AboveMax })
    );

    let (start, end) = graph
        .select_plateaus(cell.start, Endpoint::AboveMax)
        .expect("top contour range");
    let range = graph.contour_range(start, end).expect("selected contour range");
    assert_eq!(range.end, Endpoint::AboveMax);
    assert!(
        range
            .basis
            .iter()
            .any(|element| element.depth > 1 && element.end == Endpoint::AboveMax)
    );
}

#[test]
fn float_precision_limits_keep_rightmost_unit_cells_exact() {
    let f32_top = <f32 as Coordinate>::from_u64(u64::from((1u32 << 24) - 1));
    assert_eq!(<f32 as Coordinate>::cell_end(f32_top, 24, 24), Endpoint::Value(16_777_216.0));
    assert_eq!(<f32 as Coordinate>::midpoint(f32_top, 24, 24), None);

    let f64_top = <f64 as Coordinate>::from_u64((1u64 << 53) - 1);
    assert_eq!(
        <f64 as Coordinate>::cell_end(f64_top, 53, 53),
        Endpoint::Value(9_007_199_254_740_992.0)
    );
    assert_eq!(<f64 as Coordinate>::midpoint(f64_top, 53, 53), None);
}

#[test]
fn next_float_level_loses_the_rightmost_integer() {
    let end = 1u32 << 25;
    let last = <f32 as Coordinate>::from_u64(u64::from(end - 1));
    assert_eq!(last.to_bits(), <f32 as Coordinate>::from_u64(u64::from(end)).to_bits());
}

fn invalid_cell_cases_first() -> [(fn(), &'static str); 9] {
    [
        (
            || {
                let _ = <u8 as Coordinate>::cell_end(0, 0, 9);
            },
            "invalid cell resolution or depth",
        ),
        (
            || {
                let _ = <u8 as Coordinate>::midpoint(0, 9, 8);
            },
            "invalid cell resolution or depth",
        ),
        (
            || {
                let _ = <u8 as Coordinate>::cell_end(1, 0, 8);
            },
            "full-width root must start at zero",
        ),
        (
            || {
                let _ = <u8 as Coordinate>::cell_end(3, 2, 8);
            },
            "cell start is not aligned",
        ),
        (
            || {
                let _ = <f32 as Coordinate>::cell_end(0.0, 0, 25);
            },
            "invalid cell resolution or depth",
        ),
        (
            || {
                let _ = <u8 as Coordinate>::cell_end(16, 0, 4);
            },
            "cell start is outside the domain",
        ),
        (
            || {
                let _ = <f32 as Coordinate>::cell_end(1.5, 2, 4);
            },
            "invalid float cell start",
        ),
        (
            || {
                let _ = <f32 as Coordinate>::cell_end(-4.0, 2, 4);
            },
            "invalid float cell start",
        ),
        (
            || {
                let _ = <f32 as Coordinate>::cell_end(f32::NAN, 2, 4);
            },
            "invalid float cell start",
        ),
    ]
}

fn invalid_cell_cases_second() -> [(fn(), &'static str); 9] {
    [
        (
            || {
                let _ = <f64 as Coordinate>::cell_end(-0.0, 0, 4);
            },
            "invalid float cell start",
        ),
        (
            || {
                let _ = <f32 as Coordinate>::cell_end(-0.0, 4, 4);
            },
            "invalid float cell start",
        ),
        (
            || {
                let _ = <f64 as Coordinate>::cell_end(f64::INFINITY, 4, 4);
            },
            "invalid float cell start",
        ),
        (
            || {
                let _ = <f32 as Coordinate>::cell_end(f32::NEG_INFINITY, 4, 4);
            },
            "invalid float cell start",
        ),
        (
            || {
                let _ = <f64 as Coordinate>::cell_end(f64::from_bits(1), 4, 4);
            },
            "invalid float cell start",
        ),
        (
            || {
                let _ = <f32 as Coordinate>::cell_end(16.0, 4, 4);
            },
            "invalid float cell start",
        ),
        (
            || {
                let _ = <f64 as Coordinate>::cell_end(1.0, 0, 4);
            },
            "invalid float cell start",
        ),
        (
            || {
                let _ = <f64 as Coordinate>::midpoint(0.0, 5, 4);
            },
            "invalid cell resolution or depth",
        ),
        (
            || {
                let _ = <f64 as Coordinate>::cell_end(f64::NAN, 4, 4);
            },
            "invalid float cell start",
        ),
    ]
}

#[test]
fn invalid_cell_identity_panics_in_every_profile() {
    for (invalid, expected) in invalid_cell_cases_first().into_iter().chain(invalid_cell_cases_second()) {
        let panic = std::panic::catch_unwind(invalid).expect_err("invalid cell must panic");
        let message = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .expect("panic must carry a string message");
        assert_eq!(message, expected);
    }
}
