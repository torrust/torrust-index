// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Defensive public failure paths for query-local overlap arithmetic.
//!
//! These providers deliberately refuse representable operations to test the
//! library's declared failure boundary; they do not claim the sufficient
//! carrier contract.
//!
//! | Test | Refusal |
//! |------|---------|
//! | [`overlap_embedding_refusal_is_declared`] | embedding |
//! | [`plateau_overlap_addition_refusal_is_declared`] | plateau addition |
//! | [`cross_overlap_subtraction_refusal_is_declared`] | cross subtraction |
//! | [`rounded_overlap_embedding_refusal_is_declared`] | rounded embedding |
//! | [`rounded_plateau_overlap_addition_refusal_is_declared`] | rounded plateau addition |
//! | [`rounded_cross_overlap_subtraction_refusal_is_declared`] | rounded cross subtraction |

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

use torrust_mudlark::{BasisEdge, Endpoint, ExactOverlapCarrier, I128Overlap, RoundedOverlapCarrier};

mod support;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Refusal {
    Embedding,
    Addition,
    Subtraction,
}

struct RefusingOverlap(Refusal);

struct RefusingRoundedOverlap(Refusal);

impl RoundedOverlapCarrier<f64> for RefusingRoundedOverlap {
    type Carrier = f64;

    fn zero(&self) -> Self::Carrier {
        0.0
    }

    fn embed(&self, value: f64) -> Option<Self::Carrier> {
        (self.0 != Refusal::Embedding).then_some(value)
    }

    fn checked_add(&self, left: &Self::Carrier, right: &Self::Carrier) -> Option<Self::Carrier> {
        (self.0 != Refusal::Addition).then_some(left + right)
    }

    fn checked_sub(&self, left: &Self::Carrier, right: &Self::Carrier) -> Option<Self::Carrier> {
        (self.0 != Refusal::Subtraction).then_some(left - right)
    }
}

impl ExactOverlapCarrier<u64> for RefusingOverlap {
    type Carrier = i128;

    fn zero(&self) -> Self::Carrier {
        0
    }

    fn embed(&self, value: u64) -> Option<Self::Carrier> {
        (self.0 != Refusal::Embedding).then(|| i128::from(value))
    }

    fn checked_add(&self, left: &Self::Carrier, right: &Self::Carrier) -> Option<Self::Carrier> {
        (self.0 != Refusal::Addition).then(|| left + right)
    }

    fn checked_sub(&self, left: &Self::Carrier, right: &Self::Carrier) -> Option<Self::Carrier> {
        (self.0 != Refusal::Subtraction).then(|| left - right)
    }
}

fn panic_text(payload: &(dyn Any + Send)) -> &str {
    payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .expect("panic payload is text")
}

fn assert_refusal(stage: Refusal, message: &str) {
    let mut graph = support::checked_owner::<u64, u64, 4>(10, 2, None);
    graph.observe(1, 1).expect("observation succeeds");
    let start = BasisEdge(Endpoint::Value(0));
    let end = BasisEdge(Endpoint::Value(16));
    let before = support::ready(&graph).total_sum();
    let refused = catch_unwind(AssertUnwindSafe(|| {
        support::ready(&graph).contour_range_with_exact(start, end, &RefusingOverlap(stage))
    }))
    .expect_err("provider refusal must reach the public query");
    assert_eq!(panic_text(&*refused), message);
    assert_eq!(
        support::ready(&graph).total_sum(),
        before,
        "a refused read must not change the ledger"
    );
    graph.observe(8, 1).expect("observation succeeds");
    let completed = support::ready(&graph)
        .contour_range_with_exact(start, end, &I128Overlap)
        .expect("graph remains ready for queries");
    assert_eq!(completed.energy, before + 1);
}

#[test]
fn overlap_embedding_refusal_is_declared() {
    assert_refusal(Refusal::Embedding, "contour_range(): unrepresentable overlap embedding");
}

#[test]
fn plateau_overlap_addition_refusal_is_declared() {
    assert_refusal(Refusal::Addition, "contour_range(): unrepresentable plateau overlap addition");
}

#[test]
fn cross_overlap_subtraction_refusal_is_declared() {
    assert_refusal(
        Refusal::Subtraction,
        "contour_range(): unrepresentable cross overlap subtraction",
    );
}

fn assert_rounded_refusal(stage: Refusal, message: &str) {
    let mut graph = support::checked_owner::<u64, f64, 4>(10.0, 2, None);
    graph.observe(1, 1.0).expect("observation succeeds");
    let start = BasisEdge(Endpoint::Value(0));
    let end = BasisEdge(Endpoint::Value(16));
    let before = support::ready(&graph).total_sum();
    let refused = catch_unwind(AssertUnwindSafe(|| {
        support::ready(&graph).contour_range_with_rounded(start, end, &RefusingRoundedOverlap(stage))
    }))
    .expect_err("rounded provider refusal must reach the public query");
    assert_eq!(panic_text(&*refused), message);
    assert_eq!(
        support::ready(&graph).total_sum(),
        before,
        "a refused read must not change the ledger"
    );
    graph.observe(8, 1.0).expect("observation succeeds");
    let completed = support::ready(&graph)
        .contour_range_with_rounded(start, end, &torrust_mudlark::F64Overlap)
        .expect("graph remains ready for queries");
    assert_eq!(completed.energy, before + 1.0);
}

#[test]
fn rounded_overlap_embedding_refusal_is_declared() {
    assert_rounded_refusal(Refusal::Embedding, "contour_range(): unrepresentable overlap embedding");
}

#[test]
fn rounded_plateau_overlap_addition_refusal_is_declared() {
    assert_rounded_refusal(Refusal::Addition, "contour_range(): unrepresentable plateau overlap addition");
}

#[test]
fn rounded_cross_overlap_subtraction_refusal_is_declared() {
    assert_rounded_refusal(
        Refusal::Subtraction,
        "contour_range(): unrepresentable cross overlap subtraction",
    );
}
