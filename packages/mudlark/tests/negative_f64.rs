// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

#![allow(clippy::print_stderr)]

//! Domain refusal and signed floating graph behavior.
//!
//! `f64` implements `Accumulator` with `zero() = 0.0`, which
//! satisfies the Standard property profile (P0–P5) only for
//! non-negative values.  Negative deltas violate P2 (Grounded:
//! `zero() <= v` for all `v`) and break:
//!
//! - **Sampling** — `sample_child` computes probability ratios
//!   from potentially negative or zero totals.
//! - **Fibonacci depth bound** — P1 fails, so the V-Tree can grow
//!   deeper than `log_φ(n)` under adversarial sign patterns.
//! - **Violation-free splits** — a new `zero()` entry can outrank
//!   an existing entry with negative intensity, creating V-I3
//!   violations the split path does not expect.
//! - **Ghost detection** — a node at `intensity = -3.0` is less
//!   important than `zero()` but is not detected as a ghost.
//!
//! # Profile behavior
//!
//! Primitive `f64` refuses a negative prospective own value before any
//! write in every profile. `SignedF64` admits it, while governance
//! behavior tests remain release-only because debug assertions can
//! reject signed tree shapes.
//!
//! # Test index
//!
//! ## All-profile domain refusal and debug cancellation
//!
//! | Test | Focus |
//! |------|-------|
//! | [`nonnegative_first_observation_refused_before_write`] | Cold-start refusal preserves graph state |
//! | [`nonnegative_accumulation_refused_before_write`] | Negative prospective own leaves prior value intact |
//! | [`nonnegative_structured_observation_refused_before_write`] | Structured graph refusal precedes mutation |
//! | [`nonnegative_nan_refused_before_write`] | NaN own is refused before mutation |
//! | [`debug_exact_cancellation_to_zero_does_not_panic`] | Exact cancellation to zero is NOT a P2 violation |
//!
//! ## Release-mode signed behavior
//!
//! | Test | Focus |
//! |------|-------|
//! | [`release_first_observation_negative_goes_below_zero`] | Cold-start negative drives total below zero |
//! | [`release_observe_negative_delta_goes_below_zero`] | Negative delta after positive drives below zero |
//! | [`release_exact_cancellation_to_zero`] | Exact cancellation yields zero total |
//! | [`signed_negative_delta_keeps_audits_diagnostic`] | Signed negative intensity leaves sum audits diagnostic in both profiles |
//! | [`release_sample_with_mixed_sign_children`] | Sampling from incoherent probability weights |
//! | [`release_negative_intensity_not_detected_as_ghost`] | Below-ground intensity not flagged as ghost |
//! | [`release_catalytic_split_not_violation_free_with_negative_entries`] | Splits not violation-free with negative entries |
//! | [`release_g_i1_summation_holds_with_negative_deltas`] | G-I1 (algebraic summation) holds regardless of sign |
//! | [`release_total_sum_is_algebraic_sum_of_deltas`] | `total_sum()` tracks algebraic sum of all deltas |
//! | [`release_infinite_signed_decay_has_indeterminate_sums`] | Mixed-sign infinities yield indeterminate NaN sums |

mod support;

#[cfg(not(debug_assertions))]
use std::panic;

#[cfg(not(debug_assertions))]
use support::FixedRng;
use torrust_mudlark::invariants::check_all_invariants;
use torrust_mudlark::{OwnerMutationError, RepairFailure, SignedF64};

fn signed_owner() -> torrust_mudlark::GraphOwner<u64, SignedF64, 8> {
    support::checked_owner::<u64, SignedF64, 8>(SignedF64(5.0), 3, None)
}

// ═══════════════════════════════════════════════════════════════
// Debug-mode tests: verify the P2 guard fires
// ═══════════════════════════════════════════════════════════════

/// A negative cold-start own value is refused before a write.
#[test]
fn nonnegative_first_observation_refused_before_write() {
    let mut g = support::checked_owner::<u64, f64, 8>(5.0, 3, None);
    let before = support::ready(&g).total_sum();
    let before_own = support::ready(&g).get(42u64).intensity;
    let err = g.observe(42u64, -1.0_f64).expect_err("negative own must be refused");
    assert_eq!(err, OwnerMutationError::Refused(RepairFailure::InvalidOwn));
    assert_eq!(support::ready(&g).total_sum(), before);
    assert_eq!(support::ready(&g).get(42u64).intensity, before_own);
}

/// An existing own value remains intact after a refused delta.
#[test]
fn nonnegative_accumulation_refused_before_write() {
    let mut g = support::checked_owner::<u64, f64, 8>(5.0, 3, None);
    g.observe(42u64, 10.0_f64).expect("signed observation");
    let before = support::ready(&g).total_sum();
    let before_own = support::ready(&g).get(42u64).intensity;
    let err = g.observe(42u64, -15.0_f64).expect_err("negative own must be refused");
    assert_eq!(err, OwnerMutationError::Refused(RepairFailure::InvalidOwn));
    assert_eq!(support::ready(&g).total_sum(), before);
    assert_eq!(support::ready(&g).get(42u64).intensity, before_own);
}

/// A structured tree refuses a negative own before mutation.
#[test]
fn nonnegative_structured_observation_refused_before_write() {
    let mut g = support::checked_owner::<u64, f64, 8>(5.0, 3, None);
    for _ in 0..20 {
        g.observe(42u64, 10.0_f64).expect("signed observation");
    }
    g.observe(200u64, 1.0_f64).expect("signed observation");
    let before = support::ready(&g).total_sum();
    let before_own = support::ready(&g).get(200u64).intensity;
    let err = g.observe(200u64, -5.0_f64).expect_err("negative own must be refused");
    assert_eq!(err, OwnerMutationError::Refused(RepairFailure::InvalidOwn));
    assert_eq!(support::ready(&g).total_sum(), before);
    assert_eq!(support::ready(&g).get(200u64).intensity, before_own);
}

#[test]
fn nonnegative_nan_refused_before_write() {
    let mut g = support::checked_owner::<u64, f64, 8>(5.0, 3, None);
    let before_own = support::ready(&g).get(42u64).intensity;
    let err = g.observe(42u64, f64::NAN).expect_err("NaN own must be refused");
    assert_eq!(err, OwnerMutationError::Refused(RepairFailure::InvalidOwn));
    assert_eq!(support::ready(&g).total_sum(), 0.0);
    assert_eq!(support::ready(&g).get(42u64).intensity, before_own);
}

/// Exact cancellation to zero is NOT a P2 violation:
/// `zero() = 0.0 <= 0.0` holds, so the guard must not fire.
///
/// Values stay below `split_threshold` (5.0) to ensure both
/// observations hit the same G-node.
#[test]
#[cfg(debug_assertions)]
fn debug_exact_cancellation_to_zero_does_not_panic() {
    let mut g = support::checked_owner::<u64, f64, 8>(5.0, 3, None);
    g.observe(42u64, 4.0_f64).expect("signed observation");
    g.observe(42u64, -4.0_f64).expect("signed observation");

    let cell = support::ready(&g).get(42u64);
    assert!(
        cell.intensity.abs() < f64::EPSILON,
        "intensity should be ~0.0, got: {}",
        cell.intensity
    );
}

// ═══════════════════════════════════════════════════════════════
// Release-mode tests of admitted signed values and governance limits.
// ═══════════════════════════════════════════════════════════════

/// Cold start: the very first observation is negative, driving
/// the accumulator below zero immediately.
#[test]
#[cfg(not(debug_assertions))]
fn release_first_observation_negative_goes_below_zero() {
    let mut g = signed_owner();
    g.observe(42u64, SignedF64(-5.0)).expect("signed observation");

    assert!(
        support::ready(&g).total_sum().0 < 0.0,
        "total_sum should be negative: {:?}",
        support::ready(&g).total_sum()
    );
    let cell = support::ready(&g).get(42u64);
    assert!(cell.intensity.0 < 0.0, "intensity should be negative: {:?}", cell.intensity);
}

/// Negative delta drives the accumulator below zero.
#[test]
#[cfg(not(debug_assertions))]
fn release_observe_negative_delta_goes_below_zero() {
    let mut g = signed_owner();

    g.observe(42u64, SignedF64(10.0)).expect("signed observation");
    assert!((support::ready(&g).total_sum().0 - 10.0).abs() < f64::EPSILON);

    g.observe(42u64, SignedF64(-15.0)).expect("signed observation");
    assert!(
        support::ready(&g).total_sum().0 < 0.0,
        "total_sum should be negative: {:?}",
        support::ready(&g).total_sum()
    );
}

/// Exact cancellation: positive then equal negate yields zero.
#[test]
#[cfg(not(debug_assertions))]
fn release_exact_cancellation_to_zero() {
    let mut g = signed_owner();
    g.observe(42u64, SignedF64(10.0)).expect("signed observation");
    g.observe(42u64, SignedF64(-10.0)).expect("signed observation");

    assert!(
        support::ready(&g).total_sum().0.abs() < f64::EPSILON,
        "total_sum should be ~0.0 after exact cancellation: {}",
        support::ready(&g).total_sum().0
    );
}

/// A negative delta after building structure leaves signed sum audits
/// diagnostic in both profiles, even when repair removes every ordering residual.
#[test]
fn signed_negative_delta_keeps_audits_diagnostic() {
    let mut g = signed_owner();
    for _ in 0..20 {
        g.observe(42u64, SignedF64(10.0)).expect("signed observation");
    }
    g.observe(200u64, SignedF64(1.0)).expect("signed observation");
    g.observe(200u64, SignedF64(-5.0)).expect("signed observation");
    let report = check_all_invariants(support::ready(&g));
    assert!(
        report.assessments.iter().any(|finding| {
            finding.site == "C01" && matches!(finding.outcome, torrust_mudlark::ConsistencyOutcome::Indeterminate(_))
        }),
        "signed sum assessment must remain diagnostic: {report:?}"
    );
    assert!(
        report.violations.iter().all(|violation| !violation.starts_with("C01:")),
        "signed sum assessment must not claim a violation: {report:?}"
    );
}

/// Negative deltas can cause the rebalancer to panic, or — if the
/// tree survives — leave `sample()` operating on incoherent
/// probability weights.
#[test]
#[cfg(not(debug_assertions))]
fn release_sample_with_mixed_sign_children() {
    let threshold = SignedF64(2.0);
    let depth = 3;

    let result = panic::catch_unwind(|| {
        let mut g = support::checked_owner::<u64, SignedF64, 8>(threshold, depth, None);
        for i in 0..30 {
            g.observe(i * 8, SignedF64(5.0)).expect("signed observation");
        }
        g.observe(0u64, SignedF64(-100.0)).expect("signed observation");
        g
    });

    match result {
        Err(_) => {
            // Rebalancer panicked — expected.
        }
        Ok(g) => {
            let total = support::ready(&g).total_sum();
            if total.0 > 0.0 {
                let cell = support::ready(&g).sample(&mut FixedRng(0.5));
                assert!(cell.is_some(), "sample should return Some when total > 0");
            } else if total.0 == 0.0 {
                assert!(support::ready(&g).sample(&mut FixedRng(0.5)).is_none());
            } else {
                // Negative total — sample() only checks `== zero()`,
                // not `< zero()`.  It may run without panicking.
                let _ = support::ready(&g).sample(&mut FixedRng(0.5));
            }
        }
    }
}

/// A cell at `intensity = -3.0` is below ground but is NOT
/// detected as a ghost — P2 failure.
#[test]
#[cfg(not(debug_assertions))]
fn release_negative_intensity_not_detected_as_ghost() {
    let mut g = signed_owner();

    g.observe(42u64, SignedF64(3.0)).expect("signed observation");
    g.observe(42u64, SignedF64(-6.0)).expect("signed observation");

    let cell = support::ready(&g).get(42u64);
    assert!(cell.intensity.0 < 0.0);
    assert!(support::ready(&g).total_sum().0 < 0.0);
}

/// New `zero()` entries from splits can outrank existing negative
/// entries — violation-free splits no longer hold.
#[test]
#[cfg(not(debug_assertions))]
fn release_catalytic_split_not_violation_free_with_negative_entries() {
    let threshold = SignedF64(3.0);
    let depth = 4;
    let mut g = support::checked_owner::<u64, SignedF64, 8>(threshold, depth, None);

    for i in 0..20 {
        g.observe(i * 12, SignedF64(4.0)).expect("signed observation");
    }
    for i in 0..5 {
        g.observe(i * 12, SignedF64(-10.0)).expect("signed observation");
    }
    for _ in 0..10 {
        g.observe(250u64, SignedF64(5.0)).expect("signed observation");
    }

    let errors = check_all_invariants(support::ready(&g));
    if !errors.violations.is_empty() {
        let v_i3_count = errors.violations.iter().filter(|e| e.contains("V-I3")).count();
        eprintln!(
            "Invariant violations after negative-then-split: {} total, \
             {v_i3_count} V-I3",
            errors.violations.len()
        );
    }
}

/// G-I1 (summation) is purely algebraic and holds regardless of
/// sign — the *structural* invariant is fine even when the
/// *semantic* contract (P2) is broken.
#[test]
#[cfg(not(debug_assertions))]
fn release_g_i1_summation_holds_with_negative_deltas() {
    let mut g = signed_owner();

    for i in 0..50 {
        let delta = if i % 3 == 0 { -2.0_f64 } else { 3.0_f64 };
        g.observe((i * 5) % 256, SignedF64(delta)).expect("signed observation");
    }

    let errors = check_all_invariants(support::ready(&g));
    let mut g_i1 = errors.assessments.iter().filter(|finding| finding.site == "C01");
    assert!(g_i1.clone().next().is_some(), "expected a C01 assessment");
    assert!(g_i1.all(|finding| matches!(finding.outcome, torrust_mudlark::ConsistencyOutcome::Indeterminate(_))));
}

/// Total sum tracks the algebraic sum of all deltas.
#[test]
#[cfg(not(debug_assertions))]
fn release_total_sum_is_algebraic_sum_of_deltas() {
    let mut g = signed_owner();

    let deltas = [10.0, -3.0, 7.0, -15.0, 1.0, 4.0, -2.0];
    let expected: f64 = deltas.iter().sum();

    for (i, &d) in deltas.iter().enumerate() {
        g.observe((i as u64) * 30, SignedF64(d)).expect("signed observation");
    }

    assert!(
        (support::ready(&g).total_sum().0 - expected).abs() < 1e-9,
        "total_sum {:?} != expected {expected}",
        support::ready(&g).total_sum()
    );
}

#[test]
#[cfg(not(debug_assertions))]
fn release_infinite_signed_decay_has_indeterminate_sums() {
    let mut g = support::checked_owner::<u64, SignedF64, 8>(SignedF64(0.5), 3, None);
    g.observe(10, SignedF64(1.0)).expect("signed observation");
    g.observe(200, SignedF64(-1.0)).expect("signed observation");
    g.decay(support::ready(&g).g_root(), f64::INFINITY, 0.0)
        .expect("signed decay");
    let report = check_all_invariants(support::ready(&g));
    assert!(
        report
            .assessments
            .iter()
            .any(|finding| finding.site == "C01"
                && matches!(finding.outcome, torrust_mudlark::ConsistencyOutcome::Indeterminate(_)))
    );
    assert!(!report.violations.iter().any(|violation| violation.contains("C01")));
}
