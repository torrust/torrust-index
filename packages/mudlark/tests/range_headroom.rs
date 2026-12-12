// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Partial range contributions at the accumulator limit.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `partial_range_sum_stays_within_stored_total` | rounded overlap cannot exceed the represented nonnegative value |

mod support;

#[test]
fn partial_range_sum_stays_within_stored_total() {
    let mut graph = support::checked_owner::<u64, u64, 63>(1, 3, None);
    graph.observe(0, u64::MAX - 2).expect("observation succeeds");
    graph.observe(0, 2u64).expect("observation succeeds");
    assert_eq!(support::ready(&graph).total_sum(), u64::MAX);

    let partial = support::ready(&graph).range_sum(0..(1u64 << 63) - 1);
    assert!(partial <= support::ready(&graph).total_sum());
}
