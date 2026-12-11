// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Family 1 — Observe benchmarks
//!
//! Measures observation throughput across workload shapes and validates
//! the amortised O(depth) claim.
//!
//! Four benchmark groups:
//! - `observe/spread`           — uniform spread, default config
//! - `observe/spread_budgeted`  — uniform spread, budgeted config
//! - `observe/skewed`           — power-law skew, default config
//! - `observe/deep`             — monotone sweep, deep config

use std::time::Duration;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use torrust_mudlark::GvGraph;
use torrust_mudlark::testing::{Plan, budget_config, deep_config, default_config, f64_default_config, run};
#[cfg(feature = "dynamic-contour-tracking")]
use torrust_mudlark::{BasisEdge, Endpoint};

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
                    let mut g = GvGraph::<u64, u64, 8>::new(default_config());
                    for &(coord, delta) in &plan.observations {
                        g.observe(coord, delta);
                    }
                    g
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// ── observe/spread_budgeted ─────────────────────────────────────

fn bench_observe_spread_budgeted(c: &mut Criterion) {
    let mut group = c.benchmark_group("observe/spread_budgeted");

    for &n in &SWEEP {
        group.throughput(Throughput::Elements(n as u64));
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            b.iter_batched(
                || Plan::<u64, u64>::new().spread(256, 6, n),
                |plan| {
                    let mut g = GvGraph::<u64, u64, 8>::new(budget_config(500));
                    for &(coord, delta) in &plan.observations {
                        g.observe(coord, delta);
                    }
                    g
                },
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
                    let mut g = GvGraph::<u64, u64, 8>::new(default_config());
                    for &(coord, delta) in &plan.observations {
                        g.observe(coord, delta);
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
                    let mut g = GvGraph::<u64, u64, 8>::new(deep_config());
                    for &(coord, delta) in &plan.observations {
                        g.observe(coord, delta);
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
                    let mut g = GvGraph::<f64, f64, 52>::new(f64_default_config());
                    for &(coord, delta) in &plan.observations {
                        g.observe(coord, delta);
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
fn bench_observe_plateau_f64(c: &mut Criterion) {
    const BATCH: usize = 64;
    let mut config = f64_default_config();
    config.depth_create = 8;
    config.depth_evict = 12;
    let mut prepared: GvGraph<u64, f64, 16> = GvGraph::new(config);
    let plan = Plan::<u64, f64>::new().spread(65_536, 6.0, 512);
    for &(coord, delta) in &plan.observations {
        prepared.observe(coord, delta);
    }
    prepared.decay(prepared.g_root(), 0.0, 0.0);

    let mut large_config = f64_default_config();
    large_config.depth_create = 12;
    large_config.depth_evict = 16;
    let mut large_prepared: GvGraph<u64, f64, 16> = GvGraph::new(large_config);
    let large_plan = Plan::<u64, f64>::new().random_spray(7, 65_536, 6.0, 4_096);
    for &(coord, delta) in &large_plan.observations {
        large_prepared.observe(coord, delta);
    }
    large_prepared.decay(large_prepared.g_root(), 0.0, 0.0);
    let mut dense_coords = [None; 3];
    for (&key, plateau) in large_prepared.plateaus().iter() {
        let Endpoint::Value(coord) = key.0 else {
            continue;
        };
        let Some(range) = large_prepared.contour_range(key, BasisEdge(plateau.end)) else {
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
        ("single", &prepared, 0_u64, 1_usize),
        ("three", &prepared, 488, 3),
        ("dense_single", &large_prepared, dense_single, 1),
        ("dense_three", &large_prepared, dense_three, 3),
        ("large", &large_prepared, dense_five, 5),
    ] {
        let key = BasisEdge(Endpoint::Value(coord));
        let plateau = *graph.plateaus().get(&key).expect("prepared plateau");
        let end = BasisEdge(plateau.end);
        let basis = graph.contour_range(key, end).expect("prepared contour range").basis.len();
        assert_eq!(basis, expected_basis);

        let mut checked = graph.clone();
        for _ in 0..BATCH {
            checked.observe(coord, 0.01);
        }
        assert_eq!(checked.node_count(), graph.node_count());
        let current = *checked.plateaus().get(&key).expect("retained plateau");
        let current_range = checked
            .contour_range(key, BasisEdge(current.end))
            .expect("current contour range");
        assert_eq!(current_range.basis.len(), expected_basis);
        assert_eq!(current.sum.to_bits(), current_range.energy.to_bits());
        assert_eq!(
            torrust_mudlark::invariants::check_all_invariants(&checked).violations,
            Vec::<String>::new()
        );

        group.bench_with_input(BenchmarkId::new(label, expected_basis), &coord, |b, &coordinate| {
            b.iter_batched(
                || graph.clone(),
                |mut graph| {
                    for _ in 0..BATCH {
                        graph.observe(coordinate, 0.01);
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
const fn bench_observe_plateau_f64(_: &mut Criterion) {}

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
                |plan| run::<u64, u64, 8>(default_config(), &plan),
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
                |plan| run::<u64, u64, 8>(default_config(), &plan),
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
                |plan| run::<u64, u64, 8>(default_config(), &plan),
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
    bench_observe_skewed,
    bench_observe_deep,
    bench_observe_spread_f64,
    bench_observe_plateau_f64,
    bench_observe_zigzag,
    bench_observe_diamond,
    bench_observe_golden_spiral,
}
criterion_main!(benches);
