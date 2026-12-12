// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Ordering repair after a decreasing observation on an exact graph.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `exact_decrease_repairs_weakened_uncles` | a lowered entry leaves no V-I3 finding |

use torrust_mudlark::invariants::check_all_invariants;
mod support;

#[test]
#[cfg_attr(
    all(feature = "dynamic-contour-tracking", debug_assertions),
    ignore = "the lossy float-to-integer observation has a retained plateau identity finding before ordering can be read"
)]
fn exact_decrease_repairs_weakened_uncles() {
    let mut graph = support::checked_owner::<u8, u64, 8>(1, 1, None);
    for (coordinate, weight) in [(0u8, 2u64), (128, 2), (0, 6), (0, 1), (0, 18)] {
        graph.observe(coordinate, weight).expect("observation succeeds");
    }
    assert_eq!(support::ready(&graph).total_sum(), 29);
    let before = check_all_invariants(support::ready(&graph));
    assert!(before.violations.is_empty(), "{:?}", before.violations);

    graph.observe(0, -18.0f64).expect("decreasing observation succeeds");
    let report = check_all_invariants(support::ready(&graph));
    let max_uncle: Vec<_> = report
        .violations
        .iter()
        .filter(|violation| violation.starts_with("V-I3"))
        .collect();
    assert!(max_uncle.is_empty(), "{max_uncle:?}");
}
