// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

// ── Family 5: Spray benchmarks ──────────────────────────────────
//
// Measures realistic sustained throughput under random workloads
// modelling Torrust's actual access pattern.
//
// Depends on: `Plan::random_spray` (Phase 1), `BenchRng` (Phase 1).

mod bench_rng;

use std::time::Duration;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
#[path = "support/budget.rs"]
mod budget;
mod support;
use torrust_mudlark::testing::Plan;

// ── Sweep sizes ─────────────────────────────────────────────────

const SWEEP: &[usize] = &[100, 1_000, 10_000, 100_000];

fn assert_narrow_suffix_budget(hard: u64, target: u32, n: usize) {
    let warmup = Plan::<u64, u64>::new().random_spray(42, 256, 6, 10_000);
    let mut graph = support::replay::<u64, u64, 8>(5, 3, Some(hard), &warmup);
    let spray = Plan::<u64, u64>::new().random_spray(99, 256, 6, n);
    for &(coord, delta) in &spray.observations {
        graph.observe(coord, delta).expect("benchmark preflight observation");
    }
    budget::assert_budget_state(&graph, target, false);
}

// ── Cold start ──────────────────────────────────────────────────
//
// Fresh graph + `n` random observations.
// Growth-only: splits dominate, no eviction.

fn bench_spray_cold_start(c: &mut Criterion) {
    let mut group = c.benchmark_group("spray/cold_start");

    for &n in SWEEP {
        group.throughput(Throughput::Elements(n as u64));
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            b.iter_batched(
                || Plan::<u64, u64>::new().random_spray(42, 256, 6, n),
                |plan| {
                    let mut g = support::owner::<u64, u64, 8>(5, 3, None);
                    for &(coord, delta) in &plan.observations {
                        g.observe(coord, delta).expect("benchmark observation succeeds");
                    }
                    g
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// ── Steady state ────────────────────────────────────────────────
//
// Historical 256-coordinate warmup, then `n` more observations. The named
// ceilings do not bind this fixture; keep it separate from pressure rows.

fn bench_spray_steady_state(c: &mut Criterion) {
    let mut group = c.benchmark_group("spray/steady_state_configured_ceiling");

    for (case, hard, target) in [("same_hard500_target249", 500, 249), ("matched_target419_hard839", 839, 419)] {
        for &n in SWEEP {
            assert_narrow_suffix_budget(hard, target, n);
            group.throughput(Throughput::Elements(n as u64));
            group.bench_with_input(BenchmarkId::new(case, n), &n, |b, &n| {
                b.iter_batched(
                    || {
                        // Warmup and the measured plan are prepared outside timing.
                        let warmup = Plan::<u64, u64>::new().random_spray(42, 256, 6, 10_000);
                        let graph = support::replay::<u64, u64, 8>(5, 3, Some(hard), &warmup);
                        let spray = Plan::<u64, u64>::new().random_spray(99, 256, 6, n);
                        (graph, spray)
                    },
                    |(mut graph, spray)| {
                        for &(coord, delta) in &spray.observations {
                            graph.observe(coord, delta).expect("benchmark observation succeeds");
                        }
                        graph
                    },
                    criterion::BatchSize::SmallInput,
                );
            });
        }
    }

    group.finish();
}

// A wider prepared graph reaches each target before the measured spray.
fn bench_spray_steady_state_budget_pressure(c: &mut Criterion) {
    let mut group = c.benchmark_group("spray/steady_state_budget_pressure");
    for (case, hard, target) in [("same_hard500_target249", 500, 249), ("matched_target419_hard839", 839, 419)] {
        let warmup = Plan::<u64, u64>::new().random_spray(42, 65_536, 6, 5_000);
        let checked = support::replay::<u64, u64, 16>(5, 8, Some(hard), &warmup);
        let limits = checked.ready_limits().expect("ready pressure graph");
        assert_eq!(limits.target, Some(target));
        assert_eq!(limits.live_count, target);
        assert!(checked.ready_diagnostics().expect("ready diagnostics").structural.evictions > 0);

        for n in [100, 1_000] {
            let mut checked = support::replay::<u64, u64, 16>(5, 8, Some(hard), &warmup);
            let before = checked.ready_diagnostics().expect("ready diagnostics").structural.evictions;
            let spray = Plan::<u64, u64>::new().random_spray(99, 65_536, 6, n);
            for &(coord, delta) in &spray.observations {
                checked.observe(coord, delta).expect("benchmark preflight observation");
            }
            let after = checked.ready_diagnostics().expect("ready diagnostics").structural.evictions;
            assert!(after > before, "follow-on spray must perform eviction");
            assert_eq!(checked.ready_limits().expect("ready pressure graph").live_count, target);
            group.throughput(Throughput::Elements(n as u64));
            group.bench_with_input(BenchmarkId::new(case, n), &n, |b, &n| {
                b.iter_batched(
                    || {
                        let warmup = Plan::<u64, u64>::new().random_spray(42, 65_536, 6, 5_000);
                        let graph = support::replay::<u64, u64, 16>(5, 8, Some(hard), &warmup);
                        let spray = Plan::<u64, u64>::new().random_spray(99, 65_536, 6, n);
                        (graph, spray)
                    },
                    |(mut graph, spray)| {
                        for &(coord, delta) in &spray.observations {
                            graph.observe(coord, delta).expect("benchmark observation succeeds");
                        }
                        graph
                    },
                    criterion::BatchSize::SmallInput,
                );
            });
        }
    }
    group.finish();
}

// ── Interleave ──────────────────────────────────────────────────
//
// Alternating observe() + sample() after the historical warmup.
// Measures query latency under continuous mutation.

fn bench_spray_interleave(c: &mut Criterion) {
    let mut group = c.benchmark_group("spray/interleave_configured_ceiling");

    for (case, hard, target) in [("same_hard500_target249", 500, 249), ("matched_target419_hard839", 839, 419)] {
        for &n in SWEEP {
            assert_narrow_suffix_budget(hard, target, n);
            group.throughput(Throughput::Elements(n as u64));
            group.bench_with_input(BenchmarkId::new(case, n), &n, |b, &n| {
                b.iter_batched(
                    || {
                        let warmup = Plan::<u64, u64>::new().random_spray(42, 256, 6, 10_000);
                        let graph = support::replay::<u64, u64, 8>(5, 3, Some(hard), &warmup);
                        let spray = Plan::<u64, u64>::new().random_spray(99, 256, 6, n);
                        (graph, spray)
                    },
                    |(mut graph, spray)| {
                        let mut rng = bench_rng::BenchRng(123);
                        for &(coord, delta) in &spray.observations {
                            graph.observe(coord, delta).expect("benchmark observation succeeds");
                            std::hint::black_box(graph.ready().expect("ready graph").sample(&mut rng));
                        }
                        graph
                    },
                    criterion::BatchSize::SmallInput,
                );
            });
        }
    }

    group.finish();
}

// ── Budget scaling ──────────────────────────────────────────────
//
// Fixed historical 256-coordinate spray, varying the configured hard ceiling.
// Its population stays below these targets; the pressure group below binds.

fn bench_spray_scaling_budget(c: &mut Criterion) {
    let mut group = c.benchmark_group("spray/scaling_configured_ceiling");

    for (case, hard, target) in [
        ("same_hard", 200_u64, 99),
        ("matched_old_target", 239, 119),
        ("same_hard", 500, 249),
        ("matched_old_target", 839, 419),
        ("same_hard", 2_000, 999),
        ("matched_old_target", 3_839, 1_919),
        ("same_hard", 10_000, 4_999),
        ("matched_old_target", 19_839, 9_919),
    ] {
        let plan = Plan::<u64, u64>::new().random_spray(42, 256, 6, 5_000);
        let checked = support::replay::<u64, u64, 8>(5, 3, Some(hard), &plan);
        budget::assert_budget_state(&checked, target, false);
        group.throughput(Throughput::Elements(5_000));
        group.bench_with_input(
            BenchmarkId::new(case, format!("hard{hard}_target{target}")),
            &hard,
            |b, &hard| {
                b.iter_batched(
                    || Plan::<u64, u64>::new().random_spray(42, 256, 6, 5_000),
                    |plan| support::replay::<u64, u64, 8>(5, 3, Some(hard), &plan),
                    criterion::BatchSize::SmallInput,
                );
            },
        );
    }

    group.finish();
}

// The same spray count on a wider graph makes these targets bind, so this
// group measures budget maintenance rather than just carrying a budget value.
fn bench_spray_scaling_budget_pressure(c: &mut Criterion) {
    const OBSERVATIONS: usize = 5_000;
    let mut group = c.benchmark_group("spray/scaling_budget_pressure");
    group.throughput(Throughput::Elements(OBSERVATIONS as u64));
    for (case, hard, target) in [
        ("same_hard200_target99", 200, 99),
        ("matched_target119_hard239", 239, 119),
        ("same_hard500_target249", 500, 249),
        ("matched_target419_hard839", 839, 419),
    ] {
        let plan = Plan::<u64, u64>::new().random_spray(42, 65_536, 6, OBSERVATIONS);
        let checked = support::replay::<u64, u64, 16>(5, 8, Some(hard), &plan);
        let limits = checked.ready_limits().expect("ready pressure graph");
        assert_eq!(limits.target, Some(target));
        assert_eq!(limits.live_count, target);
        assert!(checked.ready_diagnostics().expect("ready diagnostics").structural.evictions > 0);
        group.bench_function(case, |b| {
            b.iter_batched(
                || Plan::<u64, u64>::new().random_spray(42, 65_536, 6, OBSERVATIONS),
                |plan| support::replay::<u64, u64, 16>(5, 8, Some(hard), &plan),
                criterion::BatchSize::SmallInput,
            );
        });
    }
    group.finish();
}

// ── f64 secondary ───────────────────────────────────────────────
//
// Single f64 variant to flag unexpected performance cliffs.

fn bench_spray_cold_start_f64(c: &mut Criterion) {
    let mut group = c.benchmark_group("spray/cold_start_f64");

    for &n in SWEEP {
        group.throughput(Throughput::Elements(n as u64));
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
            b.iter_batched(
                || Plan::<f64, f64>::new().random_spray(42, 256, 6.0, n),
                |plan| {
                    let mut g = support::owner::<f64, f64, 52>(5.0, 3, None);
                    for &(coord, delta) in &plan.observations {
                        g.observe(coord, delta).expect("benchmark observation succeeds");
                    }
                    g
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// ── Registration ────────────────────────────────────────────────

criterion_group! {
    name = benches;
    config = Criterion::default().warm_up_time(Duration::from_millis(500)).measurement_time(Duration::from_secs(1));
    targets =
    bench_spray_cold_start,
    bench_spray_steady_state,
    bench_spray_steady_state_budget_pressure,
    bench_spray_interleave,
    bench_spray_scaling_budget,
    bench_spray_scaling_budget_pressure,
    bench_spray_cold_start_f64,
}
criterion_main!(benches);
