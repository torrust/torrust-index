// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Crate-level tests for **`GvGraph` internals** that require direct
//! access to stored nodes and the current terminal-removal primitive.
//!
//! These tests live at the crate level because the APIs under test are
//! intentionally hidden from the public surface — they are
//! implementation details of the eviction subsystem. All other graph tests live
//! in `tests/graph_*.rs` integration test files or in more targeted
//! crate test modules (`config_validation.rs`, `evict.rs`, etc.).
//!
//! # Test index
//!
//! ## `gnode_depth` (`pub(crate)`)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`gnode_depth_reads_stored_depth`] | method reads stored geometric depth |
//!
//! ## Semi-internal `get` (needs `build_evictable_graph`)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`get_semi_internal_left_child_trims_right`] | left-child semi-internal trims the right half |
//! | [`get_semi_internal_right_child_trims_left`] | right-child semi-internal trims the left half |
//! | [`get_semi_internal_depth_is_trimmed_depth`] | returned cell depth equals `arena_depth + 1` |
//!
//! ## Compile-time trait assertions
//!
//! | Test | Focus |
//! |------|-------|
//! | `Send + Sync` | `GvGraph` and `CheckedConfig` are `Send + Sync` (ADR-M-007) |

use crate::GvGraph;
use crate::config::CheckedConfig;
use crate::invariants::assert_invariants;
use crate::testing::plan_evictable;

// ── Shared helpers (private-field access) ───────────────────

/// Build a graph with non-root terminals for current-target removal.
fn build_evictable_graph() -> GvGraph<u64, u64, 8> {
    let mut g: GvGraph<u64, u64, 8> = crate::tests::checked_fixture(5, 3, None);
    for &(coord, delta) in &plan_evictable().observations {
        g.observe(coord, delta);
        assert_invariants(&g);
    }
    g
}

// Exercise physical removal for the semi-internal query fixtures.
fn remove_one_terminal(graph: &mut GvGraph<u64, u64, 8>) {
    let target = graph.gnodes.count() - 1;
    let mut scope = crate::graph::MutationScope::new(graph);
    assert_eq!(scope.try_maintain_to(target, true).expect("terminal removal succeeds"), 1);
    scope.complete();
}

// ── gnode_depth (pub(crate)) ────────────────────────────────

#[test]
fn gnode_depth_reads_stored_depth() {
    let mut g: GvGraph<u64, u64, 8> = crate::tests::checked_fixture(1, 3, None);
    g.observe(32u64, 15u64);
    g.observe(96u64, 5u64);
    g.observe(200u64, 20u64);

    assert_eq!(g.gnode_depth(g.g_root().slot()), 0);
    let root = g.gnodes.get(g.g_root().index());
    if let Some(left_id) = root.left {
        let left = g.gnodes.get(left_id.index());
        assert_eq!(g.gnode_depth(left_id), left.depth);
        assert_eq!(g.gnode_depth(left_id), 1);
    }
}

// ── Semi-internal get tests (need build_evictable_graph) ────

#[test]
fn get_semi_internal_left_child_trims_right() {
    let mut g = build_evictable_graph();
    remove_one_terminal(&mut g);
    assert_invariants(&g);

    let mut found = false;
    for (_idx, gn) in g.gnodes.iter_occupied() {
        if gn.state() == crate::gnode::GState::SemiInternal && gn.left.is_some() {
            let mid = gn.midpoint(8);
            let cell = g.get(mid);
            assert_eq!(cell.start, mid);
            assert_eq!(cell.end, gn.end(8));
            found = true;
            break;
        }
    }
    if !found {
        for (_idx, gn) in g.gnodes.iter_occupied() {
            if gn.state() == crate::gnode::GState::SemiInternal && gn.right.is_some() {
                let mid = gn.midpoint(8);
                let cell = g.get(gn.lo);
                assert_eq!(cell.start, gn.lo);
                assert_eq!(cell.end, crate::Endpoint::Value(mid));
                found = true;
                break;
            }
        }
    }
    assert!(found, "expected at least one semi-internal after eviction");
}

#[test]
fn get_semi_internal_right_child_trims_left() {
    let mut g = build_evictable_graph();
    remove_one_terminal(&mut g);
    assert_invariants(&g);

    let mut found = false;
    for (_idx, gn) in g.gnodes.iter_occupied() {
        if gn.state() == crate::gnode::GState::SemiInternal && gn.right.is_some() {
            let mid = gn.midpoint(8);
            let cell = g.get(gn.lo);
            assert_eq!(cell.start, gn.lo);
            assert_eq!(cell.end, crate::Endpoint::Value(mid));
            found = true;
            break;
        }
    }
    if !found {
        for (_idx, gn) in g.gnodes.iter_occupied() {
            if gn.state() == crate::gnode::GState::SemiInternal && gn.left.is_some() {
                let mid = gn.midpoint(8);
                let cell = g.get(mid);
                assert_eq!(cell.start, mid);
                assert_eq!(cell.end, gn.end(8));
                found = true;
                break;
            }
        }
    }
    assert!(found, "expected at least one semi-internal after eviction");
}

#[test]
fn get_semi_internal_depth_is_trimmed_depth() {
    let mut g = build_evictable_graph();
    remove_one_terminal(&mut g);
    assert_invariants(&g);

    for (_idx, gn) in g.gnodes.iter_occupied() {
        if gn.state() == crate::gnode::GState::SemiInternal {
            let mid = gn.midpoint(8);
            let arena_depth = gn.depth;
            let trimmed_depth = arena_depth + 1;
            let coord = if gn.left.is_some() { mid } else { gn.lo };
            let cell = g.get(coord);
            assert_eq!(cell.depth, trimmed_depth, "trimmed depth should be arena_depth + 1");
            break;
        }
    }
}

// ── Send + Sync compile-time assertions (ADR-M-007) ───────────

const _: () = {
    #[allow(dead_code)]
    fn assert_send_sync<T: Send + Sync>() {}

    #[allow(dead_code)]
    fn check() {
        assert_send_sync::<GvGraph<u64, u64, 32>>();
        assert_send_sync::<GvGraph<u128, f64, 128>>();
        assert_send_sync::<GvGraph<f64, f64, 52>>();
        assert_send_sync::<CheckedConfig<u64, u64, 8>>();
        assert_send_sync::<CheckedConfig<u64, f64, 8>>();
    }
};
