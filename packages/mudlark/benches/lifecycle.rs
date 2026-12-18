// SPDX-License-Identifier: AGPL-3.0-only
// SPDX-FileCopyrightText: 2026 Torrust project contributors

//! Family 4 — Lifecycle benchmarks: decay, policy contraction and degraded archive cost.
//!
//! Exercises decay and removal-only maintenance on prepared graphs.
//!
//! Mutation benchmarks use `iter_batched` because `decay()` and
//! policy-limit changes mutate the owner — each iteration must start
//! from a fresh graph. Archive benchmarks borrow retained storage.

use std::time::Duration;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use torrust_mudlark::testing::Plan;
use torrust_mudlark::{CodecLimits, DegradedGraph, GraphOwner, PolicyLimit};

mod support;

const SIZES: [usize; 3] = [100, 1_000, 10_000];

fn assert_contraction<const N: u32>(mut graph: GraphOwner<u64, u64, N>, target: u32, decay_first: bool) -> u32 {
    if decay_first {
        let root = graph.ready().expect("ready setup graph").g_root();
        graph.decay(root, 0.95, 0.5).expect("benchmark decay preflight");
    }
    let before = graph.ready_limits().expect("ready setup graph").live_count;
    let report = graph
        .set_policy_limit(Some(PolicyLimit::new(target).expect("positive benchmark target")))
        .expect("benchmark contraction preflight");
    assert!(report.removed > 0, "contraction must remove a node");
    assert_eq!(report.removed, before - target);
    assert_eq!(graph.ready_limits().expect("ready contraction graph").live_count, target);
    report.removed
}

// ── bench_lifecycle_decay ───────────────────────────────────────
//
// Measure decay cost across graph sizes with default (unbounded)
// config.  q = 0.5 exercises the selective path.

fn bench_lifecycle_decay(c: &mut Criterion) {
    let mut group = c.benchmark_group("lifecycle/decay");

    for &size in &SIZES {
        group.throughput(Throughput::Elements(size as u64));
        group.bench_with_input(BenchmarkId::from_parameter(size), &size, |b, &size| {
            b.iter_batched(
                || {
                    let plan = Plan::<u64, u64>::new().spread(256, 6, size);
                    {
                        let mut owner = support::owner::<u64, u64, 8>(5, 3, None);
                        owner.extend_observations(plan.observations).expect("benchmark setup");
                        owner
                    }
                },
                |mut g| {
                    let root = g.ready().expect("benchmark graph ready").g_root();
                    g.decay(root, 0.95, 0.5).expect("benchmark decay");
                    g
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// ── bench_lifecycle_eviction ────────────────────────────────────
//
// Measure an actual removal-only contraction, with setup outside timing.

fn bench_lifecycle_eviction(c: &mut Criterion) {
    let mut group = c.benchmark_group("lifecycle/policy_contraction_to_one");

    for &size in &SIZES {
        let plan = Plan::<u64, u64>::new().spread(256, 6, size);
        let removed = assert_contraction(support::replay::<u64, u64, 8>(5, 3, None, &plan), 1, false);
        group.throughput(Throughput::Elements(u64::from(removed)));
        group.bench_with_input(BenchmarkId::from_parameter(size), &size, |b, &size| {
            b.iter_batched(
                || {
                    let plan = Plan::<u64, u64>::new().spread(256, 6, size);
                    support::replay::<u64, u64, 8>(5, 3, None, &plan)
                },
                |mut g| {
                    g.set_policy_limit(Some(PolicyLimit::new(1).expect("positive benchmark target")))
                        .expect("benchmark contraction");
                    g
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// Representative contraction after a wide, unbounded observation replay.
fn bench_lifecycle_policy_contraction_to_249(c: &mut Criterion) {
    let plan = Plan::<u64, u64>::new().spread(65_536, 6, 5_000);
    let removed = assert_contraction(support::replay::<u64, u64, 16>(5, 8, None, &plan), 249, false);
    let mut group = c.benchmark_group("lifecycle/policy_contraction_to_249");
    group.throughput(Throughput::Elements(u64::from(removed)));
    group.bench_function("wide_spread_5000", |b| {
        b.iter_batched(
            || {
                let plan = Plan::<u64, u64>::new().spread(65_536, 6, 5_000);
                support::replay::<u64, u64, 16>(5, 8, None, &plan)
            },
            |mut graph| {
                graph
                    .set_policy_limit(Some(PolicyLimit::new(249).expect("positive benchmark target")))
                    .expect("benchmark contraction");
                graph
            },
            criterion::BatchSize::SmallInput,
        );
    });
    group.finish();
}

// ── bench_lifecycle_decay_evict ─────────────────────────────────
//
// Combined decay and removal-only contraction; both operations are timed.

fn bench_lifecycle_decay_evict(c: &mut Criterion) {
    let mut group = c.benchmark_group("lifecycle/decay_then_contraction_to_one");

    for &size in &SIZES {
        let plan = Plan::<u64, u64>::new().spread(256, 6, size);
        let removed = assert_contraction(support::replay::<u64, u64, 8>(5, 3, None, &plan), 1, true);
        group.throughput(Throughput::Elements(u64::from(removed)));
        group.bench_with_input(BenchmarkId::from_parameter(size), &size, |b, &size| {
            b.iter_batched(
                || {
                    let plan = Plan::<u64, u64>::new().spread(256, 6, size);
                    support::replay::<u64, u64, 8>(5, 3, None, &plan)
                },
                |mut g| {
                    let root = g.ready().expect("benchmark graph ready").g_root();
                    g.decay(root, 0.95, 0.5).expect("benchmark decay");
                    g.set_policy_limit(Some(PolicyLimit::new(1).expect("positive benchmark target")))
                        .expect("benchmark contraction");
                    g
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// ── bench_lifecycle_decay_selective ─────────────────────────────
//
// Selectivity sweep: vary q (quantile threshold) while holding
// graph size constant at 5 000 observations.
//
// q = 0.0 → nothing decays (cheapest).
// q = 1.0 → everything decays (costliest).
// Confirms monotone-increasing cost with q.

fn bench_lifecycle_decay_selective(c: &mut Criterion) {
    let mut group = c.benchmark_group("lifecycle/decay_selective");
    group.sample_size(200);

    for q in [0.0, 0.25, 0.5, 0.75, 1.0] {
        group.bench_with_input(BenchmarkId::new("q", format!("{q}")), &q, |b, &q| {
            b.iter_batched(
                || {
                    let plan = Plan::<u64, u64>::new().spread(256, 6, 5_000);
                    {
                        let mut owner = support::owner::<u64, u64, 8>(5, 3, None);
                        owner.extend_observations(plan.observations).expect("benchmark setup");
                        owner
                    }
                },
                |mut g| {
                    let root = g.ready().expect("benchmark graph ready").g_root();
                    g.decay(root, 0.95, q).expect("benchmark decay");
                    g
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// ── lifecycle/decay_f64 ─────────────────────────────────────────
//
// Phase 8 representative: f64 secondary configuration.
// Validates no unexpected performance cliffs in the floating-point
// decay path.

fn bench_lifecycle_decay_f64(c: &mut Criterion) {
    let mut group = c.benchmark_group("lifecycle/decay_f64");

    for &size in &SIZES {
        group.throughput(Throughput::Elements(size as u64));
        group.bench_with_input(BenchmarkId::from_parameter(size), &size, |b, &size| {
            b.iter_batched(
                || {
                    let plan = Plan::<f64, f64>::new().spread(256, 6.0, size);
                    {
                        let mut owner = support::owner::<f64, f64, 52>(5.0, 3, None);
                        owner.extend_observations(plan.observations).expect("benchmark setup");
                        owner
                    }
                },
                |mut g| {
                    let root = g.ready().expect("benchmark graph ready").g_root();
                    g.decay(root, 0.95, 0.5).expect("benchmark decay");
                    g
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// ── lifecycle/decay_skewed ─────────────────────────────────────
//
// Decay over an asymmetric tree (power-law distribution).
// Validates that selective decay handles unbalanced V-Trees
// without pathological slowdown.

fn bench_lifecycle_decay_skewed(c: &mut Criterion) {
    let mut group = c.benchmark_group("lifecycle/decay_skewed");

    for &size in &SIZES {
        group.throughput(Throughput::Elements(size as u64));
        group.bench_with_input(BenchmarkId::from_parameter(size), &size, |b, &size| {
            b.iter_batched(
                || {
                    let plan = Plan::<u64, u64>::new().skewed(256, size);
                    {
                        let mut owner = support::owner::<u64, u64, 8>(5, 3, None);
                        owner.extend_observations(plan.observations).expect("benchmark setup");
                        owner
                    }
                },
                |mut g| {
                    let root = g.ready().expect("benchmark graph ready").g_root();
                    g.decay(root, 0.95, 0.5).expect("benchmark decay");
                    g
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// ── lifecycle/eviction_skewed ──────────────────────────────────
//
// Removal-only contraction on an asymmetric tree.

fn bench_lifecycle_eviction_skewed(c: &mut Criterion) {
    let mut group = c.benchmark_group("lifecycle/policy_contraction_skewed_to_one");

    for &size in &SIZES {
        let plan = Plan::<u64, u64>::new().skewed(256, size);
        let removed = assert_contraction(support::replay::<u64, u64, 8>(5, 3, None, &plan), 1, false);
        group.throughput(Throughput::Elements(u64::from(removed)));
        group.bench_with_input(BenchmarkId::from_parameter(size), &size, |b, &size| {
            b.iter_batched(
                || {
                    let plan = Plan::<u64, u64>::new().skewed(256, size);
                    support::replay::<u64, u64, 8>(5, 3, None, &plan)
                },
                |mut g| {
                    g.set_policy_limit(Some(PolicyLimit::new(1).expect("positive benchmark target")))
                        .expect("benchmark contraction");
                    g
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

// Archive setup and its round-trip oracle stay outside every timed closure.
fn bench_degraded_archive(c: &mut Criterion) {
    let mut group = c.benchmark_group("lifecycle/degraded_archive");
    let limits = CodecLimits::new(1 << 24, 1 << 20, 3, 1 << 24);

    for size in [100, 1_000] {
        let plan = Plan::<u64, u64>::new().spread(256, 6, size);
        let mut owner = support::owner::<u64, u64, 8>(5, 3, Some(500));
        owner.extend_observations(plan.observations).expect("archive benchmark setup");
        owner
            .set_policy_limit(Some(PolicyLimit::new(16).expect("positive benchmark target")))
            .expect("archive benchmark maintenance");
        assert_eq!(owner.ready_limits().expect("ready archive graph").target, Some(16));
        let degraded = owner.degrade();
        let bytes = degraded.encode_bytes(limits).expect("live archive encoding");
        let imported = DegradedGraph::<u64, u64, 8>::decode_bytes(&bytes, limits).expect("archive decoding");
        assert_eq!(imported.encode_bytes(limits).expect("imported archive encoding"), bytes);

        group.throughput(Throughput::Bytes(bytes.len() as u64));
        group.bench_with_input(BenchmarkId::new("live_encode_hard500_target16", size), &size, |b, _| {
            b.iter_with_large_drop(|| degraded.encode_bytes(limits).expect("live archive encoding"));
        });
        group.bench_with_input(BenchmarkId::new("imported_encode_hard500_target16", size), &size, |b, _| {
            b.iter_with_large_drop(|| imported.encode_bytes(limits).expect("imported archive encoding"));
        });
        group.bench_with_input(BenchmarkId::new("decode_hard500_target16", size), &size, |b, _| {
            b.iter_with_large_drop(|| DegradedGraph::<u64, u64, 8>::decode_bytes(&bytes, limits).expect("archive decoding"));
        });
    }

    group.finish();
}

criterion_group! {
    name = benches;
    config = Criterion::default().warm_up_time(Duration::from_millis(500)).measurement_time(Duration::from_secs(1));
    targets =
    bench_lifecycle_decay,
    bench_lifecycle_eviction,
    bench_lifecycle_policy_contraction_to_249,
    bench_lifecycle_decay_evict,
    bench_lifecycle_decay_selective,
    bench_lifecycle_decay_f64,
    bench_lifecycle_decay_skewed,
    bench_lifecycle_eviction_skewed,
    bench_degraded_archive,
}
criterion_main!(benches);
