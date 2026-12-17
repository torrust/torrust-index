// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Crate-level tests for **`GNodeId`**, **`GSlotPointer`**, and **`VSlotPointer`** handles.
//!
//! `GNodeId` is the public generational handle (8 bytes).  `GSlotPointer`
//! and `VSlotPointer` are internal, generation-free wrappers around
//! `NonZeroU32` (4 bytes).  The `NonZero` representation enables niche
//! optimisation so that `Option<GSlotPointer>` and `Option<VSlotPointer>`
//! are the same size as the bare handle (4 bytes).  These tests verify
//! layout guarantees, round-trip fidelity, overflow detection, trait
//! implementations (`Eq`, `Ord`, `Hash`, `Debug`, `Copy`), and
//! type-level distinctness between the handle families.
//!
//! # Test index
//!
//! ## Layout
//!
//! | Test | Focus |
//! |------|-------|
//! | [`slot_niche_optimization`] | `Option<SlotPointer>` is 4 bytes thanks to `NonZero` niche |
//! | [`gnodeid_size`] | `GNodeId` is 8 bytes; `Option<GNodeId>` is 8 bytes (niche via `NonZeroU32`) |
//!
//! ## Round-trip (`from_index` / `index`)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`round_trip_typical`] | small representative indices survive the round-trip |
//! | [`round_trip_max_valid_index`] | `u32::MAX - 1` (largest valid index) round-trips correctly |
//!
//! ## `GNodeId` round-trip (`from_parts` / `index` / `generation` / `slot`)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`gnodeid_round_trip`] | `from_parts` → `index` + `generation` |
//! | [`gnodeid_slot_extracts_index`] | `slot()` returns a `GSlotPointer` with the same index |
//! | [`gnodeid_overflow_at_u32_max`] | `u32::MAX` is reserved — must panic |
//!
//! ## Overflow (panics)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`gslot_overflow_at_u32_max`] | `u32::MAX` is reserved for the niche — must panic |
//! | [`vslot_overflow_at_u32_max`] | same check for `VSlotPointer` |
//! | [`gslot_overflow_above_u32`] | 64-bit `usize` beyond `u32` range panics |
//! | [`vslot_overflow_above_u32`] | same check for `VSlotPointer` |
//!
//! ## Equality
//!
//! | Test | Focus |
//! |------|-------|
//! | [`same_index_is_equal`] | handles with identical indices compare equal |
//! | [`different_index_is_not_equal`] | handles with distinct indices are not equal |
//!
//! ## Ordering (`GSlotPointer` only — `VSlotPointer` has no `Ord`)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`gnode_ordering`] | `<` comparison and `sort()` respect index magnitude |
//!
//! ## Hash
//!
//! | Test | Focus |
//! |------|-------|
//! | [`equal_handles_same_hash`] | equal handles produce identical `DefaultHasher` digests |
//!
//! ## Debug
//!
//! | Test | Focus |
//! |------|-------|
//! | [`debug_format`] | `Debug` output contains the type name |
//!
//! ## Copy
//!
//! | Test | Focus |
//! |------|-------|
//! | [`copy_semantics`] | both original and copy remain usable after implicit `Copy` |
//! | [`public_eviction_retires_exhausted_handles`] | eviction never recycles a final-generation G slot |
//! | [`graph_v_arena_reuses_exhausted_generation`] | graph construction keeps V slots on the internal reuse policy |
//! | [`public_handle_resolution_checks_addressability_and_generation`] | unknown and non-live slots differ from stale reuse |
//! | [`allocation_refusal_keeps_the_commit_boundary`] | a checked allocation panic preserves the ready or interrupted state |

use std::any::Any;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::mem::size_of;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::GNodeId;
use crate::evict::scan_for_candidates;
use crate::gnode::GNode;
use crate::graph::{CommitState, Config, GvGraph};
use crate::handle::{GSlotPointer, VSlotPointer};
use crate::vnode::{VKind, VNode};

fn handle_config() -> Config<u64> {
    Config {
        split_threshold: 1,
        depth_create: 1,
        depth_evict: 2,
        budget: None,
        alpha_relax: 0.75,
        bounded_eviction: true,
    }
}

fn graph_with_eviction_candidates() -> (GvGraph<u64, u64, 4>, Vec<GNodeId>) {
    let mut graph = GvGraph::<u64, u64, 4>::new(handle_config());
    graph.observe(3, 10);
    graph.live_depth_evict = 1;
    let candidates: Vec<_> = scan_for_candidates(&graph)
        .into_iter()
        .map(|entry| {
            let VKind::Entry { gnode, .. } = &graph.vnodes.get(entry.index()).kind else {
                panic!("eviction candidate must be a G entry");
            };
            graph.gnode_id_from_slot(*gnode)
        })
        .collect();
    assert!(!candidates.is_empty(), "fixture needs an eviction candidate");
    (graph, candidates)
}

fn panic_message(payload: &(dyn Any + Send)) -> &str {
    payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .expect("panic payload must be text")
}

#[test]
fn public_eviction_retires_exhausted_handles() {
    let (mut graph, candidates) = graph_with_eviction_candidates();
    let old_len = graph.gnodes.slot_len();
    for id in &candidates {
        graph.gnodes.set_generation_for_test(id.index(), u32::MAX);
    }
    let removed = graph.check_evictions();
    assert!(removed > 0, "public eviction must remove a candidate");
    let retired: Vec<_> = candidates
        .into_iter()
        .filter(|id| !graph.gnodes.is_occupied(id.index()))
        .collect();
    for id in &retired {
        assert_eq!(graph.gnodes.generation(id.index()), u32::MAX, "retired generation wrapped");
        assert!(graph.gnode_info(GNodeId::from_parts(id.index(), u32::MAX)).is_none());
    }

    graph.live_depth_evict = 6;
    for coordinate in 0..16 {
        graph.observe(coordinate, 10);
    }
    assert!(
        graph.gnodes.slot_len() > old_len,
        "replacement nodes did not require fresh slots"
    );
    for id in retired {
        assert!(!graph.gnodes.is_occupied(id.index()), "retired public slot was reused");
    }
}

#[test]
fn graph_v_arena_reuses_exhausted_generation() {
    let mut graph = GvGraph::<u64, u64, 4>::new(handle_config());
    let root = graph.v_root.expect("constructed graph has a V root");
    graph.vnodes.set_generation_for_test(root.index(), u32::MAX);
    graph.vnodes.dealloc(root.index());
    assert_eq!(graph.vnodes.alloc(VNode::default()), (root.index(), 0));
}

#[test]
fn public_handle_resolution_checks_addressability_and_generation() {
    let (mut graph, candidates) = graph_with_eviction_candidates();
    let unknown = GNodeId::from_parts(graph.gnodes.slot_len(), 1);
    assert!(graph.gnode_info(unknown).is_none());
    assert!(graph.gnode_children(unknown).is_none());
    assert!(!graph.is_ancestor_of(unknown, graph.g_root()));
    assert!(!graph.is_ancestor_of(graph.g_root(), unknown));
    let refused = catch_unwind(AssertUnwindSafe(|| graph.decay(unknown, 0.5, 0.0)))
        .expect_err("unknown decay root must follow the non-live contract");
    assert_eq!(
        panic_message(&*refused),
        format!(
            "decay: root handle (index {}, generation {}) does not refer to a live G-node",
            unknown.index(),
            unknown.generation()
        )
    );
    assert_eq!(graph.commit_state, CommitState::Ready);

    assert!(graph.check_evictions() > 0);
    let old = candidates
        .into_iter()
        .find(|id| !graph.gnodes.is_occupied(id.index()))
        .expect("candidate must be removed");
    let non_live = GNodeId::from_parts(old.index(), graph.gnodes.generation(old.index()));
    assert!(graph.gnode_info(non_live).is_none());
    assert!(graph.gnode_children(non_live).is_none());
    assert!(!graph.is_ancestor_of(non_live, graph.g_root()));

    graph.live_depth_evict = 6;
    for coordinate in 0..16 {
        if graph.gnodes.is_occupied(old.index()) {
            break;
        }
        graph.observe(coordinate, 10);
    }
    assert!(
        graph.gnodes.is_occupied(old.index()),
        "public observation did not reuse the free slot"
    );
    let current = graph.gnodes.generation(old.index());
    assert_ne!(old.generation(), current);
    let panic = catch_unwind(AssertUnwindSafe(|| graph.gnode_info(old))).expect_err("stale handle must panic");
    assert_eq!(
        panic_message(&*panic),
        format!(
            "gnode_info: stale GNodeId (index {}, generation {}) does not match current generation {}",
            old.index(),
            old.generation(),
            current
        )
    );
    assert_eq!(graph.commit_state, CommitState::Ready);
}

#[test]
fn allocation_refusal_keeps_the_commit_boundary() {
    let mut typed = GvGraph::<u64, u64, 4>::new(handle_config());
    typed.gnodes.limit_new_slots_for_test(typed.gnodes.slot_len());
    let typed_result = typed.with_test_mutation(|scope| scope.try_observe_inner(3, 10));
    assert_eq!(
        typed_result,
        Err(crate::rebalance::RepairFailure::Allocation("slot index exhausted"))
    );
    assert_eq!(typed.commit_state, CommitState::Interrupted);
    assert_eq!(typed.gnodes.slot_len(), 1);

    let mut graph = GvGraph::<u64, u64, 4>::new(handle_config());
    graph.gnodes.limit_new_slots_for_test(graph.gnodes.slot_len());
    let after = catch_unwind(AssertUnwindSafe(|| graph.observe(3, 10)))
        .expect_err("public observation must refuse exhausted addressability");
    assert_eq!(panic_message(&*after), "graph allocation refused: slot index exhausted");
    assert_eq!(graph.commit_state, CommitState::Interrupted);
    assert_eq!(
        graph.gnodes.slot_len(),
        1,
        "addressability refusal must precede G-slot growth"
    );

    let mut ready = GvGraph::<u64, u64, 4>::new(handle_config());
    ready.gnodes.limit_new_slots_for_test(ready.gnodes.slot_len());
    let slots_before = ready.gnodes.slot_len();
    let count_before = ready.gnodes.count();
    let before = catch_unwind(AssertUnwindSafe(|| ready.gnodes.alloc(GNode::default())))
        .expect_err("checked arena allocation must refuse before writes");
    assert_eq!(panic_message(&*before), "graph allocation refused: slot index exhausted");
    assert_eq!(ready.commit_state, CommitState::Ready);
    assert_eq!(ready.gnodes.slot_len(), slots_before);
    assert_eq!(ready.gnodes.count(), count_before);
}

// ── Layout ──────────────────────────────────────────────────────

#[test]
fn slot_niche_optimization() {
    assert_eq!(size_of::<GSlotPointer>(), 4);
    assert_eq!(size_of::<Option<GSlotPointer>>(), 4);
    assert_eq!(size_of::<VSlotPointer>(), 4);
    assert_eq!(size_of::<Option<VSlotPointer>>(), 4);
}

#[test]
fn gnodeid_size() {
    assert_eq!(size_of::<GNodeId>(), 8);
    // NonZeroU32 provides a niche: Option<GNodeId> fits in 8 bytes.
    assert_eq!(size_of::<Option<GNodeId>>(), 8);
}

// ── Round-trip (from_index / index) ─────────────────────────────

#[test]
fn round_trip_typical() {
    for i in [0, 1, 42, 1_000_000] {
        let g = GSlotPointer::from_index(i);
        assert_eq!(g.index(), i);

        let v = VSlotPointer::from_index(i);
        assert_eq!(v.index(), i);
    }
}

#[test]
fn round_trip_max_valid_index() {
    let max = (u32::MAX - 1) as usize;

    let g = GSlotPointer::from_index(max);
    assert_eq!(g.index(), max);

    let v = VSlotPointer::from_index(max);
    assert_eq!(v.index(), max);
}

// ── GNodeId (generational handle) ───────────────────────────────

#[test]
fn gnodeid_round_trip() {
    for (idx, generation) in [(0, 0), (1, 0), (42, 7), (1_000_000, 99)] {
        let id = GNodeId::from_parts(idx, generation);
        assert_eq!(id.index(), idx);
        assert_eq!(id.generation(), generation);
    }
}

#[test]
fn gnodeid_slot_extracts_index() {
    let id = GNodeId::from_parts(42, 5);
    let slot = id.slot();
    assert_eq!(slot.index(), 42);
}

#[test]
#[should_panic(expected = "index out of range")]
fn gnodeid_overflow_at_u32_max() {
    let _ = GNodeId::from_parts(u32::MAX as usize, 0);
}

// ── Overflow (panics) ───────────────────────────────────────────

#[test]
#[should_panic(expected = "index out of range")]
fn gslot_overflow_at_u32_max() {
    let _ = GSlotPointer::from_index(u32::MAX as usize);
}

#[test]
#[should_panic(expected = "index out of range")]
fn vslot_overflow_at_u32_max() {
    let _ = VSlotPointer::from_index(u32::MAX as usize);
}

#[test]
#[cfg(target_pointer_width = "64")]
#[should_panic(expected = "index out of range")]
fn gslot_overflow_above_u32() {
    let _ = GSlotPointer::from_index(u32::MAX as usize + 1);
}

#[test]
#[cfg(target_pointer_width = "64")]
#[should_panic(expected = "index out of range")]
fn vslot_overflow_above_u32() {
    let _ = VSlotPointer::from_index(u32::MAX as usize + 1);
}

// ── Equality ────────────────────────────────────────────────────

#[test]
fn same_index_is_equal() {
    let a = GSlotPointer::from_index(7);
    let b = GSlotPointer::from_index(7);
    assert_eq!(a, b);

    let va = VSlotPointer::from_index(7);
    let vb = VSlotPointer::from_index(7);
    assert_eq!(va, vb);
}

#[test]
fn different_index_is_not_equal() {
    assert_ne!(GSlotPointer::from_index(0), GSlotPointer::from_index(1));
    assert_ne!(VSlotPointer::from_index(0), VSlotPointer::from_index(1));
}

// ── Ordering (GSlotPointer only — VSlotPointer has no Ord) ────────────────

#[test]
fn gnode_ordering() {
    let a = GSlotPointer::from_index(0);
    let b = GSlotPointer::from_index(5);
    let c = GSlotPointer::from_index(10);
    assert!(a < b);
    assert!(b < c);

    let mut v = vec![c, a, b];
    v.sort();
    assert_eq!(v, vec![a, b, c]);
}

// ── Hash ────────────────────────────────────────────────────────

fn hash_of<T: Hash>(val: &T) -> u64 {
    let mut h = DefaultHasher::new();
    val.hash(&mut h);
    h.finish()
}

#[test]
fn equal_handles_same_hash() {
    let a = GSlotPointer::from_index(42);
    let b = GSlotPointer::from_index(42);
    assert_eq!(hash_of(&a), hash_of(&b));

    let va = VSlotPointer::from_index(42);
    let vb = VSlotPointer::from_index(42);
    assert_eq!(hash_of(&va), hash_of(&vb));
}

// ── Debug ───────────────────────────────────────────────────────

#[test]
fn debug_format() {
    let g = GSlotPointer::from_index(0);
    let dbg = format!("{g:?}");
    assert!(dbg.contains("GSlotPointer"), "expected type name in debug: {dbg}");

    let v = VSlotPointer::from_index(0);
    let dbg = format!("{v:?}");
    assert!(dbg.contains("VSlotPointer"), "expected type name in debug: {dbg}");
}

// ── Copy ────────────────────────────────────────────────────────

#[test]
fn copy_semantics() {
    let a = GSlotPointer::from_index(3);
    let b = a; // Copy
    assert_eq!(a, b); // both still usable

    let va = VSlotPointer::from_index(3);
    let vb = va;
    assert_eq!(va, vb);
}
