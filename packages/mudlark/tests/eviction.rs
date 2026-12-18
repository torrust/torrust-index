// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Integration tests for **eviction, contraction, and energy
//! conservation** (Phase 3).
//!
//! These tests exercise the budget-driven eviction pipeline: semi-internal
//! routing, bottom-up contraction (§IDEA M-12.7), depth-gate dynamics,
//! and the energy-conservation invariant that must hold through every
//! eviction path.  Adversarial and multi-phase workloads stress the
//! system under realistic pressure.
//!
//! # Test index
//!
//! ## Semi-internal routing
//!
//! | Test | Focus |
//! |------|-------|
//! | [`semi_internal_routing_via_current_target`] | policy contraction preserves semi-internal routing |
//! | [`semi_internal_routing_then_observe`] | observations route correctly through semi-internal nodes |
//!
//! ## Bottom-up contraction (§IDEA M-12.7)
//!
//! | Test | Focus |
//! |------|-------|
//! | [`bottom_up_contraction_via_budget`] | contraction under budget pressure |
//! | [`contraction_converges_via_check_evictions`] | multi-round manual eviction converges |
//!
//! ## Energy conservation
//!
//! | Test | Focus |
//! |------|-------|
//! | [`energy_conserved_after_budget_evictions`] | G-root sum preserved after budget evictions |
//! | [`energy_conserved_after_manual_evictions`] | G-root sum preserved after `check_evictions` |
//! | [`clean_accounting_after_budget_eviction`] | invariants hold after budget eviction |
//!
//! ## Hotspot-induced eviction
//!
//! | Test | Focus |
//! |------|-------|
//! | [`hotspot_eviction_preserves_energy`] | concentrated observations then budget eviction |
//!
//! ## Degenerate / boundary
//!
//! | Test | Focus |
//! |------|-------|
//! | [`single_coord_maintenance_with_tight_target`] | a single hotspot contracts to the operating target |
//! | [`empty_graph_eviction_is_noop`] | `check_evictions` on empty graph returns 0 |
//!
//! ## Adversarial patterns
//!
//! | Test | Focus |
//! |------|-------|
//! | [`adversarial_zigzag_under_eviction_pressure`] | escalating zigzag under budget |
//! | [`skewed_load_under_eviction_pressure`] | power-law skew triggers asymmetric eviction |
//! | [`oscillating_hotspot_under_eviction`] | alternating bursts force repeated eviction |
//!
//! ## Multi-phase cycles
//!
//! | Test | Focus |
//! |------|-------|
//! | [`growth_pressure_relax_cycle`] | growth → pressure → relaxation honours budget |
//! | [`budget_burst_eviction`] | spread then burst under budget |
//!
//! ## Eviction mechanics
//!
//! | Test | Focus |
//! |------|-------|
//! | [`check_evictions_idempotent`] | second pass evicts ≤ first |
//! | [`check_evictions_noop_when_none_eligible`] | low-depth entries are ineligible |
//! | [`eviction_return_value_matches_delta`] | return value equals node-count decrease |
//! | [`trailing_rebalance_clears_violations`] | no invariant violations after eviction |
//!
//! ## Bounded vs unbounded eviction
//!
//! | Test | Focus |
//! |------|-------|
//! | [`bounded_eviction_honours_budget`] | `budget_config` (bounded mode) stays within budget |
//!
//! ## Evictable config preset
//!
//! | Test | Focus |
//! |------|-------|
//! | [`evictable_config_produces_deep_entries`] | `evictable_config` + `plan_evictable` boundary test |
//!
//! ## Serde round-trip
//!
//! | Test | Focus |
//! |------|-------|
//! | [`eviction_plan_serializes`] | plan serialization (serde feature) |

use torrust_mudlark::invariants::assert_invariants;
use torrust_mudlark::testing::{
    Plan, budget_config, plan_budget_burst, plan_evictable, plan_growth_pressure_relax, run, run_budget_checked, run_checked,
    small_buffer_config,
};
use torrust_mudlark::{GraphOwner, PolicyLimit};

mod support;
use support::init_tracing;

fn owned_plan(plan: &Plan<u64, u64>, hard: Option<u64>) -> GraphOwner<u64, u64, 8> {
    let mut owner = support::checked_owner::<u64, u64, 8>(5, 3, hard);
    owner
        .extend_observations(plan.observations.clone())
        .expect("eviction fixture observations");
    owner
}

fn contract(owner: &mut GraphOwner<u64, u64, 8>) -> u32 {
    owner
        .set_policy_limit(Some(PolicyLimit::new(3).expect("positive target")))
        .expect("eviction fixture contraction")
        .removed
}

// ── Semi-internal routing ───────────────────────────────────────

#[test]
fn semi_internal_routing_via_current_target() {
    let _t = init_tracing();
    let plan = Plan::new().spread(256, 6, 50);
    let mut owner = owned_plan(&plan, None);
    assert!(contract(&mut owner) > 0);
    assert_invariants(support::ready(&owner));
}

#[test]
fn semi_internal_routing_then_observe() {
    let _t = init_tracing();
    let plan = Plan::new().spread(256, 6, 50).observe(200, 5);
    let g = run::<u64, u64, 8>(small_buffer_config(15), &plan);

    let total: u64 = plan.observations.iter().map(|&(_, d)| d).sum();
    assert_eq!(g.total_sum(), total, "energy must be conserved through semi-internal routing");
    assert_invariants(&g);
}

// ── Bottom-up contraction (§IDEA M-12.7) ──────────────────────────────

#[test]
fn bottom_up_contraction_via_budget() {
    let _t = init_tracing();
    let plan = Plan::new().spread(256, 6, 200);
    let g = run_budget_checked::<u64, u64, 8>(budget_config(100), &plan, 100, 200);
    assert_invariants(&g);
}

#[test]
fn contraction_converges_via_check_evictions() {
    let _t = init_tracing();
    let plan = plan_evictable();
    let mut owner = owned_plan(&plan, None);
    let count_before = support::ready(&owner).node_count();
    assert!(count_before > 3);

    // Multiple rounds of eviction should converge.
    let mut prev_count = count_before;
    contract(&mut owner);
    for _ in 0..5 {
        owner.maintain().expect("maintenance completes");
        assert_invariants(support::ready(&owner));
        let now = support::ready(&owner).node_count();
        assert!(now <= prev_count, "eviction should not increase node count");
        prev_count = now;
    }
}

// ── Energy conservation ─────────────────────────────────────────

#[test]
fn energy_conserved_after_budget_evictions() {
    let _t = init_tracing();
    let plan = Plan::new().sweep(256, 100);
    let g = run::<u64, u64, 8>(budget_config(100), &plan);
    let total: u64 = plan.observations.iter().map(|&(_, d)| d).sum();
    assert_eq!(g.total_sum(), total, "G-root sum must be preserved (energy conservation)");
    assert_invariants(&g);
}

#[test]
fn energy_conserved_after_manual_evictions() {
    let _t = init_tracing();
    let plan = plan_evictable();
    let mut owner = owned_plan(&plan, None);

    let total_before = support::ready(&owner).total_sum();
    contract(&mut owner);

    assert_eq!(
        support::ready(&owner).total_sum(),
        total_before,
        "target maintenance must preserve energy"
    );
    assert_invariants(support::ready(&owner));
}

#[test]
fn clean_accounting_after_budget_eviction() {
    let _t = init_tracing();
    let plan = Plan::new().spread(256, 3, 50);
    let g = run::<u64, u64, 8>(budget_config(100), &plan);
    assert_invariants(&g);
}

// ── Hotspot-induced eviction ────────────────────────────────────

#[test]
fn hotspot_eviction_preserves_energy() {
    let _t = init_tracing();
    let plan = Plan::new().hotspot(42, 10, 200);
    let g = run_budget_checked::<u64, u64, 8>(budget_config(100), &plan, 100, 200);
    let total: u64 = plan.observations.iter().map(|&(_, d)| d).sum();
    assert_eq!(g.total_sum(), total);
    assert_invariants(&g);
}

// ── Degenerate / boundary ───────────────────────────────────────

#[test]
fn single_coord_maintenance_with_tight_target() {
    let _t = init_tracing();
    let plan = Plan::new().hotspot(0, 6, 100);
    let mut owner = owned_plan(&plan, None);
    assert!(contract(&mut owner) > 0);
    assert_invariants(support::ready(&owner));
}

#[test]
fn empty_graph_eviction_is_noop() {
    let _t = init_tracing();
    let plan = Plan::<u64, u64>::new();
    let mut owner = owned_plan(&plan, None);
    let evicted = owner.maintain().expect("empty maintenance");
    assert_eq!(evicted, 0);
    assert_invariants(support::ready(&owner));
}

// ── Adversarial patterns ────────────────────────────────────────

#[test]
fn adversarial_zigzag_under_eviction_pressure() {
    let _t = init_tracing();
    let plan = Plan::new().adversarial_zigzag(0, 255, 5, 3, 200);
    let g = run_budget_checked::<u64, u64, 8>(budget_config(100), &plan, 100, 200);
    assert_invariants(&g);
}

#[test]
fn skewed_load_under_eviction_pressure() {
    let _t = init_tracing();
    let plan = Plan::new().skewed(256, 200);
    let g = run_budget_checked::<u64, u64, 8>(budget_config(100), &plan, 100, 200);
    let total: u64 = plan.observations.iter().map(|&(_, d)| d).sum();
    assert_eq!(g.total_sum(), total, "skewed eviction must preserve energy");
    assert_invariants(&g);
}

#[test]
fn oscillating_hotspot_under_eviction() {
    let _t = init_tracing();
    let plan = Plan::new().oscillating_hotspot(0, 255, 8, 10, 10);
    let g = run_budget_checked::<u64, u64, 8>(budget_config(100), &plan, 100, 100);
    let total: u64 = plan.observations.iter().map(|&(_, d)| d).sum();
    assert_eq!(g.total_sum(), total, "oscillating hotspot eviction must preserve energy");
    assert_invariants(&g);
}

// ── Multi-phase cycles ──────────────────────────────────────────

#[test]
fn growth_pressure_relax_cycle() {
    let _t = init_tracing();
    let plan = plan_growth_pressure_relax(256, 100);
    let g = run_checked::<u64, u64, 8>(budget_config(100), &plan, 10);
    assert!(
        g.node_count() as usize <= 100,
        "hard budget violated: node_count={}",
        g.node_count()
    );
    assert_invariants(&g);
}

#[test]
fn budget_burst_eviction() {
    let _t = init_tracing();
    let plan = plan_budget_burst(256, 50, 30);
    let g = run_budget_checked::<u64, u64, 8>(budget_config(100), &plan, 100, 80);
    assert_invariants(&g);
}

// ── Eviction mechanics ──────────────────────────────────────────

#[test]
fn check_evictions_idempotent() {
    let _t = init_tracing();
    let plan = Plan::new().spread(256, 6, 30);
    let mut owner = owned_plan(&plan, None);

    let first = contract(&mut owner);
    assert_invariants(support::ready(&owner));
    let second = owner.maintain().expect("second maintenance");
    assert_invariants(support::ready(&owner));
    assert!(second <= first, "second eviction pass should evict <= first");
}

#[test]
fn check_evictions_noop_when_none_eligible() {
    let _t = init_tracing();
    let plan = Plan::new().observe(100, 10);
    let mut owner = support::checked_owner::<u64, u64, 32>(5, 3, None);
    owner.extend_observations(plan.observations).expect("single observation");
    let evicted = owner.maintain().expect("unbounded maintenance");
    assert_eq!(evicted, 0);
    assert_invariants(support::ready(&owner));
}

#[test]
fn eviction_return_value_matches_delta() {
    let _t = init_tracing();
    let plan = plan_evictable();
    let mut owner = owned_plan(&plan, None);

    let count_before = support::ready(&owner).node_count();
    let evicted = contract(&mut owner);
    assert_eq!(count_before - support::ready(&owner).node_count(), evicted);
    assert_invariants(support::ready(&owner));
}

#[test]
fn trailing_rebalance_clears_violations() {
    let _t = init_tracing();
    let plan = Plan::new().spread(256, 6, 100);
    let mut owner = owned_plan(&plan, Some(100));
    owner.maintain().expect("trailing maintenance");
    assert_invariants(support::ready(&owner));
}

// ── Bounded vs unbounded eviction ───────────────────────────────

#[test]
fn bounded_eviction_honours_budget() {
    let _t = init_tracing();
    let plan = Plan::new().spread(256, 6, 200);
    let g = run_budget_checked::<u64, u64, 8>(budget_config(100), &plan, 100, 200);
    assert_invariants(&g);
}

// ── Evictable config preset ─────────────────────────────────────

#[test]
fn evictable_config_produces_deep_entries() {
    let _t = init_tracing();
    // evictable_config has D_evict=4.  plan_evictable spreads 8
    // coords across domain [0,256) with θ=5 and D_create=3.
    // Entries are created at V-depth ≤ D_evict, so check_evictions
    // may not find candidates.  Verify the graph is well-formed and
    // that energy is conserved; the entries exist at the eviction
    // boundary.
    let plan = plan_evictable();
    let mut owner = owned_plan(&plan, None);

    let total_before = support::ready(&owner).total_sum();
    let count_before = support::ready(&owner).node_count();
    let evicted = contract(&mut owner);

    // Energy must be conserved regardless of whether eviction occurred.
    assert_eq!(support::ready(&owner).total_sum(), total_before, "energy must be conserved");
    // Node count must not increase.
    assert!(support::ready(&owner).node_count() <= count_before);
    // Return value must match actual change.
    assert_eq!(count_before - support::ready(&owner).node_count(), evicted);
    assert_invariants(support::ready(&owner));
}

// ── Serde round-trip ────────────────────────────────────────────

#[test]
#[cfg(feature = "serde")]
fn eviction_plan_serializes() {
    let _t = init_tracing();
    let plan = plan_growth_pressure_relax(256, 100);
    let json = support::to_json(&plan);
    let restored: torrust_mudlark::testing::Plan<u64, u64> = support::from_json(&json);
    assert_eq!(plan, restored);
}
