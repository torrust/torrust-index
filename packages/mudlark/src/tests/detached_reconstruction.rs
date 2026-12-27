// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Detached reconstruction witnesses.
//!
//! - `rounded_residuals_use_bound_in_both_orientations`: the final negative
//!   span is clamped only when the represented-leaf enclosure contains zero.
//! - `scalar_and_corrupt_bounds_refuse`: scalar images cannot recover evidence,
//!   invalidated or unavailable companions refuse, while a useful radius
//!   remains sufficient after count exhaustion,
//!   and a corrupted total outside the enclosure is refused.
//! - `signed_residuals_survive_without_evidence`: signed values keep negatives.
//! - `exact_domains_keep_or_refuse_residuals`: exact policies never clamp.
//! - `scalar_convenience_panics_on_uncertified_residual`: the convenience
//!   method delegates refusal to a documented panic.
//! - `fresh_local_image_producer_bounds_survive_eviction_and_truncation`:
//!   extracted transitions match fresh G folds and satisfy the reserved local producer bound.
//! - `checked_extraction_refuses_unavailable_child_sum`:
//!   scalar extraction declares the checked child-fold refusal.
//! - `graph_extraction_refolds_refinement_without_subtraction`:
//!   bounded and scalar graph extraction use current child sums when subtraction refuses.
//! - `bounded_reconstruction_extracts_only_requested_layers`:
//!   bounded extraction validates and matches the full image prefix.
//! - `graph_reconstruction_refuses_after_interrupted_commit`:
//!   interrupted IEEE and exact graphs refuse graph-backed reconstruction permanently.

use crate::pewei::{BoundLayer, BoundSnapshot, Layer, Pewei, ReconstructionError, Terminal, Transition};
use crate::traits::consistency::Tracked;
use crate::{Endpoint, SignedF32};

thread_local! {
    static REFUSE_REFINEMENT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static REFUSE_CHILD_SUM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn panic_text(payload: &(dyn std::any::Any + Send)) -> &str {
    payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .expect("string payload")
}

#[test]
fn graph_reconstruction_refuses_after_interrupted_commit() {
    let mut graph: crate::GvGraph<u64, f64, 8> = crate::tests::checked_fixture(5.0, 3, None);
    let needs_revalidation = |graph: &crate::GvGraph<u64, f64, 8>| graph.consistency_evidence.needs_establishment();
    assert!(!needs_revalidation(&graph));
    graph.observe(42, 10.0);
    crate::graph_budget::PANIC_BEFORE_REBALANCE.with(|flag| flag.set(true));
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.observe(42, 1.0)));
    let payload = interrupted.expect_err("injected interruption");
    assert_eq!(panic_text(&*payload), "interrupted before rebalance");
    assert!(needs_revalidation(&graph));
    assert_eq!(
        graph.try_reconstruct(8, crate::ValidationAcceptance::AcceptValidOrIndeterminate),
        Err(ReconstructionError::GraphNeedsRevalidation)
    );
    let reused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| graph.observe(220, 0.0)));
    let payload = reused.expect_err("interrupted graph must refuse reuse");
    assert_eq!(panic_text(&*payload), "graph mutation refused: interrupted commit");

    let mut exact: crate::GvGraph<u64, u64, 8> = crate::tests::checked_fixture(5, 3, None);
    exact.observe(42, 10);
    crate::graph_budget::PANIC_BEFORE_REBALANCE.with(|flag| flag.set(true));
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| exact.observe(42, 1)));
    let payload = interrupted.expect_err("injected interruption");
    assert_eq!(panic_text(&*payload), "interrupted before rebalance");
    assert_eq!(
        exact.try_reconstruct(8, crate::ValidationAcceptance::AcceptValidOrIndeterminate),
        Err(ReconstructionError::GraphNeedsRevalidation)
    );
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct RefusingValue(u64);

impl crate::Accumulator for RefusingValue {
    type Addition = crate::Unspecified;
    type Difference = crate::Unspecified;
    type Consistency = crate::Exact;
    const DOMAIN: crate::ValueDomain = crate::ValueDomain::NonNegative;

    fn zero() -> Self {
        Self(0)
    }
    fn add(self, right: Self) -> Self {
        Self(self.0 + right.0)
    }
    fn checked_add(self, right: Self) -> Option<Self> {
        if REFUSE_CHILD_SUM.with(std::cell::Cell::get) {
            None
        } else {
            self.0.checked_add(right.0).map(Self)
        }
    }
    fn sub(self, right: Self) -> Self {
        self.checked_sub(right).unwrap()
    }
    fn checked_sub(self, right: Self) -> Option<Self> {
        if REFUSE_REFINEMENT.with(std::cell::Cell::get) && self.0 > right.0 {
            None
        } else {
            self.0.checked_sub(right.0).map(Self)
        }
    }
}

impl crate::Inspectable for RefusingValue {
    fn to_f64_approx(self) -> f64 {
        <u64 as crate::Inspectable>::to_f64_approx(self.0)
    }
    fn from_f64(value: f64) -> Self {
        Self(<u64 as crate::Inspectable>::from_f64(value))
    }
}

impl crate::Proratable for RefusingValue {
    fn prorate(self, portion: u64, total: u64) -> Self {
        Self(<u64 as crate::Proratable>::prorate(self.0, portion, total))
    }
    fn scale_by(self, factor: f64) -> Self {
        Self(<u64 as crate::Proratable>::scale_by(self.0, factor))
    }
}

#[test]
fn graph_extraction_refolds_refinement_without_subtraction() {
    let mut graph: crate::GvGraph<u64, RefusingValue, 8> = crate::tests::checked_fixture(RefusingValue(5), 3, None);
    graph.observe(42, RefusingValue(10));
    graph.observe(200, RefusingValue(10));
    let transition_layer = graph
        .extract()
        .layers
        .iter()
        .position(|layer| {
            layer
                .transitions
                .iter()
                .any(|transition| transition.total.0 > transition.baseline.0)
        })
        .expect("graph has a transition with represented refinement");
    REFUSE_REFINEMENT.with(|flag| flag.set(true));
    let plain = graph.extract();
    let bounded = graph.extract_internal::<true>(u32::MAX);
    REFUSE_REFINEMENT.with(|flag| flag.set(false));
    assert_eq!(plain.layers, graph.extract().layers);
    let bounded = bounded.expect("child refinement does not require subtraction");
    assert_eq!(bounded.image.layers, plain.layers);
    assert!(transition_layer < bounded.image.layers.len());
}

#[test]
fn checked_extraction_refuses_unavailable_child_sum() {
    let mut graph: crate::GvGraph<u64, RefusingValue, 8> = crate::tests::checked_fixture(RefusingValue(5), 3, None);
    graph.observe(42, RefusingValue(10));
    graph.observe(200, RefusingValue(10));
    assert!(graph.extract().layers.iter().any(|layer| !layer.transitions.is_empty()));
    REFUSE_CHILD_SUM.with(|flag| flag.set(true));
    let error = graph.extract_internal::<false>(u32::MAX).err();
    assert_eq!(error, Some(ReconstructionError::UnrepresentableAddition));
    let panic = std::panic::catch_unwind(|| graph.extract()).expect_err("scalar extraction refuses unavailable child sum");
    REFUSE_CHILD_SUM.with(|flag| flag.set(false));
    assert_eq!(
        panic_text(&*panic),
        "GvGraph::extract_to(): unrepresentable detached addition"
    );
}

#[test]
fn bounded_reconstruction_extracts_only_requested_layers() {
    let mut graph: crate::GvGraph<u64, f32, 8> = crate::tests::checked_fixture(5.0, 4, None);
    for coordinate in [20, 70, 140, 220, 30, 80, 150, 230] {
        graph.observe(coordinate, 10.0);
    }
    let full = graph.extract_internal::<true>(u32::MAX).unwrap();
    assert!(full.image.layers.len() > 2);
    let limited = graph.extract_internal::<true>(1).unwrap();
    assert_eq!(limited.image.layers, full.image.layers[..limited.image.layers.len()]);
    assert_eq!(limited.image.v_depth_limit, Some(1));
    assert!(limited.image.assess_validity().accept_valid_or_indeterminate().is_ok());
    assert_eq!(
        limited.try_reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate),
        full.try_reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate)
    );
}

fn local_upper(value: f64) -> f64 {
    if value == 0.0 {
        0.0
    } else {
        f64::from_bits(value.to_bits() + 1)
    }
}

fn local_lower(value: f64) -> f64 {
    f64::from_bits(value.to_bits() - 1)
}

fn find_local_node(
    graph: &crate::GvGraph<u64, f32, 8>,
    id: crate::handle::GSlotPointer,
    start: u64,
    depth: u32,
) -> Option<crate::handle::GSlotPointer> {
    let node = graph.gnodes.get(id.index());
    if node.lo == start && node.depth == depth {
        return Some(id);
    }
    [node.left, node.right]
        .into_iter()
        .flatten()
        .find_map(|child| find_local_node(graph, child, start, depth))
}

#[test]
fn fresh_local_image_producer_bounds_survive_eviction_and_truncation() {
    let mut saw_left_visible = false;
    let mut saw_right_visible = false;
    let mut saw_truncated = false;
    let mut saw_gap = false;
    let mut saw_fully_truncated = false;
    for mirror in [false, true] {
        let capacity = crate::config::AddressableCapacity::for_graph::<u64, f32>();
        let hard = crate::config::NodeBudget::explicit(48, capacity)
            .expect("valid ceiling")
            .budget();
        let checked = crate::config::CheckedConfig::<u64, f32, 8>::new(
            crate::config::SplitThreshold::new(5.0).expect("positive threshold"),
            crate::config::CreationDepth::new(5),
            Some(hard),
            None,
        )
        .expect("checked configuration");
        let mut owner = crate::GraphOwner::from_checked(checked);
        for step in 0..400u64 {
            let coord = (step * 73) % 256;
            owner
                .observe(if mirror { 255 - coord } else { coord }, 1.1)
                .expect("observation completes");
        }
        let graph = owner.ready().expect("observations leave ready storage");
        assert!(graph.structural_mutation_counts().evictions > 0);

        let full = graph.extract();
        for limit in 0..full.layer_count() {
            let image = graph.extract_to(u32::try_from(limit).unwrap());
            for layer in &image.layers {
                for transition in &layer.transitions {
                    let id = find_local_node(graph, graph.g_root, transition.start, transition.depth).unwrap();
                    let node = graph.gnodes.get(id.index());
                    let left = node.left.map_or(0.0, |child| graph.gnodes.get(child.index()).sum_value());
                    let right = node.right.map_or(0.0, |child| graph.gnodes.get(child.index()).sum_value());
                    assert_eq!(transition.baseline, node.own_value());
                    assert_eq!(transition.total, node.sum_value());
                    // This graph refolds after observations and nonzero evictions;
                    // removing a zero child leaves the same scalar fold.
                    let fresh_total = node.own_value() + (left + right);
                    assert_eq!(
                        node.sum_value().to_bits(),
                        fresh_total.to_bits(),
                        "G fold differs at {transition:?}"
                    );
                    let exact = f64::from(node.own_value()) + f64::from(left) + f64::from(right);
                    let unit_roundoff = 2f64.powi(-24);
                    let twice_unit = 2f64.powi(-23);
                    let one_minus_unit = local_lower(1.0 - unit_roundoff);
                    let denominator_bound = local_lower(one_minus_unit * one_minus_unit);
                    let sum_bound = local_upper(f64::from(transition.total) / denominator_bound);
                    let relative_allowance = local_upper(twice_unit / local_lower(1.0 - twice_unit));
                    let local_allowance = local_upper(relative_allowance * sum_bound);
                    assert!(exact <= sum_bound, "local sum exceeds producer bound: {transition:?}");
                    assert!(
                        (f64::from(transition.total) - exact).abs() <= local_allowance,
                        "local fold exceeds producer allowance: {transition:?}"
                    );

                    let midpoint = <u64 as crate::traits::Coordinate>::midpoint(transition.start, transition.depth, 8).unwrap();
                    let child_visible = |start| {
                        image
                            .layers
                            .iter()
                            .flat_map(|layer| {
                                layer
                                    .transitions
                                    .iter()
                                    .map(|tr| (tr.start, tr.depth))
                                    .chain(layer.terminals.iter().map(|t| (t.start, t.depth)))
                            })
                            .any(|(s, depth)| s == start && depth == transition.depth + 1)
                    };
                    let left_visible = child_visible(transition.start);
                    let right_visible = child_visible(midpoint);
                    saw_left_visible |= left_visible && !right_visible;
                    saw_right_visible |= right_visible && !left_visible;
                    saw_fully_truncated |= !left_visible && !right_visible;
                    saw_truncated |= limit + 1 < full.layer_count();
                    saw_gap |= (node.left.is_none() && !left_visible) || (node.right.is_none() && !right_visible);
                }
            }
        }
    }
    assert!(
        saw_left_visible && saw_right_visible && saw_truncated && saw_gap && saw_fully_truncated,
        "left={saw_left_visible} right={saw_right_visible} truncated={saw_truncated} gap={saw_gap} fully={saw_fully_truncated}"
    );
}

fn rounded_image(left_visible: bool) -> Pewei<u64, f32> {
    let (start, end) = if left_visible { (0, 128) } else { (128, 256) };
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
                    start,
                    end: Endpoint::Value(end),
                    intensity: 1.0,
                    depth: 1,
                    v_depth: 1,
                }],
            },
        ],
    }
}

fn bounded_image_with_evidence(
    left_visible: bool,
    evidence: crate::traits::consistency::FloatEvidence,
) -> BoundSnapshot<u64, f32> {
    let baseline = Tracked::leaf_for_test(2f32.powi(-24));
    let visible = Tracked::leaf_for_test(1.0f32);
    let total = baseline.add(visible);
    assert_eq!(total.parts().0, 1.0);
    BoundSnapshot::new(
        rounded_image(left_visible),
        vec![
            BoundLayer {
                transitions: vec![total],
                terminals: vec![],
            },
            BoundLayer {
                transitions: vec![],
                terminals: vec![visible],
            },
        ],
        Some(evidence),
    )
}

fn bounded_image(left_visible: bool) -> BoundSnapshot<u64, f32> {
    bounded_image_with_evidence(left_visible, crate::traits::consistency::fresh_float_evidence())
}

#[test]
fn rounded_residuals_use_bound_in_both_orientations() {
    let smallest = f32::from_bits(1);
    let (_, right) = Tracked::leaf_for_test(smallest).checked_partition_half().unwrap();
    let (center, radius) = right.parts();
    assert_eq!(center, 0.0);
    assert!(crate::traits::consistency::radius_covers_reference(
        center,
        radius,
        f64::from(smallest) / 2.0,
    ));
    for left_visible in [true, false] {
        let spans = bounded_image(left_visible)
            .try_reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate)
            .unwrap();
        assert_eq!(spans.len(), 2);
        let hidden = if left_visible { &spans[1] } else { &spans[0] };
        assert_eq!(hidden.intensity, 0.0);
        // The represented hidden contribution is zero. Only the rounded
        // subtraction and half-background produce the negative scalar.
        assert_eq!(spans.iter().map(|span| span.intensity).sum::<f32>(), 1.0);
        let baseline = Tracked::leaf_for_test(2f32.powi(-24));
        let visible = Tracked::leaf_for_test(1.0f32);
        let total = baseline.add(visible);
        let (left_half, right_half) = baseline.checked_partition_half().unwrap();
        let (visible_background, hidden_background) = if left_visible {
            (left_half, right_half)
        } else {
            (right_half, left_half)
        };
        let hidden_value = hidden_background.add(total.checked_sub(baseline).unwrap().checked_sub(visible).unwrap());
        let (hidden_center, hidden_radius) = hidden_value.parts();
        assert!(crate::traits::consistency::radius_covers_reference(
            hidden_center,
            hidden_radius,
            f64::from(2f32.powi(-25))
        ));
        // Zero in the interval is the separate clamp condition.
        assert!(crate::traits::consistency::radius_covers_reference(
            hidden_center,
            hidden_radius,
            0.0
        ));
        let visible_value = visible_background.add(visible);
        let (visible_center, visible_radius) = visible_value.parts();
        assert!(crate::traits::consistency::radius_covers_reference(
            visible_center,
            visible_radius,
            1.0 + 2f64.powi(-25),
        ));
        let represented_before = f64::from(visible_center) + f64::from(hidden_center);
        let represented_after: f64 = spans.iter().map(|span| f64::from(span.intensity)).sum();
        assert_eq!(represented_after - represented_before, -f64::from(hidden_center));
    }
}

#[test]
fn scalar_and_corrupt_bounds_refuse() {
    let image = rounded_image(true);
    assert_eq!(
        image.try_reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate),
        Err(ReconstructionError::NegativeWithoutEvidence)
    );
    let mut snapshot = bounded_image(true);
    snapshot.image.layers[0].transitions[0].total = 0.5;
    assert_eq!(
        snapshot.try_reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate),
        Err(ReconstructionError::InvalidEvidenceBinding)
    );
    let mut wrong_domain = bounded_image(true);
    wrong_domain.image.domain_bits = 7;
    assert_eq!(
        wrong_domain.try_reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate),
        Err(ReconstructionError::InvalidEvidenceBinding)
    );

    let mut corrupted_image = rounded_image(true);
    corrupted_image.layers[0].transitions[0].total = 0.5;
    corrupted_image.root_total = 0.5;
    let original = Tracked::leaf_for_test(2f32.powi(-24)).add(Tracked::leaf_for_test(1.0));
    let corrupted = BoundSnapshot::new(
        corrupted_image,
        vec![
            BoundLayer {
                transitions: vec![Tracked::stored_for_test(0.5, original.parts().1)],
                terminals: vec![],
            },
            BoundLayer {
                transitions: vec![],
                terminals: vec![Tracked::leaf_for_test(1.0)],
            },
        ],
        Some(crate::traits::consistency::fresh_float_evidence()),
    );
    assert_eq!(
        corrupted.try_reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate),
        Err(ReconstructionError::NegativeBeyondBound)
    );

    let mut unavailable = bounded_image(true);
    unavailable.layers[0].transitions[0] = Tracked::stored_for_test(1.0, crate::traits::consistency::unavailable_radius::<f32>());
    assert_eq!(
        unavailable.try_reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate),
        Err(ReconstructionError::NegativeWithoutEvidence)
    );

    let mut invalid_domain = crate::traits::consistency::fresh_float_evidence();
    invalid_domain.domain_ok = false;
    assert_eq!(
        bounded_image_with_evidence(true, invalid_domain)
            .try_reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate),
        Err(ReconstructionError::NegativeWithoutEvidence)
    );

    let mut exhausted = crate::traits::consistency::fresh_float_evidence();
    exhausted.count = None;
    assert!(
        bounded_image_with_evidence(true, exhausted)
            .try_reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate)
            .is_ok()
    );
}

#[test]
fn signed_residuals_survive_without_evidence() {
    let image = Pewei {
        domain_start: 0u64,
        domain_end: Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        root_total: SignedF32::default(),
        v_depth_limit: Some(1),
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: Endpoint::Value(256),
                    baseline: SignedF32(0.0),
                    total: SignedF32(0.0),
                    children_total: SignedF32(0.0),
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
                    intensity: SignedF32(1.0),
                    depth: 1,
                    v_depth: 1,
                }],
            },
        ],
    };
    let spans = image
        .try_reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate)
        .unwrap();
    assert_eq!(spans[1].intensity, SignedF32(-1.0));
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct ExactInt<const SIGNED: bool>(i64);

impl<const SIGNED: bool> crate::traits::Accumulator for ExactInt<SIGNED> {
    type Addition = crate::Unspecified;
    type Difference = crate::Unspecified;
    type Consistency = crate::traits::Exact;
    const DOMAIN: crate::traits::ValueDomain = if SIGNED {
        crate::traits::ValueDomain::Signed
    } else {
        crate::traits::ValueDomain::NonNegative
    };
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

impl<const SIGNED: bool> crate::traits::Proratable for ExactInt<SIGNED> {
    fn prorate(self, portion: u64, total: u64) -> Self {
        if total == 0 {
            return Self(0);
        }
        let numerator = i128::from(self.0) * i128::from(portion);
        let quotient = numerator / i128::from(total);
        Self(i64::try_from(quotient).unwrap())
    }
    fn scale_by(self, _: f64) -> Self {
        unreachable!("detached witness uses only pro-rating")
    }
}

fn exact_image<const SIGNED: bool>() -> Pewei<u64, ExactInt<SIGNED>> {
    Pewei {
        domain_start: 0,
        domain_end: Endpoint::Value(256),
        domain_bits: 8,
        geometry_version: 2,
        root_total: ExactInt::default(),
        v_depth_limit: Some(1),
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: Endpoint::Value(256),
                    baseline: ExactInt(0),
                    total: ExactInt(0),
                    children_total: ExactInt(0),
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
                    intensity: ExactInt(1),
                    depth: 1,
                    v_depth: 1,
                }],
            },
        ],
    }
}

#[test]
fn exact_domains_keep_or_refuse_residuals() {
    assert_eq!(
        exact_image::<false>().try_reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate),
        Err(ReconstructionError::NegativeExact)
    );
    let spans = exact_image::<true>()
        .try_reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate)
        .unwrap();
    assert_eq!(spans[1].intensity, ExactInt(-1));
}

#[test]
#[should_panic(expected = "PEWEI reconstruction refused an invalid or uncertified span")]
fn scalar_convenience_panics_on_uncertified_residual() {
    drop(rounded_image(true).reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate));
}
