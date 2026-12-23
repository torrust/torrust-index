// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! # Test index
//!
//! | Test | Area | Claim |
//! |------|------|-------|
//! | [`later_item_refusal_retains_degraded_ownership`] | resistance | A later batch refusal retains degraded ownership after a committed prefix, until reset. |
//! | [`first_item_refusal_preserves_ready_graph`] | resistance | A refusal before the first graph write leaves ready storage intact. |
//! | [`bulk_feeding_matches_ordered_single_observations`] | resistance | Bulk feeding preserves ordered graph results and per-item budget maintenance. |

use std::panic::{AssertUnwindSafe, catch_unwind};

use torrust_mudlark::{AddressableCapacity, CheckedConfig, CreationDepth, GraphOwner, NodeBudget, SplitThreshold};
use torrust_sentinel::{SentinelConfig, SpectralSentinel};

fn panic_text(payload: Box<dyn std::any::Any + Send>) -> String {
    match payload.downcast::<String>() {
        Ok(text) => *text,
        Err(payload) => payload
            .downcast::<&'static str>()
            .map_or_else(|_| "non-string panic".to_owned(), |text| (*text).to_owned()),
    }
}

/// A later refusal after a committed prefix retains degraded ownership until reset.
///
/// ´claim:resistance:a-later-batch-refusal-cannot-leave-an-unscored-ready-prefix´
/// ´test:integration:later-item-refusal-retains-degraded-ownership´
#[test]
fn later_item_refusal_retains_degraded_ownership() {
    let mut sentinel = SpectralSentinel::<u64, u8, 8>::new(SentinelConfig::<u8>::default()).expect("valid configuration");
    let input = vec![42u64; 256];
    let failure = catch_unwind(AssertUnwindSafe(|| sentinel.ingest(&input))).expect_err("later item refuses");
    assert!(
        panic_text(failure).contains("sentinel observation completes: Interrupted(Validation"),
        "later refusal has the declared interrupted payload"
    );
    let read = catch_unwind(AssertUnwindSafe(|| sentinel.graph())).expect_err("degraded graph is unreadable");
    assert_eq!(panic_text(read), "sentinel graph is degraded");
    sentinel.reset();
    assert_eq!(sentinel.graph().total_sum(), 0);
    sentinel.ingest(&[42]);
    assert_eq!(sentinel.graph().total_sum(), 1);
}

/// A refusal before the first graph write preserves ready graph storage.
///
/// ´claim:resistance:a-first-item-refusal-preserves-ready-graph-storage´
/// ´test:integration:first-item-refusal-preserves-ready-graph´
#[test]
fn first_item_refusal_preserves_ready_graph() {
    let mut sentinel = SpectralSentinel::<u64, u8, 8>::new(SentinelConfig::<u8>::default()).expect("valid configuration");
    sentinel.ingest(&vec![42; 255]);
    let before = sentinel.graph().total_sum();
    let failure = catch_unwind(AssertUnwindSafe(|| sentinel.ingest(&[42]))).expect_err("first item refuses");
    assert!(
        panic_text(failure).contains("sentinel observation completes: Refused(Validation"),
        "first-item refusal has the declared ready payload"
    );
    assert_eq!(
        sentinel.graph().total_sum(),
        before,
        "first-item refusal preserves graph state"
    );
}

/// Bulk feeding gives the same ordered graph result as single observations,
/// including maintenance under a tight budget.
///
/// ´claim:resistance:bulk-feeding-preserves-ordered-graph-results-and-per-item-maintenance´
/// ´test:integration:bulk-feeding-matches-ordered-single-observations´
#[test]
fn bulk_feeding_matches_ordered_single_observations() {
    let config = SentinelConfig::<u64> {
        split_threshold: 1,
        d_create: 3,
        budget: 10,
        ..SentinelConfig::<u64>::default()
    };
    let hard = NodeBudget::explicit(10, AddressableCapacity::for_graph::<u64, u64>())
        .expect("valid hard ceiling")
        .budget();
    let checked = CheckedConfig::<u64, u64, 8>::new(
        SplitThreshold::new(1).expect("valid threshold"),
        CreationDepth::new(3),
        Some(hard),
        None,
    )
    .expect("matching graph configuration");
    let mut sentinel = SpectralSentinel::<u64, u64, 8>::new(config).expect("valid sentinel configuration");
    let mut singles = GraphOwner::<u64, u64, 8>::from_checked(checked);
    let values = [16, 16, 48, 48, 80, 80, 112, 112, 144, 144, 176, 176, 208, 208, 240, 240];
    sentinel.ingest(&values);
    for value in values {
        singles.observe(value, 1_u64).expect("single observation succeeds");
    }
    let signature = |graph: &torrust_mudlark::GvGraph<u64, u64, 8>| {
        graph
            .layers()
            .map(|(_, node)| (node.start, node.end, node.own, node.sum))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        signature(sentinel.graph()),
        signature(singles.ready().expect("ready single graph"))
    );
    assert_eq!(
        sentinel.graph().total_sum(),
        u64::try_from(values.len()).expect("plan length fits")
    );
    assert!(
        sentinel.graph().structural_mutation_counts().evictions > 0,
        "tight budget exercises maintenance"
    );
}
