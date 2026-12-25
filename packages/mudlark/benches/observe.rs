// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Family 1 — Observe benchmarks
//!
//! Measures observation throughput across workload shapes and validates
//! the amortised O(depth) claim.
//!
//! Core benchmark groups:
//! - `observe/spread`           — uniform spread, default config
//! - `observe/spread_configured_ceiling` — historical spread with named hard ceilings and targets
//! - `observe/spread_budget_pressure` — spread that reaches both operating targets
//! - `observe/skewed`           — power-law skew, default config
//! - `observe/deep`             — monotone sweep, deep config

use std::time::Duration;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use torrust_mudlark::testing::Plan;
#[cfg(feature = "dynamic-contour-tracking")]
use torrust_mudlark::{BasisEdge, Endpoint};

#[path = "support/budget.rs"]
mod budget;
mod support;

const SWEEP: [usize; 4] = [100, 1_000, 10_000, 100_000];

// ── observe/spread ──────────────────────────────────────────────

fn bench_observe_spread(c: &mut Criterion) {
    let mut group = c.benchmark_group("observe/spread");

    for &n in &SWEEP {
        group.throughput(Throughput::Elements(n as u64));
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            b.iter_batched(
                || Plan::<u64, u64>::new().spread(256, 6, n),
                |plan| {
                    let mut g = support::owner::<u64, u64, 8>(5, 3, None);
                    for &(coord, delta) in &plan.observations {
                        g.observe(coord, delta).expect("benchmark observation");
                    }
                    g
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// ── observe/spread_configured_ceiling ────────────────────────────

fn bench_observe_spread_budgeted(c: &mut Criterion) {
    let mut group = c.benchmark_group("observe/spread_configured_ceiling");

    for (case, hard, target) in [("same_hard500_target249", 500, 249), ("matched_target419_hard839", 839, 419)] {
        for &n in &SWEEP {
            let plan = Plan::<u64, u64>::new().spread(256, 6, n);
            let checked = support::replay::<u64, u64, 8>(5, 3, Some(hard), &plan);
            budget::assert_budget_state(&checked, target, false);
            group.throughput(Throughput::Elements(n as u64));
            group.bench_with_input(BenchmarkId::new(case, n), &n, |b, &n| {
                b.iter_batched(
                    || Plan::<u64, u64>::new().spread(256, 6, n),
                    |plan| support::replay::<u64, u64, 8>(5, 3, Some(hard), &plan),
                    criterion::BatchSize::SmallInput,
                );
            });
        }
    }

    group.finish();
}

// This separate geometry reaches the operating target in both cases. Its
// 65,536-coordinate plan is intentionally distinct from the historical row.
fn bench_observe_spread_budget_pressure(c: &mut Criterion) {
    const OBSERVATIONS: usize = 5_000;
    let mut group = c.benchmark_group("observe/spread_budget_pressure");
    group.throughput(Throughput::Elements(OBSERVATIONS as u64));

    for (case, hard, target) in [("same_hard500_target249", 500, 249), ("matched_target419_hard839", 839, 419)] {
        let plan = Plan::<u64, u64>::new().spread(65_536, 6, OBSERVATIONS);
        let checked = support::replay::<u64, u64, 16>(5, 8, Some(hard), &plan);
        let limits = checked.ready_limits().expect("ready pressure graph");
        assert_eq!(limits.target, Some(target));
        assert_eq!(limits.live_count, target);
        assert!(checked.ready_diagnostics().expect("ready diagnostics").structural.evictions > 0);

        group.bench_function(case, |b| {
            b.iter_batched(
                || Plan::<u64, u64>::new().spread(65_536, 6, OBSERVATIONS),
                |plan| support::replay::<u64, u64, 16>(5, 8, Some(hard), &plan),
                criterion::BatchSize::SmallInput,
            );
        });
    }
    group.finish();
}

// ── observe/skewed ──────────────────────────────────────────────

fn bench_observe_skewed(c: &mut Criterion) {
    let mut group = c.benchmark_group("observe/skewed");

    for &n in &SWEEP {
        group.throughput(Throughput::Elements(n as u64));
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            b.iter_batched(
                || Plan::<u64, u64>::new().skewed(256, n),
                |plan| {
                    let mut g = support::owner::<u64, u64, 8>(5, 3, None);
                    for &(coord, delta) in &plan.observations {
                        g.observe(coord, delta).expect("benchmark observation");
                    }
                    g
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// ── observe/deep ────────────────────────────────────────────────

fn bench_observe_deep(c: &mut Criterion) {
    let mut group = c.benchmark_group("observe/deep");

    for &n in &SWEEP {
        group.throughput(Throughput::Elements(n as u64));
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            b.iter_batched(
                || Plan::<u64, u64>::new().sweep(256, n),
                |plan| {
                    let mut g = support::owner::<u64, u64, 8>(2, 5, None);
                    for &(coord, delta) in &plan.observations {
                        g.observe(coord, delta).expect("benchmark observation");
                    }
                    g
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// ── observe/spread_f64 ──────────────────────────────────────────
//
// Phase 8 representative: validates that the floating-point
// coordinate/accumulator path has no unexpected performance cliffs.

fn bench_observe_spread_f64(c: &mut Criterion) {
    let mut group = c.benchmark_group("observe/spread_f64");

    for &n in &SWEEP {
        group.throughput(Throughput::Elements(n as u64));
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            b.iter_batched(
                || Plan::<f64, f64>::new().spread(256, 6.0, n),
                |plan| {
                    let mut g = support::owner::<f64, f64, 52>(5.0, 3, None);
                    for &(coord, delta) in &plan.observations {
                        g.observe(coord, delta).expect("benchmark observation");
                    }
                    g
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// Compare the cost of value-changing observations on one-, three- and
// larger-member plateau bases. Setup, basis inspection and checks stay outside
// the measured batch. The same fixture runs against either observation producer.
#[cfg(feature = "dynamic-contour-tracking")]
fn prepared_plateau_owner(depth: u32, plan: &Plan<u64, f64>) -> torrust_mudlark::GraphOwner<u64, f64, 16> {
    let mut owner = support::owner::<u64, f64, 16>(5.0, depth, None);
    owner.extend_observations(plan.observations.clone()).expect("benchmark setup");
    owner
        .decay(owner.ready().expect("ready setup").g_root(), 0.0, 0.0)
        .expect("benchmark reset");
    owner
}

#[cfg(feature = "dynamic-contour-tracking")]
fn bench_observe_plateau_f64(c: &mut Criterion) {
    const BATCH: usize = 64;
    let plan = Plan::<u64, f64>::new().spread(65_536, 6.0, 512);
    let prepared = prepared_plateau_owner(8, &plan);

    let large_plan = Plan::<u64, f64>::new().random_spray(7, 65_536, 6.0, 4_096);
    let large_prepared = prepared_plateau_owner(12, &large_plan);
    let mut dense_coords = [None; 3];
    for (&key, plateau) in large_prepared.ready().expect("ready setup").plateaus().iter() {
        let Endpoint::Value(coord) = key.0 else {
            continue;
        };
        let Some(range) = large_prepared
            .ready()
            .expect("ready setup")
            .contour_range(key, BasisEdge(plateau.end))
        else {
            continue;
        };
        for (slot, basis_size) in dense_coords.iter_mut().zip([1, 3, 5]) {
            if slot.is_none() && range.basis.len() == basis_size {
                *slot = Some(coord);
            }
        }
    }
    let [dense_single, dense_three, dense_five] = dense_coords.map(|coord| coord.expect("prepared basis size"));

    let mut group = c.benchmark_group("observe/plateau_f64");
    group.throughput(Throughput::Elements(BATCH as u64));
    for (label, graph, coord, expected_basis) in [
        ("single", prepared.ready().expect("ready setup"), 0_u64, 1_usize),
        ("three", prepared.ready().expect("ready setup"), 468, 3),
        ("dense_single", large_prepared.ready().expect("ready setup"), dense_single, 1),
        ("dense_three", large_prepared.ready().expect("ready setup"), dense_three, 3),
        ("large", large_prepared.ready().expect("ready setup"), dense_five, 5),
    ] {
        let key = BasisEdge(Endpoint::Value(coord));
        let plateau = *graph.plateaus().get(&key).expect("prepared plateau");
        let end = BasisEdge(plateau.end);
        let basis = graph.contour_range(key, end).expect("prepared contour range").basis.len();
        assert_eq!(basis, expected_basis);

        let dense = label.starts_with("dense") || label == "large";
        let checked_plan = if dense { &large_plan } else { &plan };
        let mut checked = prepared_plateau_owner(if dense { 12 } else { 8 }, checked_plan);
        for _ in 0..BATCH {
            checked.observe(coord, 0.01).expect("benchmark observation");
        }
        assert_eq!(checked.ready().expect("ready graph").node_count(), graph.node_count());
        let current = *checked
            .ready()
            .expect("ready graph")
            .plateaus()
            .get(&key)
            .expect("retained plateau");
        let current_range = checked
            .ready()
            .expect("ready graph")
            .contour_range(key, BasisEdge(current.end))
            .expect("current contour range");
        assert_eq!(current_range.basis.len(), expected_basis);
        assert_eq!(current.sum.to_bits(), current_range.energy.to_bits());
        assert_eq!(
            torrust_mudlark::invariants::check_all_invariants(checked.ready().expect("ready graph")).violations,
            Vec::<String>::new()
        );

        group.bench_with_input(BenchmarkId::new(label, expected_basis), &coord, |b, &coordinate| {
            b.iter_batched(
                || prepared_plateau_owner(if dense { 12 } else { 8 }, checked_plan),
                |mut graph| {
                    for _ in 0..BATCH {
                        graph.observe(coordinate, 0.01).expect("benchmark observation");
                    }
                    std::hint::black_box(graph)
                },
                criterion::BatchSize::LargeInput,
            );
        });
    }
    group.finish();
}

#[cfg(not(feature = "dynamic-contour-tracking"))]
const fn plateau_benchmark_unavailable(_: &mut Criterion) {}

#[cfg(not(feature = "dynamic-contour-tracking"))]
use plateau_benchmark_unavailable as bench_observe_plateau_f64;

// ── observe/zigzag ──────────────────────────────────────────────
//
// Alternating extremes: exercises repeated deep refinement on
// opposite sides of the tree.

fn bench_observe_zigzag(c: &mut Criterion) {
    let mut group = c.benchmark_group("observe/zigzag");

    for &n in &SWEEP {
        group.throughput(Throughput::Elements(n as u64));
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            b.iter_batched(
                || Plan::<u64, u64>::new().zigzag(0, 255, 6, n),
                |plan| {
                    let mut owner = support::owner::<u64, u64, 8>(5, 3, None);
                    owner.extend_observations(plan.observations).expect("benchmark observations");
                    owner
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// ── observe/diamond ─────────────────────────────────────────────
//
// Converge from domain extremes then diverge: exercises
// restructuring in contraction and expansion directions.

fn bench_observe_diamond(c: &mut Criterion) {
    let mut group = c.benchmark_group("observe/diamond");

    for &n in &SWEEP {
        group.throughput(Throughput::Elements(n as u64));
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            b.iter_batched(
                || Plan::<u64, u64>::new().diamond(256, 6, n),
                |plan| {
                    let mut owner = support::owner::<u64, u64, 8>(5, 3, None);
                    owner.extend_observations(plan.observations).expect("benchmark observations");
                    owner
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// ── observe/golden_spiral ───────────────────────────────────────
//
// Low-discrepancy quasi-uniform coverage: each observation lands
// as far as possible from all predecessors.

fn bench_observe_golden_spiral(c: &mut Criterion) {
    let mut group = c.benchmark_group("observe/golden_spiral");

    for &n in &SWEEP {
        group.throughput(Throughput::Elements(n as u64));
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            b.iter_batched(
                || Plan::<u64, u64>::new().golden_spiral(256, 6, n),
                |plan| {
                    let mut owner = support::owner::<u64, u64, 8>(5, 3, None);
                    owner.extend_observations(plan.observations).expect("benchmark observations");
                    owner
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// ── Harness ─────────────────────────────────────────────────────

criterion_group! {
    name = benches;
    config = Criterion::default().warm_up_time(Duration::from_millis(500)).measurement_time(Duration::from_secs(1));
    targets =
    bench_observe_spread,
    bench_observe_spread_budgeted,
    bench_observe_spread_budget_pressure,
    bench_observe_skewed,
    bench_observe_deep,
    bench_observe_spread_f64,
    bench_observe_plateau_f64,
    bench_observe_zigzag,
    bench_observe_diamond,
    bench_observe_golden_spiral,
}
criterion_main!(benches);
