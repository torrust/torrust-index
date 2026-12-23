// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Operating-target checks for budgeted benchmark workloads.

use torrust_mudlark::{Accumulator, Coordinate, GraphOwner};

/// Check the operating target and whether replay actually used budget maintenance.
///
/// # Panics
///
/// Panics if the fixture no longer has the named target or binding behavior.
pub fn assert_budget_state<C: Coordinate, V: Accumulator, const N: u32>(graph: &GraphOwner<C, V, N>, target: u32, binds: bool) {
    let limits = graph.ready_limits().expect("ready benchmark graph");
    let evictions = graph
        .ready_diagnostics()
        .expect("ready benchmark diagnostics")
        .structural
        .evictions;
    assert_eq!(limits.target, Some(target));
    if binds {
        assert!(evictions > 0, "budget fixture must evict");
        assert_eq!(limits.live_count, target);
    } else {
        assert_eq!(evictions, 0, "configured ceiling must not bind");
        assert!(limits.live_count < target);
    }
}
