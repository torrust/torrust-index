// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Correctness and round-trip tests for the **PEWEI** extraction and
//! reconstruction pipeline (`Pewei`, `Layer`, `Transition`, `Terminal`,
//! and `Pewei::reconstruct()`).
//!
//! The first group exercises the low-level data types (`Transition`,
//! `Terminal`, `Layer`) — signal-to-noise ratio, width helpers, serde
//! round-trips, and convenience accessors on `Pewei` itself.
//!
//! The reconstruction tests form the bulk of the module.  Hand-built
//! PEWEIs with known arithmetic verify that `reconstruct()` correctly
//! pro-rates ancestral baselines, synthesises invisible-sibling
//! remainders, conserves energy at every truncation level, and
//! partitions the domain without gaps or overlaps.  Edge cases for
//! integer rounding, f64 coordinates, and `max_layer` clamping are
//! covered explicitly.
//!
//! The "D1" group (§ADR M-039) cross-checks `reconstruct()` against
//! live `GvGraph` instances built via `GraphCreator`: energy
//! conservation between `total_sum()` and the span sum, agreement
//! with `range_sum()`, and correct partitioning under diverse
//! observation patterns (concentrated, sweep, spread, burst).
//!
//! Finally, structural checks assert extracted-layer invariants:
//! `total >= baseline` for every transition, and positive width for
//! every terminal.
//!
//! # Test index
//!
//! ## Geometry validation
//!
//! | Test | Focus |
//! |------|-------|
//! | [`full_width_image_validates_and_reconstructs_to_above_max`] | full-width detached end |
//! | [`full_width_invisible_half_carries_child_depth`] | extended end and inferred half depth |
//! | [`reconstruction_refuses_invalid_geometry`] | reconstruction guard |
//! | [`image_validation_rejects_misaligned_start_and_end`] | exact cell identity |
//! | [`image_validation_rejects_entry_inside_terminal`] | terminal descendants refused |
//! | [`image_validation_rejects_underfunded_visible_child`] | inconsistent transition energy refused |
//! | [`image_validation_checks_each_visible_child_from_remainder`] | asymmetric subtraction availability refuses both one-child orientations |
//! | [`inconsistent_exact_image_total_is_refused`] | exact declared addition rejects a mismatched both-visible total |
//! | [`rounded_image_total_has_no_exact_certificate`] | rounded and undeclared carriers retain subtraction checks without an exact-total certificate |
//! | [`image_validation_checks_layer_cutoff_orientation`] | asymmetric subtraction is checked when one sibling lies beyond the requested layer |
//! | [`non_dyadic_float_energy_validates_and_reconstructs`] | rounded float energy remains valid |
//! | [`image_deserialization_refuses_missing_and_old_geometry_version`] | checked image import |
//! | [`image_validation_rejects_malformed_cell_combinations`] | specific start, depth and end errors, including a hidden layer |
//! | [`host_envelope_example_dispatches_before_positional_payload`] | host adapter example rejects an old positional shape before decoding |
//!
//! ## `Transition::snr`
//!
//! | Test | Focus |
//! |------|-------|
//! | [`snr_nonzero_baseline`] | SNR = refinement / baseline for nonzero baseline |
//! | [`snr_zero_baseline_returns_none`] | `None` when baseline is zero |
//! | [`snr_float_types`] | SNR computation with `f64` coordinates and energy |
//!
//! ## Width
//!
//! | Test | Focus |
//! |------|-------|
//! | [`transition_width`] | `Transition::width()` returns `end - start` |
//! | [`terminal_width`] | `Terminal::width()` returns `end - start` |
//!
//! ## `Pewei` convenience methods
//!
//! | Test | Focus |
//! |------|-------|
//! | [`empty_pewei_counts`] | `layer_count`, `node_count`, `total_energy` on empty PEWEI |
//! | [`pewei_node_count_and_energy`] | counts and energy for a two-layer PEWEI |
//! | [`total_energy_f64`] | `total_energy` with `f64` values |
//! | [`checked_detached_addition_refuses_signed_cancellation_image`] | valid geometry can have an unrepresentable performed addition |
//! | [`unsigned_image_total_refuses_overflow`] | checked image total and convenience panic use the fixed addition error |
//!
//! ## Serde round-trip
//!
//! | Test | Focus |
//! |------|-------|
//! | [`serde_round_trip_json`] | `Pewei` survives JSON serialise → deserialise |
//! | [`serde_round_trip_transition`] | `Transition` serde round-trip |
//! | [`serde_round_trip_terminal`] | `Terminal` serde round-trip |
//! | [`serde_round_trip_layer`] | `Layer` serde round-trip |
//!
//! ## Reconstruction — hand-built PEWEIs
//!
//! | Test | Focus |
//! |------|-------|
//! | [`reconstruct_empty_pewei`] | empty PEWEI yields single zero-intensity span |
//! | [`reconstruct_single_terminal`] | single root terminal reproduced verbatim |
//! | [`reconstruct_single_transition_truncated`] | truncation at layer 0 emits total as single span |
//! | [`reconstruct_full_depth_matches_terminals`] | two-layer pro-rated baseline + terminal intensities |
//! | [`reconstruct_energy_conservation_at_each_layer`] | three-layer energy sums identical at every truncation |
//! | [`reconstruct_one_visible_one_invisible_remainder`] | invisible right sibling synthesised from remainder |
//! | [`reconstruct_right_visible_left_invisible`] | mirrored: invisible left sibling synthesised |
//! | [`reconstruct_both_children_visible`] | symmetric case with both children visible |
//! | [`reconstruct_no_gaps_no_overlaps`] | spans partition domain at every truncation level |
//! | [`reconstruct_integer_rounding`] | odd baseline conserves mass with geometric remainder in every visibility case |
//! | [`reconstruct_f64_coordinates`] | pro-rated baseline correct for `f64` domain |
//! | [`reconstruct_max_layer_clamped`] | `max_layer` beyond depth behaves like full depth |
//! | [`reconstruct_output_sorted_by_start`] | output spans sorted by `start` coordinate |
//!
//! ## D1: Reconstruct from live graph (§ADR M-039)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`reconstruct_from_graph_energy_conservation`] | span sum ≈ `total_sum()` after mixed observations |
//! | [`reconstruct_concentrated_observation`] | single-point hotspot conserves energy |
//! | [`reconstruct_from_graph_full_depth_conserves_energy`] | full-depth multi-layer extraction conserves energy |
//! | [`reconstruct_cross_check_against_range_sum`] | span sum agrees with `range_sum(..)` |
//! | [`extract_via_graph_creator_conserves_energy`] | spread-graph extraction conserves energy |
//! | [`extract_spread_graph_partitions_domain`] | burst-graph partitions domain at every layer |
//!
//! ## Layer structural checks
//!
//! | Test | Focus |
//! |------|-------|
//! | [`layer_transition_total_ge_baseline`] | `total >= baseline` for every extracted transition |
//! | [`layer_terminals_have_positive_width`] | `start < end` for every extracted terminal |
//!
//! ## Depth-limited extraction (§ADR M-041)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`extract_to_zero_single_layer`] | `extract_to(0)` emits only layer 0 |
//! | [`extract_to_equals_extract_at_max`] | `extract_to(u32::MAX)` == `extract()` |
//! | [`extract_to_energy_subset`] | depth-limited energy ≤ full energy |
//! | [`extract_to_reconstruct_matches_full_reconstruct_k`] | `reconstruct(all)` on limited == `reconstruct(K)` on full |
//! | [`opaque_integer_partition_and_refusal`] | undeclared arithmetic conserves odd mass or reports unavailable selected partition |
//! | [`extract_to_metadata_none_for_full`] | `v_depth_limit` is `None` for full extraction |
//! | [`extract_to_metadata_some_for_limited`] | `v_depth_limit` is `Some(K)` when truncated |
//! | [`layers_to_matches_extract_to`] | `layers_to(K)` count matches `extract_to(K)` node count |
//! | [`layers_to_full_equals_layers`] | `layers_to(usize::MAX)` == `layers()` |

use crate::Pewei;
use crate::pewei::{Layer, Terminal, Transition};
use crate::testing::{GraphCreator, default_config, low_threshold_config};

fn panic_text(payload: &(dyn std::any::Any + Send)) -> Option<&str> {
    payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct SignedByte(i8);

impl crate::Accumulator for SignedByte {
    type Addition = crate::Unspecified;
    type Difference = crate::Unspecified;
    type Consistency = crate::Exact;
    const DOMAIN: crate::ValueDomain = crate::ValueDomain::Signed;

    fn zero() -> Self {
        Self(0)
    }

    fn add(self, right: Self) -> Self {
        Self(self.0.checked_add(right.0).expect("signed byte addition"))
    }

    fn checked_add(self, right: Self) -> Option<Self> {
        self.0.checked_add(right.0).map(Self)
    }

    fn sub(self, right: Self) -> Self {
        Self(self.0.checked_sub(right.0).expect("signed byte subtraction"))
    }

    fn checked_sub(self, right: Self) -> Option<Self> {
        self.0.checked_sub(right.0).map(Self)
    }
}

impl crate::Proratable for SignedByte {
    fn prorate(self, portion: u64, total: u64) -> Self {
        let value = i128::from(self.0) * i128::from(portion) / i128::from(total);
        Self(i8::try_from(value).expect("represented signed byte share"))
    }

    fn scale_by(self, factor: f64) -> Self {
        let value = f64::from(self.0) * factor;
        Self(num_traits::ToPrimitive::to_i8(&value).expect("represented signed byte scale"))
    }
}

fn signed_cancellation_image() -> Pewei<u8, SignedByte> {
    Pewei {
        domain_start: 0,
        domain_end: crate::Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: crate::Endpoint::Value(2),
                    baseline: SignedByte(100),
                    total: SignedByte(100),
                    refinement: SignedByte(0),
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![
                    Terminal {
                        start: 0,
                        end: crate::Endpoint::Value(1),
                        intensity: SignedByte(100),
                        depth: 1,
                        v_depth: 1,
                    },
                    Terminal {
                        start: 1,
                        end: crate::Endpoint::Value(2),
                        intensity: SignedByte(-100),
                        depth: 1,
                        v_depth: 1,
                    },
                ],
            },
        ],
    }
}

#[test]
fn checked_detached_addition_refuses_signed_cancellation_image() {
    let image = signed_cancellation_image();
    image.validate().expect("signed image geometry is valid");
    assert_eq!(
        image.try_total_energy(),
        Err(crate::ReconstructionError::UnrepresentableAddition)
    );
    assert_eq!(
        image.try_reconstruct(1),
        Err(crate::ReconstructionError::UnrepresentableAddition)
    );

    let total_panic = std::panic::catch_unwind(|| image.total_energy()).expect_err("image total must refuse");
    assert_eq!(
        panic_text(&*total_panic),
        Some("Pewei::total_energy(): unrepresentable detached addition")
    );
    let reconstruction_panic = std::panic::catch_unwind(|| image.reconstruct(1)).expect_err("reconstruction must refuse");
    assert_eq!(
        panic_text(&*reconstruction_panic),
        Some("PEWEI reconstruction refused an invalid or uncertified span: UnrepresentableAddition")
    );
}

#[test]
fn unsigned_image_total_refuses_overflow() {
    let image = Pewei::<u8, u8> {
        domain_start: 0,
        domain_end: crate::Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![Layer {
            transitions: vec![],
            terminals: vec![
                Terminal {
                    start: 0,
                    end: crate::Endpoint::Value(1),
                    intensity: 250,
                    depth: 1,
                    v_depth: 0,
                },
                Terminal {
                    start: 1,
                    end: crate::Endpoint::Value(2),
                    intensity: 10,
                    depth: 1,
                    v_depth: 0,
                },
            ],
        }],
    };
    image.validate().expect("two terminal cells have valid geometry");
    assert_eq!(
        image.try_total_energy(),
        Err(crate::ReconstructionError::UnrepresentableAddition)
    );
    let payload = std::panic::catch_unwind(|| image.total_energy()).expect_err("unsigned total overflow");
    assert_eq!(
        panic_text(&*payload),
        Some("Pewei::total_energy(): unrepresentable detached addition")
    );
}

#[test]
fn full_width_image_validates_and_reconstructs_to_above_max() {
    let mut graph: crate::GvGraph<u8, u64, 8> = crate::tests::checked_fixture(5, 3, None);
    graph.observe(u8::MAX, 10u64);
    let image = graph.extract();
    image.validate().expect("extracted geometry is valid");
    assert_eq!(image.domain_end, crate::Endpoint::AboveMax);
    let spans = image.reconstruct(0);
    assert_eq!(spans.first().unwrap().start, 0);
    assert_eq!(spans.last().unwrap().end, crate::Endpoint::AboveMax);

    let limited = graph.extract_to(0);
    limited.validate().expect("limited geometry is valid");
    assert_eq!(limited.domain_end, crate::Endpoint::AboveMax);
    assert_eq!(limited.reconstruct(0).last().unwrap().end, crate::Endpoint::AboveMax);
}

#[test]
fn full_width_invisible_half_carries_child_depth() {
    let image = Pewei::<u8, u64> {
        domain_start: 0,
        domain_end: crate::Endpoint::AboveMax,
        domain_bits: 8,
        geometry_version: 2,
        v_depth_limit: Some(1),
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: crate::Endpoint::AboveMax,
                    baseline: 10,
                    total: 50,
                    refinement: 40,
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![Terminal {
                    start: 0,
                    end: crate::Endpoint::Value(128),
                    intensity: 25,
                    depth: 1,
                    v_depth: 1,
                }],
            },
        ],
    };
    image.validate().expect("full-width limited image is valid");
    let spans = image.reconstruct(1);
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].depth, 1);
    assert_eq!(spans[1].depth, 1);
    assert_eq!(spans[1].start, 128);
    assert_eq!(spans[1].end, crate::Endpoint::AboveMax);
}

#[test]
fn reconstruction_refuses_invalid_geometry() {
    let graph: crate::GvGraph<u8, u64, 8> = crate::tests::checked_fixture(5, 3, None);
    let mut image = graph.extract();
    image.geometry_version = 1;
    assert!(image.validate().is_err());
    assert!(std::panic::catch_unwind(|| image.reconstruct(0)).is_err());
}

#[test]
fn image_validation_rejects_misaligned_start_and_end() {
    let graph: crate::GvGraph<u8, u64, 8> = crate::tests::checked_fixture(5, 3, None);
    let original = graph.extract();
    let mut shifted = original.clone();
    shifted.layers[0].terminals[0].start = 1;
    assert!(shifted.validate().is_err());

    let mut shortened = original;
    shortened.layers[0].terminals[0].end = crate::Endpoint::Value(u8::MAX);
    assert!(shortened.validate().is_err());

    let float_graph: crate::GvGraph<f64, u64, 8> = crate::tests::checked_fixture(5, 3, None);
    let mut negative_zero = float_graph.extract();
    negative_zero.layers[0].terminals[0].start = -0.0;
    assert!(negative_zero.validate().is_err());
}

#[test]
fn non_dyadic_float_energy_validates_and_reconstructs() {
    // Earlier float image fixtures use only dyadic energies; these sums round.
    let rounded = Pewei::<u8, f64> {
        domain_start: 0,
        domain_end: crate::Endpoint::AboveMax,
        domain_bits: 8,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: crate::Endpoint::AboveMax,
                    baseline: 0.7,
                    total: 0.7 + 0.1,
                    refinement: 0.1,
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![Terminal {
                    start: 0,
                    end: crate::Endpoint::Value(128),
                    intensity: 0.1,
                    depth: 1,
                    v_depth: 1,
                }],
            },
        ],
    };
    rounded.validate().expect("rounded subtraction remains valid");
    assert_eq!(rounded.reconstruct(1).len(), 2);

    let mut graph: crate::GvGraph<u8, f64, 8> = crate::tests::checked_fixture(0.1, 3, None);
    for (coord, weight) in [(0, 0.7), (128, 0.1)] {
        graph.observe(coord, weight);
    }
    graph.decay(graph.g_root(), 0.9, 0.0);
    let image = graph.extract();
    assert!(image.layers.iter().any(|layer| !layer.transitions.is_empty()));
    image.validate().expect("rounded float energy is representable");
    let spans = image.reconstruct(image.layer_count().saturating_sub(1));
    assert_eq!(spans.first().expect("reconstruction covers the domain").start, 0);
}

#[test]
fn image_validation_rejects_entry_inside_terminal() {
    let graph: crate::GvGraph<u8, u64, 8> = crate::tests::checked_fixture(5, 3, None);
    let mut image = graph.extract();
    image.layers.push(Layer {
        transitions: vec![],
        terminals: vec![Terminal {
            start: 0,
            end: crate::Endpoint::Value(128),
            intensity: 0,
            depth: 1,
            v_depth: 1,
        }],
    });
    assert!(image.validate().unwrap_err().to_string().contains("inside a terminal"));
}

#[test]
fn image_validation_rejects_underfunded_visible_child() {
    let mut image = two_layer_pewei();
    image.layers[0].transitions[0].total = 20;
    assert!(image.validate().unwrap_err().to_string().contains("visible child energy"));
}

#[test]
fn image_validation_rejects_malformed_cell_combinations() {
    let graph: crate::GvGraph<u8, u64, 8> = crate::tests::checked_fixture(5, 3, None);
    let original = graph.extract();
    for (start, depth, end, reason) in [
        (1, 0, crate::Endpoint::AboveMax, "misaligned cell or incorrect end"),
        (0, 9, crate::Endpoint::AboveMax, "invalid cell start or depth"),
        (0, 1, crate::Endpoint::AboveMax, "misaligned cell or incorrect end"),
        (
            u8::MAX,
            8,
            crate::Endpoint::Value(u8::MAX),
            "misaligned cell or incorrect end",
        ),
    ] {
        let mut malformed = original.clone();
        let terminal = &mut malformed.layers[0].terminals[0];
        terminal.start = start;
        terminal.depth = depth;
        terminal.end = end;
        assert_eq!(malformed.validate().unwrap_err().to_string(), reason);
        assert!(std::panic::catch_unwind(|| malformed.reconstruct(0)).is_err());
    }

    let mut hidden = two_layer_pewei();
    hidden.layers[1].terminals[0].end = crate::Endpoint::AboveMax;
    let reason = "misaligned cell or incorrect end";
    assert_eq!(hidden.validate().unwrap_err().to_string(), reason);
    assert!(matches!(
        hidden.try_reconstruct(0),
        Err(crate::pewei::ReconstructionError::InvalidGeometry(error)) if error.to_string() == reason
    ));
}

#[cfg(feature = "serde")]
#[test]
fn image_deserialization_refuses_missing_and_old_geometry_version() {
    let graph: crate::GvGraph<u8, u64, 8> = crate::tests::checked_fixture(5, 3, None);
    let image = graph.extract();
    let encoded = serde_json::to_value(&image).expect("serialize image");
    let decoded: Pewei<u8, u64> = serde_json::from_value(encoded.clone()).expect("version 2 image");
    assert_eq!(decoded, image);

    let mut missing = encoded.clone();
    missing.as_object_mut().expect("image object").remove("geometry_version");
    assert!(serde_json::from_value::<Pewei<u8, u64>>(missing).is_err());

    let mut old = encoded;
    old["geometry_version"] = serde_json::json!(1);
    assert!(serde_json::from_value::<Pewei<u8, u64>>(old).is_err());
}

#[cfg(feature = "serde")]
#[test]
fn host_envelope_example_dispatches_before_positional_payload() {
    // Illustrative host adapter: Mudlark provides the checked version-2
    // payload, while the containing positional format belongs to its host.
    fn decode(envelope: &serde_json::Value) -> Result<Pewei<u8, u64>, &'static str> {
        let version = envelope.get("format").and_then(serde_json::Value::as_u64);
        if version != Some(2) {
            return Err("unsupported envelope");
        }
        let payload = envelope.get("payload").ok_or("missing payload")?;
        serde_json::from_value(payload.clone()).map_err(|_| "invalid payload")
    }

    let graph: crate::GvGraph<u8, u64, 8> = crate::tests::checked_fixture(5, 3, None);
    let image = graph.extract();
    let payload = serde_json::to_value(&image).expect("serialize image");
    let current = serde_json::json!({"format": 2, "payload": payload});
    assert_eq!(decode(&current), Ok(image));

    // The older image had four positional fields: start, saturated end,
    // layers and optional V-depth limit.
    let old_positional = serde_json::json!({"format": 1, "payload": [0, 255, [], null]});
    assert_eq!(decode(&old_positional), Err("unsupported envelope"));
    let unknown_positional = serde_json::json!({"format": 9, "payload": [0, 255, [], null]});
    assert_eq!(decode(&unknown_positional), Err("unsupported envelope"));
    let invalid_current = serde_json::json!({"format": 2, "payload": [0, 255, []]});
    assert_eq!(decode(&invalid_current), Err("invalid payload"));
}

// ── Transition::snr ─────────────────────────────────────────

#[test]
fn snr_nonzero_baseline() {
    let t = Transition::<u64, u64> {
        start: 0,
        end: crate::Endpoint::Value(128),
        baseline: 10,
        total: 30,
        refinement: 20,
        depth: 1,
        v_depth: 0,
    };
    let snr = t.snr().expect("baseline is nonzero");
    assert!((snr - 2.0).abs() < f64::EPSILON);
}

#[test]
fn snr_zero_baseline_returns_none() {
    let t = Transition::<u64, u64> {
        start: 0,
        end: crate::Endpoint::Value(128),
        baseline: 0,
        total: 5,
        refinement: 5,
        depth: 1,
        v_depth: 0,
    };
    assert!(t.snr().is_none());
}

#[test]
fn snr_float_types() {
    let t = Transition::<f64, f64> {
        start: 0.0,
        end: crate::Endpoint::Value(8.0),
        baseline: 4.0,
        total: 10.0,
        refinement: 6.0,
        depth: 1,
        v_depth: 0,
    };
    let snr = t.snr().expect("baseline is nonzero");
    assert!((snr - 1.5).abs() < f64::EPSILON);
}

// ── Width ───────────────────────────────────────────────────

#[test]
fn transition_width() {
    let t = Transition::<u64, u64> {
        start: 64,
        end: crate::Endpoint::Value(192),
        baseline: 0,
        total: 0,
        refinement: 0,
        depth: 1,
        v_depth: 0,
    };
    assert_eq!(t.width(), crate::Extent::Value(128));
}

#[test]
fn terminal_width() {
    let t = Terminal::<u64, u64> {
        start: 0,
        end: crate::Endpoint::Value(256),
        intensity: 42,
        depth: 0,
        v_depth: 0,
    };
    assert_eq!(t.width(), crate::Extent::Value(256));
}

// ── Pewei convenience methods ───────────────────────────────

#[test]
fn empty_pewei_counts() {
    let p = Pewei::<u64, u64> {
        domain_start: 0,
        domain_end: crate::Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![],
    };
    assert_eq!(p.layer_count(), 0);
    assert_eq!(p.node_count(), 0);
    assert_eq!(p.total_energy(), 0);
}

#[test]
fn pewei_node_count_and_energy() {
    let p = Pewei::<u64, u64> {
        domain_start: 0,
        domain_end: crate::Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: crate::Endpoint::Value(256),
                    baseline: 10,
                    total: 50,
                    refinement: 40,
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![
                    Terminal {
                        start: 0,
                        end: crate::Endpoint::Value(128),
                        intensity: 25,
                        depth: 1,
                        v_depth: 1,
                    },
                    Terminal {
                        start: 128,
                        end: crate::Endpoint::Value(256),
                        intensity: 15,
                        depth: 1,
                        v_depth: 1,
                    },
                ],
            },
        ],
    };
    assert_eq!(p.layer_count(), 2);
    assert_eq!(p.node_count(), 3);
    // total_energy = transition.baseline + terminal intensities
    // = 10 + 25 + 15 = 50  (equals the G-root sum)
    assert_eq!(p.try_total_energy(), Ok(50));
    assert_eq!(p.total_energy(), 50);
}

#[test]
fn total_energy_f64() {
    let p = Pewei::<f64, f64> {
        domain_start: 0.0,
        domain_end: crate::Endpoint::Value(8.0),
        domain_bits: 3,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![Layer {
            transitions: vec![Transition {
                start: 0.0,
                end: crate::Endpoint::Value(8.0),
                baseline: 2.5,
                total: 10.0,
                refinement: 7.5,
                depth: 0,
                v_depth: 0,
            }],
            terminals: vec![Terminal {
                start: 0.0,
                end: crate::Endpoint::Value(4.0),
                intensity: 4.0,
                depth: 1,
                v_depth: 1,
            }],
        }],
    };
    // total_energy = baseline(2.5) + terminal(4.0) = 6.5
    assert!((p.total_energy() - 6.5).abs() < f64::EPSILON);
}

// ── Serde round-trip ────────────────────────────────────────

#[cfg(feature = "serde")]
#[test]
fn serde_round_trip_json() {
    let original = Pewei::<u64, u64> {
        domain_start: 0,
        domain_end: crate::Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![Layer {
            transitions: vec![],
            terminals: vec![Terminal {
                start: 0,
                end: crate::Endpoint::Value(256),
                intensity: 42,
                depth: 0,
                v_depth: 0,
            }],
        }],
    };
    let json = serde_json::to_string(&original).expect("serialize");
    let restored: Pewei<u64, u64> = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(original, restored);
}

#[cfg(feature = "serde")]
#[test]
fn serde_round_trip_transition() {
    let t = Transition::<u64, u64> {
        start: 0,
        end: crate::Endpoint::Value(128),
        baseline: 10,
        total: 30,
        refinement: 20,
        depth: 1,
        v_depth: 0,
    };
    let json = serde_json::to_string(&t).expect("serialize");
    let restored: Transition<u64, u64> = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(t, restored);
}

#[cfg(feature = "serde")]
#[test]
fn serde_round_trip_terminal() {
    let t = Terminal::<u64, u64> {
        start: 64,
        end: crate::Endpoint::Value(192),
        intensity: 99,
        depth: 2,
        v_depth: 1,
    };
    let json = serde_json::to_string(&t).expect("serialize");
    let restored: Terminal<u64, u64> = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(t, restored);
}

#[cfg(feature = "serde")]
#[test]
fn serde_round_trip_layer() {
    let layer = Layer::<u64, u64> {
        transitions: vec![Transition {
            start: 0,
            end: crate::Endpoint::Value(256),
            baseline: 10,
            total: 50,
            refinement: 40,
            depth: 0,
            v_depth: 0,
        }],
        terminals: vec![Terminal {
            start: 128,
            end: crate::Endpoint::Value(256),
            intensity: 15,
            depth: 1,
            v_depth: 1,
        }],
    };
    let json = serde_json::to_string(&layer).expect("serialize");
    let restored: Layer<u64, u64> = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(layer, restored);
}

// ── Reconstruction ──────────────────────────────────────────

/// Helper: sum all span intensities.
fn span_total(spans: &[crate::view::Span<u64, u64>]) -> u64 {
    spans.iter().map(|s| s.intensity).sum()
}

#[test]
fn reconstruct_empty_pewei() {
    let p = Pewei::<u64, u64> {
        domain_start: 0,
        domain_end: crate::Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![],
    };
    let spans = p.reconstruct(0);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].start, 0);
    assert_eq!(spans[0].end, crate::Endpoint::Value(256));
    assert_eq!(spans[0].intensity, 0);
}

#[test]
fn reconstruct_single_terminal() {
    // One terminal at root depth — the simplest non-empty PEWEI.
    let p = Pewei::<u64, u64> {
        domain_start: 0,
        domain_end: crate::Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![Layer {
            transitions: vec![],
            terminals: vec![Terminal {
                start: 0,
                end: crate::Endpoint::Value(256),
                intensity: 42,
                depth: 0,
                v_depth: 0,
            }],
        }],
    };
    let spans = p.reconstruct(0);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].start, 0);
    assert_eq!(spans[0].end, crate::Endpoint::Value(256));
    assert_eq!(spans[0].intensity, 42);
}

#[test]
fn reconstruct_single_transition_truncated() {
    // One transition, max_layer=0 → fully truncated → emit total.
    let p = two_layer_pewei();
    // Truncate at layer 0 — children not visible.
    let spans = p.reconstruct(0);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].intensity, 50); // accumulated(0) + total(50)
}

#[test]
fn reconstruct_full_depth_matches_terminals() {
    // Root transition (baseline=10, total=50) with two terminal
    // children (25 and 15). Full reconstruction should produce
    // two spans whose intensities include the pro-rated baseline.
    //
    // half_bg = (0 + 10).prorate(1, 2) = 5
    // left:  5 + 25 = 30
    // right: 5 + 15 = 20
    // total: 30 + 20 = 50 ✓
    let p = two_layer_pewei();
    let spans = p.reconstruct(1);
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].start, 0);
    assert_eq!(spans[0].end, crate::Endpoint::Value(128));
    assert_eq!(spans[0].intensity, 30); // half_bg(5) + 25
    assert_eq!(spans[0].depth, 1);
    assert_eq!(spans[1].start, 128);
    assert_eq!(spans[1].end, crate::Endpoint::Value(256));
    assert_eq!(spans[1].intensity, 20); // half_bg(5) + 15
}

#[test]
fn reconstruct_energy_conservation_at_each_layer() {
    // 3-layer PEWEI:
    //   Layer 0: root transition [0,256) baseline=20, total=100
    //   Layer 1: left transition [0,128) baseline=10, total=60
    //            right terminal  [128,256) intensity=20
    //   Layer 2: left-left terminal  [0,64)  intensity=30
    //            left-right terminal [64,128) intensity=20
    //
    // Note: refinement for root  = 100 - 20 = 80
    //       refinement for left  = 60 - 10 = 50
    //       Root's children totals: 60 + 20 = 80 = refinement ✓
    //       Left's children totals: 30 + 20 = 50 = refinement ✓
    let p = three_layer_pewei();

    // At every truncation level, total energy must be 100.
    assert_eq!(span_total(&p.reconstruct(0)), 100);
    assert_eq!(span_total(&p.reconstruct(1)), 100);
    assert_eq!(span_total(&p.reconstruct(2)), 100);
}

#[test]
fn reconstruct_one_visible_one_invisible_remainder() {
    // Root transition [0,256): baseline=10, total=50, refinement=40.
    // Only left child visible: terminal [0,128) intensity=25.
    // Right child invisible — remainder = 40 - 25 = 15.
    //
    // half_bg = (0 + 10).prorate(1,2) = 5
    // left span:  5 + 25 = 30
    // right span: 5 + 15 = 20
    // total: 30 + 20 = 50 ✓
    let p = Pewei::<u64, u64> {
        domain_start: 0,
        domain_end: crate::Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: crate::Endpoint::Value(256),
                    baseline: 10,
                    total: 50,
                    refinement: 40,
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![
                    Terminal {
                        start: 0,
                        end: crate::Endpoint::Value(128),
                        intensity: 25,
                        depth: 1,
                        v_depth: 1,
                    },
                    // Right child NOT present — invisible.
                ],
            },
        ],
    };
    let spans = p.reconstruct(1);
    assert_eq!(spans.len(), 2);
    // Left: visible terminal.
    assert_eq!(spans[0].start, 0);
    assert_eq!(spans[0].end, crate::Endpoint::Value(128));
    assert_eq!(spans[0].intensity, 30); // half_bg(5) + 25
    // Right: invisible sibling remainder.
    assert_eq!(spans[1].start, 128);
    assert_eq!(spans[1].end, crate::Endpoint::Value(256));
    assert_eq!(spans[1].intensity, 20); // half_bg(5) + remainder(15)
    assert_eq!(spans[1].depth, 1);
    assert_eq!(span_total(&spans), 50);
}

#[test]
fn reconstruct_right_visible_left_invisible() {
    // Same as above but mirrored — only right child visible.
    let p = Pewei::<u64, u64> {
        domain_start: 0,
        domain_end: crate::Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: crate::Endpoint::Value(256),
                    baseline: 10,
                    total: 50,
                    refinement: 40,
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![Terminal {
                    start: 128,
                    end: crate::Endpoint::Value(256),
                    intensity: 15,
                    depth: 1,
                    v_depth: 1,
                }],
            },
        ],
    };
    let spans = p.reconstruct(1);
    assert_eq!(spans.len(), 2);
    // Left: invisible sibling. remainder = 40 - 15 = 25.
    assert_eq!(spans[0].start, 0);
    assert_eq!(spans[0].end, crate::Endpoint::Value(128));
    assert_eq!(spans[0].intensity, 30); // half_bg(5) + 25
    // Right: visible terminal.
    assert_eq!(spans[1].start, 128);
    assert_eq!(spans[1].end, crate::Endpoint::Value(256));
    assert_eq!(spans[1].intensity, 20); // half_bg(5) + 15
    assert_eq!(span_total(&spans), 50);
}

#[test]
fn reconstruct_both_children_visible() {
    // Symmetric case — both children terminals.
    let p = two_layer_pewei();
    let spans = p.reconstruct(1);
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].intensity, 30); // 5 + 25
    assert_eq!(spans[1].intensity, 20); // 5 + 15
}

#[test]
fn reconstruct_no_gaps_no_overlaps() {
    // Verify output partitions the domain.
    let p = three_layer_pewei();

    for max_layer in 0..=2 {
        let spans = p.reconstruct(max_layer);
        assert!(!spans.is_empty(), "layer {max_layer}: no spans");

        // First span starts at domain_start.
        assert_eq!(spans[0].start, 0, "layer {max_layer}: start");

        // Last span ends at domain_end.
        assert_eq!(
            spans.last().unwrap().end,
            crate::Endpoint::Value(256),
            "layer {max_layer}: end"
        );

        // Each span's end == next span's start.
        for w in spans.windows(2) {
            assert_eq!(
                w[0].end,
                crate::Endpoint::Value(w[1].start),
                "layer {max_layer}: gap between {:?} and {}",
                w[0].end,
                w[1].start
            );
        }
    }
}

#[test]
fn reconstruct_integer_rounding() {
    // Odd baseline: geometric halves receive 5 and 6.
    let p = Pewei::<u64, u64> {
        domain_start: 0,
        domain_end: crate::Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: crate::Endpoint::Value(256),
                    baseline: 11,
                    total: 51,
                    refinement: 40,
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![
                    Terminal {
                        start: 0,
                        end: crate::Endpoint::Value(128),
                        intensity: 25,
                        depth: 1,
                        v_depth: 1,
                    },
                    Terminal {
                        start: 128,
                        end: crate::Endpoint::Value(256),
                        intensity: 15,
                        depth: 1,
                        v_depth: 1,
                    },
                ],
            },
        ],
    };
    for visible in ["both", "left", "right"] {
        let mut image = p.clone();
        match visible {
            "left" => image.layers[1].terminals.retain(|terminal| terminal.start == 0),
            "right" => image.layers[1].terminals.retain(|terminal| terminal.start == 128),
            _ => {}
        }
        let spans = image.reconstruct(1);
        assert_eq!(spans.len(), 2, "{visible}");
        assert_eq!(spans[0].intensity, 30, "{visible}");
        assert_eq!(spans[1].intensity, 21, "{visible}");
        assert_eq!(span_total(&spans), 51, "{visible}");
        let truncated = image.reconstruct(0);
        assert_eq!(truncated.len(), 1, "{visible}");
        assert_eq!(span_total(&truncated), 51, "{visible}");
    }
}

thread_local! {
    static REFUSE_PARTITION: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static REFUSE_IMAGE_SUB: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct OpaqueInteger(u64);

impl crate::Accumulator for OpaqueInteger {
    type Addition = crate::Unspecified;
    type Difference = crate::Unspecified;
    type Consistency = crate::Opaque;
    const DOMAIN: crate::ValueDomain = crate::ValueDomain::NonNegative;

    fn zero() -> Self {
        Self(0)
    }
    fn add(self, right: Self) -> Self {
        Self(self.0 + right.0)
    }
    fn checked_add(self, right: Self) -> Option<Self> {
        self.0.checked_add(right.0).map(Self)
    }
    fn sub(self, right: Self) -> Self {
        Self(self.0 - right.0)
    }
    fn checked_sub(self, right: Self) -> Option<Self> {
        if (REFUSE_PARTITION.with(std::cell::Cell::get) && (self.0, right.0) == (11, 5))
            || (self.0 == 50 && REFUSE_IMAGE_SUB.with(std::cell::Cell::get) == Some(right.0))
        {
            None
        } else {
            self.0.checked_sub(right.0).map(Self)
        }
    }
}

impl crate::Proratable for OpaqueInteger {
    fn prorate(self, portion: u64, total: u64) -> Self {
        Self(<u64 as crate::Proratable>::prorate(self.0, portion, total))
    }
    fn scale_by(self, ratio: f64) -> Self {
        Self(<u64 as crate::Proratable>::scale_by(self.0, ratio))
    }
}

#[test]
fn opaque_integer_partition_and_refusal() {
    let image = Pewei::<u64, OpaqueInteger> {
        domain_start: 0,
        domain_end: crate::Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: crate::Endpoint::Value(256),
                    baseline: OpaqueInteger(11),
                    total: OpaqueInteger(51),
                    refinement: OpaqueInteger(40),
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![
                    Terminal {
                        start: 0,
                        end: crate::Endpoint::Value(128),
                        intensity: OpaqueInteger(25),
                        depth: 1,
                        v_depth: 1,
                    },
                    Terminal {
                        start: 128,
                        end: crate::Endpoint::Value(256),
                        intensity: OpaqueInteger(15),
                        depth: 1,
                        v_depth: 1,
                    },
                ],
            },
        ],
    };
    assert_eq!(
        image
            .try_reconstruct(1)
            .unwrap()
            .iter()
            .map(|span| span.intensity.0)
            .collect::<Vec<_>>(),
        vec![30, 21]
    );
    REFUSE_PARTITION.with(|flag| flag.set(true));
    assert!(image.validate().is_ok());
    assert_eq!(
        image.try_reconstruct(1),
        Err(crate::ReconstructionError::UnrepresentablePartition)
    );
    assert_eq!(image.try_reconstruct(0).unwrap()[0].intensity, OpaqueInteger(51));
    let panic = std::panic::catch_unwind(|| image.reconstruct(1)).expect_err("partition refusal");
    REFUSE_PARTITION.with(|flag| flag.set(false));
    assert_eq!(
        panic_text(&*panic),
        Some("PEWEI reconstruction refused an invalid or uncertified span: UnrepresentablePartition")
    );
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct DeclaredExactInteger(u64);

impl crate::Accumulator for DeclaredExactInteger {
    type Addition = crate::ExactCancellativeAddition;
    type Difference = crate::Unspecified;
    type Consistency = crate::Opaque;
    const DOMAIN: crate::ValueDomain = crate::ValueDomain::NonNegative;

    fn zero() -> Self {
        Self(0)
    }
    fn add(self, right: Self) -> Self {
        Self(self.0 + right.0)
    }
    fn checked_add(self, right: Self) -> Option<Self> {
        self.0.checked_add(right.0).map(Self)
    }
    fn sub(self, right: Self) -> Self {
        Self(self.0 - right.0)
    }
    fn checked_sub(self, right: Self) -> Option<Self> {
        self.0.checked_sub(right.0).map(Self)
    }
}

fn both_visible_image<V: crate::Accumulator>(baseline: V, total: V, left: V, right: V) -> Pewei<u64, V> {
    Pewei {
        domain_start: 0,
        domain_end: crate::Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: crate::Endpoint::Value(256),
                    baseline,
                    total,
                    refinement: total.checked_sub(baseline).expect("test total exceeds baseline"),
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![
                    Terminal {
                        start: 0,
                        end: crate::Endpoint::Value(128),
                        intensity: left,
                        depth: 1,
                        v_depth: 1,
                    },
                    Terminal {
                        start: 128,
                        end: crate::Endpoint::Value(256),
                        intensity: right,
                        depth: 1,
                        v_depth: 1,
                    },
                ],
            },
        ],
    }
}

#[test]
fn inconsistent_exact_image_total_is_refused() {
    let image = both_visible_image(11u64, 60, 25, 15);
    assert!(image.validate().is_err(), "exact contributions must match their total");
    let error = image.validate().unwrap_err();
    assert_eq!(
        error.to_string(),
        "transition total differs from baseline plus child energies"
    );
    for layer in [0, 1] {
        assert!(
            matches!(image.try_reconstruct(layer), Err(crate::ReconstructionError::InvalidGeometry(ref geometry))
            if geometry.to_string() == error.to_string())
        );
    }

    let opaque_policy = both_visible_image(
        DeclaredExactInteger(11),
        DeclaredExactInteger(60),
        DeclaredExactInteger(25),
        DeclaredExactInteger(15),
    );
    assert!(
        opaque_policy.validate().is_err(),
        "declared addition must select validation under an opaque numerical policy"
    );
    assert_eq!(opaque_policy.validate().unwrap_err().to_string(), error.to_string());

    let consistent = both_visible_image(11u64, 51, 25, 15);
    assert!(consistent.validate().is_ok());
    for layer in [0, 1] {
        assert_eq!(
            consistent
                .try_reconstruct(layer)
                .unwrap()
                .iter()
                .map(|span| span.intensity)
                .sum::<u64>(),
            51
        );
    }
}

#[test]
fn rounded_image_total_has_no_exact_certificate() {
    let rounded = both_visible_image(0.125f64, 0.75, 0.25, 0.125);
    assert!(
        rounded.validate().is_ok(),
        "rounded carriers retain checked subtraction without exact-total validation"
    );
    let full: f64 = rounded.try_reconstruct(1).unwrap().iter().map(|span| span.intensity).sum();
    let truncated: f64 = rounded.try_reconstruct(0).unwrap().iter().map(|span| span.intensity).sum();
    assert_eq!((full, truncated), (0.5, 0.75));

    let undeclared = both_visible_image(OpaqueInteger(11), OpaqueInteger(60), OpaqueInteger(25), OpaqueInteger(15));
    assert!(
        undeclared.validate().is_ok(),
        "an undeclared law cannot certify an exact contribution identity"
    );
}

#[test]
fn image_validation_checks_layer_cutoff_orientation() {
    let mut right_first = both_visible_image(OpaqueInteger(10), OpaqueInteger(60), OpaqueInteger(30), OpaqueInteger(20));
    let mut delayed_left = right_first.layers[1].terminals.remove(0);
    delayed_left.v_depth = 2;
    right_first.layers.push(Layer {
        transitions: vec![],
        terminals: vec![delayed_left],
    });
    assert!(right_first.validate().is_ok());

    let mut left_first = both_visible_image(OpaqueInteger(10), OpaqueInteger(60), OpaqueInteger(30), OpaqueInteger(20));
    let mut delayed_right = left_first.layers[1].terminals.remove(1);
    delayed_right.v_depth = 2;
    left_first.layers.push(Layer {
        transitions: vec![],
        terminals: vec![delayed_right],
    });
    assert!(left_first.validate().is_ok());

    REFUSE_IMAGE_SUB.with(|flag| flag.set(Some(20)));
    let right_error = right_first.validate();
    let right_reconstruction = right_first.try_reconstruct(1);
    REFUSE_IMAGE_SUB.with(|flag| flag.set(Some(30)));
    let left_error = left_first.validate();
    REFUSE_IMAGE_SUB.with(|flag| flag.set(None));

    assert!(right_error.is_err(), "right-only layer cutoff must be validated");
    assert_eq!(
        right_error.unwrap_err().to_string(),
        "transition total cannot subtract right visible child energy"
    );
    assert!(matches!(
        right_reconstruction,
        Err(crate::ReconstructionError::InvalidGeometry(_))
    ));
    assert!(left_error.is_err(), "left-only layer cutoff must be validated");
    assert_eq!(
        left_error.unwrap_err().to_string(),
        "transition total cannot subtract left visible child energy"
    );
}

#[test]
fn image_validation_checks_each_visible_child_from_remainder() {
    let full = Pewei::<u64, OpaqueInteger> {
        domain_start: 0,
        domain_end: crate::Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: crate::Endpoint::Value(256),
                    baseline: OpaqueInteger(10),
                    total: OpaqueInteger(60),
                    refinement: OpaqueInteger(50),
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![
                    Terminal {
                        start: 0,
                        end: crate::Endpoint::Value(128),
                        intensity: OpaqueInteger(30),
                        depth: 1,
                        v_depth: 1,
                    },
                    Terminal {
                        start: 128,
                        end: crate::Endpoint::Value(256),
                        intensity: OpaqueInteger(20),
                        depth: 1,
                        v_depth: 1,
                    },
                ],
            },
        ],
    };
    assert!(full.validate().is_ok());
    let mut left_only = full.clone();
    left_only.layers[1].terminals.retain(|terminal| terminal.start == 0);
    let mut right_only = full.clone();
    right_only.layers[1].terminals.retain(|terminal| terminal.start == 128);

    REFUSE_IMAGE_SUB.with(|flag| flag.set(Some(20)));
    assert!(
        full.validate().is_err(),
        "right child subtraction must be checked from the remainder"
    );
    let full_error = full.validate().unwrap_err();
    let reconstruction_error = full.try_reconstruct(1).unwrap_err();
    let truncated_error = full.try_reconstruct(0).unwrap_err();
    let right_error = right_only.validate().unwrap_err();
    REFUSE_IMAGE_SUB.with(|flag| flag.set(Some(30)));
    assert!(
        left_only.validate().is_err(),
        "left child subtraction must be checked from the remainder"
    );
    let left_error = left_only.validate().unwrap_err();
    REFUSE_IMAGE_SUB.with(|flag| flag.set(None));

    assert_eq!(
        full_error.to_string(),
        "transition total cannot subtract right visible child energy"
    );
    assert_eq!(right_error.to_string(), full_error.to_string());
    assert_eq!(
        left_error.to_string(),
        "transition total cannot subtract left visible child energy"
    );
    for error in [reconstruction_error, truncated_error] {
        assert!(matches!(error, crate::ReconstructionError::InvalidGeometry(ref geometry)
            if geometry.to_string() == full_error.to_string()));
    }
}

#[test]
fn reconstruct_f64_coordinates() {
    let p = Pewei::<f64, f64> {
        domain_start: 0.0,
        domain_end: crate::Endpoint::Value(8.0),
        domain_bits: 3,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0.0,
                    end: crate::Endpoint::Value(8.0),
                    baseline: 2.0,
                    total: 10.0,
                    refinement: 8.0,
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![
                    Terminal {
                        start: 0.0,
                        end: crate::Endpoint::Value(4.0),
                        intensity: 5.0,
                        depth: 1,
                        v_depth: 1,
                    },
                    Terminal {
                        start: 4.0,
                        end: crate::Endpoint::Value(8.0),
                        intensity: 3.0,
                        depth: 1,
                        v_depth: 1,
                    },
                ],
            },
        ],
    };
    let spans = p.reconstruct(1);
    assert_eq!(spans.len(), 2);
    // half_bg = (0 + 2).prorate(1, 2) = 1.0
    assert!((spans[0].intensity - 6.0).abs() < f64::EPSILON); // 1.0 + 5.0
    assert!((spans[1].intensity - 4.0).abs() < f64::EPSILON); // 1.0 + 3.0
    let total: f64 = spans.iter().map(|s| s.intensity).sum();
    assert!((total - 10.0).abs() < f64::EPSILON);
}

#[test]
fn reconstruct_max_layer_clamped() {
    // max_layer beyond layer_count should behave like full depth.
    let p = Pewei::<u64, u64> {
        domain_start: 0,
        domain_end: crate::Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![Layer {
            transitions: vec![],
            terminals: vec![Terminal {
                start: 0,
                end: crate::Endpoint::Value(256),
                intensity: 42,
                depth: 0,
                v_depth: 0,
            }],
        }],
    };
    let a = p.reconstruct(0);
    let b = p.reconstruct(100);
    assert_eq!(a, b);
}

#[test]
fn reconstruct_output_sorted_by_start() {
    let p = three_layer_pewei();
    for max_layer in 0..=2 {
        let spans = p.reconstruct(max_layer);
        for w in spans.windows(2) {
            assert!(
                w[0].start < w[1].start,
                "layer {max_layer}: not sorted — {} >= {}",
                w[0].start,
                w[1].start
            );
        }
    }
}

// ── D1: Reconstruct value verification (ADR-M-039) ─────────

/// Build a graph, extract a PEWEI, reconstruct, and verify that span
/// intensities sum to `total_sum()` (energy conservation).
#[test]
fn reconstruct_from_graph_energy_conservation() {
    let g = GraphCreator::<_, _, 8>::new(low_threshold_config())
        .observe(42, 10u64)
        .observe(200, 5u64)
        .observe(42, 20u64)
        .observe(100, 15u64)
        .check_every(1)
        .build();

    let total = g.total_sum();
    assert_eq!(total, 50);

    let pewei = g.extract();
    let max_layer = pewei.layer_count().saturating_sub(1);
    let spans = pewei.reconstruct(max_layer);

    assert_partitions_domain(&spans, 0, 256);

    let span_sum: u64 = spans.iter().map(|s| s.intensity).sum();
    assert_eq!(span_sum, total);
}

/// After many observations at a single point, the reconstruction's
/// total energy should match `total_sum()`.
#[test]
fn reconstruct_concentrated_observation() {
    let g = GraphCreator::<_, _, 8>::new(low_threshold_config())
        .hotspot(128, 1, 20)
        .check_every(1)
        .build();

    let total = g.total_sum();
    assert_eq!(total, 20);

    let pewei = g.extract();
    let spans = pewei.reconstruct(pewei.layer_count().saturating_sub(1));

    let span_sum: u64 = spans.iter().map(|s| s.intensity).sum();
    assert_eq!(span_sum, total);

    assert_partitions_domain(&spans, 0, 256);

    // The span containing coordinate 128 should have nonzero intensity.
    let hot_span = spans.iter().find(|s| s.end.contains_from(s.start, 128)).unwrap();
    assert!(
        hot_span.intensity > 0,
        "span covering the observation point should have nonzero intensity",
    );
}

/// Reconstruct at full depth from a live graph with multiple layers
/// and verify energy is preserved.
#[test]
fn reconstruct_from_graph_full_depth_conserves_energy() {
    let g = GraphCreator::<_, _, 8>::new(low_threshold_config())
        .sweep(256, 8)
        .check_every(1)
        .build();

    let total = g.total_sum();
    let pewei = g.extract();
    assert!(pewei.layer_count() >= 2, "need multiple layers for this test");

    let max_layer = pewei.layer_count().saturating_sub(1);
    let spans = pewei.reconstruct(max_layer);

    // Full-depth reconstruction should conserve energy.
    let span_sum: u64 = spans.iter().map(|s| s.intensity).sum();
    assert_eq!(span_sum, total);

    assert_partitions_domain(&spans, 0, 256);
}

/// Verify reconstruct span values against `range_sum()` — the
/// independent summation cross-check described in ADR-M-039 D1.
#[test]
fn reconstruct_cross_check_against_range_sum() {
    let g = GraphCreator::<_, _, 8>::new(low_threshold_config())
        .observe(10u64, 8u64)
        .observe(50u64, 12u64)
        .observe(200u64, 6u64)
        .check_every(1)
        .build();

    let pewei = g.extract();
    let spans = pewei.reconstruct(pewei.layer_count().saturating_sub(1));

    // The full-domain range sum and represented reconstruction total agree.
    // Per-region estimates use distinct spatial expressions.
    let span_sum: u64 = spans.iter().map(|s| s.intensity).sum();
    let range_sum: u64 = g.range_sum(..);
    assert_eq!(span_sum, range_sum);
}

/// Extract from a graph built with `GraphCreator::spread` and verify
/// energy conservation and domain partitioning.
#[test]
fn extract_via_graph_creator_conserves_energy() {
    let g = GraphCreator::<u64, u64, 8>::default_u64()
        .spread(256, 5, 50)
        .check_every(10)
        .build();

    let total = g.total_sum();
    let pewei = g.extract();
    let spans = pewei.reconstruct(pewei.layer_count().saturating_sub(1));
    let span_sum: u64 = spans.iter().map(|s| s.intensity).sum();

    assert_eq!(span_sum, total);
    assert_partitions_domain(&spans, 0, 256);
}

/// Extract from a spread graph and verify the span partition
/// covers the full domain with sorted, contiguous intervals.
#[test]
fn extract_spread_graph_partitions_domain() {
    let g = GraphCreator::<_, _, 8>::new(default_config())
        .burst(256, 3, 20, 42u64, 50, 10)
        .check_every(5)
        .build();

    let pewei = g.extract();

    // At every truncation level, partitioning must hold.
    for layer in 0..pewei.layer_count() {
        let spans = pewei.reconstruct(layer);
        assert_partitions_domain(&spans, 0, 256);

        // Sorted by start.
        for w in spans.windows(2) {
            assert!(
                w[0].start < w[1].start,
                "layer {layer}: not sorted — {} >= {}",
                w[0].start,
                w[1].start,
            );
        }
    }
}

// ── Layer structural checks ─────────────────────────────────

/// Every transition in an extracted PEWEI should have total >= baseline.
#[test]
fn layer_transition_total_ge_baseline() {
    let g = GraphCreator::<u64, _, 8>::new(low_threshold_config())
        .spread(256, 5, 40)
        .check_every(5)
        .build();

    let pewei = g.extract();
    for (li, layer) in pewei.layers.iter().enumerate() {
        for (ti, tr) in layer.transitions.iter().enumerate() {
            assert!(
                tr.total >= tr.baseline,
                "layer {li}, transition {ti}: total ({}) < baseline ({})",
                tr.total,
                tr.baseline,
            );
            assert_eq!(
                tr.refinement,
                tr.total - tr.baseline,
                "layer {li}, transition {ti}: refinement mismatch",
            );
        }
    }
}

/// Every terminal should have positive width (start < end).
#[test]
fn layer_terminals_have_positive_width() {
    let g = GraphCreator::<_, _, 8>::new(default_config())
        .zigzag(0u64, 255u64, 5, 30)
        .check_every(5)
        .build();

    let pewei = g.extract();
    for (li, layer) in pewei.layers.iter().enumerate() {
        for (ti, term) in layer.terminals.iter().enumerate() {
            assert!(
                crate::Endpoint::Value(term.start) < term.end,
                "layer {li}, terminal {ti}: start ({}) >= end ({:?})",
                term.start,
                term.end,
            );
            assert!(term.width().to_f64() > 0.0, "layer {li}, terminal {ti}: zero width");
        }
    }
}

// ── Shared test fixtures ────────────────────────────────────

/// Two-layer PEWEI used by several reconstruction tests.
///
/// Layer 0: root transition [0,256) baseline=10, total=50
/// Layer 1: left terminal [0,128) intensity=25
///          right terminal [128,256) intensity=15
fn two_layer_pewei() -> Pewei<u64, u64> {
    Pewei {
        domain_start: 0,
        domain_end: crate::Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: crate::Endpoint::Value(256),
                    baseline: 10,
                    total: 50,
                    refinement: 40,
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![
                    Terminal {
                        start: 0,
                        end: crate::Endpoint::Value(128),
                        intensity: 25,
                        depth: 1,
                        v_depth: 1,
                    },
                    Terminal {
                        start: 128,
                        end: crate::Endpoint::Value(256),
                        intensity: 15,
                        depth: 1,
                        v_depth: 1,
                    },
                ],
            },
        ],
    }
}

/// Three-layer PEWEI used by energy-conservation and partition tests.
///
/// Layer 0: root transition [0,256) baseline=20, total=100
/// Layer 1: left transition [0,128) baseline=10, total=60
///          right terminal  [128,256) intensity=20
/// Layer 2: left-left terminal  [0,64)  intensity=30
///          left-right terminal [64,128) intensity=20
fn three_layer_pewei() -> Pewei<u64, u64> {
    Pewei {
        domain_start: 0,
        domain_end: crate::Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: crate::Endpoint::Value(256),
                    baseline: 20,
                    total: 100,
                    refinement: 80,
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: crate::Endpoint::Value(128),
                    baseline: 10,
                    total: 60,
                    refinement: 50,
                    depth: 1,
                    v_depth: 1,
                }],
                terminals: vec![Terminal {
                    start: 128,
                    end: crate::Endpoint::Value(256),
                    intensity: 20,
                    depth: 1,
                    v_depth: 1,
                }],
            },
            Layer {
                transitions: vec![],
                terminals: vec![
                    Terminal {
                        start: 0,
                        end: crate::Endpoint::Value(64),
                        intensity: 30,
                        depth: 2,
                        v_depth: 2,
                    },
                    Terminal {
                        start: 64,
                        end: crate::Endpoint::Value(128),
                        intensity: 20,
                        depth: 2,
                        v_depth: 2,
                    },
                ],
            },
        ],
    }
}

/// Assert that spans partition `[lo, hi)` with no gaps or overlaps.
fn assert_partitions_domain(spans: &[crate::view::Span<u64, u64>], lo: u64, hi: u64) {
    assert!(!spans.is_empty(), "no spans");
    assert_eq!(spans.first().unwrap().start, lo, "first span doesn't start at {lo}");
    assert_eq!(
        spans.last().unwrap().end,
        crate::Endpoint::Value(hi),
        "last span doesn't end at {hi}"
    );
    for w in spans.windows(2) {
        assert_eq!(
            w[0].end,
            crate::Endpoint::Value(w[1].start),
            "gap/overlap between {:?} and {}",
            w[0].end,
            w[1].start
        );
    }
}

// ── Depth-limited extraction (§ADR M-041) ───────────────────

/// `extract_to(0)` on a multi-layer tree emits only layer 0
/// (or fewer, if the V-root is structural and has no entries at
/// depth 0).
#[test]
fn extract_to_zero_single_layer() {
    let g = GraphCreator::<u64, _, 8>::new(low_threshold_config())
        .sweep(256, 8)
        .check_every(1)
        .build();

    let full = g.extract();
    assert!(full.layer_count() >= 2, "need multiple layers");

    let limited = g.extract_to(0);
    assert!(limited.layer_count() <= 1);
    assert!(limited.total_energy() <= full.total_energy());

    // With depth limit 1 we should get strictly fewer layers.
    let limited1 = g.extract_to(1);
    assert!(limited1.layer_count() <= full.layer_count());
    assert!(limited1.total_energy() <= full.total_energy());
}

/// `extract_to(u32::MAX)` produces the same result as `extract()`.
#[test]
fn extract_to_equals_extract_at_max() {
    let g = GraphCreator::<u64, _, 8>::new(low_threshold_config())
        .observe(42u64, 10u64)
        .observe(200u64, 5u64)
        .observe(42u64, 20u64)
        .check_every(1)
        .build();

    let full = g.extract();
    let max = g.extract_to(u32::MAX);
    assert_eq!(full, max);
}

/// Depth-limited energy is always ≤ full energy.
#[test]
fn extract_to_energy_subset() {
    let g = GraphCreator::<u64, _, 8>::new(low_threshold_config())
        .spread(256, 5, 40)
        .check_every(5)
        .build();

    let full = g.extract();
    let full_energy = full.total_energy();

    #[allow(clippy::cast_possible_truncation)] // layer count ≤ N ≤ 64
    for k in 0..full.layer_count() as u32 {
        let limited = g.extract_to(k);
        assert!(
            limited.total_energy() <= full_energy,
            "extract_to({k}) energy {} > full energy {full_energy}",
            limited.total_energy(),
        );
    }
}

/// `reconstruct(all)` on a depth-limited PEWEI matches
/// `reconstruct(K)` on the full PEWEI.
#[test]
fn extract_to_reconstruct_matches_full_reconstruct_k() {
    let g = GraphCreator::<u64, _, 8>::new(low_threshold_config())
        .sweep(256, 8)
        .check_every(1)
        .build();

    let full = g.extract();
    assert!(full.layer_count() >= 2, "need multiple layers");

    #[allow(clippy::cast_possible_truncation)] // layer count ≤ N ≤ 64
    for k in 0..full.layer_count() as u32 {
        let limited = g.extract_to(k);
        let limited_spans = limited.reconstruct(limited.layer_count().saturating_sub(1));
        let full_spans = full.reconstruct(k as usize);
        assert_eq!(
            limited_spans, full_spans,
            "extract_to({k}).reconstruct(all) != extract().reconstruct({k})",
        );
    }
}

/// `v_depth_limit` is `None` for a full extraction.
#[test]
fn extract_to_metadata_none_for_full() {
    let g = GraphCreator::<u64, _, 8>::new(low_threshold_config())
        .observe(42u64, 10u64)
        .check_every(1)
        .build();

    assert!(g.extract().v_depth_limit.is_none());
    assert!(g.extract_to(u32::MAX).v_depth_limit.is_none());
}

/// `v_depth_limit` is `Some(K)` when extraction is genuinely truncated.
#[test]
fn extract_to_metadata_some_for_limited() {
    let g = GraphCreator::<u64, _, 8>::new(low_threshold_config())
        .sweep(256, 8)
        .check_every(1)
        .build();

    let full = g.extract();
    assert!(full.layer_count() >= 2, "need multiple layers");

    let limited = g.extract_to(0);
    assert_eq!(limited.v_depth_limit, Some(0));
}

/// `layers_to(K)` yields the same node count as `extract_to(K)`.
#[test]
fn layers_to_matches_extract_to() {
    let g = GraphCreator::<u64, _, 8>::new(low_threshold_config())
        .spread(256, 5, 40)
        .check_every(5)
        .build();

    let full = g.extract();
    #[allow(clippy::cast_possible_truncation)] // layer count ≤ N ≤ 64
    for k in 0..full.layer_count() as u32 {
        let extracted_count = g.extract_to(k).node_count();
        let iterated_count = g.layers_to(k as usize).count();
        assert_eq!(
            extracted_count, iterated_count,
            "extract_to({k}).node_count() != layers_to({k}).count()",
        );
    }
}

/// `layers_to(usize::MAX)` yields the same nodes as `layers()`.
#[test]
fn layers_to_full_equals_layers() {
    let g = GraphCreator::<u64, _, 8>::new(low_threshold_config())
        .observe(42u64, 10u64)
        .observe(200u64, 5u64)
        .check_every(1)
        .build();

    let full: Vec<_> = g.layers().collect();
    let max: Vec<_> = g.layers_to(usize::MAX).collect();
    assert_eq!(full, max);
}
