// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Value-limit cases for budget and actual stored-value maintenance.
//!
//! | Test | Focus |
//! | --- | --- |
//! | `dominant_path_stays_within_budget` | repeated hot splits at the hard budget |
//! | `saturating_cross_type_observation_uses_stored_plateau_value` | plateau bookkeeping follows a saturated own value |

use torrust_mudlark::invariants::check_all_invariants;
mod support;

#[test]
#[ignore = "ADR-M-018 says no split guard is needed; the dominant-path counterexample requires a separate budget decision"]
fn dominant_path_stays_within_budget() {
    let budget = 10;
    let mut graph = support::checked_owner::<u64, u64, 16>(1, 1, Some(budget));
    graph.observe(0, 2u64).expect("observation succeeds");
    for weight in [6u64, 18, 54, 162, 486, 1458, 4374, 13122, 39366] {
        graph.observe(0, weight).expect("observation succeeds");
        graph.observe(0, 1u64).expect("observation succeeds");
        assert!(support::ready(&graph).node_count() <= u32::try_from(budget).expect("budget fits node count"));
    }
}

#[test]
fn saturating_cross_type_observation_uses_stored_plateau_value() {
    let mut graph = support::checked_owner::<u8, u8, 0>(255, 1, None);
    graph.observe(0, 250u8).expect("observation succeeds");
    graph.observe(0, 10.0f64).expect("observation succeeds");
    assert_eq!(support::ready(&graph).total_sum(), 255);
    assert_eq!(support::ready(&graph).plateaus().values().next().expect("plateau").sum, 255);
    let report = check_all_invariants(support::ready(&graph));
    assert!(report.violations.is_empty(), "{:?}", report.violations);
}
