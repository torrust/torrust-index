// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Progressive-image conservation and rounded-query witnesses.
//!
//! # Test index
//!
//! | Claim | Test | Expected behaviour |
//! | --- | --- | --- |
//! | Rootless prefix | [`rootless_prefix_reconstructs_root_total`] | a shallow full-image view conserves the root total |
//! | Policy fold | [`undeclared_addition_exact_policy_compares_layer_order`] | the exact policy compares the designated layer fold without an addition law |
//! | Unordered header | [`nonnegative_rootless_nan_header_is_invalid`] | unordered nonnegative assignment refuses while the signed domain retains it |
//! | Unordered record | [`nonnegative_partial_nan_terminal_is_invalid`] | an unordered terminal cannot pass nonnegative image assessment |
//! | Extraction cutoff | [`empty_extraction_cutoff_reconstructs_root_total`] | an empty first layer carries the root total |
//! | Visible orphan | [`orphan_entry_waits_for_parent`] | a visible child is ignored until its parent appears |
//! | Detached validation | [`one_child_total_gap_is_rejected`] | a complete image cannot hide a total gap |
//! | Floating sampling | [`rounded_child_total_never_selects_unit_sibling`] | a unit sibling loses its interval |
//! | Refinement surfaces | [`rounded_refinement_surfaces_differ`] | extracted and scalar views differ |
//! | Explicit assessment | [`scalar_image_assessment_requires_acceptance`] | an exact image certifies and a rounded scalar image retains uncertainty |
//! | Report precedence | [`image_assessment_report_prioritizes_mismatch`] | mismatch dominates uncertainty |
//! | Root record | [`complete_image_requires_root_record`] | a complete nonempty image carries its geometric root |
//! | Intermediate parent | [`complete_image_requires_intermediate_parent`] | a complete grandchild needs its immediate parent |
//! | Layer metadata | [`image_record_depth_matches_its_layer`] | stored V depth names its layer, including partial images |
//! | Child fold | [`exact_transition_child_fold_is_checked`] | an exact transition's child aggregate agrees with its total and baseline |
//! | Partial frontier | [`partial_frontier_cannot_exceed_header`] | a visible frontier cannot exceed its assigned root total |
//! | Rounded loading | [`scalar_loader_accepts_numerical_uncertainty`] | a scalar loader accepts indeterminate compatibility without claiming validity |
//! | Empty declaration | [`complete_empty_image_needs_zero_total`] | exact zero is valid, rounded zero is uncertain, and nonzero is invalid |
//! | Root copy identity | [`root_copy_identity_distinguishes_signed_zero`] | signed zero must match the root record bitwise |
//! | Sparse diagnostic fold | [`unrepresentable_visible_fold_is_indeterminate`] | an unavailable layer-order fold is uncertainty, not a mismatch |
//! | Both-child refusal | [`unrepresented_both_child_addition_refuses_geometry`] | an unavailable required local fold invalidates geometry |
//! | Signed diagnostic fold | [`bounded_signed_visible_fold_is_indeterminate`] | cancelling children can have an unrepresentable layer intermediate |
//! | Empty signed image | [`empty_signed_image_has_no_local_success`] | no C17 success is claimed when no local relation ran |

use crate::pewei::{Layer, Pewei, Terminal, Transition};
use crate::{Endpoint, GvGraph, Rng};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, PartialOrd)]
struct NonAssociative(i64);

impl crate::Accumulator for NonAssociative {
    type Consistency = crate::Exact;
    type Addition = crate::Unspecified;
    type Difference = crate::Unspecified;
    // Signed domain avoids claiming the Standard exact nonnegative laws.
    const DOMAIN: crate::ValueDomain = crate::ValueDomain::Signed;

    fn zero() -> Self {
        Self(0)
    }
    fn add(self, other: Self) -> Self {
        self.checked_add(other).expect("represented test sum")
    }
    fn checked_add(self, other: Self) -> Option<Self> {
        self.0
            .checked_add(other.0)?
            .checked_add(i64::from(self.0 > 5 && other.0 > 5))
            .map(Self)
    }
    fn sub(self, other: Self) -> Self {
        self.checked_sub(other).expect("represented test difference")
    }
    fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }
}

#[test]
fn undeclared_addition_exact_policy_compares_layer_order() {
    let image = Pewei::<u64, NonAssociative> {
        domain_start: 0,
        domain_end: Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        root_total: NonAssociative(13),
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: Endpoint::Value(2),
                    baseline: NonAssociative(3),
                    total: NonAssociative(13),
                    children_total: NonAssociative(10),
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
                        end: Endpoint::Value(1),
                        intensity: NonAssociative(3),
                        depth: 1,
                        v_depth: 1,
                    },
                    Terminal {
                        start: 1,
                        end: Endpoint::Value(2),
                        intensity: NonAssociative(7),
                        depth: 1,
                        v_depth: 1,
                    },
                ],
            },
        ],
    };
    assert_eq!(image.try_visible_energy(), Ok(NonAssociative(14)));
    let crate::ImageValidation::Invalid(error) = image.assess_validity() else {
        panic!("Exact policy must compare the designated layer-order fold");
    };
    assert!(error.to_string().contains("C16"), "the complete-fold check must name C16");
}

#[test]
fn nonnegative_partial_nan_terminal_is_invalid() {
    let mut image = Pewei::<u64, f64> {
        domain_start: 0,
        domain_end: Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        root_total: 10.0,
        v_depth_limit: Some(1),
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: Endpoint::Value(2),
                    baseline: 0.0,
                    total: 10.0,
                    children_total: 10.0,
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![Terminal {
                    start: 0,
                    end: Endpoint::Value(1),
                    intensity: f64::NAN,
                    depth: 1,
                    v_depth: 1,
                }],
            },
        ],
    };
    assert!(
        matches!(image.assess_validity(), crate::ImageValidation::Invalid(_)),
        "unordered terminal must invalidate nonnegative image"
    );
    for acceptance in [
        crate::ValidationAcceptance::RequireValid,
        crate::ValidationAcceptance::AcceptValidOrIndeterminate,
    ] {
        assert!(matches!(
            image.try_reconstruct(1, acceptance),
            Err(crate::pewei::ReconstructionError::InvalidGeometry(_))
        ));
    }
    image.layers[1].terminals[0].intensity = 1.0;
    image.layers[0].transitions[0].baseline = f64::NAN;
    assert!(matches!(image.assess_validity(), crate::ImageValidation::Invalid(_)));
    image.layers[0].transitions[0].baseline = 0.0;
    image.layers[0].transitions[0].children_total = f64::NAN;
    assert!(matches!(image.assess_validity(), crate::ImageValidation::Invalid(_)));
}

#[test]
fn nonnegative_rootless_nan_header_is_invalid() {
    let image = Pewei::<u64, f64> {
        domain_start: 0,
        domain_end: Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        root_total: f64::NAN,
        v_depth_limit: Some(0),
        layers: vec![],
    };
    assert!(
        matches!(image.assess_validity(), crate::ImageValidation::Invalid(_)),
        "unordered nonnegative header must be invalid"
    );
    for acceptance in [
        crate::ValidationAcceptance::RequireValid,
        crate::ValidationAcceptance::AcceptValidOrIndeterminate,
    ] {
        assert!(matches!(
            image.try_reconstruct(0, acceptance),
            Err(crate::pewei::ReconstructionError::InvalidGeometry(_))
        ));
    }
    let signed = Pewei::<u64, crate::SignedF64> {
        domain_start: 0,
        domain_end: Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        root_total: crate::SignedF64(f64::NAN),
        v_depth_limit: Some(0),
        layers: vec![],
    };
    assert!(
        matches!(signed.assess_validity(), crate::ImageValidation::Valid(_)),
        "signed header retains its domain policy"
    );
}

#[test]
fn unrepresentable_visible_fold_is_indeterminate() {
    use super::traits::SparseExact as S;

    let image = Pewei::<u64, S> {
        domain_start: 0,
        domain_end: Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        root_total: S(7),
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: Endpoint::Value(2),
                    baseline: S(4),
                    total: S(7),
                    children_total: S(3),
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
                        end: Endpoint::Value(1),
                        intensity: S(2),
                        depth: 1,
                        v_depth: 1,
                    },
                    Terminal {
                        start: 1,
                        end: Endpoint::Value(2),
                        intensity: S(1),
                        depth: 1,
                        v_depth: 1,
                    },
                ],
            },
        ],
    };
    assert!(matches!(
        image.try_visible_energy(),
        Err(crate::pewei::ReconstructionError::UnrepresentableAddition)
    ));
    let crate::ImageValidation::Indeterminate(report) = image.assess_validity() else {
        panic!("an unavailable diagnostic fold is indeterminate");
    };
    assert!(
        report
            .assessments
            .iter()
            .any(|finding| finding.site == "C16" && matches!(finding.outcome, crate::ConsistencyOutcome::Indeterminate(_)))
    );
}

impl crate::Proratable for super::traits::SparseExact {
    fn prorate(self, portion: u64, total: u64) -> Self {
        Self(<u8 as crate::Proratable>::prorate(self.0, portion, total))
    }

    fn scale_by(self, ratio: f64) -> Self {
        Self(<u8 as crate::Proratable>::scale_by(self.0, ratio))
    }
}

#[test]
fn unrepresented_both_child_addition_refuses_geometry() {
    use super::traits::SparseExact as S;

    let image = Pewei::<u64, S> {
        domain_start: 0,
        domain_end: Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        root_total: S(7),
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: Endpoint::Value(2),
                    baseline: S(3),
                    total: S(7),
                    children_total: S(3),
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
                        end: Endpoint::Value(1),
                        intensity: S(1),
                        depth: 1,
                        v_depth: 1,
                    },
                    Terminal {
                        start: 1,
                        end: Endpoint::Value(2),
                        intensity: S(2),
                        depth: 1,
                        v_depth: 1,
                    },
                ],
            },
        ],
    };
    assert!(
        matches!(image.assess_validity(), crate::ImageValidation::Invalid(_)),
        "required local fold must refuse as invalid geometry"
    );
    for acceptance in [
        crate::ValidationAcceptance::RequireValid,
        crate::ValidationAcceptance::AcceptValidOrIndeterminate,
    ] {
        assert!(matches!(
            image.try_reconstruct(0, acceptance),
            Err(crate::pewei::ReconstructionError::InvalidGeometry(_))
        ));
    }
    #[cfg(feature = "serde")]
    {
        let encoded = serde_json::to_string(&image).expect("test image serializes");
        assert!(
            serde_json::from_str::<Pewei<u64, S>>(&encoded).is_err(),
            "loading refuses invalid geometry"
        );
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, PartialOrd)]
struct BoundedSigned(i8);

impl crate::Accumulator for BoundedSigned {
    type Consistency = crate::Exact;
    type Addition = crate::traits::ExactCancellativeAddition;
    type Difference = crate::traits::ExactRepresentedDifference;
    const DOMAIN: crate::traits::ValueDomain = crate::traits::ValueDomain::Signed;

    fn zero() -> Self {
        Self(0)
    }
    fn add(self, other: Self) -> Self {
        self.checked_add(other).expect("represented sum")
    }
    fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).filter(|value| (-8..=8).contains(value)).map(Self)
    }
    fn sub(self, other: Self) -> Self {
        self.checked_sub(other).expect("represented difference")
    }
    fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).filter(|value| (-8..=8).contains(value)).map(Self)
    }
}

#[test]
fn empty_signed_image_has_no_local_success() {
    let image = Pewei::<u64, BoundedSigned> {
        domain_start: 0,
        domain_end: Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        root_total: BoundedSigned(0),
        v_depth_limit: Some(0),
        layers: vec![],
    };
    let crate::ImageValidation::Valid(report) = image.assess_validity() else {
        panic!("empty signed partial image has no disproved relation");
    };
    assert!(!report.assessments.iter().any(|finding| finding.site == "C17"));
}

#[test]
fn bounded_signed_visible_fold_is_indeterminate() {
    let image = Pewei::<u64, BoundedSigned> {
        domain_start: 0,
        domain_end: Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        root_total: BoundedSigned(8),
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: Endpoint::Value(2),
                    baseline: BoundedSigned(8),
                    total: BoundedSigned(8),
                    children_total: BoundedSigned(0),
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
                        end: Endpoint::Value(1),
                        intensity: BoundedSigned(1),
                        depth: 1,
                        v_depth: 1,
                    },
                    Terminal {
                        start: 1,
                        end: Endpoint::Value(2),
                        intensity: BoundedSigned(-1),
                        depth: 1,
                        v_depth: 1,
                    },
                ],
            },
        ],
    };
    assert!(matches!(
        image.try_visible_energy(),
        Err(crate::pewei::ReconstructionError::UnrepresentableAddition)
    ));
    let crate::ImageValidation::Indeterminate(report) = image.assess_validity() else {
        panic!("a cancelled signed fold still has an unavailable diagnostic intermediate");
    };
    assert!(
        report
            .assessments
            .iter()
            .any(|finding| finding.site == "C16" && matches!(finding.outcome, crate::ConsistencyOutcome::Indeterminate(_)))
    );
    let mut changed = image;
    changed.layers[0].transitions[0].children_total = BoundedSigned(5);
    assert!(
        matches!(changed.assess_validity(), crate::ImageValidation::Invalid(_)),
        "signed exact child fold must independently disprove an incorrect children_total"
    );
}

#[test]
fn scalar_image_assessment_requires_acceptance() {
    let exact = hidden_root_image(2);
    assert!(matches!(exact.assess_validity(), crate::ImageValidation::Valid(_)));
    assert!(exact.assess_validity().require_valid().is_ok());

    let mut invalid = exact;
    invalid.root_total = 104;
    assert!(matches!(invalid.assess_validity(), crate::ImageValidation::Invalid(_)));
    assert!(invalid.assess_validity().accept_valid_or_indeterminate().is_err());

    let rounded = Pewei::<u64, f64> {
        domain_start: 0,
        domain_end: Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        root_total: 1.0,
        v_depth_limit: None,
        layers: vec![Layer {
            transitions: vec![],
            terminals: vec![Terminal {
                start: 0,
                end: Endpoint::Value(2),
                intensity: 1.0,
                depth: 0,
                v_depth: 0,
            }],
        }],
    };
    assert!(matches!(rounded.assess_validity(), crate::ImageValidation::Indeterminate(_)));
    assert!(matches!(
        rounded.assess_validity().require_valid(),
        Err(crate::ImageValidationError::Indeterminate(_))
    ));
    let report = rounded.assess_validity().accept_valid_or_indeterminate().unwrap();
    assert_eq!(report.status(), crate::ValidationStatus::Indeterminate);

    let unresolved = Pewei::<u64, f64> {
        domain_start: 0,
        domain_end: Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        root_total: 10.0,
        v_depth_limit: None,
        layers: vec![Layer {
            transitions: vec![Transition {
                start: 0,
                end: Endpoint::Value(2),
                baseline: 2.0,
                total: 10.0,
                children_total: 8.0,
                depth: 0,
                v_depth: 0,
            }],
            terminals: vec![Terminal {
                start: 0,
                end: Endpoint::Value(1),
                intensity: 3.0,
                depth: 1,
                v_depth: 0,
            }],
        }],
    };
    assert!(matches!(
        unresolved.assess_validity(),
        crate::ImageValidation::Indeterminate(_)
    ));
    let mut partial = unresolved;
    partial.v_depth_limit = Some(0);
    assert!(matches!(partial.assess_validity(), crate::ImageValidation::Valid(_)));
}

#[cfg(feature = "serde")]
#[test]
fn scalar_loader_accepts_numerical_uncertainty() {
    let image = Pewei::<u64, f64> {
        domain_start: 0,
        domain_end: Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        root_total: 1.0,
        v_depth_limit: None,
        layers: vec![Layer {
            transitions: vec![],
            terminals: vec![Terminal {
                start: 0,
                end: Endpoint::Value(2),
                intensity: 1.0,
                depth: 0,
                v_depth: 0,
            }],
        }],
    };
    let encoded = serde_json::to_string(&image).expect("serialize scalar image");
    let loaded: Pewei<u64, f64> = serde_json::from_str(&encoded).expect("load uncertain scalar image");
    assert!(matches!(loaded.assess_validity(), crate::ImageValidation::Indeterminate(_)));
    assert!(matches!(
        loaded.assess_validity().require_valid(),
        Err(crate::ImageValidationError::Indeterminate(_))
    ));
}

#[test]
fn complete_empty_image_needs_zero_total() {
    let mut image = Pewei::<u64, u64> {
        domain_start: 0,
        domain_end: Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        root_total: 0,
        v_depth_limit: None,
        layers: vec![],
    };
    assert!(matches!(image.assess_validity(), crate::ImageValidation::Valid(_)));
    image.root_total = 1;
    assert!(matches!(image.assess_validity(), crate::ImageValidation::Invalid(_)));
    image.v_depth_limit = Some(0);
    assert!(matches!(image.assess_validity(), crate::ImageValidation::Valid(_)));

    let mut rounded = Pewei::<u64, f64> {
        domain_start: 0,
        domain_end: Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        root_total: 0.0,
        v_depth_limit: None,
        layers: vec![],
    };
    assert!(matches!(rounded.assess_validity(), crate::ImageValidation::Indeterminate(_)));
    rounded.root_total = 1.0;
    assert!(matches!(rounded.assess_validity(), crate::ImageValidation::Invalid(_)));
}

#[test]
fn root_copy_identity_distinguishes_signed_zero() {
    let mut image = Pewei::<u64, f64> {
        domain_start: 0,
        domain_end: Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        root_total: -0.0,
        v_depth_limit: None,
        layers: vec![Layer {
            transitions: vec![],
            terminals: vec![Terminal {
                start: 0,
                end: Endpoint::Value(2),
                intensity: 0.0,
                depth: 0,
                v_depth: 0,
            }],
        }],
    };
    assert!(matches!(image.assess_validity(), crate::ImageValidation::Invalid(_)));
    image.root_total = 0.0;
    assert!(matches!(image.assess_validity(), crate::ImageValidation::Indeterminate(_)));
    image.root_total = f64::NAN;
    assert!(matches!(image.assess_validity(), crate::ImageValidation::Invalid(_)));
}

#[test]
fn image_assessment_report_prioritizes_mismatch() {
    use crate::{ConsistencyFinding, ConsistencyOutcome, InvariantReport, ValidationStatus};

    let mut report = InvariantReport::default();
    assert_eq!(report.status(), ValidationStatus::Valid);
    report.assessments.push(ConsistencyFinding {
        site: "C16",
        context: "unavailable fold".to_string(),
        outcome: ConsistencyOutcome::Indeterminate("unrepresentable".to_string()),
    });
    assert_eq!(report.status(), ValidationStatus::Indeterminate);
    report.assessments.push(ConsistencyFinding {
        site: "C17",
        context: "known mismatch".to_string(),
        outcome: ConsistencyOutcome::Mismatch,
    });
    assert_eq!(report.status(), ValidationStatus::Invalid);
}

#[test]
fn complete_image_requires_root_record() {
    let mut image = hidden_root_image(2);
    image.layers[1].transitions.clear();
    image.root_total = 102;
    assert!(matches!(image.assess_validity(), crate::ImageValidation::Invalid(error)
        if error.to_string() == "complete image has no root record"));

    image.v_depth_limit = Some(2);
    assert!(matches!(image.assess_validity(), crate::ImageValidation::Valid(_)));
}

#[test]
fn complete_image_requires_intermediate_parent() {
    let mut missing_parent = Pewei::<u64, u64> {
        domain_start: 0,
        domain_end: Endpoint::Value(4),
        domain_bits: 2,
        geometry_version: 2,
        root_total: 10,
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: Endpoint::Value(4),
                    baseline: 0,
                    total: 10,
                    children_total: 10,
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![Terminal {
                    start: 0,
                    end: Endpoint::Value(1),
                    intensity: 10,
                    depth: 2,
                    v_depth: 1,
                }],
            },
        ],
    };
    assert!(matches!(missing_parent.assess_validity(), crate::ImageValidation::Invalid(_)));
    missing_parent.v_depth_limit = Some(1);
    assert!(matches!(missing_parent.assess_validity(), crate::ImageValidation::Valid(_)));
    missing_parent.layers[1].terminals[0].intensity = 11;
    assert!(matches!(missing_parent.assess_validity(), crate::ImageValidation::Invalid(_)));
}

#[test]
fn image_record_depth_matches_its_layer() {
    let mut image = hidden_root_image(2);
    image.layers[0].terminals[0].v_depth = 1;
    assert!(matches!(image.assess_validity(), crate::ImageValidation::Invalid(_)));
    image.v_depth_limit = Some(2);
    assert!(matches!(image.assess_validity(), crate::ImageValidation::Invalid(_)));

    image.layers[0].terminals[0].v_depth = 0;
    image.v_depth_limit = Some(0);
    assert!(matches!(image.assess_validity(), crate::ImageValidation::Invalid(_)));
}

#[test]
fn exact_transition_child_fold_is_checked() {
    let mut image = hidden_root_image(2);
    image.layers[1].transitions[0].children_total = 99;
    assert!(matches!(image.assess_validity(), crate::ImageValidation::Invalid(_)));
}

#[test]
fn partial_frontier_cannot_exceed_header() {
    let mut image = hidden_root_image(2);
    image.layers.truncate(1);
    image.v_depth_limit = Some(0);
    image.root_total = 50;
    assert!(matches!(image.assess_validity(), crate::ImageValidation::Invalid(_)));
}

fn hidden_root_image(right: u64) -> Pewei<u64, u64> {
    Pewei {
        domain_start: 0,
        domain_end: Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        root_total: 101 + right,
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![],
                terminals: vec![Terminal {
                    start: 0,
                    end: Endpoint::Value(1),
                    intensity: 100,
                    depth: 1,
                    v_depth: 0,
                }],
            },
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: Endpoint::Value(2),
                    baseline: 1,
                    total: 101 + right,
                    children_total: 100 + right,
                    depth: 0,
                    v_depth: 1,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![Terminal {
                    start: 1,
                    end: Endpoint::Value(2),
                    intensity: right,
                    depth: 1,
                    v_depth: 2,
                }],
            },
        ],
    }
}

#[test]
fn rootless_prefix_reconstructs_root_total() {
    for (right, expected_total) in [(1, 102), (2, 103)] {
        let image = hidden_root_image(right);
        let _report = image
            .assess_validity()
            .accept_valid_or_indeterminate()
            .expect("full image has coherent geometry and totals");
        assert_eq!(image.root_total, expected_total);
        assert_eq!(image.try_visible_energy(), Ok(expected_total));
        let spans = image
            .try_reconstruct(0, crate::ValidationAcceptance::AcceptValidOrIndeterminate)
            .expect("shallow reconstruction succeeds");
        assert_eq!(spans.len(), 1);
        assert_eq!(
            (spans[0].start, spans[0].end, spans[0].intensity),
            (0, Endpoint::Value(2), expected_total)
        );
        for cutoff in [1, 2] {
            let spans = image
                .try_reconstruct(cutoff, crate::ValidationAcceptance::AcceptValidOrIndeterminate)
                .expect("visible root reconstructs");
            assert_eq!(spans.iter().map(|span| span.intensity).sum::<u64>(), expected_total);
            assert_eq!((spans[0].intensity, spans[1].intensity), (100, right + 1));
        }
    }
}

#[test]
fn empty_extraction_cutoff_reconstructs_root_total() {
    for (right, expected_total) in [(1, 102), (2, 103)] {
        let mut graph: GvGraph<u64, f64, 1> = super::checked_fixture(0.5, 1, None);
        graph.observe(0, 1.0);
        graph.observe(0, 100.0);
        graph.observe(1, f64::from(right));
        assert_eq!(graph.total_sum(), f64::from(expected_total));
        let image = graph.extract_to(0);
        // The live V root has no entry: the first extracted layer is empty.
        assert_eq!(image.layers.len(), 0);
        assert_eq!(image.root_total, f64::from(expected_total));
        assert_eq!(image.try_visible_energy(), Ok(0.0));
        let spans = image
            .try_reconstruct(0, crate::ValidationAcceptance::AcceptValidOrIndeterminate)
            .expect("cut image reconstructs");
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].intensity, f64::from(expected_total));
    }
}

#[test]
fn orphan_entry_waits_for_parent() {
    let image = hidden_root_image(2);
    assert_eq!(image.try_visible_energy(), Ok(103));
    let shallow = image
        .try_reconstruct(0, crate::ValidationAcceptance::AcceptValidOrIndeterminate)
        .expect("orphan is accepted");
    assert_eq!(shallow[0].intensity, 103);
    let with_parent = image
        .try_reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate)
        .expect("parent makes left entry usable");
    assert_eq!((with_parent[0].intensity, with_parent[1].intensity), (100, 3));

    let mut prefix = image;
    prefix.layers.truncate(1);
    prefix.v_depth_limit = Some(0);
    assert_eq!(prefix.try_visible_energy(), Ok(100));
    assert_eq!(
        prefix
            .try_reconstruct(0, crate::ValidationAcceptance::AcceptValidOrIndeterminate)
            .unwrap()[0]
            .intensity,
        103
    );
}

#[test]
fn one_child_total_gap_is_rejected() {
    let image = Pewei::<u64, u64> {
        domain_start: 0,
        domain_end: Endpoint::Value(2),
        domain_bits: 1,
        geometry_version: 2,
        root_total: 10,
        v_depth_limit: None,
        layers: vec![
            Layer {
                transitions: vec![Transition {
                    start: 0,
                    end: Endpoint::Value(2),
                    baseline: 2,
                    total: 10,
                    children_total: 8,
                    depth: 0,
                    v_depth: 0,
                }],
                terminals: vec![],
            },
            Layer {
                transitions: vec![],
                terminals: vec![Terminal {
                    start: 0,
                    end: Endpoint::Value(1),
                    intensity: 3,
                    depth: 1,
                    v_depth: 1,
                }],
            },
        ],
    };
    assert!(
        image.assess_validity().accept_valid_or_indeterminate().is_err(),
        "complete image accepted an unexplained total gap"
    );
    let mut partial = image.clone();
    partial.v_depth_limit = Some(1);
    let _report = partial
        .assess_validity()
        .accept_valid_or_indeterminate()
        .expect("partial image may retain a hidden remainder");
    let spans = partial
        .try_reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate)
        .expect("partial image reconstructs");
    assert_eq!((spans[0].intensity, spans[1].intensity), (4, 6));

    let mut complete = image;
    complete.root_total = 5;
    complete.layers[0].transitions[0].total = 5;
    complete.layers[0].transitions[0].children_total = 3;
    let _report = complete
        .assess_validity()
        .accept_valid_or_indeterminate()
        .expect("complete exact image conserves its visible total");
    assert_eq!(
        complete
            .try_reconstruct(0, crate::ValidationAcceptance::AcceptValidOrIndeterminate)
            .unwrap()[0]
            .intensity,
        5
    );
    let spans = complete
        .try_reconstruct(1, crate::ValidationAcceptance::AcceptValidOrIndeterminate)
        .unwrap();
    assert_eq!((spans[0].intensity, spans[1].intensity), (4, 1));
}

struct HighDraw;

impl Rng for HighDraw {
    fn next_f64(&mut self) -> f64 {
        f64::from_bits(1.0f64.to_bits() - 1)
    }
}

#[test]
fn rounded_child_total_never_selects_unit_sibling() {
    let mut graph: GvGraph<u64, f64, 1> = super::checked_fixture(1.0, 1, None);
    graph.observe(0, 2f64.powi(53));
    graph.observe(1, 1.0);
    let image = graph.extract();
    assert!(
        image
            .layers
            .iter()
            .flat_map(|layer| &layer.terminals)
            .any(|entry| entry.start == 1)
    );
    for _ in 0..16 {
        let cell = graph.sample(&mut HighDraw).expect("positive intensity");
        assert_eq!(cell.start, 0);
    }
}

#[test]
fn rounded_refinement_surfaces_differ() {
    let mut graph: GvGraph<u64, f64, 1> = super::checked_fixture(1.0, 1, None);
    graph.observe(0, 2f64.powi(53));
    graph.observe(0, 1.0);
    let image = graph.extract();
    let root = image
        .layers
        .iter()
        .flat_map(|layer| &layer.transitions)
        .find(|entry| entry.depth == 0)
        .unwrap();
    assert_eq!(root.baseline, 2f64.powi(53));
    assert_eq!(root.children_total, 1.0);
    assert_eq!(image.root_total, 2f64.powi(53));
    let (_, scalar) = graph.layers().find(|(_, node)| node.depth == 0).unwrap();
    assert_eq!(scalar.residual_refinement(), 0.0);
}
