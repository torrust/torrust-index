// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Value headroom during eviction.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `eviction_at_the_value_limit_conserves_the_total` | absorption never counts the moved value twice |

use torrust_mudlark::PolicyLimit;
use torrust_mudlark::invariants::check_all_invariants;

mod support;

#[test]
fn eviction_at_the_value_limit_conserves_the_total() {
    let mut graph = support::checked_owner::<u8, u8, 8>(1, 1, None);
    for (coordinate, weight) in [(0, 2), (128, 2), (0, 6), (0, 1), (0, 18), (0, 226)] {
        graph.observe(coordinate, weight).expect("observation succeeds");
    }
    assert_eq!(support::ready(&graph).total_sum(), u8::MAX);
    let before = check_all_invariants(support::ready(&graph));
    assert!(before.violations.is_empty(), "{:?}", before.violations);

    let removed = graph
        .set_policy_limit(Some(PolicyLimit::new(1).expect("positive target")))
        .expect("contraction succeeds")
        .removed;
    assert!(removed > 0);
    assert_eq!(support::ready(&graph).total_sum(), u8::MAX);
    let report = check_all_invariants(support::ready(&graph));
    assert!(report.violations.is_empty(), "{:?}", report.violations);
}
